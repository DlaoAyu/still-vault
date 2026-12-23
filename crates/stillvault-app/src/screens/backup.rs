use eframe::egui::{
    self, Align, Color32, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};
use stillvault_core::backup;
use stillvault_core::crypto::KdfParams;

use crate::app::{
    wipe, App, BackupTab, Dialog, PasswordMode, RestoreMode, Screen, ToastKind,
};
use crate::icons::Icon;
use crate::platform;
use crate::theme::*;
use crate::widgets::{self, BtnKind, NoticeKind};

pub fn render(app: &mut App, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(28.0, 20.0)),
        )
        .show(ctx, |ui| {
            if widgets::page_header(ui, "备份与恢复", true, "返回工作区") {
                app.screen = Screen::Workspace;
            }
            ui.add_space(2.0);
            ui.label(
                RichText::new("导出加密备份，或从备份恢复。所有备份文件同样是 AES-256-GCM 加密，静匣无法替你找回备份口令。")
                    .size(11.0)
                    .color(TEXT_3),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (BackupTab::Export, "导出加密备份"),
                    (BackupTab::Restore, "从备份恢复"),
                ] {
                    let selected = app.backup.tab == tab;
                    let b = egui::Button::new(
                        RichText::new(label)
                            .size(12.0)
                            .color(if selected { Color32::WHITE } else { TEXT_2 }),
                    )
                    .fill(if selected { BRAND_600 } else { SURFACE_1 })
                    .stroke(Stroke::new(1.0, if selected { BRAND_600 } else { BORDER_2 }))
                    .rounding(Rounding::same(4.0))
                    .min_size(Vec2::new(0.0, 30.0));
                    if ui.add(b).clicked() {
                        app.backup.tab = tab;
                        app.backup.export_error.clear();
                        app.backup.restore_error.clear();
                    }
                }
            });
            ui.add_space(14.0);
            match app.backup.tab {
                BackupTab::Export => render_export(app, ui),
                BackupTab::Restore => render_restore(app, ui),
            }
        });
}

