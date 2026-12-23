use std::path::Path;
use std::time::Instant;

use stillvault_core::backup;
use stillvault_core::crypto::{random_array, KdfParams};
use stillvault_core::format;
use stillvault_core::import::{
    apply, auto_map, parse_text, plan, DuplicatePolicy, ImportOptions, ImportTarget,
};
use stillvault_core::model::{
    Account, EnvPreset, Environment, System, SystemType, Vault,
};
use stillvault_core::search::{search, SearchScope};
use stillvault_core::secrets::{open_password, seal_password};
use stillvault_core::store::VaultStore;
use uuid::Uuid;

fn kdf() -> KdfParams {
    KdfParams::new(8 * 1024, 1, 1, random_array().unwrap()).unwrap()
}

fn add_account(vault: &mut Vault, dek: &[u8; 32], env_id: Uuid, user: &str, pw: &str) {
    let id = Uuid::new_v4();
    let now = stillvault_core::model::now_unix();
    vault
        .find_environment_mut(env_id)
        .unwrap()
        .accounts
        .push(Account {
            id,
            username: user.into(),
            role: "应用读写".into(),
            service_name: String::new(),
            password: seal_password(dek, id, pw).unwrap(),
            url: "db.internal".into(),
            port: Some(3306),
            notes: "仅内网".into(),
            strength: stillvault_core::generator::estimate_strength(pw),
            password_updated_at: now,
            created_at: now,
            updated_at: now,
        });
}

fn seed(u: &mut format::UnlockedVault) {
    let dek = *u.dek;
    let sid = Uuid::new_v4();
    let eid = Uuid::new_v4();
    u.vault.systems.push(System {
        id: sid,
        name: "订单库 MySQL".into(),
        system_type: SystemType::Database,
        notes: "核心交易库".into(),
        sort_order: 1,
        created_at: 0,
        updated_at: 0,
        environments: vec![Environment {
            id: eid,
            name: "生产".into(),
            preset: EnvPreset::Production,
            host: "db.internal:3306".into(),
            notes: "仅白名单".into(),
            sort_order: 1,
            accounts: Vec::new(),
        }],
    });
    add_account(&mut u.vault, &dek, eid, "app_rw", "Prod-Secret-2026!");
    add_account(&mut u.vault, &dek, eid, "app_ro", "Prod-Readonly-2026!");
}

fn assert_no_plaintext(path: &Path, needles: &[&str]) {
    let bytes = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    for n in needles {
        assert!(!text.contains(n), "文件 {} 中发现明文 {}", path.display(), n);
    }
}

#[test]
fn end_to_end_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let master = "Master-Pass-2026!";
    let (_, mut unlocked) = format::create(master, "我的密码库", kdf(), 100).unwrap();
    seed(&mut unlocked);
    let bytes = unlocked.serialize().unwrap();
    let store = VaultStore::new(&path);
    store.write_new(&bytes).unwrap();
    assert_no_plaintext(
        &path,
        &["订单库", "app_rw", "Prod-Secret-2026!", "仅内网", master],
    );

    let reopened = format::unlock(&store.read().unwrap(), master).unwrap();
    assert_eq!(reopened.vault.counts().accounts, 2);
    let acc = reopened
        .vault
        .systems[0]
        .environments[0]
        .accounts
        .iter()
        .find(|a| a.username == "app_rw")
        .unwrap();
    assert_eq!(
        open_password(&reopened.dek, acc.id, &acc.password)
            .unwrap()
            .as_str(),
        "Prod-Secret-2026!"
    );

    assert!(matches!(
        format::unlock(&store.read().unwrap(), "wrong"),
        Err(stillvault_core::VaultError::WrongPassword)
    ));

    let results = search(&reopened.vault, "订单", SearchScope::All);
    assert!(results.total > 0);
    let pwd_search = search(&reopened.vault, "Prod-Secret", SearchScope::All);
    assert_eq!(pwd_search.total, 0);

    // 加密导出 → 覆盖恢复 → 保存 → 重新打开
    let backup_path = dir.path().join("export.svbak");
    let backup_pass = "Backup-Pass-2026!";
    let info = backup::export(&reopened, &backup_path, backup_pass, kdf()).unwrap();
    assert!(info.size > 0);
    assert_no_plaintext(
        &backup_path,
        &["订单库", "app_rw", "Prod-Secret-2026!", master, backup_pass],
    );
    let opened = backup::open(&backup_path, backup_pass).unwrap();
    assert_eq!(opened.preview.counts.accounts, 2);

    let (_, mut target) = format::create("Target-Pass-2026!", "目标库", kdf(), 0).unwrap();
    backup::adopt(opened, &mut target, 500).unwrap();
    target.vault.updated_at = 500;
    let target_bytes = target.serialize().unwrap();
    let target_path = dir.path().join("target.svvault");
    VaultStore::new(&target_path)
        .write_new(&target_bytes)
        .unwrap();
    let target_open = format::unlock(&target_bytes, "Target-Pass-2026!").unwrap();
    let a = &target_open.vault.systems[0].environments[0].accounts[0];
    assert_eq!(
        open_password(&target_open.dek, a.id, &a.password)
            .unwrap()
            .as_str(),
        "Prod-Secret-2026!"
    );

    // 修改主密码
    let (changed, _) =
        format::change_password(&target_bytes, "Target-Pass-2026!", "New-Target-Pass-2026!", kdf())
            .unwrap();
    assert!(matches!(
        format::unlock(&changed, "Target-Pass-2026!"),
        Err(stillvault_core::VaultError::WrongPassword)
    ));
    assert_eq!(
        format::unlock(&changed, "New-Target-Pass-2026!")
            .unwrap()
            .vault
            .counts()
            .accounts,
        2
    );
}

