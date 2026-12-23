use std::collections::HashSet;

use crate::crypto::random_bytes;
use crate::error::{Result, VaultError};

pub const MIN_LENGTH: usize = 12;
pub const MAX_LENGTH: usize = 64;
pub const DEFAULT_LENGTH: usize = 20;
pub const AMBIGUOUS_CHARS: &[char] = &['0', 'O', '1', 'l', 'I'];

const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{}:,.?/;~";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorOptions {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub exclude_ambiguous: bool,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            length: DEFAULT_LENGTH,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: true,
        }
    }
}

impl GeneratorOptions {
    pub fn validate(&self) -> Result<()> {
        if !(MIN_LENGTH..=MAX_LENGTH).contains(&self.length) {
            return Err(VaultError::Validation(format!(
                "密码长度必须在 {}–{} 之间",
                MIN_LENGTH, MAX_LENGTH
            )));
        }
        if !self.lowercase && !self.uppercase && !self.digits && !self.symbols {
            return Err(VaultError::Validation(
                "至少需要选择一类字符".to_string(),
            ));
        }
        Ok(())
    }

    fn classes(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.lowercase {
            out.push(LOWERCASE);
        }
        if self.uppercase {
            out.push(UPPERCASE);
        }
        if self.digits {
            out.push(DIGITS);
        }
        if self.symbols {
            out.push(SYMBOLS);
        }
        out.into_iter()
            .map(|set| {
                if self.exclude_ambiguous {
                    // 字符集是常量，过滤后返回静态字符串需要额外分配；
                    // 这里改为在取值时过滤，见 `filtered_pool`。
                    set
                } else {
                    set
                }
            })
            .collect()
    }
}

fn pool_for(opts: &GeneratorOptions) -> Vec<Vec<char>> {
    let mut pools: Vec<Vec<char>> = Vec::new();
    let selected = [
        (opts.lowercase, LOWERCASE),
        (opts.uppercase, UPPERCASE),
        (opts.digits, DIGITS),
        (opts.symbols, SYMBOLS),
    ];
    for (enabled, set) in selected {
        if !enabled {
            continue;
        }
        let chars: Vec<char> = set
            .chars()
            .filter(|c| !(opts.exclude_ambiguous && AMBIGUOUS_CHARS.contains(c)))
            .collect();
        if !chars.is_empty() {
            pools.push(chars);
        }
    }
    pools
}

fn random_below(n: usize) -> Result<usize> {
    if n == 0 {
        return Err(VaultError::Random);
    }
    let n_u16 = n as u16;
    let limit = (u16::MAX / n_u16) * n_u16;
    loop {
        let b = random_bytes(2)?;
        let v = u16::from_le_bytes([b[0], b[1]]);
        if v < limit {
            return Ok((v % n_u16) as usize);
        }
    }
}

fn pick<T: Copy>(items: &[T]) -> Result<T> {
    Ok(items[random_below(items.len())?])
}

/// 使用操作系统 CSPRNG 生成密码，保证每个勾选类别至少出现一次。
pub fn generate(opts: &GeneratorOptions) -> Result<String> {
    opts.validate()?;
    let pools = pool_for(opts);
    if pools.is_empty() {
        return Err(VaultError::Validation(
            "至少需要选择一类字符".to_string(),
        ));
    }
    if opts.length < pools.len() {
        return Err(VaultError::Validation(
            "密码长度不足以包含所有勾选类别".to_string(),
        ));
    }
    let mut chars: Vec<char> = Vec::with_capacity(opts.length);
    for pool in &pools {
        chars.push(pick(pool)?);
    }
    let union: Vec<char> = pools.iter().flatten().copied().collect();
    while chars.len() < opts.length {
        chars.push(pick(&union)?);
    }
    // Fisher–Yates 洗牌，避免必含字符出现在固定位置。
    for i in (1..chars.len()).rev() {
        let j = random_below(i + 1)?;
        chars.swap(i, j);
    }
    Ok(chars.into_iter().collect())
}

