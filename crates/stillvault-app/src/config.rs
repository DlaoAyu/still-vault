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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub vault_path: Option<PathBuf>,
    #[serde(default)]
    pub window: Option<WindowState>,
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
            _ => {
                if let Some(rest) = a.strip_prefix("--vault=") {
                    args.vault = Some(PathBuf::from(rest));
                }
            }
        }
    }
    args
}
