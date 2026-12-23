use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle,
    Visuals,
};

// 设计令牌：与 design/02-ui-spec.md §4–§6 一致。
pub const BRAND_800: Color32 = Color32::from_rgb(0x0A, 0x3E, 0x39);
pub const BRAND_700: Color32 = Color32::from_rgb(0x0C, 0x4A, 0x44);
pub const BRAND_600: Color32 = Color32::from_rgb(0x11, 0x56, 0x4F);
pub const BRAND_500: Color32 = Color32::from_rgb(0x16, 0x6A, 0x61);
pub const BRAND_400: Color32 = Color32::from_rgb(0x2A, 0x85, 0x79);
pub const BRAND_100: Color32 = Color32::from_rgb(0xD3, 0xE7, 0xE3);
pub const BRAND_050: Color32 = Color32::from_rgb(0xE9, 0xF3, 0xF1);

pub const SURFACE_1: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const SURFACE_2: Color32 = Color32::from_rgb(0xF7, 0xF8, 0xF7);
pub const SURFACE_3: Color32 = Color32::from_rgb(0xF0, 0xF3, 0xF2);
pub const SURFACE_SUNKEN: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xF3);
pub const BORDER_1: Color32 = Color32::from_rgb(0xE3, 0xE6, 0xE4);
pub const BORDER_2: Color32 = Color32::from_rgb(0xD3, 0xD8, 0xD6);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0xB9, 0xC0, 0xBD);

pub const TEXT_1: Color32 = Color32::from_rgb(0x19, 0x1C, 0x1B);
pub const TEXT_2: Color32 = Color32::from_rgb(0x4E, 0x56, 0x54);
pub const TEXT_3: Color32 = Color32::from_rgb(0x6B, 0x74, 0x71);
pub const TEXT_4: Color32 = Color32::from_rgb(0x69, 0x72, 0x6E);
pub const TEXT_ON_BRAND: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);

pub const DANGER_700: Color32 = Color32::from_rgb(0x7F, 0x1B, 0x14);
pub const DANGER_600: Color32 = Color32::from_rgb(0xA2, 0x23, 0x1A);
pub const DANGER_500: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
pub const DANGER_050: Color32 = Color32::from_rgb(0xFC, 0xEC, 0xEA);
pub const DANGER_BORDER: Color32 = Color32::from_rgb(0xEF, 0xCD, 0xC8);

pub const WARN_700: Color32 = Color32::from_rgb(0x7A, 0x4A, 0x00);
pub const WARN_050: Color32 = Color32::from_rgb(0xFF, 0xF4, 0xE0);
pub const WARN_BORDER: Color32 = Color32::from_rgb(0xF0, 0xDC, 0xB4);

pub const SUCCESS_700: Color32 = Color32::from_rgb(0x0B, 0x6B, 0x43);
pub const SUCCESS_050: Color32 = Color32::from_rgb(0xE7, 0xF5, 0xEC);
pub const SUCCESS_BORDER: Color32 = Color32::from_rgb(0xC4, 0xE4, 0xD1);

pub const INFO_700: Color32 = Color32::from_rgb(0x1A, 0x4E, 0x85);
pub const INFO_050: Color32 = Color32::from_rgb(0xE9, 0xF1, 0xFA);
pub const INFO_BORDER: Color32 = Color32::from_rgb(0xC9, 0xDC, 0xF0);

pub const HIGHLIGHT_BG: Color32 = Color32::from_rgb(0xFC, 0xE9, 0xA8);
pub const HIGHLIGHT_FG: Color32 = Color32::from_rgb(0x5C, 0x44, 0x00);

pub const SCREEN_BG: Color32 = Color32::from_rgb(0xDD, 0xE2, 0xE1);

pub const TITLEBAR_H: f32 = 40.0;
pub const COMMANDBAR_H: f32 = 52.0;

// 1.0.4 布局基线：统一页面外边距、卡片内边距与分组间距，
// 避免内容贴边、分组之间糊成一片。
/// 页面内容区左右外边距（三栏工作区、设置、备份、导入、关于等共用）。
pub const PAGE_PAD_X: f32 = 16.0;
/// 页面内容区上下外边距。
pub const PAGE_PAD_Y: f32 = 16.0;
/// 卡片/分组容器内边距。
pub const CARD_PAD: f32 = 14.0;
/// 分组之间的垂直间距。
pub const GROUP_GAP: f32 = 12.0;
/// 表单字段之间的间距。
pub const FIELD_GAP: f32 = 12.0;

pub const FONT_SANS: &str = "stillvault-cjk";
pub const FONT_MONO: &str = "stillvault-mono";

