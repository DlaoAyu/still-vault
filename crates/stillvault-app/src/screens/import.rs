use eframe::egui::{
    self, Align, Color32, Grid, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};
use stillvault_core::import::{
    apply, auto_map, plan, ColumnMapping, CsvDocument, DuplicatePolicy, ImportOptions,
    ImportPlan, ImportResult, ImportTarget, PREVIEW_ROWS,
};

use crate::app::{App, Dialog, Screen, TargetMode, ToastKind};
use crate::icons::Icon;
use crate::platform;
use crate::theme::*;
use crate::widgets::{self, BtnKind, NoticeKind};

pub fn render(app: &mut App, ctx: &egui::Context) {
    if app.import.step == 5 && app.import.busy {
        do_import(app);
        return;
    }
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .inner_margin(Margin::symmetric(28.0, 20.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if widgets::icon_button(ui, Icon::ArrowLeft, "返回工作区", true).activated {
                    app.import = Default::default();
                    app.screen = Screen::Workspace;
                }
                ui.label(RichText::new("导入 CSV").size(20.0).strong());
                ui.label(
                    RichText::new(format!("第 {} 步 / 共 6 步", app.import.step.min(6)))
                        .size(11.0)
                        .color(TEXT_3),
                );
            });
            step_indicator(ui, app.import.step);
            ui.add_space(12.0);
            match app.import.step {
                1 => step1(app, ui),
                2 => step2(app, ui),
                3 => step3(app, ui),
                4 => step4(app, ui),
                5 => {
                    ui.add_space(30.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("正在导入并加密写入密码库…").size(13.0));
                    });
                    widgets::notice(
                        ui,
                        NoticeKind::Info,
                        "导入过程只在内存中处理明文，导入完成后立即以加密形式原子保存；不会生成明文临时文件。",
                    );
                }
                6 => step6(app, ui),
                _ => {}
            }
        });
}

fn step_indicator(ui: &mut egui::Ui, step: u8) {
    let labels = ["选择文件", "映射列", "预览", "重复与目标", "导入", "完成"];
    ui.horizontal(|ui| {
        for (i, label) in labels.iter().enumerate() {
            let n = i as u8 + 1;
            let active = n == step;
            let done = n < step;
            let color = if active || done { BRAND_600 } else { TEXT_4 };
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
            ui.painter().circle_filled(
                r.center(),
                8.0,
                if active {
                    BRAND_600
                } else if done {
                    BRAND_050
                } else {
                    SURFACE_3
                },
            );
            if done {
                crate::icons::paint(
                    ui.painter(),
                    r.shrink(4.5),
                    Icon::Check,
                    BRAND_700,
                );
            } else {
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{}", n),
                    egui::FontId::proportional(9.0),
                    if active { Color32::WHITE } else { TEXT_3 },
                );
            }
            ui.label(RichText::new(*label).size(10.0).color(color));
            if i < labels.len() - 1 {
                ui.add_space(2.0);
            }
        }
    });
}

