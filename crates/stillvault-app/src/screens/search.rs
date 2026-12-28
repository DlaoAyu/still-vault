use eframe::egui::{
    self, Color32, FontId, Layout, Margin, RichText, Rounding, Sense, Stroke, TextStyle, Vec2,
};
use stillvault_core::search::{search, Highlight, HitKind, SearchScope};

use crate::app::{App, Screen};
use crate::icons::{paint, Icon};
use crate::theme::*;
use crate::widgets;

pub fn render(app: &mut App, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(28.0, 20.0)),
        )
        .show(ctx, |ui| {
            if widgets::page_header(ui, "搜索", true, "返回工作区") {
                app.screen = Screen::Workspace;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("搜索系统、环境、账号的非敏感字段。密码密文不参与搜索，也不可被搜索。")
                    .size(11.0)
                    .color(TEXT_3),
            );
            ui.add_space(14.0);
            let mut changed = false;
            ui.horizontal(|ui| {
                let resp = ui.add_sized(
                    Vec2::new((ui.available_width() - 20.0).max(120.0), 38.0),
                    egui::TextEdit::singleline(&mut app.search.query)
                        .hint_text("输入关键词…（Ctrl+F）")
                        .margin(Vec2::new(12.0, 9.0))
                        .font(FontId::proportional(14.0)),
                );
                if app.search.focus_query {
                    resp.request_focus();
                    app.search.focus_query = false;
                }
                changed |= resp.changed();
                if widgets::icon_button(ui, Icon::X, "清空", !app.search.query.is_empty()).activated {
                    app.search.query.clear();
                    changed = true;
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("范围").size(11.0).color(TEXT_3));
                for scope in SearchScope::all() {
                    let selected = app.search.scope == *scope;
                    let b = egui::Button::new(
                        RichText::new(scope.label())
                            .size(11.0)
                            .color(if selected { Color32::WHITE } else { TEXT_2 }),
                    )
                    .fill(if selected { BRAND_600 } else { SURFACE_1 })
                    .stroke(Stroke::new(
                        1.0,
                        if selected { BRAND_600 } else { BORDER_2 },
                    ))
                    .rounding(Rounding::same(4.0))
                    .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(b).clicked() && !selected {
                        app.search.scope = *scope;
                        changed = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(v) = app.vault() {
                        let _ = v;
                    }
                });
            });
            ui.add_space(12.0);

            if changed {
                let results = app
                    .vault()
                    .map(|v| search(v, &app.search.query, app.search.scope))
                    .unwrap_or_default();
                app.search.results = results;
                app.search.selected = 0;
            }

            let total = app.search.results.total;
            if total > 0 && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(hit) = flat_hit(app, app.search.selected) {
                    activate(app, &hit);
                    return;
                }
            }
            if app.search.query.trim().is_empty() {
                ui.add_space(40.0);
                widgets::empty_state(
                    ui,
                    Icon::Search,
                    "搜索你的密码库",
                    "可以搜索系统名称、环境名称、主机地址、用户名、备注与角色/用途。密码永远不会参与搜索。",
                    None,
                );
                return;
            }
            if total == 0 {
                ui.add_space(40.0);
                widgets::empty_state(
                    ui,
                    Icon::Search,
                    "没有匹配结果",
                    "尝试更短的关键词，或切换搜索范围。密码字段不可被搜索。",
                    None,
                );
                return;
            }

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("共 {} 个匹配，分布在 {} 个系统", total, app.search.results.groups.len()))
                        .size(11.0)
                        .color(TEXT_3),
                );
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("↑↓ 选择 · Enter 打开 · Esc 返回")
                            .size(10.0)
                            .color(TEXT_4),
                    );
                });
            });
            ui.add_space(6.0);

            // 键盘导航（输入框聚焦时不抢方向键）
            let typing = ctx.wants_keyboard_input();
            if !typing {
                let (down, up, enter) = ctx.input(|i| {
                    (
                        i.key_pressed(egui::Key::ArrowDown),
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::Enter),
                    )
                });
                if down {
                    app.search.selected = (app.search.selected + 1).min(total.saturating_sub(1));
                }
                if up {
                    app.search.selected = app.search.selected.saturating_sub(1);
                }
                if enter {
                    if let Some(hit) = flat_hit(app, app.search.selected) {
                        activate(app, &hit);
                        return;
                    }
                }
            }

            let mut flat = 0usize;
            let mut activate_hit: Option<stillvault_core::search::SearchHit> = None;
            egui::ScrollArea::vertical()
                .id_salt("search_results")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for group in &app.search.results.groups {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            paint(
                                ui.painter(),
                                r,
                                Icon::for_system(group.system_type),
                                TEXT_2,
                            );
                            ui.label(RichText::new(&group.system_name).size(12.0).strong());
                            ui.label(
                                RichText::new(format!("{} 个匹配", group.hits.len()))
                                    .size(10.0)
                                    .color(TEXT_3),
                            );
                        });
                        for hit in &group.hits {
                            let selected = flat == app.search.selected;
                            if hit_row(ui, flat, hit, selected) {
                                activate_hit = Some(hit.clone());
                            }
                            flat += 1;
                        }
                        ui.add_space(8.0);
                    }
                });
            if let Some(h) = activate_hit {
                activate(app, &h);
            }
        });
}

