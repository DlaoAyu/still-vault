use zeroize::Zeroizing;

use crate::crypto::{
    aead_open, aead_seal, compute_verifier, derive_kek, random_array, sha256, subkey, unwrap_dek,
    verify_verifier, wrap_dek, KdfParams, BACKUP_MAGIC, FORMAT_VERSION, KEY_LEN, MAGIC, NONCE_LEN,
    SALT_LEN, TAG_LEN, VERIFIER_LEN,
};
use crate::error::{Result, VaultError};
use crate::model::{now_unix, Vault, SCHEMA_VERSION};

const PAYLOAD_INFO: &[u8] = b"stillvault-payload-v1";
const DEK_LEN: usize = KEY_LEN + TAG_LEN;

/// 不解密即可获得的容器信息（用于损坏检测与排查）。
#[derive(Clone, Debug)]
pub struct ContainerInfo {
    pub magic: [u8; 8],
    pub version: u16,
    pub kdf: KdfParams,
    pub payload_len: usize,
    pub file_size: usize,
    pub checksum_ok: bool,
}

/// 已解锁的密码库：明文元数据 + 数据密钥。
///
/// 密码条目的密文保持原样；只有显式查看/复制时才用 DEK 解开单条密码。
pub struct UnlockedVault {
    pub vault: Vault,
    pub dek: Zeroizing<[u8; KEY_LEN]>,
    pub kdf: KdfParams,
    pub wrap_nonce: [u8; NONCE_LEN],
    pub wrapped_dek: Vec<u8>,
    pub verifier: [u8; VERIFIER_LEN],
}

impl std::fmt::Debug for UnlockedVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnlockedVault")
            .field("vault", &self.vault)
            .field("kdf", &self.kdf)
            .finish_non_exhaustive()
    }
}

