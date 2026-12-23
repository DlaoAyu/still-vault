use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::{Result, VaultError};

pub const MAGIC: [u8; 8] = *b"STILLVLT";
pub const BACKUP_MAGIC: [u8; 8] = *b"STILLVBK";
pub const FORMAT_VERSION: u16 = 1;

pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const KEY_LEN: usize = 32;
pub const TAG_LEN: usize = 16;
pub const VERIFIER_LEN: usize = 32;

/// 默认 KDF 参数：Argon2id，46 MiB / 3 次迭代 / 1 并行度。
///
/// 峰值内存约 47 MiB（低于 PRD 的 64 MiB 上限），在基准机上解锁耗时约 0.3–1.0 s。
/// 参数随库存储，升级时可在新库或改密时提高，不影响旧库读取。
pub const DEFAULT_M_COST_KIB: u32 = 47_104;
pub const DEFAULT_T_COST: u32 = 3;
pub const DEFAULT_P_COST: u32 = 1;

pub const MIN_M_COST_KIB: u32 = 8 * 1024;
pub const MAX_M_COST_KIB: u32 = 1024 * 1024;
pub const MIN_T_COST: u32 = 1;
pub const MAX_T_COST: u32 = 10;
pub const MIN_P_COST: u32 = 1;
pub const MAX_P_COST: u32 = 8;

const VERIFIER_LABEL: &[u8] = b"stillvault-verifier-v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KdfParams {
    pub algo: u8,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub salt: [u8; SALT_LEN],
}

impl KdfParams {
    pub fn default_random() -> Result<Self> {
        Self::new(
            DEFAULT_M_COST_KIB,
            DEFAULT_T_COST,
            DEFAULT_P_COST,
            random_array::<SALT_LEN>()?,
        )
    }

    pub fn new(
        m_cost_kib: u32,
        t_cost: u32,
        p_cost: u32,
        salt: [u8; SALT_LEN],
    ) -> Result<Self> {
        let p = Self {
            algo: 1,
            m_cost_kib,
            t_cost,
            p_cost,
            salt,
        };
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<()> {
        if self.algo != 1
            || !(MIN_M_COST_KIB..=MAX_M_COST_KIB).contains(&self.m_cost_kib)
            || !(MIN_T_COST..=MAX_T_COST).contains(&self.t_cost)
            || !(MIN_P_COST..=MAX_P_COST).contains(&self.p_cost)
        {
            return Err(VaultError::InvalidKdfParams);
        }
        Ok(())
    }
}

pub fn random_bytes(len: usize) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; len];
    getrandom::getrandom(&mut buf).map_err(|_| VaultError::Random)?;
    Ok(buf)
}

pub fn random_array<const N: usize>() -> Result<[u8; N]> {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf).map_err(|_| VaultError::Random)?;
    Ok(buf)
}

/// 由主密码派生 256 位主密钥（KEK）。返回值在释放时清零。
pub fn derive_kek(password: &str, params: &KdfParams) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    params.validate()?;
    let argon_params = Params::new(
        params.m_cost_kib,
        params.t_cost,
        params.p_cost,
        Some(KEY_LEN),
    )
    .map_err(|_| VaultError::InvalidKdfParams)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(password.as_bytes(), &params.salt, key.as_mut())
        .map_err(|_| VaultError::InvalidKdfParams)?;
    Ok(key)
}

/// 从数据密钥派生用途隔离的子密钥（HKDF-SHA256）。
pub fn subkey(dek: &[u8; KEY_LEN], info: &[u8]) -> Zeroizing<[u8; KEY_LEN]> {
    let hk = Hkdf::<Sha256>::new(None, dek);
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    hk.expand(info, out.as_mut())
        .expect("32 字节输出长度固定合法");
    out
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

pub fn compute_verifier(dek: &[u8; KEY_LEN]) -> [u8; VERIFIER_LEN] {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(dek).expect("HMAC 接受任意长度密钥");
    mac.update(VERIFIER_LABEL);
    mac.finalize().into_bytes().into()
}

pub fn verify_verifier(dek: &[u8; KEY_LEN], expected: &[u8]) -> bool {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(dek).expect("HMAC 接受任意长度密钥");
    mac.update(VERIFIER_LABEL);
    mac.verify_slice(expected).is_ok()
}

pub fn aead_seal(
    key: &[u8],
    nonce: &[u8; NONCE_LEN],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| VaultError::Encrypt)?;
    cipher
        .encrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| VaultError::Encrypt)
}

