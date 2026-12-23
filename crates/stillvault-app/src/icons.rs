use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Vault,
    Search,
    Plus,
    Lock,
    Unlock,
    Key,
    Eye,
    EyeOff,
    Copy,
    Check,
    CheckCircle,
    XCircle,
    Alert,
    Info,
    Settings,
    Download,
    Upload,
    Database,
    Server,
    Globe,
    App,
    Drive,
    Box,
    Shield,
    Clock,
    Trash,
    Edit,
    More,
    ChevronRight,
    ChevronDown,
    ArrowLeft,
    ArrowRight,
    FileLock,
    Folder,
    Filter,
    Sort,
    Flag,
    Flask,
    Code,
    User,
    Refresh,
    Help,
    X,
}

impl Icon {
    pub fn for_system(t: stillvault_core::SystemType) -> Icon {
        use stillvault_core::SystemType as T;
        match t {
            T::Software => Icon::App,
            T::Database => Icon::Database,
            T::Website => Icon::Globe,
            T::Server => Icon::Server,
            T::Nas => Icon::Drive,
            T::Other => Icon::Box,
        }
    }

    pub fn for_env(p: stillvault_core::EnvPreset) -> Icon {
        use stillvault_core::EnvPreset as P;
        match p {
            P::Production => Icon::Shield,
            P::Test => Icon::Flask,
            P::Development => Icon::Code,
            P::Staging => Icon::Flag,
            P::Custom => Icon::Folder,
        }
    }
}

pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    resp
}

pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width() / 24.0;
    let p = |x: f32, y: f32| -> Pos2 { rect.min + vec2(x * s, y * s) };
    let stroke = Stroke::new((1.6 * s).max(1.0), color);
    let thin = Stroke::new((1.4 * s).max(0.9), color);
    let line = |pts: Vec<Pos2>| painter.add(Shape::line(pts, stroke));
    match icon {
        Icon::Vault => {
            painter.rect_stroke(
                Rect::from_min_size(p(3.0, 3.5), vec2(18.0 * s, 17.0 * s)),
                egui::Rounding::same(2.6 * s),
                stroke,
            );
            painter.circle_stroke(p(12.0, 12.0), 4.2 * s, stroke);
            line(vec![p(12.0, 9.9), p(12.0, 12.0), p(13.4, 13.4)]);
            line(vec![p(6.2, 7.2), p(6.2, 9.2)]);
            line(vec![p(6.2, 14.8), p(6.2, 16.8)]);
        }
        Icon::Search => {
            painter.circle_stroke(p(10.6, 10.6), 6.4 * s, stroke);
            line(vec![p(15.3, 15.3), p(21.0, 21.0)]);
        }
        Icon::Plus => {
            line(vec![p(12.0, 5.0), p(12.0, 19.0), p(5.0, 12.0), p(19.0, 12.0)]);
        }
        Icon::Lock => {
            painter.rect_stroke(
                Rect::from_min_size(p(4.6, 10.4), vec2(14.8 * s, 10.0 * s)),
                egui::Rounding::same(2.2 * s),
                stroke,
            );
            line(vec![
                p(8.2, 10.4),
                p(8.2, 7.9),
                p(9.4, 6.4),
                p(12.0, 5.9),
                p(14.6, 6.4),
                p(15.8, 7.9),
                p(15.8, 10.4),
            ]);
            line(vec![p(12.0, 14.2), p(12.0, 16.7)]);
        }
        Icon::Unlock => {
            painter.rect_stroke(
                Rect::from_min_size(p(4.6, 10.4), vec2(14.8 * s, 10.0 * s)),
                egui::Rounding::same(2.2 * s),
                stroke,
            );
            line(vec![
                p(8.2, 10.4),
                p(8.2, 7.9),
                p(9.4, 6.4),
                p(13.0, 5.9),
                p(15.0, 6.6),
            ]);
            line(vec![p(12.0, 14.2), p(12.0, 16.7)]);
        }
        Icon::Key => {
            painter.circle_stroke(p(8.2, 15.8), 3.6 * s, stroke);
            line(vec![p(10.8, 13.2), p(20.0, 4.0)]);
            line(vec![p(17.2, 6.8), p(19.2, 8.8)]);
            line(vec![p(15.0, 9.0), p(17.0, 11.0)]);
        }
        Icon::Eye => {
            ellipse(painter, p(12.0, 12.0), 9.4 * s, 5.6 * s, stroke);
            painter.circle_stroke(p(12.0, 12.0), 2.9 * s, stroke);
        }
        Icon::EyeOff => {
            ellipse(painter, p(12.0, 12.0), 9.4 * s, 5.6 * s, thin);
            painter.circle_stroke(p(12.0, 12.0), 2.9 * s, thin);
            line(vec![p(4.0, 4.0), p(20.0, 20.0)]);
        }
        Icon::Copy => {
            painter.rect_stroke(
                Rect::from_min_size(p(8.8, 8.8), vec2(11.2 * s, 11.2 * s)),
                egui::Rounding::same(2.0 * s),
                stroke,
            );
            line(vec![
                p(15.2, 5.2),
                p(6.4, 5.2),
                p(5.0, 5.9),
                p(4.2, 7.4),
                p(4.2, 16.2),
            ]);
        }
        Icon::Check => {
            line(vec![p(4.8, 12.6), p(9.7, 17.5), p(19.4, 6.8)]);
        }
        Icon::CheckCircle => {
            painter.circle_stroke(p(12.0, 12.0), 8.6 * s, stroke);
            line(vec![p(8.0, 12.2), p(10.8, 15.0), p(16.2, 9.4)]);
        }
        Icon::XCircle => {
            painter.circle_stroke(p(12.0, 12.0), 8.6 * s, stroke);
            line(vec![p(9.0, 9.0), p(15.0, 15.0)]);
            line(vec![p(15.0, 9.0), p(9.0, 15.0)]);
        }
        Icon::Alert => {
            painter.add(Shape::closed_line(
                vec![p(12.0, 4.2), p(21.0, 19.6), p(3.0, 19.6)],
                stroke,
            ));
            line(vec![p(12.0, 9.4), p(12.0, 13.8)]);
            line(vec![p(12.0, 16.6), p(12.0, 16.8)]);
        }
        Icon::Info => {
            painter.circle_stroke(p(12.0, 12.0), 8.6 * s, stroke);
            line(vec![p(12.0, 11.2), p(12.0, 16.4)]);
            line(vec![p(12.0, 7.9), p(12.0, 8.1)]);
        }
        Icon::Settings => {
            line(vec![p(4.0, 7.5), p(9.5, 7.5)]);
            line(vec![p(14.5, 7.5), p(20.0, 7.5)]);
            painter.circle_stroke(p(12.0, 7.5), 2.1 * s, stroke);
            line(vec![p(4.0, 16.5), p(6.5, 16.5)]);
            line(vec![p(11.5, 16.5), p(20.0, 16.5)]);
            painter.circle_stroke(p(9.0, 16.5), 2.1 * s, stroke);
        }
        Icon::Download => {
            line(vec![p(12.0, 4.0), p(12.0, 15.0)]);
            line(vec![p(7.4, 10.6), p(12.0, 15.2), p(16.6, 10.6)]);
            line(vec![p(4.5, 19.5), p(19.5, 19.5)]);
        }
        Icon::Upload => {
            line(vec![p(12.0, 20.0), p(12.0, 9.0)]);
            line(vec![p(7.4, 13.4), p(12.0, 8.8), p(16.6, 13.4)]);
            line(vec![p(4.5, 4.5), p(19.5, 4.5)]);
        }
        Icon::Database => {
            painter.add(Shape::line(
                ellipse_points(p(12.0, 6.2), 7.4 * s, 2.9 * s, 24),
                stroke,
            ));
            line(vec![p(4.6, 6.2), p(4.6, 17.8)]);
            line(vec![p(19.4, 6.2), p(19.4, 17.8)]);
            painter.add(Shape::line(
                ellipse_points(p(12.0, 17.8), 7.4 * s, 2.9 * s, 24),
                stroke,
            ));
            painter.add(Shape::line(
                ellipse_points(p(12.0, 12.0), 7.4 * s, 2.9 * s, 24),
                thin,
            ));
        }
        Icon::Server => {
            painter.rect_stroke(
                Rect::from_min_size(p(3.4, 4.0), vec2(17.2 * s, 6.4 * s)),
                egui::Rounding::same(1.7 * s),
                stroke,
            );
            painter.rect_stroke(
                Rect::from_min_size(p(3.4, 13.6), vec2(17.2 * s, 6.4 * s)),
                egui::Rounding::same(1.7 * s),
                stroke,
            );
            line(vec![p(7.0, 7.2), p(7.1, 7.2)]);
            line(vec![p(7.0, 16.8), p(7.1, 16.8)]);
            line(vec![p(11.0, 7.2), p(16.0, 7.2)]);
            line(vec![p(11.0, 16.8), p(16.0, 16.8)]);
        }
        Icon::Globe => {
            painter.circle_stroke(p(12.0, 12.0), 8.6 * s, stroke);
            line(vec![p(3.6, 12.0), p(20.4, 12.0)]);
            painter.add(Shape::line(
                ellipse_points(p(12.0, 12.0), 3.6 * s, 8.6 * s, 28),
                thin,
            ));
        }
        Icon::App => {
            painter.rect_stroke(
                Rect::from_min_size(p(3.4, 4.6), vec2(17.2 * s, 14.8 * s)),
                egui::Rounding::same(2.2 * s),
                stroke,
            );
            line(vec![p(3.4, 9.0), p(20.6, 9.0)]);
            line(vec![p(6.6, 6.9), p(6.7, 6.9)]);
            line(vec![p(9.0, 6.9), p(9.1, 6.9)]);
        }
        Icon::Drive => {
            painter.rect_stroke(
                Rect::from_min_size(p(3.2, 6.4), vec2(17.6 * s, 11.2 * s)),
                egui::Rounding::same(2.2 * s),
                stroke,
            );
            line(vec![p(3.2, 13.4), p(20.8, 13.4)]);
            painter.circle_filled(p(7.2, 16.8), 0.9 * s, color);
            line(vec![p(11.4, 16.8), p(17.2, 16.8)]);
        }
        Icon::Box => {
            painter.add(Shape::closed_line(
                vec![
                    p(12.0, 3.2),
                    p(20.0, 7.4),
                    p(20.0, 16.6),
                    p(12.0, 20.8),
                    p(4.0, 16.6),
                    p(4.0, 7.4),
                ],
                stroke,
            ));
            line(vec![p(4.0, 7.4), p(12.0, 11.7), p(20.0, 7.4)]);
            line(vec![p(12.0, 11.7), p(12.0, 20.8)]);
        }
        Icon::Shield => {
            painter.add(Shape::closed_line(
                vec![
                    p(12.0, 3.2),
                    p(19.0, 5.7),
                    p(19.0, 11.6),
                    p(12.0, 20.5),
                    p(5.0, 11.6),
                    p(5.0, 5.7),
                ],
                stroke,
            ));
            line(vec![p(9.0, 11.8), p(11.2, 14.0), p(15.2, 9.4)]);
        }
        Icon::Clock => {
            painter.circle_stroke(p(12.0, 12.0), 8.6 * s, stroke);
            line(vec![p(12.0, 7.4), p(12.0, 12.0), p(15.2, 14.0)]);
        }
        Icon::Trash => {
            line(vec![p(4.2, 7.0), p(19.8, 7.0)]);
            line(vec![p(9.2, 7.0), p(9.2, 4.6), p(14.8, 4.6), p(14.8, 7.0)]);
            line(vec![p(6.6, 7.0), p(7.5, 20.4), p(16.5, 20.4), p(17.4, 7.0)]);
            line(vec![p(10.4, 11.0), p(10.4, 16.6)]);
            line(vec![p(13.6, 11.0), p(13.6, 16.6)]);
        }
        Icon::Edit => {
            painter.add(Shape::closed_line(
                vec![p(4.0, 20.1), p(8.6, 19.0), p(19.0, 8.6), p(15.4, 5.0), p(5.0, 15.4)],
                stroke,
            ));
            line(vec![p(13.8, 6.6), p(17.4, 10.2)]);
        }
        Icon::More => {
            for x in [6.0, 12.0, 18.0] {
                painter.circle_filled(p(x, 12.0), 1.4 * s, color);
            }
        }
        Icon::ChevronRight => {
            line(vec![p(9.6, 6.2), p(15.4, 12.0), p(9.6, 17.8)]);
        }
        Icon::ChevronDown => {
            line(vec![p(6.2, 9.6), p(12.0, 15.4), p(17.8, 9.6)]);
        }
        Icon::ArrowLeft => {
            line(vec![p(19.0, 12.0), p(5.0, 12.0)]);
            line(vec![p(11.0, 6.0), p(5.0, 12.0), p(11.0, 18.0)]);
        }
        Icon::ArrowRight => {
            line(vec![p(5.0, 12.0), p(19.0, 12.0)]);
            line(vec![p(13.0, 6.0), p(19.0, 12.0), p(13.0, 18.0)]);
        }
        Icon::FileLock => {
            line(vec![p(6.0, 3.6), p(13.2, 3.6), p(18.4, 8.8), p(18.4, 12.6)]);
            line(vec![p(13.0, 3.6), p(13.0, 9.0), p(18.2, 9.0)]);
            painter.rect_stroke(
                Rect::from_min_size(p(11.6, 14.2), vec2(9.2 * s, 6.2 * s)),
                egui::Rounding::same(1.6 * s),
                stroke,
            );
            line(vec![p(14.4, 14.2), p(14.4, 12.8), p(15.4, 12.0), p(17.0, 12.0), p(18.0, 12.8), p(18.0, 14.2)]);
        }
        Icon::Folder => {
            painter.add(Shape::closed_line(
                vec![p(3.4, 6.6), p(9.4, 6.6), p(11.4, 9.2), p(20.6, 9.2), p(20.6, 19.4), p(3.4, 19.4)],
                stroke,
            ));
        }
        Icon::Filter => {
            line(vec![p(4.0, 6.4), p(20.0, 6.4)]);
            line(vec![p(7.2, 12.0), p(16.8, 12.0)]);
            line(vec![p(10.2, 17.6), p(13.8, 17.6)]);
        }
        Icon::Sort => {
            line(vec![p(7.2, 5.4), p(7.2, 18.6)]);
            line(vec![p(4.0, 15.4), p(7.2, 18.6), p(10.4, 15.4)]);
            line(vec![p(16.8, 18.6), p(16.8, 5.4)]);
            line(vec![p(13.6, 8.6), p(16.8, 5.4), p(20.0, 8.6)]);
        }
        Icon::Flag => {
            line(vec![p(6.0, 20.4), p(6.0, 4.2)]);
            line(vec![p(6.0, 4.6), p(17.0, 4.6), p(14.8, 8.2), p(17.0, 11.8), p(6.0, 11.8)]);
        }
        Icon::Flask => {
            line(vec![p(9.4, 3.4), p(14.6, 3.4)]);
            line(vec![p(10.4, 3.4), p(10.4, 9.2), p(5.6, 18.0), p(7.2, 20.6), p(16.8, 20.6), p(18.4, 18.0), p(13.6, 9.2), p(13.6, 3.4)]);
            line(vec![p(8.0, 14.6), p(16.0, 14.6)]);
        }
        Icon::Code => {
            line(vec![p(9.2, 8.0), p(5.0, 12.0), p(9.2, 16.0)]);
            line(vec![p(14.8, 8.0), p(19.0, 12.0), p(14.8, 16.0)]);
        }
        Icon::User => {
            painter.circle_stroke(p(12.0, 8.4), 3.6 * s, stroke);
            painter.add(Shape::line(
                vec![p(4.6, 20.2), p(6.0, 16.8), p(8.6, 14.8), p(12.0, 14.2), p(15.4, 14.8), p(18.0, 16.8), p(19.4, 20.2)],
                stroke,
            ));
        }
        Icon::Refresh => {
            painter.add(Shape::line(
                arc_points(p(12.0, 12.0), 7.6 * s, -1.2, 4.2, 24),
                stroke,
            ));
            line(vec![p(19.8, 4.4), p(19.8, 8.8), p(15.4, 8.8)]);
        }
        Icon::Help => {
            painter.circle_stroke(p(12.0, 12.0), 8.6 * s, stroke);
            line(vec![p(9.6, 9.4), p(11.0, 8.2), p(13.0, 8.4), p(14.0, 9.8), p(13.4, 11.4), p(12.0, 12.2), p(12.0, 13.4)]);
            line(vec![p(12.0, 16.6), p(12.0, 16.8)]);
        }
        Icon::X => {
            line(vec![p(6.0, 6.0), p(18.0, 18.0)]);
            line(vec![p(18.0, 6.0), p(6.0, 18.0)]);
        }
    }
}

fn ellipse_points(center: Pos2, rx: f32, ry: f32, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            pos2(center.x + rx * a.cos(), center.y + ry * a.sin())
        })
        .collect()
}

fn arc_points(center: Pos2, r: f32, start: f32, end: f32, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let a = start + (end - start) * i as f32 / n as f32;
            pos2(center.x + r * a.cos(), center.y + r * a.sin())
        })
        .collect()
}

fn ellipse(painter: &Painter, center: Pos2, rx: f32, ry: f32, stroke: Stroke) {
    painter.add(Shape::line(ellipse_points(center, rx, ry, 32), stroke));
}