fn flat_hit(app: &App, index: usize) -> Option<stillvault_core::search::SearchHit> {
    let mut i = 0;
    for g in &app.search.results.groups {
        for h in &g.hits {
            if i == index {
                return Some(h.clone());
            }
            i += 1;
        }
    }
    None
}

fn activate(app: &mut App, hit: &stillvault_core::search::SearchHit) {
    match hit.kind {
        HitKind::Account => {
            if let Some(id) = hit.account_id {
                app.select_account(id);
            }
        }
        HitKind::Environment => {
            if let Some(eid) = hit.environment_id {
                if let Some((s, _)) = app.vault().and_then(|v| v.find_environment(eid)) {
                    app.selection.system = Some(s.id);
                }
                app.selection.env = Some(eid);
                app.selection.account = app
                    .vault()
                    .and_then(|v| v.find_environment(eid))
                    .and_then(|(_, e)| e.accounts.first())
                    .map(|a| a.id);
                // 1.0.6（R4-09）：命中环境与命中账号一样，强制展开该环境。
                app.collapsed_envs.expand(eid);
            }
        }
        HitKind::System => {
            app.select_system(hit.system_id);
        }
    }
    app.screen = Screen::Workspace;
    app.clear_reveal();
}

fn hit_row(
    ui: &mut egui::Ui,
    index: usize,
    hit: &stillvault_core::search::SearchHit,
    selected: bool,
) -> bool {
    let width = ui.available_width();
    let rect = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(width, 58.0));
    let _ = ui.allocate_exact_size(rect.size(), Sense::hover());
    let resp = ui.interact(rect, ui.id().with(("hit", index)), Sense::click());
    let bg = if selected {
        Color32::from_rgb(0xEA, 0xF2, 0xF0)
    } else if resp.hovered() {
        SURFACE_2
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 0.0, bg);
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            0.0,
            BRAND_600,
        );
    }
    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, BORDER_1),
    );
    let inner = rect.shrink2(Vec2::new(14.0, 6.0));
    ui.allocate_ui_at_rect(inner, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            let (icon, color) = match hit.kind {
                HitKind::System => (Icon::Vault, BRAND_600),
                HitKind::Environment => (Icon::Folder, TEXT_2),
                HitKind::Account => (Icon::User, TEXT_2),
            };
            paint(ui.painter(), r.shrink(2.0), icon, color);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&hit.title).size(12.0).strong());
                    ui.label(
                        RichText::new(format!("{}：", hit.field_label))
                            .size(10.0)
                            .color(TEXT_3),
                    );
                    highlighted_label(ui, &hit.snippet, &hit.highlights);
                });
                ui.add(
                    egui::Label::new(RichText::new(&hit.subtitle).size(10.0).color(TEXT_3))
                        .truncate(),
                );
            });
        });
    });
    resp.clicked()
}

fn highlighted_label(ui: &mut egui::Ui, text: &str, highlights: &[Highlight]) {
    if highlights.is_empty() {
        ui.add(
            egui::Label::new(RichText::new(text).size(11.0).color(TEXT_2))
                .wrap_mode(egui::TextWrapMode::Truncate),
        );
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let base = TextStyle::Body.resolve(ui.style());
    let chars: Vec<char> = text.chars().collect();
    let mut idx = 0usize;
    let mut ranges: Vec<(usize, usize)> = highlights
        .iter()
        .map(|h| (h.start.min(chars.len()), h.end.min(chars.len())))
        .collect();
    ranges.sort();
    for (start, end) in ranges {
        if start > idx {
            let seg: String = chars[idx..start].iter().collect();
            job.append(
                &seg,
                0.0,
                egui::TextFormat {
                    font_id: FontId::proportional(11.0),
                    color: TEXT_2,
                    ..Default::default()
                },
            );
        }
        if end > start {
            let seg: String = chars[start..end].iter().collect();
            job.append(
                &seg,
                0.0,
                egui::TextFormat {
                    font_id: FontId::proportional(11.0),
                    color: HIGHLIGHT_FG,
                    background: HIGHLIGHT_BG,
                    ..Default::default()
                },
            );
        }
        idx = end.max(idx);
    }
    if idx < chars.len() {
        let seg: String = chars[idx..].iter().collect();
        job.append(
            &seg,
            0.0,
            egui::TextFormat {
                font_id: base,
                color: TEXT_2,
                ..Default::default()
            },
        );
    }
    ui.add(egui::Label::new(job).truncate());
}

#[allow(dead_code)]
fn _unused() -> Color32 {
    SCREEN_BG
}
