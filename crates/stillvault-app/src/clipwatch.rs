//! 1.0.5（R-05）：剪贴板自动清除的独立计时线程。
//!
//! 1.0.4 的清除逻辑挂在 `App::tick` 里，隐藏到托盘后 egui 帧循环基本静止，
//! 「20 秒自动清除」会跟着暂停——复制密码后隐藏，超时仍能粘贴。
//! 1.0.5 把计时搬到独立线程：按**绝对 deadline** 等待，与 UI 是否重绘无关。
//!
//! 安全约束：
//! - 只清除「内容仍等于本次复制写入值」的剪贴板（比对内容指纹），避免误清用户之后复制的内容；
//! - 新的复制会覆盖旧的 deadline（取消旧计时）；
//! - 锁定 / 退出时立即清空并取消计时；
//! - 线程随 `ClipboardTimer` 一起结束，不阻塞进程退出。

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};

/// 剪贴板后端：真实实现读写系统剪贴板，单测注入内存实现。
pub trait ClipBackend: Send + Sync {
    fn read(&self) -> Option<String>;
    fn clear(&self);
}

/// 到期时的判定结果（不触碰剪贴板，便于单测）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpiryAction {
    /// 内容仍是本次复制写入的值：应当清空。
    Clear,
    /// 内容已被用户替换：保留，避免误清。
    KeepUserContent,
    /// 剪贴板为空或不可读：无需处理。
    Skip,
}

/// 计时线程向 UI 汇报的事件，用于 Toast（不影响清除本身）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipEvent {
    /// 已按策略清空。
    Cleared,
    /// 到期但内容已不是本应用写入的值，保留。
    KeptUserContent,
}

enum Command {
    Arm { digest: [u8; 32], deadline_ms: i64 },
    Cancel,
    ClearNow,
    Shutdown,
}

