use eframe::egui::{
    self, Align, Color32, FontId, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};
use stillvault_core::crypto::KdfParams;
use stillvault_core::generator::{estimate_strength, master_password_error, strength_label};

use crate::app::{wipe, App, Screen, ToastKind};
use crate::icons::{paint, Icon};
use crate::platform;
use crate::theme::*;
use crate::widgets::{self, BtnKind, NoticeKind};

pub fn render_init(app: &mut App, ctx: &egui::Context) {
    if app.init.step == 4 && app.init.busy {
        create_vault(app);
    }

    egui::SidePanel::left("init_brand")
        .exact_width(300.0)
        .frame(egui::Frame::none().fill(BRAND_700))
        .show(ctx, |ui| {
            ui.add_space(40.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                ui.painter().rect_filled(r, Rounding::same(8.0), Color32::from_white_alpha(28));
                paint(ui.painter(), r.shrink(6.0), Icon::Vault, Color32::WHITE);
                ui.label(
                    RichText::new("静匣")
                        .size(20.0)
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.label(
                    RichText::new("StillVault")
                        .size(12.0)
                        .color(Color32::from_rgb(0xC9, 0xE4, 0xDE)),
                );
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new("只属于这台电脑的加密密码库")
                    .size(13.0)
                    .color(Color32::from_rgb(0xD9, 0xEC, 0xE8)),
            );
            ui.add_space(36.0);
            for (i, (title, desc)) in [
                ("选择库位置", "库文件保存在本机，由你决定放在哪里"),
                ("设置主密码", "主密码是唯一钥匙，至少 12 个字符"),
                ("确认无法找回", "忘记主密码将无法恢复任何数据"),
                ("创建密码库", "生成加密空库并进入工作区"),
            ]
            .iter()
            .enumerate()
            {
                let active = (i as u8 + 1) == app.init.step;
                let done = (i as u8 + 1) < app.init.step;
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                    let bg = if active || done {
                        Color32::from_white_alpha(36)
                    } else {
                        Color32::from_white_alpha(14)
                    };
                    ui.painter().rect_filled(r, Rounding::same(11.0), bg);
                    let label = if done {
                        "✓".to_string()
                    } else {
                        format!("{}", i + 1)
                    };
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(11.0),
                        if active || done {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(0x9F, 0xC3, 0xBB)
                        },
                    );
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(*title)
                                .size(13.0)
                                .strong()
                                .color(if active {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(0xC9, 0xE4, 0xDE)
                                }),
                        );
                        ui.label(
                            RichText::new(*desc)
                                .size(11.0)
                                .color(Color32::from_rgb(0x9F, 0xC3, 0xBB)),
                        );
                    });
                });
                ui.add_space(18.0);
            }
            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                ui.add_space(24.0);
                ui.label(
                    RichText::new("完全离线 · 无账号 · 无遥测 · 无自动更新")
                        .size(10.0)
                        .color(Color32::from_rgb(0x9F, 0xC3, 0xBB)),
                );
            });
        });

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(40.0, 30.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("第 {} 步 / 共 4 步", app.init.step))
                        .size(11.0)
                        .color(TEXT_3),
                );
            });
            ui.add_space(4.0);
            let title = match app.init.step {
                1 => "选择密码库位置",
                2 => "设置主密码",
                3 => "确认安全边界",
                _ => "正在创建密码库",
            };
            ui.label(RichText::new(title).size(20.0).strong());
            ui.add_space(6.0);

            match app.init.step {
                1 => {
                    ui.label(
                        RichText::new(
                            "库文件是一个加密文件，默认放在「文档」目录。你也可以选择其他本地文件夹。",
                        )
                        .size(12.0)
                        .color(TEXT_2),
                    );
                    ui.add_space(16.0);
                    widgets::field_label(ui, "库文件路径", true, "");
                    ui.horizontal(|ui| {
                        let resp = ui.add_sized(
                            Vec2::new((ui.available_width() - 76.0).max(80.0), 32.0),
                            egui::TextEdit::singleline(&mut app.init.path)
                                .margin(Vec2::new(10.0, 7.0)),
                        );
                        if resp.changed() {
                            app.init.error.clear();
                        }
                        if widgets::button(ui, "浏览…", BtnKind::Secondary, true, 68.0).clicked() {
                            if let Some(p) = platform::pick_save_file(
                                "选择密码库位置",
                                &platform::default_vault_path(),
                                "静匣密码库",
                                stillvault_core::VAULT_EXT,
                            ) {
                                app.init.path = p.to_string_lossy().to_string();
                            }
                        }
                    });
                    ui.add_space(12.0);
                    widgets::field_label(ui, "密码库名称", true, "1–64 个字符");
                    widgets::text_input(
                        ui,
                        &mut app.init.vault_name,
                        "例如：我的密码库",
                        false,
                        false,
                    );
                    ui.add_space(14.0);
                    widgets::notice(
                        ui,
                        NoticeKind::Info,
                        "静匣不会联网，也不会创建任何账号。库文件归你所有，可随时复制备份或迁移到其他电脑。",
                    );
                    if !app.init.error.is_empty() {
                        ui.add_space(10.0);
                        widgets::notice(ui, NoticeKind::Danger, &app.init.error);
                    }
                }
                2 => {
                    ui.label(
                        RichText::new("主密码用于派生加密密钥，静匣不保存主密码，也无法找回。")
                            .size(12.0)
                            .color(TEXT_2),
                    );
                    ui.add_space(16.0);
                    widgets::field_label(ui, "主密码", true, "至少 12 个字符");
                    ui.horizontal(|ui| {
                        let pw = widgets::text_input(
                            ui,
                            &mut app.init.password,
                            "输入主密码",
                            !app.init.show_pw,
                            false,
                        );
                        if pw.changed() {
                            app.init.error.clear();
                        }
                        if widgets::icon_button(
                            ui,
                            if app.init.show_pw { Icon::EyeOff } else { Icon::Eye },
                            if app.init.show_pw { "隐藏" } else { "显示" },
                            true,
                        )
                        .activated
                        {
                            app.init.show_pw = !app.init.show_pw;
                        }
                    });
                    ui.add_space(8.0);
                    strength_bar(ui, estimate_strength(&app.init.password));
                    ui.add_space(12.0);
                    widgets::field_label(ui, "确认主密码", true, "");
                    widgets::text_input(
                        ui,
                        &mut app.init.confirm,
                        "再次输入主密码",
                        !app.init.show_pw,
                        false,
                    );
                    // 输入修正后立即清除「两次不一致」提示（B-04），无需再点一次下一步。
                    refresh_confirm_error(
                        &app.init.password,
                        &app.init.confirm,
                        &mut app.init.error,
                    );
                    ui.add_space(14.0);
                    widgets::notice(
                        ui,
                        NoticeKind::Neutral,
                        "建议使用一句只有你知道的长短语。静匣不限制字符类别，但长度越长越安全。",
                    );
                    if !app.init.error.is_empty() {
                        ui.add_space(10.0);
                        widgets::notice(ui, NoticeKind::Danger, &app.init.error);
                    }
                }
                3 => {
                    widgets::notice(
                        ui,
                        NoticeKind::Danger,
                        "忘记主密码将无法找回。静匣没有后门、没有找回流程、没有厂商协助，也无法绕过加密。请自行妥善备份库文件与主密码。",
                    );
                    ui.add_space(14.0);
                    let mut checked = app.init.accepted;
                    if ui
                        .checkbox(
                            &mut checked,
                            RichText::new("我已知晓：忘记主密码将永久失去密码库中的数据")
                                .size(13.0),
                        )
                        .changed()
                    {
                        app.init.accepted = checked;
                    }
                    ui.add_space(14.0);
                    egui::Frame::none()
                        .fill(SURFACE_2)
                        .stroke(Stroke::new(1.0, BORDER_1))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            widgets::kv_row(ui, "名称", &app.init.vault_name);
                            widgets::kv_row(ui, "位置", &app.init.path);
                            widgets::kv_row(ui, "加密", "Argon2id + AES-256-GCM");
                            widgets::kv_row(ui, "网络", "完全离线，运行期零网络请求");
                        });
                    if !app.init.error.is_empty() {
                        ui.add_space(10.0);
                        widgets::notice(ui, NoticeKind::Danger, &app.init.error);
                    }
                }
                _ => {
                    ui.add_space(40.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("正在派生密钥并创建加密库…").size(13.0));
                    });
                    ui.add_space(12.0);
                    widgets::notice(
                        ui,
                        NoticeKind::Info,
                        "创建过程约需 1 秒。请不要关闭应用；中断不会留下半成品库文件。",
                    );
                }
            }

            ui.add_space(24.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                match app.init.step {
                    1 => {
                        if widgets::button(ui, "下一步", BtnKind::Primary, true, 88.0).clicked() {
                            validate_step1(app);
                        }
                    }
                    2 => {
                        if widgets::button(ui, "下一步", BtnKind::Primary, true, 88.0).clicked() {
                            validate_step2(app);
                        }
                        if widgets::button(ui, "上一步", BtnKind::Secondary, true, 80.0).clicked() {
                            app.init.step = 1;
                            app.init.error.clear();
                        }
                    }
                    3 => {
                        let enabled = app.init.accepted;
                        if widgets::button(ui, "创建密码库", BtnKind::Primary, enabled, 104.0)
                            .clicked()
                        {
                            app.init.step = 4;
                            app.init.busy = true;
                            ctx.request_repaint();
                        }
                        if widgets::button(ui, "上一步", BtnKind::Secondary, true, 80.0).clicked() {
                            app.init.step = 2;
                            app.init.error.clear();
                        }
                    }
                    _ => {}
                }
            });
        });
}

