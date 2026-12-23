//! 1.0.4 新增：系统托盘（Windows）。
//!
//! 托盘图标与菜单由独立线程创建的消息窗口持有，主线程只通过 channel 接收指令：
//! 托盘线程 → 主线程：`TrayCommand::ShowWindow` / `TrayCommand::Quit`。
//! 主线程 → 托盘线程：`Tray::drop` 时向隐藏窗口投递 `WM_CLOSE`，移除图标并结束消息循环。
//!
//! 图标直接取自 exe 内嵌资源（`IDI_ICON1`，ID = 1），不依赖外部文件。
//! 其他平台没有系统托盘，`Tray::new()` 返回 `None`，关闭行为退化为直接退出。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    Quit,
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
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPED,
    };

    use super::{Tray, TrayCommand};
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
                let event = lparam as u32;
                if event == WM_RBUTTONUP {
                    show_menu(hwnd);
                } else if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                    send(TrayCommand::ShowWindow);
                }
                0
            }
            WM_COMMAND => {
                let id = (wparam & 0xFFFF) as u32;
                match crate::behavior::tray_menu_action(id) {
                    Some(crate::behavior::TrayMenuAction::ShowWindow) => {
                        send(TrayCommand::ShowWindow)
                    }
                    Some(crate::behavior::TrayMenuAction::Quit) => send(TrayCommand::Quit),
                    None => {}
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