pub fn aead_open(
    key: &[u8],
    nonce: &[u8; NONCE_LEN],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| VaultError::Decrypt)?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| VaultError::Decrypt)
}

pub fn wrap_dek(
    kek: &[u8; KEY_LEN],
    aad: &[u8],
    dek: &[u8; KEY_LEN],
) -> Result<([u8; NONCE_LEN], Vec<u8>)> {
    let nonce = random_array::<NONCE_LEN>()?;
    let wrapped = aead_seal(kek, &nonce, aad, dek)?;
    Ok((nonce, wrapped))
}

pub fn unwrap_dek(
    kek: &[u8; KEY_LEN],
    aad: &[u8],
    nonce: &[u8; NONCE_LEN],
    wrapped: &[u8],
) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    if wrapped.len() != KEY_LEN + TAG_LEN {
        return Err(VaultError::Corrupt("数据密钥长度异常"));
    }
    let plain = aead_open(kek, nonce, aad, wrapped)?;
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    key.copy_from_slice(&plain);
    Ok(key)
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast_params() -> KdfParams {
        KdfParams::new(8 * 1024, 1, 1, random_array().unwrap()).unwrap()
    }

    #[test]
    fn kdf_is_deterministic_and_salted() {
        let p1 = fast_params();
        let p2 = fast_params();
        let k1 = derive_kek("correct horse battery staple", &p1).unwrap();
        let k1b = derive_kek("correct horse battery staple", &p1).unwrap();
        let k2 = derive_kek("correct horse battery staple", &p2).unwrap();
        assert_eq!(*k1, *k1b);
        assert_ne!(*k1, *k2);
        assert_ne!(p1.salt, p2.salt);
    }

    #[test]
    fn rejects_out_of_range_kdf_params() {
        assert!(KdfParams::new(1, 1, 1, [7u8; SALT_LEN]).is_err());
        assert!(KdfParams::new(8 * 1024, 0, 1, [7u8; SALT_LEN]).is_err());
        assert!(KdfParams::new(8 * 1024, 1, 0, [7u8; SALT_LEN]).is_err());
        assert!(KdfParams::new(MAX_M_COST_KIB + 1, 1, 1, [7u8; SALT_LEN]).is_err());
    }

    #[test]
    fn dek_wrap_roundtrip_and_wrong_key_fails() {
        let p = fast_params();
        let kek = derive_kek("master-password", &p).unwrap();
        let dek = Zeroizing::new(random_array::<KEY_LEN>().unwrap());
        let aad = b"header-aad";
        let (nonce, wrapped) = wrap_dek(&kek, aad, &dek).unwrap();
        let opened = unwrap_dek(&kek, aad, &nonce, &wrapped).unwrap();
        assert_eq!(*opened, *dek);

        assert!(unwrap_dek(&kek, b"other-aad", &nonce, &wrapped).is_err());
        let wrong = derive_kek("wrong-password", &p).unwrap();
        assert!(unwrap_dek(&wrong, aad, &nonce, &wrapped).is_err());

        let mut tampered = wrapped.clone();
        tampered[0] ^= 1;
        assert!(unwrap_dek(&kek, aad, &nonce, &tampered).is_err());
    }

    #[test]
    fn aead_detects_bitflip() {
        let key = random_array::<KEY_LEN>().unwrap();
        let nonce = random_array::<NONCE_LEN>().unwrap();
        let mut ct = aead_seal(&key, &nonce, b"aad", b"secret payload").unwrap();
        assert!(aead_open(&key, &nonce, b"aad", &ct).is_ok());
        ct[3] ^= 0x40;
        assert!(aead_open(&key, &nonce, b"aad", &ct).is_err());
    }

    #[test]
    fn verifier_roundtrip() {
        let dek = random_array::<KEY_LEN>().unwrap();
        let v = compute_verifier(&dek);
        assert!(verify_verifier(&dek, &v));
        let other = random_array::<KEY_LEN>().unwrap();
        assert!(!verify_verifier(&other, &v));
    }

    #[test]
    fn subkeys_are_separated() {
        let dek = [9u8; KEY_LEN];
        let a = subkey(&dek, b"stillvault-payload-v1");
        let b = subkey(&dek, b"stillvault-secret-v1");
        assert_ne!(*a, *b);
    }
}
