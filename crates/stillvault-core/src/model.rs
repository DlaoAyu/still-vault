use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Result, VaultError};
use crate::secrets::SealedSecret;

pub const SCHEMA_VERSION: u32 = 1;

pub const MAX_VAULT_NAME: usize = 64;
pub const MAX_SYSTEM_NAME: usize = 100;
pub const MAX_ENV_NAME: usize = 50;
pub const MAX_USERNAME: usize = 200;
pub const MAX_PASSWORD: usize = 4096;
pub const MAX_HOST: usize = 500;
pub const MAX_URL: usize = 500;
pub const MAX_SYSTEM_NOTES: usize = 4000;
pub const MAX_ENV_NOTES: usize = 2000;
pub const MAX_ACCOUNT_NOTES: usize = 4000;
pub const MAX_ROLE: usize = 120;
/// 1.0.4：数据库类账号的「服务名」（Oracle/SQL Server 等），可选。
pub const MAX_SERVICE_NAME: usize = 120;

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SystemType {
    Software,
    Database,
    Website,
    Server,
    Nas,
    #[default]
    Other,
}

impl SystemType {
    pub fn label(self) -> &'static str {
        match self {
            SystemType::Software => "软件",
            SystemType::Database => "数据库",
            SystemType::Website => "网站",
            SystemType::Server => "服务器",
            SystemType::Nas => "公共盘·NAS",
            SystemType::Other => "其他",
        }
    }

    pub fn all() -> &'static [SystemType] {
        use SystemType::*;
        &[Software, Database, Website, Server, Nas, Other]
    }

    pub fn slug(self) -> &'static str {
        match self {
            SystemType::Software => "software",
            SystemType::Database => "database",
            SystemType::Website => "website",
            SystemType::Server => "server",
            SystemType::Nas => "nas",
            SystemType::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EnvPreset {
    #[default]
    Custom,
    Production,
    Test,
    Development,
    Staging,
}

impl EnvPreset {
    pub fn label(self) -> &'static str {
        match self {
            EnvPreset::Production => "生产",
            EnvPreset::Test => "测试",
            EnvPreset::Development => "开发",
            EnvPreset::Staging => "预发",
            EnvPreset::Custom => "自定义",
        }
    }

    pub fn all() -> &'static [EnvPreset] {
        use EnvPreset::*;
        &[Production, Test, Development, Staging, Custom]
    }

    /// 自定义环境不能只靠颜色区分，界面一律「图标 + 文字」。
    pub fn is_production(self) -> bool {
        matches!(self, EnvPreset::Production)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub auto_lock_minutes: u32,
    /// 0 表示不自动清除（需二次确认，标题栏常驻风险徽标）。
    pub clipboard_seconds: u32,
    pub lock_on_minimize: bool,
    pub reveal_seconds: u32,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: 5,
            clipboard_seconds: 20,
            lock_on_minimize: false,
            reveal_seconds: 10,
            theme: "light".to_string(),
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        if !(1..=240).contains(&self.auto_lock_minutes) {
            return Err(VaultError::Validation(
                "自动锁定时间必须在 1–240 分钟之间".into(),
            ));
        }
        if !matches!(self.clipboard_seconds, 0 | 10 | 20 | 30 | 60) {
            return Err(VaultError::Validation(
                "剪贴板清除时间必须为 0/10/20/30/60 秒".into(),
            ));
        }
        if !(3..=60).contains(&self.reveal_seconds) {
            return Err(VaultError::Validation(
                "密码显示时长必须在 3–60 秒之间".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vault {
    pub id: Uuid,
    pub name: String,
    pub schema_version: u32,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub systems: Vec<System>,
    #[serde(default)]
    pub settings: Settings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct System {
    pub id: Uuid,
    pub name: String,
    #[serde(default, rename = "type")]
    pub system_type: SystemType,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub environments: Vec<Environment>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Environment {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub preset: EnvPreset,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub username: String,
    #[serde(default)]
    pub role: String,
    /// 1.0.4 新增：数据库服务名（Service Name），可选。
    /// 旧库没有该字段时由 `#[serde(default)]` 补空串，格式保持向后兼容。
    #[serde(default)]
    pub service_name: String,
    pub password: SealedSecret,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub strength: u8,
    pub password_updated_at: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VaultCounts {
    pub systems: usize,
    pub environments: usize,
    pub accounts: usize,
}

impl Vault {
    pub fn new(name: impl Into<String>, now: i64) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            schema_version: SCHEMA_VERSION,
            created_at: now,
            updated_at: now,
            systems: Vec::new(),
            settings: Settings::default(),
        }
    }

    pub fn counts(&self) -> VaultCounts {
        let mut c = VaultCounts::default();
        for s in &self.systems {
            c.systems += 1;
            c.environments += s.environments.len();
            for e in &s.environments {
                c.accounts += e.accounts.len();
            }
        }
        c
    }

    pub fn validate(&self) -> Result<()> {
        check_required("库名称", &self.name, MAX_VAULT_NAME)?;
        self.settings.validate()?;
        if self.schema_version == 0 || self.schema_version > SCHEMA_VERSION {
            return Err(VaultError::Validation(format!(
                "库结构版本 {} 不受支持",
                self.schema_version
            )));
        }
        let mut ids: HashSet<Uuid> = HashSet::new();
        for s in &self.systems {
            if !ids.insert(s.id) {
                return Err(VaultError::Validation("存在重复的系统 ID".into()));
            }
            check_required("系统名称", &s.name, MAX_SYSTEM_NAME)?;
            check_len("系统备注", &s.notes, MAX_SYSTEM_NOTES)?;
            let mut env_names: HashSet<String> = HashSet::new();
            for e in &s.environments {
                if !ids.insert(e.id) {
                    return Err(VaultError::Validation("存在重复的环境 ID".into()));
                }
                check_required("环境名称", &e.name, MAX_ENV_NAME)?;
                check_len("环境地址", &e.host, MAX_HOST)?;
                check_len("环境备注", &e.notes, MAX_ENV_NOTES)?;
                if !env_names.insert(e.name.trim().to_lowercase()) {
                    return Err(VaultError::Validation(format!(
                        "系统「{}」下存在重名环境「{}」",
                        s.name, e.name
                    )));
                }
                for a in &e.accounts {
                    if !ids.insert(a.id) {
                        return Err(VaultError::Validation("存在重复的账号 ID".into()));
                    }
                    check_required("用户名", &a.username, MAX_USERNAME)?;
                    check_len("账号地址", &a.url, MAX_URL)?;
                    check_len("账号备注", &a.notes, MAX_ACCOUNT_NOTES)?;
                    check_len("服务名", &a.service_name, MAX_SERVICE_NAME)?;
                    check_len("账号角色", &a.role, MAX_ROLE)?;
                    if let Some(p) = a.port {
                        if p == 0 {
                            return Err(VaultError::Validation(
                                "端口必须是 1–65535 之间的整数".into(),
                            ));
                        }
                    }
                    if a.password.is_empty() {
                        return Err(VaultError::Validation(format!(
                            "账号「{}」缺少密码",
                            a.username
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn touch(&mut self, now: i64) {
        self.updated_at = now;
    }

    pub fn find_system(&self, id: Uuid) -> Option<&System> {
        self.systems.iter().find(|s| s.id == id)
    }

    pub fn find_system_mut(&mut self, id: Uuid) -> Option<&mut System> {
        self.systems.iter_mut().find(|s| s.id == id)
    }

    pub fn find_environment(&self, id: Uuid) -> Option<(&System, &Environment)> {
        for s in &self.systems {
            if let Some(e) = s.environments.iter().find(|e| e.id == id) {
                return Some((s, e));
            }
        }
        None
    }

    pub fn find_environment_mut(&mut self, id: Uuid) -> Option<&mut Environment> {
        for s in &mut self.systems {
            if let Some(pos) = s.environments.iter().position(|e| e.id == id) {
                return s.environments.get_mut(pos);
            }
        }
        None
    }

    pub fn system_of_environment(&self, id: Uuid) -> Option<&System> {
        self.systems
            .iter()
            .find(|s| s.environments.iter().any(|e| e.id == id))
    }

    pub fn find_account(&self, id: Uuid) -> Option<(&System, &Environment, &Account)> {
        for s in &self.systems {
            for e in &s.environments {
                if let Some(a) = e.accounts.iter().find(|a| a.id == id) {
                    return Some((s, e, a));
                }
            }
        }
        None
    }

    pub fn find_account_mut(&mut self, id: Uuid) -> Option<&mut Account> {
        for s in &mut self.systems {
            for e in &mut s.environments {
                if let Some(pos) = e.accounts.iter().position(|a| a.id == id) {
                    return e.accounts.get_mut(pos);
                }
            }
        }
        None
    }

    pub fn remove_system(&mut self, id: Uuid) -> Result<System> {
        let pos = self
            .systems
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| VaultError::NotFound("系统".into()))?;
        Ok(self.systems.remove(pos))
    }

    pub fn remove_environment(&mut self, system_id: Uuid, env_id: Uuid) -> Result<Environment> {
        let system = self
            .find_system_mut(system_id)
            .ok_or_else(|| VaultError::NotFound("系统".into()))?;
        let pos = system
            .environments
            .iter()
            .position(|e| e.id == env_id)
            .ok_or_else(|| VaultError::NotFound("环境".into()))?;
        Ok(system.environments.remove(pos))
    }

    pub fn remove_account(&mut self, account_id: Uuid) -> Result<Account> {
        for s in &mut self.systems {
            for e in &mut s.environments {
                if let Some(pos) = e.accounts.iter().position(|a| a.id == account_id) {
                    return Ok(e.accounts.remove(pos));
                }
            }
        }
        Err(VaultError::NotFound("账号".into()))
    }

    /// 1.0.4：在同一系统内把账号移动到另一个环境。
    ///
    /// - 目标环境必须存在且与账号当前所在环境属于同一系统（不支持跨系统移动）；
    /// - 目标与当前环境相同时为空操作，便于 UI 无条件调用；
    /// - 只调整账号所属集合，账号内容（含密码密文）原样保留。
    pub fn move_account_to_env(&mut self, account_id: Uuid, target_env: Uuid) -> Result<()> {
        let mut located: Option<(usize, usize, usize)> = None;
        for (si, s) in self.systems.iter().enumerate() {
            for (ei, e) in s.environments.iter().enumerate() {
                if let Some(ai) = e.accounts.iter().position(|a| a.id == account_id) {
                    located = Some((si, ei, ai));
                    break;
                }
            }
            if located.is_some() {
                break;
            }
        }
        let (si, src_ei, ai) = located.ok_or_else(|| VaultError::NotFound("账号".into()))?;
        let system = &mut self.systems[si];
        let dst_ei = system
            .environments
            .iter()
            .position(|e| e.id == target_env)
            .ok_or_else(|| VaultError::Validation("目标环境不属于该账号所在的系统".into()))?;
        if dst_ei == src_ei {
            return Ok(());
        }
        let moved = system.environments[src_ei].accounts.remove(ai);
        system.environments[dst_ei].accounts.push(moved);
        Ok(())
    }

    pub fn next_system_order(&self) -> i64 {
        self.systems
            .iter()
            .map(|s| s.sort_order)
            .max()
            .unwrap_or(0)
            + 1
    }

    /// 系统重名检查（允许保存，但界面提示）。
    pub fn duplicate_system_name(&self, name: &str, except: Option<Uuid>) -> bool {
        let n = name.trim().to_lowercase();
        self.systems
            .iter()
            .any(|s| Some(s.id) != except && s.name.trim().to_lowercase() == n)
    }

    pub fn duplicate_env_name(&self, system_id: Uuid, name: &str, except: Option<Uuid>) -> bool {
        self.find_system(system_id)
            .map(|s| {
                let n = name.trim().to_lowercase();
                s.environments
                    .iter()
                    .any(|e| Some(e.id) != except && e.name.trim().to_lowercase() == n)
            })
            .unwrap_or(false)
    }
}

fn check_len(field: &str, value: &str, max: usize) -> Result<()> {
    if value.chars().count() > max {
        return Err(VaultError::Validation(format!(
            "{}超过上限 {} 个字符",
            field, max
        )));
    }
    Ok(())
}

fn check_required(field: &str, value: &str, max: usize) -> Result<()> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(VaultError::Validation(format!("{}不能为空", field)));
    }
    check_len(field, trimmed, max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::SealedSecret;

    fn account(username: &str) -> Account {
        let now = 1_700_000_000;
        Account {
            id: Uuid::new_v4(),
            username: username.into(),
            role: "测试".into(),
            service_name: String::new(),
            password: SealedSecret::dummy(),
            url: String::new(),
            port: None,
            notes: String::new(),
            strength: 4,
            password_updated_at: now,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn default_settings_are_valid() {
        Settings::default().validate().unwrap();
        let vault = Vault::new("我的密码库", 0);
        vault.validate().unwrap();
        assert_eq!(vault.counts(), VaultCounts::default());
    }

    #[test]
    fn rejects_duplicate_environment_names_case_insensitive() {
        let mut v = Vault::new("库", 0);
        let mut s = System {
            id: Uuid::new_v4(),
            name: "订单库".into(),
            system_type: SystemType::Database,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![],
        };
        s.environments.push(Environment {
            id: Uuid::new_v4(),
            name: "Prod".into(),
            preset: EnvPreset::Production,
            host: String::new(),
            notes: String::new(),
            sort_order: 1,
            accounts: vec![account("app")],
        });
        s.environments.push(Environment {
            id: Uuid::new_v4(),
            name: "prod".into(),
            preset: EnvPreset::Custom,
            host: String::new(),
            notes: String::new(),
            sort_order: 2,
            accounts: vec![],
        });
        v.systems.push(s);
        assert!(v.validate().is_err());
        assert!(v.duplicate_env_name(v.systems[0].id, "PROD", None));
    }

    #[test]
    fn rejects_invalid_lengths_and_missing_values() {
        let mut v = Vault::new("库", 0);
        v.systems.push(System {
            id: Uuid::new_v4(),
            name: "  ".into(),
            system_type: SystemType::Other,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![],
        });
        assert!(v.validate().is_err());

        let mut v = Vault::new("库", 0);
        let mut a = account("user");
        a.notes = "x".repeat(MAX_ACCOUNT_NOTES + 1);
        v.systems.push(System {
            id: Uuid::new_v4(),
            name: "系统".into(),
            system_type: SystemType::Other,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: Uuid::new_v4(),
                name: "环境".into(),
                preset: EnvPreset::Custom,
                host: String::new(),
                notes: String::new(),
                sort_order: 1,
                accounts: vec![a],
            }],
        });
        assert!(v.validate().is_err());
    }

    #[test]
    fn cascade_removal() {
        let mut v = Vault::new("库", 0);
        let sid = Uuid::new_v4();
        let eid = Uuid::new_v4();
        let aid = Uuid::new_v4();
        let mut a = account("user");
        a.id = aid;
        v.systems.push(System {
            id: sid,
            name: "系统".into(),
            system_type: SystemType::Other,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: eid,
                name: "环境".into(),
                preset: EnvPreset::Custom,
                host: String::new(),
                notes: String::new(),
                sort_order: 1,
                accounts: vec![a],
            }],
        });
        assert_eq!(v.counts().accounts, 1);
        let removed = v.remove_system(sid).unwrap();
        assert_eq!(removed.environments.len(), 1);
        assert_eq!(v.counts(), VaultCounts::default());
        assert!(v.find_account(aid).is_none());
    }
}

#[cfg(test)]
mod service_name_tests {
    use super::tests_support::*;
    use super::*;

    /// 1.0.4：服务名保存/读取往返。
    #[test]
    fn service_name_round_trips_through_json() {
        let mut a = sample_account();
        a.service_name = "ORCLPDB1".into();
        let text = serde_json::to_string(&a).unwrap();
        let back: Account = serde_json::from_str(&text).unwrap();
        assert_eq!(back.service_name, "ORCLPDB1");
    }

    /// 1.0.4：旧库没有 service_name 字段时照常解析为空串，且通过校验。
    #[test]
    fn old_library_without_service_name_still_loads() {
        let a = sample_account();
        let mut value: serde_json::Value = serde_json::to_value(&a).unwrap();
        value.as_object_mut().unwrap().remove("service_name");
        assert!(value.get("service_name").is_none());
        let back: Account = serde_json::from_value(value).unwrap();
        assert!(back.service_name.is_empty(), "旧库字段缺失应默认为空");

        let mut vault = Vault::new("旧库", 0);
        vault.systems.push(System {
            id: Uuid::new_v4(),
            name: "旧系统".into(),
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
                accounts: vec![back],
            }],
        });
        vault.validate().unwrap();
    }

    /// 1.0.4：服务名超长会被校验拒绝（写库前拦截）。
    #[test]
    fn service_name_length_is_validated() {
        let mut vault = Vault::new("库", 0);
        let mut a = sample_account();
        a.service_name = "x".repeat(MAX_SERVICE_NAME + 1);
        vault.systems.push(System {
            id: Uuid::new_v4(),
            name: "库系统".into(),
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
                accounts: vec![a],
            }],
        });
        let err = vault.validate().unwrap_err();
        assert!(format!("{}", err).contains("服务名"), "错误应指明服务名：{err}");
    }
}

#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;
    use crate::secrets::SealedSecret;

    pub(crate) fn sample_account() -> Account {
        Account {
            id: Uuid::new_v4(),
            username: "app_rw".into(),
            role: "应用读写".into(),
            service_name: String::new(),
            password: SealedSecret::dummy(),
            url: "db.internal".into(),
            port: Some(1521),
            notes: String::new(),
            strength: 3,
            password_updated_at: 0,
            created_at: 0,
            updated_at: 0,
        }
    }
}

#[cfg(test)]
mod env_move_tests {
    use super::tests_support::*;
    use super::*;

    fn vault_with_two_envs() -> (Vault, Uuid, Uuid, Uuid) {
        let mut vault = Vault::new("库", 0);
        let env_a = Uuid::new_v4();
        let env_b = Uuid::new_v4();
        let acc = sample_account();
        let acc_id = acc.id;
        vault.systems.push(System {
            id: Uuid::new_v4(),
            name: "订单库".into(),
            system_type: SystemType::Database,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![
                Environment {
                    id: env_a,
                    name: "生产".into(),
                    preset: EnvPreset::Production,
                    host: String::new(),
                    notes: String::new(),
                    sort_order: 1,
                    accounts: vec![acc],
                },
                Environment {
                    id: env_b,
                    name: "测试".into(),
                    preset: EnvPreset::Test,
                    host: String::new(),
                    notes: String::new(),
                    sort_order: 2,
                    accounts: Vec::new(),
                },
            ],
        });
        (vault, acc_id, env_a, env_b)
    }

    /// 1.0.4：账号在同一系统内切换环境后，分组与计数同步变化，账号内容不变。
    #[test]
    fn move_account_updates_grouping() {
        let (mut vault, acc_id, env_a, env_b) = vault_with_two_envs();
        vault.move_account_to_env(acc_id, env_b).unwrap();
        let a = vault.find_environment(env_a).unwrap().1;
        let b = vault.find_environment(env_b).unwrap().1;
        assert_eq!(a.accounts.len(), 0);
        assert_eq!(b.accounts.len(), 1);
        assert_eq!(b.accounts[0].id, acc_id);
        assert_eq!(b.accounts[0].username, "app_rw");
        vault.validate().unwrap();
    }

    /// 同一环境内保存＝空操作，避免 UI 无条件调用时产生无意义改动。
    #[test]
    fn move_account_same_environment_is_noop() {
        let (mut vault, acc_id, env_a, _) = vault_with_two_envs();
        let before = serde_json::to_string(&vault).unwrap();
        vault.move_account_to_env(acc_id, env_a).unwrap();
        assert_eq!(before, serde_json::to_string(&vault).unwrap());
    }

    /// 目标环境不存在：报错且库保持原状。
    #[test]
    fn move_account_to_unknown_environment_is_rejected() {
        let (mut vault, acc_id, env_a, _) = vault_with_two_envs();
        let err = vault.move_account_to_env(acc_id, Uuid::new_v4()).unwrap_err();
        assert!(format!("{err}").contains("环境"));
        assert_eq!(vault.find_environment(env_a).unwrap().1.accounts.len(), 1);
    }

    /// 不允许跨系统移动：目标环境属于另一个系统时拒绝。
    #[test]
    fn move_account_across_systems_is_rejected() {
        let (mut vault, acc_id, env_a, _) = vault_with_two_envs();
        let other_env = Uuid::new_v4();
        vault.systems.push(System {
            id: Uuid::new_v4(),
            name: "另一个系统".into(),
            system_type: SystemType::Website,
            notes: String::new(),
            sort_order: 2,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: other_env,
                name: "生产".into(),
                preset: EnvPreset::Production,
                host: String::new(),
                notes: String::new(),
                sort_order: 1,
                accounts: Vec::new(),
            }],
        });
        let err = vault.move_account_to_env(acc_id, other_env).unwrap_err();
        assert!(format!("{err}").contains("同一系统") || format!("{err}").contains("不属于"));
        assert_eq!(vault.find_environment(env_a).unwrap().1.accounts.len(), 1);
        assert_eq!(vault.find_environment(other_env).unwrap().1.accounts.len(), 0);
    }

    #[test]
    fn move_missing_account_is_rejected() {
        let (mut vault, _, _, env_b) = vault_with_two_envs();
        assert!(vault.move_account_to_env(Uuid::new_v4(), env_b).is_err());
    }

    /// 旧库（1.0.3 及更早）移动账号后仍可序列化/反序列化，且不产生新字段依赖。
    #[test]
    fn moved_account_round_trips_through_json() {
        let (mut vault, acc_id, _, env_b) = vault_with_two_envs();
        vault.move_account_to_env(acc_id, env_b).unwrap();
        let text = serde_json::to_string(&vault).unwrap();
        let back: Vault = serde_json::from_str(&text).unwrap();
        let b = back.find_environment(env_b).unwrap().1;
        assert_eq!(b.accounts.len(), 1);
        back.validate().unwrap();
    }
}
