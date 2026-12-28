use eframe::egui::{
    self, Align, Color32, FontId, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};
use stillvault_core::generator::{estimate_strength, strength_label, MAX_LENGTH, MIN_LENGTH};
use stillvault_core::model::{
    now_unix, Account, EnvPreset, Environment, System, SystemType, MAX_ACCOUNT_NOTES, MAX_ENV_NAME,
    MAX_HOST, MAX_PASSWORD, MAX_ROLE, MAX_SERVICE_NAME, MAX_SYSTEM_NAME, MAX_SYSTEM_NOTES, MAX_URL,
    MAX_USERNAME,
};
use uuid::Uuid;

use crate::app::{
    copy_insert_index, duplicate_account_exists, wipe, App, Dialog, GeneratorSource, RestoreMode,
    ToastKind, TOAST_ACCOUNT_COPIED, TOAST_ACCOUNT_COPIED_DUP,
};
use crate::icons::{paint, Icon};
use crate::theme::*;
use crate::widgets::{self, BtnKind, NoticeKind};

pub fn render_scrim(ctx: &egui::Context) {
    egui::Area::new("modal_scrim".into())
        .order(egui::Order::Middle)
        .fixed_pos(egui::Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            ui.allocate_rect(screen, egui::Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_black_alpha(72));
        });
}