fn step1(app: &mut App, ui: &mut egui::Ui) {
    widgets::field_label(ui, "CSV 文件", true, "支持 UTF-8 / UTF-16 / GBK 编码");
    ui.horizontal(|ui| {
        let resp = ui.add_sized(
            Vec2::new((ui.available_width() - 84.0).max(120.0), 32.0),
            egui::TextEdit::singleline(&mut app.import.path)
                .hint_text("选择 CSV 文件路径")
                .margin(Vec2::new(10.0, 7.0)),
        );
        if resp.changed() {
            app.import.error.clear();
            app.import.doc = None;
        }
        if widgets::button(ui, "浏览…", BtnKind::Secondary, true, 76.0).clicked() {
            if let Some(p) = platform::pick_open_file("选择 CSV 文件", "CSV 文件", "csv") {
                app.import.path = p.to_string_lossy().to_string();
                app.import.doc = None;
            }
        }
    });
    ui.add_space(12.0);
    widgets::notice(
        ui,
        NoticeKind::Info,
        "需要的列：系统、环境、用户名、密码；可选：地址、端口、备注、角色。导入后密码会立即加密，不会以明文写入磁盘。",
    );
    ui.add_space(10.0);
    ui.label(RichText::new("示例表头").size(11.0).strong().color(TEXT_3));
    ui.add(
        egui::Label::new(
            RichText::new(stillvault_core::import::template_csv())
                .size(11.0)
                .monospace()
                .color(TEXT_2),
        )
        .wrap_mode(egui::TextWrapMode::Wrap),
    );
    if !app.import.error.is_empty() {
        ui.add_space(10.0);
        widgets::notice(ui, NoticeKind::Danger, &app.import.error);
    }
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        if widgets::button(ui, "读取文件并继续", BtnKind::Primary, true, 136.0).clicked() {
            load_csv(app);
        }
    });
}

fn load_csv(app: &mut App) {
    app.import.error.clear();
    let path = std::path::PathBuf::from(app.import.path.trim());
    if app.import.path.trim().is_empty() {
        app.import.error = "请选择 CSV 文件".into();
        return;
    }
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            app.import.error = format!("无法读取文件：{}", e);
            return;
        }
    };
    match stillvault_core::import::parse_bytes(&bytes) {
        Ok(doc) => {
            app.import.mapping = auto_map(&doc.headers);
            app.import.doc = Some(doc);
            app.import.step = 2;
            app.import.error.clear();
        }
        Err(e) => app.import.error = e.to_string(),
    }
}

fn step2(app: &mut App, ui: &mut egui::Ui) {
    let Some(doc) = app.import.doc.clone() else {
        app.import.step = 1;
        return;
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "已读取 {} 行 · 编码 {} · {} 列",
                doc.rows.len(),
                doc.encoding,
                doc.headers.len()
            ))
            .size(11.0)
            .color(TEXT_3),
        );
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new("将 CSV 列映射到静匣字段。系统与环境列决定层级；用户名与密码为必填。")
            .size(11.0)
            .color(TEXT_2),
    );
    ui.add_space(10.0);
    egui::Frame::none()
        .fill(SURFACE_1)
        .stroke(Stroke::new(1.0, BORDER_1))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            Grid::new("mapping_grid")
                .num_columns(2)
                .spacing(Vec2::new(24.0, 8.0))
                .show(ui, |ui| {
                    mapping_row(ui, "系统", &mut app.import.mapping.system, &doc.headers, true);
                    mapping_row(ui, "环境", &mut app.import.mapping.environment, &doc.headers, true);
                    mapping_row(ui, "用户名", &mut app.import.mapping.username, &doc.headers, true);
                    mapping_row(ui, "密码", &mut app.import.mapping.password, &doc.headers, true);
                    mapping_row(ui, "地址 / 主机", &mut app.import.mapping.url, &doc.headers, false);
                    mapping_row(ui, "端口", &mut app.import.mapping.port, &doc.headers, false);
                    mapping_row(ui, "备注", &mut app.import.mapping.notes, &doc.headers, false);
                    mapping_row(ui, "角色 / 用途", &mut app.import.mapping.role, &doc.headers, false);
                });
        });
    ui.add_space(12.0);
    ui.label(RichText::new("前 3 行数据预览").size(11.0).strong().color(TEXT_3));
    ui.add_space(4.0);
    egui::ScrollArea::horizontal()
        .id_salt("map_preview")
        .max_height(120.0)
        .show(ui, |ui| {
            Grid::new("map_preview_grid")
                .striped(true)
                .spacing(Vec2::new(14.0, 4.0))
                .show(ui, |ui| {
                    for h in &doc.headers {
                        ui.label(RichText::new(h).size(10.0).strong().color(TEXT_3));
                    }
                    ui.end_row();
                    for row in doc.rows.iter().take(3) {
                        for i in 0..doc.headers.len() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(row.cells.get(i).cloned().unwrap_or_default())
                                        .size(10.0)
                                        .color(TEXT_2),
                                )
                                .truncate(),
                            );
                        }
                        ui.end_row();
                    }
                });
        });
    if !app.import.error.is_empty() {
        ui.add_space(8.0);
        widgets::notice(ui, NoticeKind::Danger, &app.import.error);
    }
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if widgets::button(ui, "上一步", BtnKind::Secondary, true, 80.0).clicked() {
            app.import.step = 1;
        }
        if widgets::button(ui, "生成预览", BtnKind::Primary, true, 104.0).clicked() {
            if let Err(e) = build_plan(app) {
                app.import.error = e;
            } else {
                app.import.step = 3;
            }
        }
    });
}

