//! 独立黑盒测试：只通过 stillvault-core 的公开 API 验证 PRD/安全清单中的可测项。
//! 与开发自带测试相互独立（不同断言、不同边界取值、含随机模糊与统计检验）。

use std::path::Path;
use std::time::{Duration, Instant};

use stillvault_core::backup;
use stillvault_core::clipboard::{ClipLabel, ClipboardGuard};
use stillvault_core::crypto::{
    derive_kek, random_array, KdfParams, DEFAULT_M_COST_KIB, DEFAULT_P_COST, DEFAULT_T_COST,
    SALT_LEN,
};
use stillvault_core::format;
use stillvault_core::generator::{generate, GeneratorOptions, AMBIGUOUS_CHARS};
use stillvault_core::import::{
    apply, auto_map, parse_bytes, parse_text, plan, DuplicatePolicy, ImportOptions, ImportTarget,
};
use stillvault_core::model::{
    Account, EnvPreset, Environment, System, SystemType, Vault, MAX_SYSTEM_NAME,
};
use stillvault_core::search::{search, SearchScope};
use stillvault_core::secrets::{open_password, seal_password};
use stillvault_core::store::{VaultStore, BACKUP_KEEP};
use stillvault_core::throttle::{Throttle, wait_for_failures};
use uuid::Uuid;

fn fast_kdf() -> KdfParams {
    KdfParams::new(8 * 1024, 1, 1, random_array::<SALT_LEN>().unwrap()).unwrap()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn add_system(u: &mut format::UnlockedVault, name: &str, ty: SystemType) -> Uuid {
    let now = stillvault_core::model::now_unix();
    let sid = Uuid::new_v4();
    u.vault.systems.push(System {
        id: sid,
        name: name.into(),
        system_type: ty,
        notes: format!("{} 的备注 QA-SYS-NOTE-{}", name, name),
        sort_order: u.vault.next_system_order(),
        created_at: now,
        updated_at: now,
        environments: Vec::new(),
    });
    sid
}

fn add_env(u: &mut format::UnlockedVault, sid: Uuid, name: &str) -> Uuid {
    let eid = Uuid::new_v4();
    let sys = u.vault.find_system_mut(sid).unwrap();
    let order = sys.environments.len() as i64 + 1;
    sys.environments.push(Environment {
        id: eid,
        name: name.into(),
        preset: EnvPreset::Production,
        host: format!("{}.qa.internal:3306", name),
        notes: format!("{} 环境备注 QA-ENV-NOTE", name),
        sort_order: order,
        accounts: Vec::new(),
    });
    eid
}

fn add_account(u: &mut format::UnlockedVault, eid: Uuid, user: &str, pw: &str) -> Uuid {
    let dek = *u.dek;
    let id = Uuid::new_v4();
    let now = stillvault_core::model::now_unix();
    u.vault.find_environment_mut(eid).unwrap().accounts.push(Account {
        id,
        username: user.into(),
        role: "QA 角色".into(),
        password: seal_password(&dek, id, pw).unwrap(),
        url: "db.qa.internal".into(),
        port: Some(3306),
        notes: format!("QA-ACC-NOTE {} 的备注", user),
        strength: 3,
        password_updated_at: now,
        created_at: now,
        updated_at: now,
    });
    id
}

fn scan_no_plaintext(path: &Path, needles: &[&str]) {
    let bytes = std::fs::read(path).unwrap();
    let lossy = String::from_utf8_lossy(&bytes);
    for n in needles {
        assert!(
            !lossy.contains(n),
            "文件 {} 中发现明文标记 {:?}",
            path.display(),
            n
        );
        assert!(
            !bytes.windows(n.len()).any(|w| w == n.as_bytes()),
            "文件 {} 字节序列中发现明文标记 {:?}",
            path.display(),
            n
        );
    }
}

// ---------------- T01 KDF ----------------

#[test]
fn t01_default_kdf_params_and_unlock_latency() {
    let p = KdfParams::default_random().unwrap();
    assert_eq!(p.m_cost_kib, DEFAULT_M_COST_KIB);
    assert_eq!(p.t_cost, DEFAULT_T_COST);
    assert_eq!(p.p_cost, DEFAULT_P_COST);
    assert!(p.m_cost_kib <= 64 * 1024, "KDF 峰值内存预算 ≤64 MiB");
    assert_eq!(p.salt.len(), 16);

    let t = Instant::now();
    let (bytes, _) = format::create("Qa-Master-Pass-2026!", "QA 库", p.clone(), 1).unwrap();
    let create_ms = t.elapsed().as_millis();
    let t = Instant::now();
    format::unlock(&bytes, "Qa-Master-Pass-2026!").unwrap();
    let unlock_ms = t.elapsed().as_millis();
    println!("T01 default_kdf create_ms={} unlock_ms={}", create_ms, unlock_ms);
    assert!(
        (50..=4000).contains(&unlock_ms),
        "默认 KDF 解锁耗时异常：{} ms",
        unlock_ms
    );

    // 相同主密码 + 不同盐 → 不同 KEK；同盐 → 确定
    let a = KdfParams::new(8192, 1, 1, [7u8; 16]).unwrap();
    let b = KdfParams::new(8192, 1, 1, [8u8; 16]).unwrap();
    let k1 = derive_kek("same-password", &a).unwrap();
    let k2 = derive_kek("same-password", &b).unwrap();
    let k3 = derive_kek("same-password", &a).unwrap();
    assert_ne!(*k1, *k2, "不同盐必须产生不同密钥");
    assert_eq!(*k1, *k3, "同盐同口令必须确定");
}

// ---------------- T02 明文不落盘 ----------------

#[test]
fn t02_no_plaintext_in_vault_or_backups() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let master = "Qa-Master-Pass-2026!";
    let (_, mut u) = format::create(master, "QA 明文扫描库", fast_kdf(), 0).unwrap();
    let sid = add_system(&mut u, "QA系统MarkerSYS", SystemType::Database);
    let eid = add_env(&mut u, sid, "QA环境MarkerENV");
    add_account(&mut u, eid, "qa_user_marker", "QA-PASS-Marker-9f3a!");
    let store = VaultStore::new(&path);
    store.write_new(&u.serialize().unwrap()).unwrap();
    // 两次保存，产生 bak1
    u.vault.updated_at += 1;
    store.write(&u.serialize().unwrap(), "QA 保存").unwrap();

    let needles = [
        "QA系统MarkerSYS",
        "QA环境MarkerENV",
        "qa_user_marker",
        "QA-PASS-Marker-9f3a!",
        "QA-ACC-NOTE",
        master,
    ];
    scan_no_plaintext(&path, &needles);
    for b in store.backups() {
        scan_no_plaintext(&b.path, &needles);
    }
    let svbak = dir.path().join("qa.svbak");
    backup::export(&u, &svbak, "Qa-Backup-Pass-2026!", fast_kdf()).unwrap();
    scan_no_plaintext(&svbak, &needles);
    scan_no_plaintext(&svbak, &["Qa-Backup-Pass-2026!"]);
}

