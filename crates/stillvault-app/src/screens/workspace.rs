use eframe::egui::{
    self, Align, Color32, FontId, Layout, Margin, Rect, Response, RichText, Rounding, Sense,
    Stroke, Vec2,
};
use stillvault_core::model::{Account, Environment, System, SystemType};
use uuid::Uuid;

use crate::app::{App, ToastKind};
use crate::icons::{paint, Icon};
use crate::platform;
use crate::theme::*;
use crate::widgets::{self, BtnKind};

enum WsAction {
    NewSystem,
    SelectSystem(Uuid),
    SelectAccount(Uuid),
    EditSystem(Uuid),
    DeleteSystem(Uuid),
    NewEnv(Uuid),
    EditEnv(Uuid, Uuid),
    DeleteEnv(Uuid, Uuid),
    NewAccount(Uuid, Uuid),
    EditAccount(Uuid),
    DeleteAccount(Uuid),
    CopyPwd(Uuid),
    CopyUser(Uuid),
    /// 1.0.4：账号「地址 / 主机」列复制。
    CopyUrl(Uuid),
    /// 1.0.4：环境主机复制。
    CopyHost(Uuid),
    /// 1.0.6：以已有账号为源新建副本（R3）。
    CopyAccount(Uuid),
    /// 1.0.6：切换环境分组折叠（R4）。
    ToggleEnv(Uuid),
    Reveal(Uuid),
    MoveSystem(Uuid, i32),
    SortByName,
    SetFilter(Option<SystemType>),
}

pub fn render(app: &mut App, ctx: &egui::Context) {
    let width = ctx.screen_rect().width();
    let (left_w, right_w) = if width >= 1120.0 {
        (216.0, 300.0)
    } else {
        (196.0, 276.0)
    };
    let mut action: Option<WsAction> = None;
    let now = ctx.input(|i| i.time);

    let empty_library = app.vault().map(|v| v.systems.is_empty()).unwrap_or(true);

    if !empty_library {
        egui::SidePanel::left("systems_pane")
            .exact_width(left_w)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(SURFACE_2)
                    .stroke(Stroke::new(1.0, BORDER_1))
                    .inner_margin(Margin {
                        left: 6.0,
                        right: 6.0,
                        top: 0.0,
                        bottom: 0.0,
                    }),
            )
            .show(ctx, |ui| {
                render_system_pane(app, ui, &mut action);
            });
        egui::SidePanel::right("detail_pane")
            .exact_width(right_w)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(0xFC, 0xFD, 0xFC))
                    .stroke(Stroke::new(1.0, BORDER_1)),
            )
            .show(ctx, |ui| {
                render_detail(app, ui, now, &mut action);
            });
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin {
                    left: PAGE_PAD_X,
                    right: PAGE_PAD_X,
                    top: 0.0,
                    bottom: 0.0,
                }),
        )
        .show(ctx, |ui| {
            if empty_library {
                ui.add_space(60.0);
                if widgets::empty_state(
                    ui,
                    Icon::Vault,
                    "密码库还是空的",
                    "先建立一个「系统」，再为它添加环境与账号。一个系统可以有多套环境，每套环境下可以放多个账号。",
                    Some("新建第一个系统"),
                ) {
                    action = Some(WsAction::NewSystem);
                }
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("系统 › 环境 › 账号")
                            .size(11.0)
                            .color(TEXT_3),
                    );
                });
            } else {
                render_center(app, ui, &mut action);
            }
        });

    if let Some(a) = action {
        match a {
            WsAction::NewSystem => app.open_system_form(None),
            WsAction::SelectSystem(id) => app.select_system(id),
            WsAction::SelectAccount(id) => app.select_account(id),
            WsAction::EditSystem(id) => app.open_system_form(Some(id)),
            WsAction::DeleteSystem(id) => {
                if app.vault().and_then(|v| v.find_system(id)).is_some() {
                    app.dialog = Some(crate::app::Dialog::DeleteSystem {
                        id,
                        typed: String::new(),
                        error: String::new(),
                    });
                }
            }
            WsAction::NewEnv(sid) => app.open_env_form(sid, None),
            WsAction::EditEnv(_sid, eid) => {
                if let Some((sid, _)) = app
                    .vault()
                    .and_then(|v| v.find_environment(eid))
                    .map(|(s, e)| (s.id, e.id))
                {
                    app.open_env_form(sid, Some(eid));
                }
            }
            WsAction::DeleteEnv(sid, eid) => {
                if let Some((_, e)) = app.vault().and_then(|v| v.find_environment(eid)) {
                    let count = e.accounts.len();
                    app.dialog = Some(crate::app::Dialog::DeleteEnv {
                        system_id: sid,
                        id: eid,
                        account_count: count,
                    });
                }
            }
            WsAction::NewAccount(sid, eid) => app.open_account_form(sid, eid, None),
            WsAction::EditAccount(id) => {
                if let Some((s, e, _)) = app.vault().and_then(|v| v.find_account(id)) {
                    let (sid, eid) = (s.id, e.id);
                    app.open_account_form(sid, eid, Some(id));
                }
            }
            WsAction::DeleteAccount(id) => {
                app.dialog = Some(crate::app::Dialog::DeleteAccount { id });
            }
            WsAction::CopyPwd(id) => app.copy_password(id),
            WsAction::CopyUser(id) => app.copy_username(id),
            WsAction::CopyUrl(id) => app.copy_url(id),
            WsAction::CopyHost(eid) => app.copy_host(eid),
            WsAction::CopyAccount(id) => app.open_account_copy_form(id),
            WsAction::ToggleEnv(eid) => {
                app.collapsed_envs.toggle(eid);
            }
            WsAction::Reveal(id) => app.toggle_reveal(id, now),
            WsAction::MoveSystem(id, dir) => {
                let _ = dir;
                let _ = id;
                sort_systems_by_name(app);
            }
            WsAction::SortByName => sort_systems_by_name(app),
            WsAction::SetFilter(f) => {
                app.selection.type_filter = f;
                app.select_defaults();
            }
        }
    }
}

fn sort_systems_by_name(app: &mut App) {
    // R-01：排序也在副本上完成，落盘成功后才提交内存。
    if app.commit_update("重排系统顺序", |u| {
        u.vault
            .systems
            .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for (i, s) in u.vault.systems.iter_mut().enumerate() {
            s.sort_order = i as i64 + 1;
        }
        Ok(())
    }) {
        app.add_toast("已按名称重新排序", ToastKind::Success);
    }
}