fn render_export(app: &mut App, ui: &mut egui::Ui) {
    ui.allocate_ui_with_layout(Vec2::new(680.0, 0.0), Layout::top_down(Align::Min), |ui| {
        widgets::field_label(ui, "备份文件位置", true, ".svbak 文件，可放在本机任意目录");
        ui.horizontal(|ui| {
            let resp = ui.add_sized(
                Vec2::new((ui.available_width() - 84.0).max(120.0), 32.0),
                egui::TextEdit::singleline(&mut app.backup.export_path)
                    .margin(Vec2::new(10.0, 7.0)),
            );
            if resp.changed() {
                app.backup.export_error.clear();
            }
            if widgets::button(ui, "浏览…", BtnKind::Secondary, true, 76.0).clicked() {
                if let Some(p) = platform::pick_save_file(
                    "导出加密备份",
                    &platform::default_backup_path(),
                    "静匣加密备份",
                    stillvault_core::BACKUP_EXT,
                ) {
                    app.backup.export_path = p.to_string_lossy().to_string();
                }
            }
        });
        ui.add_space(14.0);
        widgets::field_label(ui, "备份口令", true, "");
        ui.horizontal(|ui| {
            if ui
                .selectable_label(
                    app.backup.export_mode == PasswordMode::CurrentMaster,
                    RichText::new("使用当前主密码").size(12.0),
                )
                .clicked()
            {
                app.backup.export_mode = PasswordMode::CurrentMaster;
                app.backup.export_error.clear();
            }
            if ui
                .selectable_label(
                    app.backup.export_mode == PasswordMode::Custom,
                    RichText::new("单独设置备份口令").size(12.0),
                )
                .clicked()
            {
                app.backup.export_mode = PasswordMode::Custom;
                app.backup.export_error.clear();
            }
        });
        ui.add_space(6.0);
        let label = if app.backup.export_mode == PasswordMode::CurrentMaster {
            "再次输入当前主密码（用于确认身份）"
        } else {
            "备份口令（至少 12 个字符，需独立保管）"
        };
        ui.horizontal(|ui| {
            widgets::text_input(
                ui,
                &mut app.backup.export_pw,
                label,
                !app.backup.export_show,
                !app.backup.export_error.is_empty(),
            );
            if widgets::icon_button(
                ui,
                if app.backup.export_show {
                    Icon::EyeOff
                } else {
                    Icon::Eye
                },
                "显示/隐藏",
                true,
            )
            .activated
            {
                app.backup.export_show = !app.backup.export_show;
            }
        });
        if app.backup.export_mode == PasswordMode::Custom {
            ui.add_space(10.0);
            widgets::field_label(ui, "确认备份口令", true, "");
            widgets::text_input(
                ui,
                &mut app.backup.export_pw2,
                "再次输入备份口令",
                !app.backup.export_show,
                false,
            );
        }
        ui.add_space(10.0);
        widgets::notice(
            ui,
            NoticeKind::Warn,
            if app.backup.export_mode == PasswordMode::CurrentMaster {
                "该备份会使用当前主密码加密。日后修改主密码后，恢复此备份仍需当时的主密码。"
            } else {
                "单独口令不会保存在任何地方。忘记备份口令将无法恢复该备份，静匣也无法协助找回。"
            },
        );
        if !app.backup.export_error.is_empty() {
            ui.add_space(10.0);
            widgets::notice(ui, NoticeKind::Danger, &app.backup.export_error);
        }
        ui.add_space(14.0);
        if widgets::button(ui, "导出加密备份", BtnKind::Primary, true, 132.0).clicked() {
            do_export(app);
        }
        if let Some(result) = &app.backup.export_result {
            ui.add_space(18.0);
            egui::Frame::none()
                .fill(SUCCESS_050)
                .stroke(Stroke::new(1.0, SUCCESS_BORDER))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::symmetric(16.0, 14.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        crate::icons::icon(ui, Icon::CheckCircle, 18.0, SUCCESS_700);
                        ui.label(RichText::new("备份已导出并校验").size(13.0).strong().color(SUCCESS_700));
                    });
                    ui.add_space(6.0);
                    widgets::kv_row(ui, "位置", &result.path.to_string_lossy());
                    widgets::kv_row(ui, "大小", &platform::format_bytes(result.size));
                    widgets::kv_row(ui, "SHA-256", &platform::hex_lower(&result.sha256));
                    ui.add_space(8.0);
                    if widgets::button(ui, "打开所在文件夹", BtnKind::Secondary, true, 116.0)
                        .clicked()
                    {
                        if let Some(parent) = result.path.parent() {
                            platform::open_in_file_manager(parent);
                        }
                    }
                });
        }
    });
}

fn do_export(app: &mut App) {
    app.backup.export_error.clear();
    app.backup.export_result = None;
    let path = std::path::PathBuf::from(app.backup.export_path.trim());
    if app.backup.export_path.trim().is_empty() {
        app.backup.export_error = "请选择备份文件位置".into();
        return;
    }
    if path == app.vault_path {
        app.backup.export_error = "备份文件不能与当前库文件相同，请更换位置。".into();
        return;
    }
    let passphrase = app.backup.export_pw.clone();
    if app.backup.export_mode == PasswordMode::Custom {
        if let Some(e) = stillvault_core::generator::master_password_error(&passphrase) {
            app.backup.export_error = format!("备份口令不符合要求：{}", e);
            return;
        }
        if passphrase != app.backup.export_pw2 {
            app.backup.export_error = "两次输入的备份口令不一致".into();
            return;
        }
    } else {
        if passphrase.is_empty() {
            app.backup.export_error = "请输入当前主密码以确认身份".into();
            return;
        }
        let bytes = match app.store.as_ref().map(|s| s.read()) {
            Some(Ok(b)) => b,
            _ => {
                app.backup.export_error = "无法读取当前库文件".into();
                return;
            }
        };
        if stillvault_core::format::unlock(&bytes, &passphrase).is_err() {
            app.backup.export_error = "当前主密码错误，未导出任何备份。".into();
            return;
        }
    }
    if !app.save_vault("导出备份前保存") {
        app.backup.export_error = "导出前保存失败，已取消导出。".into();
        return;
    }
    let Some(u) = app.unlocked.as_ref() else {
        app.backup.export_error = "库未解锁".into();
        return;
    };
    let kdf = match KdfParams::default_random() {
        Ok(k) => k,
        Err(e) => {
            app.backup.export_error = e.to_string();
            return;
        }
    };
    match backup::export(u, &path, &passphrase, kdf) {
        Ok(info) => {
            app.backup.export_result = Some(info);
            app.add_toast("加密备份已导出", ToastKind::Success);
            wipe(&mut app.backup.export_pw);
            wipe(&mut app.backup.export_pw2);
        }
        Err(e) => {
            app.backup.export_error = format!("导出失败：{}", e);
        }
    }
}

