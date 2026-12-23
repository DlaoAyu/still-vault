use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use fs2::FileExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::crypto::random_bytes;
use crate::error::{Result, VaultError};
use crate::format;

/// 滚动备份固定保留 5 份（PRD F-09 / AC-13）。
pub const BACKUP_KEEP: usize = 5;
/// 单个容器文件上限，防止异常文件耗尽内存。
pub const MAX_CONTAINER_BYTES: u64 = 64 * 1024 * 1024;

pub struct VaultStore {
    path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct BackupEntry {
    pub index: usize,
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<i64>,
    pub reason: String,
}

#[derive(Serialize, Deserialize)]
struct BackupMeta {
    reason: String,
    created_at: i64,
}

pub struct FileLock {
    _file: File,
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = self._file.unlock();
    }
}

impl VaultStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn exists(&self) -> bool {
        self.path.is_file()
    }

    pub fn parent(&self) -> Option<&Path> {
        self.path.parent()
    }

    pub fn read(&self) -> Result<Vec<u8>> {
        read_limited(&self.path)
    }

    pub fn write_new(&self, bytes: &[u8]) -> Result<()> {
        if self.path.exists() {
            return Err(VaultError::Validation(
                "目标位置已存在库文件，未覆盖任何内容".into(),
            ));
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|_| VaultError::NotWritable(parent.into()))?;
            }
        }
        write_bytes_atomic(&self.path, bytes, |b| format::inspect(b).map(|_| ()))
    }

    /// 保存并先生成滚动备份。备份失败则整体失败，不触碰原库。
    pub fn write(&self, bytes: &[u8], reason: &str) -> Result<()> {
        format::inspect(bytes)?;
        if self.path.exists() {
            self.rotate_backups(reason)?;
        }
        write_bytes_atomic(&self.path, bytes, |b| format::inspect(b).map(|_| ()))
    }

    /// 用已由上层验证过口令的备份内容替换当前库。
    pub fn replace_with(&self, bytes: &[u8], reason: &str) -> Result<()> {
        self.write(bytes, reason)
    }

    /// 覆盖写入且不动滚动备份（仅用于从备份恢复损坏库）。
    pub fn overwrite(&self, bytes: &[u8]) -> Result<()> {
        write_bytes_atomic(&self.path, bytes, |b| format::inspect(b).map(|_| ()))
    }

    /// 获取库文件写入锁；进程退出时由操作系统自动释放。
    pub fn try_lock(&self) -> Result<FileLock> {
        let lock_path = lock_path_for(&self.path);
        if let Some(parent) = lock_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|_| VaultError::NotWritable(parent.into()))?;
            }
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)?;
        file.try_lock_exclusive()
            .map_err(|_| VaultError::Locked(self.path.clone()))?;
        let _ = file.set_len(0);
        let mut f = &file;
        let _ = writeln!(f, "pid={}", std::process::id());
        Ok(FileLock { _file: file })
    }

    pub fn backup_path(&self, index: usize) -> PathBuf {
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "vault.svvault".to_string());
        self.path.with_file_name(format!("{}.bak{}", name, index))
    }

    fn meta_path(&self, index: usize) -> PathBuf {
        let mut p = self.backup_path(index);
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        p.set_file_name(format!("{}.meta", name));
        p
    }

    fn rotate_backups(&self, reason: &str) -> Result<()> {
        let oldest = self.backup_path(BACKUP_KEEP);
        for p in [oldest.clone(), self.meta_path(BACKUP_KEEP)] {
            if p.exists() {
                fs::remove_file(&p)?;
            }
        }
        for i in (2..=BACKUP_KEEP).rev() {
            let from = self.backup_path(i - 1);
            let to = self.backup_path(i);
            if from.exists() {
                rename_replace(&from, &to)?;
                let from_meta = self.meta_path(i - 1);
                if from_meta.exists() {
                    let _ = rename_replace(&from_meta, &self.meta_path(i));
                }
            }
        }
        // 先复制到临时文件再改名，确保 bak1 永远是完整文件。
        let target = self.backup_path(1);
        let tmp = temp_sibling(&target, "bak");
        fs::copy(&self.path, &tmp)?;
        if let Ok(f) = File::open(&tmp) {
            let _ = f.sync_all();
        }
        rename_replace(&tmp, &target)?;
        sync_dir(self.path.parent());
        let meta = BackupMeta {
            reason: reason.to_string(),
            created_at: crate::model::now_unix(),
        };
        let json = serde_json::to_vec_pretty(&meta)?;
        write_bytes_atomic(&self.meta_path(1), &json, |_| Ok(()))?;
        Ok(())
    }

    pub fn backups(&self) -> Vec<BackupEntry> {
        let mut out = Vec::new();
        for index in 1..=BACKUP_KEEP {
            let path = self.backup_path(index);
            if !path.is_file() {
                continue;
            }
            let meta: Option<BackupMeta> = fs::read(self.meta_path(index))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok());
            let size = path.metadata().map(|m| m.len()).unwrap_or(0);
            let modified = path.metadata().ok().and_then(|m| {
                m.modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
            });
            out.push(BackupEntry {
                index,
                path,
                size,
                modified,
                reason: meta.map(|m| m.reason).unwrap_or_default(),
            });
        }
        out
    }

    pub fn read_backup(&self, index: usize) -> Result<Vec<u8>> {
        read_limited(&self.backup_path(index))
    }

    /// 把损坏的库另存为 `.corrupt-时间戳`，便于事后诊断；原文件保持不变。
    pub fn copy_corrupt_aside(&self, stamp: i64) -> Result<Option<PathBuf>> {
        if !self.path.is_file() {
            return Ok(None);
        }
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "vault.svvault".to_string());
        let dest = self
            .path
            .with_file_name(format!("{}.corrupt-{}", name, stamp));
        fs::copy(&self.path, &dest)?;
        Ok(Some(dest))
    }

    pub fn file_sha256(&self) -> Result<[u8; 32]> {
        let bytes = self.read()?;
        Ok(Sha256::digest(&bytes).into())
    }

    pub fn file_size(&self) -> u64 {
        self.path.metadata().map(|m| m.len()).unwrap_or(0)
    }
}