pub fn render(app: &mut App, ctx: &egui::Context) {
    let Some(mut dlg) = app.dialog.take() else {
        return;
    };
    let mut close_req = false;
    let mut keep = true;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.close_requested = true;
    }

    match &mut dlg {
        Dialog::SystemForm {
            edit,
            name,
            kind,
            notes,
            error,
            dirty,
        } => {
            close_req = close_req
                || modal(
                    ctx,
                    "system_form",
                    if edit.is_some() {
                        "编辑系统"
                    } else {
                        "新建系统"
                    },
                    480.0,
                    |ui| {
                        widgets::field_label(ui, "系统名称", true, "1–100 个字符");
                        if widgets::text_input(
                            ui,
                            name,
                            "例如：订单库 MySQL",
                            false,
                            !error.is_empty(),
                        )
                        .changed()
                        {
                            *dirty = true;
                            error.clear();
                        }
                        ui.add_space(12.0);
                        widgets::field_label(ui, "类型", true, "");
                        egui::ComboBox::from_id_salt("system_kind")
                            .selected_text(kind.label())
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for t in SystemType::all() {
                                    if ui
                                        .selectable_label(
                                            *kind == *t,
                                            format!("{} · {}", t.label(), t.slug()),
                                        )
                                        .clicked()
                                    {
                                        *kind = *t;
                                        *dirty = true;
                                    }
                                }
                            });
                        ui.add_space(12.0);
                        widgets::field_label(ui, "备注", false, "最多 4000 字，可不填");
                        if widgets::multiline_input(ui, notes, "用途、负责人、注意事项…", 4)
                            .changed()
                        {
                            *dirty = true;
                            error.clear();
                        }
                        if !error.is_empty() {
                            ui.add_space(8.0);
                            widgets::field_error(ui, error);
                        }
                        ui.add_space(18.0);
                        widgets::hsep(ui);
                        ui.add_space(12.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::button(ui, "保存", BtnKind::Primary, true, 80.0).clicked()
                            {
                                let trimmed = name.trim();
                                if trimmed.is_empty() || trimmed.chars().count() > MAX_SYSTEM_NAME {
                                    *error = "系统名称必须为 1–100 个字符".into();
                                } else if notes.chars().count() > MAX_SYSTEM_NOTES {
                                    *error = "备注超过 4000 个字符".into();
                                } else {
                                    let id = edit.unwrap_or_else(Uuid::new_v4);
                                    let now = now_unix();
                                    let mut dup = false;
                                    let is_new = edit.is_none();
                                    let name_s = trimmed.to_string();
                                    let notes_s = notes.clone();
                                    let kind_v = *kind;
                                    // R-01：先在副本上修改并落盘，写成功后才提交内存与选中项。
                                    let saved = app.commit_update("保存系统", |u| {
                                        if let Some(existing) = u.vault.find_system_mut(id) {
                                            existing.name = name_s.clone();
                                            existing.system_type = kind_v;
                                            existing.notes = notes_s.clone();
                                            existing.updated_at = now;
                                        } else {
                                            let order = u.vault.next_system_order();
                                            u.vault.systems.push(System {
                                                id,
                                                name: name_s.clone(),
                                                system_type: kind_v,
                                                notes: notes_s.clone(),
                                                sort_order: order,
                                                created_at: now,
                                                updated_at: now,
                                                environments: Vec::new(),
                                            });
                                        }
                                        dup = u.vault.duplicate_system_name(&name_s, Some(id));
                                        Ok(())
                                    });
                                    if saved {
                                        if is_new {
                                            // 新建系统后重置选择，避免详情面板残留上一系统的账号。
                                            app.selection.reset_for_new_system(id);
                                            app.clear_reveal();
                                        } else {
                                            app.selection.system = Some(id);
                                        }
                                        app.add_toast(
                                            if dup {
                                                "系统已保存。注意：存在同名系统，请确认没有建错。"
                                            } else {
                                                "系统已保存"
                                            },
                                            ToastKind::Success,
                                        );
                                        app.ensure_selection_valid();
                                        keep = false;
                                    }
                                }
                            }
                            if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked()
                            {
                                app.close_requested = true;
                            }
                        });
                        false
                    },
                );
            if keep && !close_req {
                // 保持窗口
            }
        }
        Dialog::EnvForm {
            system_id,
            edit,
            name,
            preset,
            host,
            notes,
            error,
            dirty,
        } => {
            let system_name = app
                .vault()
                .and_then(|v| v.find_system(*system_id))
                .map(|s| s.name.clone())
                .unwrap_or_default();
            close_req = close_req
                || modal(
                    ctx,
                    "env_form",
                    &format!("{}环境", if edit.is_some() { "编辑" } else { "新建" }),
                    480.0,
                    |ui| {
                        widgets::kv_row(ui, "所属系统", &system_name);
                        ui.add_space(10.0);
                        widgets::field_label(
                            ui,
                            "环境预设",
                            false,
                            "选择后会填入常用名称，可再修改",
                        );
                        ui.horizontal_wrapped(|ui| {
                            for p in EnvPreset::all() {
                                let (fg, bg, bd) = env_colors(*p);
                                let selected = *preset == *p;
                                let text =
                                    RichText::new(format!("{} {}", icon_label(*p), p.label()))
                                        .size(11.0)
                                        .color(if selected { Color32::WHITE } else { fg });
                                let b = egui::Button::new(text)
                                    .fill(if selected { fg } else { bg })
                                    .stroke(Stroke::new(1.0, bd))
                                    .rounding(Rounding::same(4.0))
                                    .min_size(Vec2::new(0.0, 26.0));
                                if ui.add(b).clicked() {
                                    if name.is_empty()
                                        || EnvPreset::all()
                                            .iter()
                                            .any(|x| x.label() == name.as_str())
                                    {
                                        *name = p.label().to_string();
                                    }
                                    *preset = *p;
                                    *dirty = true;
                                }
                            }
                        });
                        ui.add_space(12.0);
                        widgets::field_label(
                            ui,
                            "环境名称",
                            true,
                            "1–50 个字符，同一系统内不可重名",
                        );
                        if widgets::text_input(ui, name, "例如：生产", false, !error.is_empty())
                            .changed()
                        {
                            *dirty = true;
                            error.clear();
                        }
                        ui.add_space(12.0);
                        widgets::field_label(ui, "地址 / 主机", false, "例如 db.internal:3306");
                        if widgets::text_input(ui, host, "可选", false, false).changed() {
                            *dirty = true;
                        }
                        ui.add_space(12.0);
                        widgets::field_label(ui, "备注", false, "最多 2000 字");
                        if widgets::multiline_input(ui, notes, "仅内网可连、负责人…", 3).changed()
                        {
                            *dirty = true;
                        }
                        if !error.is_empty() {
                            ui.add_space(8.0);
                            widgets::field_error(ui, error);
                        }
                        ui.add_space(18.0);
                        widgets::hsep(ui);
                        ui.add_space(12.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::button(ui, "保存", BtnKind::Primary, true, 80.0).clicked()
                            {
                                let trimmed = name.trim();
                                if trimmed.is_empty() || trimmed.chars().count() > MAX_ENV_NAME {
                                    *error = "环境名称必须为 1–50 个字符".into();
                                } else if host.chars().count() > MAX_HOST {
                                    *error = "地址超过 500 个字符".into();
                                } else if notes.chars().count() > 2000 {
                                    *error = "备注超过 2000 个字符".into();
                                } else if app
                                    .vault()
                                    .map(|v| v.duplicate_env_name(*system_id, trimmed, *edit))
                                    .unwrap_or(false)
                                {
                                    *error = format!("同一系统下已存在名为「{}」的环境", trimmed);
                                } else {
                                    let id = edit.unwrap_or_else(Uuid::new_v4);
                                    let name_s = trimmed.to_string();
                                    let host_s = host.clone();
                                    let notes_s = notes.clone();
                                    let preset_v = *preset;
                                    // R-01：副本上修改 → 落盘成功 → 再提交内存与选中项。
                                    let saved = app.commit_update("保存环境", |u| {
                                        if let Some(existing) = u.vault.find_environment_mut(id) {
                                            existing.name = name_s.clone();
                                            existing.preset = preset_v;
                                            existing.host = host_s.clone();
                                            existing.notes = notes_s.clone();
                                        } else if let Some(sys) =
                                            u.vault.find_system_mut(*system_id)
                                        {
                                            let order = sys
                                                .environments
                                                .iter()
                                                .map(|e| e.sort_order)
                                                .max()
                                                .unwrap_or(0)
                                                + 1;
                                            sys.environments.push(Environment {
                                                id,
                                                name: name_s.clone(),
                                                preset: preset_v,
                                                host: host_s.clone(),
                                                notes: notes_s.clone(),
                                                sort_order: order,
                                                accounts: Vec::new(),
                                            });
                                        }
                                        Ok(())
                                    });
                                    if saved {
                                        app.selection.env = Some(id);
                                        app.selection.account = None;
                                        app.add_toast("环境已保存", ToastKind::Success);
                                        keep = false;
                                    }
                                }
                            }
                            if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked()
                            {
                                app.close_requested = true;
                            }
                        });
                        false
                    },
                );
        }
        Dialog::AccountForm {
            system_id,
            env_id,
            edit,
            copy_from,
            username,
            password,
            show_pw,
            url,
            port,
            notes,
            role,
            service_name,
            error,
            dirty,
            focus_pending,
        } => {
            // 1.0.4：账号可在同一系统内切换环境；这里给出该系统全部环境供选择。
            let (system_name, envs, is_database) = app
                .vault()
                .and_then(|v| {
                    let s = v.find_system(*system_id)?;
                    let envs = s
                        .environments
                        .iter()
                        .map(|e| (e.id, e.name.clone(), e.preset))
                        .collect::<Vec<_>>();
                    Some((s.name.clone(), envs, s.system_type == SystemType::Database))
                })
                .unwrap_or_default();
            let (env_name, env_preset) = envs
                .iter()
                .find(|(id, _, _)| id == env_id)
                .map(|(_, n, p)| (n.clone(), *p))
                .unwrap_or_else(|| ("未选择环境".to_string(), EnvPreset::Production));
            // 1.0.6（R3）：复制来源副标题 `来源：系统 › 环境 › 用户名`。
            let subtitle = copy_from.and_then(|src| {
                app.vault()
                    .and_then(|v| v.find_account(src))
                    .map(|(s, e, a)| format!("来源：{} › {} › {}", s.name, e.name, a.username))
            });
            let title = if copy_from.is_some() {
                "复制为新账号".to_string()
            } else {
                format!("{}账号", if edit.is_some() { "编辑" } else { "新建" })
            };
            close_req = close_req
                || modal_with_subtitle(
                    ctx,
                    "account_form",
                    &title,
                    subtitle.as_deref(),
                    560.0,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{} ›", system_name))
                                    .size(11.0)
                                    .color(TEXT_3),
                            );
                            egui::ComboBox::from_id_salt("account_env")
                                .selected_text(env_name.clone())
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for (eid, ename, _) in &envs {
                                        if ui.selectable_label(*env_id == *eid, ename).clicked()
                                            && *env_id != *eid
                                        {
                                            *env_id = *eid;
                                            *dirty = true;
                                            error.clear();
                                        }
                                    }
                                });
                            widgets::env_chip(ui, env_preset, &env_name);
                            ui.label(
                                RichText::new("切换环境后保存即生效（仅限同一系统）")
                                    .size(10.0)
                                    .color(TEXT_4),
                            );
                        });
                        if copy_from.is_some() {
                            // 1.0.6：整宽提示条——密码不继承，必须重新输入或生成（R-11）。
                            ui.add_space(12.0);
                            widgets::notice(
                                ui,
                                NoticeKind::Info,
                                "密码不会从原账号带出，请重新输入或生成。",
                            );
                        }
                        ui.add_space(12.0);
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(250.0);
                                widgets::field_label(ui, "用户名", true, "1–200 个字符");
                                let name_input = widgets::text_input(
                                    ui,
                                    username,
                                    "例如 app_rw",
                                    false,
                                    !error.is_empty(),
                                );
                                if name_input.changed() {
                                    *dirty = true;
                                    error.clear();
                                }
                                if *focus_pending {
                                    // 首帧：聚焦用户名并全选，直接键入即整体替换（AC-R3-06 / R-04）。
                                    name_input.request_focus();
                                    if let Some(mut state) =
                                        egui::TextEdit::load_state(ui.ctx(), name_input.id)
                                    {
                                        let n = username.chars().count();
                                        state.cursor.set_char_range(Some(
                                            egui::text::CCursorRange::two(
                                                egui::text::CCursor::new(0),
                                                egui::text::CCursor::new(n),
                                            ),
                                        ));
                                        state.store(ui.ctx(), name_input.id);
                                    }
                                    *focus_pending = false;
                                }
                                ui.add_space(12.0);
                                widgets::field_label(ui, "密码", true, "1–4096 个字符");
                                ui.horizontal(|ui| {
                                    let resp = widgets::text_input(
                                        ui,
                                        password,
                                        "输入或生成密码",
                                        !*show_pw,
                                        !error.is_empty(),
                                    );
                                    if resp.changed() {
                                        *dirty = true;
                                        error.clear();
                                    }
                                    if widgets::icon_button(
                                        ui,
                                        if *show_pw { Icon::EyeOff } else { Icon::Eye },
                                        "显示/隐藏密码",
                                        true,
                                    )
                                    .activated
                                    {
                                        *show_pw = !*show_pw;
                                    }
                                    if widgets::icon_button(ui, Icon::Refresh, "生成密码", true)
                                        .activated
                                    {
                                        app.open_generator(GeneratorSource::AccountForm);
                                    }
                                });
                                ui.add_space(6.0);
                                strength_meter(ui, estimate_strength(password));
                                ui.add_space(12.0);
                                widgets::field_label(ui, "角色 / 用途", false, "最多 120 字");
                                if widgets::text_input(ui, role, "例如 应用读写", false, false)
                                    .changed()
                                {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(14.0);
                            ui.vertical(|ui| {
                                ui.set_width(250.0);
                                widgets::field_label(ui, "地址 / 主机", false, "最多 500 字");
                                if widgets::text_input(ui, url, "例如 db.internal", false, false)
                                    .changed()
                                {
                                    *dirty = true;
                                }
                                ui.add_space(12.0);
                                widgets::field_label(ui, "端口", false, "1–65535，可留空");
                                if widgets::text_input(ui, port, "例如 3306", false, false)
                                    .changed()
                                {
                                    *dirty = true;
                                    error.clear();
                                }
                                // 1.0.4：仅数据库类型系统提供「服务名」，其他类型不显示该字段。
                                if is_database {
                                    ui.add_space(12.0);
                                    widgets::field_label(
                                        ui,
                                        "服务名",
                                        false,
                                        "Service Name，可留空",
                                    );
                                    if widgets::text_input(
                                        ui,
                                        service_name,
                                        "例如 ORCLPDB1",
                                        false,
                                        false,
                                    )
                                    .changed()
                                    {
                                        *dirty = true;
                                        error.clear();
                                    }
                                }
                                ui.add_space(12.0);
                                widgets::field_label(ui, "备注", false, "最多 4000 字");
                                if widgets::multiline_input(ui, notes, "仅内网、定期轮换…", 5)
                                    .changed()
                                {
                                    *dirty = true;
                                }
                            });
                        });
                        if !error.is_empty() {
                            ui.add_space(8.0);
                            widgets::field_error(ui, error);
                        }
                        ui.add_space(18.0);
                        widgets::hsep(ui);
                        ui.add_space(12.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::button(ui, "保存", BtnKind::Primary, true, 80.0).clicked()
                            {
                                let mut problem = None;
                                if username.trim().is_empty()
                                    || username.chars().count() > MAX_USERNAME
                                {
                                    problem = Some("用户名必须为 1–200 个字符");
                                } else if password.is_empty()
                                    || password.chars().count() > MAX_PASSWORD
                                {
                                    problem = Some("密码必须为 1–4096 个字符");
                                } else if url.chars().count() > MAX_URL {
                                    problem = Some("地址超过 500 个字符");
                                } else if role.chars().count() > MAX_ROLE {
                                    problem = Some("角色说明超过 120 个字符");
                                } else if service_name.chars().count() > MAX_SERVICE_NAME {
                                    problem = Some("服务名超过 120 个字符");
                                } else if notes.chars().count() > MAX_ACCOUNT_NOTES {
                                    problem = Some("备注超过 4000 个字符");
                                }
                                let port_val = if port.trim().is_empty() {
                                    Ok(None)
                                } else {
                                    match port.trim().parse::<u32>() {
                                        Ok(v) if (1..=65535).contains(&v) => Ok(Some(v as u16)),
                                        _ => Err("端口必须是 1–65535 之间的整数"),
                                    }
                                };
                                if problem.is_none() {
                                    if let Err(e) = port_val {
                                        problem = Some(e);
                                    }
                                }
                                if problem.is_none()
                                    && app
                                        .vault()
                                        .and_then(|v| v.find_environment(*env_id))
                                        .is_none()
                                {
                                    problem = Some(crate::app::ERR_ENV_MISSING);
                                }
                                if let Some(p) = problem {
                                    *error = p.to_string();
                                } else {
                                    let id = edit.unwrap_or_else(Uuid::new_v4);
                                    let pv = port_val.ok().flatten();
                                    let now = now_unix();
                                    let strength = estimate_strength(password);
                                    let user_s = username.trim().to_string();
                                    let role_s = role.trim().to_string();
                                    let url_s = url.trim().to_string();
                                    let service_s = if is_database {
                                        service_name.trim().to_string()
                                    } else {
                                        String::new()
                                    };
                                    let notes_s = notes.clone();
                                    let is_copy = copy_from.is_some();
                                    let mut dup = false;
                                    // R-01：密码先加密进副本，落盘成功后才提交内存与选中项。
                                    let saved = app.commit_update("保存账号", |u| {
                                        let dek = *u.dek;
                                        let sealed = stillvault_core::secrets::seal_password(
                                            &dek, id, password,
                                        )?;
                                        if u.vault.find_account(id).is_some() {
                                            let existing = u.vault.find_account_mut(id).unwrap();
                                            existing.username = user_s.clone();
                                            existing.role = role_s.clone();
                                            existing.password = sealed;
                                            existing.url = url_s.clone();
                                            existing.port = pv;
                                            existing.service_name = service_s.clone();
                                            existing.notes = notes_s.clone();
                                            existing.strength = strength;
                                            existing.password_updated_at = now;
                                            existing.updated_at = now;
                                            // 1.0.4：同一系统内切换环境，仍走副本事务；环境不存在时整体回滚。
                                            u.vault.move_account_to_env(id, *env_id)?;
                                        } else if let Some(env) =
                                            u.vault.find_environment_mut(*env_id)
                                        {
                                            // 1.0.6（R3）：副本紧随源记录（同环境），跨环境则追加。
                                            if is_copy
                                                && duplicate_account_exists(
                                                    &env.accounts,
                                                    &user_s,
                                                    &url_s,
                                                    pv,
                                                )
                                            {
                                                dup = true;
                                            }
                                            let pos = if is_copy {
                                                copy_insert_index(&env.accounts, *copy_from)
                                            } else {
                                                env.accounts.len()
                                            };
                                            env.accounts.insert(
                                                pos,
                                                Account {
                                                    id,
                                                    username: user_s.clone(),
                                                    role: role_s.clone(),
                                                    password: sealed,
                                                    url: url_s.clone(),
                                                    port: pv,
                                                    service_name: service_s.clone(),
                                                    notes: notes_s.clone(),
                                                    strength,
                                                    password_updated_at: now,
                                                    created_at: now,
                                                    updated_at: now,
                                                },
                                            );
                                        }
                                        Ok(())
                                    });
                                    if saved {
                                        app.selection.account = Some(id);
                                        // 选中项同步到新环境，避免详情显示的环境与分组不一致。
                                        app.selection.env = Some(*env_id);
                                        // 1.0.6（R4-10 / R3-14）：目标环境折叠时先展开，再选中新账号。
                                        app.collapsed_envs.expand(*env_id);
                                        wipe(password);
                                        if is_copy {
                                            app.add_toast(
                                                if dup {
                                                    TOAST_ACCOUNT_COPIED_DUP
                                                } else {
                                                    TOAST_ACCOUNT_COPIED
                                                },
                                                ToastKind::Success,
                                            );
                                        } else {
                                            app.add_toast("账号已保存", ToastKind::Success);
                                        }
                                        keep = false;
                                    } else {
                                        *error = "写入库文件失败，库未做任何更改".into();
                                    }
                                }
                            }
                            if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked()
                            {
                                app.close_requested = true;
                            };
                        });
                        false
                    },
                );
        }
        Dialog::DeleteSystem { id, typed, error } => {
            let (name, envs, accounts) = app
                .vault()
                .and_then(|v| v.find_system(*id))
                .map(|s| {
                    (
                        s.name.clone(),
                        s.environments.len(),
                        s.environments
                            .iter()
                            .map(|e| e.accounts.len())
                            .sum::<usize>(),
                    )
                })
                .unwrap_or_default();
            close_req = close_req
                || modal(ctx, "del_system", "删除系统", 460.0, |ui| {
                    widgets::notice(
                    ui,
                    NoticeKind::Danger,
                    &format!(
                        "将删除「{}」及其下 {} 个环境、{} 个账号。此操作不可撤销，但保存前会自动生成一份滚动备份。",
                        name, envs, accounts
                    ),
                );
                    ui.add_space(12.0);
                    widgets::field_label(ui, &format!("输入系统名称「{}」以确认", name), true, "");
                    if widgets::text_input(ui, typed, "输入名称", false, !error.is_empty())
                        .changed()
                    {
                        error.clear();
                    }
                    if !error.is_empty() {
                        ui.add_space(8.0);
                        widgets::field_error(ui, error);
                    }
                    ui.add_space(18.0);
                    widgets::hsep(ui);
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ok = typed.trim() == name.trim();
                        if widgets::button(ui, "永久删除", BtnKind::Danger, ok, 96.0).clicked()
                        {
                            // R-01：先落盘成功再提交内存；失败时对话框保持打开、库与选中项不变。
                            if app.delete_system_now(*id) {
                                keep = false;
                            }
                        }
                        if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked() {
                            app.close_requested = true;
                        }
                    });
                    false
                });
        }
        Dialog::DeleteEnv {
            system_id,
            id,
            account_count,
        } => {
            let name = app
                .vault()
                .and_then(|v| v.find_environment(*id))
                .map(|(_, e)| e.name.clone())
                .unwrap_or_default();
            close_req = close_req
                || modal(ctx, "del_env", "删除环境", 440.0, |ui| {
                    widgets::notice(
                    ui,
                    NoticeKind::Danger,
                    &format!(
                        "将删除环境「{}」及其下 {} 个账号。此操作不可撤销，保存前会自动生成滚动备份。",
                        name, account_count
                    ),
                );
                    ui.add_space(18.0);
                    widgets::hsep(ui);
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::button(ui, "永久删除", BtnKind::Danger, true, 92.0).clicked()
                        {
                            // R-01：先落盘成功再提交内存；失败时对话框保持打开、库与选中项不变。
                            if app.delete_env_now(*system_id, *id) {
                                keep = false;
                            }
                        }
                        if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked() {
                            app.close_requested = true;
                        }
                    });
                    false
                });
        }
        Dialog::DeleteAccount { id } => {
            let username = app
                .vault()
                .and_then(|v| v.find_account(*id))
                .map(|(_, _, a)| a.username.clone())
                .unwrap_or_default();
            close_req = close_req
                || modal(ctx, "del_account", "删除账号", 420.0, |ui| {
                    widgets::notice(
                        ui,
                        NoticeKind::Danger,
                        &format!("将删除账号「{}」。保存前会自动生成滚动备份。", username),
                    );
                    ui.add_space(18.0);
                    widgets::hsep(ui);
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::button(ui, "永久删除", BtnKind::Danger, true, 92.0).clicked()
                        {
                            // N-02：先落盘成功再提交内存；失败时对话框保持打开、库不变。
                            if app.delete_account_now(*id) {
                                keep = false;
                            }
                        }
                        if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked() {
                            app.close_requested = true;
                        }
                    });
                    false
                });
        }
        Dialog::Discard => {
            close_req = close_req
                || modal(ctx, "discard", "放弃未保存的更改？", 400.0, |ui| {
                    ui.label(
                        RichText::new("当前表单有未保存的更改，关闭后将丢失。")
                            .size(12.0)
                            .color(TEXT_2),
                    );
                    ui.add_space(18.0);
                    widgets::hsep(ui);
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::button(ui, "放弃更改", BtnKind::Danger, true, 96.0).clicked()
                        {
                            app.pending_dialog = None;
                            keep = false;
                        }
                        if widgets::button(ui, "继续编辑", BtnKind::Primary, true, 96.0).clicked()
                        {
                            if let Some(prev) = app.pending_dialog.take() {
                                app.dialog = Some(*prev);
                                keep = false;
                            }
                        }
                    });
                    false
                });
        }
        Dialog::ClipboardRisk { seconds } => {
            close_req = close_req
                || modal(
                    ctx,
                    "clip_risk",
                    "关闭剪贴板自动清除？",
                    460.0,
                    |ui| {
                        widgets::notice(
                    ui,
                    NoticeKind::Danger,
                    "关闭后，复制的密码会一直留在系统剪贴板，可能被其他程序读取，也会进入剪贴板历史。静匣会在标题栏常驻「不自动清除」警示。",
                );
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("建议保留 10–60 秒的自动清除。")
                                .size(11.0)
                                .color(TEXT_3),
                        );
                        ui.add_space(18.0);
                        widgets::hsep(ui);
                        ui.add_space(12.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::button(ui, "仍然关闭", BtnKind::Danger, true, 96.0)
                                .clicked()
                            {
                                let secs = *seconds;
                                if app.commit_update("修改剪贴板设置", |u| {
                                    u.vault.settings.clipboard_seconds = secs;
                                    Ok(())
                                }) {
                                    app.add_toast("已关闭剪贴板自动清除", ToastKind::Danger);
                                    keep = false;
                                }
                            }
                            if widgets::button(ui, "保持开启", BtnKind::Primary, true, 96.0)
                                .clicked()
                            {
                                app.close_requested = true;
                            }
                        });
                        false
                    },
                );
        }
        Dialog::OverwriteRestore => {
            close_req = close_req
                || modal(ctx, "overwrite_restore", "覆盖恢复确认", 480.0, |ui| {
                    widgets::notice(
                    ui,
                    NoticeKind::Danger,
                    "覆盖恢复会用备份中的整个密码库替换当前库，当前库中较新的修改将丢失（恢复前仍会生成滚动备份）。",
                );
                    ui.add_space(18.0);
                    widgets::hsep(ui);
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::button(ui, "确认覆盖", BtnKind::Danger, true, 96.0).clicked()
                        {
                            crate::screens::backup::restore_now(app, RestoreMode::Overwrite);
                            keep = false;
                        }
                        if widgets::button(ui, "取消", BtnKind::Secondary, true, 80.0).clicked() {
                            app.close_requested = true;
                        }
                    });
                    false
                });
        }
    }

    close_req |= app.close_requested;
    app.close_requested = false;
    if !keep {
        if let Dialog::AccountForm { password, .. } = &mut dlg {
            wipe(password);
        }
        return;
    }
    if close_req {
        if dlg.is_dirty() {
            app.pending_dialog = Some(Box::new(dlg));
            app.dialog = Some(Dialog::Discard);
        } else {
            if let Dialog::AccountForm { password, .. } = &mut dlg {
                wipe(password);
            }
            app.dialog = None;
        }
    } else {
        app.dialog = Some(dlg);
    }
}