struct Parsed {
    info: ContainerInfo,
    wrap_nonce: [u8; NONCE_LEN],
    wrapped_dek: Vec<u8>,
    verifier: [u8; VERIFIER_LEN],
    payload_nonce: [u8; NONCE_LEN],
    payload: Vec<u8>,
    prefix_len: usize,
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.pos + n > self.data.len() {
            return Err(VaultError::Truncated);
        }
        let out = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

fn parse(bytes: &[u8], expected_magic: &[u8; 8]) -> Result<Parsed> {
    if bytes.len() < 8 {
        return Err(VaultError::Truncated);
    }
    let magic: [u8; 8] = bytes[0..8].try_into().unwrap();
    if &magic != expected_magic {
        return Err(VaultError::BadMagic);
    }
    let mut c = Cursor::new(bytes);
    let got_magic = c.take(8)?;
    debug_assert_eq!(got_magic, &magic);
    let version = c.u16()?;
    if version != FORMAT_VERSION {
        return Err(VaultError::UnsupportedVersion(version));
    }
    let algo = c.u8()?;
    let m = c.u32()?;
    let t = c.u32()?;
    let p = c.u32()?;
    let salt_len = c.u8()? as usize;
    if salt_len != SALT_LEN {
        return Err(VaultError::InvalidKdfParams);
    }
    let salt: [u8; SALT_LEN] = c.take(SALT_LEN)?.try_into().unwrap();
    let kdf = KdfParams::new(m, t, p, salt)?;
    if algo != kdf.algo {
        return Err(VaultError::InvalidKdfParams);
    }
    let meta_len = c.pos;
    let wrap_nonce: [u8; NONCE_LEN] = c.take(NONCE_LEN)?.try_into().unwrap();
    let dek_len = c.u16()? as usize;
    if dek_len != DEK_LEN {
        return Err(VaultError::Corrupt("数据密钥长度异常"));
    }
    let wrapped_dek = c.take(dek_len)?.to_vec();
    let verifier: [u8; VERIFIER_LEN] = c.take(VERIFIER_LEN)?.try_into().unwrap();
    let prefix_len = c.pos;
    let payload_nonce: [u8; NONCE_LEN] = c.take(NONCE_LEN)?.try_into().unwrap();
    let payload_len = c.u64()? as usize;
    if payload_len < TAG_LEN {
        return Err(VaultError::Corrupt("载荷长度异常"));
    }
    let payload = c.take(payload_len)?.to_vec();
    let checksum: [u8; 32] = c.take(32)?.try_into().unwrap();
    if c.pos != bytes.len() {
        return Err(VaultError::Corrupt("文件尾部存在多余数据"));
    }
    let checksum_ok = sha256(&bytes[..bytes.len() - 32]) == checksum;
    if !checksum_ok {
        return Err(VaultError::ChecksumMismatch);
    }
    Ok(Parsed {
        info: ContainerInfo {
            magic,
            version,
            kdf,
            payload_len,
            file_size: bytes.len(),
            checksum_ok,
        },
        wrap_nonce,
        wrapped_dek,
        verifier,
        payload_nonce,
        payload,
        prefix_len,
    })
}

/// 只检查文件结构与校验和，不进行 KDF/解密。
pub fn inspect(bytes: &[u8]) -> Result<ContainerInfo> {
    Ok(parse(bytes, &MAGIC)?.info)
}

pub fn inspect_backup(bytes: &[u8]) -> Result<ContainerInfo> {
    Ok(parse(bytes, &BACKUP_MAGIC)?.info)
}

fn build(
    magic: &[u8; 8],
    vault: &Vault,
    dek: &[u8; KEY_LEN],
    kdf: &KdfParams,
    wrap_nonce: &[u8; NONCE_LEN],
    wrapped_dek: &[u8],
    verifier: &[u8; VERIFIER_LEN],
) -> Result<Vec<u8>> {
    kdf.validate()?;
    vault.validate()?;
    if wrapped_dek.len() != DEK_LEN {
        return Err(VaultError::Encrypt);
    }
    let payload = serde_json::to_vec(vault)?;
    let mut out = Vec::with_capacity(256 + payload.len());
    out.extend_from_slice(magic);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.push(kdf.algo);
    out.extend_from_slice(&kdf.m_cost_kib.to_le_bytes());
    out.extend_from_slice(&kdf.t_cost.to_le_bytes());
    out.extend_from_slice(&kdf.p_cost.to_le_bytes());
    out.push(SALT_LEN as u8);
    out.extend_from_slice(&kdf.salt);
    let meta_len = out.len();
    out.extend_from_slice(wrap_nonce);
    out.extend_from_slice(&(DEK_LEN as u16).to_le_bytes());
    out.extend_from_slice(wrapped_dek);
    out.extend_from_slice(verifier);
    let prefix_len = out.len();
    let payload_nonce = random_array::<NONCE_LEN>()?;
    let key = subkey(&*dek, PAYLOAD_INFO);
    let ciphertext = aead_seal(key.as_ref(), &payload_nonce, &out[..prefix_len], &payload)?;
    out.extend_from_slice(&payload_nonce);
    out.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    out.extend_from_slice(&ciphertext);
    debug_assert!(meta_len < prefix_len);
    let checksum = sha256(&out);
    out.extend_from_slice(&checksum);
    Ok(out)
}

fn open_container(
    bytes: &[u8],
    magic: &[u8; 8],
    password: &str,
) -> Result<(UnlockedVault, Parsed)> {
    let parsed = parse(bytes, magic)?;
    let kek = derive_kek(password, &parsed.info.kdf)?;
    let dek = unwrap_dek(
        &*kek,
        &bytes[..8 + 2 + 1 + 4 + 4 + 4 + 1 + SALT_LEN],
        &parsed.wrap_nonce,
        &parsed.wrapped_dek,
    )
    .map_err(|_| VaultError::WrongPassword)?;
    if !verify_verifier(&dek, &parsed.verifier) {
        return Err(VaultError::Corrupt("密钥校验值不匹配"));
    }
    let key = subkey(&*dek, PAYLOAD_INFO);
    let plain = aead_open(
        key.as_ref(),
        &parsed.payload_nonce,
        &bytes[..parsed.prefix_len],
        &parsed.payload,
    )?;
    let vault: Vault = serde_json::from_slice(&plain)?;
    drop(plain);
    validate_loaded(&vault)?;
    let unlocked = UnlockedVault {
        vault,
        dek,
        kdf: parsed.info.kdf.clone(),
        wrap_nonce: parsed.wrap_nonce,
        wrapped_dek: parsed.wrapped_dek.clone(),
        verifier: parsed.verifier,
    };
    Ok((unlocked, parsed))
}

fn validate_loaded(vault: &Vault) -> Result<()> {
    if vault.schema_version != SCHEMA_VERSION {
        return Err(VaultError::UnsupportedSchema(vault.schema_version));
    }
    vault.validate()?;
    for s in &vault.systems {
        for e in &s.environments {
            for a in &e.accounts {
                a.password.validate()?;
            }
        }
    }
    Ok(())
}

/// 创建全新密码库（写入前只剩落盘动作）。
pub fn create(
    password: &str,
    name: &str,
    kdf: KdfParams,
    now: i64,
) -> Result<(Vec<u8>, UnlockedVault)> {
    if password.is_empty() {
        return Err(VaultError::Validation("主密码不能为空".into()));
    }
    let vault = Vault::new(name, now);
    vault.validate()?;
    let dek = Zeroizing::new(random_array::<KEY_LEN>()?);
    let kek = derive_kek(password, &kdf)?;
    let mut prefix = Vec::new();
    prefix.extend_from_slice(&MAGIC);
    prefix.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    prefix.push(kdf.algo);
    prefix.extend_from_slice(&kdf.m_cost_kib.to_le_bytes());
    prefix.extend_from_slice(&kdf.t_cost.to_le_bytes());
    prefix.extend_from_slice(&kdf.p_cost.to_le_bytes());
    prefix.push(SALT_LEN as u8);
    prefix.extend_from_slice(&kdf.salt);
    let (wrap_nonce, wrapped_dek) = wrap_dek(&*kek, &prefix, &dek)?;
    let verifier = compute_verifier(&dek);
    let bytes = build(&MAGIC, &vault, &dek, &kdf, &wrap_nonce, &wrapped_dek, &verifier)?;
    let unlocked = UnlockedVault {
        vault,
        dek,
        kdf,
        wrap_nonce,
        wrapped_dek,
        verifier,
    };
    Ok((bytes, unlocked))
}

pub fn unlock(bytes: &[u8], password: &str) -> Result<UnlockedVault> {
    Ok(open_container(bytes, &MAGIC, password)?.0)
}

impl UnlockedVault {
    /// 用已有密钥包装重加密载荷（保存路径，无需再次输入主密码）。
    pub fn serialize(&self) -> Result<Vec<u8>> {
        self.serialize_with(&self.vault)
    }

