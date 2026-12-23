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
