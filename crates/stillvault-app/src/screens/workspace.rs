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
    Reveal(Uuid),
    MoveSystem(Uuid, i32),
    SortByName,
    SetFilter(Option<SystemType>),
}

pub fn render(app: &mut App, ctx: &egui::Context) {
    let width = ctx.screen_rect().width();
    let (left_w, right_w) = if width >= 1120.0 { (216.0, 300.0) } else { (196.0, 276.0) };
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
                    if ui.selectable_label(app.selection.type_filter.is_none(), "全部类型").clicked() {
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
                        egui::Label::new(
                            RichText::new(&system.notes).size(11.0).color(TEXT_3),
                        )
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
            // 地址列 + 固定列 + 账号列最小宽度放不下时隐藏地址列，
            // 否则固定列会溢出卡片、把「操作」按钮挤出可视区域。
            let need_url = ROW_PAD_X * 2.0 + 120.0 + COL_URL + COL_UPDATED + COL_ACTIONS;
            let hide_url = ui.available_width() < need_url;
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
pub const COL_URL: f32 = 168.0;
pub const COL_UPDATED: f32 = 88.0;
/// 4 个图标按钮（28）与 3 段 8px 间距。
pub const COL_ACTIONS: f32 = 4.0 * 28.0 + 3.0 * 8.0;

/// `inner_width` 为扣掉左右内边距后的可用宽度。
pub fn account_columns(inner_width: f32, hide_url: bool) -> AccountColumns {
    let fixed = COL_UPDATED + COL_ACTIONS + if hide_url { 0.0 } else { COL_URL };
    AccountColumns {
        name: (inner_width - fixed).max(120.0),
        url: if hide_url { 0.0 } else { COL_URL },
        updated: COL_UPDATED,
        actions: COL_ACTIONS,
    }
}

/// 固定宽度的表格单元格：先分配精确矩形，再在其中渲染内容。
/// `allocate_ui_with_layout` 会收缩到内容宽度，是表头与数据列错位的根因。
fn cell(ui: &mut egui::Ui, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.allocate_ui_at_rect(rect, add);
}

fn header_text(ui: &mut egui::Ui, text: &str) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add(egui::Label::new(RichText::new(text).size(10.5).strong().color(TEXT_3)));
    });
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
            ui.painter().rect_filled(
                header,
                Rounding {
                    nw: 8.0,
                    ne: 8.0,
                    sw: 0.0,
                    se: 0.0,
                },
                SURFACE_2,
            );
            // 左侧 4px 主题色竖条：扫描列表时作为视觉锚点。
            ui.painter().rect_filled(
                Rect::from_min_size(header.min + Vec2::new(1.0, 0.0), Vec2::new(4.0, header.height())),
                Rounding {
                    nw: 8.0,
                    ne: 0.0,
                    sw: 0.0,
                    se: 0.0,
                },
                preset_fg,
            );
            ui.allocate_ui_at_rect(header.shrink2(Vec2::new(14.0, 0.0)), |ui| {
                // 先由右侧操作区占位，剩余空间给标题与主机，窄窗口下自动截断而不是互相挤压。
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::Trash, "删除环境", true).activated {
                        *action = Some(WsAction::DeleteEnv(
                            app.selection.system.unwrap_or_default(),
                            env.id,
                        ));
                    }
                    if widgets::icon_button(ui, Icon::Edit, "编辑环境", true).activated {
                        *action = Some(WsAction::EditEnv(
                            app.selection.system.unwrap_or_default(),
                            env.id,
                        ));
                    }
                    if widgets::small_button(ui, "新建账号", BtnKind::Secondary, true).clicked() {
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
                            widgets::chip(
                                ui,
                                env.preset.label(),
                                Some(Icon::for_env(env.preset)),
                                preset_fg,
                                preset_bg,
                                preset_border,
                            );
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
                            if widgets::icon_button(ui, Icon::Copy, "复制主机地址", true).activated
                            {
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
            ui.painter().line_segment(
                [header.left_bottom(), header.right_bottom()],
                Stroke::new(1.0, BORDER_2),
            );

            // ---- 表头与数据行共用列宽 ----
            let cols = account_columns(width - 2.0 - ROW_PAD_X * 2.0, hide_url);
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
            let x_updated =
                head_inner.left() + cols.name + if hide_url { 0.0 } else { cols.url };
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
                        ui.label(RichText::new("这个环境还没有账号。").size(11.0).color(TEXT_3));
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

fn header_cell(ui: &mut egui::Ui, rect: Rect, text: &str) {
    place(ui, rect, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(text).size(10.5).strong().color(TEXT_3)));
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
    place(
        ui,
        Rect::from_min_size(egui::pos2(x0, y), Vec2::new(cols.name, h)),
        |ui| {
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.add(egui::Label::new(RichText::new(&a.username).size(13.0).strong()).truncate());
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
    let x_url = x0 + cols.name;
    if !hide_url {
        place(
            ui,
            Rect::from_min_size(egui::pos2(x_url, y), Vec2::new(cols.url, h)),
            |ui| {
                let center_y = ui.max_rect().center().y;
                let text_w = (cols.url - 28.0 - 6.0).max(40.0);
                let text_rect = Rect::from_min_size(
                    egui::pos2(x_url, center_y - 10.0),
                    Vec2::new(text_w, 20.0),
                );
                let text = if a.url.is_empty() {
                    "—".to_string()
                } else {
                    a.url.clone()
                };
                place(ui, text_rect, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(text).size(11.0).monospace().color(TEXT_2),
                            )
                            .truncate(),
                        );
                    });
                });
                let icon_rect = Rect::from_min_size(
                    egui::pos2(x_url + text_w + 6.0, center_y - 14.0),
                    Vec2::splat(28.0),
                );
                let mut copied = false;
                place(ui, icon_rect, |ui| {
                    copied = widgets::icon_button(ui, Icon::Copy, "复制地址", !a.url.is_empty())
                        .activated;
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
        (Icon::User, "复制用户名 (Ctrl+Shift+C)", WsAction::CopyUser(a.id)),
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
    ui.painter().rect_filled(header, 0.0, Color32::from_rgb(0xFC, 0xFD, 0xFC));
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
    let revealed = app
        .revealed
        .as_ref()
        .filter(|r| r.account_id == account.id);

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
                            egui::Label::new(
                                RichText::new(&account.username).size(16.0).strong(),
                            )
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
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if widgets::icon_button(ui, Icon::Copy, "复制密码", true)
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
                                        });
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
                        if widgets::button(ui, "复制密码", BtnKind::Primary, true, content_w).clicked()
                        {
                            *action = Some(WsAction::CopyPwd(account.id));
                        }
                        ui.add_space(6.0);
                        if widgets::button(ui, "复制用户名", BtnKind::Secondary, true, content_w)
                            .clicked()
                        {
                            *action = Some(WsAction::CopyUser(account.id));
                        }
                        ui.add_space(14.0);
                        widgets::kv_row_always(ui, "地址", if account.url.is_empty() {
            "—"
        } else {
            account.url.as_str()
        });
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
        let (rect, _) = ui.allocate_exact_size(Vec2::new((ui.available_width() - 34.0).max(40.0), 4.0), Sense::hover());
        let color = match score {
            0 | 1 => DANGER_500,
            2 => Color32::from_rgb(0xC8, 0x7A, 0x1E),
            3 => Color32::from_rgb(0x7A, 0x8F, 0x1F),
            _ => SUCCESS_700,
        };
        ui.painter().rect_filled(rect, Rounding::same(2.0), SURFACE_3);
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

    /// 1.0.4：表头与数据行共用 `account_columns`，列宽合计必须正好等于内容宽度，
    /// 否则表头会与单元格错位。
    #[test]
    fn account_columns_fill_row_width() {
        let inner = 700.0;
        let cols = account_columns(inner, false);
        let sum = cols.name + cols.url + cols.updated + cols.actions;
        assert!(
            (sum - inner).abs() < 0.01,
            "列宽合计 {sum} 应等于内容宽度 {inner}"
        );
        assert_eq!(cols.updated, COL_UPDATED);
        assert_eq!(cols.actions, COL_ACTIONS);
        assert_eq!(cols.url, COL_URL);
    }

    #[test]
    fn account_columns_hide_url_reallocates_to_name() {
        let cols = account_columns(700.0, true);
        assert_eq!(cols.url, 0.0, "窄窗口下地址列应隐藏");
        let sum = cols.name + cols.updated + cols.actions;
        assert!((sum - 700.0).abs() < 0.01);
        assert!(cols.name > account_columns(700.0, false).name);
    }

    #[test]
    fn account_columns_keep_name_readable_on_narrow_width() {
        let cols = account_columns(320.0, false);
        assert!(cols.name >= 120.0, "账号列不得被压缩到不可读");
    }
}
