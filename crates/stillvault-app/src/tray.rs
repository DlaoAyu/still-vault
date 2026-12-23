//! 1.0.4 新增、1.0.5 修复：系统托盘（Windows）。
//!
//! 托盘图标与菜单由独立线程创建的消息窗口持有，主线程只通过 channel 接收指令：
//! 托盘线程 → 主线程：`TrayCommand::ShowWindow` / `TrayCommand::Quit`。
//! 主线程 → 托盘线程：`Tray::drop` 时向隐藏窗口投递 `WM_CLOSE`，移除图标并结束消息循环。
//!
//! 1.0.5：左键单击 / 双击 / 菜单「显示主窗口」时，托盘线程**先直接**
//! `platform::show_main_window()` 再投递指令——窗口被隐藏后主线程的重绘节奏可能
//! 变慢，不能依赖下一帧来恢复窗口。
//!
//! 图标直接取自 exe 内嵌资源（`IDI_ICON1`，ID = 1），不依赖外部文件。
//! 其他平台没有系统托盘，`Tray::new()` 返回 `None`，关闭行为退化为直接退出。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    Quit,
}

// 托盘回调消息里 lParam 携带的 Win32 鼠标消息 ID（`WM_LBUTTONUP` 等）。
pub const TRAY_LBUTTONUP: u32 = 0x0202;
pub const TRAY_LBUTTONDBLCLK: u32 = 0x0203;
pub const TRAY_RBUTTONUP: u32 = 0x0205;

/// 托盘回调消息 → 点击类型（纯函数，便于单元测试）。
pub fn event_action(msg: u32) -> crate::behavior::TrayClick {
    use crate::behavior::TrayClick;
    match msg {
        TRAY_LBUTTONUP => TrayClick::LeftClick,
        TRAY_LBUTTONDBLCLK => TrayClick::DoubleClick,
        TRAY_RBUTTONUP => TrayClick::RightClick,
        _ => TrayClick::Unknown,
    }
}

pub struct Tray {
    rx: std::sync::mpsc::Receiver<TrayCommand>,
    available: bool,
}

impl Tray {
    /// 创建托盘图标。Windows 成功返回 `Some`，其他平台恒为 `None`。
    pub fn new() -> Option<Tray> {
        #[cfg(windows)]
        {
            imp::spawn()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn available(&self) -> bool {
        self.available
    }

    /// 非阻塞取出托盘线程投递的指令；每帧调用一次。
    pub fn poll(&self) -> Vec<TrayCommand> {
        let mut out = Vec::new();
        while let Ok(cmd) = self.rx.try_recv() {
            out.push(cmd);
        }
        out
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        #[cfg(windows)]
        imp::shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behavior::{tray_click_command, TrayClick, WindowCommand};

    #[test]
    fn tray_messages_map_to_clicks() {
        assert_eq!(event_action(TRAY_LBUTTONUP), TrayClick::LeftClick);
        assert_eq!(event_action(TRAY_LBUTTONDBLCLK), TrayClick::DoubleClick);
        assert_eq!(event_action(TRAY_RBUTTONUP), TrayClick::RightClick);
        assert_eq!(event_action(0x0400 + 1), TrayClick::Unknown, "无关消息不得触发窗口动作");
    }

    #[test]
    fn left_and_double_click_restore_window() {
        for msg in [TRAY_LBUTTONUP, TRAY_LBUTTONDBLCLK] {
            assert_eq!(
                tray_click_command(event_action(msg)),
                WindowCommand::ShowAndFocus,
                "左键与双击都必须恢复主窗口"
            );
        }
        assert_eq!(
            tray_click_command(event_action(TRAY_RBUTTONUP)),
            WindowCommand::Ignore,
            "右键只弹菜单，窗口状态由菜单项决定"
        );
    }
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::sync::{Mutex, OnceLock};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW, PostMessageW, PostQuitMessage,
        RegisterClassW, SetForegroundWindow, TrackPopupMenu, TranslateMessage, MF_SEPARATOR,
        MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY,
        WNDCLASSW, WS_OVERLAPPED,
    };

    use super::{event_action, Tray, TrayCommand};
    use crate::behavior::{TRAY_MENU_QUIT, TRAY_MENU_SHOW};

    const TRAY_MSG: u32 = WM_APP + 1;
    const TRAY_UID: u32 = 1;
    const TRAY_CLASS: &str = "StillVaultTrayWnd";
    /// exe 资源里的图标 ID（build.rs 用 windres 写入 `IDI_ICON1 ICON`，值为 1）。
    const APP_ICON_RESOURCE: u16 = 1;

    static TO_MAIN: OnceLock<Mutex<Sender<TrayCommand>>> = OnceLock::new();
    static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);

    /// `NOTIFYICONDATAW` 内含 HWND/HICON 裸指针，仅由托盘窗口过程所在的同一线程访问；
    /// 放在 static 里需要显式声明 Send。
    struct NidCell(Option<NOTIFYICONDATAW>);
    unsafe impl Send for NidCell {}
    static TRAY_NID: OnceLock<Mutex<NidCell>> = OnceLock::new();

    fn send(cmd: TrayCommand) {
        if let Some(tx) = TO_MAIN.get() {
            if let Ok(guard) = tx.lock() {
                let _ = guard.send(cmd);
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// 托盘线程直接恢复主窗口，再投递指令让主线程同步窗口状态。
    fn request_show() {
        crate::platform::show_main_window();
        send(TrayCommand::ShowWindow);
    }

    /// 托盘「退出静匣」：必须保证隐藏到托盘时也能真正退出。
    ///
    /// 窗口被 `SW_HIDE` 隐藏后主线程可能暂时没有重绘（不轮询托盘指令），所以：
    /// 1. 先在本线程清空剪贴板（敏感内容不依赖主线程处理）；
    /// 2. 唤醒主线程派发一次重绘，再投递 `Quit`，由主线程走「锁定 → 关闭」；
    /// 3. 兜底：1.5 秒后仍未退出则强制退出（库文件均为临时文件 + 原子替换，不会损坏）。
    fn request_quit() {
        let _ = crate::platform::clear_clipboard();
        // 先入队再唤醒：主线程被唤醒时会一并处理排队的退出指令。
        send(TrayCommand::Quit);
        crate::platform::wake_main_window();
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            std::process::exit(0);
        });
    }

    unsafe fn show_menu(hwnd: HWND) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let show = wide("显示主窗口");
        let quit = wide("退出静匣");
        AppendMenuW(menu, MF_STRING, TRAY_MENU_SHOW as usize, show.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, TRAY_MENU_QUIT as usize, quit.as_ptr());
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) != 0 {
            // 先置前台，否则点击菜单外部时菜单不会消失（Windows 托盘常见坑）。
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
        }
        DestroyMenu(menu);
    }