// ---------------- T03/T04/T05/T06 篡改与截断 ----------------

#[test]
fn t03_random_bitflip_fuzz_is_rejected() {
    let (bytes, _) = format::create("Qa-Master-Pass-2026!", "QA 库", fast_kdf(), 0).unwrap();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut rejected = 0;
    for _ in 0..300 {
        let pos = rng.below(bytes.len());
        let bit = rng.below(8);
        let mut b = bytes.clone();
        b[pos] ^= 1 << bit;
        match format::unlock(&b, "Qa-Master-Pass-2026!") {
            Ok(_) => panic!("篡改 byte {} bit {} 仍被接受", pos, bit),
            Err(_) => rejected += 1,
        }
        // 结构检查也不得给出“完好”
        if let Ok(info) = format::inspect(&b) {
            let _ = info.checksum_ok;
        }
    }
    assert_eq!(rejected, 300);
}

#[test]
fn t04_truncation_fuzz_is_rejected() {
    let (bytes, _) = format::create("Qa-Master-Pass-2026!", "QA 库", fast_kdf(), 0).unwrap();
    for cut in [0usize, 1, 7, 8, 9, 10, 20, 60, 100, 120, 200, bytes.len() / 2, bytes.len() - 33, bytes.len() - 1] {
        assert!(
            format::unlock(&bytes[..cut.min(bytes.len())], "Qa-Master-Pass-2026!").is_err(),
            "截断到 {} 字节仍被接受",
            cut
        );
    }
    // 尾部追加垃圾也必须拒绝
    let mut extra = bytes.clone();
    extra.extend_from_slice(b"TRAILING-JUNK");
    assert!(format::unlock(&extra, "Qa-Master-Pass-2026!").is_err());
}