/// 0–4 的相对强度，仅用于界面反馈，不参与主密码策略判断。
pub fn estimate_strength(password: &str) -> u8 {
    let len = password.chars().count();
    if len == 0 {
        return 0;
    }
    let mut classes = 0;
    if password.chars().any(|c| c.is_lowercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_uppercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_ascii_digit()) {
        classes += 1;
    }
    if password.chars().any(|c| !c.is_alphanumeric()) {
        classes += 1;
    }
    let unique: HashSet<char> = password.chars().collect();
    let unique_ratio = unique.len() as f64 / len as f64;

    let mut score = 0u8;
    if len >= 12 {
        score += 1;
    }
    if len >= 16 {
        score += 1;
    }
    if classes >= 3 {
        score += 1;
    }
    if unique_ratio >= 0.6 && len >= 8 {
        score += 1;
    }
    if len < 8 {
        score = score.saturating_sub(1);
    }
    score.min(4)
}

pub fn strength_label(score: u8) -> &'static str {
    match score {
        0 => "很弱",
        1 => "弱",
        2 => "一般",
        3 => "较强",
        _ => "强",
    }
}

/// 主密码最低策略：≥12 字符（PRD F-01）。
pub fn master_password_error(password: &str) -> Option<String> {
    let len = password.chars().count();
    if len == 0 {
        return Some("请输入主密码".to_string());
    }
    if len < 12 {
        return Some(format!("主密码至少需要 12 个字符，当前 {} 个", len));
    }
    if len > 1024 {
        return Some("主密码过长（最多 1024 个字符）".to_string());
    }
    if password.trim().is_empty() {
        return Some("主密码不能只包含空白字符".to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_and_classes_are_guaranteed() {
        let opts = GeneratorOptions::default();
        for _ in 0..500 {
            let p = generate(&opts).unwrap();
            assert_eq!(p.chars().count(), 20);
            assert!(p.chars().any(|c| c.is_lowercase()));
            assert!(p.chars().any(|c| c.is_uppercase()));
            assert!(p.chars().any(|c| c.is_ascii_digit()));
            assert!(p.chars().any(|c| !c.is_alphanumeric()));
        }
    }

    #[test]
    fn ambiguous_characters_are_excluded() {
        let opts = GeneratorOptions {
            length: 64,
            ..Default::default()
        };
        for _ in 0..300 {
            let p = generate(&opts).unwrap();
            for c in AMBIGUOUS_CHARS {
                assert!(!p.contains(*c), "出现了易混字符 {}", c);
            }
        }
    }

    #[test]
    fn ambiguous_can_be_included_when_disabled() {
        let opts = GeneratorOptions {
            length: 64,
            exclude_ambiguous: false,
            ..Default::default()
        };
        let mut saw = false;
        for _ in 0..200 {
            let p = generate(&opts).unwrap();
            if p.contains('0') || p.contains('O') || p.contains('1') || p.contains('l') || p.contains('I') {
                saw = true;
                break;
            }
        }
        assert!(saw, "关闭排除后应有机会出现易混字符");
    }

    #[test]
    fn thousand_generations_are_distinct() {
        let opts = GeneratorOptions::default();
        let mut set = HashSet::new();
        for _ in 0..1000 {
            set.insert(generate(&opts).unwrap());
        }
        assert_eq!(set.len(), 1000);
    }

    #[test]
    fn only_selected_classes_appear() {
        let opts = GeneratorOptions {
            length: 12,
            lowercase: false,
            uppercase: false,
            digits: true,
            symbols: false,
            exclude_ambiguous: true,
        };
        for _ in 0..100 {
            let p = generate(&opts).unwrap();
            assert!(p.chars().all(|c| c.is_ascii_digit()));
            assert_eq!(p.chars().count(), 12);
        }
    }

    #[test]
    fn rejects_invalid_options() {
        assert!(generate(&GeneratorOptions {
            length: 11,
            ..Default::default()
        })
        .is_err());
        assert!(generate(&GeneratorOptions {
            length: 65,
            ..Default::default()
        })
        .is_err());
        assert!(generate(&GeneratorOptions {
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: false,
            ..Default::default()
        })
        .is_err());
    }

    #[test]
    fn strength_estimates_are_sane() {
        assert_eq!(estimate_strength(""), 0);
        assert!(estimate_strength("Ab3!xY7@qW9#zP2$") >= 3);
        assert!(estimate_strength("aaaaaaaaaaaa") <= 2);
    }

    #[test]
    fn master_password_policy() {
        assert!(master_password_error("").is_some());
        assert!(master_password_error("short").is_some());
        assert!(master_password_error("            ").is_some());
        assert!(master_password_error("correct horse battery staple").is_none());
    }
}
