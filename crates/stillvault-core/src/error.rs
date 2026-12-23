use std::path::PathBuf;

/// 核心层错误。所有面向用户的错误都带中文说明，界面直接展示。
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("文件操作失败：{0}")]
    Io(#[from] std::io::Error),

    #[error("库文件不完整或已被截断")]
    Truncated,

    #[error("不是静匣库文件（文件头不匹配）")]
    BadMagic,

    #[error("文件版本 {0} 不受支持，请使用更新版本的静匣")]
    UnsupportedVersion(u16),

    #[error("库结构版本 {0} 不受支持")]
    UnsupportedSchema(u32),

    #[error("完整性校验未通过：文件已损坏或被修改")]
    ChecksumMismatch,

    #[error("库文件已损坏：{0}")]
    Corrupt(&'static str),

    #[error("主密码错误")]
    WrongPassword,

    #[error("KDF 参数超出允许范围或已损坏")]
    InvalidKdfParams,

    #[error("加密失败")]
    Encrypt,

    #[error("解密失败")]
    Decrypt,

    #[error("库结构无效：{0}")]
    InvalidVault(String),

    #[error("路径不可写：{0}")]
    NotWritable(PathBuf),

    #[error("库文件不存在：{0}")]
    FileMissing(PathBuf),

    #[error("库文件正被另一个实例使用：{0}")]
    Locked(PathBuf),

    #[error("备份口令错误或文件已损坏")]
    BackupAuth,

    #[error("CSV 文件无法解析：{0}")]
    Csv(String),

    #[error("系统随机源不可用")]
    Random,

    #[error("该功能需要先解锁密码库")]
    VaultLocked,

    #[error("未找到对象：{0}")]
    NotFound(String),

    #[error("数据校验失败：{0}")]
    Validation(String),

    #[error("序列化失败：{0}")]
    Serde(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, VaultError>;