fn modal(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    modal_with_subtitle(ctx, id, title, None, width, add)
}

/// 与 `modal` 相同，但标题下方可带一行「来源」副标题（1.0.6 · R3）。
///
/// 副标题单行省略，超长时挂 tooltip 显示全文（AC-R3-03）。
fn modal_with_subtitle(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    subtitle: Option<&str>,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    let mut close = false;
    egui::Window::new(id)
        .id(egui::Id::new(id))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .min_width(width)
        .max_width(width)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .stroke(Stroke::new(1.0, BORDER_2))
                .rounding(Rounding::same(12.0))
                .shadow(egui::epaint::Shadow {
                    offset: Vec2::new(0.0, 14.0),
                    blur: 40.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(48),
                })
                .inner_margin(Margin::same(20.0)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(16.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::X, "关闭", true).activated {
                        close = true;
                    }
                });
            });
            if let Some(sub) = subtitle {
                ui.add_space(4.0);
                let measured = ui.fonts(|f| {
                    f.layout_no_wrap(sub.to_owned(), FontId::proportional(11.0), TEXT_3)
                        .size()
                        .x
                });
                let label = ui
                    .add(egui::Label::new(RichText::new(sub).size(11.0).color(TEXT_3)).truncate());
                if measured > width - 40.0 {
                    label.on_hover_text(sub);
                }
            }
            ui.add_space(10.0);
            widgets::hsep(ui);
            ui.add_space(14.0);
            close |= add(ui);
        });
    close
}