fn mapping_row(
    ui: &mut egui::Ui,
    label: &str,
    slot: &mut Option<usize>,
    headers: &[String],
    required: bool,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(TEXT_2));
        if required {
            ui.label(RichText::new("*").size(12.0).color(DANGER_600));
        }
    });
    let current = slot
        .and_then(|i| headers.get(i))
        .cloned()
        .unwrap_or_else(|| "（不导入）".to_string());
    egui::ComboBox::from_id_salt(format!("map_{}", label))
        .selected_text(RichText::new(current).size(11.0))
        .width(240.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(slot.is_none(), "（不导入）").clicked() {
                *slot = None;
            }
            for (i, h) in headers.iter().enumerate() {
                if ui.selectable_label(*slot == Some(i), h).clicked() {
                    *slot = Some(i);
                }
            }
        });
    ui.end_row();
}

fn build_plan(app: &mut App) -> Result<(), String> {
    app.import.error.clear();
    let Some(doc) = app.import.doc.as_ref() else {
        return Err("请先选择 CSV 文件".into());
    };
    let Some(u) = app.unlocked.as_ref() else {
        return Err("库未解锁".into());
    };
    let target = match app.import.target_mode {
        TargetMode::CsvHierarchy => ImportTarget::CsvHierarchy,
        TargetMode::Fixed => {
            let (Some(sid), Some(eid)) = (app.import.fixed_system, app.import.fixed_env) else {
                return Err("请选择固定的目标系统与环境".into());
            };
            ImportTarget::Fixed {
                system_id: sid,
                environment_id: eid,
            }
        }
    };
    let options = ImportOptions {
        mapping: app.import.mapping,
        duplicate_policy: app.import.policy,
        target,
    };
    match plan(&u.vault, doc, &options) {
        Ok(p) => {
            app.import.plan = Some(p);
            Ok(())
        }
        Err(e) => Err(e.to_string()),
    }
}