fn validate_step1(app: &mut App) {
    let path = std::path::PathBuf::from(app.init.path.trim());
    if app.init.path.trim().is_empty() {
        app.init.error = "请选择库文件路径".into();
        return;
    }
    if app.init.vault_name.trim().is_empty() || app.init.vault_name.chars().count() > 64 {
        app.init.error = "密码库名称必须为 1–64 个字符".into();
        return;
    }
    if path.exists() {
        app.init.error = "该位置已存在文件。为避免覆盖，请更换路径或从该库启动。".into();
        return;
    }
    let parent = path.parent().unwrap_or(std::path::Path::new("."));
    if let Err(e) = platform::directory_writable(parent) {
        app.init.error = format!("无法在此位置创建库文件：{}。请更换到有写入权限的文件夹。", e);
        return;
    }
    app.init.error.clear();
    app.init.step = 2;
}

/// 两次输入不一致的提示文案（B-04 回归点）。
pub const MISMATCH_ERROR: &str = "两次输入的主密码不一致，请重新输入。";

/// 当主密码与确认框已一致（或确认框被清空）时，移除残留的「不一致」提示。
pub fn refresh_confirm_error(password: &str, confirm: &str, error: &mut String) {
    if error == MISMATCH_ERROR && (confirm.is_empty() || password == confirm) {
        error.clear();
    }
}