fn render_system_pane(app: &App, ui: &mut egui::Ui, action: &mut Option<WsAction>) {
    let width = ui.available_width();
    let header = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 38.0));
    let _ = ui.allocate_exact_size(header.size(), Sense::hover());
    ui.painter().rect_filled(header, 0.0, SURFACE_2);
    ui.allocate_ui_at_rect(header.shrink2(Vec2::new(12.0, 0.0)), |ui| {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("系统").size(13.0).strong());
            let count = app.vault().map(|v| v.systems.len()).unwrap_or(0);
            widgets::badge_count(ui, count);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, Icon::Plus, "新建系统 (Ctrl+N)", true).activated {
                    *action = Some(WsAction::NewSystem);
                }
                if widgets::icon_button(ui, Icon::Sort, "按名称排序", true).activated {
                    *action = Some(WsAction::SortByName);
                }
            });
        });
    });
    ui.painter().line_segment(
        [header.left_bottom(), header.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );

    let filter_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 38.0));
    let _ = ui.allocate_exact_size(filter_rect.size(), Sense::hover());
    ui.allocate_ui_at_rect(filter_rect.shrink2(Vec2::new(12.0, 7.0)), |ui| {
        ui.horizontal(|ui| {
            let current = app
                .selection
                .type_filter
                .map(|t| t.label())
                .unwrap_or("全部类型");
            egui::ComboBox::from_id_salt("type_filter")
                .selected_text(RichText::new(current).size(11.0))
                .width((ui.available_width() - 30.0).max(60.0))
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(app.selection.type_filter.is_none(), "全部类型")
                        .clicked()
                    {
                        *action = Some(WsAction::SetFilter(None));
                    }
                    for t in SystemType::all() {
                        if ui
                            .selectable_label(app.selection.type_filter == Some(*t), t.label())
                            .clicked()
                        {
                            *action = Some(WsAction::SetFilter(Some(*t)));
                        }
                    }
                });
            crate::icons::icon(ui, Icon::Filter, 14.0, TEXT_3);
        });
    });
    ui.painter().line_segment(
        [filter_rect.left_bottom(), filter_rect.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );

    egui::ScrollArea::vertical()
        .id_salt("systems_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let Some(v) = app.vault() else { return };
            let mut shown = 0;
            for s in &v.systems {
                if let Some(f) = app.selection.type_filter {
                    if s.system_type != f {
                        continue;
                    }
                }
                shown += 1;
                system_row(ui, s, app.selection.system == Some(s.id), action);
            }
            if shown == 0 {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("该类型下没有系统").size(11.0).color(TEXT_3));
                });
            }
        });
}

fn system_row(ui: &mut egui::Ui, s: &System, selected: bool, action: &mut Option<WsAction>) {
    let width = ui.available_width();
    let start = ui.cursor().min;
    let rect = Rect::from_min_size(start, Vec2::new(width, 51.0));
    let _ = ui.allocate_exact_size(rect.size(), Sense::hover());
    let resp = ui.interact(
        rect,
        ui.id().with(("sys", s.id)),
        // 行本身不参与键盘焦点：否则点击行会让 Ctrl+C 被判定为“正在输入”而失效。
        Sense {
            focusable: false,
            ..Sense::click()
        },
    );
    let hovered = resp.hovered();
    let bg = if selected {
        Color32::from_rgb(0xEA, 0xF2, 0xF0)
    } else if hovered {
        SURFACE_3
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 0.0, bg);
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            0.0,
            BRAND_600,
        );
    }
    let inner = rect.shrink2(Vec2::new(12.0, 7.0));
    ui.allocate_ui_at_rect(inner, |ui| {
        ui.horizontal(|ui| {
            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
            ui.painter().rect_filled(
                icon_rect,
                Rounding::same(6.0),
                if selected { BRAND_050 } else { SURFACE_3 },
            );
            paint(
                ui.painter(),
                icon_rect.shrink(5.0),
                Icon::for_system(s.system_type),
                if selected { BRAND_600 } else { TEXT_2 },
            );
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(RichText::new(&s.name).size(13.0).strong().color(TEXT_1))
                        .wrap_mode(egui::TextWrapMode::Truncate),
                );
                ui.label(
                    RichText::new(format!(
                        "{} · {} 个环境",
                        s.system_type.label(),
                        s.environments.len()
                    ))
                    .size(11.0)
                    .color(TEXT_3),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let accounts: usize = s.environments.iter().map(|e| e.accounts.len()).sum();
                widgets::badge_count(ui, accounts);
            });
        });
    });
    if resp.clicked() {
        *action = Some(WsAction::SelectSystem(s.id));
    }
    resp.context_menu(|ui| {
        if ui.button("编辑系统").clicked() {
            *action = Some(WsAction::EditSystem(s.id));
            ui.close_menu();
        }
        if ui.button("新建环境").clicked() {
            *action = Some(WsAction::NewEnv(s.id));
            ui.close_menu();
        }
        ui.separator();
        if ui.button("删除系统…").clicked() {
            *action = Some(WsAction::DeleteSystem(s.id));
            ui.close_menu();
        }
    });
}

fn render_center(app: &App, ui: &mut egui::Ui, action: &mut Option<WsAction>) {
    let Some(system) = app.selected_system() else {
        ui.add_space(40.0);
        if widgets::empty_state(
            ui,
            Icon::Vault,
            "选择一个系统",
            "在左侧选择一个系统查看它的环境与账号，或新建一个系统。",
            Some("新建系统"),
        ) {
            *action = Some(WsAction::NewSystem);
        }
        return;
    };
    let width = ui.available_width();
    let header = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 78.0));
    let _ = ui.allocate_exact_size(header.size(), Sense::hover());
    ui.painter().rect_filled(header, 0.0, SURFACE_1);
    ui.allocate_ui_at_rect(header.shrink2(Vec2::new(16.0, 10.0)), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&system.name).size(16.0).strong());
                    widgets::type_badge(ui, system.system_type);
                });
                if !system.notes.is_empty() {
                    ui.add(
                        egui::Label::new(RichText::new(&system.notes).size(11.0).color(TEXT_3))
                            .wrap_mode(egui::TextWrapMode::Truncate),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, Icon::Trash, "删除系统", true).activated {
                    *action = Some(WsAction::DeleteSystem(system.id));
                }
                if widgets::icon_button(ui, Icon::Edit, "编辑系统", true).activated {
                    *action = Some(WsAction::EditSystem(system.id));
                }
                if widgets::small_button(ui, "新建环境", BtnKind::Secondary, true).clicked() {
                    *action = Some(WsAction::NewEnv(system.id));
                }
            });
        });
    });
    ui.painter().line_segment(
        [header.left_bottom(), header.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );

    if system.environments.is_empty() {
        ui.add_space(40.0);
        if widgets::empty_state(
            ui,
            Icon::Folder,
            &format!("「{}」还没有环境", system.name),
            "环境用来区分生产、测试、开发等不同用途，账号必须归属于某个环境，这样可以避免把生产密码用到测试库。",
            Some("新建环境"),
        ) {
            *action = Some(WsAction::NewEnv(system.id));
        }
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("center_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // 1.0.6：地址列放不下时隐藏，否则固定列会溢出卡片、把「操作」按钮挤出可视区。
            // 判定用卡片外宽（`ui.available_width()`）裸值比较，不在此换算 `inner`。
            let hide_url = hide_url_for_outer(ui.available_width());
            for env in &system.environments {
                env_group(ui, env, app, hide_url, action);
            }
            ui.add_space(24.0);
        });
}

/// 账号表格列宽（逻辑像素）。表头与数据行共用同一套计算，保证严格对齐；
/// 窗口宽度变化时只有「账号」列伸缩，其余列宽固定，避免表头与单元格错位。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccountColumns {
    pub name: f32,
    pub url: f32,
    pub updated: f32,
    pub actions: f32,
}

pub const ROW_PAD_X: f32 = 16.0;
pub const COL_UPDATED: f32 = 88.0;
/// 4 个图标按钮（28）与 3 段 8px 间距。
pub const COL_ACTIONS: f32 = 4.0 * 28.0 + 3.0 * 8.0;
/// 1.0.6：账号列占 `inner` 的比例（= 产品锚点 190 ÷ 698，见 PRD 修订 01）。
pub const COL_NAME_RATIO: f32 = 0.272;
pub const COL_NAME_MIN: f32 = 140.0;
pub const COL_NAME_MAX: f32 = 220.0;
/// 1.0.6：显示地址列所需的最小**卡片外宽**（等价 `inner >= 534`）。
/// 比较对象是 `ui.available_width()`（卡片外宽），不扣描边与行内边距。
pub const NEED_URL_OUTER: f32 = 568.0;
/// 卡片外宽与 `inner` 的差：1 DIP 描边 ×2 + 左右行内边距 16 ×2。
pub const CARD_CHROME_X: f32 = 2.0 + ROW_PAD_X * 2.0;
/// 地址列内部预留：复制按钮 28 + 文本↔按钮 6 + 按钮↔列右缘 6。
pub const URL_TEXT_RESERVE: f32 = 28.0 + 6.0 + 6.0;