fn step3(app: &mut App, ui: &mut egui::Ui) {
    let Some(doc) = app.import.doc.as_ref() else {
        app.import.step = 1;
        return;
    };
    let Some(plan) = app.import.plan.as_ref() else {
        app.import.step = 2;
        return;
    };
    let valid = plan.rows.len();
    let errors = plan.errors.len();
    let duplicates = plan.duplicate_count;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("可导入 {} 行 · 错误 {} 行 · 重复 {} 行", valid, errors, duplicates))
                .size(12.0)
                .strong(),
        );
        if plan.systems_to_create.len() + plan.environments_to_create.len() > 0 {
            ui.label(
                RichText::new(format!(
                    "将新建 {} 个系统、{} 个环境",
                    plan.systems_to_create.len(),
                    plan.environments_to_create.len()
                ))
                .size(11.0)
                .color(TEXT_3),
            );
        }
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new("密码列不会在预览中显示。错误行不会导入，修正 CSV 后可重新开始。")
            .size(11.0)
            .color(TEXT_3),
    );
    ui.add_space(8.0);
    egui::ScrollArea::vertical()
        .id_salt("preview_rows")
        .max_height(260.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Grid::new("preview_grid")
                .striped(true)
                .spacing(Vec2::new(14.0, 5.0))
                .show(ui, |ui| {
                    for h in ["行", "系统", "环境", "用户名", "端口", "状态"] {
                        ui.label(RichText::new(h).size(10.0).strong().color(TEXT_3));
                    }
                    ui.end_row();
                    for row in plan.rows.iter().take(PREVIEW_ROWS * 3) {
                        ui.label(RichText::new(row.line.to_string()).size(10.0).color(TEXT_3));
                        ui.add(egui::Label::new(RichText::new(&row.system_name).size(10.0)).truncate());
                        ui.add(egui::Label::new(RichText::new(&row.environment_name).size(10.0)).truncate());
                        ui.add(egui::Label::new(RichText::new(&row.username).size(10.0)).truncate());
                        ui.label(
                            RichText::new(
                                row.port.map(|p| p.to_string()).unwrap_or_else(|| "—".into()),
                            )
                            .size(10.0)
                            .color(TEXT_2),
                        );
                        ui.label(
                            RichText::new(if row.duplicate { "重复" } else { "新增" })
                                .size(10.0)
                                .color(if row.duplicate { WARN_700 } else { SUCCESS_700 }),
                        );
                        ui.end_row();
                    }
                });
            if plan.rows.len() > PREVIEW_ROWS * 3 {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("仅显示前 {} 行…", PREVIEW_ROWS * 3))
                        .size(10.0)
                        .color(TEXT_3),
                );
            }
            if !plan.errors.is_empty() {
                ui.add_space(12.0);
                ui.label(RichText::new("错误行").size(11.0).strong().color(DANGER_600));
                Grid::new("error_grid")
                    .striped(true)
                    .spacing(Vec2::new(14.0, 4.0))
                    .show(ui, |ui| {
                        for e in plan.errors.iter().take(30) {
                            ui.label(RichText::new(format!("第 {} 行", e.line)).size(10.0).color(DANGER_600));
                            ui.label(RichText::new(&e.reason).size(10.0).color(TEXT_2));
                            ui.end_row();
                        }
                    });
                if plan.errors.len() > 30 {
                    ui.label(
                        RichText::new(format!("还有 {} 个错误未显示", plan.errors.len() - 30))
                            .size(10.0)
                            .color(TEXT_3),
                    );
                }
            }
        });
    let _ = doc;
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if widgets::button(ui, "上一步", BtnKind::Secondary, true, 80.0).clicked() {
            app.import.step = 2;
        }
        if widgets::button(ui, "下一步：重复与目标", BtnKind::Primary, true, 148.0).clicked() {
            app.import.step = 4;
        }
    });
}

