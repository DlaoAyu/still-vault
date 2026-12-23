use eframe::egui::{
    self, Align, Color32, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};
use stillvault_core::model::MAX_VAULT_NAME;

use crate::app::{App, Dialog, Screen, SettingsTab, ToastKind};
use crate::platform;
use crate::theme::*;
use crate::widgets::{self, BtnKind, NoticeKind};

pub fn render(app: &mut App, ctx: &egui::Context) {
    if app.settings_name.is_empty() {
        app.settings_name = app.vault().map(|v| v.name.clone()).unwrap_or_default();
    }
    egui::SidePanel::left("settings_nav")
        .exact_width(200.0)
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(SURFACE_2)
                .stroke(Stroke::new(1.0, BORDER_1))
                .inner_margin(Margin::symmetric(10.0, 14.0)),
        )
        .show(ctx, |ui| {
            if widgets::icon_button(ui, crate::icons::Icon::ArrowLeft, "返回工作区", true).activated {
                app.screen = Screen::Workspace;
            }
            ui.add_space(4.0);
            ui.label(RichText::new("设置").size(16.0).strong());
            ui.add_space(10.0);
            for (tab, label) in [
                (SettingsTab::Lock, "安全与锁定"),
                (SettingsTab::Backup, "备份"),
                (SettingsTab::Appearance, "外观"),
                (SettingsTab::Vault, "库信息"),
            ] {
                let selected = app.settings_tab == tab;
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 32.0),
                    egui::Sense::click(),
                );
                if selected {
                    ui.painter()
                        .rect_filled(rect, Rounding::same(4.0), BRAND_050);
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, Rounding::same(4.0), SURFACE_3);
                }
                ui.painter().text(
                    egui::pos2(rect.left() + 10.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(12.0),
                    if selected { BRAND_700 } else { TEXT_2 },
                );
                if resp.clicked() {
                    app.settings_tab = tab;
                    if tab == SettingsTab::Vault {
                        app.settings_name =
                            app.vault().map(|v| v.name.clone()).unwrap_or_default();
                    }
                }
            }
        });

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(28.0, 22.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("settings_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| match app.settings_tab {
                    SettingsTab::Lock => render_lock_settings(app, ui),
                    SettingsTab::Backup => render_backup_settings(app, ui),
                    SettingsTab::Appearance => render_appearance(app, ui),
                    SettingsTab::Vault => render_vault_info(app, ui),
                });
        });
}

fn section_title(ui: &mut egui::Ui, title: &str, desc: &str) {
    ui.label(RichText::new(title).size(15.0).strong());
    if !desc.is_empty() {
        ui.label(RichText::new(desc).size(11.0).color(TEXT_3));
    }
    ui.add_space(10.0);
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(SURFACE_1)
        .stroke(Stroke::new(1.0, BORDER_1))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(12.0);
}