/// 卡片外宽 → 四列可分配宽（`inner`）。表头与数据行共用同一口径。
pub fn inner_from_outer(outer: f32) -> f32 {
    outer - CARD_CHROME_X
}

/// 卡片外宽是否窄到需要隐藏地址列（1.0.6：断点为外宽 568）。
pub fn hide_url_for_outer(outer: f32) -> bool {
    outer < NEED_URL_OUTER
}

/// `inner_width` 为扣掉描边与左右行内边距后的可用宽度（1280 下 698）。
///
/// 1.0.6（PRD 修订 01 · P-01）：账号列 `clamp(round(inner × 0.272), 140, 220)`，
/// 地址列吸收全部剩余宽度（`inner − 账号 − 224`）；隐藏分支下账号列独占剩余宽度。
/// 四列之和恒等于 `inner_width`，因此「删除」图标右缘不会越出卡片内容区。
pub fn account_columns(inner_width: f32, hide_url: bool) -> AccountColumns {
    let fixed = COL_UPDATED + COL_ACTIONS;
    if hide_url {
        AccountColumns {
            name: (inner_width - fixed).max(120.0),
            url: 0.0,
            updated: COL_UPDATED,
            actions: COL_ACTIONS,
        }
    } else {
        // 只对账号列取整，地址列必须是差值，否则表头与单元格会差 1 DIP（RK-02）。
        let name = (inner_width * COL_NAME_RATIO)
            .round()
            .clamp(COL_NAME_MIN, COL_NAME_MAX);
        AccountColumns {
            name,
            url: inner_width - name - fixed,
            updated: COL_UPDATED,
            actions: COL_ACTIONS,
        }
    }
}

/// 地址列内文本可用宽上限：列宽 − 40（按钮 28 + 左右各 6）。
pub fn url_text_max(url_col: f32) -> f32 {
    (url_col - URL_TEXT_RESERVE).max(0.0)
}

/// 复制按钮左缘相对地址列起点的偏移 = `min(实测宽, 上限) + 6`。
///
/// `min()` 把按钮压在「文本占满」位，保证右缘恒距列右 6 DIP，
/// 因此短地址时按钮紧跟文字、长地址时也不会贴住「更新」列（§5.3）。
pub fn url_button_offset(measured: f32, url_col: f32) -> f32 {
    measured.min(url_text_max(url_col)) + 6.0
}

/// 固定宽度的表格单元格：先分配精确矩形，再在其中渲染内容。
/// `allocate_ui_with_layout` 会收缩到内容宽度，是表头与数据列错位的根因。
fn cell(ui: &mut egui::Ui, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.allocate_ui_at_rect(rect, add);
}

fn header_text(ui: &mut egui::Ui, text: &str) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add(egui::Label::new(
            RichText::new(text).size(10.5).strong().color(TEXT_3),
        ));
    });
}

// ---------- 1.0.6 · 环境分组折叠（R4） ----------

/// 箭头槽位宽（16 DIP），左缘距组头左缘 13 DIP（竖条右缘 5 + 8）。
const FOLD_ARROW_SLOT: f32 = 16.0;
const FOLD_ARROW_INSET: f32 = 13.0;
/// 箭头右缘到环境名文本起点的间距。
const FOLD_TEXT_GAP: f32 = 6.0;
/// 组头内容区右边界内缩（沿用 1.0.5 的 `shrink2(14, 0)`）。
const FOLD_RIGHT_PAD: f32 = 14.0;
/// 箭头旋转时长（秒）。
const FOLD_CHEVRON_SECS: f32 = 0.12;
/// 双击保护窗口（秒）：同一组头 250 ms 内的重复点击被忽略。
const FOLD_DEBOUNCE_SECS: f64 = 0.25;

/// 组头文本起点相对组头左缘的偏移（= 13 + 16 + 6 = 35 DIP）。
pub fn fold_text_offset() -> f32 {
    FOLD_ARROW_INSET + FOLD_ARROW_SLOT + FOLD_TEXT_GAP
}

/// 双击保护：距上次切换不足 250 ms 的重复点击返回 `false`。
///
/// `last_toggle` 取 `f64::NEG_INFINITY` 表示「从未切换过」，首次点击恒通过。
pub fn fold_debounce_ok(last_toggle: f64, now: f64) -> bool {
    now - last_toggle >= FOLD_DEBOUNCE_SECS
}

/// 折叠箭头：复用 `Icon::ChevronRight` 的 24 网格几何，绕 16 DIP 盒中心旋转 `deg` 度。
///
/// 展开态 `deg = 90`（视觉等价 `ChevronDown`），折叠态 `deg = 0`；中间帧由
/// `animate_bool_with_time` 驱动，不新增图标资源（AC-NF-02）。
fn fold_chevron_shape(rect: Rect, deg: f32, color: Color32) -> egui::Shape {
    let s = rect.width() / 24.0;
    let c = rect.center();
    let (sin, cos) = deg.to_radians().sin_cos();
    let pts: Vec<egui::Pos2> = [(9.6, 6.2), (15.4, 12.0), (9.6, 17.8)]
        .iter()
        .map(|(x, y)| {
            let dx = (x - 12.0) * s;
            let dy = (y - 12.0) * s;
            egui::pos2(c.x + dx * cos - dy * sin, c.y + dx * sin + dy * cos)
        })
        .collect();
    egui::Shape::line(pts, Stroke::new((1.6 * s).max(1.0), color))
}

