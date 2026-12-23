use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontId, Key, RichText, Rounding, Stroke, Vec2};
use sha2::{Digest, Sha256};
use stillvault_core::backup::{BackupExport, OpenedBackup};
use stillvault_core::clipboard::{ClipLabel, ClipboardGuard};
use stillvault_core::format::UnlockedVault;
use stillvault_core::import::{ColumnMapping, CsvDocument, DuplicatePolicy, ImportPlan, ImportResult};
use stillvault_core::model::{EnvPreset, SystemType, Vault};
use stillvault_core::store::{BackupEntry, FileLock, VaultStore};
use stillvault_core::throttle::Throttle;
use stillvault_core::VaultError;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::behavior::session_event_locks;
use crate::config::{AppConfig, Args};
use crate::icons::{paint, Icon};
use crate::platform;
use crate::screens;
use crate::theme::*;
use crate::tray::{Tray, TrayCommand};
use crate::widgets::{icon_button, IconClick};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Init,
    Unlock,
    Recovery,
    Workspace,
    Search,
    Settings,
    Backup,
    Import,
    About,
    ChangePassword,
}

impl Screen {
    pub fn title(self) -> &'static str {
        match self {
            Screen::Init => "首次初始化",
            Screen::Unlock => "解锁",
            Screen::Recovery => "异常恢复",
            Screen::Workspace => "密码库",
            Screen::Search => "搜索",
            Screen::Settings => "设置",
            Screen::Backup => "备份与恢复",
            Screen::Import => "导入 CSV",
            Screen::About => "关于与安全说明",
            Screen::ChangePassword => "修改主密码",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockReason {
    Manual,
    Idle,
    System,
}

impl LockReason {
    pub fn text(self) -> &'static str {
        match self {
            LockReason::Manual => "你手动锁定了静匣",
            LockReason::Idle => "空闲超时，静匣已自动锁定",
            LockReason::System => "系统锁屏、休眠或注销后，静匣已自动锁定",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Danger,
    Info,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub until: Instant,
}

#[derive(Default)]
pub struct Selection {
    pub system: Option<Uuid>,
    pub env: Option<Uuid>,
    pub account: Option<Uuid>,
    pub type_filter: Option<SystemType>,
    pub system_query: String,
}

impl Selection {
    /// 新建系统后重置到该系统：清掉上一系统的环境/账号，避免详情面板残留旧账号（B-05）。
    pub fn reset_for_new_system(&mut self, id: Uuid) {
        self.system = Some(id);
        self.env = None;
        self.account = None;
    }
}

/// Ctrl+C / Ctrl+Shift+C 的复制目标（B-03 回归点）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyShortcut {
    None,
    Password,
    Username,
}

/// 复制快捷键判定：正在输入文本时不抢占复制语义；否则按 Ctrl+Shift+C 复制用户名、Ctrl+C 复制密码。
pub fn copy_shortcut(ctrl_c: bool, ctrl_shift_c: bool, typing: bool) -> CopyShortcut {
    if typing {
        return CopyShortcut::None;
    }
    if ctrl_shift_c {
        CopyShortcut::Username
    } else if ctrl_c {
        CopyShortcut::Password
    } else {
        CopyShortcut::None
    }
}

pub struct InitState {
    pub step: u8,
    pub path: String,
    pub vault_name: String,
    pub password: String,
    pub confirm: String,
    pub accepted: bool,
    pub show_pw: bool,
    pub error: String,
    pub busy: bool,
}

impl InitState {
    fn new(path: PathBuf) -> Self {
        Self {
            step: 1,
            path: path.to_string_lossy().to_string(),
            vault_name: "我的密码库".to_string(),
            password: String::new(),
            confirm: String::new(),
            accepted: false,
            show_pw: false,
            error: String::new(),
            busy: false,
        }
    }
}

#[derive(Default)]
pub struct UnlockState {
    pub password: String,
    pub show_pw: bool,
    pub error: String,
    pub busy: bool,
    pub missing: bool,
    pub wait_until: i64,
    pub busy_lock: bool,
    pub path_input: String,
}

pub struct RecoveryState {
    pub reason: String,
    pub backups: Vec<BackupEntry>,
    pub selected: Option<usize>,
    pub password: String,
    pub show_pw: bool,
    pub error: String,
    pub busy: bool,
    pub diagnostic_note: String,
    pub missing: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Lock,
    Backup,
    Appearance,
    Vault,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BackupTab {
    Export,
    Restore,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PasswordMode {
    CurrentMaster,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RestoreMode {
    Merge,
    Overwrite,
}

pub struct BackupState {
    pub tab: BackupTab,
    pub export_path: String,
    pub export_mode: PasswordMode,
    pub export_pw: String,
    pub export_pw2: String,
    pub export_show: bool,
    pub export_error: String,
    pub export_result: Option<BackupExport>,
    pub restore_path: String,
    pub restore_pw: String,
    pub restore_show: bool,
    pub preview: Option<OpenedBackup>,
    pub preview_error: String,
    pub mode: RestoreMode,
    pub restore_error: String,
    pub restored: Option<String>,
    pub busy: bool,
}

impl Default for BackupState {
    fn default() -> Self {
        Self {
            tab: BackupTab::Export,
            export_path: platform::default_backup_path()
                .to_string_lossy()
                .to_string(),
            export_mode: PasswordMode::CurrentMaster,
            export_pw: String::new(),
            export_pw2: String::new(),
            export_show: false,
            export_error: String::new(),
            export_result: None,
            restore_path: String::new(),
            restore_pw: String::new(),
            restore_show: false,
            preview: None,
            preview_error: String::new(),
            mode: RestoreMode::Merge,
            restore_error: String::new(),
            restored: None,
            busy: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    CsvHierarchy,
    Fixed,
}

pub struct ImportUi {
    pub step: u8,
    pub path: String,
    pub doc: Option<CsvDocument>,
    pub error: String,
    pub mapping: ColumnMapping,
    pub policy: DuplicatePolicy,
    pub target_mode: TargetMode,
    pub fixed_system: Option<Uuid>,
    pub fixed_env: Option<Uuid>,
    pub plan: Option<ImportPlan>,
    pub result: Option<ImportResult>,
    pub busy: bool,
}

impl Default for ImportUi {
    fn default() -> Self {
        Self {
            step: 1,
            path: String::new(),
            doc: None,
            error: String::new(),
            mapping: ColumnMapping::default(),
            policy: DuplicatePolicy::Skip,
            target_mode: TargetMode::CsvHierarchy,
            fixed_system: None,
            fixed_env: None,
            plan: None,
            result: None,
            busy: false,
        }
    }
}

#[derive(Default)]
pub struct ChangePwState {
    pub old: String,
    pub new: String,
    pub confirm: String,
    pub show: bool,
    pub error: String,
    pub busy: bool,
}

pub struct SearchState {
    pub query: String,
    pub scope: stillvault_core::search::SearchScope,
    pub results: stillvault_core::search::SearchResults,
    pub selected: usize,
    pub focus_query: bool,
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            query: String::new(),
            scope: stillvault_core::search::SearchScope::All,
            results: Default::default(),
            selected: 0,
            focus_query: false,
        }
    }
}

pub struct RevealState {
    pub account_id: Uuid,
    pub password: Zeroizing<String>,
    pub expires_at: f64,
}

pub struct GeneratorState {
    pub source: GeneratorSource,
    pub opts: stillvault_core::generator::GeneratorOptions,
    pub preview: String,
    pub error: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GeneratorSource {
    Standalone,
    AccountForm,
}

pub enum Dialog {
    SystemForm {
        edit: Option<Uuid>,
        name: String,
        kind: SystemType,
        notes: String,
        error: String,
        dirty: bool,
    },
    EnvForm {
        system_id: Uuid,
        edit: Option<Uuid>,
        name: String,
        preset: EnvPreset,
        host: String,
        notes: String,
        error: String,
        dirty: bool,
    },
    AccountForm {
        system_id: Uuid,
        env_id: Uuid,
        edit: Option<Uuid>,
        username: String,
        password: String,
        show_pw: bool,
        url: String,
        port: String,
        notes: String,
        role: String,
        /// 1.0.4：仅数据库类型系统使用。
        service_name: String,
        error: String,
        dirty: bool,
    },
    DeleteSystem {
        id: Uuid,
        typed: String,
        error: String,
    },
    DeleteEnv {
        system_id: Uuid,
        id: Uuid,
        account_count: usize,
    },
    DeleteAccount {
        id: Uuid,
    },
    Discard,
    ClipboardRisk {
        seconds: u32,
    },
    OverwriteRestore,
}

impl Drop for Dialog {
    fn drop(&mut self) {
        if let Dialog::AccountForm { password, .. } = self {
            wipe(password);
        }
    }
}

impl Dialog {
    pub fn is_dirty(&self) -> bool {
        match self {
            Dialog::SystemForm { dirty, .. }
            | Dialog::EnvForm { dirty, .. }
            | Dialog::AccountForm { dirty, .. } => *dirty,
            _ => false,
        }
    }
}

pub struct App {
    pub cfg: AppConfig,
    pub screen: Screen,
    pub locked: bool,
    pub lock_reason: Option<LockReason>,
    pub lock_time: Option<String>,
    pub vault_path: PathBuf,
    pub store: Option<VaultStore>,
    pub unlocked: Option<UnlockedVault>,
    pub lock_file: Option<FileLock>,
    pub throttle: Option<Throttle>,
    pub init: InitState,
    pub unlock: UnlockState,
    pub recovery: RecoveryState,
    pub selection: Selection,
    pub dialog: Option<Dialog>,
    pub pending_dialog: Option<Box<Dialog>>,
    pub close_requested: bool,
    pub generator: Option<GeneratorState>,
    pub search: SearchState,
    pub settings_tab: SettingsTab,
    pub settings_name: String,
    pub backup: BackupState,
    pub import: ImportUi,
    pub change_pw: ChangePwState,
    pub revealed: Option<RevealState>,
    pub clipboard: Option<ClipboardGuard>,
    pub clipboard_expired_handled: bool,
    pub toasts: Vec<Toast>,
    pub last_activity_at: Instant,
    pub last_frame: Instant,
    pub session_lock_flag: Arc<AtomicBool>,
    pub startup_at: Instant,
    pub first_frame_ms: Option<u128>,
    pub smoke: bool,
    pub smoke_dir: Option<std::path::PathBuf>,
    pub hold_secs: Option<u64>,
    pub frame_count: u64,
    pub fatal: Option<String>,
    pub last_saved_at: Option<i64>,
    pub window_state: Option<crate::config::WindowState>,
    pub instance_lock: Option<std::fs::File>,
    pub vault_sha: Option<[u8; 32]>,
    pub exe_sha: Option<[u8; 32]>,
    /// 1.0.4：系统托盘（仅 Windows 可用；其他平台为 None）。
    pub tray: Option<Tray>,
    /// 1.0.4：由托盘「退出」发起的关闭，不再被「关闭到托盘」策略拦截。
    pub allow_close: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        args: Args,
        instance_lock: std::fs::File,
    ) -> Result<Self, String> {
        crate::theme::apply(&cc.egui_ctx);
        let cfg = AppConfig::load();
        let path = args
            .vault
            .clone()
            .or_else(|| cfg.vault_path.clone())
            .unwrap_or_else(platform::default_vault_path);
        let configured = cfg.vault_path.is_some() || args.vault.is_some();

        let store = VaultStore::new(path.clone());
        let existed = store.exists();
        let mut recovery = RecoveryState {
            reason: String::new(),
            backups: store.backups(),
            selected: None,
            password: String::new(),
            show_pw: false,
            error: String::new(),
            busy: false,
            diagnostic_note: String::new(),
            missing: false,
        };
        let mut screen = if existed {
            Screen::Unlock
        } else if configured {
            Screen::Unlock
        } else {
            Screen::Init
        };
        if existed {
            match store.read().and_then(|b| {
                stillvault_core::format::inspect(&b).map(|_| ())
            }) {
                Ok(_) => {}
                Err(e) => {
                    recovery.reason = e.to_string();
                    screen = Screen::Recovery;
                }
            }
        } else if configured {
            screen = Screen::Unlock;
        }

        let mut unlock = UnlockState {
            missing: !existed && configured,
            path_input: path.to_string_lossy().to_string(),
            ..Default::default()
        };
        if let Some(first) = recovery.backups.first() {
            recovery.selected = Some(first.index);
        }

        let mut app = Self {
            cfg,
            screen,
            locked: false,
            lock_reason: None,
            lock_time: None,
            vault_path: path.clone(),
            store: Some(store),
            unlocked: None,
            lock_file: None,
            throttle: Some(Throttle::for_vault(&path)),
            init: InitState::new(path),
            unlock,
            recovery,
            selection: Selection::default(),
            dialog: None,
            pending_dialog: None,
            close_requested: false,
            generator: None,
            search: SearchState::default(),
            settings_tab: SettingsTab::Lock,
            settings_name: String::new(),
            backup: BackupState::default(),
            import: ImportUi::default(),
            change_pw: ChangePwState::default(),
            revealed: None,
            clipboard: None,
            clipboard_expired_handled: false,
            toasts: Vec::new(),
            last_activity_at: Instant::now(),
            last_frame: Instant::now(),
            session_lock_flag: platform::spawn_session_lock_watcher(),
            startup_at: Instant::now(),
            first_frame_ms: None,
            smoke: args.smoke,
            smoke_dir: None,
            hold_secs: args.hold_secs,
            frame_count: 0,
            fatal: None,
            last_saved_at: None,
            window_state: None,
            instance_lock: Some(instance_lock),
            vault_sha: None,
            exe_sha: None,
            tray: Tray::new(),
            allow_close: false,
        };
        if app.smoke {
            app.setup_smoke()?;
        }
        if app.screen == Screen::Unlock && !app.unlock.missing && !app.vault_path.is_file() {
            app.screen = Screen::Init;
        }
        Ok(app)
    }

    fn setup_smoke(&mut self) -> Result<(), String> {
        // 目录名带纳秒时间戳：Wine/Cygwin 下进程号会快速复用，仅用 pid 可能撞上旧库。
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "stillvault-smoke-{}-{}",
            std::process::id(),
            stamp
        ));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        self.smoke_dir = Some(dir.clone());
        let path = dir.join("vault.svvault");
        let kdf = stillvault_core::crypto::KdfParams::new(
            8 * 1024,
            1,
            1,
            stillvault_core::crypto::random_array().map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let (bytes, mut unlocked) = stillvault_core::format::create(
            "Smoke-Test-Pass-2026",
            "冒烟测试库",
            kdf,
            stillvault_core::model::now_unix(),
        )
        .map_err(|e| e.to_string())?;
        let store = VaultStore::new(path.clone());
        store.write_new(&bytes).map_err(|e| e.to_string())?;
        let dek = *unlocked.dek;
        let now = stillvault_core::model::now_unix();
        let mut dummy = |name: &str, env: &str, user: &str, pw: &str| {
            (name.to_string(), env.to_string(), user.to_string(), pw.to_string())
        };
        let sys_defs = [
            dummy("订单库 MySQL", "生产", "app_rw", "Smoke#Prod-2026"),
            dummy("订单库 MySQL", "测试", "root", "Smoke#Test-2026"),
            dummy("官网后台", "生产", "admin@example.test", "Smoke#Web-2026"),
            dummy("跳板机 10.0.8.21", "生产", "ops", "Smoke#Ops-2026"),
            dummy("NAS 文件库", "生产", "family_admin", "Smoke#Nas-2026"),
            // 1.0.4：数据库类型 + 服务名，用于验证新增字段的展示与截图。
            dummy("财务库 Oracle", "生产", "FIN_READ", "Smoke#Fin-2026"),
        ];
        for (i, (sname, ename, user, pw)) in sys_defs.iter().enumerate() {
            let sid = match unlocked.vault.systems.iter().position(|s| &s.name == sname) {
                Some(pos) => unlocked.vault.systems[pos].id,
                None => {
                    let sid = Uuid::new_v4();
                    unlocked.vault.systems.push(stillvault_core::model::System {
                        id: sid,
                        name: sname.clone(),
                        system_type: if sname.contains("MySQL") || sname.contains("Oracle") {
                            SystemType::Database
                        } else if sname.contains("NAS") {
                            SystemType::Nas
                        } else if sname.contains("跳板") {
                            SystemType::Server
                        } else {
                            SystemType::Website
                        },
                        notes: "冒烟测试生成的虚构数据".into(),
                        sort_order: i as i64 + 1,
                        created_at: now,
                        updated_at: now,
                        environments: Vec::new(),
                    });
                    sid
                }
            };
            let sys = unlocked.vault.find_system_mut(sid).unwrap();
            let eid = match sys.environments.iter().position(|e| &e.name == ename) {
                Some(pos) => sys.environments[pos].id,
                None => {
                    let eid = Uuid::new_v4();
                    sys.environments.push(stillvault_core::model::Environment {
                        id: eid,
                        name: ename.clone(),
                        preset: if ename == "生产" {
                            EnvPreset::Production
                        } else {
                            EnvPreset::Test
                        },
                        host: "db.internal:3306".into(),
                        notes: String::new(),
                        sort_order: sys.environments.len() as i64 + 1,
                        accounts: Vec::new(),
                    });
                    eid
                }
            };
            if sname.contains("MySQL") && ename == "测试" {
                // 1.0.4：补一个没有账号的环境，便于验证「空环境」分组展示。
                let sys = unlocked.vault.find_system_mut(sid).unwrap();
                if !sys.environments.iter().any(|e| e.name == "预发") {
                    sys.environments.push(stillvault_core::model::Environment {
                        id: Uuid::new_v4(),
                        name: "预发".into(),
                        preset: EnvPreset::Staging,
                        host: String::new(),
                        notes: String::new(),
                        sort_order: sys.environments.len() as i64 + 1,
                        accounts: Vec::new(),
                    });
                }
            }
            let aid = Uuid::new_v4();
            let sealed = stillvault_core::secrets::seal_password(&dek, aid, pw)
                .map_err(|e| e.to_string())?;
            unlocked.vault.find_environment_mut(eid).unwrap().accounts.push(
                stillvault_core::model::Account {
                    id: aid,
                    username: user.clone(),
                    role: "冒烟测试角色".into(),
                    password: sealed,
                    url: "db.internal".into(),
                    port: Some(3306),
                    // 数据库类账号带服务名；其他类型保持为空（字段不展示）。
                    service_name: if sname.contains("Oracle") {
                        "FINPDB".to_string()
                    } else {
                        String::new()
                    },
                    notes: "虚构测试备注，不含真实凭据".into(),
                    strength: stillvault_core::generator::estimate_strength(pw),
                    password_updated_at: now,
                    created_at: now,
                    updated_at: now,
                },
            );
        }
        let bytes = unlocked.serialize().map_err(|e| e.to_string())?;
        store
            .overwrite(&bytes)
            .map_err(|e| e.to_string())?;
        self.vault_path = path.clone();
        self.store = Some(store);
        self.throttle = Some(Throttle::for_vault(&path));
        self.unlocked = Some(unlocked);
        self.screen = Screen::Workspace;
        self.select_defaults();
        Ok(())
    }

    // ---------- 状态查询 ----------

    pub fn vault(&self) -> Option<&Vault> {
        self.unlocked.as_ref().map(|u| &u.vault)
    }

    pub fn counts(&self) -> stillvault_core::VaultCounts {
        self.vault().map(|v| v.counts()).unwrap_or_default()
    }

    pub fn modal_open(&self) -> bool {
        self.dialog.is_some() || self.generator.is_some() || self.locked
    }

    pub fn auto_lock_minutes(&self) -> u32 {
        self.vault()
            .map(|v| v.settings.auto_lock_minutes)
            .unwrap_or(5)
    }

    pub fn clipboard_seconds(&self) -> u32 {
        self.vault()
            .map(|v| v.settings.clipboard_seconds)
            .unwrap_or(20)
    }

    pub fn selected_system(&self) -> Option<&stillvault_core::model::System> {
        let id = self.selection.system?;
        self.vault()?.find_system(id)
    }

    pub fn selected_env(&self) -> Option<&stillvault_core::model::Environment> {
        let id = self.selection.env?;
        self.vault()?.find_environment(id).map(|(_, e)| e)
    }

    pub fn selected_account(
        &self,
    ) -> Option<(
        &stillvault_core::model::System,
        &stillvault_core::model::Environment,
        &stillvault_core::model::Account,
    )> {
        let id = self.selection.account?;
        self.vault()?.find_account(id)
    }

    pub fn current_env_of_account(&self) -> Option<Uuid> {
        self.selected_env().map(|e| e.id)
    }

    pub fn vault_file_size(&self) -> u64 {
        self.store
            .as_ref()
            .map(|s| s.file_size())
            .unwrap_or_default()
    }

    // ---------- 选择 ----------

    pub fn select_defaults(&mut self) {
        let Some(v) = self.unlocked.as_ref().map(|u| &u.vault) else {
            return;
        };
        let system = v
            .systems
            .iter()
            .find(|s| Some(s.system_type) == self.selection.type_filter || self.selection.type_filter.is_none())
            .or_else(|| v.systems.first());
        self.selection.system = system.map(|s| s.id);
        self.selection.env = system.and_then(|s| s.environments.first().map(|e| e.id));
        self.selection.account = system
            .and_then(|s| s.environments.first())
            .and_then(|e| e.accounts.first())
            .map(|a| a.id);
    }

    pub fn select_system(&mut self, id: Uuid) {
        self.selection.system = Some(id);
        let first_env = self
            .vault()
            .and_then(|v| v.find_system(id))
            .and_then(|s| s.environments.first())
            .map(|e| e.id);
        self.selection.env = first_env;
        self.selection.account = first_env
            .and_then(|eid| self.vault().and_then(|v| v.find_environment(eid)))
            .and_then(|(_, e)| e.accounts.first())
            .map(|a| a.id);
        self.clear_reveal();
    }

    pub fn select_account(&mut self, id: Uuid) {
        let ids = self
            .vault()
            .and_then(|v| v.find_account(id))
            .map(|(s, e, _)| (s.id, e.id));
        if let Some((sid, eid)) = ids {
            self.selection.system = Some(sid);
            self.selection.env = Some(eid);
            self.selection.account = Some(id);
            self.clear_reveal();
        }
    }

    pub fn ensure_selection_valid(&mut self) {
        let (system_ok, env_ok, account_ok) = match self.vault() {
            Some(v) => (
                self.selection.system.and_then(|id| v.find_system(id)).is_some(),
                self.selection
                    .env
                    .and_then(|id| v.find_environment(id))
                    .is_some(),
                self.selection
                    .account
                    .and_then(|id| v.find_account(id))
                    .is_some(),
            ),
            None => (false, false, false),
        };
        if !system_ok {
            self.selection.system = None;
        }
        if !env_ok {
            self.selection.env = None;
        }
        if !account_ok {
            self.selection.account = None;
        }
        if self.selection.system.is_none() {
            self.select_defaults();
        }
    }

    // ---------- 会话 ----------

    pub fn open_session(
        &mut self,
        unlocked: UnlockedVault,
        lock_file: FileLock,
        path: PathBuf,
    ) {
        self.vault_path = path.clone();
        self.cfg.set_vault(&path);
        self.store = Some(VaultStore::new(path.clone()));
        self.throttle = Some(Throttle::for_vault(&path));
        self.unlocked = Some(unlocked);
        self.lock_file = Some(lock_file);
        self.screen = Screen::Workspace;
        self.locked = false;
        self.lock_reason = None;
        self.last_activity_at = Instant::now();
        self.last_saved_at = None;
        self.vault_sha = self
            .store
            .as_ref()
            .and_then(|s| s.file_sha256().ok());
        self.unlock.password.clear();
        self.unlock.error.clear();
        self.unlock.busy = false;
        self.settings_name = self.vault().map(|v| v.name.clone()).unwrap_or_default();
        self.select_defaults();
        self.clear_reveal();
        if let Some(t) = &self.throttle {
            let _ = t.reset();
        }
    }

    pub fn reload_vault(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("库未初始化")?;
        let bytes = store.read().map_err(|e| e.to_string())?;
        let password = std::mem::take(&mut self.unlock.password);
        let result = stillvault_core::format::unlock(&bytes, &password);
        let mut password = Zeroizing::new(password);
        password.clear();
        self.unlocked = Some(result.map_err(|e| e.to_string())?);
        Ok(())
    }

    pub fn lock_now(&mut self, reason: LockReason) {
        if self.unlocked.is_none() && !self.locked {
            return;
        }
        let _ = platform::clear_clipboard();
        self.clipboard = None;
        self.clipboard_expired_handled = false;
        self.clear_reveal();
        wipe(&mut self.unlock.password);
        wipe(&mut self.init.password);
        wipe(&mut self.init.confirm);
        wipe(&mut self.change_pw.old);
        wipe(&mut self.change_pw.new);
        wipe(&mut self.change_pw.confirm);
        self.dialog = None;
        self.pending_dialog = None;
        self.generator = None;
        self.search.query.clear();
        self.search.results = Default::default();
        if let Some(backup) = self.backup.preview.take() {
            drop(backup);
        }
        wipe(&mut self.backup.export_pw);
        wipe(&mut self.backup.export_pw2);
        wipe(&mut self.backup.restore_pw);
        if let Some(mut plan) = self.import.plan.take() {
            plan.rows.clear();
        }
        self.import.doc = None;
        self.lock_file = None;
        self.unlocked = None;
        self.locked = true;
        self.lock_reason = Some(reason);
        self.lock_time = Some(platform::format_time(platform::now_ms() / 1000));
        self.screen = Screen::Unlock;
        self.session_lock_flag.store(false, Ordering::SeqCst);
    }

    pub fn unlock_start(&mut self) {
        // 由解锁页触发，实际派生在下一帧执行，避免按键事件与 KDF 抢同一帧。
        self.unlock.busy = true;
    }

    pub fn do_unlock(&mut self) {
        let password = std::mem::take(&mut self.unlock.password);
        let now = platform::now_ms() / 1000;
        if let Some(t) = &self.throttle {
            let status = t.status(now);
            if status.blocked() {
                self.unlock.error = format!(
                    "尝试次数过多。请在 {} 秒后重试。此限制在重启应用后仍然有效。",
                    status.wait_seconds
                );
                self.unlock.wait_until = now + status.wait_seconds as i64;
                self.unlock.busy = false;
                return;
            }
        }
        let Some(store) = self
            .store
            .as_ref()
            .map(|s| VaultStore::new(s.path().to_path_buf()))
        else {
            self.unlock.error = "库未初始化".into();
            self.unlock.busy = false;
            return;
        };
        let lock = match store.try_lock() {
            Ok(l) => l,
            Err(e) => {
                self.unlock.error = e.to_string();
                self.unlock.busy = false;
                self.unlock.busy_lock = matches!(e, VaultError::Locked(_));
                return;
            }
        };
        let bytes = match store.read() {
            Ok(b) => b,
            Err(e) => {
                self.unlock.error = e.to_string();
                self.unlock.busy = false;
                self.unlock.missing = matches!(e, VaultError::FileMissing(_));
                if !self.unlock.missing {
                    self.enter_recovery(e.to_string());
                }
                return;
            }
        };
        match stillvault_core::format::unlock(&bytes, &password) {
            Ok(unlocked) => {
                if let Some(t) = &self.throttle {
                    let _ = t.reset();
                }
                self.open_session(unlocked, lock, store.path().to_path_buf());
                self.add_toast("已解锁", ToastKind::Success);
            }
            Err(e) => {
                self.unlock.busy = false;
                match e {
                    VaultError::WrongPassword => {
                        let status = self
                            .throttle
                            .as_ref()
                            .and_then(|t| t.record_failure(now).ok());
                        if let Some(s) = status {
                            if s.wait_seconds > 0 {
                                self.unlock.wait_until = now + s.wait_seconds as i64;
                                self.unlock.error = format!(
                                    "主密码错误。尝试次数过多，请在 {} 秒后重试。此限制在重启应用后仍然有效。",
                                    s.wait_seconds
                                );
                            } else {
                                let remaining = 5u32.saturating_sub(s.failures);
                                self.unlock.error = format!(
                                    "主密码错误。请重新输入。已连续错误 {} 次，再错 {} 次将进入等待。",
                                    s.failures, remaining
                                );
                            }
                        } else {
                            self.unlock.error = "主密码错误。请重新输入。".into();
                        }
                        let mut pw = Zeroizing::new(password);
                        pw.clear();
                    }
                    other => {
                        let msg = other.to_string();
                        self.enter_recovery(msg);
                    }
                }
            }
        }
    }

    pub fn enter_recovery(&mut self, reason: String) {
        self.recovery.reason = reason;
        self.recovery.backups = self
            .store
            .as_ref()
            .map(|s| s.backups())
            .unwrap_or_default();
        if self.recovery.selected.is_none() {
            self.recovery.selected = self.recovery.backups.first().map(|b| b.index);
        }
        self.recovery.error.clear();
        self.screen = Screen::Recovery;
        self.unlocked = None;
        self.locked = false;
    }

    /// 统一的写库入口（R-01）：克隆 → 在副本上修改 → 加密 → 原子写入（含滚动备份）
    /// → **写入成功后**才把副本提交回内存。
    ///
    /// 任何一步失败都保持 `unlocked.vault` 原状，只在界面上提示原因。
    pub fn commit_update<F>(&mut self, reason: &str, mutate: F) -> bool
    where
        F: FnOnce(&mut UnlockedVault) -> Result<(), VaultError>,
    {
        let Some(path) = self.store.as_ref().map(|s| s.path().to_path_buf()) else {
            self.add_toast("保存失败：库未初始化", ToastKind::Danger);
            return false;
        };
        let Some(unlocked) = self.unlocked.as_mut() else {
            self.add_toast("保存失败：库未解锁", ToastKind::Danger);
            return false;
        };
        let store = VaultStore::new(path);
        match update_transactional(unlocked, &store, reason, mutate) {
            Ok(bytes) => {
                self.vault_sha = Some(Sha256::digest(&bytes).into());
                self.last_saved_at = Some(stillvault_core::model::now_unix());
                true
            }
            Err(e) => {
                self.add_toast(format!("保存失败，库未做任何更改：{}", e), ToastKind::Danger);
                false
            }
        }
    }

    /// 仅把当前内存中的库落盘（不改内容）。同样遵守「写成功才算数」。
    pub fn save_vault(&mut self, reason: &str) -> bool {
        self.commit_update(reason, |_| Ok(()))
    }

    /// 删除账号：在副本上删除并加密落盘，写入成功后才替换内存中的库（N-02）。
    ///
    /// 任何一步失败都保持库内容与选中项不变，只用提示告知失败原因。
    pub fn delete_account_now(&mut self, id: Uuid) -> bool {
        if !self.commit_update("删除账号前备份", |u| {
            u.vault.remove_account(id).map(|_| ())
        }) {
            return false;
        }
        self.selection.account = None;
        self.ensure_selection_valid();
        self.add_toast("账号已删除，已自动生成快照备份", ToastKind::Success);
        true
    }

    /// 删除系统（R-01）：事务式落盘，成功后重置选中项。
    pub fn delete_system_now(&mut self, id: Uuid) -> bool {
        if !self.commit_update("删除系统前备份", |u| u.vault.remove_system(id).map(|_| ())) {
            return false;
        }
        self.selection.system = None;
        self.select_defaults();
        self.add_toast("系统已删除，已自动生成快照备份", ToastKind::Success);
        true
    }

    /// 删除环境（R-01）：事务式落盘，成功后重置选中项。
    pub fn delete_env_now(&mut self, system_id: Uuid, env_id: Uuid) -> bool {
        if !self.commit_update("删除环境前备份", |u| {
            u.vault.remove_environment(system_id, env_id).map(|_| ())
        }) {
            return false;
        }
        self.selection.env = None;
        self.selection.account = None;
        self.ensure_selection_valid();
        self.add_toast("环境已删除，已自动生成快照备份", ToastKind::Success);
        true
    }

    // ---------- 剪贴板与显示 ----------

    pub fn copy_password(&mut self, id: Uuid) {
        let Some((label, sealed, dek)) = (|| {
            let u = self.unlocked.as_ref()?;
            let (_, env, a) = u.vault.find_account(id)?;
            Some((
                format!("{} › {}", env.name, a.username),
                a.password.clone(),
                *u.dek,
            ))
        })() else {
            return;
        };
        let _ = label;
        match stillvault_core::secrets::open_password(&dek, id, &sealed) {
            Ok(pw) => {
                if let Err(e) = platform::clipboard_set_secure(&pw) {
                    self.add_toast(e, ToastKind::Danger);
                    return;
                }
                let seconds = self.clipboard_seconds();
                self.clipboard = Some(ClipboardGuard::new(
                    ClipLabel::Password,
                    &pw,
                    seconds,
                    platform::now_ms(),
                ));
                self.clipboard_expired_handled = false;
                if seconds == 0 {
                    self.add_toast(
                        "密码已复制。已关闭自动清除，请使用后立即手动清理剪贴板。",
                        ToastKind::Danger,
                    );
                } else {
                    self.add_toast(
                        format!("密码已复制，{} 秒后自动清除剪贴板", seconds),
                        ToastKind::Success,
                    );
                }
            }
            Err(e) => self.add_toast(format!("无法解密密码：{}", e), ToastKind::Danger),
        }
    }

    pub fn copy_username(&mut self, id: Uuid) {
        let Some((username, label)) = self.vault().and_then(|v| {
            v.find_account(id)
                .map(|(_, e, a)| (a.username.clone(), e.name.clone()))
        }) else {
            return;
        };
        let _ = label;
        if let Err(e) = platform::clipboard_set_secure(&username) {
            self.add_toast(e, ToastKind::Danger);
            return;
        }
        let seconds = self.clipboard_seconds();
        self.clipboard = Some(ClipboardGuard::new(
            ClipLabel::Username,
            &username,
            seconds,
            platform::now_ms(),
        ));
        self.clipboard_expired_handled = false;
        if seconds == 0 {
            self.add_toast("用户名已复制。剪贴板自动清除已关闭。", ToastKind::Danger);
        } else {
            self.add_toast(
                format!("用户名已复制，{} 秒后自动清除剪贴板", seconds),
                ToastKind::Success,
            );
        }
    }

    /// 1.0.4：复制非密码字段（账号地址、环境主机）。
    ///
    /// 复用与密码/用户名一致的剪贴板守卫、倒计时清除与 toast 反馈路径。
    pub fn copy_plain(&mut self, text: String, label: ClipLabel, what: &str) {
        if text.trim().is_empty() {
            self.add_toast(format!("没有可复制的{}", what), ToastKind::Info);
            return;
        }
        if let Err(e) = platform::clipboard_set_secure(&text) {
            self.add_toast(e, ToastKind::Danger);
            return;
        }
        let seconds = self.clipboard_seconds();
        self.clipboard = Some(ClipboardGuard::new(label, &text, seconds, platform::now_ms()));
        self.clipboard_expired_handled = false;
        if seconds == 0 {
            self.add_toast(
                format!("{}已复制。剪贴板自动清除已关闭，请使用后手动清理。", what),
                ToastKind::Danger,
            );
        } else {
            self.add_toast(
                format!("{}已复制，{} 秒后自动清除剪贴板", what, seconds),
                ToastKind::Success,
            );
        }
    }

    pub fn copy_url(&mut self, id: Uuid) {
        let url = self
            .vault()
            .and_then(|v| v.find_account(id))
            .map(|(_, _, a)| a.url.clone())
            .unwrap_or_default();
        self.copy_plain(url, ClipLabel::Address, "地址");
    }

    pub fn copy_host(&mut self, env_id: Uuid) {
        let host = self
            .vault()
            .and_then(|v| v.find_environment(env_id))
            .map(|(_, e)| e.host.clone())
            .unwrap_or_default();
        self.copy_plain(host, ClipLabel::Address, "主机地址");
    }

    pub fn toggle_reveal(&mut self, id: Uuid, ctx_time: f64) {
        if self.revealed.as_ref().map(|r| r.account_id) == Some(id) {
            self.clear_reveal();
            return;
        }
        let Some((sealed, dek, seconds)) = (|| {
            let u = self.unlocked.as_ref()?;
            let (_, _, a) = u.vault.find_account(id)?;
            Some((
                a.password.clone(),
                *u.dek,
                u.vault.settings.reveal_seconds as f64,
            ))
        })() else {
            return;
        };
        match stillvault_core::secrets::open_password(&dek, id, &sealed) {
            Ok(pw) => {
                self.revealed = Some(RevealState {
                    account_id: id,
                    password: pw,
                    expires_at: ctx_time + seconds,
                });
            }
            Err(e) => self.add_toast(format!("无法显示密码：{}", e), ToastKind::Danger),
        }
    }

    pub fn clear_reveal(&mut self) {
        self.revealed = None;
    }

    // ---------- Toast ----------

    pub fn add_toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        let secs = if matches!(kind, ToastKind::Danger) { 5 } else { 3 };
        self.toasts.push(Toast {
            text: text.into(),
            kind,
            until: Instant::now() + Duration::from_secs(secs),
        });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    // ---------- 每帧维护 ----------

    fn tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.first_frame_ms.is_none() {
            self.first_frame_ms = Some(self.startup_at.elapsed().as_millis());
            if self.smoke {
                println!(
                    "SMOKE first_frame_ms={}",
                    self.first_frame_ms.unwrap_or_default()
                );
            }
        }

        // 休眠/恢复检测：两次帧间隔过大视为系统挂起，按安全策略锁定。
        // 1.0.4：是否锁定由「锁屏/休眠时自动锁定」开关（config）控制，默认开启。
        let lock_on_session = self.cfg.lock_on_session_lock;
        if session_event_locks(
            lock_on_session,
            self.unlocked.is_some(),
            self.last_frame.elapsed() > Duration::from_secs(120),
        ) {
            self.lock_now(LockReason::System);
        }
        self.last_frame = Instant::now();

        let user_active = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::PointerMoved(_)
                        | egui::Event::PointerButton { .. }
                        | egui::Event::MouseWheel { .. }
                        | egui::Event::Key { .. }
                        | egui::Event::Text(_)
                        | egui::Event::Paste(_)
                        | egui::Event::Copy
                        | egui::Event::Cut
                ) || !i.raw.events.is_empty()
            })
        });
        if user_active {
            self.last_activity_at = Instant::now();
        }

        if self.unlocked.is_some() && !self.locked {
            let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
            let lock_on_min = self
                .vault()
                .map(|v| v.settings.lock_on_minimize)
                .unwrap_or(false);
            if minimized && lock_on_min {
                self.lock_now(LockReason::System);
            }
            if session_event_locks(
                lock_on_session,
                true,
                self.session_lock_flag.load(Ordering::SeqCst),
            ) {
                self.lock_now(LockReason::System);
            }
            let idle_limit = Duration::from_secs(self.auto_lock_minutes() as u64 * 60);
            if self.last_activity_at.elapsed() >= idle_limit {
                self.lock_now(LockReason::Idle);
            }
        }

        // 密码显示 10 秒后复原
        if let Some(r) = &self.revealed {
            if now >= r.expires_at {
                self.clear_reveal();
            }
        }
        if ctx.input(|i| i.focused) == false && self.revealed.is_some() {
            self.clear_reveal();
        }

        // 剪贴板倒计时
        if let Some(guard) = &self.clipboard {
            let now_ms = platform::now_ms();
            if guard.is_expired(now_ms) && !self.clipboard_expired_handled {
                self.clipboard_expired_handled = true;
                let digest = guard.digest;
                let matched = platform::clipboard_get_text()
                    .map(|t| {
                        let d: [u8; 32] = Sha256::digest(t.as_bytes()).into();
                        d == digest
                    })
                    .unwrap_or(false);
                if matched {
                    match platform::clear_clipboard() {
                        Ok(()) => self.add_toast("剪贴板已清除", ToastKind::Info),
                        Err(e) => self.add_toast(format!("清除剪贴板失败：{}", e), ToastKind::Danger),
                    }
                }
                self.clipboard = None;
            }
        }

        self.toasts.retain(|t| t.until > Instant::now());

        if self.smoke {
            self.frame_count += 1;
            if self.hold_secs.is_none() && self.frame_count > 20 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if let Some(secs) = self.hold_secs {
            if self.startup_at.elapsed() >= Duration::from_secs(secs) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(250));

        if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
            self.window_state = Some(crate::config::WindowState {
                width: rect.width(),
                height: rect.height(),
                x: Some(rect.left()),
                y: Some(rect.top()),
            });
        }

        self.handle_tray_commands(ctx);
        self.handle_close_request(ctx);
    }

    /// 1.0.4：处理托盘菜单指令（仅 Windows 会收到）；1.0.5 起由窗口命令驱动。
    fn handle_tray_commands(&mut self, ctx: &egui::Context) {
        use crate::behavior::WindowCommand;
        let Some(tray) = &self.tray else { return };
        let commands = tray.poll();
        for cmd in commands {
            let command = match cmd {
                TrayCommand::ShowWindow => WindowCommand::ShowAndFocus,
                TrayCommand::Quit => WindowCommand::QuitLocked,
            };
            match command {
                WindowCommand::ShowAndFocus => self.show_window(ctx),
                WindowCommand::QuitLocked => {
                    // 托盘退出走安全流程：先锁定并清空敏感状态，再真正关闭窗口。
                    self.lock_now(LockReason::Manual);
                    let _ = platform::clear_clipboard();
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
        }
    }

    /// 1.0.5：恢复主窗口——最小化则还原、隐藏则显示，并置前聚焦。
    ///
    /// `platform::show_main_window()` 是 Win32 直接调用，不依赖下一帧是否被调度；
    /// 随后的 viewport 指令只用于同步 egui/winit 侧的状态。
    fn show_window(&self, ctx: &egui::Context) {
        platform::show_main_window();
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// 1.0.4：关闭按钮行为。设置为「最小化到系统托盘」时取消关闭并隐藏窗口。
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        use crate::behavior::WindowCommand;
        if self.allow_close || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        let tray_available = self.tray.as_ref().map(|t| t.available()).unwrap_or(false);
        match crate::behavior::close_command(self.cfg.close_behavior, tray_available) {
            WindowCommand::QuitLocked => {}
            WindowCommand::HideToTray => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                // 1.0.5：Win32 SW_HIDE 隐藏，winit 仍认为窗口可见，事件循环与托盘轮询继续。
                if !platform::hide_main_window() {
                    // 非 Windows 等无 Win32 能力的兜底。
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                if !self.cfg.tray_hint_shown {
                    self.cfg.tray_hint_shown = true;
                    self.cfg.save();
                    self.add_toast(
                        "静匣已最小化到系统托盘，单击或双击托盘图标可重新打开。",
                        ToastKind::Info,
                    );
                }
            }
            _ => {}
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.modal_open() || self.unlocked.is_none() {
            return;
        }
        // Ctrl+C 会被 egui/winit 转成 Event::Copy 而不是普通按键事件，必须单独识别。
        let (ctrl_l, ctrl_f, ctrl_n, ctrl_g, copy_cmd, shift, esc) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.key_pressed(Key::L),
                i.modifiers.ctrl && i.key_pressed(Key::F),
                i.modifiers.ctrl && i.key_pressed(Key::N),
                i.modifiers.ctrl && i.key_pressed(Key::G),
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Copy)),
                i.modifiers.shift,
                i.key_pressed(Key::Escape),
            )
        });
        let ctrl_c = copy_cmd && !shift;
        let ctrl_shift_c = copy_cmd && shift;
        if ctrl_l {
            self.lock_now(LockReason::Manual);
            return;
        }
        if ctrl_f {
            self.open_search();
            return;
        }
        if ctrl_n {
            self.open_system_form(None);
            return;
        }
        if ctrl_g {
            self.open_generator(GeneratorSource::Standalone);
            return;
        }
        if esc && self.screen != Screen::Workspace {
            self.screen = Screen::Workspace;
            return;
        }
        // 复制快捷键只在工作区生效，避免在设置/备份/改密页误复制上次选中账号的密码。
        if self.screen != Screen::Workspace {
            return;
        }
        let typing = ctx.wants_keyboard_input();
        match copy_shortcut(ctrl_c, ctrl_shift_c, typing) {
            CopyShortcut::Username => {
                if let Some(id) = self.selection.account {
                    self.copy_username(id);
                }
            }
            CopyShortcut::Password => {
                if let Some(id) = self.selection.account {
                    self.copy_password(id);
                }
            }
            CopyShortcut::None => {}
        }
    }

    pub fn open_search(&mut self) {
        self.screen = Screen::Search;
        self.search.selected = 0;
        self.search.focus_query = true;
        self.clear_reveal();
    }

    pub fn open_system_form(&mut self, edit: Option<Uuid>) {
        let (name, kind, notes) = if let Some(id) = edit {
            self.vault()
                .and_then(|v| v.find_system(id))
                .map(|s| (s.name.clone(), s.system_type, s.notes.clone()))
                .unwrap_or_default()
        } else {
            (String::new(), SystemType::Other, String::new())
        };
        self.dialog = Some(Dialog::SystemForm {
            edit,
            name,
            kind,
            notes,
            error: String::new(),
            dirty: false,
        });
        self.clear_reveal();
    }

    pub fn open_env_form(&mut self, system_id: Uuid, edit: Option<Uuid>) {
        let (name, preset, host, notes) = if let Some(id) = edit {
            self.vault()
                .and_then(|v| v.find_environment(id))
                .map(|(_, e)| (e.name.clone(), e.preset, e.host.clone(), e.notes.clone()))
                .unwrap_or_default()
        } else {
            (String::new(), EnvPreset::Custom, String::new(), String::new())
        };
        self.dialog = Some(Dialog::EnvForm {
            system_id,
            edit,
            name,
            preset,
            host,
            notes,
            error: String::new(),
            dirty: false,
        });
        self.clear_reveal();
    }

    pub fn open_account_form(&mut self, system_id: Uuid, env_id: Uuid, edit: Option<Uuid>) {
        let (username, password, url, port, notes, role, service_name, show_pw) = if let Some(id) = edit {
            let dek = self.unlocked.as_ref().map(|u| *u.dek);
            let (a, env_name) = self
                .vault()
                .and_then(|v| v.find_account(id))
                .map(|(_, e, a)| (a.clone(), e.name.clone()))
                .unwrap_or_else(|| {
                    (
                        stillvault_core::model::Account {
                            id,
                            username: String::new(),
                            role: String::new(),
                            service_name: String::new(),
                            password: stillvault_core::secrets::SealedSecret::empty(),
                            url: String::new(),
                            port: None,
                            notes: String::new(),
                            strength: 0,
                            password_updated_at: 0,
                            created_at: 0,
                            updated_at: 0,
                        },
                        String::new(),
                    )
                });
            let _ = env_name;
            let pw = match dek {
                Some(dek) => stillvault_core::secrets::open_password(&dek, id, &a.password)
                    .map(|p| p.to_string())
                    .unwrap_or_default(),
                None => String::new(),
            };
            (
                a.username,
                pw,
                a.url,
                a.port.map(|p| p.to_string()).unwrap_or_default(),
                a.notes,
                a.role,
                a.service_name,
                false,
            )
        } else {
            (
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                false,
            )
        };
        self.dialog = Some(Dialog::AccountForm {
            system_id,
            env_id,
            edit,
            username,
            password,
            show_pw,
            url,
            port,
            notes,
            role,
            service_name,
            error: String::new(),
            dirty: false,
        });
        self.clear_reveal();
    }

    pub fn open_generator(&mut self, source: GeneratorSource) {
        let opts = stillvault_core::generator::GeneratorOptions::default();
        let preview = stillvault_core::generator::generate(&opts).unwrap_or_default();
        self.generator = Some(GeneratorState {
            source,
            opts,
            preview,
            error: String::new(),
        });
    }

    pub fn request_close_dialog(&mut self) {
        if let Some(dlg) = self.dialog.take() {
            if dlg.is_dirty() {
                self.pending_dialog = Some(Box::new(dlg));
                self.dialog = Some(Dialog::Discard);
            }
        }
    }

    // ---------- 渲染 ----------

    fn render_toasts(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new("toasts".into())
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                for t in self.toasts.iter().rev().take(3) {
                    let (icon_kind, icon_color) = match t.kind {
                        ToastKind::Success => (Icon::CheckCircle, Color32::from_rgb(0x8F, 0xD9, 0xC7)),
                        ToastKind::Danger => (Icon::Alert, Color32::from_rgb(0xFF, 0xB4, 0xA8)),
                        ToastKind::Info => (Icon::Info, Color32::from_rgb(0xD5, 0xDD, 0xDA)),
                    };
                    egui::Frame::none()
                        .fill(Color32::from_rgb(0x23, 0x2A, 0x28))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 9.0;
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                paint(ui.painter(), r, icon_kind, icon_color);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&t.text)
                                            .size(12.0)
                                            .color(Color32::from_rgb(0xF4, 0xF7, 0xF6)),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Wrap),
                                );
                            });
                        });
                    ui.add_space(8.0);
                }
            });
    }

    fn render_titlebar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("titlebar")
            .exact_height(TITLEBAR_H)
            .frame(
                egui::Frame::none()
                    .fill(SURFACE_2)
                    .stroke(Stroke::new(1.0, BORDER_1))
                    .inner_margin(egui::Margin::symmetric(12.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, Rounding::same(6.0), BRAND_600);
                    // 1.0.4：标题栏标记与 exe/窗口图标统一为「盾 + 锁」中的盾形剪影。
                    paint(ui.painter(), r.shrink(4.0), Icon::Shield, Color32::WHITE);
                    ui.add_space(2.0);
                    ui.label(RichText::new("静匣 StillVault").size(12.0).strong());
                    let _ = ui.allocate_exact_size(Vec2::new(1.0, 14.0), egui::Sense::hover());
                    let vault_name = self
                        .vault()
                        .map(|v| v.name.clone())
                        .unwrap_or_else(|| "未解锁".to_string());
                    ui.label(RichText::new(vault_name).size(12.0).color(TEXT_2));
                    if self.locked {
                        ui.label(RichText::new("已锁定").size(11.0).color(TEXT_3));
                    } else {
                        ui.label(RichText::new("已解锁").size(11.0).color(SUCCESS_700));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // 离线徽标始终可见
                        egui::Frame::none()
                            .fill(BRAND_050)
                            .stroke(Stroke::new(1.0, BRAND_100))
                            .rounding(Rounding::same(999.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                                    paint(ui.painter(), r, Icon::Shield, BRAND_700);
                                    ui.label(RichText::new("完全离线").size(11.0).color(BRAND_700));
                                });
                            });
                        if let Some(g) = &self.clipboard {
                            if g.never_clears() {
                                egui::Frame::none()
                                    .fill(WARN_050)
                                    .stroke(Stroke::new(1.0, WARN_BORDER))
                                    .rounding(Rounding::same(999.0))
                                    .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("不自动清除").size(11.0).color(WARN_700));
                                    });
                            } else {
                                let remain = g.remaining_seconds(platform::now_ms());
                                egui::Frame::none()
                                    .fill(BRAND_050)
                                    .stroke(Stroke::new(1.0, BRAND_100))
                                    .rounding(Rounding::same(999.0))
                                    .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                                            paint(ui.painter(), r, Icon::Clock, BRAND_700);
                                            ui.label(
                                                RichText::new(format!("{} 秒后清除剪贴板", remain))
                                                    .size(11.0)
                                                    .color(BRAND_700),
                                            );
                                        });
                                    });
                            }
                        }
                        if !self.locked {
                            if icon_button(ui, Icon::Lock, "立即锁定 (Ctrl+L)", true).activated {
                                self.lock_now(LockReason::Manual);
                            }
                        }
                    });
                });
            });
    }

    fn render_commandbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("commandbar")
            .exact_height(COMMANDBAR_H)
            .frame(
                egui::Frame::none()
                    .fill(SURFACE_1)
                    .stroke(Stroke::new(1.0, BORDER_1))
                    .inner_margin(egui::Margin::symmetric(12.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let mut search = self.search.query.clone();
                    let resp = ui.add_sized(
                        Vec2::new(320.0, 32.0),
                        egui::TextEdit::singleline(&mut search)
                            .hint_text("搜索系统、环境、账号… (Ctrl+F)")
                            .margin(Vec2::new(10.0, 7.0)),
                    );
                    if resp.changed() {
                        self.search.query = search;
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        self.open_search();
                    }
                    if resp.gained_focus() {
                        self.open_search();
                    }
                    if crate::widgets::button(ui, "新建系统", crate::widgets::BtnKind::Primary, true, 96.0)
                        .clicked()
                    {
                        self.open_system_form(None);
                    }
                    if crate::widgets::button(ui, "生成密码", crate::widgets::BtnKind::Secondary, true, 84.0)
                        .clicked()
                    {
                        self.open_generator(GeneratorSource::Standalone);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::Info, "关于与安全说明", true).activated {
                            self.screen = Screen::About;
                        }
                        if icon_button(ui, Icon::Settings, "设置", true).activated {
                            self.screen = Screen::Settings;
                        }
                        if icon_button(ui, Icon::Download, "备份与恢复", true).activated {
                            self.screen = Screen::Backup;
                        }
                        if icon_button(ui, Icon::Upload, "导入 CSV", true).activated {
                            self.screen = Screen::Import;
                        }
                    });
                });
            });
    }

    fn render_screen(&mut self, ctx: &egui::Context) {
        match self.screen {
            Screen::Init => screens::auth::render_init(self, ctx),
            Screen::Unlock => screens::auth::render_unlock(self, ctx),
            Screen::Recovery => screens::auth::render_recovery(self, ctx),
            Screen::Workspace => screens::workspace::render(self, ctx),
            Screen::Search => screens::search::render(self, ctx),
            Screen::Settings => screens::settings::render(self, ctx),
            Screen::Backup => screens::backup::render(self, ctx),
            Screen::Import => screens::import::render(self, ctx),
            Screen::About => screens::about::render(self, ctx),
            Screen::ChangePassword => screens::auth::render_change_password(self, ctx),
        }
    }

    fn render_fatal(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(SURFACE_1))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.label(RichText::new("静匣无法启动").size(20.0).color(DANGER_600));
                    ui.add_space(8.0);
                    let msg = self.fatal.clone().unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&msg).size(12.0).color(TEXT_2))
                                .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                        crate::widgets::copy_icon(ui, &msg, "复制错误信息");
                    });
                });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
        if let Some(_) = &self.fatal {
            self.render_fatal(ctx);
            return;
        }

        if self.locked {
            self.render_titlebar(ctx);
            screens::auth::render_lock(self, ctx);
        } else if matches!(
            self.screen,
            Screen::Init | Screen::Unlock | Screen::Recovery
        ) {
            self.render_screen(ctx);
        } else {
            self.render_titlebar(ctx);
            if self.screen == Screen::Workspace {
                self.render_commandbar(ctx);
            }
            self.render_screen(ctx);
        }

        if self.dialog.is_some() || self.generator.is_some() {
            screens::dialogs::render_scrim(ctx);
        }
        screens::dialogs::render(self, ctx);
        screens::dialogs::render_generator(self, ctx);
        self.render_toasts(ctx);
        self.handle_shortcuts(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = platform::clear_clipboard();
        self.clear_reveal();
        wipe(&mut self.unlock.password);
        wipe(&mut self.init.password);
        if self.smoke {
            // 冒烟库只存在于临时目录：退出时删除，且绝不写入真实配置。
            if let Some(dir) = self.smoke_dir.take() {
                let _ = std::fs::remove_dir_all(dir);
            }
            return;
        }
        if let Some(state) = &self.window_state {
            self.cfg.window = Some(state.clone());
        }
        if self.vault_path.is_file() {
            self.cfg.set_vault(&self.vault_path);
        } else {
            self.cfg.save();
        }
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {}
}

