use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fs2::FileExt;
use sha2::{Digest, Sha256};

pub const APP_TITLE: &str = "静匣 StillVault";

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn format_time(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "—".to_string())
}

pub fn format_date(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "—".to_string())
}

pub fn format_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.2} MB", n as f64 / 1024.0 / 1024.0)
    }
}

pub fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn sha256_file(path: &Path) -> Option<[u8; 32]> {
    let bytes = std::fs::read(path).ok()?;
    Some(Sha256::digest(&bytes).into())
}

pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("STILLVAULT_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("StillVault")
}

pub fn default_vault_path() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("StillVault")
        .join(format!("vault.{}", stillvault_core::VAULT_EXT))
}

pub fn default_backup_path() -> PathBuf {
    let ts = chrono::Local::now().format("%Y-%m-%d-%H%M").to_string();
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("StillVault")
        .join("Backups")
        .join(format!("vault-{}.{}", ts, stillvault_core::BACKUP_EXT))
}

/// 单实例锁：同一用户在配置目录下只允许一个进程。
pub fn acquire_app_lock() -> Result<std::fs::File, String> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录：{}", e))?;
    let path = dir.join("instance.lock");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| format!("无法打开实例锁：{}", e))?;
    file.try_lock_exclusive().map_err(|_| {
        "静匣已在运行。请切换到已打开的窗口（本进程即将退出）。".to_string()
    })?;
    Ok(file)
}

pub fn focus_existing_window() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
        };
        let title: Vec<u16> = APP_TITLE
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

/// 判断当前是否处于锁屏/安全桌面（Windows）。其他平台恒为 false。
pub fn spawn_session_lock_watcher() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    #[cfg(windows)]
    {
        use std::sync::atomic::Ordering;
        let flag2 = flag.clone();
        std::thread::Builder::new()
            .name("session-lock-watcher".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(800));
                let locked = !input_desktop_available();
                if locked {
                    flag2.store(true, Ordering::SeqCst);
                }
            })
            .ok();
    }
    flag
}

#[cfg(windows)]
fn input_desktop_available() -> bool {
    use windows_sys::Win32::System::StationsAndDesktops::{
        CloseDesktop, OpenInputDesktop, DESKTOP_READOBJECTS,
    };
    unsafe {
        let h = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if h.is_null() {
            false
        } else {
            CloseDesktop(h);
            true
        }
    }
}

// ---------------- 剪贴板 ----------------

pub fn clipboard_set_secure(text: &str) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("无法访问剪贴板：{}", e))?;
    cb.set_text(text.to_owned())
        .map_err(|e| format!("无法写入剪贴板：{}", e))?;
    #[cfg(windows)]
    mark_clipboard_private();
    Ok(())
}

pub fn clipboard_get_text() -> Option<String> {
    let mut cb = arboard::Clipboard::new().ok()?;
    cb.get_text().ok()
}

pub fn clipboard_clear_if_matches(expected: &str) -> Result<bool, String> {
    let Some(current) = clipboard_get_text() else {
        return Ok(false);
    };
    if current != expected {
        return Ok(false);
    }
    clear_clipboard()?;
    Ok(true)
}

pub fn clear_clipboard() -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("无法访问剪贴板：{}", e))?;
    cb.clear().map_err(|e| format!("清空剪贴板失败：{}", e))
}

/// 标记剪贴板内容不进入 Windows 剪贴板历史与云剪贴板。
#[cfg(windows)]
fn mark_clipboard_private() {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT};
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return;
        }
        for name in ["CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let fmt = RegisterClipboardFormatW(wide.as_ptr());
            if fmt == 0 {
                continue;
            }
            let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4);
            if h.is_null() {
                continue;
            }
            let p = GlobalLock(h);
            if !p.is_null() {
                *(p as *mut u32) = 0;
                GlobalUnlock(h);
            }
            SetClipboardData(fmt, h);
        }
        let wide: Vec<u16> = "ExcludeClipboardContentFromMonitorProcessing"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let fmt = RegisterClipboardFormatW(wide.as_ptr());
        if fmt != 0 {
            SetClipboardData(fmt, std::ptr::null_mut());
        }
        CloseClipboard();
    }
}

// ---------------- 文件对话框 ----------------

#[cfg(windows)]
pub fn pick_open_file(title: &str, filter_name: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter_name, &[ext])
        .pick_file()
}

#[cfg(not(windows))]
pub fn pick_open_file(_title: &str, _filter_name: &str, _ext: &str) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
pub fn pick_save_file(title: &str, default_path: &Path, filter_name: &str, ext: &str) -> Option<PathBuf> {
    let mut dlg = rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter_name, &[ext]);
    if let Some(dir) = default_path.parent() {
        dlg = dlg.set_directory(dir);
    }
    if let Some(name) = default_path.file_name() {
        dlg = dlg.set_file_name(name.to_string_lossy().to_string());
    }
    dlg.save_file()
}

#[cfg(not(windows))]
pub fn pick_save_file(
    _title: &str,
    _default_path: &Path,
    _filter_name: &str,
    _ext: &str,
) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
pub fn pick_directory(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}

#[cfg(not(windows))]
pub fn pick_directory(_title: &str) -> Option<PathBuf> {
    None
}

pub fn open_in_file_manager(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

/// 检查目录是否可写：创建并立即删除一个临时文件。
pub fn directory_writable(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("无法创建目录：{}", e))?;
    let probe = dir.join(format!(".stillvault-write-test-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(e) => Err(format!("目录不可写：{}", e)),
    }
}

pub fn exe_sha256() -> Option<[u8; 32]> {
    let exe = std::env::current_exe().ok()?;
    sha256_file(&exe)
}

pub fn build_target() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

pub struct Diagnostic<'a> {
    pub version: &'a str,
    pub time: String,
    pub error: &'a str,
    pub vault_path: &'a Path,
    pub file_size: u64,
    pub kdf_desc: String,
}

pub fn diagnostic_text(d: &Diagnostic<'_>) -> String {
    format!(
        "静匣 StillVault 诊断信息\n版本：{}\n构建目标：{}\n生成时间：{}\n\n错误：{}\n库路径：{}\n文件大小：{}\nKDF：{}\n\n本文件不含任何凭据、主密码、密钥或密文内容。\n",
        d.version,
        build_target(),
        d.time,
        d.error,
        d.vault_path.display(),
        d.file_size,
        d.kdf_desc
    )
}

#[allow(dead_code)]
pub fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