fn env_group(
    ui: &mut egui::Ui,
    env: &Environment,
    app: &App,
    hide_url: bool,
    action: &mut Option<WsAction>,
) {
    let width = ui.available_width();
    let (preset_fg, preset_bg, preset_border) = env_colors(env.preset);
    // 1.0.6（R4）：会话内折叠状态；空集即全部展开。
    let collapsed = app.collapsed_envs.is_collapsed(env.id);
    // 环境分组：卡片式容器（边框 + 圆角 + 组间距）与组标题栏（主题色竖条 + 背景）
    // 两种手段并用，不依赖颜色本身区分。
    egui::Frame::none()
        .fill(SURFACE_1)
        .stroke(Stroke::new(1.0, BORDER_2))
        .rounding(Rounding::same(8.0))
        .show(ui, |ui| {
            ui.set_width(width);
            // ---- 组标题栏 ----
            let header = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 44.0));
            let _ = ui.allocate_exact_size(header.size(), Sense::hover());
            // 背景与箭头先占位，等子控件矩形算完再回填：
            // 只有「折叠热区」悬停才变色，悬停子控件（按钮 / chip）时组头保持 SURFACE_2。
            let bg_idx = ui.painter().add(egui::Shape::Noop);
            // 折叠交互必须在子控件**之前**注册：egui 用上一帧的控件顺序判定命中，
            // 后注册者优先，这样按钮与 chip 永远先拿到点击（RK-01）。
            let resp = ui.interact(
                header,
                ui.id().with(("env-fold", env.id)),
                Sense {
                    focusable: true,
                    ..Sense::click()
                },
            );
            let chev_idx = ui.painter().add(egui::Shape::Noop);
            // 左侧 4px 主题色竖条：扫描列表时作为视觉锚点；折叠时与卡片圆角一致。
            let bar_rounding = if collapsed {
                Rounding {
                    nw: 8.0,
                    ne: 0.0,
                    sw: 8.0,
                    se: 0.0,
                }
            } else {
                Rounding {
                    nw: 8.0,
                    ne: 0.0,
                    sw: 0.0,
                    se: 0.0,
                }
            };
            ui.painter().rect_filled(
                Rect::from_min_size(
                    header.min + Vec2::new(1.0, 0.0),
                    Vec2::new(4.0, header.height()),
                ),
                bar_rounding,
                preset_fg,
            );
            let chev_rect = Rect::from_min_size(
                egui::pos2(
                    header.left() + FOLD_ARROW_INSET,
                    header.center().y - FOLD_ARROW_SLOT / 2.0,
                ),
                Vec2::splat(FOLD_ARROW_SLOT),
            );
            let chev_t = ui.ctx().animate_bool_with_time(
                egui::Id::new(("env-chev", env.id)),
                !collapsed,
                FOLD_CHEVRON_SECS,
            );
            let content = Rect::from_min_max(
                egui::pos2(header.left() + fold_text_offset(), header.top()),
                egui::pos2(header.right() - FOLD_RIGHT_PAD, header.bottom()),
            );
            let mut child_rects: Vec<Rect> = Vec::new();
            ui.allocate_ui_at_rect(content, |ui| {
                // 先由右侧操作区占位，剩余空间给标题与主机，窄窗口下自动截断而不是互相挤压。
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let trash = widgets::icon_button(ui, Icon::Trash, "删除环境", true);
                    child_rects.push(trash.response.rect);
                    if trash.activated {
                        *action = Some(WsAction::DeleteEnv(
                            app.selection.system.unwrap_or_default(),
                            env.id,
                        ));
                    }
                    let edit = widgets::icon_button(ui, Icon::Edit, "编辑环境", true);
                    child_rects.push(edit.response.rect);
                    if edit.activated {
                        *action = Some(WsAction::EditEnv(
                            app.selection.system.unwrap_or_default(),
                            env.id,
                        ));
                    }
                    let add = widgets::small_button(ui, "新建账号", BtnKind::Secondary, true);
                    child_rects.push(add.rect);
                    if add.clicked() {
                        if let Some(sid) = app.selection.system {
                            *action = Some(WsAction::NewAccount(sid, env.id));
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let wide = ui.available_width();
                        ui.add(
                            egui::Label::new(
                                RichText::new(&env.name).size(13.0).strong().color(TEXT_1),
                            )
                            .truncate(),
                        );
                        // 名称与预设同名时不重复展示标签，节省窄窗口空间。
                        if env.name != env.preset.label() && wide > 300.0 {
                            // chip 是信息标识：纯展示、无点击语义，且不触发折叠（修订 01 · P-02）。
                            let chip = widgets::chip(
                                ui,
                                env.preset.label(),
                                Some(Icon::for_env(env.preset)),
                                preset_fg,
                                preset_bg,
                                preset_border,
                            );
                            child_rects.push(chip.rect);
                        }
                        if !env.host.is_empty() && wide > 460.0 {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&env.host)
                                        .size(11.0)
                                        .monospace()
                                        .color(TEXT_3),
                                )
                                .truncate(),
                            );
                            let copy = widgets::icon_button(ui, Icon::Copy, "复制主机地址", true);
                            child_rects.push(copy.response.rect);
                            if copy.activated {
                                *action = Some(WsAction::CopyHost(env.id));
                            }
                        }
                        ui.label(
                            RichText::new(format!("{} 个账号", env.accounts.len()))
                                .size(11.0)
                                .color(TEXT_3),
                        );
                    });
                });
            });

            // 折叠热区 = 组头减去子控件（三按钮 + 复制主机 + chip）后的剩余区域。
            let pointer = ui.input(|i| i.pointer.hover_pos());
            let over_child = pointer
                .map(|p| child_rects.iter().any(|r| r.contains(p)))
                .unwrap_or(false);
            let header_hot = pointer.map(|p| header.contains(p)).unwrap_or(false) && !over_child;
            let header_rounding = if collapsed {
                Rounding::same(8.0)
            } else {
                Rounding {
                    nw: 8.0,
                    ne: 8.0,
                    sw: 0.0,
                    se: 0.0,
                }
            };
            ui.painter().set(
                bg_idx,
                egui::Shape::rect_filled(
                    header,
                    header_rounding,
                    if header_hot { SURFACE_3 } else { SURFACE_2 },
                ),
            );
            ui.painter().set(
                chev_idx,
                fold_chevron_shape(
                    chev_rect,
                    90.0 * chev_t,
                    if header_hot { TEXT_2 } else { TEXT_3 },
                ),
            );
            ui.painter().line_segment(
                [header.left_bottom(), header.right_bottom()],
                Stroke::new(1.0, BORDER_2),
            );
            if resp.has_focus() {
                ui.painter().rect_stroke(
                    header.shrink(2.0),
                    Rounding::same(6.0),
                    Stroke::new(2.0, BRAND_500),
                );
            }
            let mut toggle = header_hot && resp.clicked();
            if resp.has_focus()
                && ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                })
            {
                toggle = true;
            }
            if toggle {
                // 双击只切换一次：250 ms 内的重复点击被忽略（R-06）。
                let fold_id = egui::Id::new(("env-fold-at", env.id));
                let now = ui.input(|i| i.time);
                let last = ui
                    .data(|d| d.get_temp::<f64>(fold_id))
                    .unwrap_or(f64::NEG_INFINITY);
                if fold_debounce_ok(last, now) {
                    ui.data_mut(|d| d.insert_temp(fold_id, now));
                    *action = Some(WsAction::ToggleEnv(env.id));
                }
            }
            if header_hot {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                resp.on_hover_text(if collapsed {
                    "点击展开该环境"
                } else {
                    "点击折叠该环境"
                });
            }

            // 折叠：只留组头。表头、账号行、空环境提示与底部 8 DIP 一并跳过，
            // 隐藏内容不参与布局，Tab 链自然不会停到不可见控件上（R-09）。
            if collapsed {
                return;
            }

            // ---- 表头与数据行共用列宽 ----
            let cols = account_columns(inner_from_outer(width), hide_url);
            let table_header = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 28.0));
            let _ = ui.allocate_exact_size(table_header.size(), Sense::hover());
            ui.painter().rect_filled(table_header, 0.0, SURFACE_2);
            let head_inner = table_header.shrink2(Vec2::new(ROW_PAD_X, 0.0));
            let head_y = head_inner.top();
            let head_h = head_inner.height();
            header_cell(
                ui,
                Rect::from_min_size(head_inner.min, Vec2::new(cols.name, head_h)),
                "账号",
            );
            if !hide_url {
                header_cell(
                    ui,
                    Rect::from_min_size(
                        egui::pos2(head_inner.left() + cols.name, head_y),
                        Vec2::new(cols.url, head_h),
                    ),
                    "地址 / 主机",
                );
            }
            let x_updated = head_inner.left() + cols.name + if hide_url { 0.0 } else { cols.url };
            header_cell(
                ui,
                Rect::from_min_size(
                    egui::pos2(x_updated, head_y),
                    Vec2::new(cols.updated, head_h),
                ),
                "更新",
            );
            header_cell(
                ui,
                Rect::from_min_size(
                    egui::pos2(x_updated + cols.updated, head_y),
                    Vec2::new(cols.actions, head_h),
                ),
                "操作",
            );
            ui.painter().line_segment(
                [table_header.left_bottom(), table_header.right_bottom()],
                Stroke::new(1.0, BORDER_1),
            );

            if env.accounts.is_empty() {
                let empty_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 44.0));
                let _ = ui.allocate_exact_size(empty_rect.size(), Sense::hover());
                let inner = empty_rect.shrink2(Vec2::new(ROW_PAD_X, 0.0));
                place(ui, inner, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            RichText::new("这个环境还没有账号。")
                                .size(11.0)
                                .color(TEXT_3),
                        );
                        if ui.link(RichText::new("新建账号").size(11.0)).clicked() {
                            if let Some(sid) = app.selection.system {
                                *action = Some(WsAction::NewAccount(sid, env.id));
                            }
                        }
                    });
                });
            } else {
                for (index, a) in env.accounts.iter().enumerate() {
                    account_row(ui, index, a, cols, hide_url, app, action);
                }
            }
            ui.add_space(8.0);
        });
    // 组间距：与卡片边框一起构成层级，不依赖颜色。
    ui.add_space(12.0);
}