fn validate_step2(app: &mut App) {
    if let Some(err) = master_password_error(&app.init.password) {
        app.init.error = err;
        return;
    }
    if app.init.password != app.init.confirm {
        app.init.error = MISMATCH_ERROR.into();
        return;
    }
    app.init.error.clear();
    app.init.step = 3;
}

fn create_vault(app: &mut App) {
    app.init.busy = false;
    let path = std::path::PathBuf::from(app.init.path.trim());
    let store = stillvault_core::store::VaultStore::new(path.clone());
    let kdf = match KdfParams::default_random() {
        Ok(k) => k,
        Err(e) => {
            app.init.error = e.to_string();
            app.init.step = 3;
            return;
        }
    };
    let result = stillvault_core::format::create(
        &app.init.password,
        app.init.vault_name.trim(),
        kdf,
        stillvault_core::model::now_unix(),
    );
    let (bytes, unlocked) = match result {
        Ok(v) => v,
        Err(e) => {
            app.init.error = format!("创建失败：{}", e);
            app.init.step = 3;
            return;
        }
    };
    if let Err(e) = store.write_new(&bytes) {
        app.init.error = format!("{}", e);
        app.init.step = 1;
        return;
    }
    let lock = match store.try_lock() {
        Ok(l) => l,
        Err(e) => {
            app.init.error = e.to_string();
            app.init.step = 1;
            return;
        }
    };
    wipe(&mut app.init.password);
    wipe(&mut app.init.confirm);
    app.open_session(unlocked, lock, path);
    app.add_toast("密码库已创建，接下来添加系统与环境", ToastKind::Success);
}