    /// 用给定的库内容加密，不改动 `self.vault`。
    ///
    /// 供「先在副本上修改并落盘，写成功后再提交内存」的事务流程使用（如删除账号）。
    pub fn serialize_with(&self, vault: &Vault) -> Result<Vec<u8>> {
        build(
            &MAGIC,
            vault,
            &self.dek,
            &self.kdf,
            &self.wrap_nonce,
            &self.wrapped_dek,
            &self.verifier,
        )
    }

    /// 复制一份候选副本（库内容 + DEK + 头部参数），供写事务在副本上改。
    ///
    /// 副本与原值共用同一 DEK，因此加密结果与原值一致，可在写成功后整体提交。
    pub fn candidate(&self) -> UnlockedVault {
        UnlockedVault {
            vault: self.vault.clone(),
            dek: self.dek.clone(),
            kdf: self.kdf.clone(),
            wrap_nonce: self.wrap_nonce,
            wrapped_dek: self.wrapped_dek.clone(),
            verifier: self.verifier,
        }
    }
}

/// 修改主密码：保留 DEK，重新用新密码包裹，只重写容器头与载荷 nonce。
pub fn change_password(
    bytes: &[u8],
    old_password: &str,
    new_password: &str,
    new_kdf: KdfParams,
) -> Result<(Vec<u8>, UnlockedVault)> {
    if new_password.is_empty() {
        return Err(VaultError::Validation("新主密码不能为空".into()));
    }
    let (mut unlocked, _) = open_container(bytes, &MAGIC, old_password)?;
    let kek = derive_kek(new_password, &new_kdf)?;
    let mut prefix = Vec::new();
    prefix.extend_from_slice(&MAGIC);
    prefix.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    prefix.push(new_kdf.algo);
    prefix.extend_from_slice(&new_kdf.m_cost_kib.to_le_bytes());
    prefix.extend_from_slice(&new_kdf.t_cost.to_le_bytes());
    prefix.extend_from_slice(&new_kdf.p_cost.to_le_bytes());
    prefix.push(SALT_LEN as u8);
    prefix.extend_from_slice(&new_kdf.salt);
    let (wrap_nonce, wrapped_dek) = wrap_dek(&*kek, &prefix, &*unlocked.dek)?;
    unlocked.kdf = new_kdf;
    unlocked.wrap_nonce = wrap_nonce;
    unlocked.wrapped_dek = wrapped_dek;
    unlocked.vault.updated_at = now_unix();
    let out = unlocked.serialize()?;
    Ok((out, unlocked))
}

/// 使用新口令与全新 KDF 盐重新封装一个容器（导出加密备份、恢复后重建库）。
pub fn seal_with_password(
    magic: &[u8; 8],
    vault: &Vault,
    dek: &[u8; KEY_LEN],
    password: &str,
    kdf: KdfParams,
) -> Result<Vec<u8>> {
    if password.is_empty() {
        return Err(VaultError::Validation("备份口令不能为空".into()));
    }
    let kek = derive_kek(password, &kdf)?;
    let mut prefix = Vec::new();
    prefix.extend_from_slice(magic);
    prefix.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    prefix.push(kdf.algo);
    prefix.extend_from_slice(&kdf.m_cost_kib.to_le_bytes());
    prefix.extend_from_slice(&kdf.t_cost.to_le_bytes());
    prefix.extend_from_slice(&kdf.p_cost.to_le_bytes());
    prefix.push(SALT_LEN as u8);
    prefix.extend_from_slice(&kdf.salt);
    let (wrap_nonce, wrapped_dek) = wrap_dek(&*kek, &prefix, dek)?;
    let verifier = compute_verifier(dek);
    build(
        magic,
        vault,
        dek,
        &kdf,
        &wrap_nonce,
        &wrapped_dek,
        &verifier,
    )
}

/// 供备份模块调用：打开 `.svbak` 容器。
pub(crate) fn open_backup_container(
    bytes: &[u8],
    password: &str,
) -> Result<(UnlockedVault, ContainerInfo)> {
    let (unlocked, parsed) = open_container(bytes, &BACKUP_MAGIC, password)?;
    Ok((unlocked, parsed.info))
}

/// 快速测试参数（仅在测试中使用，绝不用于生产）。
#[cfg(test)]
pub fn test_kdf() -> KdfParams {
    KdfParams::new(8 * 1024, 1, 1, random_array().unwrap()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SystemType, MAX_SYSTEM_NOTES};
    use uuid::Uuid;

    #[test]
    fn create_unlock_roundtrip() {
        let kdf = test_kdf();
        let (bytes, unlocked) = create("correct horse battery", "我的密码库", kdf, 100).unwrap();
        assert!(bytes.len() > 100);
        let opened = unlock(&bytes, "correct horse battery").unwrap();
        assert_eq!(opened.vault.name, "我的密码库");
        assert_eq!(opened.vault.created_at, 100);
        assert_eq!(opened.vault.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn wrong_password_is_rejected() {
        let (bytes, _) = create("correct horse battery", "库", test_kdf(), 0).unwrap();
        match unlock(&bytes, "wrong password") {
            Err(VaultError::WrongPassword) => {}
            other => panic!("expected WrongPassword, got {:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn plaintext_never_appears_in_file() {
        let (mut bytes, unlocked) = create("master", "库", test_kdf(), 0).unwrap();
        let mut vault = unlocked.vault.clone();
        vault.systems.push(crate::model::System {
            id: Uuid::new_v4(),
            name: "订单库 MySQL".into(),
            system_type: SystemType::Database,
            notes: "MAGIC-NOTE-9f3a".into(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![],
        });
        let mut u = unlocked;
        u.vault = vault;
        bytes = u.serialize().unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for needle in ["订单库 MySQL", "MAGIC-NOTE-9f3a", "correct horse"] {
            assert!(!text.contains(needle), "明文泄露: {}", needle);
        }
    }

    #[test]
    fn tampering_any_region_is_detected() {
        let (bytes, _) = create("master", "库", test_kdf(), 0).unwrap();
        let positions = [0usize, 8, 10, 20, 45, 60, 130, bytes.len() / 2, bytes.len() - 40];
        for pos in positions {
            let mut b = bytes.clone();
            b[pos] ^= 0x01;
            match unlock(&b, "master") {
                Ok(_) => panic!("篡改位置 {} 未被拒绝", pos),
                Err(VaultError::ChecksumMismatch)
                | Err(VaultError::Corrupt(_))
                | Err(VaultError::BadMagic)
                | Err(VaultError::UnsupportedVersion(_))
                | Err(VaultError::InvalidKdfParams) => {}
                Err(e) => panic!("位置 {} 返回了意外错误: {}", pos, e),
            }
        }
    }

    #[test]
    fn truncation_is_detected() {
        let (bytes, _) = create("master", "库", test_kdf(), 0).unwrap();
        for cut in [0usize, 5, 39, 100, bytes.len() - 1] {
            let b = &bytes[..cut];
            assert!(unlock(b, "master").is_err(), "截断 {} 字节未被拒绝", cut);
        }
    }

    #[test]
    fn unauthenticated_checksum_recompute_still_fails_aead() {
        // 攻击者重算未加密的 SHA-256 校验和，也不能绕过 AEAD 认证。
        let (mut bytes, _) = create("master", "库", test_kdf(), 0).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0x80;
        let len = bytes.len();
        let new_sum = sha256(&bytes[..len - 32]);
        bytes[len - 32..].copy_from_slice(&new_sum);
        assert!(matches!(
            unlock(&bytes, "master"),
            Err(VaultError::Corrupt(_)) | Err(VaultError::Decrypt)
        ));
    }

    #[test]
    fn save_preserves_password_seals() {
        let (_, mut unlocked) = create("master", "库", test_kdf(), 0).unwrap();
        let bytes1 = unlocked.serialize().unwrap();
        unlocked.vault.updated_at = 99;
        let bytes2 = unlocked.serialize().unwrap();
        assert_ne!(bytes1, bytes2);
        let opened = unlock(&bytes2, "master").unwrap();
        assert_eq!(opened.vault.updated_at, 99);
    }

    #[test]
    fn change_password_invalidates_old() {
        let (bytes, _) = create("old-master", "库", test_kdf(), 0).unwrap();
        let (new_bytes, _) =
            change_password(&bytes, "old-master", "new-master", test_kdf()).unwrap();
        assert!(matches!(
            unlock(&new_bytes, "old-master"),
            Err(VaultError::WrongPassword)
        ));
        assert!(unlock(&new_bytes, "new-master").is_ok());
    }

    #[test]
    fn rejects_oversized_system_notes_before_write() {
        let (_, mut u) = create("master", "库", test_kdf(), 0).unwrap();
        u.vault.systems.push(crate::model::System {
            id: Uuid::new_v4(),
            name: "系统".into(),
            system_type: SystemType::Other,
            notes: "x".repeat(MAX_SYSTEM_NOTES + 1),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![],
        });
        assert!(u.serialize().is_err());
    }

    #[test]
    fn payload_ciphertext_differs_each_save_due_to_nonce() {
        let (_, unlocked) = create("master", "库", test_kdf(), 0).unwrap();
        let a = unlocked.serialize().unwrap();
        let b = unlocked.serialize().unwrap();
        let len = a.len();
        assert_ne!(a[len - 40..len - 32], b[len - 40..len - 32]);
    }
}