/// 在指定矩形内渲染内容，不影响父级光标。
fn place(ui: &mut egui::Ui, rect: Rect, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_at_rect(rect, add);
}

/// 文本实测宽。`font` 必须与渲染时使用的 `FontId` 完全一致（R-01），
/// 不得用「字符数 × 固定字宽」估算——中文/全角/emoji 会算错。
fn measure_width(ui: &egui::Ui, text: &str, font: FontId) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font, TEXT_2).size().x)
}

/// tooltip 正文：超长内容按 60 字符折行，最多 6 行后省略（B-01）。
fn tooltip_body(value: &str) -> String {
    const LINE_CHARS: usize = 60;
    const MAX_LINES: usize = 6;
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= LINE_CHARS {
        return value.to_owned();
    }
    let mut out = String::new();
    for (i, chunk) in chars.chunks(LINE_CHARS).take(MAX_LINES).enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.extend(chunk);
    }
    if chars.len() > LINE_CHARS * MAX_LINES {
        out.push('…');
    }
    out
}

fn header_cell(ui: &mut egui::Ui, rect: Rect, text: &str) {
    place(ui, rect, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(
                RichText::new(text).size(10.5).strong().color(TEXT_3),
            ));
        });
    });
}

fn account_row(
    ui: &mut egui::Ui,
    index: usize,
    a: &Account,
    cols: AccountColumns,
    hide_url: bool,
    app: &App,
    action: &mut Option<WsAction>,
) {
    let width = ui.available_width();
    let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 52.0));
    let _ = ui.allocate_exact_size(rect.size(), Sense::hover());
    let resp = ui.interact(
        rect,
        ui.id().with(("acc", a.id, index)),
        // 行本身不参与键盘焦点，保证点击后 Ctrl+C 仍能复制密码。
        Sense {
            focusable: false,
            ..Sense::click()
        },
    );
    let selected = app.selection.account == Some(a.id);
    let bg = if selected {
        Color32::from_rgb(0xED, 0xF4, 0xF2)
    } else if resp.hovered() {
        SURFACE_2
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 0.0, bg);
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            0.0,
            BRAND_600,
        );
    }
    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );

    let mut row_action: Option<WsAction> = None;
    let inner = rect.shrink2(Vec2::new(ROW_PAD_X, 6.0));
    let y = inner.top();
    let h = inner.height();
    let x0 = inner.left();

    // 账号（用户名 + 角色）
    let name_truncated = measure_width(ui, &a.username, FontId::proportional(13.0)) > cols.name;
    place(
        ui,
        Rect::from_min_size(egui::pos2(x0, y), Vec2::new(cols.name, h)),
        |ui| {
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                let name = ui.add(
                    egui::Label::new(RichText::new(&a.username).size(13.0).strong()).truncate(),
                );
                if name_truncated {
                    name.on_hover_text(format!("用户名：{}", a.username));
                }
                if !a.role.is_empty() {
                    ui.add(
                        egui::Label::new(RichText::new(&a.role).size(11.0).color(TEXT_3))
                            .truncate(),
                    );
                }
            });
        },
    );

    // 地址 / 主机（文本 + 复制按钮）
    //
    // 1.0.6（R2）：按钮左缘 = 文本实测宽 + 6，因此短地址时按钮紧跟文字；
    // `min(实测, 列宽−40)` 保证长地址时按钮退到「文本占满」位、右缘恒距列右 6 DIP。
    let x_url = x0 + cols.name;
    if !hide_url {
        place(
            ui,
            Rect::from_min_size(egui::pos2(x_url, y), Vec2::new(cols.url, h)),
            |ui| {
                let center_y = ui.max_rect().center().y;
                let text_max = url_text_max(cols.url);
                // 测量必须与渲染同源：`FontId::monospace(11.0)` ≡ `RichText::size(11.0).monospace()`。
                let measured = if a.url.is_empty() {
                    0.0
                } else {
                    measure_width(ui, &a.url, FontId::monospace(11.0))
                };
                let text_rect = Rect::from_min_size(
                    egui::pos2(x_url, center_y - 10.0),
                    Vec2::new(text_max, 20.0),
                );
                let text = if a.url.is_empty() {
                    "—".to_string()
                } else {
                    a.url.clone()
                };
                place(ui, text_rect, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let label = ui.add(
                            egui::Label::new(
                                RichText::new(text).size(11.0).monospace().color(TEXT_2),
                            )
                            .truncate(),
                        );
                        if !a.url.is_empty() && measured > text_max {
                            label.on_hover_text(format!("地址/主机：{}", tooltip_body(&a.url)));
                        }
                    });
                });
                let icon_rect = Rect::from_min_size(
                    egui::pos2(
                        x_url + url_button_offset(measured, cols.url),
                        center_y - 14.0,
                    ),
                    Vec2::splat(28.0),
                );
                let mut copied = false;
                place(ui, icon_rect, |ui| {
                    if a.url.is_empty() {
                        // 空地址：40% 透明 + 不可点，且不改动共享 icon_button 的禁用配色。
                        ui.scope(|ui| {
                            ui.multiply_opacity(0.4);
                            let click =
                                widgets::icon_button(ui, Icon::Copy, "该账号没有地址", false);
                            click.response.on_hover_text("该账号没有地址");
                        });
                    } else {
                        copied = widgets::icon_button(ui, Icon::Copy, "复制地址", true).activated;
                    }
                });
                if copied {
                    row_action = Some(WsAction::CopyUrl(a.id));
                }
            },
        );
    }

    // 更新日期
    let x_updated = x_url + if hide_url { 0.0 } else { cols.url };
    place(
        ui,
        Rect::from_min_size(egui::pos2(x_updated, y), Vec2::new(cols.updated, h)),
        |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(
                    RichText::new(platform::format_date(a.updated_at))
                        .size(11.0)
                        .color(TEXT_3),
                );
            });
        },
    );

    // 操作：4 个图标按钮，按 28 + 8 间距逐个定位
    let x_actions = x_updated + cols.updated;
    let buttons: [(Icon, &str, WsAction); 4] = [
        (
            Icon::User,
            "复制用户名 (Ctrl+Shift+C)",
            WsAction::CopyUser(a.id),
        ),
        (Icon::Key, "复制密码 (Ctrl+C)", WsAction::CopyPwd(a.id)),
        (Icon::Edit, "编辑账号", WsAction::EditAccount(a.id)),
        (Icon::Trash, "删除账号", WsAction::DeleteAccount(a.id)),
    ];
    for (i, (icon, tip, act)) in buttons.into_iter().enumerate() {
        let bx = x_actions + i as f32 * (28.0 + 8.0);
        let button_rect =
            Rect::from_min_size(egui::pos2(bx, inner.center().y - 14.0), Vec2::splat(28.0));
        place(ui, button_rect, |ui| {
            if widgets::icon_button(ui, icon, tip, true).activated {
                row_action = Some(act);
            }
        });
    }

    if let Some(x) = row_action {
        *action = Some(x);
    } else if resp.clicked() {
        *action = Some(WsAction::SelectAccount(a.id));
    }
    resp.context_menu(|ui| {
        if ui.button("复制密码").clicked() {
            *action = Some(WsAction::CopyPwd(a.id));
            ui.close_menu();
        }
        if ui.button("复制用户名").clicked() {
            *action = Some(WsAction::CopyUser(a.id));
            ui.close_menu();
        }
        if ui.button("复制地址").clicked() {
            *action = Some(WsAction::CopyUrl(a.id));
            ui.close_menu();
        }
        if ui.button("复制为新账号…").clicked() {
            *action = Some(WsAction::CopyAccount(a.id));
            ui.close_menu();
        }
        if ui.button("编辑账号").clicked() {
            *action = Some(WsAction::EditAccount(a.id));
            ui.close_menu();
        }
        ui.separator();
        if ui.button("删除账号…").clicked() {
            *action = Some(WsAction::DeleteAccount(a.id));
            ui.close_menu();
        }
    });
}

