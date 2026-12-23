use crate::crypto::sha256;

/// 剪贴板内容来源，用于提示与诊断（不记录内容）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipLabel {
    Password,
    Username,
    /// 1.0.4：账号「地址/主机」列与环境下主机的复制。
    Address,
}

impl ClipLabel {
    pub fn label(self) -> &'static str {
        match self {
            ClipLabel::Password => "密码",
            ClipLabel::Username => "用户名",
            ClipLabel::Address => "地址",
        }
    }
}

/// 剪贴板守卫：记录内容指纹与到期时间。
/// 到期后仅在剪贴板内容仍与本应用写入值一致时才清空，避免误伤用户新内容。
#[derive(Clone, Debug)]
pub struct ClipboardGuard {
    pub label: ClipLabel,
    pub seconds: u32,
    pub expires_at_ms: i64,
    pub digest: [u8; 32],
}

impl ClipboardGuard {
    pub fn new(label: ClipLabel, content: &str, seconds: u32, now_ms: i64) -> Self {
        let expires_at_ms = if seconds == 0 {
            i64::MAX
        } else {
            now_ms.saturating_add(seconds as i64 * 1000)
        };
        Self {
            label,
            seconds,
            expires_at_ms,
            digest: sha256(content.as_bytes()),
        }
    }

    pub fn content_matches(&self, content: &str) -> bool {
        sha256(content.as_bytes()) == self.digest && !content.is_empty()
    }

    pub fn remaining_seconds(&self, now_ms: i64) -> u64 {
        if self.expires_at_ms == i64::MAX {
            return 0;
        }
        ((self.expires_at_ms - now_ms).max(0) as u64 + 999) / 1000
    }

    pub fn is_expired(&self, now_ms: i64) -> bool {
        self.expires_at_ms != i64::MAX && now_ms >= self.expires_at_ms
    }

    pub fn never_clears(&self) -> bool {
        self.seconds == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_and_expiry() {
        let g = ClipboardGuard::new(ClipLabel::Password, "secret", 20, 1_000);
        assert_eq!(g.remaining_seconds(1_000), 20);
        assert_eq!(g.remaining_seconds(20_000), 1);
        assert!(!g.is_expired(20_999));
        assert!(g.is_expired(21_000));
        assert_eq!(g.remaining_seconds(21_000), 0);
    }

    #[test]
    fn fingerprint_detects_replacement() {
        let g = ClipboardGuard::new(ClipLabel::Username, "alice", 20, 0);
        assert!(g.content_matches("alice"));
        assert!(!g.content_matches("bob"));
        assert!(!g.content_matches(""));
    }

    #[test]
    fn zero_seconds_never_clears_but_keeps_digest() {
        let g = ClipboardGuard::new(ClipLabel::Password, "secret", 0, 5);
        assert!(g.never_clears());
        assert!(!g.is_expired(i64::MAX - 1));
        assert!(g.content_matches("secret"));
    }
}
