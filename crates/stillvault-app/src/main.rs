// 发布版为 GUI 子系统，避免弹出控制台窗口；`--features console` 保留控制台以便 CI 冒烟输出。
#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "console")),
    windows_subsystem = "windows"
)]

mod app;
mod config;
mod icons;
mod platform;
mod screens;
mod theme;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args = config::parse_args();

    let instance_lock = match platform::acquire_app_lock() {
        Ok(file) => file,
        Err(msg) => {
            eprintln!("{}", msg);
            platform::focus_existing_window();
            return Ok(());
        }
    };

    let cfg = config::AppConfig::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(platform::APP_TITLE)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 640.0])
        .with_app_id("stillvault");
    if let Some(w) = &cfg.window {
        viewport = viewport.with_inner_size([w.width.max(960.0), w.height.max(640.0)]);
        if let (Some(x), Some(y)) = (w.x, w.y) {
            if x.is_finite() && y.is_finite() && x > -10000.0 && y > -10000.0 {
                viewport = viewport.with_position([x, y]);
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        ..Default::default()
    };

    let app_args = args;
    let result = eframe::run_native(
        platform::APP_TITLE,
        options,
        Box::new(move |cc| {
            let app = app::App::new(cc, app_args, instance_lock)
                .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
    result
}
