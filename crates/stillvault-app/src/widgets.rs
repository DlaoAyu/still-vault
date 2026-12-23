use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Key, Layout, Margin, Response,
    RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::icons::{icon, paint, Icon};
use crate::theme::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Danger,
    Ghost,
    QuietDanger,
}

pub fn button(ui: &mut Ui, label: &str, kind: BtnKind, enabled: bool, min_width: f32) -> Response {
    let (fill, stroke_c, text_c) = match kind {
        BtnKind::Primary => (BRAND_600, BRAND_600, Color32::WHITE),
        BtnKind::Secondary => (SURFACE_1, BORDER_2, TEXT_1),
        BtnKind::Danger => (DANGER_600, DANGER_600, Color32::WHITE),
        BtnKind::Ghost => (Color32::TRANSPARENT, Color32::TRANSPARENT, TEXT_2),
        BtnKind::QuietDanger => (Color32::TRANSPARENT, Color32::TRANSPARENT, DANGER_600),
    };
    let b = egui::Button::new(RichText::new(label).size(13.0).color(text_c))
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke_c))
        .rounding(Rounding::same(4.0))
        .min_size(Vec2::new(min_width, 32.0));
    ui.add_enabled(enabled, b)
}

pub fn small_button(ui: &mut Ui, label: &str, kind: BtnKind, enabled: bool) -> Response {
    let (fill, stroke_c, text_c) = match kind {
        BtnKind::Primary => (BRAND_600, BRAND_600, Color32::WHITE),
        BtnKind::Secondary => (SURFACE_1, BORDER_2, TEXT_1),
        BtnKind::Danger => (DANGER_600, DANGER_600, Color32::WHITE),
        BtnKind::Ghost => (Color32::TRANSPARENT, Color32::TRANSPARENT, TEXT_2),
        BtnKind::QuietDanger => (Color32::TRANSPARENT, Color32::TRANSPARENT, DANGER_600),
    };
    let b = egui::Button::new(RichText::new(label).size(12.0).color(text_c))
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke_c))
        .rounding(Rounding::same(4.0))
        .min_size(Vec2::new(0.0, 26.0));
    ui.add_enabled(enabled, b)
}

pub struct IconClick {
    pub response: Response,
    pub activated: bool,
}

pub fn icon_button(
    ui: &mut Ui,
    kind: Icon,
    tooltip: &str,
    enabled: bool,
) -> IconClick {
    let size = 28.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(4.0), SURFACE_3);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            Rounding::same(4.0),
            Stroke::new(2.0, BRAND_500),
        );
    }
    let color = if enabled {
        if resp.has_focus() {
            BRAND_600
        } else {
            TEXT_2
        }
    } else {
        TEXT_4
    };
    paint(ui.painter(), rect.shrink(6.0), kind, color);
    let activated = enabled
        && (resp.clicked()
            || (resp.has_focus()
                && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space))));
    if enabled {
        resp.clone().on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tooltip);
    }
    IconClick {
        response: resp,
        activated,
    }
}

pub fn chip(
    ui: &mut Ui,
    label: &str,
    icon_kind: Option<Icon>,
    fg: Color32,
    bg: Color32,
    border: Color32,
) -> Response {
    let font = FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, fg);
    let icon_w = if icon_kind.is_some() { 12.0 + 4.0 } else { 0.0 };
    let width = 7.0 + icon_w + galley.size().x + 7.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    ui.painter()
        .rect(rect, Rounding::same(4.0), bg, Stroke::new(1.0, border));
    let mut x = rect.left() + 7.0;
    if let Some(k) = icon_kind {
        let r = egui::Rect::from_min_size(
            egui::pos2(x, rect.center().y - 6.0),
            Vec2::splat(12.0),
        );
        paint(ui.painter(), r, k, fg);
        x += 12.0 + 4.0;
    }
    ui.painter().galley(
        egui::pos2(x, rect.center().y - galley.size().y / 2.0),
        galley,
        fg,
    );
    resp
}

pub fn env_chip(ui: &mut Ui, preset: stillvault_core::EnvPreset, name: &str) -> Response {
    let (fg, bg, bd) = env_colors(preset);
    chip(ui, name, Some(Icon::for_env(preset)), fg, bg, bd)
}

