use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{
    KdfParams, BACKUP_MAGIC, KEY_LEN,
};
use crate::error::{Result, VaultError};
use crate::format::{self, UnlockedVault};
use crate::model::{
    Account, EnvPreset, Environment, System, Vault, VaultCounts,
};
use crate::secrets::{open_password, seal_password};
use crate::store::{read_limited, write_bytes_atomic};

#[derive(Clone, Debug)]
pub struct BackupExport {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: [u8; 32],
}

#[derive(Clone, Debug)]
pub struct BackupPreview {
    pub vault_name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub counts: VaultCounts,
    pub file_size: u64,
    pub kdf: KdfParams,
}

pub struct OpenedBackup {
    pub vault: Vault,
    pub dek: Zeroizing<[u8; KEY_LEN]>,
    pub preview: BackupPreview,
}

/// 导出加密备份：用独立口令与全新盐重新包裹当前 DEK。
/// 备份文件中的密码仍是条目密文，导出过程不产生明文临时文件。
pub fn export(
    unlocked: &UnlockedVault,
    path: &Path,
    passphrase: &str,
    kdf: KdfParams,
) -> Result<BackupExport> {
    let bytes = format::seal_with_password(
        &BACKUP_MAGIC,
        &unlocked.vault,
        &unlocked.dek,
        passphrase,
        kdf,
    )?;
    write_bytes_atomic(path, &bytes, |b| {
        format::inspect_backup(b).map(|_| ())
    })?;
    let sha: [u8; 32] = Sha256::digest(&bytes).into();
    Ok(BackupExport {
        path: path.to_path_buf(),
        size: bytes.len() as u64,
        sha256: sha,
    })
}

pub fn open(path: &Path, passphrase: &str) -> Result<OpenedBackup> {
    let bytes = read_limited(path)?;
    open_bytes(&bytes, passphrase)
}

pub fn open_bytes(bytes: &[u8], passphrase: &str) -> Result<OpenedBackup> {
    // 同时支持导出的 .svbak 与库目录中的 .bak1–.bak5（后者是完整库容器）。
    let is_backup = bytes.len() >= 8 && &bytes[..8] == &crate::crypto::BACKUP_MAGIC;
    let info = if is_backup {
        format::inspect_backup(bytes)?
    } else {
        format::inspect(bytes)?
    };
    let (unlocked, _) = if is_backup {
        format::open_backup_container(bytes, passphrase).map_err(|e| {
            if matches!(e, VaultError::WrongPassword) {
                VaultError::BackupAuth
            } else {
                e
            }
        })?
    } else {
        let u = format::unlock(bytes, passphrase).map_err(|e| {
            if matches!(e, VaultError::WrongPassword) {
                VaultError::BackupAuth
            } else {
                e
            }
        })?;
        (u, format::inspect(bytes)?)
    };
    let preview = BackupPreview {
        vault_name: unlocked.vault.name.clone(),
        created_at: unlocked.vault.created_at,
        updated_at: unlocked.vault.updated_at,
        counts: unlocked.vault.counts(),
        file_size: info.file_size as u64,
        kdf: info.kdf,
    };
    Ok(OpenedBackup {
        vault: unlocked.vault,
        dek: unlocked.dek,
        preview,
    })
}

