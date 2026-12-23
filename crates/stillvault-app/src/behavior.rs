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

/// 1.0.5：托盘动作与关闭动作统一映射到的窗口命令。
///
/// 这层映射把「点了什么」与「窗口做什么」分开，窗口代码只按命令执行，
/// 因此左键 / 双击 / 菜单 / 关闭按钮的行为可以被单元测试完整覆盖。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCommand {
    /// 恢复（最小化则还原、隐藏则显示）→ 置前 → 聚焦。
    ShowAndFocus,
    /// 隐藏窗口到托盘，进程与托盘继续运行。
    HideToTray,
    /// 先锁定并清空剪贴板，再退出进程。
    QuitLocked,
    /// 与该动作无关，不改变窗口状态。
    Ignore,
}

/// 托盘图标上的鼠标动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayClick {
    LeftClick,
    DoubleClick,
    RightClick,
    Unknown,
}

/// 托盘点击 → 窗口命令。左键单击与双击都恢复主窗口；右键只弹菜单。
pub fn tray_click_command(click: TrayClick) -> WindowCommand {
    match click {
        TrayClick::LeftClick | TrayClick::DoubleClick => WindowCommand::ShowAndFocus,
        TrayClick::RightClick | TrayClick::Unknown => WindowCommand::Ignore,
    }
}

/// 托盘菜单项 → 窗口命令。
pub fn tray_menu_command(action: TrayMenuAction) -> WindowCommand {
    match action {
        TrayMenuAction::ShowWindow => WindowCommand::ShowAndFocus,
        TrayMenuAction::Quit => WindowCommand::QuitLocked,
    }
}

/// 关闭按钮 / Alt+F4 → 窗口命令。托盘不可用时退化为退出进程。
pub fn close_command(behavior: CloseBehavior, tray_available: bool) -> WindowCommand {
    match resolve_close(behavior, tray_available) {
        CloseAction::Quit => WindowCommand::QuitLocked,
        CloseAction::HideToTray => WindowCommand::HideToTray,
    }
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

    #[test]
    fn tray_clicks_restore_window() {
        assert_eq!(
            tray_click_command(TrayClick::LeftClick),
            WindowCommand::ShowAndFocus,
            "左键单击托盘必须恢复主窗口"
        );
        assert_eq!(
            tray_click_command(TrayClick::DoubleClick),
            WindowCommand::ShowAndFocus,
            "双击托盘同样恢复主窗口"
        );
        assert_eq!(
            tray_click_command(TrayClick::RightClick),
            WindowCommand::Ignore,
            "右键只弹菜单，不改变窗口状态"
        );
        assert_eq!(tray_click_command(TrayClick::Unknown), WindowCommand::Ignore);
    }

    #[test]
    fn tray_menu_maps_to_window_commands() {
        assert_eq!(
            tray_menu_command(TrayMenuAction::ShowWindow),
            WindowCommand::ShowAndFocus
        );
        assert_eq!(
            tray_menu_command(TrayMenuAction::Quit),
            WindowCommand::QuitLocked,
            "菜单退出必须先锁定再退出"
        );
    }

    #[test]
    fn close_maps_to_hide_or_quit() {
        assert_eq!(
            close_command(CloseBehavior::MinimizeToTray, true),
            WindowCommand::HideToTray,
            "有托盘时关闭按钮应隐藏到托盘"
        );
        assert_eq!(
            close_command(CloseBehavior::MinimizeToTray, false),
            WindowCommand::QuitLocked,
            "无托盘能力时只能退出"
        );
        assert_eq!(
            close_command(CloseBehavior::Quit, true),
            WindowCommand::QuitLocked
        );
    }
}