fn step4(app: &mut App, ui: &mut egui::Ui) {
    let Some(plan) = app.import.plan.as_ref() else {
        app.import.step = 2;
        return;
    };
    let valid = plan.rows.len();
    ui.label(
        RichText::new(format!("将导入 {} 行（错误行 {} 行不会导入）", valid, plan.errors.len()))
            .size(12.0)
            .strong(),
    );
    ui.add_space(14.0);
    widgets::field_label(ui, "重复账号处理", true, "重复 = 同一系统 + 同一环境 + 相同用户名（不区分大小写）");
    ui.vertical(|ui| {
        for (policy, title, desc) in [
            (
                DuplicatePolicy::Skip,
                "跳过重复项",
                "保留现有密码，不导入该行；推荐用于增量导入。",
            ),
            (
                DuplicatePolicy::Overwrite,
                "覆盖已有密码",
                "用 CSV 中的密码替换现有密码，并更新地址/备注/角色。",
            ),
            (
                DuplicatePolicy::CreateNew,
                "仍然新建账号",
                "允许同一环境下存在相同用户名（用于轮换账号等场景）。",
            ),
        ] {
            let selected = app.import.policy == policy;
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width().min(560.0), 32.0),
                egui::Sense::click(),
            );
            if selected {
                ui.painter().rect_filled(rect, Rounding::same(4.0), BRAND_050);
            }
            ui.painter().text(
                egui::pos2(rect.left() + 8.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                format!("{}  —  {}", title, desc),
                egui::FontId::proportional(11.0),
                if selected { BRAND_700 } else { TEXT_2 },
            );
            if resp.clicked() {
                app.import.policy = policy;
            }
        }
    });
    ui.add_space(14.0);
    widgets::field_label(ui, "导入目标", true, "");
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut app.import.target_mode,
            TargetMode::CsvHierarchy,
            RichText::new("按 CSV 中的系统/环境建立层级").size(12.0),
        );
        ui.selectable_value(
            &mut app.import.target_mode,
            TargetMode::Fixed,
            RichText::new("全部导入到指定环境").size(12.0),
        );
    });
    if app.import.target_mode == TargetMode::Fixed {
        ui.add_space(8.0);
        let systems: Vec<(uuid::Uuid, String)> = app
            .vault()
            .map(|v| v.systems.iter().map(|s| (s.id, s.name.clone())).collect())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(RichText::new("系统").size(11.0).color(TEXT_3));
            let selected = app
                .import
                .fixed_system
                .and_then(|id| systems.iter().find(|(sid, _)| *sid == id))
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| "请选择".into());
            egui::ComboBox::from_id_salt("fixed_system")
                .selected_text(selected)
                .width(200.0)
                .show_ui(ui, |ui| {
                    for (id, name) in &systems {
                        if ui.selectable_label(app.import.fixed_system == Some(*id), name).clicked() {
                            app.import.fixed_system = Some(*id);
                            app.import.fixed_env = app
                                .vault()
                                .and_then(|v| v.find_system(*id))
                                .and_then(|s| s.environments.first())
                                .map(|e| e.id);
                        }
                    }
                });
        });
        ui.add_space(6.0);
        let envs: Vec<(uuid::Uuid, String)> = app
            .import
            .fixed_system
            .and_then(|sid| app.vault().and_then(|v| v.find_system(sid)))
            .map(|s| s.environments.iter().map(|e| (e.id, e.name.clone())).collect())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(RichText::new("环境").size(11.0).color(TEXT_3));
            let selected = app
                .import
                .fixed_env
                .and_then(|id| envs.iter().find(|(eid, _)| *eid == id))
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| "请选择".into());
            egui::ComboBox::from_id_salt("fixed_env")
                .selected_text(selected)
                .width(200.0)
                .show_ui(ui, |ui| {
                    for (id, name) in &envs {
                        if ui.selectable_label(app.import.fixed_env == Some(*id), name).clicked() {
                            app.import.fixed_env = Some(*id);
                        }
                    }
                });
        });
        if systems.is_empty() {
            widgets::notice(
                ui,
                NoticeKind::Warn,
                "当前库还没有系统，无法使用固定目标。请先创建工作区，或改用「按 CSV 建立层级」。",
            );
        }
    }
    if !app.import.error.is_empty() {
        ui.add_space(10.0);
        widgets::notice(ui, NoticeKind::Danger, &app.import.error);
    }
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        if widgets::button(ui, "上一步", BtnKind::Secondary, true, 80.0).clicked() {
            app.import.step = 3;
        }
        if widgets::button(ui, "开始导入", BtnKind::Primary, true, 104.0).clicked() {
            if build_plan(app).is_err() {
                return;
            }
            app.import.step = 5;
            app.import.busy = true;
        }
    });
}