/// best-effort 内存清零：主密码/密码缓冲在释放前覆写。
pub fn wipe(s: &mut String) {
    if s.is_empty() {
        return;
    }
    unsafe {
        let bytes = s.as_bytes_mut();
        for b in bytes.iter_mut() {
            *b = 0;
        }
    }
    s.clear();
}

pub fn short_hash(bytes: &[u8]) -> String {
    platform::hex_lower(&bytes[..bytes.len().min(8)])
}

/// 通用写事务（R-01）：候选副本 → 在副本上修改 → 加密 → 原子写入（含滚动备份）
/// → 写入成功后才提交回内存。
///
/// 失败时 `unlocked` 未被修改，调用方无需回滚，磁盘文件也保持原样。
pub fn update_transactional<F>(
    unlocked: &mut UnlockedVault,
    store: &VaultStore,
    reason: &str,
    mutate: F,
) -> Result<Vec<u8>, VaultError>
where
    F: FnOnce(&mut UnlockedVault) -> Result<(), VaultError>,
{
    let mut candidate = unlocked.candidate();
    mutate(&mut candidate)?;
    candidate.vault.updated_at = stillvault_core::model::now_unix();
    let bytes = candidate.serialize()?;
    store.write(&bytes, reason)?;
    unlocked.vault = candidate.vault;
    Ok(bytes)
}

