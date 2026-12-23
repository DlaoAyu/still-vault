use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::platform;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
}

/// 关闭主窗口时的行为（1.0.4 新增，随 config 持久化）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseBehavior {
    /// 直接退出（默认，与 1.0.3 行为一致）。
    Quit,
    /// 最小化到系统托盘，程序继续在后台运行。
    MinimizeToTray,
}

impl Default for CloseBehavior {
    fn default() -> Self {
        Self::Quit
    }
}

impl CloseBehavior {
    pub fn label(self) -> &'static str {
        match self {
            CloseBehavior::Quit => "直接退出",
            CloseBehavior::MinimizeToTray => "最小化到系统托盘",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            CloseBehavior::Quit => "quit",
            CloseBehavior::MinimizeToTray => "minimize_to_tray",
        }
    }

    pub fn from_slug(s: &str) -> Self {
        match s {
            "minimize_to_tray" => CloseBehavior::MinimizeToTray,
            _ => CloseBehavior::Quit,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub vault_path: Option<PathBuf>,
    #[serde(default)]
    pub window: Option<WindowState>,
    /// 锁屏/休眠时自动锁定（1.0.4 新增）。默认开启，保持 1.0.3 行为。
    #[serde(default = "default_true")]
    pub lock_on_session_lock: bool,
    /// 关闭按钮行为（1.0.4 新增）。
    #[serde(default)]
    pub close_behavior: CloseBehavior,
    /// 是否已经提示过「关闭到托盘」（1.0.4 新增）：只提示一次。
    #[serde(default)]
    pub tray_hint_shown: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            vault_path: None,
            window: None,
            lock_on_session_lock: true,
            close_behavior: CloseBehavior::Quit,
            tray_hint_shown: false,
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = platform::config_dir().join("config.json");
        std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = platform::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let tmp = dir.join("config.json.tmp");
            if std::fs::write(&tmp, &bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }

    pub fn set_vault(&mut self, path: &Path) {
        self.vault_path = Some(path.to_path_buf());
        self.save();
    }
}

#[derive(Default, Debug)]
pub struct Args {
    pub vault: Option<PathBuf>,
    pub smoke: bool,
    pub hold_secs: Option<u64>,
    /// 窗口逻辑尺寸（宽, 高）。仅用于 GUI 回归/截图，不改变默认行为。
    pub window_size: Option<(f32, f32)>,
    /// UI 缩放系数（1.0 = 100%，1.5 = 150%，2.0 = 200%）。仅用于 GUI 回归/截图。
    pub ui_scale: Option<f32>,
}

fn parse_size(s: &str) -> Option<(f32, f32)> {
    let (w, h) = s.split_once(['x', 'X', '*'])?;
    let w: f32 = w.trim().parse().ok()?;
    let h: f32 = h.trim().parse().ok()?;
    if w >= 320.0 && h >= 240.0 && w.is_finite() && h.is_finite() {
        Some((w, h))
    } else {
        None
    }
}

pub fn parse_args() -> Args {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--vault" => {
                if let Some(v) = it.next() {
                    args.vault = Some(PathBuf::from(v));
                }
            }
            "--smoke" | "--smoke-test" => args.smoke = true,
            "--hold-secs" => {
                args.hold_secs = it.next().and_then(|v| v.parse().ok());
            }
            "--window-size" => {
                if let Some(v) = it.next() {
                    args.window_size = parse_size(&v);
                }
            }
            "--ui-scale" => {
                if let Some(v) = it.next() {
                    args.ui_scale = v.parse::<f32>().ok().map(|f| f.clamp(1.0, 3.0));
                }
            }
            _ => {
                if let Some(rest) = a.strip_prefix("--vault=") {
                    args.vault = Some(PathBuf::from(rest));
                } else if let Some(rest) = a.strip_prefix("--window-size=") {
                    args.window_size = parse_size(rest);
                } else if let Some(rest) = a.strip_prefix("--ui-scale=") {
                    args.ui_scale = rest.parse::<f32>().ok().map(|f| f.clamp(1.0, 3.0));
                }
            }
        }
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_defaults_keep_previous_behavior() {
        // 1.0.3 的 config.json 只有 vault_path / window 两个字段。
        let json = r#"{"vault_path":"C:\\Users\\a\\v.svvault"}"#;
        let cfg: AppConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.lock_on_session_lock, "旧配置必须默认开启锁屏锁定");
        assert_eq!(cfg.close_behavior, CloseBehavior::Quit, "旧配置默认直接退出");
        assert!(!cfg.tray_hint_shown, "首次关闭到托盘应提示");
    }

    #[test]
    fn new_fields_round_trip() {
        let mut cfg = AppConfig::default();
        cfg.lock_on_session_lock = false;
        cfg.close_behavior = CloseBehavior::MinimizeToTray;
        cfg.tray_hint_shown = true;
        let text = serde_json::to_string(&cfg).unwrap();
        let back: AppConfig = serde_json::from_str(&text).unwrap();
        assert!(!back.lock_on_session_lock);
        assert_eq!(back.close_behavior, CloseBehavior::MinimizeToTray);
        assert!(back.tray_hint_shown);
        assert_eq!(
            serde_json::to_string(&CloseBehavior::MinimizeToTray).unwrap(),
            "\"minimize_to_tray\"",
            "持久化字段值必须稳定，便于人工检查 config.json"
        );
    }

    #[test]
    fn window_size_parser_rejects_garbage() {
        assert_eq!(parse_size("960x640"), Some((960.0, 640.0)));
        assert_eq!(parse_size("1440×900"), None);
        assert_eq!(parse_size("100x100"), None, "过小尺寸应被拒绝");
        assert_eq!(parse_size("abc"), None);
    }
}