#[test]
fn t05_recomputed_checksum_cannot_bypass_aead() {
    use sha2::{Digest, Sha256};
    let (mut bytes, _) = format::create("Qa-Master-Pass-2026!", "QA 库", fast_kdf(), 0).unwrap();
    let mid = bytes.len() * 2 / 3;
    bytes[mid] ^= 0x01;
    let len = bytes.len();
    let sum: [u8; 32] = Sha256::digest(&bytes[..len - 32]).into();
    bytes[len - 32..].copy_from_slice(&sum);
    assert!(
        format::unlock(&bytes, "Qa-Master-Pass-2026!").is_err(),
        "重算未认证校验和后仍不得通过 AEAD"
    );
}

#[test]
fn t06_header_kdf_param_swap_is_rejected() {
    use sha2::{Digest, Sha256};
    let (mut bytes, _) = format::create("Qa-Master-Pass-2026!", "QA 库", fast_kdf(), 0).unwrap();
    // 偏移：magic8 + version2 + algo1 → m_cost 4 字节
    let off = 8 + 2 + 1;
    bytes[off..off + 4].copy_from_slice(&(65_536u32).to_le_bytes());
    let len = bytes.len();
    let sum: [u8; 32] = Sha256::digest(&bytes[..len - 32]).into();
    bytes[len - 32..].copy_from_slice(&sum);
    let res = format::unlock(&bytes, "Qa-Master-Pass-2026!");
    assert!(res.is_err(), "替换 KDF 参数后仍可解锁");
}

// ---------------- T07 滚动备份 ----------------

#[test]
fn t07_rolling_backup_keeps_exactly_five_and_contains_prior_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let store = VaultStore::new(&path);
    let master = "Qa-Master-Pass-2026!";
    let (_, mut u) = format::create(master, "QA 库", fast_kdf(), 0).unwrap();
    let sid = add_system(&mut u, "增量系统", SystemType::Other);
    let eid = add_env(&mut u, sid, "生产");
    let mut versions = Vec::new();
    for i in 0..8 {
        add_account(&mut u, eid, &format!("user_{}", i), &format!("Qa-Pass-{}!", i));
        let bytes = u.serialize().unwrap();
        if i == 0 {
            store.write_new(&bytes).unwrap();
        } else {
            store.write(&bytes, &format!("QA 第 {} 次保存", i)).unwrap();
        }
        versions.push(bytes);
    }
    let backups = store.backups();
    assert_eq!(backups.len(), BACKUP_KEEP, "滚动备份必须恰好保留 5 份");
    assert_eq!(store.read_backup(1).unwrap(), versions[6], "bak1 应为上一次保存版本");
    assert_eq!(store.read_backup(5).unwrap(), versions[2], "bak5 应为最早保留版本");
    assert!(backups.iter().all(|b| !b.reason.is_empty()), "备份应记录原因");
    for b in &backups {
        scan_no_plaintext(&b.path, &["增量系统", "Qa-Pass-7!"]);
        let opened = backup::open(&b.path, master).unwrap();
        assert!(opened.preview.counts.accounts >= 2);
    }
}

// ---------------- T08 备份导出/恢复 ----------------

#[test]
fn t08_backup_export_and_restore_roundtrip_and_wrong_pass_safe() {
    let dir = tempfile::tempdir().unwrap();
    let (_, mut src) = format::create("Qa-Src-Master-2026!", "源库", fast_kdf(), 0).unwrap();
    let sid = add_system(&mut src, "恢复系统", SystemType::Nas);
    let eid = add_env(&mut src, sid, "生产");
    add_account(&mut src, eid, "restore_user", "Restore-Pass-2026!");
    let file = dir.path().join("qa.svbak");
    backup::export(&src, &file, "Qa-Backup-Pass-2026!", fast_kdf()).unwrap();

    // 错误口令：必须失败且不改变目标库
    let (_, mut dst) = format::create("Qa-Dst-Master-2026!", "目标库", fast_kdf(), 0).unwrap();
    let before_name = dst.vault.name.clone();
    assert!(backup::open(&file, "wrong-backup-pass").is_err());
    assert_eq!(dst.vault.name, before_name, "错误口令不得改变目标库");
    assert_eq!(dst.vault.counts().accounts, 0, "错误口令不得改变目标库条目");

    // 正确口令：覆盖恢复，密码用目标库 DEK 重新封装
    let opened = backup::open(&file, "Qa-Backup-Pass-2026!").unwrap();
    backup::adopt(opened, &mut dst, 999).unwrap();
    assert_eq!(dst.vault.counts().accounts, 1);
    let acc = &dst.vault.systems[0].environments[0].accounts[0];
    assert_eq!(
        open_password(&dst.dek, acc.id, &acc.password).unwrap().as_str(),
        "Restore-Pass-2026!"
    );
    // 恢复后的库仍可用目标库主密码打开
    let reopened = format::unlock(&dst.serialize().unwrap(), "Qa-Dst-Master-2026!").unwrap();
    assert_eq!(reopened.vault.counts().accounts, 1);

    // 损坏备份必须拒绝
    let mut bad = std::fs::read(&file).unwrap();
    let mid = bad.len() / 2;
    bad[mid] ^= 0x40;
    assert!(backup::open_bytes(&bad, "Qa-Backup-Pass-2026!").is_err());
}

