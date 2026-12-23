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
                    .stroke(Stroke::new(1.0, BORDER_1)),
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
        .frame(egui::Frame::none().fill(SURFACE_1))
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
            let hide_url = ui.available_width() < 470.0;
            for env in &system.environments {
                env_group(ui, env, app, hide_url, action);
            }
            ui.add_space(24.0);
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
    let header = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 45.0));
    let _ = ui.allocate_exact_size(header.size(), Sense::hover());
    ui.painter().rect_filled(header, 0.0, SURFACE_2);
    ui.painter().line_segment(
        [header.left_bottom(), header.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );
    ui.allocate_ui_at_rect(header.shrink2(Vec2::new(16.0, 0.0)), |ui| {
        ui.horizontal_centered(|ui| {
            widgets::env_chip(ui, env.preset, &env.name);
            if !env.host.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(&env.host)
                            .size(11.0)
                            .monospace()
                            .color(TEXT_3),
                    )
                    .wrap_mode(egui::TextWrapMode::Truncate),
                );
            }
            ui.label(
                RichText::new(format!("{} 个账号", env.accounts.len()))
                    .size(11.0)
                    .color(TEXT_3),
            );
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
            });
        });
    });

    let table_header = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 26.0));
    let _ = ui.allocate_exact_size(table_header.size(), Sense::hover());
    ui.allocate_ui_at_rect(table_header.shrink2(Vec2::new(16.0, 0.0)), |ui| {
        ui.horizontal_centered(|ui| {
            ui.add_sized(
                Vec2::new((ui.available_width() - 340.0).max(60.0), 26.0),
                egui::Label::new(RichText::new("账号").size(10.0).strong().color(TEXT_3)),
            );
            if !hide_url {
                ui.add_sized(
                    Vec2::new(140.0, 26.0),
                    egui::Label::new(RichText::new("地址").size(10.0).strong().color(TEXT_3)),
                );
            }
            ui.add_sized(
                Vec2::new(74.0, 26.0),
                egui::Label::new(RichText::new("更新").size(10.0).strong().color(TEXT_3)),
            );
            ui.add_sized(
                Vec2::new(140.0, 26.0),
                egui::Label::new(RichText::new("操作").size(10.0).strong().color(TEXT_3)),
            );
        });
    });
    ui.painter().line_segment(
        [table_header.left_bottom(), table_header.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );

    if env.accounts.is_empty() {
        let empty_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 40.0));
        let _ = ui.allocate_exact_size(empty_rect.size(), Sense::hover());
        ui.allocate_ui_at_rect(
            empty_rect.shrink2(Vec2::new(16.0, 0.0)),
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("这个环境还没有账号。").size(11.0).color(TEXT_3));
                    if ui.link(RichText::new("新建账号").size(11.0)).clicked() {
                        if let Some(sid) = app.selection.system {
                            *action = Some(WsAction::NewAccount(sid, env.id));
                        }
                    }
                });
            },
        );
        ui.add_space(6.0);
        return;
    }

    for (index, a) in env.accounts.iter().enumerate() {
        account_row(ui, index, a, env, app, hide_url, action);
    }
}

fn account_row(
    ui: &mut egui::Ui,
    index: usize,
    a: &Account,
    env: &Environment,
    app: &App,
    hide_url: bool,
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
    let inner = rect.shrink2(Vec2::new(16.0, 6.0));
    ui.allocate_ui_at_rect(inner, |ui| {
        ui.horizontal_centered(|ui| {
            let target_w =
                (ui.available_width() - if hide_url { 200.0 } else { 340.0 }).max(80.0);
            ui.allocate_ui_with_layout(
                Vec2::new(target_w, 40.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.label(RichText::new(&a.username).size(13.0).strong());
                    if !a.role.is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&a.role).size(11.0).color(TEXT_3),
                            )
                            .wrap_mode(egui::TextWrapMode::Truncate),
                        );
                    }
                },
            );
            if !hide_url {
                ui.add_sized(
                    Vec2::new(140.0, 20.0),
                    egui::Label::new(
                        RichText::new(if a.url.is_empty() {
                            "—".to_string()
                        } else {
                            a.url.clone()
                        })
                        .size(11.0)
                        .monospace()
                        .color(TEXT_2),
                    )
                    .truncate(),
                );
            }
            ui.add_sized(
                Vec2::new(74.0, 20.0),
                egui::Label::new(
                    RichText::new(platform::format_date(a.updated_at))
                        .size(11.0)
                        .color(TEXT_3),
                ),
            );
            ui.horizontal(|ui| {
                if widgets::icon_button(ui, Icon::User, "复制用户名 (Ctrl+Shift+C)", true).activated
                {
                    row_action = Some(WsAction::CopyUser(a.id));
                }
                if widgets::icon_button(ui, Icon::Key, "复制密码 (Ctrl+C)", true).activated {
                    row_action = Some(WsAction::CopyPwd(a.id));
                }
                if widgets::icon_button(ui, Icon::Edit, "编辑账号", true).activated {
                    row_action = Some(WsAction::EditAccount(a.id));
                }
                if widgets::icon_button(ui, Icon::Trash, "删除账号", true).activated {
                    row_action = Some(WsAction::DeleteAccount(a.id));
                }
            });
            let _ = env;
        });
    });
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
                        widgets::kv_row(ui, "地址", &account.url);
                        widgets::kv_row(
                            ui,
                            "端口",
                            &account.port.map(|p| p.to_string()).unwrap_or_default(),
                        );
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