fn render_lock_settings(app: &mut App, ui: &mut egui::Ui) {
    section_title(
        ui,
        "安全与锁定",
        "锁定后必须重新输入主密码；所有已显示密码立即隐藏，剪贴板立即清空。",
    );

    let mut auto_lock = app.auto_lock_minutes();
    let mut clipboard = app.clipboard_seconds();
    let mut lock_minimize = app
        .vault()
        .map(|v| v.settings.lock_on_minimize)
        .unwrap_or(false);
    let mut session_lock = app.cfg.lock_on_session_lock;
    let mut save = false;

    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("空闲自动锁定").size(13.0).strong());
                ui.label(
                    RichText::new("超过设定时间没有键鼠操作后自动锁定；默认 5 分钟。")
                        .size(11.0)
                        .color(TEXT_3),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::ComboBox::from_id_salt("auto_lock")
                    .selected_text(format!("{} 分钟", auto_lock))
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        for m in [1u32, 5, 10, 15, 30, 60, 240] {
                            if ui
                                .selectable_label(auto_lock == m, format!("{} 分钟", m))
                                .clicked()
                                && auto_lock != m
                            {
                                auto_lock = m;
                                save = true;
                            }
                        }
                    });
            });
        });
        ui.add_space(8.0);
        widgets::hsep(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("剪贴板自动清除").size(13.0).strong());
                ui.label(
                    RichText::new("复制密码/用户名后倒计时清除；仅在剪贴板内容未被替换时清除。")
                        .size(11.0)
                        .color(TEXT_3),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if clipboard == 0 {
                    "不自动清除".to_string()
                } else {
                    format!("{} 秒", clipboard)
                };
                egui::ComboBox::from_id_salt("clip_secs")
                    .selected_text(label)
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        for s in [10u32, 20, 30, 60, 0] {
                            let txt = if s == 0 {
                                "不自动清除…".to_string()
                            } else {
                                format!("{} 秒", s)
                            };
                            if ui.selectable_label(clipboard == s, txt).clicked() && clipboard != s {
                                clipboard = s;
                                if s == 0 {
                                    app.dialog = Some(Dialog::ClipboardRisk { seconds: 0 });
                                } else {
                                    save = true;
                                }
                            }
                        }
                    });
            });
        });
        ui.add_space(8.0);
        widgets::hsep(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("最小化时锁定").size(13.0).strong());
                ui.label(
                    RichText::new("窗口最小化时立即锁定（默认关闭，可自行开启）。")
                        .size(11.0)
                        .color(TEXT_3),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut checked = lock_minimize;
                if ui.checkbox(&mut checked, "").changed() {
                    lock_minimize = checked;
                    save = true;
                }
            });
        });
        ui.add_space(8.0);
        widgets::hsep(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("锁屏 / 休眠时自动锁定").size(13.0).strong());
                ui.label(
                    RichText::new(
                        "Windows 锁屏、休眠或注销后立即锁定（默认开启）。关闭后系统事件不再触发锁定；空闲自动锁定仍独立生效。",
                    )
                    .size(11.0)
                    .color(TEXT_3),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut checked = session_lock;
                if ui.checkbox(&mut checked, "").changed() {
                    session_lock = checked;
                }
            });
        });
    });

    if session_lock != app.cfg.lock_on_session_lock {
        // 1.0.4：该开关是应用级设置，走 AppConfig 的原子持久化路径（tmp + rename）。
        app.cfg.lock_on_session_lock = session_lock;
        app.cfg.save();
        app.add_toast(
            if session_lock {
                "已开启：锁屏/休眠时自动锁定"
            } else {
                "已关闭：锁屏/休眠时不再自动锁定（空闲锁定仍生效）"
            },
            ToastKind::Success,
        );
    }

    ui.horizontal(|ui| {
        if widgets::button(ui, "立即锁定", BtnKind::Secondary, true, 96.0).clicked() {
            app.lock_now(crate::app::LockReason::Manual);
        }
        ui.label(
            RichText::new("快捷键 Ctrl+L")
                .size(10.0)
                .color(TEXT_4),
        );
    });

    if save {
        // R-01：副本上修改并落盘成功后才提交内存。
        if app.commit_update("修改安全设置", |u| {
            u.vault.settings.auto_lock_minutes = auto_lock;
            u.vault.settings.clipboard_seconds = clipboard;
            u.vault.settings.lock_on_minimize = lock_minimize;
            Ok(())
        }) {
            app.add_toast("设置已保存", ToastKind::Success);
        }
    }

    ui.add_space(22.0);
    render_window_settings(app, ui);
}