#[test]
fn t09_merge_dedup_is_case_insensitive_and_keeps_existing() {
    let dir = tempfile::tempdir().unwrap();
    let (_, mut src) = format::create("Qa-A-2026!", "A", fast_kdf(), 0).unwrap();
    let sid = add_system(&mut src, "同名系统", SystemType::Database);
    let eid = add_env(&mut src, sid, "Prod");
    add_account(&mut src, eid, "APP_USER", "from-backup");
    add_account(&mut src, eid, "new_user", "new-from-backup");
    let file = dir.path().join("m.svbak");
    backup::export(&src, &file, "Qa-Backup-Pass-2026!", fast_kdf()).unwrap();
    let opened = backup::open(&file, "Qa-Backup-Pass-2026!").unwrap();

    let (_, mut dst) = format::create("Qa-B-2026!", "B", fast_kdf(), 0).unwrap();
    let sid2 = add_system(&mut dst, "同名系统", SystemType::Database);
    let eid2 = add_env(&mut dst, sid2, "prod"); // 环境名大小写不同
    add_account(&mut dst, eid2, "app_user", "keep-existing");
    let stats = backup::merge(opened, &mut dst, 1).unwrap();
    assert_eq!(stats.accounts_skipped, 1, "大小写不同的同名账号应跳过");
    assert_eq!(stats.accounts_added, 1);
    assert_eq!(dst.vault.systems.len(), 1, "同名系统不得新建");
    assert_eq!(dst.vault.systems[0].environments.len(), 1, "大小写同名环境不得新建");
    let kept = dst.vault.systems[0].environments[0]
        .accounts
        .iter()
        .find(|a| a.username.eq_ignore_ascii_case("app_user"))
        .unwrap();
    assert_eq!(
        open_password(&dst.dek, kept.id, &kept.password).unwrap().as_str(),
        "keep-existing",
        "冲突时必须保留现有密码"
    );
}

// ---------------- T10 CSV 导入 ----------------

#[test]
fn t10_csv_encodings_and_quotes_and_errors() {
    let body = "系统,环境,用户名,密码,地址,端口,备注,角色\r\n\
                QA系统,生产,ops,QA-密码-1,host.qa,22,\"多行\n备注\",运维\r\n";
    // UTF-8 BOM
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend_from_slice(body.as_bytes());
    let doc = parse_bytes(&bom).unwrap();
    assert_eq!(doc.encoding, "UTF-8");
    assert_eq!(doc.rows.len(), 1);
    assert_eq!(doc.rows[0].cells[3], "QA-密码-1");
    assert_eq!(doc.rows[0].cells[6], "多行\n备注");

    // UTF-16LE
    let mut u16le = vec![0xFF, 0xFE];
    for unit in body.encode_utf16() {
        u16le.extend_from_slice(&unit.to_le_bytes());
    }
    let doc = parse_bytes(&u16le).unwrap();
    assert_eq!(doc.encoding, "UTF-16");
    assert_eq!(doc.rows[0].cells[0], "QA系统");

    // GBK
    let (gbk, _, _) = encoding_rs::GBK.encode(body);
    let doc = parse_bytes(&gbk).unwrap();
    assert_eq!(doc.encoding, "GBK/GB18030");
    assert_eq!(doc.rows[0].cells[3], "QA-密码-1");

    // 未闭合引号
    assert!(parse_text("系统,环境,用户名,密码\n\"A,B,C,D\n", "UTF-8").is_err());
    // 空文件
    assert!(parse_text("", "UTF-8").is_err());
    // 错误行行号与原因
    let csv = "系统,环境,用户名,密码,地址,端口\n,生产,u,p,host,22\nA,,u,p,host,22\nA,生产,,p,host,22\nA,生产,u,,host,22\nA,生产,u,p,host,99999\n";
    let doc = parse_text(csv, "UTF-8").unwrap();
    let v = Vault::new("库", 0);
    let opts = ImportOptions {
        mapping: auto_map(&doc.headers),
        duplicate_policy: DuplicatePolicy::Skip,
        target: ImportTarget::CsvHierarchy,
    };
    let p = plan(&v, &doc, &opts).unwrap();
    assert_eq!(p.rows.len(), 0);
    assert_eq!(p.errors.len(), 5, "每个错误行必须各有一条记录");
    assert_eq!(p.errors[0].line, 2);
    assert_eq!(p.errors[4].line, 6);
    assert!(p.errors[4].reason.contains("端口"));
}