fn do_import(app: &mut App) {
    app.import.busy = false;
    app.import.error.clear();
    let Some(plan) = app.import.plan.take() else {
        app.import.step = 4;
        app.import.error = "导入计划已失效，请重新生成预览".into();
        return;
    };
    let Some(doc) = app.import.doc.as_ref() else {
        app.import.step = 1;
        return;
    };
    let target = match app.import.target_mode {
        TargetMode::CsvHierarchy => ImportTarget::CsvHierarchy,
        TargetMode::Fixed => {
            let (Some(sid), Some(eid)) = (app.import.fixed_system, app.import.fixed_env) else {
                app.import.step = 4;
                app.import.error = "请选择固定的目标系统与环境".into();
                return;
            };
            ImportTarget::Fixed {
                system_id: sid,
                environment_id: eid,
            }
        }
    };
    let options = ImportOptions {
        mapping: app.import.mapping,
        duplicate_policy: app.import.policy,
        target,
    };
    let _ = doc;
    let now = stillvault_core::model::now_unix();
    // R-01：导入结果先写进副本，落盘成功后才提交内存。
    let mut applied: Option<ImportResult> = None;
    let mut failure: Option<String> = None;
    let ok = app.commit_update("导入 CSV 前备份", |u| {
        match apply(&mut u.vault, &u.dek, plan, &options, now) {
            Ok(res) => {
                applied = Some(res);
                Ok(())
            }
            Err(e) => {
                failure = Some(format!("导入失败：{}", e));
                Err(e)
            }
        }
    });
    match (ok, applied, failure) {
        (true, Some(res), _) => {
            app.import.result = Some(res);
            app.import.step = 6;
            app.import.doc = None;
            app.import.plan = None;
            app.add_toast("CSV 导入完成", ToastKind::Success);
        }
        (_, _, Some(msg)) => {
            app.import.step = 4;
            app.import.error = msg;
        }
        _ => {
            app.import.error = "库文件写入失败，导入未应用，请检查磁盘空间/权限后重试".into();
        }
    }
}

fn step6(app: &mut App, ui: &mut egui::Ui) {
    let Some(result) = app.import.result.as_ref() else {
        app.import.step = 4;
        return;
    };
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        crate::icons::icon(ui, Icon::CheckCircle, 22.0, SUCCESS_700);
        ui.label(RichText::new("导入完成").size(16.0).strong());
    });
    ui.add_space(10.0);
    egui::Frame::none()
        .fill(SURFACE_2)
        .stroke(Stroke::new(1.0, BORDER_1))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(560.0));
            widgets::kv_row(ui, "新增系统", &result.added_systems.to_string());
            widgets::kv_row(ui, "新增环境", &result.added_environments.to_string());
            widgets::kv_row(ui, "新增账号", &result.added_accounts.to_string());
            widgets::kv_row(ui, "覆盖账号", &result.updated_accounts.to_string());
            widgets::kv_row(ui, "跳过重复", &result.skipped_duplicates.to_string());
            widgets::kv_row(ui, "失败行", &result.errors.len().to_string());
        });
    if !app.import.error.is_empty() {
        ui.add_space(10.0);
        widgets::notice(
            ui,
            NoticeKind::Danger,
            &format!("导入结果尚未写入库文件：{}", app.import.error),
        );
    }
    if !result.errors.is_empty() {
        ui.add_space(10.0);
        widgets::notice(
            ui,
            NoticeKind::Warn,
            &format!("有 {} 行未导入，请检查 CSV 后重新导入。", result.errors.len()),
        );
        egui::ScrollArea::vertical()
            .max_height(140.0)
            .show(ui, |ui| {
                for e in result.errors.iter().take(20) {
                    ui.label(
                        RichText::new(format!("第 {} 行：{}", e.line, e.reason))
                            .size(10.0)
                            .color(TEXT_2),
                    );
                }
            });
    }
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if widgets::button(ui, "完成并返回工作区", BtnKind::Primary, true, 144.0).clicked() {
            app.import = Default::default();
            app.screen = Screen::Workspace;
            app.select_defaults();
        }
        if widgets::button(ui, "再导入一个 CSV", BtnKind::Secondary, true, 124.0).clicked() {
            app.import = Default::default();
        }
    });
}
