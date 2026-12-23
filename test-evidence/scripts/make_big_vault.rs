//! 生成用于性能测试的大库：500 系统 / 2000 账号，默认 KDF 参数（Argon2id 46 MiB）。
//! 用法：make_big_vault <输出路径> <主密码>

use std::time::Instant;

use stillvault_core::crypto::KdfParams;
use stillvault_core::format;
use stillvault_core::model::{Account, EnvPreset, Environment, System, SystemType};
use stillvault_core::secrets::seal_password;
use stillvault_core::store::VaultStore;
use uuid::Uuid;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("需要输出路径");
    let master = args.next().expect("需要主密码");

    let t0 = Instant::now();
    let kdf = KdfParams::default_random().unwrap();
    let (_, mut u) = format::create(&master, "性能测试库", kdf, stillvault_core::model::now_unix())
        .unwrap();
    let dek = *u.dek;
    let now = stillvault_core::model::now_unix();
    for s in 0..500 {
        let mut sys = System {
            id: Uuid::new_v4(),
            name: format!("业务系统 {:03}", s),
            system_type: if s % 2 == 0 {
                SystemType::Database
            } else {
                SystemType::Website
            },
            notes: format!("性能测试系统 {} 的备注", s),
            sort_order: s as i64 + 1,
            created_at: now,
            updated_at: now,
            environments: Vec::new(),
        };
        for e in 0..4 {
            let mut env = Environment {
                id: Uuid::new_v4(),
                name: format!("环境{}", e),
                preset: match e {
                    0 => EnvPreset::Production,
                    1 => EnvPreset::Test,
                    2 => EnvPreset::Development,
                    _ => EnvPreset::Custom,
                },
                host: format!("host-{}-{}.internal", s, e),
                notes: String::new(),
                sort_order: e as i64 + 1,
                accounts: Vec::new(),
            };
            let aid = Uuid::new_v4();
            env.accounts.push(Account {
                id: aid,
                username: format!("user_{}_{}", s, e),
                role: "性能测试角色".into(),
                password: seal_password(&dek, aid, &format!("Perf-Pass-{}-{}!", s, e)).unwrap(),
                url: format!("host-{}-{}.internal", s, e),
                port: Some(3306),
                notes: "性能测试账号备注".into(),
                strength: 3,
                password_updated_at: now,
                created_at: now,
                updated_at: now,
            });
            sys.environments.push(env);
        }
        u.vault.systems.push(sys);
    }
    let bytes = u.serialize().unwrap();
    VaultStore::new(&path).write_new(&bytes).unwrap();
    println!(
        "created path={} systems={} accounts={} bytes={} elapsed_ms={}",
        path,
        u.vault.counts().systems,
        u.vault.counts().accounts,
        bytes.len(),
        t0.elapsed().as_millis()
    );
}