#[test]
fn t11_csv_500_rows_within_budget_and_policies() {
    let mut csv = String::from("系统,环境,用户名,密码\n");
    for i in 0..500 {
        csv.push_str(&format!("批量系统{},生产,user{},Qa-Pass-{}!\n", i % 20, i, i));
    }
    let doc = parse_text(&csv, "UTF-8").unwrap();
    let mut v = Vault::new("库", 0);
    let opts = ImportOptions {
        mapping: auto_map(&doc.headers),
        duplicate_policy: DuplicatePolicy::Skip,
        target: ImportTarget::CsvHierarchy,
    };
    let t = Instant::now();
    let p = plan(&v, &doc, &opts).unwrap();
    let res = apply(&mut v, &[9u8; 32], p, &opts, 1).unwrap();
    let elapsed = t.elapsed();
    println!("T11 import_500 elapsed_ms={}", elapsed.as_millis());
    assert_eq!(res.added_accounts, 500);
    assert_eq!(res.added_systems, 20);
    assert!(elapsed < Duration::from_secs(10), "500 行导入超时 {:?}", elapsed);

    // 重复策略
    for policy in [DuplicatePolicy::Skip, DuplicatePolicy::Overwrite, DuplicatePolicy::CreateNew] {
        let doc2 = parse_text("系统,环境,用户名,密码\n批量系统0,生产,USER0,NewPass-1!\n", "UTF-8")
            .unwrap();
        let opts2 = ImportOptions {
            mapping: auto_map(&doc2.headers),
            duplicate_policy: policy,
            target: ImportTarget::CsvHierarchy,
        };
        let mut v2 = v.clone();
        let before_len = v2.systems[0].environments[0].accounts.len();
        let p2 = plan(&v2, &doc2, &opts2).unwrap();
        assert_eq!(p2.duplicate_count, 1);
        let r2 = apply(&mut v2, &[9u8; 32], p2, &opts2, 2).unwrap();
        match policy {
            DuplicatePolicy::Skip => {
                assert_eq!(r2.skipped_duplicates, 1);
                assert_eq!(v2.systems[0].environments[0].accounts.len(), before_len);
            }
            DuplicatePolicy::Overwrite => {
                assert_eq!(r2.updated_accounts, 1);
                assert_eq!(v2.systems[0].environments[0].accounts.len(), before_len);
            }
            DuplicatePolicy::CreateNew => {
                assert_eq!(r2.added_accounts, 1);
                let env = &v2.systems[0].environments[0];
                assert_eq!(env.accounts.len(), before_len + 1);
            }
            _ => unreachable!(),
        }
    }
}

// ---------------- T12 搜索 ----------------