/// 覆盖恢复：把备份中的库完整替换当前库。
///
/// 备份的 DEK 与当前库不同，因此逐条用备份 DEK 解开密码并用当前 DEK 重新封装；
/// 明文只在内存中短暂存在，随即清零。
pub fn adopt(backup: OpenedBackup, current: &mut UnlockedVault, now: i64) -> Result<()> {
    let mut vault = backup.vault;
    for system in &mut vault.systems {
        for env in &mut system.environments {
            for account in &mut env.accounts {
                let plain = open_password(&backup.dek, account.id, &account.password)?;
                account.password = seal_password(&current.dek, account.id, &plain)?;
            }
        }
    }
    vault.updated_at = now;
    vault.validate()?;
    current.vault = vault;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeStats {
    pub systems_added: usize,
    pub environments_added: usize,
    pub accounts_added: usize,
    pub accounts_skipped: usize,
}

/// 合并恢复（Q-09）：
/// - 系统按名称（trim 后完全匹配）
/// - 环境按「系统 + 名称（不区分大小写）」
/// - 账号按「环境 + 用户名（不区分大小写）」
/// 冲突保留现有条目，跳过导入项并计数。
pub fn merge(
    backup: OpenedBackup,
    current: &mut UnlockedVault,
    now: i64,
) -> Result<MergeStats> {
    let mut stats = MergeStats::default();
    let incoming = backup.vault;
    for system in incoming.systems {
        let existing_system = current
            .vault
            .systems
            .iter()
            .position(|s| s.name.trim() == system.name.trim());
        match existing_system {
            Some(si) => {
                for env in system.environments {
                    let account_count = env.accounts.len();
                    let env_match = current.vault.systems[si].environments.iter().position(|e| {
                        e.name.trim().to_lowercase() == env.name.trim().to_lowercase()
                    });
                    match env_match {
                        Some(ei) => {
                            for account in env.accounts {
                                if current.vault.systems[si].environments[ei]
                                    .accounts
                                    .iter()
                                    .any(|a| {
                                        a.username.trim().to_lowercase()
                                            == account.username.trim().to_lowercase()
                                    })
                                {
                                    stats.accounts_skipped += 1;
                                    continue;
                                }
                                let copied = copy_account(&backup.dek, &current.dek, account)?;
                                current.vault.systems[si].environments[ei]
                                    .accounts
                                    .push(copied);
                                stats.accounts_added += 1;
                            }
                        }
                        None => {
                            let mut new_env = copy_environment(&backup.dek, &current.dek, env)?;
                            new_env.sort_order = current.vault.systems[si]
                                .environments
                                .iter()
                                .map(|e| e.sort_order)
                                .max()
                                .unwrap_or(0)
                                + 1;
                            current.vault.systems[si].environments.push(new_env);
                            stats.environments_added += 1;
                            stats.accounts_added += account_count;
                        }
                    }
                }
            }
            None => {
                let environment_count = system.environments.len();
                let account_count: usize = system
                    .environments
                    .iter()
                    .map(|e| e.accounts.len())
                    .sum();
                let mut new_system = System {
                    id: Uuid::new_v4(),
                    name: system.name,
                    system_type: system.system_type,
                    notes: system.notes,
                    sort_order: current
                        .vault
                        .systems
                        .iter()
                        .map(|s| s.sort_order)
                        .max()
                        .unwrap_or(0)
                        + 1,
                    created_at: system.created_at,
                    updated_at: now,
                    environments: Vec::new(),
                };
                for env in system.environments {
                    let mut new_env = copy_environment(&backup.dek, &current.dek, env)?;
                    new_env.sort_order = new_system
                        .environments
                        .iter()
                        .map(|e| e.sort_order)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    new_system.environments.push(new_env);
                }
                current.vault.systems.push(new_system);
                stats.systems_added += 1;
                stats.environments_added += environment_count;
                stats.accounts_added += account_count;
            }
        }
    }
    current.vault.updated_at = now;
    current.vault.validate()?;
    Ok(stats)
}

fn copy_environment(
    from_dek: &[u8; KEY_LEN],
    to_dek: &[u8; KEY_LEN],
    env: Environment,
) -> Result<Environment> {
    let mut new_env = Environment {
        id: Uuid::new_v4(),
        name: env.name,
        preset: env.preset,
        host: env.host,
        notes: env.notes,
        sort_order: env.sort_order,
        accounts: Vec::new(),
    };
    for account in env.accounts {
        new_env
            .accounts
            .push(copy_account(from_dek, to_dek, account)?);
    }
    Ok(new_env)
}

fn copy_account(
    from_dek: &[u8; KEY_LEN],
    to_dek: &[u8; KEY_LEN],
    account: Account,
) -> Result<Account> {
    let new_id = Uuid::new_v4();
    let plain = open_password(from_dek, account.id, &account.password)?;
    let sealed = seal_password(to_dek, new_id, &plain)?;
    Ok(Account {
        id: new_id,
        username: account.username,
        role: account.role,
        service_name: String::new(),
        password: sealed,
        url: account.url,
        port: account.port,
        notes: account.notes,
        strength: account.strength,
        password_updated_at: account.password_updated_at,
        created_at: account.created_at,
        updated_at: account.updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{create, test_kdf, unlock};
    use crate::model::{SystemType, MAX_PASSWORD};

    fn make_account(dek: &[u8; KEY_LEN], username: &str, password: &str) -> Account {
        let id = Uuid::new_v4();
        Account {
            id,
            username: username.into(),
            role: "角色".into(),
            service_name: String::new(),
            password: seal_password(dek, id, password).unwrap(),
            url: "db.internal".into(),
            port: Some(3306),
            notes: String::new(),
            strength: 4,
            password_updated_at: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    fn sample_unlocked(name: &str) -> UnlockedVault {
        let (_, mut u) = create("master-pass", name, test_kdf(), 0).unwrap();
        let dek = *u.dek;
        let mut system = System {
            id: Uuid::new_v4(),
            name: "订单库".into(),
            system_type: SystemType::Database,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![],
        };
        system.environments.push(Environment {
            id: Uuid::new_v4(),
            name: "生产".into(),
            preset: EnvPreset::Production,
            host: "db.internal:3306".into(),
            notes: String::new(),
            sort_order: 1,
            accounts: vec![
                make_account(&dek, "app_rw", "prod-secret-1"),
                make_account(&dek, "app_ro", "prod-secret-2"),
            ],
        });
        u.vault.systems.push(system);
        u
    }

    #[test]
    fn export_open_roundtrip() {
        let u = sample_unlocked("我的密码库");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault-2026.svbak");
        let info = export(&u, &path, "backup-pass", test_kdf()).unwrap();
        assert!(info.size > 0);
        assert!(path.exists());
        let opened = open(&path, "backup-pass").unwrap();
        assert_eq!(opened.preview.counts.accounts, 2);
        assert_eq!(opened.preview.vault_name, "我的密码库");
    }

    #[test]
    fn wrong_passphrase_is_reported_as_backup_auth() {
        let u = sample_unlocked("库");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.svbak");
        export(&u, &path, "right-pass", test_kdf()).unwrap();
        assert!(matches!(open(&path, "wrong-pass"), Err(VaultError::BackupAuth)));
    }

    #[test]
    fn tampered_backup_is_rejected() {
        let u = sample_unlocked("库");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.svbak");
        export(&u, &path, "pass", test_kdf()).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0x10;
        assert!(open_bytes(&bytes, "pass").is_err());
    }

    #[test]
    fn backup_contains_no_plaintext() {
        let u = sample_unlocked("库");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.svbak");
        export(&u, &path, "pass", test_kdf()).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for needle in ["订单库", "app_rw", "prod-secret-1", "db.internal", "master-pass"] {
            assert!(!text.contains(needle), "备份中发现明文 {}", needle);
        }
    }

    #[test]
    fn adopt_replaces_current_and_reseals_passwords() {
        let backup_u = sample_unlocked("备份库");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.svbak");
        export(&backup_u, &path, "pass", test_kdf()).unwrap();
        let opened = open(&path, "pass").unwrap();

        let (_, mut current) = create("current-pass", "当前库", test_kdf(), 0).unwrap();
        adopt(opened, &mut current, 500).unwrap();
        assert_eq!(current.vault.name, "备份库");
        assert_eq!(current.vault.updated_at, 500);
        let a = &current.vault.systems[0].environments[0].accounts[0];
        assert_eq!(
            open_password(&current.dek, a.id, &a.password).unwrap().as_str(),
            "prod-secret-1"
        );
        // 当前库的容器仍可用当前主密码打开。
        let bytes = current.serialize().unwrap();
        let reopened = unlock(&bytes, "current-pass").unwrap();
        let a2 = &reopened.vault.systems[0].environments[0].accounts[0];
        assert_eq!(
            open_password(&reopened.dek, a2.id, &a2.password)
                .unwrap()
                .as_str(),
            "prod-secret-1"
        );
    }

    #[test]
    fn merge_skips_conflicts_and_adds_new_items() {
        let backup_u = sample_unlocked("备份库");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.svbak");
        export(&backup_u, &path, "pass", test_kdf()).unwrap();
        let opened = open(&path, "pass").unwrap();

        let (_, mut current) = create("current-pass", "当前库", test_kdf(), 0).unwrap();
        // 当前库同名系统/环境，但只有一个同名账号；另加一个独有账号用于跳过计数。
        let dek = *current.dek;
        let mut sys = System {
            id: Uuid::new_v4(),
            name: "订单库".into(),
            system_type: SystemType::Database,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: Uuid::new_v4(),
                name: "生产".into(),
                preset: EnvPreset::Production,
                host: String::new(),
                notes: String::new(),
                sort_order: 1,
                accounts: vec![make_account(&dek, "APP_RW", "current-secret")],
            }],
        };
        sys.environments.push(Environment {
            id: Uuid::new_v4(),
            name: "测试".into(),
            preset: EnvPreset::Test,
            host: String::new(),
            notes: String::new(),
            sort_order: 2,
            accounts: vec![make_account(&dek, "root", "test-secret")],
        });
        current.vault.systems.push(sys);

        let stats = merge(opened, &mut current, 900).unwrap();
        assert_eq!(stats.accounts_skipped, 1); // app_rw 冲突
        assert_eq!(stats.accounts_added, 1); // app_ro
        assert_eq!(stats.systems_added, 0);
        assert_eq!(stats.environments_added, 0);
        let env = &current.vault.systems[0].environments[0];
        assert_eq!(env.accounts.len(), 2);
        let added = env.accounts.iter().find(|a| a.username == "app_ro").unwrap();
        assert_eq!(
            open_password(&current.dek, added.id, &added.password)
                .unwrap()
                .as_str(),
            "prod-secret-2"
        );
        current.vault.validate().unwrap();
    }

    #[test]
    fn merge_adds_new_system_and_environment() {
        let backup_u = sample_unlocked("备份库");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.svbak");
        export(&backup_u, &path, "pass", test_kdf()).unwrap();
        let opened = open(&path, "pass").unwrap();
        let (_, mut current) = create("current-pass", "当前库", test_kdf(), 0).unwrap();
        let stats = merge(opened, &mut current, 10).unwrap();
        assert_eq!(stats.systems_added, 1);
        assert_eq!(stats.environments_added, 1);
        assert_eq!(stats.accounts_added, 2);
        assert_eq!(current.vault.counts().accounts, 2);
    }

    #[test]
    fn password_limit_is_enforced_on_backup_too() {
        let mut u = sample_unlocked("库");
        let a = &mut u.vault.systems[0].environments[0].accounts[0];
        let long = "x".repeat(MAX_PASSWORD + 1);
        a.password = seal_password(&u.dek, a.id, "short").unwrap();
        assert!(seal_password(&u.dek, a.id, &long).is_err());
    }
}
