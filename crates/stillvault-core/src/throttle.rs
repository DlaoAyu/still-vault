use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::store::write_bytes_atomic;

/// 连续失败达到该次数后开始等待（PRD AC-02：连续 5 次错误后 ≥30 s）。
pub const FAILURE_THRESHOLD: u32 = 5;
pub const BASE_WAIT_SECONDS: i64 = 30;
pub const MAX_WAIT_SECONDS: i64 = 900;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ThrottleState {
    #[serde(default)]
    pub failures: u32,
    #[serde(default)]
    pub lock_until: i64,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThrottleStatus {
    pub failures: u32,
    pub wait_seconds: u64,
}

impl ThrottleStatus {
    pub fn blocked(&self) -> bool {
        self.wait_seconds > 0
    }
}

/// 解锁节流状态，持久化到库文件旁的 `.throttle` 文件：
/// 关闭并重开应用后仍然生效。
pub struct Throttle {
    path: PathBuf,
}

impl Throttle {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn for_vault(vault_path: &Path) -> Self {
        let name = vault_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "vault.svvault".to_string());
        Self::new(vault_path.with_file_name(format!("{}.throttle", name)))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> ThrottleState {
        fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn status(&self, now: i64) -> ThrottleStatus {
        let state = self.load();
        ThrottleStatus {
            failures: state.failures,
            wait_seconds: (state.lock_until - now).max(0) as u64,
        }
    }

    pub fn record_failure(&self, now: i64) -> Result<ThrottleStatus> {
        let mut state = self.load();
        state.failures = state.failures.saturating_add(1);
        let wait = wait_for_failures(state.failures);
        state.lock_until = if wait > 0 { now + wait } else { 0 };
        state.updated_at = now;
        self.save(&state)?;
        Ok(ThrottleStatus {
            failures: state.failures,
            wait_seconds: wait.max(0) as u64,
        })
    }

    pub fn reset(&self) -> Result<()> {
        if self.path.exists() {
            fs::remove_file(&self.path)?;
        }
        Ok(())
    }

    fn save(&self, state: &ThrottleState) -> Result<()> {
        let json = serde_json::to_vec_pretty(state)?;
        write_bytes_atomic(&self.path, &json, |_| Ok(()))
    }
}

pub fn wait_for_failures(failures: u32) -> i64 {
    if failures < FAILURE_THRESHOLD {
        return 0;
    }
    let step = failures - FAILURE_THRESHOLD;
    let factor = 1i64.checked_shl(step.min(20)).unwrap_or(i64::MAX);
    (BASE_WAIT_SECONDS.saturating_mul(factor)).min(MAX_WAIT_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_schedule_matches_requirements() {
        assert_eq!(wait_for_failures(1), 0);
        assert_eq!(wait_for_failures(4), 0);
        assert_eq!(wait_for_failures(5), 30);
        assert_eq!(wait_for_failures(6), 60);
        assert_eq!(wait_for_failures(7), 120);
        assert_eq!(wait_for_failures(20), 900);
    }

    #[test]
    fn failures_persist_across_instances() {
        let dir = tempfile::tempdir().unwrap();
        let t = Throttle::new(dir.path().join("vault.throttle"));
        assert_eq!(t.status(1000).failures, 0);
        for i in 0..5 {
            let s = t.record_failure(1000 + i).unwrap();
            assert_eq!(s.failures, i as u32 + 1);
        }
        let reopened = Throttle::new(t.path());
        let status = reopened.status(1004);
        assert_eq!(status.failures, 5);
        assert_eq!(status.wait_seconds, 30);
        assert!(status.blocked());
        assert!(!reopened.status(1034).blocked());
        assert_eq!(reopened.status(1034).failures, 5);
    }

    #[test]
    fn reset_clears_state() {
        let dir = tempfile::tempdir().unwrap();
        let t = Throttle::new(dir.path().join("vault.throttle"));
        for i in 0..5 {
            t.record_failure(i).unwrap();
        }
        t.reset().unwrap();
        assert_eq!(t.status(0).failures, 0);
        assert!(!t.status(0).blocked());
    }

    #[test]
    fn corrupt_state_is_treated_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.throttle");
        fs::write(&path, b"{not-json").unwrap();
        let t = Throttle::new(path);
        assert_eq!(t.status(0).failures, 0);
        assert!(!t.status(0).blocked());
    }

    #[test]
    fn throttle_path_is_next_to_vault() {
        let t = Throttle::for_vault(Path::new("/tmp/foo/vault.svvault"));
        assert_eq!(t.path(), Path::new("/tmp/foo/vault.svvault.throttle"));
    }
}