pub fn render_unlock(app: &mut App, ctx: &egui::Context) {
    if app.unlock.busy {
        app.do_unlock();
        return;
    }
    let now = platform::now_ms() / 1000;
    let wait_left = (app.unlock.wait_until - now).max(0);

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(SURFACE_1))
        .show(ctx, |ui| {
            let avail = ui.available_height();
            ui.add_space((avail * 0.16).max(20.0));
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                ui.painter().rect_filled(r, Rounding::same(12.0), BRAND_600);
                paint(ui.painter(), r.shrink(10.0), Icon::Vault, Color32::WHITE);
                ui.add_space(12.0);
                ui.label(RichText::new("静匣 StillVault").size(20.0).strong());
                ui.label(RichText::new("完全离线 · 只在本机运行").size(11.0).color(TEXT_3));
                ui.add_space(20.0);
                egui::Frame::none()
                    .fill(SURFACE_1)
                    .stroke(Stroke::new(1.0, BORDER_2))
                    .rounding(Rounding::same(12.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 28.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(32),
                    })
                    .inner_margin(Margin::same(26.0))
                    .show(ui, |ui| {
                        ui.set_width(392.0);
                        ui.label(RichText::new("解锁密码库").size(16.0).strong());
                        ui.add_space(4.0);
                        let path = app.vault_path.to_string_lossy().to_string();
                        ui.label(
                            RichText::new(format!("库文件：{}", path))
                                .size(10.0)
                                .color(TEXT_4),
                        );
                        ui.add_space(16.0);
                        if app.unlock.missing {
                            widgets::notice(
                                ui,
                                NoticeKind::Danger,
                                "上次使用的库文件不存在，可能已被移动、重命名或删除。静匣不会自动创建空库覆盖原位置。",
                            );
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                if widgets::button(ui, "选择其他库", BtnKind::Secondary, true, 104.0)
                                    .clicked()
                                {
                                    if let Some(p) = platform::pick_open_file(
                                        "选择密码库",
                                        "静匣密码库",
                                        stillvault_core::VAULT_EXT,
                                    ) {
                                        app.vault_path = p.clone();
                                        app.store = Some(stillvault_core::store::VaultStore::new(p.clone()));
                                        app.throttle =
                                            Some(stillvault_core::throttle::Throttle::for_vault(&p));
                                        app.unlock.missing = false;
                                        app.unlock.path_input = p.to_string_lossy().to_string();
                                    }
                                }
                                if widgets::button(ui, "从备份恢复", BtnKind::Primary, true, 104.0)
                                    .clicked()
                                {
                                    app.enter_recovery("库文件缺失".into());
                                }
                            });
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("提示：也可以在启动时用 --vault 指定库文件路径。")
                                    .size(10.0)
                                    .color(TEXT_4),
                            );
                        } else {
                            if app.unlock.busy_lock {
                                widgets::notice(
                                    ui,
                                    NoticeKind::Warn,
                                    "另一个静匣实例已打开此库。为避免两个窗口互相覆盖，本窗口暂不加载数据。",
                                );
                                ui.add_space(10.0);
                            }
                            widgets::field_label(ui, "主密码", true, "");
                            ui.horizontal(|ui| {
                                let resp = widgets::text_input(
                                    ui,
                                    &mut app.unlock.password,
                                    "输入主密码",
                                    !app.unlock.show_pw,
                                    !app.unlock.error.is_empty(),
                                );
                                if resp.changed() {
                                    app.unlock.error.clear();
                                }
                                if widgets::icon_button(
                                    ui,
                                    if app.unlock.show_pw { Icon::EyeOff } else { Icon::Eye },
                                    "显示/隐藏主密码",
                                    true,
                                )
                                .activated
                                {
                                    app.unlock.show_pw = !app.unlock.show_pw;
                                }
                            });
                            ui.add_space(10.0);
                            let can = wait_left == 0;
                            if widgets::button(ui, "解锁", BtnKind::Primary, can, ui.available_width())
                                .clicked()
                                || (can
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                    && !app.unlock.password.is_empty())
                            {
                                if app.unlock.password.is_empty() {
                                    app.unlock.error = "请输入主密码".into();
                                } else {
                                    app.unlock.busy = true;
                                    ctx.request_repaint();
                                }
                            }
                            if !app.unlock.error.is_empty() {
                                ui.add_space(10.0);
                                widgets::notice(ui, NoticeKind::Danger, &app.unlock.error);
                            }
                            if wait_left > 0 {
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!(
                                        "等待中：{} 分 {} 秒",
                                        wait_left / 60,
                                        wait_left % 60
                                    ))
                                    .size(12.0)
                                    .color(WARN_700),
                                );
                            }
                        }
                        ui.add_space(16.0);
                        widgets::hsep(ui);
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "忘记主密码无法找回。静匣没有后门、没有找回流程，也无法绕过加密。",
                            )
                            .size(10.0)
                            .color(TEXT_3),
                        );
                    });
                ui.add_space(14.0);
                ui.label(
                    RichText::new("运行期零网络请求 · 无遥测 · 无自动更新")
                        .size(10.0)
                        .color(TEXT_4),
                );
                if app.lock_reason.is_some() {
                    ui.add_space(10.0);
                    widgets::notice(
                        ui,
                        NoticeKind::Neutral,
                        &format!(
                            "{}。解锁后将回到主工作区。",
                            app.lock_reason.map(|r| r.text()).unwrap_or("已锁定")
                        ),
                    );
                }
            });
        });
}