pub fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::metadata(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            VaultError::FileMissing(path.to_path_buf())
        } else {
            VaultError::Io(e)
        }
    })?;
    if meta.len() > MAX_CONTAINER_BYTES {
        return Err(VaultError::Corrupt("文件大小超出上限"));
    }
    let mut f = File::open(path)?;
    let mut buf = Vec::with_capacity(meta.len() as usize);
    f.read_to_end(&mut buf)?;
    Ok(buf)
}

/// 原子写入：临时文件 → 刷盘 → 回读校验 → 原子替换 → 目录刷盘。
///
/// 任何一步失败都不会修改目标文件；临时文件会被清理。
pub fn write_bytes_atomic<V>(path: &Path, bytes: &[u8], verify: V) -> Result<()>
where
    V: Fn(&[u8]) -> Result<()>,
{
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        if !parent.is_dir() {
            fs::create_dir_all(parent).map_err(|_| VaultError::NotWritable(parent.into()))?;
        }
    }
    let tmp = temp_sibling(path, "tmp");
    let result = (|| -> Result<()> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|e| map_write_error(e, path))?;
        f.write_all(bytes).map_err(|e| map_write_error(e, path))?;
        f.sync_all().map_err(|e| map_write_error(e, path))?;
        drop(f);

        let written = fs::read(&tmp).map_err(|e| map_write_error(e, path))?;
        if written != bytes {
            return Err(VaultError::Corrupt("回读内容与写入内容不一致"));
        }
        verify(&written)?;
        rename_replace(&tmp, path).map_err(|e| map_write_error(e, path))?;
        sync_dir(parent);
        Ok(())
    })();
    if result.is_err() && tmp.exists() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn map_write_error(e: std::io::Error, path: &Path) -> VaultError {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
            VaultError::NotWritable(
                path.parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| path.to_path_buf()),
            )
        }
        _ => VaultError::Io(e),
    }
}

fn temp_sibling(target: &Path, tag: &str) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "vault".to_string());
    let suffix = random_bytes(8)
        .map(|b| {
            b.iter()
                .map(|x| format!("{:02x}", x))
                .collect::<String>()
        })
        .unwrap_or_else(|_| "0000000000000000".to_string());
    target.with_file_name(format!(".{}.{}-{}-{}", name, tag, std::process::id(), suffix))
}

fn lock_path_for(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "vault.svvault".to_string());
    path.with_file_name(format!("{}.lock", name))
}

#[cfg(unix)]
fn rename_replace(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::rename(src, dst)
}