pub fn type_badge(ui: &mut Ui, t: stillvault_core::SystemType) {
    chip(
        ui,
        t.label(),
        Some(Icon::for_system(t)),
        TEXT_2,
        SURFACE_2,
        BORDER_2,
    );
}

pub fn field_label(ui: &mut Ui, label: &str, required: bool, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).strong().color(TEXT_1));
        if required {
            ui.label(RichText::new("*").size(12.0).color(DANGER_600));
        }
        if !hint.is_empty() {
            ui.label(RichText::new(hint).size(11.0).color(TEXT_3));
        }
    });
}

pub fn text_input<'a>(
    ui: &mut Ui,
    value: &'a mut String,
    hint: &str,
    password: bool,
    error: bool,
) -> Response {
    let mut te = TextEdit::singleline(value)
        .hint_text(RichText::new(hint).size(12.0).color(TEXT_4))
        .desired_width(f32::INFINITY)
        .margin(Vec2::new(10.0, 7.0))
        .password(password)
        .font(FontId::proportional(13.0));
    if error {
        te = te.text_color(DANGER_600);
    }
    ui.add(te)
}

pub fn multiline_input<'a>(
    ui: &mut Ui,
    value: &'a mut String,
    hint: &str,
    rows: usize,
) -> Response {
    ui.add(
        TextEdit::multiline(value)
            .hint_text(RichText::new(hint).size(12.0).color(TEXT_4))
            .desired_width(f32::INFINITY)
            .desired_rows(rows)
            .margin(Vec2::new(10.0, 7.0))
            .font(FontId::proportional(13.0)),
    )
}

pub fn field_error(ui: &mut Ui, msg: &str) {
    if msg.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        icon(ui, Icon::Alert, 14.0, DANGER_600);
        ui.label(RichText::new(msg).size(12.0).color(DANGER_600));
    });
}

pub fn help_text(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.0).color(TEXT_3));
}

#[derive(Clone, Copy)]
pub enum NoticeKind {
    Info,
    Warn,
    Danger,
    Success,
    Neutral,
}

pub fn notice(ui: &mut Ui, kind: NoticeKind, text: &str) {
    let (bg, bd, fg, ic) = match kind {
        NoticeKind::Info => (INFO_050, INFO_BORDER, INFO_700, Icon::Info),
        NoticeKind::Warn => (WARN_050, WARN_BORDER, WARN_700, Icon::Alert),
        NoticeKind::Danger => (DANGER_050, DANGER_BORDER, DANGER_600, Icon::Alert),
        NoticeKind::Success => (SUCCESS_050, SUCCESS_BORDER, SUCCESS_700, Icon::CheckCircle),
        NoticeKind::Neutral => (SURFACE_2, BORDER_1, TEXT_2, Icon::Info),
    };
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0, bd))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(12.0, 9.0))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                paint(ui.painter(), r, ic, fg);
                ui.add(
                    egui::Label::new(RichText::new(text).size(12.0).color(fg))
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
                // 错误/警告提示可一键复制，便于报障（N-01）；普通提示不需要。
                if matches!(kind, NoticeKind::Danger | NoticeKind::Warn) {
                    copy_icon(ui, text, "复制提示内容");
                }
            });
        });
}

pub fn empty_state(
    ui: &mut Ui,
    kind: Icon,
    title: &str,
    desc: &str,
    action: Option<&str>,
) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(28.0);
        let (r, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        ui.painter()
            .rect_filled(r, Rounding::same(12.0), SURFACE_3);
        paint(ui.painter(), r.shrink(12.0), kind, TEXT_3);
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(14.0).strong().color(TEXT_1));
        ui.add(
            egui::Label::new(RichText::new(desc).size(12.0).color(TEXT_3)).wrap_mode(
                egui::TextWrapMode::Wrap,
            ),
        );
        if let Some(a) = action {
            ui.add_space(8.0);
            if ui
                .add(
                    egui::Button::new(RichText::new(a).size(13.0).color(Color32::WHITE))
                        .fill(BRAND_600)
                        .stroke(Stroke::new(1.0, BRAND_600))
                        .rounding(Rounding::same(4.0))
                        .min_size(Vec2::new(0.0, 32.0)),
                )
                .clicked()
            {
                clicked = true;
            }
        }
    });
    clicked
}

pub fn hsep(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 1.0),
        Sense::hover(),
    );
    ui.painter().rect_filled(rect, 0.0, BORDER_1);
}

