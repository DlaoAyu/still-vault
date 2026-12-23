//! 1.0.4 新增：关闭行为、托盘与「锁屏/休眠自动锁定」的纯状态机。
//!
//! 这里只做无副作用的判定，不触碰窗口系统与文件，便于单元测试覆盖；
//! Windows 端的真实托盘/会话事件由 `tray.rs` 与 `platform.rs` 负责投递。

use crate::config::CloseBehavior;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// 真正退出进程（走 on_exit 清理）。
    Quit,
    /// 取消关闭，隐藏到托盘继续后台运行。
    HideToTray,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayMenuAction {
    ShowWindow,
    Quit,
}

/// 当前构建是否具备系统托盘能力（1.0.4 只实现 Windows）。
pub fn tray_supported() -> bool {
    cfg!(windows)
}

/// 关闭按钮/Alt+F4 的实际动作。
///
/// 托盘不可用（如 Linux）时，即使设置为「最小化到系统托盘」也只能直接退出，
/// 以免窗口消失却无法再唤起。
pub fn resolve_close(behavior: CloseBehavior, tray_available: bool) -> CloseAction {
    match behavior {
        CloseBehavior::Quit => CloseAction::Quit,
        CloseBehavior::MinimizeToTray => {
            if tray_available {
                CloseAction::HideToTray
            } else {
                CloseAction::Quit
            }
        }
    }
}

/// 系统锁屏/休眠/注销后是否应自动锁定。
///
/// `enabled` 对应设置里的「锁屏/休眠时自动锁定」开关，关闭后系统事件不触发锁定；
/// 空闲自动锁定由另一条独立判定控制，不受影响。
pub fn session_event_locks(enabled: bool, unlocked: bool, event_seen: bool) -> bool {
    enabled && unlocked && event_seen
}

/// 托盘菜单项 → 动作。菜单项 ID 与 `tray.rs` 中的常量保持一致。
pub const TRAY_MENU_SHOW: u32 = 1;
pub const TRAY_MENU_QUIT: u32 = 2;

pub fn tray_menu_action(item: u32) -> Option<TrayMenuAction> {
    match item {
        TRAY_MENU_SHOW => Some(TrayMenuAction::ShowWindow),
        TRAY_MENU_QUIT => Some(TrayMenuAction::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_behavior_always_quits() {
        assert_eq!(
            resolve_close(CloseBehavior::Quit, true),
            CloseAction::Quit
        );
        assert_eq!(
            resolve_close(CloseBehavior::Quit, false),
            CloseAction::Quit
        );
    }

    #[test]
    fn tray_behavior_hides_only_when_tray_available() {
        assert_eq!(
            resolve_close(CloseBehavior::MinimizeToTray, true),
            CloseAction::HideToTray,
            "有托盘时应隐藏而不是退出"
        );
        assert_eq!(
            resolve_close(CloseBehavior::MinimizeToTray, false),
            CloseAction::Quit,
            "无托盘能力时必须退化为直接退出，避免窗口无法找回"
        );
    }

    #[test]
    fn session_lock_respects_toggle() {
        assert!(session_event_locks(true, true, true), "开关开启时锁屏应锁定");
        assert!(
            !session_event_locks(false, true, true),
            "开关关闭后锁屏不得触发锁定"
        );
        assert!(
            !session_event_locks(true, true, false),
            "无系统事件时不应锁定"
        );
        assert!(
            !session_event_locks(true, false, true),
            "库未解锁时无需锁定"
        );
    }

    #[test]
    fn tray_menu_items_map_to_actions() {
        assert_eq!(tray_menu_action(TRAY_MENU_SHOW), Some(TrayMenuAction::ShowWindow));
        assert_eq!(tray_menu_action(TRAY_MENU_QUIT), Some(TrayMenuAction::Quit));
        assert_eq!(tray_menu_action(99), None);
    }
}
