use uuid::Uuid;

use crate::model::{SystemType, Vault};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchScope {
    All,
    System,
    Environment,
    Account,
}

impl SearchScope {
    pub fn label(self) -> &'static str {
        match self {
            SearchScope::All => "全部",
            SearchScope::System => "系统",
            SearchScope::Environment => "环境",
            SearchScope::Account => "账号",
        }
    }
    pub fn all() -> &'static [SearchScope] {
        &[
            SearchScope::All,
            SearchScope::System,
            SearchScope::Environment,
            SearchScope::Account,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    System,
    Environment,
    Account,
}

/// 字符索引区间（左闭右开），界面据此绘制高亮。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Highlight {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub kind: HitKind,
    pub system_id: Uuid,
    pub environment_id: Option<Uuid>,
    pub account_id: Option<Uuid>,
    pub title: String,
    pub subtitle: String,
    pub field_label: &'static str,
    pub snippet: String,
    pub highlights: Vec<Highlight>,
}

#[derive(Clone, Debug)]
pub struct SearchGroup {
    pub system_id: Uuid,
    pub system_name: String,
    pub system_type: SystemType,
    pub hits: Vec<SearchHit>,
}

#[derive(Clone, Debug, Default)]
pub struct SearchResults {
    pub query: String,
    pub groups: Vec<SearchGroup>,
    pub total: usize,
}

impl SearchResults {
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }
}

fn lower_chars(s: &str) -> (Vec<char>, Vec<usize>) {
    let mut out = Vec::new();
    let mut map = Vec::new();
    for (idx, ch) in s.chars().enumerate() {
        for lc in ch.to_lowercase() {
            out.push(lc);
            map.push(idx);
        }
    }
    (out, map)
}

fn find_ranges(haystack: &str, needle: &[char]) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let (hay, map) = lower_chars(haystack);
    let mut ranges = Vec::new();
    let mut i = 0usize;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == *needle {
            ranges.push((map[i], map[i + needle.len() - 1] + 1));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    ranges
}

fn to_highlights(ranges: &[(usize, usize)]) -> Vec<Highlight> {
    ranges
        .iter()
        .map(|(s, e)| Highlight {
            start: *s,
            end: *e,
        })
        .collect()
}

fn make_snippet(text: &str, ranges: &[(usize, usize)]) -> (String, Vec<Highlight>) {
    if ranges.is_empty() {
        return (text.chars().take(80).collect(), Vec::new());
    }
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = ranges[0];
    let context = 24usize;
    let from = start.saturating_sub(context);
    let to = (end + context).min(chars.len());
    let mut snippet: String = chars[from..to].iter().collect();
    if from > 0 {
        snippet.insert(0, '…');
    }
    if to < chars.len() {
        snippet.push('…');
    }
    let prefix = if from > 0 { 1 } else { 0 };
    let adjusted: Vec<Highlight> = ranges
        .iter()
        .filter(|(s, e)| *s >= from && *e <= to)
        .map(|(s, e)| Highlight {
            start: (s - from) + prefix,
            end: (e - from) + prefix,
        })
        .collect();
    (snippet, adjusted)
}

fn matches(text: &str, needle: &[char]) -> Vec<(usize, usize)> {
    find_ranges(text, needle)
}