pub fn badge_count(ui: &mut Ui, count: usize) {
    let text = count.to_string();
    let g = ui
        .painter()
        .layout_no_wrap(text.clone(), FontId::proportional(11.0), TEXT_2);
    let w = (g.size().x + 12.0).max(20.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::hover());
    ui.painter()
        .rect(rect, Rounding::same(9.0), SURFACE_1, Stroke::new(1.0, BORDER_1));
    ui.painter().galley(
        egui::pos2(rect.center().x - g.size().x / 2.0, rect.center().y - g.size().y / 2.0),
        g,
        TEXT_2,
    );
    resp.on_hover_text("账号数");
}

pub fn kv_row(ui: &mut Ui, key: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        ui.add_sized(
            Vec2::new(64.0, 20.0),
            egui::Label::new(RichText::new(key).size(11.0).color(TEXT_3)),
        );
        ui.add(
            egui::Label::new(RichText::new(value).size(12.0).color(TEXT_1))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
    });
}

/// 与 `kv_row` 相同，但空值也渲染（1.0.4：服务名等需要明确显示「—」的字段）。
pub fn kv_row_always(ui: &mut Ui, key: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.add_sized(
            Vec2::new(64.0, 20.0),
            egui::Label::new(RichText::new(key).size(11.0).color(TEXT_3)),
        );
        ui.add(
            egui::Label::new(RichText::new(value).size(12.0).color(TEXT_1))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
    });
}

/// 非敏感字段的显式复制按钮（N-01）：不恢复全局文本可选，避免行右键菜单被吞。
///
/// 复制后 1.5 秒内在按钮旁显示「已复制」。
pub fn copy_icon(ui: &mut Ui, text: &str, tooltip: &str) -> bool {
    let feedback_id = egui::Id::new(("sv-copy-feedback", text));
    let now = ui.input(|i| i.time);
    let until = ui
        .data(|d| d.get_temp::<f64>(feedback_id))
        .unwrap_or(f64::NEG_INFINITY);
    let copied = now < until;
    let kind = if copied { Icon::Check } else { Icon::Copy };
    let click = icon_button(ui, kind, tooltip, !text.is_empty());
    if click.activated {
        ui.ctx().copy_text(text.to_string());
        ui.data_mut(|d| d.insert_temp(feedback_id, now + 1.5));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(1600));
        return true;
    }
    if copied {
        ui.label(RichText::new("已复制").size(10.0).color(SUCCESS_700));
    }
    false
}

/// 带复制按钮的键值行，用于库路径、指纹等需要核对/报障的非敏感字段。
pub fn kv_row_copy(ui: &mut Ui, key: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_sized(
            Vec2::new(64.0, 20.0),
            egui::Label::new(RichText::new(key).size(11.0).color(TEXT_3)),
        );
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            copy_icon(ui, value, "复制");
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                ui.add(
                    egui::Label::new(RichText::new(value).size(12.0).color(TEXT_1))
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
            });
        });
    });
}

pub fn panel_scroll<'a>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, add);
}

pub fn page_header(ui: &mut Ui, title: &str, back: bool, back_label: &str) -> bool {
    let mut go_back = false;
    ui.horizontal(|ui| {
        if back && icon_button(ui, Icon::ArrowLeft, back_label, true).activated {
            go_back = true;
        }
        ui.label(RichText::new(title).size(20.0).strong().color(TEXT_1));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(2.0);
        });
    });
    go_back
}

pub fn right_aligned(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

pub fn spacer(ui: &mut Ui, h: f32) {
    ui.add_space(h);
}

pub fn horizontal_scroll_rows(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ScrollArea::horizontal().show(ui, add);
}

#[allow(dead_code)]
pub fn strong(text: &str) -> RichText {
    RichText::new(text).size(13.0).strong().color(TEXT_1)
}

#[allow(dead_code)]
pub fn muted(text: &str) -> RichText {
    RichText::new(text).size(12.0).color(TEXT_3)
}

#[allow(dead_code)]
pub fn centered_label(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.label(RichText::new(text).size(size).color(color));
    });
}

#[allow(dead_code)]
pub fn paint_text(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    size: f32,
    color: Color32,
    align: Align2,
) {
    painter.text(pos, align, text, FontId::proportional(size), color);
}