pub fn render_lock(app: &mut App, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(SURFACE_2))
        .show(ctx, |ui| {
            let avail = ui.available_height();
            ui.add_space((avail * 0.22).max(30.0));
            ui.vertical_centered(|ui| {
                egui::Frame::none()
                    .fill(SURFACE_1)
                    .stroke(Stroke::new(1.0, BORDER_2))
                    .rounding(Rounding::same(14.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 28.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(26),
                    })
                    .inner_margin(Margin::same(28.0))
                    .show(ui, |ui| {
                        ui.set_width(360.0);
                        ui.vertical_centered(|ui| {
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::splat(48.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, Rounding::same(24.0), BRAND_050);
                            paint(ui.painter(), r.shrink(12.0), Icon::Lock, BRAND_700);
                            ui.add_space(12.0);
                            ui.label(RichText::new("静匣已锁定").size(18.0).strong());
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    app.lock_reason
                                        .map(|r| r.text())
                                        .unwrap_or("密码库已锁定"),
                                )
                                .size(12.0)
                                .color(TEXT_2),
                            );
                            if let Some(t) = &app.lock_time {
                                ui.label(
                                    RichText::new(format!("锁定时间：{}", t))
                                        .size(10.0)
                                        .color(TEXT_4),
                                );
                            }
                            ui.add_space(18.0);
                            if widgets::button(
                                ui,
                                "输入主密码解锁",
                                BtnKind::Primary,
                                true,
                                ui.available_width(),
                            )
                            .clicked()
                            {
                                app.locked = false;
                                app.unlock.password.clear();
                                app.unlock.error.clear();
                                app.unlock.busy = false;
                                app.screen = Screen::Unlock;
                                app.session_lock_flag
                                    .store(false, std::sync::atomic::Ordering::SeqCst);
                            }
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("解锁后所有已显示密码会被重新遮罩")
                                    .size(10.0)
                                    .color(TEXT_4),
                            );
                        });
                    });
            });
        });
}

