use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{aead_open, aead_seal, random_array, subkey, KEY_LEN, NONCE_LEN, TAG_LEN};
use crate::error::{Result, VaultError};

const SECRET_INFO: &[u8] = b"stillvault-secret-v1";
const PASSWORD_AAD_LABEL: &[u8] = b"stillvault-account-v1";

/// 单个账号密码的密文。外层库载荷已经过 AEAD 加密，这里再做一层用途隔离的
/// 条目级加密：解锁后仅按需解密被查看/复制的密码，避免全库明文常驻。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SealedSecret {
    /// 密文格式版本
    #[serde(default = "default_secret_version")]
    pub v: u8,
    pub nonce: String,
    pub ct: String,
}

fn default_secret_version() -> u8 {
    1
}

impl SealedSecret {
    pub fn empty() -> Self {
        Self {
            v: 1,
            nonce: String::new(),
            ct: String::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ct.is_empty() || self.nonce.is_empty()
    }

    pub fn validate(&self) -> Result<()> {
        if self.v != 1 {
            return Err(VaultError::InvalidVault(
                "账号密码密文版本不受支持".to_string(),
            ));
        }
        if self.is_empty() {
            return Err(VaultError::InvalidVault("账号密码密文为空".to_string()));
        }
        let nonce = B64
            .decode(&self.nonce)
            .map_err(|_| VaultError::InvalidVault("密码 nonce 编码损坏".to_string()))?;
        if nonce.len() != NONCE_LEN {
            return Err(VaultError::InvalidVault("密码 nonce 长度异常".to_string()));
        }
        let ct = B64
            .decode(&self.ct)
            .map_err(|_| VaultError::InvalidVault("密码密文编码损坏".to_string()))?;
        if ct.len() < TAG_LEN + 1 {
            return Err(VaultError::InvalidVault("密码密文长度异常".to_string()));
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn dummy() -> Self {
        Self {
            v: 1,
            nonce: B64.encode([3u8; NONCE_LEN]),
            ct: B64.encode([5u8; TAG_LEN + 4]),
        }
    }
}

fn password_aad(account_id: Uuid) -> Vec<u8> {
    let mut aad = Vec::with_capacity(PASSWORD_AAD_LABEL.len() + 16);
    aad.extend_from_slice(PASSWORD_AAD_LABEL);
    aad.extend_from_slice(account_id.as_bytes());
    aad
}

pub fn seal_password(
    dek: &[u8; KEY_LEN],
    account_id: Uuid,
    password: &str,
) -> Result<SealedSecret> {
    if password.chars().count() > crate::model::MAX_PASSWORD {
        return Err(VaultError::Validation(
            "密码超过 4096 个字符上限".to_string(),
        ));
    }
    let key = subkey(dek, SECRET_INFO);
    let nonce = random_array::<NONCE_LEN>()?;
    let ct = aead_seal(key.as_ref(), &nonce, &password_aad(account_id), password.as_bytes())?;
    Ok(SealedSecret {
        v: 1,
        nonce: B64.encode(nonce),
        ct: B64.encode(ct),
    })
}

/// 仅在需要显示或复制时调用。返回的字符串在释放时清零。
pub fn open_password(
    dek: &[u8; KEY_LEN],
    account_id: Uuid,
    sealed: &SealedSecret,
) -> Result<Zeroizing<String>> {
    sealed.validate()?;
    let key = subkey(dek, SECRET_INFO);
    let nonce: [u8; NONCE_LEN] = B64
        .decode(&sealed.nonce)
        .map_err(|_| VaultError::Decrypt)?
        .try_into()
        .map_err(|_| VaultError::Decrypt)?;
    let ct = B64.decode(&sealed.ct).map_err(|_| VaultError::Decrypt)?;
    let mut plain = Zeroizing::new(aead_open(
        key.as_ref(),
        &nonce,
        &password_aad(account_id),
        &ct,
    )?);
    let text = std::str::from_utf8(&plain)
        .map_err(|_| VaultError::Decrypt)?
        .to_owned();
    // 立即清空字节缓冲；返回的字符串由 Zeroizing 托管。
    plain.clear();
    Ok(Zeroizing::new(text))
}

/// 将一条密码从旧 DEK 迁移到新 DEK（合并备份时使用）。
pub fn reseal_password(
    old_dek: &[u8; KEY_LEN],
    old_account_id: Uuid,
    sealed: &SealedSecret,
    new_dek: &[u8; KEY_LEN],
    new_account_id: Uuid,
) -> Result<SealedSecret> {
    let plain = open_password(old_dek, old_account_id, sealed)?;
    seal_password(new_dek, new_account_id, &plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip_and_zeroize() {
        let dek = [42u8; KEY_LEN];
        let id = Uuid::new_v4();
        let sealed = seal_password(&dek, id, "Jh4$wP8^nB3&yF6c").unwrap();
        assert!(!sealed.ct.contains("Jh4"));
        let opened = open_password(&dek, id, &sealed).unwrap();
        assert_eq!(opened.as_str(), "Jh4$wP8^nB3&yF6c");
    }

    #[test]
    fn password_is_bound_to_account_id() {
        let dek = [42u8; KEY_LEN];
        let id = Uuid::new_v4();
        let other = Uuid::new_v4();
        let sealed = seal_password(&dek, id, "secret").unwrap();
        assert!(open_password(&dek, other, &sealed).is_err());
    }

    #[test]
    fn tampered_secret_is_rejected() {
        let dek = [42u8; KEY_LEN];
        let id = Uuid::new_v4();
        let mut sealed = seal_password(&dek, id, "secret").unwrap();
        let mut bytes = B64.decode(&sealed.ct).unwrap();
        bytes[0] ^= 0xff;
        sealed.ct = B64.encode(bytes);
        assert!(open_password(&dek, id, &sealed).is_err());
    }

    #[test]
    fn reseal_moves_between_keys() {
        let old = [1u8; KEY_LEN];
        let new = [2u8; KEY_LEN];
        let old_id = Uuid::new_v4();
        let new_id = Uuid::new_v4();
        let sealed = seal_password(&old, old_id, "move-me").unwrap();
        let moved = reseal_password(&old, old_id, &sealed, &new, new_id).unwrap();
        assert_eq!(
            open_password(&new, new_id, &moved).unwrap().as_str(),
            "move-me"
        );
        assert!(open_password(&old, old_id, &moved).is_err());
    }

    #[test]
    fn empty_and_invalid_secret_validation() {
        assert!(SealedSecret::empty().validate().is_err());
        let bad = SealedSecret {
            v: 1,
            nonce: "AA==".into(),
            ct: "AA==".into(),
        };
        assert!(bad.validate().is_err());
    }
}