/// 1.0.4：窗口最小化/关闭行为。
fn render_window_settings(app: &mut App, ui: &mut egui::Ui) {
    section_title(
        ui,
        "窗口与托盘",
        "最小化后仍保留在任务栏。关闭按钮的行为可以自行选择，设置立即生效并写入 config.json。",
    );
    let mut behavior = app.cfg.close_behavior;
    let tray_available = app.tray.is_some();
    card(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("关闭按钮行为").size(13.0).strong());
                ui.label(
                    RichText::new(
                        "「最小化到系统托盘」会把窗口隐藏到任务栏右下角的托盘区，程序继续在后台运行。",
                    )
                    .size(11.0)
                    .color(TEXT_3),
                );
            });
        });
        ui.add_space(8.0);
        for (value, label, desc) in [
            (
                crate::config::CloseBehavior::Quit,
                "直接退出",
                "点击关闭立即退出程序（默认，与 1.0.3 一致）。",
            ),
            (
                crate::config::CloseBehavior::MinimizeToTray,
                "最小化到系统托盘",
                "点击关闭隐藏窗口；托盘菜单可显示主窗口或退出静匣。",
            ),
        ] {
            ui.horizontal(|ui| {
                ui.radio_value(&mut behavior, value, "");
                ui.vertical(|ui| {
                    ui.label(RichText::new(label).size(12.0).strong().color(TEXT_1));
                    ui.label(RichText::new(desc).size(11.0).color(TEXT_3));
                });
            });
            ui.add_space(6.0);
        }
        if !tray_available {
            widgets::notice(
                ui,
                NoticeKind::Neutral,
                "当前构建没有系统托盘（仅在 Windows 上提供）。若选择「最小化到系统托盘」，关闭时会退化为直接退出，不会留下无法找回的后台进程。",
            );
        }
    });

    if behavior != app.cfg.close_behavior {
        app.cfg.close_behavior = behavior;
        app.cfg.save();
        if behavior == crate::config::CloseBehavior::MinimizeToTray && !tray_available {
            // 偏好照常保存（换到 Windows 后立即生效），但在无托盘的构建上如实提示会退化为退出。
            app.add_toast(
                "已保存偏好：当前构建没有系统托盘，关闭时仍会直接退出",
                ToastKind::Info,
            );
        } else {
            app.add_toast(
                format!("关闭按钮行为已设为：{}", behavior.label()),
                ToastKind::Success,
            );
        }
    }

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if widgets::button(ui, "隐藏到托盘试试", BtnKind::Secondary, tray_available, 132.0)
            .clicked()
        {
            if app.tray.is_some() {
                app.cfg.close_behavior = crate::config::CloseBehavior::MinimizeToTray;
                app.cfg.save();
                app.add_toast("已隐藏到托盘，双击托盘图标可重新打开", ToastKind::Info);
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        ui.label(RichText::new("托盘菜单：显示主窗口 / 退出静匣").size(10.0).color(TEXT_4));
    });
}

fn render_backup_settings(app: &mut App, ui: &mut egui::Ui) {
    section_title(
        ui,
        "备份策略",
        "每次保存前自动生成滚动备份；只保留最近 5 份，备份与本库使用相同的加密强度。",
    );
    card(ui, |ui| {
        widgets::kv_row(ui, "滚动备份", "开启，固定保留最近 5 份");
        widgets::kv_row(ui, "备份位置", &format!("{} 同目录", app.vault_path.display()));
        widgets::kv_row(ui, "加密导出", "备份与恢复页可导出独立口令的 .svbak");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if widgets::button(ui, "立即保存并创建备份", BtnKind::Secondary, true, 148.0)
                .clicked()
            {
                if app.save_vault("手动创建快照备份") {
                    app.add_toast("已保存并创建滚动备份", ToastKind::Success);
                }
            }
            if widgets::button(ui, "打开备份与恢复", BtnKind::Primary, true, 128.0).clicked() {
                app.screen = Screen::Backup;
                app.backup.tab = crate::app::BackupTab::Export;
            }
        });
    });

    section_title(ui, "最近备份", "按时间倒序展示本库目录中的 .bak1–.bak5。");
    let backups = app
        .store
        .as_ref()
        .map(|s| s.backups())
        .unwrap_or_default();
    if backups.is_empty() {
        widgets::notice(ui, NoticeKind::Neutral, "还没有备份。首次保存后会生成第一份滚动备份。");
        return;
    }
    card(ui, |ui| {
        for b in &backups {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("bak{}", b.index)).size(11.0).monospace().color(TEXT_3));
                ui.label(
                    RichText::new(platform::format_time(b.modified.unwrap_or(0)))
                        .size(12.0),
                );
                ui.label(
                    RichText::new(platform::format_bytes(b.size))
                        .size(11.0)
                        .color(TEXT_3),
                );
                if !b.reason.is_empty() {
                    ui.label(RichText::new(&b.reason).size(10.0).color(TEXT_4));
                }
            });
        }
        ui.add_space(8.0);
        if widgets::button(ui, "从滚动备份恢复…", BtnKind::QuietDanger, true, 128.0).clicked() {
            app.screen = Screen::Backup;
            app.backup.tab = crate::app::BackupTab::Restore;
            app.add_toast(
                "请在「备份与恢复」中选择要恢复的备份文件（.bak*）",
                ToastKind::Info,
            );
        }
    });
}