pub fn render_change_password(app: &mut App, ctx: &egui::Context) {
    if app.change_pw.busy {
        do_change_password(app);
        return;
    }
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(32.0, 24.0)),
        )
        .show(ctx, |ui| {
            if widgets::page_header(ui, "修改主密码", true, "返回") {
                app.screen = Screen::Settings;
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new("旧主密码验证通过后，静匣会用新主密码重新包裹数据密钥，并以原子方式替换库文件。")
                    .size(12.0)
                    .color(TEXT_2),
            );
            ui.add_space(18.0);
            ui.allocate_ui_with_layout(
                Vec2::new(520.0, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    widgets::field_label(ui, "当前主密码", true, "");
                    widgets::text_input(
                        ui,
                        &mut app.change_pw.old,
                        "输入当前主密码",
                        !app.change_pw.show,
                        false,
                    );
                    ui.add_space(14.0);
                    widgets::field_label(ui, "新主密码", true, "至少 12 个字符");
                    widgets::text_input(
                        ui,
                        &mut app.change_pw.new,
                        "输入新主密码",
                        !app.change_pw.show,
                        false,
                    );
                    strength_bar(ui, estimate_strength(&app.change_pw.new));
                    ui.add_space(14.0);
                    widgets::field_label(ui, "确认新主密码", true, "");
                    ui.horizontal(|ui| {
                        let resp = widgets::text_input(
                            ui,
                            &mut app.change_pw.confirm,
                            "再次输入新主密码",
                            !app.change_pw.show,
                            false,
                        );
                        if resp.changed() {
                            app.change_pw.error.clear();
                        }
                        if widgets::icon_button(
                            ui,
                            if app.change_pw.show { Icon::EyeOff } else { Icon::Eye },
                            "显示/隐藏",
                            true,
                        )
                        .activated
                        {
                            app.change_pw.show = !app.change_pw.show;
                        }
                    });
                    ui.add_space(16.0);
                    widgets::notice(
                        ui,
                        NoticeKind::Warn,
                        "修改成功后旧主密码立即失效；若写入失败，静匣会保留原库，旧主密码仍然有效。",
                    );
                    if !app.change_pw.error.is_empty() {
                        ui.add_space(10.0);
                        widgets::notice(ui, NoticeKind::Danger, &app.change_pw.error);
                    }
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if widgets::button(ui, "修改主密码", BtnKind::Primary, true, 112.0).clicked()
                        {
                            if let Some(e) = master_password_error(&app.change_pw.new) {
                                app.change_pw.error = e;
                            } else if app.change_pw.new != app.change_pw.confirm {
                                app.change_pw.error = "两次输入的新主密码不一致".into();
                            } else if app.change_pw.old.is_empty() {
                                app.change_pw.error = "请输入当前主密码".into();
                            } else {
                                app.change_pw.busy = true;
                                ctx.request_repaint();
                            }
                        }
                        if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked() {
                            app.screen = Screen::Settings;
                        }
                    });
                },
            );
        });
}

fn do_change_password(app: &mut App) {
    app.change_pw.busy = false;
    let Some(store) = app.store.as_ref() else {
        app.change_pw.error = "库未初始化".into();
        return;
    };
    let store = stillvault_core::store::VaultStore::new(store.path().to_path_buf());
    let bytes = match store.read() {
        Ok(b) => b,
        Err(e) => {
            app.change_pw.error = e.to_string();
            return;
        }
    };
    let kdf = match KdfParams::default_random() {
        Ok(k) => k,
        Err(e) => {
            app.change_pw.error = e.to_string();
            return;
        }
    };
    let old = std::mem::take(&mut app.change_pw.old);
    let new = std::mem::take(&mut app.change_pw.new);
    match stillvault_core::format::change_password(&bytes, &old, &new, kdf) {
        Ok((new_bytes, new_unlocked)) => {
            match store.write(&new_bytes, "修改主密码前备份") {
                Ok(()) => {
                    app.unlocked = Some(new_unlocked);
                    wipe(&mut app.change_pw.confirm);
                    app.add_toast("主密码已修改，旧主密码已失效", ToastKind::Success);
                    app.screen = Screen::Settings;
                }
                Err(e) => {
                    app.change_pw.error = format!(
                        "修改失败：写入库文件时出错（{}）。静匣已保留原库，旧主密码仍然有效。",
                        e
                    );
                }
            }
        }
        Err(stillvault_core::VaultError::WrongPassword) => {
            app.change_pw.error = "当前主密码错误，密码库未做任何修改。".into();
        }
        Err(e) => {
            app.change_pw.error = format!(
                "修改失败：{}。静匣已保留原库，旧主密码仍然有效。",
                e
            );
        }
    }
    let mut old = zeroize::Zeroizing::new(old);
    let mut new = zeroize::Zeroizing::new(new);
    old.clear();
    new.clear();
}