fn render_restore(app: &mut App, ui: &mut egui::Ui) {
    ui.allocate_ui_with_layout(Vec2::new(680.0, 0.0), Layout::top_down(Align::Min), |ui| {
        widgets::field_label(ui, "备份文件", true, "支持 .svbak 导出备份与 .bak1–.bak5 滚动备份");
        ui.horizontal(|ui| {
            let resp = ui.add_sized(
                Vec2::new((ui.available_width() - 84.0).max(120.0), 32.0),
                egui::TextEdit::singleline(&mut app.backup.restore_path)
                    .hint_text("选择或输入备份文件路径")
                    .margin(Vec2::new(10.0, 7.0)),
            );
            if resp.changed() {
                app.backup.preview_error.clear();
                app.backup.preview = None;
            }
            if widgets::button(ui, "浏览…", BtnKind::Secondary, true, 76.0).clicked() {
                if let Some(p) = platform::pick_open_file(
                    "选择备份文件",
                    "静匣备份",
                    stillvault_core::BACKUP_EXT,
                ) {
                    app.backup.restore_path = p.to_string_lossy().to_string();
                    app.backup.preview = None;
                }
            }
        });
        ui.add_space(12.0);
        widgets::field_label(ui, "备份口令", true, "");
        ui.horizontal(|ui| {
            widgets::text_input(
                ui,
                &mut app.backup.restore_pw,
                "输入该备份的口令",
                !app.backup.restore_show,
                !app.backup.preview_error.is_empty(),
            );
            if widgets::icon_button(
                ui,
                if app.backup.restore_show {
                    Icon::EyeOff
                } else {
                    Icon::Eye
                },
                "显示/隐藏",
                true,
            )
            .activated
            {
                app.backup.restore_show = !app.backup.restore_show;
            }
        });
        ui.add_space(10.0);
        if widgets::button(ui, "读取备份预览", BtnKind::Secondary, true, 116.0).clicked() {
            load_preview(app);
        }
        if !app.backup.preview_error.is_empty() {
            ui.add_space(10.0);
            widgets::notice(ui, NoticeKind::Danger, &app.backup.preview_error);
        }
        if let Some(preview) = &app.backup.preview {
            ui.add_space(14.0);
            egui::Frame::none()
                .fill(SURFACE_2)
                .stroke(Stroke::new(1.0, BORDER_1))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::symmetric(16.0, 14.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        crate::icons::icon(ui, Icon::FileLock, 18.0, BRAND_600);
                        ui.label(
                            RichText::new(format!("备份：{}", preview.preview.vault_name))
                                .size(13.0)
                                .strong(),
                        );
                    });
                    ui.add_space(6.0);
                    widgets::kv_row(
                        ui,
                        "条目",
                        &format!(
                            "{} 个系统 · {} 个环境 · {} 个账号",
                            preview.preview.counts.systems,
                            preview.preview.counts.environments,
                            preview.preview.counts.accounts
                        ),
                    );
                    widgets::kv_row(
                        ui,
                        "备份时间",
                        &platform::format_time(preview.preview.updated_at),
                    );
                    widgets::kv_row(
                        ui,
                        "文件大小",
                        &platform::format_bytes(preview.preview.file_size),
                    );
                    widgets::kv_row(
                        ui,
                        "KDF",
                        &format!(
                            "Argon2id · m={} MiB · t={}",
                            preview.preview.kdf.m_cost_kib / 1024,
                            preview.preview.kdf.t_cost
                        ),
                    );
                });
            ui.add_space(12.0);
            widgets::field_label(ui, "恢复方式", true, "");
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut app.backup.mode,
                    RestoreMode::Merge,
                    RichText::new("合并恢复（保留现有条目）").size(12.0),
                );
                ui.selectable_value(
                    &mut app.backup.mode,
                    RestoreMode::Overwrite,
                    RichText::new("覆盖恢复（用备份替换当前库）").size(12.0),
                );
            });
            ui.add_space(6.0);
            widgets::notice(
                ui,
                NoticeKind::Neutral,
                match app.backup.mode {
                    RestoreMode::Merge => {
                        "按「系统名称 + 环境名称 + 用户名」判重，冲突时保留现有条目，只补充缺失项。恢复前自动生成滚动备份。"
                    }
                    RestoreMode::Overwrite => {
                        "备份中的整个库（含设置）会替换当前库，当前较新的修改将丢失；恢复前自动生成滚动备份。"
                    }
                },
            );
            if !app.backup.restore_error.is_empty() {
                ui.add_space(10.0);
                widgets::notice(ui, NoticeKind::Danger, &app.backup.restore_error);
            }
            if let Some(msg) = &app.backup.restored {
                ui.add_space(10.0);
                widgets::notice(ui, NoticeKind::Success, msg);
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let label = match app.backup.mode {
                    RestoreMode::Merge => "执行合并恢复",
                    RestoreMode::Overwrite => "覆盖恢复…",
                };
                let primary = if app.backup.mode == RestoreMode::Overwrite {
                    BtnKind::Danger
                } else {
                    BtnKind::Primary
                };
                if widgets::button(ui, label, primary, true, 124.0).clicked() {
                    match app.backup.mode {
                        RestoreMode::Merge => restore_now(app, RestoreMode::Merge),
                        RestoreMode::Overwrite => {
                            app.dialog = Some(Dialog::OverwriteRestore);
                        }
                    }
                }
                if widgets::button(ui, "清除预览", BtnKind::Ghost, true, 80.0).clicked() {
                    app.backup.preview = None;
                    app.backup.restored = None;
                }
            });
        }
    });
}