pub fn env_colors(preset: stillvault_core::EnvPreset) -> (Color32, Color32, Color32) {
    use stillvault_core::EnvPreset as P;
    match preset {
        P::Production => (
            Color32::from_rgb(0x9E, 0x2A, 0x20),
            Color32::from_rgb(0xFB, 0xEA, 0xE7),
            Color32::from_rgb(0xEF, 0xCF, 0xC9),
        ),
        P::Test => (
            Color32::from_rgb(0x8A, 0x53, 0x00),
            Color32::from_rgb(0xFF, 0xF3, 0xDC),
            Color32::from_rgb(0xF0, 0xDC, 0xB4),
        ),
        P::Development => (
            Color32::from_rgb(0x1A, 0x4E, 0x85),
            Color32::from_rgb(0xE9, 0xF1, 0xFA),
            Color32::from_rgb(0xCB, 0xDD, 0xF1),
        ),
        P::Staging => (
            Color32::from_rgb(0x5B, 0x3A, 0x8E),
            Color32::from_rgb(0xF1, 0xEB, 0xFA),
            Color32::from_rgb(0xDC, 0xCF, 0xF0),
        ),
        P::Custom => (
            TEXT_2,
            Color32::from_rgb(0xF0, 0xF2, 0xF1),
            Color32::from_rgb(0xDC, 0xE1, 0xDF),
        ),
    }
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut style = (*ctx.style()).clone();
    let mut v = Visuals::light();
    v.panel_fill = SURFACE_1;
    v.window_fill = SURFACE_1;
    v.extreme_bg_color = SURFACE_1;
    v.faint_bg_color = SURFACE_2;
    v.code_bg_color = SURFACE_3;
    v.override_text_color = Some(TEXT_1);
    v.window_stroke = Stroke::new(1.0, BORDER_2);
    v.window_rounding = Rounding::same(8.0);
    v.menu_rounding = Rounding::same(6.0);
    v.selection.bg_fill = BRAND_100;
    v.selection.stroke = Stroke::new(1.0, BRAND_600);
    v.hyperlink_color = BRAND_600;
    v.widgets.noninteractive.bg_fill = SURFACE_1;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_1);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_2);
    v.widgets.inactive.bg_fill = SURFACE_1;
    v.widgets.inactive.weak_bg_fill = SURFACE_1;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_2);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_1);
    v.widgets.hovered.bg_fill = SURFACE_3;
    v.widgets.hovered.weak_bg_fill = SURFACE_3;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_1);
    v.widgets.active.bg_fill = Color32::from_rgb(0xE7, 0xEC, 0xEA);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0xE7, 0xEC, 0xEA);
    v.widgets.active.bg_stroke = Stroke::new(1.0, BRAND_500);
    v.widgets.open.bg_fill = SURFACE_1;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_2);
    v.widgets.noninteractive.rounding = Rounding::same(4.0);
    v.widgets.inactive.rounding = Rounding::same(4.0);
    v.widgets.hovered.rounding = Rounding::same(4.0);
    v.widgets.active.rounding = Rounding::same(4.0);
    style.visuals = v;
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(20.0)),
        (TextStyle::Body, FontId::proportional(13.0)),
        (TextStyle::Button, FontId::proportional(13.0)),
        (TextStyle::Small, FontId::proportional(11.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size = egui::vec2(28.0, 28.0);
    style.spacing.menu_margin = egui::Margin::same(4.0);
    style.spacing.window_margin = egui::Margin::same(0.0);
    style.spacing.indent = 16.0;
    style.spacing.scroll.bar_width = 10.0;
    style.spacing.scroll.floating = false;
    // 关闭标签文本选择：可选中标签会吞掉右键（账号行菜单打不开）并抢占 Ctrl+C
    // 的复制语义（把标签占位符写入剪贴板）。密码管理器不需要选中标签文字。
    style.interaction.selectable_labels = false;
    ctx.set_style(style);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some((bytes, index)) = find_cjk_font() {
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert(FONT_SANS.to_owned(), data);
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, FONT_SANS.to_owned());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push(FONT_SANS.to_owned());
    }
    if let Some(bytes) = find_mono_font() {
        let data = FontData::from_owned(bytes);
        fonts.font_data.insert(FONT_MONO.to_owned(), data);
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, FONT_MONO.to_owned());
    }
    ctx.set_fonts(fonts);
}

fn read_font(path: &std::path::Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok().filter(|b| !b.is_empty())
}

fn find_cjk_font() -> Option<(Vec<u8>, u32)> {
    #[cfg(windows)]
    let candidates: &[(&str, u32)] = &[
        ("C:\\Windows\\Fonts\\msyh.ttc", 0),
        ("C:\\Windows\\Fonts\\msyh.ttf", 0),
        ("C:\\Windows\\Fonts\\msyhl.ttc", 0),
        ("C:\\Windows\\Fonts\\simhei.ttf", 0),
        ("C:\\Windows\\Fonts\\simsun.ttc", 0),
    ];
    #[cfg(not(windows))]
    let candidates: &[(&str, u32)] = &[
        (
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            2,
        ),
        ("/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf", 0),
        ("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
    ];
    for (path, index) in candidates {
        if let Some(bytes) = read_font(std::path::Path::new(path)) {
            return Some((bytes, *index));
        }
    }
    None
}

fn find_mono_font() -> Option<Vec<u8>> {
    #[cfg(windows)]
    let candidates = [
        "C:\\Windows\\Fonts\\consola.ttf",
        "C:\\Windows\\Fonts\\CascadiaMono.ttf",
    ];
    #[cfg(not(windows))]
    let candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
    ];
    for path in candidates {
        if let Some(bytes) = read_font(std::path::Path::new(path)) {
            return Some(bytes);
        }
    }
    None
}