fn render_detail(app: &App, ui: &mut egui::Ui, now: f64, action: &mut Option<WsAction>) {
    let width = ui.available_width();
    let content_w = (width - 32.0).max(120.0);
    let header = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 38.0));
    let _ = ui.allocate_exact_size(header.size(), Sense::hover());
    ui.painter()
        .rect_filled(header, 0.0, Color32::from_rgb(0xFC, 0xFD, 0xFC));
    ui.allocate_ui_at_rect(header.shrink2(Vec2::new(16.0, 0.0)), |ui| {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("详情").size(13.0).strong());
        });
    });
    ui.painter().line_segment(
        [header.left_bottom(), header.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );

    let Some((system, env, account)) = app.selected_account() else {
        ui.add_space(30.0);
        widgets::empty_state(
            ui,
            Icon::Key,
            "未选择账号",
            "在中间列表选择一个账号，查看详情并复制用户名或密码。",
            None,
        );
        return;
    };
    let revealed = app.revealed.as_ref().filter(|r| r.account_id == account.id);

    egui::ScrollArea::vertical()
        .id_salt("detail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(content_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{} › {} › {}",
                                    system.name, env.name, account.username
                                ))
                                .size(10.0)
                                .color(TEXT_3),
                            )
                            .truncate(),
                        );
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(RichText::new(&account.username).size(16.0).strong())
                                .truncate(),
                        );
                        if !account.role.is_empty() {
                            ui.label(RichText::new(&account.role).size(12.0).color(TEXT_3));
                        }
                        ui.add_space(2.0);
                        widgets::env_chip(ui, env.preset, &env.name);
                        ui.add_space(12.0);

                        egui::Frame::none()
                            .fill(SURFACE_1)
                            .stroke(Stroke::new(1.0, BORDER_1))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.set_width((content_w - 24.0).max(80.0));
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("密码 · 已加密存储")
                                                .size(10.0)
                                                .strong()
                                                .color(TEXT_4),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if widgets::icon_button(
                                                    ui,
                                                    Icon::Copy,
                                                    "复制密码",
                                                    true,
                                                )
                                                .activated
                                                {
                                                    *action = Some(WsAction::CopyPwd(account.id));
                                                }
                                                if widgets::icon_button(
                                                    ui,
                                                    if revealed.is_some() {
                                                        Icon::EyeOff
                                                    } else {
                                                        Icon::Eye
                                                    },
                                                    "显示/隐藏密码（10 秒后复原）",
                                                    true,
                                                )
                                                .activated
                                                {
                                                    *action = Some(WsAction::Reveal(account.id));
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    let text = match revealed {
                                        Some(r) => r.password.to_string(),
                                        None => "••••••••••••".to_string(),
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(text).size(14.0).monospace(),
                                        )
                                        .truncate(),
                                    );
                                    ui.add_space(6.0);
                                    strength_meter(ui, account.strength);
                                    if let Some(r) = revealed {
                                        let remain = (r.expires_at - now).max(0.0).ceil() as u64;
                                        ui.label(
                                            RichText::new(format!(
                                                "显示将在 {} 秒后自动复原",
                                                remain
                                            ))
                                            .size(10.0)
                                            .color(TEXT_3),
                                        );
                                    }
                                });
                            });
                        ui.add_space(12.0);
                        if widgets::button(ui, "复制密码", BtnKind::Primary, true, content_w)
                            .clicked()
                        {
                            *action = Some(WsAction::CopyPwd(account.id));
                        }
                        ui.add_space(6.0);
                        if widgets::button(ui, "复制用户名", BtnKind::Secondary, true, content_w)
                            .clicked()
                        {
                            *action = Some(WsAction::CopyUser(account.id));
                        }
                        ui.add_space(6.0);
                        // 1.0.6（R3 · E-2）：详情栏「复制为新账号」——直接动作，文案不带省略号。
                        if widgets::button(ui, "复制为新账号", BtnKind::Secondary, true, content_w)
                            .clicked()
                        {
                            *action = Some(WsAction::CopyAccount(account.id));
                        }
                        ui.add_space(14.0);
                        widgets::kv_row_always(
                            ui,
                            "地址",
                            if account.url.is_empty() {
                                "—"
                            } else {
                                account.url.as_str()
                            },
                        );
                        widgets::kv_row(
                            ui,
                            "端口",
                            &account.port.map(|p| p.to_string()).unwrap_or_default(),
                        );
                        // 1.0.4：服务名仅对数据库类型有意义；为空时也显示「—」，
                        // 让用户确认字段存在而不是被省略。
                        if system.system_type == SystemType::Database {
                            widgets::kv_row_always(
                                ui,
                                "服务名",
                                if account.service_name.is_empty() {
                                    "—"
                                } else {
                                    &account.service_name
                                },
                            );
                        }
                        widgets::kv_row(
                            ui,
                            "环境",
                            &format!("{} · {}", env.name, env.preset.label()),
                        );
                        widgets::kv_row(ui, "系统", &system.name);
                        if !account.notes.is_empty() {
                            ui.add_space(12.0);
                            ui.label(RichText::new("备注").size(10.0).strong().color(TEXT_3));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&account.notes).size(12.0).color(TEXT_1),
                                )
                                .wrap_mode(egui::TextWrapMode::Wrap),
                            );
                        }
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(format!(
                                "密码更新于 {} · 条目 {}",
                                platform::format_time(account.password_updated_at),
                                &account.id.to_string()[..8]
                            ))
                            .size(10.0)
                            .color(TEXT_4),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("显示密码会在 10 秒后自动复原")
                                .size(10.0)
                                .color(TEXT_4),
                        );
                        ui.add_space(16.0);
                    },
                );
            });
        });
}