fn load_preview(app: &mut App) {
    app.backup.preview_error.clear();
    app.backup.restored = None;
    let path = std::path::PathBuf::from(app.backup.restore_path.trim());
    if app.backup.restore_path.trim().is_empty() {
        app.backup.preview_error = "请选择备份文件".into();
        return;
    }
    if app.backup.restore_pw.is_empty() {
        app.backup.preview_error = "请输入备份口令".into();
        return;
    }
    match backup::open(&path, &app.backup.restore_pw) {
        Ok(opened) => {
            app.backup.preview = Some(opened);
            wipe(&mut app.backup.restore_pw);
        }
        Err(e) => {
            app.backup.preview_error = format!("无法读取备份：{}", e);
        }
    }
}

pub fn restore_now(app: &mut App, mode: RestoreMode) {
    app.backup.restore_error.clear();
    app.backup.restored = None;
    let Some(opened) = app.backup.preview.take() else {
        app.backup.restore_error = "请先读取备份预览".into();
        return;
    };
    let now = stillvault_core::model::now_unix();
    let result = {
        let Some(u) = app.unlocked.as_mut() else {
            app.backup.restore_error = "库未解锁".into();
            return;
        };
        match mode {
            RestoreMode::Merge => backup::merge(opened, u, now)
                .map(|s| {
                    format!(
                        "合并完成：新增 {} 个系统、{} 个环境、{} 个账号；跳过 {} 个重复账号。",
                        s.systems_added,
                        s.environments_added,
                        s.accounts_added,
                        s.accounts_skipped
                    )
                })
                .map_err(|e| e.to_string()),
            RestoreMode::Overwrite => backup::adopt(opened, u, now)
                .map(|_| "覆盖恢复完成，当前库已替换为备份内容。".to_string())
                .map_err(|e| e.to_string()),
        }
    };
    match result {
        Ok(msg) => {
            if app.save_vault("恢复备份前备份") {
                app.backup.restored = Some(msg.clone());
                app.add_toast(msg, ToastKind::Success);
                app.select_defaults();
                app.ensure_selection_valid();
                app.backup.preview = None;
            } else {
                app.backup.restore_error =
                    "备份已应用到内存，但写入库文件失败。请立即重试或保持窗口开启并导出备份。"
                        .into();
            }
        }
        Err(e) => {
            app.backup.restore_error = format!("恢复失败：{}. 当前库未被修改。", e);
        }
    }
}