    unsafe fn delete_icon() {
        if let Some(cell) = TRAY_NID.get() {
            if let Ok(guard) = cell.lock() {
                if let Some(nid) = guard.0.as_ref() {
                    Shell_NotifyIconW(NIM_DELETE, nid);
                }
            }
        }
    }

    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            TRAY_MSG => {
                use crate::behavior::{tray_click_command, TrayClick, WindowCommand};
                let click = event_action(lparam as u32);
                if click == TrayClick::RightClick {
                    show_menu(hwnd);
                } else if tray_click_command(click) == WindowCommand::ShowAndFocus {
                    request_show();
                }
                0
            }
            WM_COMMAND => {
                use crate::behavior::{tray_menu_action, tray_menu_command, WindowCommand};
                let id = (wparam & 0xFFFF) as u32;
                match tray_menu_action(id).map(tray_menu_command) {
                    Some(WindowCommand::ShowAndFocus) => request_show(),
                    Some(WindowCommand::QuitLocked) => request_quit(),
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                delete_icon();
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn shutdown() {
        let hwnd = TRAY_HWND.swap(0, Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
            }
        }
    }

    pub fn spawn() -> Option<Tray> {
        let (to_main_tx, to_main_rx): (Sender<TrayCommand>, Receiver<TrayCommand>) = channel();
        let (ready_tx, ready_rx) = channel::<bool>();
        let _ = TO_MAIN.set(Mutex::new(to_main_tx));
        let _ = TRAY_NID.set(Mutex::new(NidCell(None)));

        std::thread::Builder::new()
            .name("stillvault-tray".into())
            .spawn(move || unsafe {
                let hinstance = GetModuleHandleW(std::ptr::null());
                let class_name = wide(TRAY_CLASS);
                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(wndproc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinstance,
                    hIcon: std::ptr::null_mut(),
                    hCursor: std::ptr::null_mut(),
                    hbrBackground: std::ptr::null_mut(),
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: class_name.as_ptr(),
                };
                RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    WS_OVERLAPPED,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinstance,
                    std::ptr::null_mut(),
                );
                if hwnd.is_null() {
                    let _ = ready_tx.send(false);
                    return;
                }
                TRAY_HWND.store(hwnd as isize, Ordering::SeqCst);

                let mut icon = LoadIconW(hinstance, APP_ICON_RESOURCE as usize as *const u16);
                if icon.is_null() {
                    // IDI_APPLICATION = 32512，资源缺失时的兜底。
                    icon = LoadIconW(std::ptr::null_mut(), 32512usize as *const u16);
                }

                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = TRAY_UID;
                nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                nid.uCallbackMessage = TRAY_MSG;
                nid.hIcon = icon;
                let tip = wide(crate::platform::APP_TITLE);
                for (i, c) in tip.iter().take(nid.szTip.len()).enumerate() {
                    nid.szTip[i] = *c;
                }
                let added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
                if added {
                    if let Some(cell) = TRAY_NID.get() {
                        if let Ok(mut guard) = cell.lock() {
                            guard.0 = Some(nid);
                        }
                    }
                }
                let _ = ready_tx.send(added);
                if !added {
                    DestroyWindow(hwnd);
                    return;
                }

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                delete_icon();
                TRAY_HWND.store(0, Ordering::SeqCst);
            })
            .ok()?;

        if ready_rx.recv_timeout(std::time::Duration::from_secs(3)).ok()? {
            Some(Tray {
                rx: to_main_rx,
                available: true,
            })
        } else {
            None
        }
    }
}
