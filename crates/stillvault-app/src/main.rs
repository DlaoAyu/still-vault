// 发布版为 GUI 子系统，避免弹出控制台窗口；`--features console` 保留控制台以便 CI 冒烟输出。
#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "console")),
    windows_subsystem = "windows"
)]

mod app;
mod behavior;
mod clipwatch;
mod config;
mod icons;
mod instance;
mod platform;
mod screens;
mod theme;
mod tray;
mod widgets;

use eframe::egui;
use std::time::Duration;

fn main() -> eframe::Result<()> {
    let args = config::parse_args();

    // 冒烟模式使用一次性配置目录：不读写真实用户配置，退出后整体删除。
    let smoke_cfg_dir = if args.smoke && std::env::var_os("STILLVAULT_CONFIG_DIR").is_none() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "stillvault-smoke-cfg-{}-{}",
            std::process::id(),
            stamp
        ));
        let _ = std::fs::create_dir_all(&dir);
        std::env::set_var("STILLVAULT_CONFIG_DIR", &dir);
        Some(dir)
    } else {
        None
    };

    let instance_lock = match platform::acquire_app_lock() {
        Ok(file) => file,
        Err(msg) => {
            eprintln!("{}", msg);
            // 1.0.5：先尝试命名事件唤醒已有实例（窗口可能还没创建好），
            // 事件不可用（如旧版本实例）时再按标题/进程号查找窗口。
            if !instance::notify_existing(Duration::from_secs(2)) {
                platform::show_main_window_retry(Duration::from_secs(2));
            }
            if let Some(dir) = smoke_cfg_dir {
                let _ = std::fs::remove_dir_all(dir);
            }
            return Ok(());
        }
    };

    // 主实例：安装「唤出已存在窗口」信令监听。
    instance::install();

    let cfg = config::AppConfig::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(platform::APP_TITLE)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 640.0])
        .with_app_id("stillvault")
        .with_icon(window_icon());
    if let Some(w) = &cfg.window {
        viewport = viewport.with_inner_size([w.width.max(960.0), w.height.max(640.0)]);
        if let (Some(x), Some(y)) = (w.x, w.y) {
            if x.is_finite() && y.is_finite() && x > -10000.0 && y > -10000.0 {
                viewport = viewport.with_position([x, y]);
            }
        }
    }
    if let Some((w, h)) = args.window_size {
        // 截图/回归时尺寸必须精确，不被上次保存的窗口状态覆盖。
        viewport = viewport.with_inner_size([w, h]);
    }
    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        ..Default::default()
    };

    let ui_scale = args.ui_scale;
    let app_args = args;
    let result = eframe::run_native(
        platform::APP_TITLE,
        options,
        Box::new(move |cc| {
            if let Some(scale) = ui_scale {
                cc.egui_ctx.set_zoom_factor(scale);
            }
            let app = app::App::new(cc, app_args, instance_lock)
                .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
    if let Some(dir) = smoke_cfg_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    result
}

/// 窗口/任务栏图标：解码内嵌 PNG（256×256），与 exe 资源、安装包使用同一份设计。
fn window_icon() -> egui::IconData {
    const PNG: &[u8] = include_bytes!("../../../assets/icon-256.png");
    match image::load_from_memory(PNG) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (width, height) = rgba.dimensions();
            egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            }
        }
        Err(_) => egui::IconData {
            rgba: vec![0; 4],
            width: 1,
            height: 1,
        },
    }
}