pub fn render_recovery(app: &mut App, ctx: &egui::Context) {
    if app.recovery.busy {
        do_recovery(app);
        return;
    }
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(32.0, 24.0)),
        )
        .show(ctx, |ui| {
            ui.label(RichText::new("异常恢复").size(20.0).strong());
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "静匣没有加载当前库文件，也没有写入任何内容。请选择一份滚动备份进行恢复。",
                )
                .size(12.0)
                .color(TEXT_2),
            );
            ui.add_space(12.0);
            widgets::notice(ui, NoticeKind::Danger, &app.recovery.reason);
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("库路径：{}", app.vault_path.display()))
                    .size(10.0)
                    .color(TEXT_4),
            );
            ui.add_space(16.0);
            ui.label(RichText::new("可用滚动备份").size(13.0).strong());
            ui.add_space(6.0);
            if app.recovery.backups.is_empty() {
                widgets::notice(
                    ui,
                    NoticeKind::Warn,
                    "此库目录下没有可用的滚动备份。你可以选择其他库文件，或从此前导出的加密备份恢复。",
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for b in &app.recovery.backups {
                            let selected = app.recovery.selected == Some(b.index);
                            let label = format!(
                                "备份 {} · {} · {}{}",
                                b.index,
                                platform::format_time(b.modified.unwrap_or(0)),
                                platform::format_bytes(b.size),
                                if b.reason.is_empty() {
                                    String::new()
                                } else {
                                    format!(" · {}", b.reason)
                                }
                            );
                            if ui.selectable_label(selected, RichText::new(label).size(12.0)).clicked()
                            {
                                app.recovery.selected = Some(b.index);
                            }
                        }
                    });
            }
            ui.add_space(14.0);
            widgets::field_label(ui, "该备份对应的主密码", true, "");
            ui.horizontal(|ui| {
                let resp = widgets::text_input(
                    ui,
                    &mut app.recovery.password,
                    "输入导出/保存该备份时使用的主密码",
                    !app.recovery.show_pw,
                    !app.recovery.error.is_empty(),
                );
                if resp.changed() {
                    app.recovery.error.clear();
                }
                if widgets::icon_button(
                    ui,
                    if app.recovery.show_pw { Icon::EyeOff } else { Icon::Eye },
                    "显示/隐藏",
                    true,
                )
                .activated
                {
                    app.recovery.show_pw = !app.recovery.show_pw;
                }
            });
            if !app.recovery.error.is_empty() {
                ui.add_space(10.0);
                widgets::notice(ui, NoticeKind::Danger, &app.recovery.error);
            }
            if !app.recovery.diagnostic_note.is_empty() {
                ui.add_space(10.0);
                widgets::notice(ui, NoticeKind::Success, &app.recovery.diagnostic_note);
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let can = app.recovery.selected.is_some() && !app.recovery.password.is_empty();
                if widgets::button(ui, "从所选备份恢复", BtnKind::Primary, can, 132.0).clicked() {
                    app.recovery.busy = true;
                    ctx.request_repaint();
                }
                if widgets::button(ui, "选择其他库文件", BtnKind::Secondary, true, 116.0).clicked()
                {
                    if let Some(p) = platform::pick_open_file(
                        "选择密码库",
                        "静匣密码库",
                        stillvault_core::VAULT_EXT,
                    ) {
                        app.vault_path = p.clone();
                        app.store = Some(stillvault_core::store::VaultStore::new(p.clone()));
                        app.throttle =
                            Some(stillvault_core::throttle::Throttle::for_vault(&p));
                        app.recovery.reason = "已选择其他库文件".into();
                        app.recovery.backups = app
                            .store
                            .as_ref()
                            .map(|s| s.backups())
                            .unwrap_or_default();
                        app.screen = Screen::Unlock;
                    }
                }
                if widgets::button(ui, "导出诊断信息", BtnKind::Ghost, true, 108.0).clicked() {
                    export_diagnostic(app);
                }
            });
            ui.add_space(12.0);
            widgets::notice(
                ui,
                NoticeKind::Neutral,
                "恢复前会把损坏的库另存为 .corrupt-时间戳 文件；恢复失败时当前库不会被修改。",
            );
        });
}