/// 搜索系统名/备注、环境名/主机/备注、账号用户名/地址/备注/角色。
/// 密码密文不参与搜索：函数签名即无法访问明文密码。
pub fn search(vault: &Vault, query: &str, scope: SearchScope) -> SearchResults {
    let query = query.trim();
    let mut results = SearchResults {
        query: query.to_string(),
        ..Default::default()
    };
    if query.is_empty() {
        return results;
    }
    let needle: Vec<char> = query.to_lowercase().chars().collect();
    for system in &vault.systems {
        let mut hits = Vec::new();
        if matches!(scope, SearchScope::All | SearchScope::System) {
            for (field, label) in [
                (&system.name, "系统名称"),
                (&system.notes, "系统备注"),
            ] {
                let ranges = matches(field, &needle);
                if !ranges.is_empty() {
                    let (snippet, highlights) = make_snippet(field, &ranges);
                    hits.push(SearchHit {
                        kind: HitKind::System,
                        system_id: system.id,
                        environment_id: None,
                        account_id: None,
                        title: system.name.clone(),
                        subtitle: format!(
                            "{} · {} 个环境",
                            system.system_type.label(),
                            system.environments.len()
                        ),
                        field_label: label,
                        snippet,
                        highlights,
                    });
                    break;
                }
            }
        }
        if matches!(scope, SearchScope::All | SearchScope::Environment) {
            for env in &system.environments {
                for (field, label) in [
                    (&env.name, "环境名称"),
                    (&env.host, "主机/地址"),
                    (&env.notes, "环境备注"),
                ] {
                    let ranges = matches(field, &needle);
                    if !ranges.is_empty() {
                        let (snippet, highlights) = make_snippet(field, &ranges);
                        hits.push(SearchHit {
                            kind: HitKind::Environment,
                            system_id: system.id,
                            environment_id: Some(env.id),
                            account_id: None,
                            title: format!("{} · {}", system.name, env.name),
                            subtitle: if env.host.is_empty() {
                                format!("{} 个账号", env.accounts.len())
                            } else {
                                env.host.clone()
                            },
                            field_label: label,
                            snippet,
                            highlights,
                        });
                        break;
                    }
                }
            }
        }
        if matches!(scope, SearchScope::All | SearchScope::Account) {
            for env in &system.environments {
                for account in &env.accounts {
                    for (field, label) in [
                        (&account.username, "用户名"),
                        (&account.url, "地址"),
                        (&account.notes, "账号备注"),
                        (&account.role, "角色/用途"),
                    ] {
                        let ranges = matches(field, &needle);
                        if !ranges.is_empty() {
                            let (snippet, highlights) = make_snippet(field, &ranges);
                            hits.push(SearchHit {
                                kind: HitKind::Account,
                                system_id: system.id,
                                environment_id: Some(env.id),
                                account_id: Some(account.id),
                                title: account.username.clone(),
                                subtitle: format!("{} › {}", system.name, env.name),
                                field_label: label,
                                snippet,
                                highlights,
                            });
                            break;
                        }
                    }
                }
            }
        }
        if !hits.is_empty() {
            results.total += hits.len();
            results.groups.push(SearchGroup {
                system_id: system.id,
                system_name: system.name.clone(),
                system_type: system.system_type,
                hits,
            });
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Account, EnvPreset, Environment, System, Vault};
    use crate::secrets::SealedSecret;

    fn account(username: &str, url: &str, notes: &str, role: &str) -> Account {
        Account {
            id: Uuid::new_v4(),
            username: username.into(),
            role: role.into(),
            service_name: String::new(),
            password: SealedSecret::dummy(),
            url: url.into(),
            port: None,
            notes: notes.into(),
            strength: 3,
            password_updated_at: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    fn demo_vault() -> Vault {
        let mut v = Vault::new("库", 0);
        v.systems.push(System {
            id: Uuid::new_v4(),
            name: "订单库 MySQL".into(),
            system_type: SystemType::Database,
            notes: "核心交易库，生产账号禁止本地联调".into(),
            sort_order: 1,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: Uuid::new_v4(),
                name: "生产".into(),
                preset: EnvPreset::Production,
                host: "db-prod.orders.internal:3306".into(),
                notes: "仅内网白名单可连".into(),
                sort_order: 1,
                accounts: vec![
                    account(
                        "app_rw",
                        "db-prod.orders.internal",
                        "订单服务专用",
                        "应用读写",
                    ),
                    account("app_ro", "db-prod.orders.internal", "报表只读", "只读"),
                ],
            }],
        });
        v.systems.push(System {
            id: Uuid::new_v4(),
            name: "企业 GitLab".into(),
            system_type: SystemType::Website,
            notes: "内部代码托管".into(),
            sort_order: 2,
            created_at: 0,
            updated_at: 0,
            environments: vec![Environment {
                id: Uuid::new_v4(),
                name: "开发".into(),
                preset: EnvPreset::Development,
                host: "https://git.internal".into(),
                notes: String::new(),
                sort_order: 1,
                accounts: vec![account("zhangwei", "https://git.internal", "", "开发者")],
            }],
        });
        v
    }

    #[test]
    fn empty_query_returns_nothing() {
        let r = search(&demo_vault(), "   ", SearchScope::All);
        assert!(r.is_empty());
        assert!(r.groups.is_empty());
    }

    #[test]
    fn finds_all_documented_fields() {
        let v = demo_vault();
        for (q, kind) in [
            ("订单库", HitKind::System),
            ("核心交易", HitKind::System),
            ("生产", HitKind::Environment),
            ("whitelist", HitKind::Account), // 不应命中
            ("白名单", HitKind::Environment),
            ("app_rw", HitKind::Account),
            ("orders.internal", HitKind::Account),
            ("订单服务", HitKind::Account),
            ("应用读写", HitKind::Account),
        ] {
            let r = search(&v, q, SearchScope::All);
            if q == "whitelist" {
                assert!(r.is_empty());
            } else {
                assert!(!r.is_empty(), "关键词 {} 未命中", q);
                assert!(
                    r.groups.iter().any(|g| g.hits.iter().any(|h| h.kind == kind)),
                    "关键词 {} 未命中类型 {:?}",
                    q,
                    kind
                );
            }
        }
    }

    #[test]
    fn search_is_case_insensitive_and_highlights() {
        let v = demo_vault();
        let r = search(&v, "APP_RW", SearchScope::Account);
        assert_eq!(r.total, 1);
        let hit = &r.groups[0].hits[0];
        assert_eq!(hit.field_label, "用户名");
        assert!(!hit.highlights.is_empty());
        assert!(hit.highlights[0].end <= hit.snippet.chars().count());
    }

    #[test]
    fn results_are_grouped_by_system() {
        let v = demo_vault();
        let r = search(&v, "internal", SearchScope::All);
        assert!(r.groups.len() >= 2);
        for g in &r.groups {
            assert!(!g.hits.is_empty());
        }
    }

    #[test]
    fn scope_limits_results() {
        let v = demo_vault();
        let sys = search(&v, "订单库", SearchScope::System);
        assert!(sys.total > 0);
        let acc = search(&v, "订单库", SearchScope::Account);
        assert_eq!(acc.total, 0);
        let env = search(&v, "生产", SearchScope::Environment);
        assert!(env.groups.iter().all(|g| g.hits.iter().all(|h| h.kind == HitKind::Environment)));
        let acc2 = search(&v, "app_rw", SearchScope::Account);
        assert_eq!(acc2.total, 1);
        let sys2 = search(&v, "app_rw", SearchScope::System);
        assert_eq!(sys2.total, 0);
    }

    #[test]
    fn passwords_are_never_searchable() {
        // 密码密文本身也不应出现在结果中；搜索函数无法解密密码。
        let v = demo_vault();
        let r = search(&v, "dummy", SearchScope::All);
        assert!(r.is_empty());
    }

    #[test]
    fn handles_two_thousand_accounts_within_budget() {
        let mut v = Vault::new("大库", 0);
        for s in 0..500 {
            let mut system = System {
                id: Uuid::new_v4(),
                name: format!("业务系统 {:03}", s),
                system_type: SystemType::Website,
                notes: "批量生成的测试数据".into(),
                sort_order: s,
                created_at: 0,
                updated_at: 0,
                environments: vec![],
            };
            for e in 0..4 {
                let mut env = Environment {
                    id: Uuid::new_v4(),
                    name: format!("环境{}", e),
                    preset: EnvPreset::Custom,
                    host: format!("host-{}-{}.internal", s, e),
                    notes: String::new(),
                    sort_order: e,
                    accounts: vec![],
                };
                for a in 0..1 {
                    env.accounts.push(account(
                        &format!("user_{}_{}", e, a),
                        "host.internal",
                        "批量账号备注",
                        "角色",
                    ));
                }
                system.environments.push(env);
            }
            v.systems.push(system);
        }
        assert_eq!(v.counts().accounts, 2000);
        let start = std::time::Instant::now();
        let r = search(&v, "user_2", SearchScope::All);
        let elapsed = start.elapsed();
        assert_eq!(r.total, 500);
        assert!(
            elapsed.as_millis() < 100,
            "搜索耗时 {} ms 超过预算",
            elapsed.as_millis()
        );
    }

    #[test]
    fn lower_mapping_handles_non_ascii() {
        let v = demo_vault();
        let r = search(&v, "ＧＩＴ", SearchScope::All); // 全角不应命中 ASCII
        assert!(r.is_empty());
        let r2 = search(&v, "gitlab", SearchScope::System);
        assert_eq!(r2.total, 1);
    }
}