fn icon_label(p: EnvPreset) -> &'static str {
    match p {
        EnvPreset::Production => "●",
        EnvPreset::Test => "◆",
        EnvPreset::Development => "◇",
        EnvPreset::Staging => "◈",
        EnvPreset::Custom => "○",
    }
}

fn strength_meter(ui: &mut egui::Ui, score: u8) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new((ui.available_width() - 40.0).max(40.0), 4.0),
            egui::Sense::hover(),
        );
        ui.painter()
            .rect_filled(rect, Rounding::same(2.0), SURFACE_3);
        let color = match score {
            0 | 1 => DANGER_500,
            2 => Color32::from_rgb(0xC8, 0x7A, 0x1E),
            3 => Color32::from_rgb(0x7A, 0x8F, 0x1F),
            _ => SUCCESS_700,
        };
        let ratio = (score as f32 / 4.0).clamp(0.05, 1.0);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * ratio, 4.0)),
            Rounding::same(2.0),
            color,
        );
        ui.label(
            RichText::new(strength_label(score))
                .size(10.0)
                .color(TEXT_3),
        );
    });
}

pub fn render_generator(app: &mut App, ctx: &egui::Context) {
    let Some(mut gen) = app.generator.take() else {
        return;
    };
    let mut close = false;
    let mut keep = true;
    let mut use_password: Option<String> = None;
    let mut copy_password: Option<String> = None;

    egui::Window::new("generator")
        .id(egui::Id::new("generator"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .min_width(440.0)
        .max_width(440.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, 20.0))
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::none()
                .fill(SURFACE_1)
                .stroke(Stroke::new(1.0, BORDER_2))
                .rounding(Rounding::same(12.0))
                .shadow(egui::epaint::Shadow {
                    offset: Vec2::new(0.0, 14.0),
                    blur: 40.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(48),
                })
                .inner_margin(Margin::same(20.0)),
        )
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.horizontal(|ui| {
                crate::icons::icon(ui, Icon::Key, 18.0, BRAND_600);
                ui.label(RichText::new("密码生成器").size(16.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::X, "关闭", true).activated {
                        close = true;
                    }
                });
            });
            ui.add_space(10.0);
            widgets::hsep(ui);
            ui.add_space(12.0);

            egui::Frame::none()
                .fill(SURFACE_2)
                .stroke(Stroke::new(1.0, BORDER_1))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(12.0, 12.0))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&gen.preview)
                                .size(15.0)
                                .monospace()
                                .color(TEXT_1),
                        )
                        .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
            ui.add_space(8.0);
            strength_meter(ui, estimate_strength(&gen.preview));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("长度").size(12.0).color(TEXT_2));
                let mut len = gen.opts.length as u32;
                if ui
                    .add(
                        egui::Slider::new(&mut len, MIN_LENGTH as u32..=MAX_LENGTH as u32)
                            .show_value(true),
                    )
                    .changed()
                {
                    gen.opts.length = len as usize;
                    regenerate(&mut gen);
                }
                ui.label(
                    RichText::new(format!("{} 个字符", gen.opts.length))
                        .size(11.0)
                        .color(TEXT_3),
                );
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for (label, field) in [
                    ("小写 a–z", 0),
                    ("大写 A–Z", 1),
                    ("数字 0–9", 2),
                    ("符号 !@#", 3),
                ] {
                    let mut checked = match field {
                        0 => gen.opts.lowercase,
                        1 => gen.opts.uppercase,
                        2 => gen.opts.digits,
                        _ => gen.opts.symbols,
                    };
                    if ui
                        .checkbox(&mut checked, RichText::new(label).size(12.0))
                        .changed()
                    {
                        match field {
                            0 => gen.opts.lowercase = checked,
                            1 => gen.opts.uppercase = checked,
                            2 => gen.opts.digits = checked,
                            _ => gen.opts.symbols = checked,
                        }
                        regenerate(&mut gen);
                    }
                }
            });
            ui.add_space(4.0);
            if ui
                .checkbox(
                    &mut gen.opts.exclude_ambiguous,
                    RichText::new("排除易混字符 0 O 1 l I").size(12.0),
                )
                .changed()
            {
                regenerate(&mut gen);
            }
            if !gen.error.is_empty() {
                ui.add_space(8.0);
                widgets::notice(ui, NoticeKind::Danger, &gen.error);
            }
            ui.add_space(14.0);
            widgets::hsep(ui);
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let action_label = match gen.source {
                    GeneratorSource::AccountForm => "使用此密码",
                    GeneratorSource::Standalone => "复制并关闭",
                };
                if widgets::button(ui, action_label, BtnKind::Primary, true, 104.0).clicked() {
                    match gen.source {
                        GeneratorSource::AccountForm => {
                            use_password = Some(gen.preview.clone());
                            keep = false;
                        }
                        GeneratorSource::Standalone => {
                            copy_password = Some(gen.preview.clone());
                            keep = false;
                        }
                    }
                }
                if widgets::button(ui, "重新生成", BtnKind::Secondary, true, 88.0).clicked() {
                    regenerate(&mut gen);
                }
            });
        });

    if let Some(pw) = use_password {
        if let Some(Dialog::AccountForm {
            password, dirty, ..
        }) = app.dialog.as_mut()
        {
            *password = pw;
            *dirty = true;
        }
    }
    if let Some(pw) = copy_password {
        match crate::platform::clipboard_set_secure(&pw) {
            Ok(()) => {
                let seconds = app.clipboard_seconds();
                app.clipboard = Some(stillvault_core::clipboard::ClipboardGuard::new(
                    stillvault_core::clipboard::ClipLabel::Password,
                    &pw,
                    seconds,
                    crate::platform::now_ms(),
                ));
                app.add_toast(
                    if seconds == 0 {
                        "密码已复制（未启用自动清除）".to_string()
                    } else {
                        format!("密码已复制，{} 秒后自动清除", seconds)
                    },
                    ToastKind::Success,
                );
            }
            Err(e) => app.add_toast(e, ToastKind::Danger),
        }
    }
    if keep && !close {
        app.generator = Some(gen);
    } else if close {
        app.generator = None;
    }
}

fn regenerate(gen: &mut crate::app::GeneratorState) {
    match stillvault_core::generator::generate(&gen.opts) {
        Ok(p) => {
            gen.preview = p;
            gen.error.clear();
        }
        Err(e) => gen.error = e.to_string(),
    }
}