fn render_appearance(app: &mut App, ui: &mut egui::Ui) {
    section_title(ui, "外观", "V1.0 固定浅色主题，避免暗色主题下对比度不足带来的可读性问题。");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("主题").size(13.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("浅色（固定）").size(12.0).color(TEXT_2));
            });
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("暗色主题属于 V1.1 计划，本版本不提供入口，也不会自动跟随系统切换。")
                .size(11.0)
                .color(TEXT_3),
        );
    });
    card(ui, |ui| {
        widgets::kv_row(ui, "界面缩放", "跟随 Windows 显示缩放（100%–200%）");
        widgets::kv_row(ui, "字体", "系统 Microsoft YaHei / Noto Sans CJK");
        widgets::kv_row(ui, "动效", "无额外动画，减少干扰");
    });
    let _ = app;
}

fn render_vault_info(app: &mut App, ui: &mut egui::Ui) {
    let (path, size, counts, created, updated, kdf) = {
        let Some(u) = app.unlocked.as_ref() else {
            return;
        };
        (
            app.vault_path.clone(),
            app.store.as_ref().map(|s| s.file_size()).unwrap_or(0),
            u.vault.counts(),
            u.vault.created_at,
            u.vault.updated_at,
            u.kdf.clone(),
        )
    };
    section_title(ui, "库信息", "这些信息只在本机展示，不会上传或同步。");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("密码库名称").size(12.0).color(TEXT_3));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::small_button(ui, "保存名称", BtnKind::Secondary, true).clicked() {
                    let name = app.settings_name.trim().to_string();
                    if name.is_empty() || name.chars().count() > MAX_VAULT_NAME {
                        app.add_toast("名称必须为 1–64 个字符", ToastKind::Danger);
                    } else if app.commit_update("重命名密码库", |u| {
                        u.vault.name = name;
                        Ok(())
                    }) {
                        app.add_toast("名称已保存", ToastKind::Success);
                    }
                }
                ui.add_sized(
                    Vec2::new(260.0, 30.0),
                    egui::TextEdit::singleline(&mut app.settings_name),
                );
            });
        });
        ui.add_space(8.0);
        widgets::kv_row_copy(ui, "库文件", &path.to_string_lossy());
        widgets::kv_row(ui, "文件大小", &platform::format_bytes(size));
        widgets::kv_row(
            ui,
            "条目数量",
            &format!(
                "{} 个系统 · {} 个环境 · {} 个账号",
                counts.systems, counts.environments, counts.accounts
            ),
        );
        widgets::kv_row(ui, "创建时间", &platform::format_time(created));
        widgets::kv_row(ui, "最后保存", &platform::format_time(updated));
        widgets::kv_row(
            ui,
            "密钥派生",
            &format!(
                "Argon2id · m={} MiB · t={} · p={}",
                kdf.m_cost_kib / 1024,
                kdf.t_cost,
                kdf.p_cost
            ),
        );
        widgets::kv_row(ui, "载荷加密", "AES-256-GCM · 每条目独立 nonce");
        if let Some(sha) = app.vault_sha {
            widgets::kv_row_copy(ui, "文件指纹", &platform::hex_lower(&sha));
        }
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if widgets::button(ui, "修改主密码", BtnKind::Secondary, true, 108.0).clicked() {
                app.screen = Screen::ChangePassword;
                wipe_state(app);
            }
            if widgets::button(ui, "打开库文件夹", BtnKind::Ghost, true, 108.0).clicked() {
                if let Some(parent) = app.vault_path.parent() {
                    platform::open_in_file_manager(parent);
                }
            }
            if widgets::button(ui, "备份与恢复", BtnKind::Ghost, true, 96.0).clicked() {
                app.screen = Screen::Backup;
            }
            if widgets::button(ui, "关于与安全", BtnKind::Ghost, true, 96.0).clicked() {
                app.screen = Screen::About;
            }
        });
    });

    card(ui, |ui| {
        ui.horizontal(|ui| {
            crate::icons::icon(ui, crate::icons::Icon::Shield, 18.0, BRAND_600);
            ui.label(RichText::new("安全边界").size(13.0).strong());
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "静匣保护的是「库文件离开本机」的场景：磁盘被拷走、备份泄露、云盘同步。它不能防御已在你登录会话中运行的恶意程序、键盘记录器、屏幕截图或内存读取。",
            )
            .size(11.0)
            .color(TEXT_2),
        );
    });
}

fn wipe_state(app: &mut App) {
    crate::app::wipe(&mut app.change_pw.old);
    crate::app::wipe(&mut app.change_pw.new);
    crate::app::wipe(&mut app.change_pw.confirm);
    app.change_pw.error.clear();
}
