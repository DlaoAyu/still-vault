use std::collections::HashSet;

use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::{Result, VaultError};
use crate::generator::estimate_strength;
use crate::model::{
    now_unix, Account, EnvPreset, Environment, System, SystemType, Vault, MAX_ACCOUNT_NOTES,
    MAX_ENV_NAME, MAX_HOST, MAX_PASSWORD, MAX_ROLE, MAX_SYSTEM_NAME, MAX_USERNAME,
};
use crate::secrets::seal_password;

pub const PREVIEW_ROWS: usize = 20;
const MAX_ROWS: usize = 100_000;

#[derive(Clone, Debug)]
pub struct CsvRow {
    /// CSV 中的物理起始行号（1 基，含表头）。
    pub line: usize,
    pub cells: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CsvDocument {
    pub headers: Vec<String>,
    pub rows: Vec<CsvRow>,
    pub encoding: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColumnMapping {
    pub system: Option<usize>,
    pub environment: Option<usize>,
    pub username: Option<usize>,
    pub password: Option<usize>,
    pub url: Option<usize>,
    pub port: Option<usize>,
    pub notes: Option<usize>,
    pub role: Option<usize>,
}

impl ColumnMapping {
    pub fn validate(&self, hierarchical: bool) -> Result<()> {
        if hierarchical && self.system.is_none() {
            return Err(VaultError::Validation("请指定「系统」列".into()));
        }
        if hierarchical && self.environment.is_none() {
            return Err(VaultError::Validation("请指定「环境」列".into()));
        }
        if self.username.is_none() {
            return Err(VaultError::Validation("请指定「用户名」列".into()));
        }
        if self.password.is_none() {
            return Err(VaultError::Validation("请指定「密码」列".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuplicatePolicy {
    Skip,
    Overwrite,
    CreateNew,
}

impl DuplicatePolicy {
    pub fn label(self) -> &'static str {
        match self {
            DuplicatePolicy::Skip => "跳过重复项",
            DuplicatePolicy::Overwrite => "覆盖已有密码",
            DuplicatePolicy::CreateNew => "仍然新建账号",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportTarget {
    /// 按 CSV 中的系统/环境列建立层级。
    CsvHierarchy,
    /// 全部放入指定环境。
    Fixed {
        system_id: Uuid,
        environment_id: Uuid,
    },
}

#[derive(Clone, Debug)]
pub struct ImportOptions {
    pub mapping: ColumnMapping,
    pub duplicate_policy: DuplicatePolicy,
    pub target: ImportTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowIssue {
    pub line: usize,
    pub reason: String,
}

#[derive(Debug)]
pub struct PlannedRow {
    pub line: usize,
    pub system_name: String,
    pub environment_name: String,
    pub username: String,
    pub password: Zeroizing<String>,
    pub url: String,
    pub port: Option<u16>,
    pub notes: String,
    pub role: String,
    pub duplicate: bool,
}

#[derive(Debug, Default)]
pub struct ImportPlan {
    pub rows: Vec<PlannedRow>,
    pub errors: Vec<RowIssue>,
    pub duplicate_count: usize,
    pub systems_to_create: Vec<String>,
    pub environments_to_create: Vec<String>,
}

impl ImportPlan {
    pub fn valid_count(&self) -> usize {
        self.rows.len()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportResult {
    pub added_systems: usize,
    pub added_environments: usize,
    pub added_accounts: usize,
    pub updated_accounts: usize,
    pub skipped_duplicates: usize,
    pub errors: Vec<RowIssue>,
}

impl ImportResult {
    pub fn total_changed(&self) -> usize {
        self.added_accounts + self.updated_accounts
    }
}

pub fn decode_text(bytes: &[u8]) -> Result<(String, &'static str)> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let s = std::str::from_utf8(&bytes[3..])
            .map_err(|_| VaultError::Csv("文件声明为 UTF-8 但内容无效".into()))?;
        return Ok((s.to_string(), "UTF-8"));
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let le = bytes.starts_with(&[0xFF, 0xFE]);
        let body = &bytes[2..];
        if body.len() % 2 != 0 {
            return Err(VaultError::Csv("UTF-16 文件长度异常".into()));
        }
        let units: Vec<u16> = body
            .chunks_exact(2)
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        let s = String::from_utf16(&units)
            .map_err(|_| VaultError::Csv("UTF-16 解码失败".into()))?;
        return Ok((s, "UTF-16"));
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok((s.to_string(), "UTF-8"));
    }
    let (cow, _, had_errors) = encoding_rs::GB18030.decode(bytes);
    if had_errors {
        return Err(VaultError::Csv(
            "无法识别文件编码（支持 UTF-8 / UTF-16 / GBK）".into(),
        ));
    }
    Ok((cow.into_owned(), "GBK/GB18030"))
}

pub fn parse_bytes(bytes: &[u8]) -> Result<CsvDocument> {
    let (text, encoding) = decode_text(bytes)?;
    parse_text(&text, encoding)
}

pub fn parse_text(text: &str, encoding: &'static str) -> Result<CsvDocument> {
    let mut rows: Vec<CsvRow> = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut line = 1usize;
    let mut row_start = 1usize;
    let mut chars = text.chars().peekable();

    let mut end_row = |fields: &mut Vec<String>, field: &mut String, rows: &mut Vec<CsvRow>, line: usize| {
        fields.push(std::mem::take(field));
        let empty = fields.iter().all(|c| c.trim().is_empty());
        if !empty {
            rows.push(CsvRow {
                line,
                cells: std::mem::take(fields),
            });
        } else {
            fields.clear();
        }
    };

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
                field.push('\n');
                line += 1;
            } else {
                if c == '\n' {
                    line += 1;
                }
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.trim().is_empty() => {
                field.clear();
                in_quotes = true;
            }
            ',' => fields.push(std::mem::take(&mut field)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                end_row(&mut fields, &mut field, &mut rows, row_start);
                line += 1;
                row_start = line;
            }
            '\n' => {
                end_row(&mut fields, &mut field, &mut rows, row_start);
                line += 1;
                row_start = line;
            }
            _ => field.push(c),
        }
        if rows.len() > MAX_ROWS {
            return Err(VaultError::Csv("CSV 行数超过上限".into()));
        }
        if field.len() > 100_000 {
            return Err(VaultError::Csv("单个字段超过 100000 字符".into()));
        }
    }
    if in_quotes {
        return Err(VaultError::Csv("存在未闭合的引号".into()));
    }
    if !field.is_empty() || !fields.is_empty() {
        end_row(&mut fields, &mut field, &mut rows, row_start);
    }
    if rows.is_empty() {
        return Err(VaultError::Csv("文件为空或没有可导入的数据行".into()));
    }
    let header_row = rows.remove(0);
    let headers = header_row
        .cells
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    Ok(CsvDocument {
        headers,
        rows,
        encoding,
    })
}

fn normalized(header: &str) -> String {
    header
        .trim()
        .to_lowercase()
        .replace([' ', '_', '-', '　'], "")
}

pub fn auto_map(headers: &[String]) -> ColumnMapping {
    let mut mapping = ColumnMapping::default();
    for (idx, header) in headers.iter().enumerate() {
        let h = normalized(header);
        let assign = |slot: &mut Option<usize>| {
            if slot.is_none() {
                *slot = Some(idx);
            }
        };
        match h.as_str() {
            "系统" | "系统名称" | "系统名" | "system" | "systemname" | "应用" | "软件" => {
                assign(&mut mapping.system)
            }
            "环境" | "环境名称" | "环境名" | "environment" | "env" | "envname" => {
                assign(&mut mapping.environment)
            }
            "用户名" | "账号" | "账户" | "登录名" | "username" | "user" | "login"
            | "account" => assign(&mut mapping.username),
            "密码" | "口令" | "password" | "pass" | "pwd" => assign(&mut mapping.password),
            "地址" | "网址" | "主机" | "url" | "host" | "hostname" | "地址/主机" => {
                assign(&mut mapping.url)
            }
            "端口" | "port" => assign(&mut mapping.port),
            "备注" | "说明" | "notes" | "note" | "remark" | "comment" => {
                assign(&mut mapping.notes)
            }
            "角色" | "用途" | "role" | "title" | "用途/角色" => assign(&mut mapping.role),
            _ => {}
        }
    }
    mapping
}

fn cell<'a>(row: &'a CsvRow, index: Option<usize>) -> &'a str {
    index
        .and_then(|i| row.cells.get(i))
        .map(|s| s.as_str())
        .unwrap_or("")
}

fn push_error(errors: &mut Vec<RowIssue>, line: usize, reason: impl Into<String>) {
    errors.push(RowIssue {
        line,
        reason: reason.into(),
    });
}

fn validate_len(
    field: &str,
    value: &str,
    max: usize,
    line: usize,
    errors: &mut Vec<RowIssue>,
) -> bool {
    if value.chars().count() > max {
        push_error(
            errors,
            line,
            format!("{}超过上限 {} 个字符", field, max),
        );
        false
    } else {
        true
    }
}

/// 生成导入计划：逐行校验、解析重复项，不修改密码库。
pub fn plan(vault: &Vault, doc: &CsvDocument, options: &ImportOptions) -> Result<ImportPlan> {
    let hierarchical = matches!(options.target, ImportTarget::CsvHierarchy);
    options.mapping.validate(hierarchical)?;
    if let ImportTarget::Fixed {
        system_id,
        environment_id,
    } = &options.target
    {
        let system = vault
            .find_system(*system_id)
            .ok_or_else(|| VaultError::NotFound("目标系统".into()))?;
        if !system.environments.iter().any(|e| e.id == *environment_id) {
            return Err(VaultError::NotFound("目标环境".into()));
        }
    }
    let mut plan = ImportPlan::default();
    let mut seen_systems: HashSet<String> = HashSet::new();
    let mut seen_envs: HashSet<String> = HashSet::new();

    for row in &doc.rows {
        let mut row_errors: Vec<RowIssue> = Vec::new();
        let system_name = cell(row, options.mapping.system).trim().to_string();
        let env_name = cell(row, options.mapping.environment).trim().to_string();
        let username = cell(row, options.mapping.username).trim().to_string();
        let password = cell(row, options.mapping.password).to_string();
        let url = cell(row, options.mapping.url).trim().to_string();
        let port_text = cell(row, options.mapping.port).trim().to_string();
        let notes = cell(row, options.mapping.notes).to_string();
        let role = cell(row, options.mapping.role).trim().to_string();

        if hierarchical {
            if system_name.is_empty() {
                push_error(&mut row_errors, row.line, "系统名为空");
            } else {
                validate_len(
                    "系统名",
                    &system_name,
                    MAX_SYSTEM_NAME,
                    row.line,
                    &mut row_errors,
                );
            }
            if env_name.is_empty() {
                push_error(&mut row_errors, row.line, "环境名为空");
            } else {
                validate_len(
                    "环境名",
                    &env_name,
                    MAX_ENV_NAME,
                    row.line,
                    &mut row_errors,
                );
            }
        }
        if username.is_empty() {
            push_error(&mut row_errors, row.line, "用户名为空");
        } else {
            validate_len(
                "用户名",
                &username,
                MAX_USERNAME,
                row.line,
                &mut row_errors,
            );
        }
        if password.is_empty() {
            push_error(&mut row_errors, row.line, "密码为空");
        } else if password.chars().count() > MAX_PASSWORD {
            push_error(&mut row_errors, row.line, "密码超过 4096 个字符");
        }
        validate_len("地址", &url, MAX_HOST, row.line, &mut row_errors);
        validate_len("备注", &notes, MAX_ACCOUNT_NOTES, row.line, &mut row_errors);
        validate_len("角色", &role, MAX_ROLE, row.line, &mut row_errors);

        let port = if port_text.is_empty() {
            None
        } else {
            match port_text.parse::<u32>() {
                Ok(v) if (1..=65535).contains(&v) => Some(v as u16),
                _ => {
                    push_error(&mut row_errors, row.line, "端口必须是 1–65535 之间的整数");
                    None
                }
            }
        };

        if !row_errors.is_empty() {
            plan.errors.extend(row_errors);
            continue;
        }

        // 解析重复
        let (target_system, target_env) = match &options.target {
            ImportTarget::Fixed {
                system_id,
                environment_id,
            } => (Some(*system_id), Some(*environment_id)),
            ImportTarget::CsvHierarchy => {
                let sys = vault
                    .systems
                    .iter()
                    .find(|s| s.name.trim() == system_name);
                let env = sys.and_then(|s| {
                    s.environments
                        .iter()
                        .find(|e| e.name.trim().to_lowercase() == env_name.to_lowercase())
                });
                (sys.map(|s| s.id), env.map(|e| e.id))
            }
        };
        let duplicate = target_env.is_some_and(|env_id| {
            vault
                .find_environment(env_id)
                .map(|(_, e)| {
                    e.accounts
                        .iter()
                        .any(|a| a.username.trim().to_lowercase() == username.to_lowercase())
                })
                .unwrap_or(false)
        });

        if duplicate {
            plan.duplicate_count += 1;
        }

        if hierarchical {
            let sys_name_key = system_name.clone();
            let env_key = format!(
                "{}\u{1f}{}",
                system_name.to_lowercase(),
                env_name.to_lowercase()
            );
            if !vault.systems.iter().any(|s| s.name.trim() == system_name)
                && seen_systems.insert(sys_name_key.clone())
            {
                plan.systems_to_create.push(sys_name_key);
            }
            if !vault.systems.iter().any(|s| {
                s.name.trim() == system_name
                    && s.environments
                        .iter()
                        .any(|e| e.name.trim().to_lowercase() == env_name.to_lowercase())
            }) && seen_envs.insert(env_key)
            {
                plan.environments_to_create.push(format!(
                    "{} · {}",
                    system_name, env_name
                ));
            }
        }

        plan.rows.push(PlannedRow {
            line: row.line,
            system_name,
            environment_name: env_name,
            username,
            password: Zeroizing::new(password),
            url,
            port,
            notes,
            role,
            duplicate,
        });
    }
    Ok(plan)
}

/// 应用导入计划。所有写入只发生在内存中，调用方随后原子保存加密库。
pub fn apply(
    vault: &mut Vault,
    dek: &[u8; 32],
    plan: ImportPlan,
    options: &ImportOptions,
    now: i64,
) -> Result<ImportResult> {
    let mut result = ImportResult {
        errors: plan.errors.clone(),
        ..Default::default()
    };
    for row in plan.rows {
        let (sys_id, env_id) = match &options.target {
            ImportTarget::Fixed {
                system_id,
                environment_id,
            } => (*system_id, *environment_id),
            ImportTarget::CsvHierarchy => {
                let sys_pos = match vault
                    .systems
                    .iter()
                    .position(|s| s.name.trim() == row.system_name.trim())
                {
                    Some(i) => i,
                    None => {
                        let order = vault.next_system_order();
                        vault.systems.push(System {
                            id: Uuid::new_v4(),
                            name: row.system_name.clone(),
                            system_type: SystemType::Other,
                            notes: String::new(),
                            sort_order: order,
                            created_at: now,
                            updated_at: now,
                            environments: Vec::new(),
                        });
                        result.added_systems += 1;
                        vault.systems.len() - 1
                    }
                };
                let env_pos = match vault.systems[sys_pos]
                    .environments
                    .iter()
                    .position(|e| {
                        e.name.trim().to_lowercase() == row.environment_name.trim().to_lowercase()
                    }) {
                    Some(i) => i,
                    None => {
                        let order = vault.systems[sys_pos]
                            .environments
                            .iter()
                            .map(|e| e.sort_order)
                            .max()
                            .unwrap_or(0)
                            + 1;
                        vault.systems[sys_pos].environments.push(Environment {
                            id: Uuid::new_v4(),
                            name: row.environment_name.clone(),
                            preset: preset_for_name(&row.environment_name),
                            host: String::new(),
                            notes: String::new(),
                            sort_order: order,
                            accounts: Vec::new(),
                        });
                        result.added_environments += 1;
                        vault.systems[sys_pos].environments.len() - 1
                    }
                };
                (
                    vault.systems[sys_pos].id,
                    vault.systems[sys_pos].environments[env_pos].id,
                )
            }
        };

        let env = vault
            .find_environment_mut(env_id)
            .ok_or_else(|| VaultError::NotFound("目标环境".into()))?;
        let _ = sys_id;
        let existing = env.accounts.iter().position(|a| {
            a.username.trim().to_lowercase() == row.username.trim().to_lowercase()
        });
        if let Some(pos) = existing {
            match options.duplicate_policy {
                DuplicatePolicy::Skip => {
                    result.skipped_duplicates += 1;
                    continue;
                }
                DuplicatePolicy::Overwrite => {
                    let account = &mut env.accounts[pos];
                    account.password = seal_password(dek, account.id, &row.password)?;
                    account.password_updated_at = now;
                    account.updated_at = now;
                    account.strength = estimate_strength(&row.password);
                    account.url = row.url;
                    account.port = row.port;
                    account.notes = row.notes;
                    account.role = row.role;
                    result.updated_accounts += 1;
                    continue;
                }
                DuplicatePolicy::CreateNew => {}
            }
        }
        let id = Uuid::new_v4();
        let sealed = seal_password(dek, id, &row.password)?;
        env.accounts.push(Account {
            id,
            username: row.username,
            role: row.role,
            service_name: String::new(),
            password: sealed,
            url: row.url,
            port: row.port,
            notes: row.notes,
            strength: estimate_strength(&row.password),
            password_updated_at: now,
            created_at: now,
            updated_at: now,
        });
        result.added_accounts += 1;
    }
    vault.updated_at = now;
    vault.validate()?;
    Ok(result)
}

fn preset_for_name(name: &str) -> EnvPreset {
    match name.trim() {
        "生产" => EnvPreset::Production,
        "测试" => EnvPreset::Test,
        "开发" => EnvPreset::Development,
        "预发" => EnvPreset::Staging,
        _ => EnvPreset::Custom,
    }
}

/// 供界面「显示模板」使用，不含任何真实凭据。
pub fn template_csv() -> &'static str {
    "系统,环境,用户名,密码,地址,端口,备注,角色\n订单库 MySQL,生产,app_rw,在此填写密码,db.internal,3306,示例备注,应用读写\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::estimate_strength;
    use crate::secrets::open_password;
    use std::time::Instant;

    const HEADER: &str = "系统,环境,用户名,密码,地址,端口,备注,角色\n";

    fn sample_vault() -> Vault {
        let mut v = Vault::new("库", 0);
        let sid = Uuid::new_v4();
        let eid = Uuid::new_v4();
        let aid = Uuid::new_v4();
        let dek = [7u8; 32];
        v.systems.push(System {
            id: sid,
            name: "订单库".into(),
            system_type: SystemType::Database,
            notes: String::new(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: eid,
                name: "生产".into(),
                preset: EnvPreset::Production,
                host: "db.internal".into(),
                notes: String::new(),
                sort_order: 1,
                accounts: vec![Account {
                    id: aid,
                    username: "app_rw".into(),
                    role: String::new(),
                    service_name: String::new(),
                    password: seal_password(&dek, aid, "old-secret").unwrap(),
                    url: String::new(),
                    port: None,
                    notes: String::new(),
                    strength: 2,
                    password_updated_at: 0,
                    created_at: 0,
                    updated_at: 0,
                }],
            }],
        });
        v
    }

    fn options_for(doc: &CsvDocument, policy: DuplicatePolicy) -> ImportOptions {
        ImportOptions {
            mapping: auto_map(&doc.headers),
            duplicate_policy: policy,
            target: ImportTarget::CsvHierarchy,
        }
    }

    #[test]
    fn auto_mapping_recognizes_chinese_headers() {
        let headers: Vec<String> = ["系统", "环境", "用户名", "密码", "地址", "端口", "备注", "角色"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let m = auto_map(&headers);
        assert_eq!(m.system, Some(0));
        assert_eq!(m.environment, Some(1));
        assert_eq!(m.username, Some(2));
        assert_eq!(m.password, Some(3));
        assert_eq!(m.url, Some(4));
        assert_eq!(m.port, Some(5));
        assert_eq!(m.notes, Some(6));
        assert_eq!(m.role, Some(7));
        assert!(m.validate(true).is_ok());
    }

    #[test]
    fn parse_quotes_commas_and_multiline_fields() {
        let text = format!(
            "{}\"订单,主库\",生产,\"app\",\"p\"\"ass\",db,3306,\"多行\n备注\",读写\n",
            HEADER
        );
        let doc = parse_text(&text, "UTF-8").unwrap();
        assert_eq!(doc.rows.len(), 1);
        let row = &doc.rows[0];
        assert_eq!(row.line, 2);
        assert_eq!(row.cells[0], "订单,主库");
        assert_eq!(row.cells[3], "p\"ass");
        assert_eq!(row.cells[6], "多行\n备注");
    }

    #[test]
    fn parse_crlf_and_skips_blank_lines() {
        let text = "系统,环境,用户名,密码\r\n\r\n订单库,生产,app,p1\r\n\r\n";
        let doc = parse_text(text, "UTF-8").unwrap();
        assert_eq!(doc.rows.len(), 1);
        assert_eq!(doc.rows[0].cells[3], "p1");
    }

    #[test]
    fn parse_gbk_encoded_file() {
        let text = "系统,环境,用户名,密码\n订单库,生产,运维,中文密码\n";
        let (encoded, _, had_errors) = encoding_rs::GBK.encode(text);
        assert!(!had_errors);
        let doc = parse_bytes(&encoded).unwrap();
        assert_eq!(doc.encoding, "GBK/GB18030");
        assert_eq!(doc.rows[0].cells[3], "中文密码");
    }

    #[test]
    fn rejects_unclosed_quote() {
        let text = "系统,环境,用户名,密码\n\"订单库,生产,app,p1\n";
        assert!(parse_text(text, "UTF-8").is_err());
    }

    #[test]
    fn plan_reports_row_errors_with_line_numbers() {
        let text = format!(
            "{}订单库,生产,,pw1\n订单库,,user2,pw2\n订单库,生产,user3,\n订单库,生产,user4,pw4,,abc\n",
            HEADER
        );
        let doc = parse_text(&text, "UTF-8").unwrap();
        let v = sample_vault();
        let plan = plan(&v, &doc, &options_for(&doc, DuplicatePolicy::Skip)).unwrap();
        assert_eq!(plan.errors.len(), 4);
        assert_eq!(plan.errors[0].line, 2);
        assert!(plan.errors[0].reason.contains("用户名为空"));
        assert_eq!(plan.errors[1].line, 3);
        assert!(plan.errors[1].reason.contains("环境名为空"));
        assert!(plan.errors[2].reason.contains("密码为空"));
        assert!(plan.errors[3].reason.contains("端口"));
        assert_eq!(plan.rows.len(), 0);
    }

    #[test]
    fn import_into_new_hierarchy_seals_passwords() {
        let text = format!(
            "{}新系统,测试,ops,new-secret,host.internal,2222,备注,运维\n",
            HEADER
        );
        let doc = parse_text(&text, "UTF-8").unwrap();
        let mut v = sample_vault();
        let dek = [7u8; 32];
        let opts = options_for(&doc, DuplicatePolicy::Skip);
        let p = plan(&v, &doc, &opts).unwrap();
        assert_eq!(p.systems_to_create, vec!["新系统".to_string()]);
        assert_eq!(p.environments_to_create.len(), 1);
        let result = apply(&mut v, &dek, p, &opts, 123).unwrap();
        assert_eq!(result.added_systems, 1);
        assert_eq!(result.added_environments, 1);
        assert_eq!(result.added_accounts, 1);
        let system = v.systems.iter().find(|s| s.name == "新系统").unwrap();
        assert_eq!(system.environments[0].preset, EnvPreset::Test);
        let acc = &system.environments[0].accounts[0];
        assert_eq!(acc.port, Some(2222));
        assert_eq!(
            open_password(&dek, acc.id, &acc.password).unwrap().as_str(),
            "new-secret"
        );
        assert_eq!(acc.strength, estimate_strength("new-secret"));
        v.validate().unwrap();
    }

    #[test]
    fn duplicate_policies_work() {
        let text = format!("{}订单库,生产,APP_RW,new-secret\n", HEADER);
        let doc = parse_text(&text, "UTF-8").unwrap();
        let dek = [7u8; 32];

        for policy in [DuplicatePolicy::Skip, DuplicatePolicy::Overwrite] {
            let mut v = sample_vault();
            let opts = options_for(&doc, policy);
            let p = plan(&v, &doc, &opts).unwrap();
            assert_eq!(p.duplicate_count, 1);
            let result = apply(&mut v, &dek, p, &opts, 50).unwrap();
            let acc = &v.systems[0].environments[0].accounts[0];
            match policy {
                DuplicatePolicy::Skip => {
                    assert_eq!(result.skipped_duplicates, 1);
                    assert_eq!(result.added_accounts, 0);
                    assert_eq!(
                        open_password(&dek, acc.id, &acc.password).unwrap().as_str(),
                        "old-secret"
                    );
                }
                DuplicatePolicy::Overwrite => {
                    assert_eq!(result.updated_accounts, 1);
                    assert_eq!(
                        open_password(&dek, acc.id, &acc.password).unwrap().as_str(),
                        "new-secret"
                    );
                }
                _ => unreachable!(),
            }
        }

        let mut v = sample_vault();
        let opts = options_for(&doc, DuplicatePolicy::CreateNew);
        let p = plan(&v, &doc, &opts).unwrap();
        let result = apply(&mut v, &dek, p, &opts, 50).unwrap();
        assert_eq!(result.added_accounts, 1);
        assert_eq!(v.systems[0].environments[0].accounts.len(), 2);
    }

    #[test]
    fn fixed_target_ignores_csv_hierarchy() {
        let text = "用户名,密码\nalice,p1\nbob,p2\n";
        let doc = parse_text(text, "UTF-8").unwrap();
        let mut v = sample_vault();
        let sid = v.systems[0].id;
        let eid = v.systems[0].environments[0].id;
        let opts = ImportOptions {
            mapping: auto_map(&doc.headers),
            duplicate_policy: DuplicatePolicy::Skip,
            target: ImportTarget::Fixed {
                system_id: sid,
                environment_id: eid,
            },
        };
        let p = plan(&v, &doc, &opts).unwrap();
        assert!(p.systems_to_create.is_empty());
        let result = apply(&mut v, &[7u8; 32], p, &opts, 1).unwrap();
        assert_eq!(result.added_accounts, 2);
        assert_eq!(v.systems[0].environments[0].accounts.len(), 3);
    }

    #[test]
    fn five_hundred_rows_import_quickly() {
        let mut text = String::from(HEADER);
        for i in 0..500 {
            text.push_str(&format!(
                "批量系统{},生产,user{},pass-{},host,5432,备注,\n",
                i % 20,
                i,
                i
            ));
        }
        let start = Instant::now();
        let doc = parse_text(&text, "UTF-8").unwrap();
        let mut v = Vault::new("库", 0);
        let opts = options_for(&doc, DuplicatePolicy::Skip);
        let p = plan(&v, &doc, &opts).unwrap();
        let result = apply(&mut v, &[7u8; 32], p, &opts, 1).unwrap();
        let elapsed = start.elapsed();
        assert_eq!(doc.rows.len(), 500);
        assert_eq!(result.added_accounts, 500);
        assert_eq!(result.added_systems, 20);
        assert!(elapsed.as_secs_f64() < 10.0, "导入耗时 {:?}", elapsed);
        v.validate().unwrap();
    }

    #[test]
    fn same_system_multiple_rows_does_not_duplicate_system() {
        let text = format!(
            "{}新库,生产,a,p1\n新库,生产,b,p2\n新库,测试,c,p3\n",
            HEADER
        );
        let doc = parse_text(&text, "UTF-8").unwrap();
        let mut v = Vault::new("库", 0);
        let opts = options_for(&doc, DuplicatePolicy::Skip);
        let p = plan(&v, &doc, &opts).unwrap();
        assert_eq!(p.systems_to_create.len(), 1);
        assert_eq!(p.environments_to_create.len(), 2);
        let result = apply(&mut v, &[7u8; 32], p, &opts, 1).unwrap();
        assert_eq!(result.added_systems, 1);
        assert_eq!(result.added_environments, 2);
        assert_eq!(v.systems.len(), 1);
        assert_eq!(v.systems[0].environments[0].accounts.len(), 2);
    }

    #[test]
    fn template_is_static_and_contains_no_secrets() {
        let t = template_csv();
        assert!(t.starts_with("系统,环境,用户名,密码"));
        assert!(t.contains("在此填写密码"));
    }
}