fn strength_meter(ui: &mut egui::Ui, score: u8) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new((ui.available_width() - 34.0).max(40.0), 4.0),
            Sense::hover(),
        );
        let color = match score {
            0 | 1 => DANGER_500,
            2 => Color32::from_rgb(0xC8, 0x7A, 0x1E),
            3 => Color32::from_rgb(0x7A, 0x8F, 0x1F),
            _ => SUCCESS_700,
        };
        ui.painter()
            .rect_filled(rect, Rounding::same(2.0), SURFACE_3);
        let ratio = (score as f32 / 4.0).clamp(0.05, 1.0);
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(rect.width() * ratio, rect.height())),
            Rounding::same(2.0),
            color,
        );
        ui.label(
            RichText::new(stillvault_core::generator::strength_label(score))
                .size(10.0)
                .color(TEXT_3),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 按「卡片外宽」取列宽：断点与列宽分配各用各的基准，这里只是把两步串起来。
    fn cols_at(outer: f32) -> AccountColumns {
        account_columns(inner_from_outer(outer), hide_url_for_outer(outer))
    }

    fn sum(c: AccountColumns) -> f32 {
        c.name + c.url + c.updated + c.actions
    }

    /// AC-R1-01：1280×800 默认窗口 → 190 / 284 / 88 / 136，合计 == 698。
    #[test]
    fn columns_1280() {
        let cols = cols_at(732.0);
        assert_eq!(cols.name, 190.0);
        assert_eq!(cols.url, 284.0);
        assert_eq!(cols.updated, 88.0);
        assert_eq!(cols.actions, 136.0);
        assert!((sum(cols) - 698.0).abs() < 0.01);
    }

    /// AC-R1-02 / AC-R1-11：P-01 修订速查表十档（±2 DIP，账号列已取整故可用 ==）。
    #[test]
    fn columns_speed_table() {
        // (窗口宽, 卡片外宽, inner, 账号列, 地址列；地址列 None = 隐藏)
        let table: [(f32, f32, f32, f32, Option<f32>); 10] = [
            (960.0, 456.0, 422.0, 198.0, None),
            (1040.0, 536.0, 502.0, 278.0, None),
            (1060.0, 556.0, 522.0, 298.0, None),
            (1080.0, 576.0, 542.0, 147.0, Some(171.0)),
            (1100.0, 596.0, 562.0, 153.0, Some(185.0)),
            (1120.0, 572.0, 538.0, 146.0, Some(168.0)),
            (1200.0, 652.0, 618.0, 168.0, Some(226.0)),
            (1280.0, 732.0, 698.0, 190.0, Some(284.0)),
            (1440.0, 892.0, 858.0, 220.0, Some(414.0)),
            (1920.0, 1372.0, 1338.0, 220.0, Some(894.0)),
        ];
        for (window, outer, inner, name, url) in table {
            assert!(
                (inner_from_outer(outer) - inner).abs() < 0.01,
                "{window} 窗口的 inner 口径不一致"
            );
            let cols = cols_at(outer);
            assert_eq!(cols.name, name, "{window} 窗口账号列");
            match url {
                Some(u) => assert_eq!(cols.url, u, "{window} 窗口地址列"),
                None => assert_eq!(cols.url, 0.0, "{window} 窗口应隐藏地址列"),
            }
            assert_eq!(cols.updated, 88.0);
            assert_eq!(cols.actions, 136.0);
            assert!(
                (sum(cols) - inner).abs() < 0.01,
                "{window} 窗口四列合计应等于 inner"
            );
        }
    }

    /// AC-R1-03：断点 = 卡片外宽 568（等价 inner 534）；567.9 隐藏、568 显示。
    #[test]
    fn columns_hide_below_568() {
        let hidden = cols_at(567.9);
        assert_eq!(hidden.url, 0.0);
        assert!((hidden.name - 309.9).abs() < 0.01);

        let shown = cols_at(568.0);
        assert_eq!(shown.name, 145.0);
        assert_eq!(shown.url, 165.0, "显示分支下地址列最小 165");

        // 断点两侧等价于 inner 534，且 960/1040/1060 三档确实走隐藏分支。
        assert!(!hide_url_for_outer(568.0));
        assert!(hide_url_for_outer(567.999));
        assert!((inner_from_outer(568.0) - 534.0).abs() < 0.01);
        for outer in [456.0, 536.0, 556.0] {
            assert!(hide_url_for_outer(outer), "{outer} 应隐藏地址列");
            assert_eq!(cols_at(outer).url, 0.0);
        }
    }

    /// AC-R1-12（修订 02）：有垂直滚动条（1280 → 外宽 719、`inner` 685）→ 186 / 275，合计 685。
    ///
    /// 占位式滚动条（`bar_width 10` + 圆角与间隙）扣掉 13 DIP，`inner` 由 698 降为 685，
    /// 同一公式等比缩减；地址列 275 ≥ 165，文本上限 235，32 字符样例仍完整显示。
    #[test]
    fn columns_1280_scrollbar() {
        let cols = account_columns(685.0, false);
        assert_eq!(cols.name, 186.0);
        assert_eq!(cols.url, 275.0);
        assert_eq!(cols.updated, 88.0);
        assert_eq!(cols.actions, 136.0);
        assert!((sum(cols) - 685.0).abs() < 0.01, "有滚动条时合计应为 685");
        assert!(cols.url >= 165.0, "有滚动条时地址列仍 ≥165");
        assert_eq!(url_text_max(cols.url), 235.0);
        let sample = "db-prod-01.corp.internal:3306";
        assert!(
            sample.chars().count() as f32 * 6.6 < url_text_max(cols.url),
            "有滚动条时 32 字符样例仍不省略"
        );
    }

    /// AC-R1-03（再修订）：1120 两态——无滚动条 572 → 146/168；有滚动条 559 → 301/0。
    ///
    /// 559 < 568 走隐藏分支，账号列 = `525 − 224 = 301`。该「同窗口跨断点」为修订 02 Q-02
    /// 明确**接受**的行为（不调阈值、不预留 13 DIP）。
    #[test]
    fn columns_1120_with_scrollbar() {
        let nobar = cols_at(572.0);
        assert_eq!(nobar.name, 146.0);
        assert_eq!(nobar.url, 168.0);

        let withbar = cols_at(559.0);
        assert_eq!(withbar.url, 0.0, "有滚动条 559 < 568 → 隐藏地址列");
        assert_eq!(withbar.name, 301.0);
        assert!((sum(withbar) - 525.0).abs() < 0.01);

        // 断点先命中，`inner = 525` 的显示分支不可达；此处显式锁定其值，防止断点被误改。
        let forced = account_columns(525.0, false);
        assert_eq!(forced.name, 143.0);
        assert_eq!(forced.url, 158.0);
    }

    /// AC-R1-13（修订 02）：与滚动条状态无关的恒等式。
    ///
    /// 1. 同一 `inner` 必定得到同一组列宽——`account_columns` 是纯函数，不感知滚动条；
    /// 2. 十档窗口 × 两态（无滚动条 / 有滚动条 −13）各自都满足
    ///    `四列和 == inner`、`16 + 四列 + 16 + 描边 == 卡片外宽`、显示档地址列 ≥165。
    #[test]
    fn columns_state_invariant() {
        let outers = [
            456.0, 536.0, 556.0, 572.0, 576.0, 596.0, 652.0, 732.0, 892.0, 1372.0,
        ];
        for outer in outers {
            for state_outer in [outer, outer - 13.0] {
                let inner = inner_from_outer(state_outer);
                let hide = hide_url_for_outer(state_outer);
                let cols = account_columns(inner, hide);
                assert!(
                    (sum(cols) - inner).abs() < 0.01,
                    "outer={state_outer} 四列合计应等于 inner={inner}"
                );
                assert!(
                    (ROW_PAD_X + sum(cols) + ROW_PAD_X + 2.0 - state_outer).abs() < 0.01,
                    "outer={state_outer} 行总宽应等于卡片外宽"
                );
                if hide {
                    assert_eq!(cols.url, 0.0);
                } else {
                    assert!(cols.url >= 165.0, "outer={state_outer} 地址列不得低于 165");
                }
                // 状态无关：同一 inner 再一次求解必须完全相同。
                assert_eq!(account_columns(inner, hide), cols);
            }
        }
    }

    /// AC-R1-02：账号列取整（`round`），地址列必须是差值不取整（RK-02）。
    #[test]
    fn columns_round() {
        // 542 × 0.272 = 147.424 → 147
        assert_eq!(cols_at(576.0).name, 147.0);
        // 618 × 0.272 = 168.096 → 168
        assert_eq!(cols_at(652.0).name, 168.0);
        // 698 × 0.272 = 189.856 → 190
        assert_eq!(account_columns(698.0, false).name, 190.0);
        // 地址列吸收余量：不因取整而少 1 DIP
        assert!((account_columns(698.4, false).url - (698.4 - 190.0 - 224.0)).abs() < 0.01);
    }

    /// AC-R1-11：账号列下限 140、上限 220。
    #[test]
    fn columns_clamp() {
        // 强制显示分支：500 × 0.272 = 136 → 压到 140
        let low = account_columns(500.0, false);
        assert_eq!(low.name, 140.0);
        assert_eq!(low.url, 500.0 - 140.0 - 224.0);
        // 1000 × 0.272 = 272 → 压到 220，余量给地址列
        let high = account_columns(1000.0, false);
        assert_eq!(high.name, 220.0);
        assert_eq!(high.url, 1000.0 - 220.0 - 224.0);
    }

    /// AC-R1-11：`inner` 从 422 到 1338 逐 DIP 遍历，四列合计恒等于 inner。
    #[test]
    fn columns_sum_invariant() {
        for inner in 422..=1338 {
            let inner = inner as f32;
            let outer = inner + CARD_CHROME_X;
            let cols = account_columns(inner, hide_url_for_outer(outer));
            assert!(
                (sum(cols) - inner).abs() < 0.01,
                "inner={inner} 时四列合计 {} 应等于 {inner}",
                sum(cols)
            );
        }
    }

    /// AC-R1-01 / 约束 5：「操作」列右缘与卡片内容右缘对齐，不越出、不压内边距。
    #[test]
    fn columns_no_overflow() {
        for outer in [
            456.0, 536.0, 556.0, 572.0, 576.0, 596.0, 652.0, 732.0, 892.0, 1372.0,
        ] {
            let cols = cols_at(outer);
            // 行内：左内边距 + 四列 + 右内边距 + 描边 == 卡片外宽
            let total = ROW_PAD_X + sum(cols) + ROW_PAD_X + 2.0;
            assert!(
                (total - outer).abs() < 0.01,
                "outer={outer} 内容总宽 {total} 越界"
            );
            assert!(cols.url >= 0.0);
            // 显示分支下地址列不小于 165（修订 01 的可读线）。
            if !hide_url_for_outer(outer) {
                assert!(cols.url >= 165.0, "outer={outer} 地址列过窄");
            }
        }
    }

    /// AC-R1-05：1280 下地址列 284、文本上限 244；32 字符样例（≈211 DIP）不截断。
    #[test]
    fn address_text_budget_1280() {
        let cols = cols_at(732.0);
        assert_eq!(cols.url, 284.0);
        assert_eq!(url_text_max(cols.url), 244.0);
        let sample = "db-prod-01.corp.internal:3306";
        let measured = sample.chars().count() as f32 * 6.6;
        assert!(measured < url_text_max(cols.url), "32 字符样例应完整显示");
    }

    /// AC-R2-01：短地址时按钮左缘 = 文本实测宽 + 6。
    #[test]
    fn copy_button_follows_short_text() {
        let url_col = 284.0;
        for measured in [6.6, 13.2, 52.8, 211.2] {
            let off = url_button_offset(measured, url_col);
            assert!(
                (off - (measured + 6.0)).abs() < 0.01,
                "measured={measured} 时按钮应紧跟文本"
            );
        }
    }

    /// AC-R2-02：任何长度地址，按钮右缘距列右缘恒 ≥ 6（文本占满时恰好 6）。
    #[test]
    fn copy_button_right_edge_keeps_gap() {
        let url_col = 284.0;
        for measured in [0.0, 6.6, 52.8, 211.2, 244.0, 300.0, 3000.0] {
            let right = url_button_offset(measured, url_col) + 28.0;
            assert!(
                right <= url_col - 6.0 + 0.01,
                "measured={measured} 时按钮右缘 {right} 越过列右缘"
            );
        }
        // 超长（被省略）与刚好占满同位置
        assert_eq!(
            url_button_offset(244.0, url_col),
            url_button_offset(3000.0, url_col)
        );
        assert!((url_button_offset(3000.0, url_col) + 28.0 - (url_col - 6.0)).abs() < 0.01);
    }

    /// AC-R4-03/§7.2：箭头槽位 16（左缘 13），文本起点 35。
    #[test]
    fn fold_arrow_geometry() {
        assert_eq!(fold_text_offset(), 35.0);
        assert_eq!(FOLD_ARROW_INSET, 13.0);
        assert_eq!(FOLD_ARROW_SLOT, 16.0);
        assert_eq!(
            fold_text_offset(),
            FOLD_ARROW_INSET + FOLD_ARROW_SLOT + FOLD_TEXT_GAP
        );
    }

    /// AC-R4-15 / R-06：同一组头 250 ms 内的重复点击被忽略。
    #[test]
    fn fold_debounce() {
        assert!(fold_debounce_ok(f64::NEG_INFINITY, 0.0), "首次点击必须生效");
        assert!(!fold_debounce_ok(1.00, 1.10), "100 ms 内的第二击应被忽略");
        assert!(!fold_debounce_ok(1.00, 1.249));
        assert!(fold_debounce_ok(1.00, 1.25), "≥250 ms 后恢复响应");
    }

    /// 折叠箭头角度：展开 90°（指向下）、折叠 0°（指向右），复用 ChevronRight 几何。
    #[test]
    fn fold_chevron_angle() {
        let rect = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::splat(16.0));
        let span = |shape: &egui::Shape| -> (f32, f32) {
            let egui::Shape::Path(p) = shape else {
                panic!("箭头应为折线");
            };
            let xs = p.points.iter().map(|q| q.x);
            let ys = p.points.iter().map(|q| q.y);
            let (x0, x1) = (
                xs.clone().fold(f32::MAX, f32::min),
                xs.fold(f32::MIN, f32::max),
            );
            let (y0, y1) = (
                ys.clone().fold(f32::MAX, f32::min),
                ys.fold(f32::MIN, f32::max),
            );
            (x1 - x0, y1 - y0)
        };
        let (cx, cy) = span(&fold_chevron_shape(rect, 0.0, TEXT_3));
        assert!(cx < cy, "折叠态应指向右（x 跨度小于 y 跨度）");
        let (ex, ey) = span(&fold_chevron_shape(rect, 90.0, TEXT_3));
        assert!(ex > ey, "展开态旋转 90° 后应指向下");
        assert!((ex - cy).abs() < 0.01 && (ey - cx).abs() < 0.01);
    }

    /// §4.5 / B-01：tooltip 最多 6 行，超出部分以省略号收尾。
    #[test]
    fn tooltip_caps_at_six_lines() {
        assert_eq!(tooltip_body("db"), "db");
        let long = "a".repeat(500);
        let body = tooltip_body(&long);
        assert_eq!(body.matches('\n').count(), 5, "最多 6 行");
        assert!(body.ends_with('…'));
        assert_eq!(body.chars().filter(|c| *c == 'a').count(), 360);
    }
}
