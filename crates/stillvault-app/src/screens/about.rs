use eframe::egui::{
    self, Align, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};

use crate::app::{App, Screen};
use crate::icons::Icon;
use crate::platform;
use crate::theme::*;
use crate::widgets::{self, BtnKind, NoticeKind};

pub fn render(app: &mut App, ctx: &egui::Context) {
    if app.exe_sha.is_none() {
        app.exe_sha = platform::exe_sha256();
    }
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(28.0, 20.0)),
        )
        .show(ctx, |ui| {
            if widgets::page_header(ui, "关于与安全说明", true, "返回工作区") {
                app.screen = Screen::Workspace;
            }
            egui::ScrollArea::vertical()
                .id_salt("about_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(760.0, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui
                                    .allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                                ui.painter().rect_filled(r, Rounding::same(12.0), BRAND_600);
                                crate::icons::paint(
                                    ui.painter(),
                                    r.shrink(10.0),
                                    Icon::Vault,
                                    eframe::egui::Color32::WHITE,
                                );
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("静匣 StillVault").size(20.0).strong());
                                    ui.label(
                                        RichText::new(format!(
                                            "版本 {} · {} · V1.0",
                                            stillvault_core::VERSION,
                                            platform::build_target()
                                        ))
                                        .size(11.0)
                                        .color(TEXT_3),
                                    );
                                });
                            });
                            ui.add_space(16.0);

                            card(ui, "完全离线", |ui| {
                                widgets::notice(
                                    ui,
                                    NoticeKind::Success,
                                    "本程序运行期零网络请求：不联网、不检查更新、不上传遥测、不创建账号、不接入任何云服务。",
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(
                                        "依赖树中不含 HTTP 客户端；应用没有实现任何 socket 调用。你可以用 Windows 防火墙禁止本程序联网，或使用 netstat / 资源监视器观察：不会出现连接。",
                                    )
                                    .size(11.0)
                                    .color(TEXT_2),
                                );
                            });

                            card(ui, "加密实现", |ui| {
                                let kdf = app.unlocked.as_ref().map(|u| u.kdf.clone());
                                if let Some(kdf) = kdf {
                                    // 显示的是「当前库」实际参数：正式库默认 64 MiB / t=12，
                                    // --smoke 临时库用快速参数（8 MiB / t=1），这里显式标注避免混淆。
                                    let mut params = format!(
                                        "Argon2id（m={} MiB，t={}，p={}，盐 {} 字节）",
                                        kdf.m_cost_kib / 1024,
                                        kdf.t_cost,
                                        kdf.p_cost,
                                        kdf.salt.len()
                                    );
                                    if app.smoke {
                                        params.push_str("；冒烟临时库使用快速参数，正式库默认 64 MiB / t=12");
                                    }
                                    widgets::kv_row(ui, "密钥派生", &params);
                                }
                                widgets::kv_row(ui, "库载荷", "AES-256-GCM，随机 96-bit nonce，头部作为 AAD");
                                widgets::kv_row(ui, "数据密钥", "随机 256-bit DEK，由主密码派生的 KEK 包裹");
                                widgets::kv_row(ui, "密码条目", "每条账号独立加密，AAD 绑定账号 ID；仅查看/复制时解密");
                                widgets::kv_row(ui, "完整性", "SHA-256 容器校验 + AEAD 认证，双重检测篡改");
                                widgets::kv_row(ui, "落盘", "临时文件 → fsync → 回读校验 → 原子替换；明文永不落盘");
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(
                                        "主密码本身从不写入磁盘。修改主密码只重新包裹数据密钥，不会留下旧密码可解的副本。密码显示 10 秒后自动复原；复制密码后按设置倒计时清除剪贴板。",
                                    )
                                    .size(11.0)
                                    .color(TEXT_2),
                                );
                            });

                            card(ui, "数据位置", |ui| {
                                widgets::kv_row_copy(ui, "密码库", &app.vault_path.to_string_lossy());
                                widgets::kv_row(
                                    ui,
                                    "滚动备份",
                                    "库文件同目录下的 .bak1–.bak5（加密，固定 5 份）",
                                );
                                widgets::kv_row_copy(
                                    ui,
                                    "配置",
                                    &platform::config_dir().join("config.json").to_string_lossy(),
                                );
                                widgets::kv_row_copy(
                                    ui,
                                    "节流状态",
                                    &format!("{}.throttle", app.vault_path.display()),
                                );
                                ui.label(
                                    RichText::new("节流文件仅保存失败次数与等待截止时间，不含任何凭据。")
                                        .size(10.0)
                                        .color(TEXT_3),
                                );
                                widgets::kv_row(ui, "日志", "不写日志文件；运行错误仅在界面提示");
                            });

                            card(ui, "能防什么 / 不能防什么", |ui| {
                                ui.label(RichText::new("能防").size(12.0).strong().color(SUCCESS_700));
                                ui.label(
                                    RichText::new(
                                        "库文件被拷走、备份泄露、云盘同步、误发给他人、设备丢失后的离线暴力破解（受主密码强度限制）。",
                                    )
                                    .size(11.0)
                                    .color(TEXT_2),
                                );
                                ui.add_space(6.0);
                                ui.label(RichText::new("不能防").size(12.0).strong().color(DANGER_600));
                                ui.label(
                                    RichText::new(
                                        "已经在你登录会话中运行的恶意程序、键盘记录器、屏幕截图、内存抓取、调试器注入，以及系统级后门。若设备已被入侵，任何本机密码管理器都无法保证安全。",
                                    )
                                    .size(11.0)
                                    .color(TEXT_2),
                                );
                                ui.add_space(6.0);
                                widgets::notice(
                                    ui,
                                    NoticeKind::Warn,
                                    "忘记主密码无法找回。请把主密码与库文件分开备份；不要把两者放在同一个云盘目录。",
                                );
                            });

                            card(ui, "构建与可验证信息", |ui| {
                                widgets::kv_row_copy(ui, "程序版本", stillvault_core::VERSION);
                                widgets::kv_row_copy(ui, "构建目标", &platform::build_target());
                                widgets::kv_row_copy(
                                    ui,
                                    "程序 SHA-256",
                                    &app.exe_sha
                                        .map(|h| platform::hex_lower(&h))
                                        .unwrap_or_else(|| "无法读取".into()),
                                );
                                widgets::kv_row_copy(
                                    ui,
                                    "库文件 SHA-256",
                                    &app.vault_sha
                                        .map(|h| platform::hex_lower(&h))
                                        .unwrap_or_else(|| "尚未保存".into()),
                                );
                                widgets::kv_row(
                                    ui,
                                    "库文件大小",
                                    &platform::format_bytes(app.vault_file_size()),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(
                                        "程序不包含自动更新入口。升级方式：退出静匣 → 用新版本替换程序文件 → 重新打开；库文件与备份无需迁移。",
                                    )
                                    .size(11.0)
                                    .color(TEXT_2),
                                );
                            });

                            card(ui, "许可证", |ui| {
                                ui.label(
                                    RichText::new("MIT License")
                                        .size(13.0)
                                        .strong()
                                        .color(TEXT_1),
                                );
                                ui.label(
                                    RichText::new(
                                        "Copyright (c) 2026 DlaoAyu。可自由使用、修改与再分发，需保留版权与许可声明。完整文本见仓库根目录 LICENSE。",
                                    )
                                    .size(11.0)
                                    .color(TEXT_2),
                                );
                            });

                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if widgets::button(ui, "返回工作区", BtnKind::Secondary, true, 104.0)
                                    .clicked()
                                {
                                    app.screen = Screen::Workspace;
                                }
                                ui.label(
                                    RichText::new("静匣不会收集任何使用数据")
                                        .size(10.0)
                                        .color(TEXT_4),
                                );
                            });
                            ui.add_space(20.0);
                        },
                    );
                });
        });
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(RichText::new(title).size(14.0).strong());
    ui.add_space(6.0);
    egui::Frame::none()
        .fill(SURFACE_1)
        .stroke(Stroke::new(1.0, BORDER_1))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(14.0);
}