/// 删除账号的事务实现（N-02）：候选库 → 加密 → 原子写入 → 成功后提交内存。
#[allow(dead_code)] // 供单元测试与后续写路径复用
pub fn delete_account_transactional(
    unlocked: &mut UnlockedVault,
    store: &VaultStore,
    account_id: Uuid,
    reason: &str,
) -> Result<Vec<u8>, VaultError> {
    update_transactional(unlocked, store, reason, |u| {
        u.vault.remove_account(account_id).map(|_| ())
    })
}

/// 删除系统的事务实现（R-01）。
#[allow(dead_code)] // 供单元测试与后续写路径复用
pub fn delete_system_transactional(
    unlocked: &mut UnlockedVault,
    store: &VaultStore,
    system_id: Uuid,
    reason: &str,
) -> Result<Vec<u8>, VaultError> {
    update_transactional(unlocked, store, reason, |u| {
        u.vault.remove_system(system_id).map(|_| ())
    })
}

/// 删除环境的事务实现（R-01）。
#[allow(dead_code)] // 供单元测试与后续写路径复用
pub fn delete_environment_transactional(
    unlocked: &mut UnlockedVault,
    store: &VaultStore,
    system_id: Uuid,
    env_id: Uuid,
    reason: &str,
) -> Result<Vec<u8>, VaultError> {
    update_transactional(unlocked, store, reason, |u| {
        u.vault.remove_environment(system_id, env_id).map(|_| ())
    })
}