#[cfg(windows)]
fn rename_replace(src: &Path, dst: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    let src_w: Vec<u16> = src.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst_w: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();
    let ok = unsafe {
        MoveFileExW(
            src_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(unix)]
fn sync_dir(dir: Option<&Path>) {
    if let Some(dir) = dir {
        if let Ok(f) = File::open(dir) {
            let _ = f.sync_all();
        }
    }
}

#[cfg(not(unix))]
fn sync_dir(_dir: Option<&Path>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::KdfParams;
    use crate::format::{create, test_kdf};

    fn bytes_with_name(name: &str) -> Vec<u8> {
        create("master-pass", name, test_kdf(), 0).unwrap().0
    }

    fn store_in(dir: &tempfile::TempDir) -> (VaultStore, PathBuf) {
        let path = dir.path().join("vault.svvault");
        (VaultStore::new(path.clone()), path)
    }

    #[test]
    fn write_read_and_verify() {
        let dir = tempfile::tempdir().unwrap();
        let (store, path) = store_in(&dir);
        let bytes = bytes_with_name("库");
        store.write_new(&bytes).unwrap();
        assert_eq!(store.read().unwrap(), bytes);
        assert_eq!(store.file_size(), bytes.len() as u64);
        assert!(path.exists());
        let sha = store.file_sha256().unwrap();
        let expected: [u8; 32] = Sha256::digest(&bytes).into();
        assert_eq!(sha, expected);
    }

    #[test]
    fn refuses_to_overwrite_on_init() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = store_in(&dir);
        store.write_new(&bytes_with_name("甲")).unwrap();
        assert!(store.write_new(&bytes_with_name("乙")).is_err());
    }

    #[test]
    fn six_saves_keep_five_backups() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = store_in(&dir);
        let mut versions = Vec::new();
        for i in 0..6 {
            let (bytes, _unlocked) = create("master-pass", &format!("库{}", i), test_kdf(), i).unwrap();
            if i == 0 {
                store.write_new(&bytes).unwrap();
            } else {
                store.write(&bytes, "保存前滚动备份").unwrap();
            }
            versions.push(bytes);
        }
        let backups = store.backups();
        assert_eq!(backups.len(), 5);
        assert_eq!(backups[0].path, store.backup_path(1));
        // bak1 是上一次保存的版本，bak5 是最早保留的版本。
        assert_eq!(store.read_backup(1).unwrap(), versions[4]);
        assert_eq!(store.read_backup(5).unwrap(), versions[0]);
        assert_eq!(backups[0].reason, "保存前滚动备份");
        let main = store.read().unwrap();
        assert_eq!(main, versions[5]);
    }

    #[test]
    fn failed_write_leaves_original_intact() {
        let dir = tempfile::tempdir().unwrap();
        let (store, path) = store_in(&dir);
        let original = bytes_with_name("原库");
        store.write_new(&original).unwrap();

        let new_bytes = bytes_with_name("新库");
        let err = write_bytes_atomic(&path, &new_bytes, |_| {
            Err(VaultError::Corrupt("注入的校验失败"))
        });
        assert!(err.is_err());
        assert_eq!(store.read().unwrap(), original);
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "临时文件未清理");
    }

    #[test]
    fn write_rejects_corrupt_container_and_keeps_backup_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = store_in(&dir);
        let original = bytes_with_name("原库");
        store.write_new(&original).unwrap();
        let mut bad = original.clone();
        bad[100] ^= 1;
        assert!(store.write(&bad, "保存").is_err());
        assert_eq!(store.read().unwrap(), original);
        assert!(store.backups().is_empty());
    }

    #[test]
    fn writer_lock_is_exclusive() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = store_in(&dir);
        let lock = store.try_lock().unwrap();
        assert!(matches!(store.try_lock(), Err(VaultError::Locked(_))));
        drop(lock);
        assert!(store.try_lock().is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn read_only_directory_is_reported() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ro").join("vault.svvault");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut perms = fs::metadata(path.parent().unwrap()).unwrap().permissions();
        perms.set_mode(0o555);
        fs::set_permissions(path.parent().unwrap(), perms).unwrap();

        let store = VaultStore::new(&path);
        let res = store.write_new(&bytes_with_name("库"));
        let mut perms = fs::metadata(path.parent().unwrap()).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path.parent().unwrap(), perms).unwrap();

        assert!(matches!(res, Err(VaultError::NotWritable(_))));
        assert!(!path.exists());
    }

    #[test]
    fn restore_rotates_current_version() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = store_in(&dir);
        let v1 = bytes_with_name("库1");
        store.write_new(&v1).unwrap();
        let v2 = bytes_with_name("库2");
        store.write(&v2, "保存").unwrap();
        // 模拟从 bak1 恢复：恢复前会先把当前 v2 滚入 bak1。
        store.replace_with(&v1, "恢复前备份").unwrap();
        assert_eq!(store.read().unwrap(), v1);
        assert_eq!(store.backups().len(), 2);
    }

    #[test]
    fn ignores_oversized_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("huge.svvault");
        let f = File::create(&path).unwrap();
        f.set_len(MAX_CONTAINER_BYTES + 1).unwrap();
        let store = VaultStore::new(path);
        assert!(matches!(store.read(), Err(VaultError::Corrupt(_))));
    }

    #[test]
    fn corrupt_copy_keeps_original() {
        let dir = tempfile::tempdir().unwrap();
        let (store, path) = store_in(&dir);
        store.write_new(&bytes_with_name("库")).unwrap();
        let copy = store.copy_corrupt_aside(123).unwrap().unwrap();
        assert!(copy.exists());
        assert!(path.exists());
        assert!(copy.file_name().unwrap().to_string_lossy().contains("corrupt-123"));
    }

    #[test]
    fn kdf_params_are_stored_in_header() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = store_in(&dir);
        let params = KdfParams::new(9 * 1024, 2, 1, crate::crypto::random_array().unwrap()).unwrap();
        let (bytes, _) = create("master-pass", "库", params.clone(), 0).unwrap();
        store.write_new(&bytes).unwrap();
        let info = format::inspect(&store.read().unwrap()).unwrap();
        assert_eq!(info.kdf.m_cost_kib, 9 * 1024);
        assert_eq!(info.kdf.t_cost, 2);
        assert!(info.checksum_ok);
    }
}