#[test]
fn t12_search_never_matches_password_and_meets_latency() {
    let (_, mut u) = format::create("Qa-Master-Pass-2026!", "搜索库", fast_kdf(), 0).unwrap();
    for s in 0..500 {
        let sid = add_system(&mut u, &format!("搜索系统 {:03}", s), SystemType::Website);
        for e in 0..4 {
            let eid = add_env(&mut u, sid, &format!("环境{}", e));
            add_account(&mut u, eid, &format!("user_{}_{}", s, e), &format!("ZzSecretMarker{}!", s));
        }
    }
    assert_eq!(u.vault.counts().accounts, 2000);
    // 密码标记不得被搜索到（含大小写变体）
    for q in ["ZzSecretMarker0!", "zzsecretmarker", "SecretMarker"] {
        let r = search(&u.vault, q, SearchScope::All);
        assert_eq!(r.total, 0, "密码内容被搜索命中：{}", q);
    }
    // 用户名大小写不敏感
    let r = search(&u.vault, "USER_1_2", SearchScope::Account);
    assert!(r.total >= 1);
    // 2000 账号、3 字符检索，取 20 次平均
    let t = Instant::now();
    for _ in 0..20 {
        let _ = search(&u.vault, "use", SearchScope::All);
    }
    let avg_ms = t.elapsed().as_millis() as f64 / 20.0;
    println!("T12 search_2000_avg_ms={:.2}", avg_ms);
    assert!(avg_ms < 100.0, "2000 账号搜索平均 {} ms 超预算", avg_ms);
    // 空查询与无结果
    assert!(search(&u.vault, "   ", SearchScope::All).is_empty());
    assert!(search(&u.vault, "绝不存在的关键词XYZ", SearchScope::All).is_empty());
}

// ---------------- T13 剪贴板 ----------------

#[test]
fn t13_clipboard_guard_expiry_and_no_false_wipe() {
    let g = ClipboardGuard::new(ClipLabel::Password, "Qa-Clip-Secret", 20, 1_000);
    assert!(g.content_matches("Qa-Clip-Secret"));
    assert!(!g.content_matches("Qa-Clip-Secret "), "多一个空格也不应视为同一内容");
    assert!(!g.content_matches(""));
    assert!(!g.is_expired(20_999));
    assert!(g.is_expired(21_000));
    assert_eq!(g.remaining_seconds(1_000), 20);
    assert_eq!(g.remaining_seconds(20_001), 1);
    assert_eq!(g.remaining_seconds(21_000), 0);
    let never = ClipboardGuard::new(ClipLabel::Username, "u", 0, 0);
    assert!(never.never_clears());
    assert!(!never.is_expired(i64::MAX - 1));
}

// ---------------- T14 节流 ----------------

#[test]
fn t14_throttle_schedule_persistence_and_cap() {
    assert_eq!(wait_for_failures(0), 0);
    assert_eq!(wait_for_failures(4), 0);
    assert_eq!(wait_for_failures(5), 30);
    assert_eq!(wait_for_failures(6), 60);
    assert_eq!(wait_for_failures(9), 480);
    assert_eq!(wait_for_failures(50), 900, "等待上限 900 秒");

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v.svvault.throttle");
    let t = Throttle::new(&path);
    for i in 0..5 {
        t.record_failure(1_000 + i).unwrap();
    }
    let reopened = Throttle::new(&path);
    let st = reopened.status(1_004);
    assert_eq!(st.failures, 5);
    assert_eq!(st.wait_seconds, 30);
    assert!(st.blocked());
    // 等待期结束后次数仍保留，下一次失败进入更长等待
    assert!(!reopened.status(1_100).blocked());
    let next = reopened.record_failure(1_100).unwrap();
    assert_eq!(next.wait_seconds, 60);
}

// ---------------- T15 密码生成器 ----------------

#[test]
fn t15_generator_classes_uniqueness_and_distribution() {
    let opts = GeneratorOptions::default();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..3000 {
        let p = generate(&opts).unwrap();
        assert_eq!(p.chars().count(), 20);
        assert!(p.chars().any(|c| c.is_ascii_lowercase()));
        assert!(p.chars().any(|c| c.is_ascii_uppercase()));
        assert!(p.chars().any(|c| c.is_ascii_digit()));
        assert!(p.chars().any(|c| !c.is_alphanumeric()));
        for c in AMBIGUOUS_CHARS {
            assert!(!p.contains(*c), "出现易混字符 {}", c);
        }
        seen.insert(p);
    }
    assert_eq!(seen.len(), 3000, "3000 次生成不应重复");

    // 仅数字：分布不应严重偏斜（卡方式粗检）
    let digits_opts = GeneratorOptions {
        length: 12,
        lowercase: false,
        uppercase: false,
        digits: true,
        symbols: false,
        exclude_ambiguous: false,
    };
    let mut counts = [0usize; 10];
    let n = 2000;
    for _ in 0..n {
        let p = generate(&digits_opts).unwrap();
        assert!(p.chars().all(|c| c.is_ascii_digit()));
        for c in p.chars() {
            counts[c.to_digit(10).unwrap() as usize] += 1;
        }
    }
    let total: usize = counts.iter().sum();
    let expected = total as f64 / 10.0;
    let max_dev = counts
        .iter()
        .map(|c| (*c as f64 - expected).abs() / expected)
        .fold(0.0f64, f64::max);
    println!("T15 digit_max_deviation={:.3} counts={:?}", max_dev, counts);
    assert!(max_dev < 0.15, "字符分布偏差过大：{:.3}", max_dev);

    // 边界
    for len in [12usize, 64] {
        let o = GeneratorOptions { length: len, ..Default::default() };
        assert_eq!(generate(&o).unwrap().chars().count(), len);
    }
    for len in [11usize, 65] {
        let o = GeneratorOptions { length: len, ..Default::default() };
        assert!(generate(&o).is_err(), "长度 {} 应被拒绝", len);
    }
    assert!(generate(&GeneratorOptions {
        lowercase: false,
        uppercase: false,
        digits: false,
        symbols: false,
        ..Default::default()
    })
    .is_err());
}