#[allow(dead_code)]
pub fn sha256_hex(bytes: &[u8]) -> String {
    platform::hex_lower(&Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_kdf() -> stillvault_core::crypto::KdfParams {
        stillvault_core::crypto::KdfParams::new(8 * 1024, 1, 1, [7u8; 16]).unwrap()
    }

    /// 建一个含 1 系统 / 1 环境 / 1 账号的临时库，返回 store 与已解锁状态。
    fn seeded_store(dir: &std::path::Path) -> (VaultStore, UnlockedVault, Uuid) {
        use stillvault_core::model::{Account, Environment, System};
        std::fs::create_dir_all(dir).unwrap();
        let store = VaultStore::new(dir.join("v.svvault"));
        let (_bytes, mut u) =
            stillvault_core::format::create("pw-test", "临时库", test_kdf(), 1000).unwrap();
        let account_id = Uuid::new_v4();
        let sealed = stillvault_core::secrets::seal_password(&u.dek, account_id, "s3cret").unwrap();
        u.vault.systems.push(System {
            id: Uuid::new_v4(),
            name: "订单库".into(),
            system_type: SystemType::Database,
            notes: String::new(),
            sort_order: 0,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: Uuid::new_v4(),
                name: "生产".into(),
                preset: EnvPreset::Production,
                host: String::new(),
                notes: String::new(),
                sort_order: 0,
                accounts: vec![Account {
                    id: account_id,
                    username: "app_rw".into(),
                    role: String::new(),
                    service_name: String::new(),
                    password: sealed,
                    url: String::new(),
                    port: None,
                    notes: String::new(),
                    strength: 2,
                    password_updated_at: 0,
                    created_at: 0,
                    updated_at: 0,
                }],
            }],
        });
        let bytes = u.serialize().unwrap();
        store.write_new(&bytes).unwrap();
        (store, u, account_id)
    }

    /// N-02：删除账号必须先把候选库成功落盘，再提交内存状态。
    #[test]
    fn delete_account_persists_before_commit() {
        let dir = std::env::temp_dir().join(format!("sv-del-ok-{}", Uuid::new_v4()));
        let (store, mut u, account_id) = seeded_store(&dir);
        let bytes =
            delete_account_transactional(&mut u, &store, account_id, "单元测试").unwrap();
        assert!(u.vault.find_account(account_id).is_none(), "内存应已删除");
        let reopened = stillvault_core::format::unlock(&bytes, "pw-test").unwrap();
        assert!(
            reopened.vault.find_account(account_id).is_none(),
            "落盘内容应已删除"
        );
        assert!(store.backup_path(1).is_file(), "删除前应生成滚动备份");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// N-02：写入失败时库内容与磁盘文件都保持原状。
    #[test]
    fn delete_account_keeps_vault_when_save_fails() {
        let dir = std::env::temp_dir().join(format!("sv-del-fail-{}", Uuid::new_v4()));
        let (store, mut u, account_id) = seeded_store(&dir);
        let original = store.read().unwrap();
        // 父路径是普通文件，create_dir_all 必然失败，模拟不可写目标。
        let blocker = dir.join("blocked");
        std::fs::write(&blocker, b"x").unwrap();
        let bad_store = VaultStore::new(blocker.join("v.svvault"));
        let result = delete_account_transactional(&mut u, &bad_store, account_id, "单元测试");
        assert!(result.is_err(), "写入失败应返回错误");
        assert!(
            u.vault.find_account(account_id).is_some(),
            "失败后内存中的账号必须保留"
        );
        assert_eq!(store.read().unwrap(), original, "失败后磁盘文件必须不变");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// S-05：DEK 由 Zeroizing 持有；显式 wipe 会清空字符串。
    #[test]
    fn dek_is_zeroizing_and_wipe_clears_buffers() {
        let (_bytes, u) =
            stillvault_core::format::create("pw", "临时库", test_kdf(), 0).unwrap();
        let dek: &Zeroizing<[u8; stillvault_core::crypto::KEY_LEN]> = &u.dek;
        assert_eq!(dek.len(), 32, "DEK 应为 32 字节并由 Zeroizing 包裹");
        let mut secret = String::from("StillVault-Demo-2026!");
        wipe(&mut secret);
        assert!(secret.is_empty(), "wipe 后字符串必须为空");
    }

    /// R-01：删除系统必须先把候选库成功落盘，再提交内存。
    #[test]
    fn delete_system_persists_before_commit() {
        let dir = std::env::temp_dir().join(format!("sv-delsys-ok-{}", Uuid::new_v4()));
        let (store, mut u, _account_id) = seeded_store(&dir);
        let system_id = u.vault.systems[0].id;
        let bytes =
            delete_system_transactional(&mut u, &store, system_id, "单元测试").unwrap();
        assert!(u.vault.systems.is_empty(), "内存中的系统应已删除");
        let reopened = stillvault_core::format::unlock(&bytes, "pw-test").unwrap();
        assert!(reopened.vault.systems.is_empty(), "落盘内容应已删除系统");
        assert!(store.backup_path(1).is_file(), "删除前应生成滚动备份");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R-01：删除系统写入失败时，内存与磁盘都保持原状。
    #[test]
    fn delete_system_keeps_vault_when_save_fails() {
        let dir = std::env::temp_dir().join(format!("sv-delsys-fail-{}", Uuid::new_v4()));
        let (store, mut u, _account_id) = seeded_store(&dir);
        let system_id = u.vault.systems[0].id;
        let original = store.read().unwrap();
        let blocker = dir.join("blocked");
        std::fs::write(&blocker, b"x").unwrap();
        let bad_store = VaultStore::new(blocker.join("v.svvault"));
        let result = delete_system_transactional(&mut u, &bad_store, system_id, "单元测试");
        assert!(result.is_err(), "写入失败应返回错误");
        assert_eq!(u.vault.systems.len(), 1, "失败后内存中的系统必须保留");
        assert_eq!(store.read().unwrap(), original, "失败后磁盘文件必须不变");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R-01：删除环境成功路径（含滚动备份）。
    #[test]
    fn delete_environment_persists_before_commit() {
        let dir = std::env::temp_dir().join(format!("sv-delenv-ok-{}", Uuid::new_v4()));
        let (store, mut u, _account_id) = seeded_store(&dir);
        let system_id = u.vault.systems[0].id;
        let env_id = u.vault.systems[0].environments[0].id;
        let bytes =
            delete_environment_transactional(&mut u, &store, system_id, env_id, "单元测试")
                .unwrap();
        assert!(
            u.vault.systems[0].environments.is_empty(),
            "内存中的环境应已删除"
        );
        let reopened = stillvault_core::format::unlock(&bytes, "pw-test").unwrap();
        assert!(
            reopened.vault.systems[0].environments.is_empty(),
            "落盘内容应已删除环境"
        );
        assert!(store.backup_path(1).is_file(), "删除前应生成滚动备份");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R-01：删除环境写入失败时，内存与磁盘都保持原状，账号不受牵连。
    #[test]
    fn delete_environment_keeps_vault_when_save_fails() {
        let dir = std::env::temp_dir().join(format!("sv-delenv-fail-{}", Uuid::new_v4()));
        let (store, mut u, account_id) = seeded_store(&dir);
        let system_id = u.vault.systems[0].id;
        let env_id = u.vault.systems[0].environments[0].id;
        let original = store.read().unwrap();
        let blocker = dir.join("blocked");
        std::fs::write(&blocker, b"x").unwrap();
        let bad_store = VaultStore::new(blocker.join("v.svvault"));
        let result =
            delete_environment_transactional(&mut u, &bad_store, system_id, env_id, "单元测试");
        assert!(result.is_err(), "写入失败应返回错误");
        assert_eq!(
            u.vault.systems[0].environments.len(),
            1,
            "失败后内存中的环境必须保留"
        );
        assert!(
            u.vault.find_account(account_id).is_some(),
            "失败后环境下的账号也必须保留"
        );
        assert_eq!(store.read().unwrap(), original, "失败后磁盘文件必须不变");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R-01：任意编辑类写操作（以重命名系统为例）都遵循「写成功才提交」。
    #[test]
    fn edit_rolls_back_when_save_fails() {
        let dir = std::env::temp_dir().join(format!("sv-edit-fail-{}", Uuid::new_v4()));
        let (store, mut u, _account_id) = seeded_store(&dir);
        let system_id = u.vault.systems[0].id;
        let original = store.read().unwrap();
        let blocker = dir.join("blocked");
        std::fs::write(&blocker, b"x").unwrap();
        let bad_store = VaultStore::new(blocker.join("v.svvault"));
        let result = update_transactional(&mut u, &bad_store, "单元测试", |u| {
            u.vault.find_system_mut(system_id).unwrap().name = "改过的名字".into();
            Ok(())
        });
        assert!(result.is_err(), "写入失败应返回错误");
        assert_eq!(
            u.vault.systems[0].name, "订单库",
            "失败后内存中的名称必须保持原状"
        );
        assert_eq!(store.read().unwrap(), original, "失败后磁盘文件必须不变");

        // 换成可写目标后同一修改应成功提交。
        let ok = update_transactional(&mut u, &store, "单元测试", |u| {
            u.vault.find_system_mut(system_id).unwrap().name = "改过的名字".into();
            Ok(())
        });
        assert!(ok.is_ok(), "可写时应成功");
        assert_eq!(u.vault.systems[0].name, "改过的名字");
        let reopened =
            stillvault_core::format::unlock(&store.read().unwrap(), "pw-test").unwrap();
        assert_eq!(reopened.vault.systems[0].name, "改过的名字");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 1.0.4：账号在同一系统内切换环境后，分组、计数与详情同步；重开库仍在新环境。
    #[test]
    fn account_env_switch_persists_and_regroups() {
        use stillvault_core::model::Environment;
        let dir = std::env::temp_dir().join(format!("sv-env-{}", Uuid::new_v4()));
        let (store, mut u, account_id) = seeded_store(&dir);
        let system_id = u.vault.systems[0].id;
        let original_env = u.vault.systems[0].environments[0].id;
        let new_env = Uuid::new_v4();
        update_transactional(&mut u, &store, "新增环境", |u| {
            let sys = u.vault.find_system_mut(system_id).unwrap();
            sys.environments.push(Environment {
                id: new_env,
                name: "预发".into(),
                preset: EnvPreset::Staging,
                host: String::new(),
                notes: String::new(),
                sort_order: 2,
                accounts: Vec::new(),
            });
            Ok(())
        })
        .unwrap();
        let bytes = update_transactional(&mut u, &store, "切换账号环境", |u| {
            u.vault.move_account_to_env(account_id, new_env)
        })
        .unwrap();
        assert_eq!(u.vault.find_environment(original_env).unwrap().1.accounts.len(), 0);
        assert_eq!(u.vault.find_environment(new_env).unwrap().1.accounts.len(), 1);

        let reopened = stillvault_core::format::unlock(&bytes, "pw-test").unwrap();
        let (_, env, acc) = reopened.vault.find_account(account_id).unwrap();
        assert_eq!(env.id, new_env, "重开库后账号应在新环境");
        assert_eq!(acc.username, "app_rw");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 1.0.4：切换环境失败（目标环境不存在）时，内存与磁盘都保持原状。
    #[test]
    fn account_env_switch_failure_keeps_vault() {
        let dir = std::env::temp_dir().join(format!("sv-envfail-{}", Uuid::new_v4()));
        let (store, mut u, account_id) = seeded_store(&dir);
        let before = serde_json::to_string(&u.vault).unwrap();
        let err = update_transactional(&mut u, &store, "切换账号环境", |u| {
            u.vault.move_account_to_env(account_id, Uuid::new_v4())
        });
        assert!(err.is_err());
        assert_eq!(before, serde_json::to_string(&u.vault).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 1.0.4：服务名写入走事务路径，保存后可读回；清空后同样落盘。
    #[test]
    fn service_name_persists_and_clears() {
        let dir = std::env::temp_dir().join(format!("sv-svc-{}", Uuid::new_v4()));
        let (store, mut u, account_id) = seeded_store(&dir);
        let bytes = update_transactional(&mut u, &store, "单元测试", |u| {
            let a = u.vault.find_account_mut(account_id).unwrap();
            a.service_name = "ORCLPDB1".into();
            Ok(())
        })
        .unwrap();
        let reopened = stillvault_core::format::unlock(&bytes, "pw-test").unwrap();
        let (_, _, a) = reopened.vault.find_account(account_id).unwrap();
        assert_eq!(a.service_name, "ORCLPDB1", "服务名应已落盘");

        let bytes = update_transactional(&mut u, &store, "单元测试", |u| {
            let a = u.vault.find_account_mut(account_id).unwrap();
            a.service_name.clear();
            Ok(())
        })
        .unwrap();
        let reopened = stillvault_core::format::unlock(&bytes, "pw-test").unwrap();
        let (_, _, a) = reopened.vault.find_account(account_id).unwrap();
        assert!(a.service_name.is_empty(), "清空后应落盘为空");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ctrl_c_copies_password_when_not_typing() {
        assert_eq!(
            copy_shortcut(true, false, false),
            CopyShortcut::Password,
            "Ctrl+C 应复制密码"
        );
        assert_eq!(
            copy_shortcut(false, true, false),
            CopyShortcut::Username,
            "Ctrl+Shift+C 应复制用户名"
        );
        assert_eq!(copy_shortcut(false, false, false), CopyShortcut::None);
    }

    #[test]
    fn ctrl_c_does_not_hijack_text_editing() {
        assert_eq!(
            copy_shortcut(true, false, true),
            CopyShortcut::None,
            "聚焦输入框时 Ctrl+C 必须交给文本编辑"
        );
        assert_eq!(copy_shortcut(false, true, true), CopyShortcut::None);
    }

    #[test]
    fn new_system_selection_drops_previous_account() {
        let mut sel = Selection::default();
        sel.system = Some(Uuid::new_v4());
        sel.env = Some(Uuid::new_v4());
        sel.account = Some(Uuid::new_v4());
        let new_id = Uuid::new_v4();
        sel.reset_for_new_system(new_id);
        assert_eq!(sel.system, Some(new_id));
        assert_eq!(sel.env, None, "新建系统后不得保留旧环境");
        assert_eq!(sel.account, None, "新建系统后不得保留旧账号详情");
    }
}

#[allow(dead_code)]
pub fn cjk_font_hint() -> RichText {
    RichText::new("").font(FontId::proportional(13.0))
}

#[allow(dead_code)]
pub fn env_preset_from_name(name: &str) -> EnvPreset {
    match name {
        "生产" => EnvPreset::Production,
        "测试" => EnvPreset::Test,
        "开发" => EnvPreset::Development,
        "预发" => EnvPreset::Staging,
        _ => EnvPreset::Custom,
    }
}

#[allow(dead_code)]
fn _unused(_: IconClick) {}