pub fn digest_of(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

/// 到期判定：只有内容指纹一致且非空才清空。
pub fn expiry_action(digest: &[u8; 32], current: Option<&str>) -> ExpiryAction {
    match current {
        None => ExpiryAction::Skip,
        Some(t) if t.is_empty() => ExpiryAction::Skip,
        Some(t) if &digest_of(t) == digest => ExpiryAction::Clear,
        Some(_) => ExpiryAction::KeepUserContent,
    }
}

/// 距离 deadline 还要等多久（已到期返回 0）。
pub fn wait_until(deadline_ms: i64, now_ms: i64) -> Duration {
    if now_ms >= deadline_ms {
        Duration::ZERO
    } else {
        Duration::from_millis((deadline_ms - now_ms) as u64)
    }
}

type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

pub struct ClipboardTimer {
    tx: Sender<Command>,
    rx: Receiver<ClipEvent>,
}

impl ClipboardTimer {
    /// 生产环境：系统剪贴板 + 系统时钟。
    pub fn new() -> Self {
        Self::with_backend(
            Arc::new(SystemClipboard),
            Arc::new(crate::platform::now_ms),
        )
    }

    /// 可注入后端与时钟，供单测使用。
    pub fn with_backend(backend: Arc<dyn ClipBackend>, clock: Clock) -> Self {
        let (tx, cmd_rx) = channel::<Command>();
        let (ev_tx, rx) = channel::<ClipEvent>();
        std::thread::Builder::new()
            .name("stillvault-clip".into())
            .spawn(move || run_loop(backend, clock, cmd_rx, ev_tx))
            .ok();
        Self { tx, rx }
    }

    /// 登记一次复制：`seconds` 为 0 表示不自动清除（仍会取消旧计时）。
    pub fn arm(&self, digest: [u8; 32], seconds: u32, now_ms: i64) {
        if seconds == 0 {
            let _ = self.tx.send(Command::Cancel);
            return;
        }
        let deadline_ms = now_ms.saturating_add(seconds as i64 * 1000);
        let _ = self.tx.send(Command::Arm { digest, deadline_ms });
    }

    /// 取消计时（不改变剪贴板内容）。
    pub fn cancel(&self) {
        let _ = self.tx.send(Command::Cancel);
    }

    /// 立即清空剪贴板并取消计时（锁定 / 托盘退出 / 退出应用）。
    pub fn clear_now(&self) {
        let _ = self.tx.send(Command::ClearNow);
    }

    /// 非阻塞取出计时线程的汇报事件；每帧调用一次。
    pub fn poll_events(&self) -> Vec<ClipEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

impl Drop for ClipboardTimer {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
    }
}

struct SystemClipboard;

impl ClipBackend for SystemClipboard {
    fn read(&self) -> Option<String> {
        crate::platform::clipboard_get_text()
    }

    fn clear(&self) {
        let _ = crate::platform::clear_clipboard();
    }
}

fn run_loop(
    backend: Arc<dyn ClipBackend>,
    clock: Clock,
    rx: Receiver<Command>,
    events: Sender<ClipEvent>,
) {
    let mut armed: Option<([u8; 32], i64)> = None;
    loop {
        let timeout = match armed {
            None => Duration::from_secs(30),
            Some((_, deadline)) => wait_until(deadline, clock()),
        };
        match rx.recv_timeout(timeout) {
            Ok(Command::Arm { digest, deadline_ms }) => armed = Some((digest, deadline_ms)),
            Ok(Command::Cancel) => armed = None,
            Ok(Command::ClearNow) => {
                armed = None;
                backend.clear();
            }
            Ok(Command::Shutdown) => break,
            Err(RecvTimeoutError::Timeout) => {
                let Some((digest, deadline)) = armed else { continue };
                if clock() < deadline {
                    continue;
                }
                armed = None;
                let current = backend.read();
                match expiry_action(&digest, current.as_deref()) {
                    ExpiryAction::Clear => {
                        backend.clear();
                        let _ = events.send(ClipEvent::Cleared);
                    }
                    ExpiryAction::KeepUserContent => {
                        let _ = events.send(ClipEvent::KeptUserContent);
                    }
                    ExpiryAction::Skip => {}
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct MockClip {
        text: Mutex<String>,
        clears: AtomicUsize,
    }

    impl MockClip {
        fn new(text: &str) -> Self {
            Self {
                text: Mutex::new(text.to_string()),
                clears: AtomicUsize::new(0),
            }
        }

        fn set(&self, text: &str) {
            *self.text.lock().unwrap() = text.to_string();
        }

        fn get(&self) -> String {
            self.text.lock().unwrap().clone()
        }
    }

    impl ClipBackend for MockClip {
        fn read(&self) -> Option<String> {
            Some(self.get())
        }

        fn clear(&self) {
            self.clears.fetch_add(1, Ordering::SeqCst);
            self.text.lock().unwrap().clear();
        }
    }

    fn timer(clip: &Arc<MockClip>) -> ClipboardTimer {
        ClipboardTimer::with_backend(clip.clone(), Arc::new(crate::platform::now_ms))
    }

    #[test]
    fn expiry_action_only_clears_own_content() {
        let digest = digest_of("secret");
        assert_eq!(expiry_action(&digest, Some("secret")), ExpiryAction::Clear);
        assert_eq!(
            expiry_action(&digest, Some("user-typed")),
            ExpiryAction::KeepUserContent,
            "用户后来复制的内容不能被误清"
        );
        assert_eq!(expiry_action(&digest, Some("")), ExpiryAction::Skip);
        assert_eq!(expiry_action(&digest, None), ExpiryAction::Skip);
    }

    #[test]
    fn wait_until_never_negative() {
        assert_eq!(wait_until(1_500, 1_000), Duration::from_millis(500));
        assert_eq!(wait_until(1_000, 1_000), Duration::ZERO);
        assert_eq!(wait_until(900, 1_000), Duration::ZERO);
    }

    #[test]
    fn clears_after_deadline_without_ui_ticks() {
        let clip = Arc::new(MockClip::new("secret"));
        let t = timer(&clip);
        t.arm(digest_of("secret"), 1, crate::platform::now_ms());
        // 不调用任何 UI/poll：计时线程自己到期清除。
        std::thread::sleep(Duration::from_millis(1_400));
        assert_eq!(clip.get(), "", "到期后应由后台线程清空");
        assert_eq!(clip.clears.load(Ordering::SeqCst), 1);
        assert_eq!(t.poll_events(), vec![ClipEvent::Cleared]);
    }

    #[test]
    fn keeps_user_replacement() {
        let clip = Arc::new(MockClip::new("secret"));
        let t = timer(&clip);
        t.arm(digest_of("secret"), 1, crate::platform::now_ms());
        clip.set("user-typed");
        std::thread::sleep(Duration::from_millis(1_400));
        assert_eq!(clip.get(), "user-typed", "内容已变，不得清空");
        assert_eq!(clip.clears.load(Ordering::SeqCst), 0);
        assert_eq!(t.poll_events(), vec![ClipEvent::KeptUserContent]);
    }

    #[test]
    fn new_copy_replaces_old_deadline() {
        let clip = Arc::new(MockClip::new("first"));
        let t = timer(&clip);
        let now = crate::platform::now_ms();
        t.arm(digest_of("first"), 1, now);
        // 立刻改成第二次复制：旧 deadline 必须失效。
        clip.set("second");
        t.arm(digest_of("second"), 3, now);
        std::thread::sleep(Duration::from_millis(1_400));
        assert_eq!(clip.get(), "second", "旧计时不得清除新内容");
        std::thread::sleep(Duration::from_millis(2_000));
        assert_eq!(clip.get(), "", "新 deadline 到期后清除");
    }

    #[test]
    fn cancel_and_clear_now() {
        let clip = Arc::new(MockClip::new("secret"));
        let t = timer(&clip);
        t.arm(digest_of("secret"), 1, crate::platform::now_ms());
        t.cancel();
        std::thread::sleep(Duration::from_millis(1_400));
        assert_eq!(clip.get(), "secret", "取消后不再自动清除");

        t.clear_now();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(clip.get(), "", "立即清除必须生效");
        assert!(t.poll_events().is_empty(), "立即清除不产生到期事件");
    }
}