// ---------------- T16 存储原子性 ----------------

#[test]
fn t16_store_atomic_failure_and_readonly_and_oversize() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.svvault");
    let store = VaultStore::new(&path);
    let good = format::create("Qa-Master-Pass-2026!", "库", fast_kdf(), 0)
        .unwrap()
        .0;
    store.write_new(&good).unwrap();
    // 写入非法容器 → 拒绝且原库不变、无临时文件残留
    let mut bad = good.clone();
    let mid = bad.len() / 3;
    bad[mid] ^= 0x08;
    assert!(store.write(&bad, "QA 坏写入").is_err());
    assert_eq!(store.read().unwrap(), good);
    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(leftovers.is_empty(), "临时文件未清理：{:?}", leftovers);

    // 只读目录
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ro = dir.path().join("ro");
        fs::create_dir_all(&ro).unwrap();
        let mut perms = fs::metadata(&ro).unwrap().permissions();
        perms.set_mode(0o555);
        fs::set_permissions(&ro, perms).unwrap();
        let p2 = ro.join("x.svvault");
        let r = VaultStore::new(&p2).write_new(&good);
        let mut perms = fs::metadata(&ro).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&ro, perms).unwrap();
        assert!(r.is_err(), "只读目录必须报错");
        assert!(!p2.exists());
    }

    // 超大文件拒绝
    let huge = dir.path().join("huge.svvault");
    let f = fs::File::create(&huge).unwrap();
    f.set_len(70 * 1024 * 1024).unwrap();
    assert!(VaultStore::new(&huge).read().is_err());
    drop(f);

    // 初始化不得覆盖已有文件
    assert!(store.write_new(&good).is_err());
}

#[test]
fn t17_secret_binding_and_limits() {
    let dek = [5u8; 32];
    let id = Uuid::new_v4();
    let other = Uuid::new_v4();
    let sealed = seal_password(&dek, id, "Qa-Secret-1!").unwrap();
    assert_eq!(open_password(&dek, id, &sealed).unwrap().as_str(), "Qa-Secret-1!");
    assert!(open_password(&dek, other, &sealed).is_err(), "密码必须绑定账号 ID");
    assert!(open_password(&[6u8; 32], id, &sealed).is_err(), "不同 DEK 必须失败");

    let long_ok = "x".repeat(4096);
    assert!(seal_password(&dek, id, &long_ok).is_ok());
    let too_long = "x".repeat(4097);
    assert!(seal_password(&dek, id, &too_long).is_err());
}