#[test]
fn rolling_backup_can_be_opened_as_backup_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let store = VaultStore::new(&path);
    let master = "Master-Pass-2026!";
    let (_, mut u) = format::create(master, "库", kdf(), 0).unwrap();
    seed(&mut u);
    store.write_new(&u.serialize().unwrap()).unwrap();
    // 再保存一次，生成 bak1
    u.vault.updated_at += 1;
    store.write(&u.serialize().unwrap(), "保存").unwrap();
    assert_eq!(store.backups().len(), 1);
    let opened = backup::open(&store.backup_path(1), master).unwrap();
    assert_eq!(opened.preview.counts.accounts, 2);
    assert_eq!(opened.preview.counts.systems, 1);
}

#[test]
fn csv_import_persists_encrypted_and_is_searchable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let master = "Master-Pass-2026!";
    let (_, mut u) = format::create(master, "库", kdf(), 0).unwrap();
    let csv = "系统,环境,用户名,密码,地址,端口,备注,角色\n\
               新系统,生产,ops,Ops#Secret-2026,host.internal,22,跳板机,运维\n\
               新系统,测试,qa,Qa#Secret-2026,host.internal,22,测试账号,测试\n";
    let doc = parse_text(csv, "UTF-8").unwrap();
    let options = ImportOptions {
        mapping: auto_map(&doc.headers),
        duplicate_policy: DuplicatePolicy::Skip,
        target: ImportTarget::CsvHierarchy,
    };
    let p = plan(&u.vault, &doc, &options).unwrap();
    assert_eq!(p.errors.len(), 0);
    let result = apply(&mut u.vault, &u.dek, p, &options, 10).unwrap();
    assert_eq!(result.added_accounts, 2);
    assert_eq!(result.added_systems, 1);
    let bytes = u.serialize().unwrap();
    let store = VaultStore::new(&path);
    store.write_new(&bytes).unwrap();
    assert_no_plaintext(&path, &["新系统", "ops", "Ops#Secret-2026"]);

    let reopened = format::unlock(&store.read().unwrap(), master).unwrap();
    let results = search(&reopened.vault, "跳板", SearchScope::All);
    assert_eq!(results.total, 1);
    let acc = &reopened.vault.systems[0].environments[0].accounts[0];
    assert_eq!(
        open_password(&reopened.dek, acc.id, &acc.password)
            .unwrap()
            .as_str(),
        "Ops#Secret-2026"
    );
}

#[test]
fn two_writer_locks_are_exclusive_and_released() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let store = VaultStore::new(&path);
    let (_, u) = format::create("Master-Pass-2026!", "库", kdf(), 0).unwrap();
    store.write_new(&u.serialize().unwrap()).unwrap();
    let lock = store.try_lock().unwrap();
    assert!(VaultStore::new(&path).try_lock().is_err());
    drop(lock);
    assert!(VaultStore::new(&path).try_lock().is_ok());
}

#[test]
fn two_thousand_accounts_roundtrip_within_budget() {
    let mut u = format::create("Master-Pass-2026!", "大库", kdf(), 0)
        .unwrap()
        .1;
    let dek = *u.dek;
    for s in 0..100 {
        let sid = Uuid::new_v4();
        let mut sys = System {
            id: sid,
            name: format!("系统{:03}", s),
            system_type: SystemType::Website,
            notes: String::new(),
            sort_order: s,
            created_at: 0,
            updated_at: 0,
            environments: Vec::new(),
        };
        let mut env_ids = Vec::new();
        for e in 0..2 {
            let eid = Uuid::new_v4();
            env_ids.push(eid);
            sys.environments.push(Environment {
                id: eid,
                name: format!("环境{}", e),
                preset: EnvPreset::Custom,
                host: "host.internal".into(),
                notes: String::new(),
                sort_order: e,
                accounts: Vec::new(),
            });
        }
        u.vault.systems.push(sys);
        for (e, eid) in env_ids.into_iter().enumerate() {
            for a in 0..10 {
                add_account(
                    &mut u.vault,
                    &dek,
                    eid,
                    &format!("user_{}_{}", e, a),
                    &format!("Auto-Pass-{}-{}-{}", s, e, a),
                );
            }
        }
    }
    assert_eq!(u.vault.counts().accounts, 2000);
    let start = Instant::now();
    let bytes = u.serialize().unwrap();
    let unlocked = format::unlock(&bytes, "Master-Pass-2026!").unwrap();
    let elapsed = start.elapsed();
    assert_eq!(unlocked.vault.counts().accounts, 2000);
    assert!(
        elapsed.as_secs_f32() < 5.0,
        "2000 条读写耗时 {:?}",
        elapsed
    );
    let s = Instant::now();
    let r = search(&unlocked.vault, "user_1_5", SearchScope::Account);
    assert_eq!(r.total, 100);
    assert!(s.elapsed().as_millis() < 100);
}

#[test]
fn tampered_store_write_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let store = VaultStore::new(&path);
    let (_, u) = format::create("Master-Pass-2026!", "库", kdf(), 0).unwrap();
    let good = u.serialize().unwrap();
    store.write_new(&good).unwrap();
    let mut bad = good.clone();
    let pos = bad.len() - 40;
    bad[pos] ^= 0x20;
    assert!(store.write(&bad, "测试").is_err());
    assert_eq!(store.read().unwrap(), good);
}
