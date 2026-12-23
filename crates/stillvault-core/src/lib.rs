//! 静匣 StillVault 核心库。
//!
//! 该 crate 不包含任何网络能力：依赖均为纯本地计算或本地文件操作。
//! 安全边界见 `docs/adr/0001-tech-stack.md` 与 `docs/adr/0002-vault-format.md`。

pub mod backup;
pub mod clipboard;
pub mod crypto;
pub mod error;
pub mod format;
pub mod generator;
pub mod import;
pub mod model;
pub mod search;
pub mod secrets;
pub mod store;
pub mod throttle;

pub use error::{Result, VaultError};
pub use format::{inspect, ContainerInfo, UnlockedVault};
pub use model::*;

/// 产品版本，与安装包保持一致。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 库文件扩展名。
pub const VAULT_EXT: &str = "svvault";
/// 加密备份扩展名。
pub const BACKUP_EXT: &str = "svbak";