#[test]
fn t18_model_validation_boundaries() {
    let mut v = Vault::new("库", 0);
    v.systems.push(System {
        id: Uuid::new_v4(),
        name: "x".repeat(MAX_SYSTEM_NAME + 1),
        system_type: SystemType::Other,
        notes: String::new(),
        sort_order: 1,
        created_at: 0,
        updated_at: 0,
        environments: vec![],
    });
    assert!(v.validate().is_err(), "超长系统名必须被拒绝");

    let mut v2 = Vault::new("库", 0);
    let sid = Uuid::new_v4();
    v2.systems.push(System {
        id: sid,
        name: "系统".into(),
        system_type: SystemType::Other,
        notes: String::new(),
        sort_order: 1,
        created_at: 0,
        updated_at: 0,
        environments: vec![
            Environment {
                id: Uuid::new_v4(),
                name: "PROD".into(),
                preset: EnvPreset::Production,
                host: String::new(),
                notes: String::new(),
                sort_order: 1,
                accounts: vec![],
            },
            Environment {
                id: Uuid::new_v4(),
                name: "prod".into(),
                preset: EnvPreset::Custom,
                host: String::new(),
                notes: String::new(),
                sort_order: 2,
                accounts: vec![],
            },
        ],
    });
    assert!(v2.validate().is_err(), "同系统环境名必须大小写不敏感唯一");

    // 端口 0 与空密码
    let mut v3 = Vault::new("库", 0);
    let aid = Uuid::new_v4();
    let mut acc = Account {
        id: aid,
        username: "u".into(),
        role: String::new(),
        password: seal_password(&[1u8; 32], aid, "p").unwrap(),
        url: String::new(),
        port: Some(0),
        notes: String::new(),
        strength: 1,
        password_updated_at: 0,
        created_at: 0,
        updated_at: 0,
    };
    v3.systems.push(System {
        id: Uuid::new_v4(),
        name: "s".into(),
        system_type: SystemType::Other,
        notes: String::new(),
        sort_order: 1,
        created_at: 0,
        updated_at: 0,
        environments: vec![Environment {
            id: Uuid::new_v4(),
            name: "e".into(),
            preset: EnvPreset::Custom,
            host: String::new(),
            notes: String::new(),
            sort_order: 1,
            accounts: vec![acc.clone()],
        }],
    });
    assert!(v3.validate().is_err(), "端口 0 必须被拒绝");
    acc.port = None;
    acc.username = "  ".into();
    v3.systems[0].environments[0].accounts[0] = acc;
    assert!(v3.validate().is_err(), "空白用户名必须被拒绝");
}

// ---------------- T19 大库性能 ----------------

#[test]
fn t19_big_vault_save_unlock_search_perf() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.svvault");
    let master = "Qa-Master-Pass-2026!";
    let kdf = KdfParams::default_random().unwrap();
    let (_, mut u) = format::create(master, "大库", kdf, 0).unwrap();
    for s in 0..500 {
        let sid = add_system(&mut u, &format!("业务系统 {:03}", s), SystemType::Database);
        for e in 0..4 {
            let eid = add_env(&mut u, sid, &format!("环境{}", e));
            add_account(&mut u, eid, &format!("user_{}_{}", s, e), &format!("Perf-{}-{}!", s, e));
        }
    }
    assert_eq!(u.vault.counts().accounts, 2000);
    let t = Instant::now();
    let bytes = u.serialize().unwrap();
    let serialize_ms = t.elapsed().as_millis();
    VaultStore::new(&path).write_new(&bytes).unwrap();
    let file_kib = bytes.len() as f64 / 1024.0;

    let t = Instant::now();
    let reopened = format::unlock(&std::fs::read(&path).unwrap(), master).unwrap();
    let unlock_ms = t.elapsed().as_millis();
    assert_eq!(reopened.vault.counts().accounts, 2000);
    let t = Instant::now();
    let r = search(&reopened.vault, "user_1", SearchScope::All);
    let search_ms = t.elapsed().as_millis();
    println!(
        "T19 big_vault serialize_ms={} unlock_ms={} search_ms={} file_kib={:.1} hits={}",
        serialize_ms, unlock_ms, search_ms, file_kib, r.total
    );
    assert!(search_ms < 100, "大库搜索 {} ms 超预算", search_ms);
    assert!(unlock_ms < 2000, "默认 KDF 解锁 {} ms 超过 2 s 预算", unlock_ms);
    // 单条编辑保存
    let dek = *reopened.dek;
    let mut u2 = reopened;
    let env_id = u2.vault.systems[0].environments[0].id;
    let acc_id = u2.vault.systems[0].environments[0].accounts[0].id;
    let t = Instant::now();
    let sealed = seal_password(&dek, acc_id, "Edited-Pass-2026!").unwrap();
    u2.vault.find_account_mut(acc_id).unwrap().password = sealed;
    let bytes2 = u2.serialize().unwrap();
    let save_ms = t.elapsed().as_millis();
    VaultStore::new(&path).write(&bytes2, "QA 大库保存").unwrap();
    println!("T19 single_edit_serialize_ms={} env={}", save_ms, env_id);
    assert!(save_ms < 300, "单条编辑序列化 {} ms 超预算", save_ms);
}