fn do_recovery(app: &mut App) {
    app.recovery.busy = false;
    let Some(index) = app.recovery.selected else {
        app.recovery.error = "请选择一份备份".into();
        return;
    };
    let Some(store) = app.store.as_ref() else {
        app.recovery.error = "库未初始化".into();
        return;
    };
    let store = stillvault_core::store::VaultStore::new(store.path().to_path_buf());
    let bytes = match store.read_backup(index) {
        Ok(b) => b,
        Err(e) => {
            app.recovery.error = format!("无法读取备份：{}", e);
            return;
        }
    };
    let password = std::mem::take(&mut app.recovery.password);
    let unlocked = match stillvault_core::format::unlock(&bytes, &password) {
        Ok(u) => u,
        Err(e) => {
            app.recovery.error = format!(
                "恢复失败：备份口令不正确或文件已损坏（{}）。当前库文件未被修改。",
                e
            );
            return;
        }
    };
    let lock = match store.try_lock() {
        Ok(l) => l,
        Err(e) => {
            app.recovery.error = format!("无法取得写入锁：{}", e);
            return;
        }
    };
    let _ = store.copy_corrupt_aside(platform::now_ms() / 1000);
    if let Err(e) = store.overwrite(&bytes) {
        app.recovery.error = format!("恢复失败：{}。当前库文件未被修改。", e);
        return;
    }
    app.open_session(unlocked, lock, store.path().to_path_buf());
    app.add_toast("恢复完成", ToastKind::Success);
}

fn export_diagnostic(app: &mut App) {
    let info = app
        .store
        .as_ref()
        .and_then(|s| s.read().ok())
        .and_then(|b| stillvault_core::format::inspect(&b).ok());
    let kdf_desc = info
        .map(|i| {
            format!(
                "Argon2id m={} KiB t={} p={} salt={} 字节",
                i.kdf.m_cost_kib,
                i.kdf.t_cost,
                i.kdf.p_cost,
                i.kdf.salt.len()
            )
        })
        .unwrap_or_else(|| "无法读取（文件损坏）".to_string());
    let text = platform::diagnostic_text(&platform::Diagnostic {
        version: stillvault_core::VERSION,
        time: platform::format_time(platform::now_ms() / 1000),
        error: &app.recovery.reason,
        vault_path: &app.vault_path,
        file_size: app.vault_file_size(),
        kdf_desc,
    });
    let default = dirs::document_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("StillVault")
        .join("stillvault-diagnostic.txt");
    let path = platform::pick_save_file("保存诊断信息", &default, "文本文件", "txt")
        .unwrap_or(default);
    match std::fs::write(&path, text) {
        Ok(()) => {
            app.recovery.diagnostic_note = format!(
                "诊断信息已保存到：{}（不含任何凭据或密文）",
                path.display()
            );
        }
        Err(e) => {
            app.recovery.error = format!("保存诊断信息失败：{}", e);
        }
    }
}

fn strength_bar(ui: &mut egui::Ui, score: u8) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
    let colors = [
        Color32::from_rgb(0xD3, 0xD8, 0xD6),
        DANGER_500,
        Color32::from_rgb(0xC8, 0x7A, 0x1E),
        Color32::from_rgb(0x7A, 0x8F, 0x1F),
        SUCCESS_700,
    ];
    for i in 0..4 {
        let w = (rect.width() - 12.0) / 4.0;
        let r = egui::Rect::from_min_size(
            egui::pos2(rect.left() + i as f32 * (w + 4.0), rect.top()),
            Vec2::new(w, 6.0),
        );
        let color = if (i as u8) < score {
            colors[(score.min(4)) as usize]
        } else {
            colors[0]
        };
        ui.painter().rect_filled(r, Rounding::same(3.0), color);
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(format!("强度：{}", strength_label(score)))
            .size(10.0)
            .color(TEXT_3),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mismatch_error_clears_after_confirm_fixed() {
        let mut err = MISMATCH_ERROR.to_string();
        refresh_confirm_error("StillVault-Demo-2026!", "StillVault-Demo-2026!", &mut err);
        assert!(err.is_empty(), "确认框改正确后错误提示必须消失");
    }

    #[test]
    fn mismatch_error_clears_when_confirm_emptied() {
        let mut err = MISMATCH_ERROR.to_string();
        refresh_confirm_error("StillVault-Demo-2026!", "", &mut err);
        assert!(err.is_empty());
    }

    #[test]
    fn mismatch_error_stays_while_still_different() {
        let mut err = MISMATCH_ERROR.to_string();
        refresh_confirm_error("StillVault-Demo-2026!", "StillVault-Demo-2026", &mut err);
        assert_eq!(err, MISMATCH_ERROR);
    }

    #[test]
    fn refresh_does_not_touch_unrelated_errors() {
        let mut err = "密码库名称必须为 1–64 个字符".to_string();
        refresh_confirm_error("a", "a", &mut err);
        assert_eq!(err, "密码库名称必须为 1–64 个字符");
    }
}
