//! 1.0.5 新增：单实例「唤出已有窗口」信令。
//!
//! 唯一性仍由 `platform::acquire_app_lock()` 的文件锁保证；本模块只解决
//! 「第二个进程如何让已有实例把窗口显示出来」，包括已有实例窗口尚未创建的启动竞态。
//!
//! Windows 使用自动复位的命名事件 `Local\StillVault.Show.1`：
//! - 主实例启动时 `CreateEventW`，并起 watcher 线程等待；
//! - 第二个进程 `OpenEventW` + `SetEvent` 后立即退出；
//! - watcher 收到信号后在限定时间内反复尝试恢复窗口。
//!
//! 其他平台没有托盘与多开唤出需求，退化为 no-op（第二个进程仍会因文件锁失败而退出）。

use std::time::Duration;

/// 命名事件名。`Local\` 前缀表示只在当前登录会话内可见。
pub const INSTANCE_EVENT_NAME: &str = "Local\\StillVault.Show.1";

/// 第二个进程等待已有实例创建事件的上限。
pub const NOTIFY_TIMEOUT: Duration = Duration::from_secs(2);

/// watcher 收到信号后恢复窗口的上限（覆盖「窗口尚未创建」的竞态）。
pub const SHOW_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceRole {
    /// 拿到文件锁：本进程就是主实例。
    Primary,
    /// 未拿到文件锁：已有实例在运行，应发信令后退出。
    Secondary,
}

/// 文件锁结果 → 本进程角色。
pub fn role_for(lock_acquired: bool) -> InstanceRole {
    if lock_acquired {
        InstanceRole::Primary
    } else {
        InstanceRole::Secondary
    }
}

/// 重试判定：尚未成功且未超时就继续。
pub fn keep_retrying(found: bool, elapsed: Duration, timeout: Duration) -> bool {
    !found && elapsed < timeout
}

/// 主实例调用：创建命名事件并启动 watcher 线程。
pub fn install() {
    #[cfg(windows)]
    imp::install();
}

/// 第二个进程调用：通知已有实例显示窗口。返回是否成功送达。
pub fn notify_existing(timeout: Duration) -> bool {
    #[cfg(windows)]
    {
        imp::notify_existing(timeout)
    }
    #[cfg(not(windows))]
    {
        let _ = timeout;
        false
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, WAIT_EVENT, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    };

    use super::{keep_retrying, INSTANCE_EVENT_NAME, SHOW_TIMEOUT};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// `HANDLE` 是裸指针，事件句柄本身可跨线程使用；这里显式声明 Send 以移交给 watcher 线程。
    struct SendHandle(HANDLE);
    unsafe impl Send for SendHandle {}

    impl SendHandle {
        fn wait(&self, ms: u32) -> WAIT_EVENT {
            unsafe { WaitForSingleObject(self.0, ms) }
        }

        fn close(self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    pub fn install() {
        let name = wide(INSTANCE_EVENT_NAME);
        // 自动复位（bManualReset = 0）、初始未触发（bInitialState = 0）。
        let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return;
        }
        let handle = SendHandle(handle);
        std::thread::Builder::new()
            .name("stillvault-instance".into())
            .spawn(move || {
                loop {
                    match handle.wait(500) {
                        WAIT_OBJECT_0 => {
                            crate::platform::show_main_window_retry(SHOW_TIMEOUT);
                        }
                        WAIT_TIMEOUT => {}
                        // 句柄失效或出错：结束 watcher。
                        _ => break,
                    }
                }
                handle.close();
            })
            .ok();
    }

    pub fn notify_existing(timeout: std::time::Duration) -> bool {
        let name = wide(INSTANCE_EVENT_NAME);
        let start = std::time::Instant::now();
        loop {
            let handle: HANDLE = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
            if !handle.is_null() {
                let ok = unsafe { SetEvent(handle) } != 0;
                unsafe { CloseHandle(handle) };
                if ok {
                    return true;
                }
            }
            if !keep_retrying(false, start.elapsed(), timeout) {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_result_decides_role() {
        assert_eq!(role_for(true), InstanceRole::Primary);
        assert_eq!(role_for(false), InstanceRole::Secondary);
    }

    #[test]
    fn retry_stops_on_success_or_timeout() {
        let t = Duration::from_secs(3);
        assert!(keep_retrying(false, Duration::from_millis(0), t));
        assert!(
            !keep_retrying(true, Duration::from_millis(0), t),
            "已找到窗口就不应继续重试"
        );
        assert!(
            !keep_retrying(false, Duration::from_secs(3), t),
            "达到上限后必须放弃，避免第二个进程卡死"
        );
    }

    #[test]
    fn event_name_is_session_local() {
        assert!(
            INSTANCE_EVENT_NAME.starts_with("Local\\"),
            "事件名应限定在当前登录会话，避免跨用户会话误唤"
        );
        assert!(
            NOTIFY_TIMEOUT > Duration::ZERO && SHOW_TIMEOUT > Duration::ZERO,
            "两个超时都必须为正，否则启动竞态下会直接放弃"
        );
    }
}
