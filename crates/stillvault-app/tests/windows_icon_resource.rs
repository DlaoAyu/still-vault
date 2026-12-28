//! QA-1605 回归：Windows 图标资源必须随仓库提供，且与 `assets/stillvault.ico` 对齐。
//!
//! `build.rs` 的 msvc 分支直接链接 `assets/stillvault.res`（不依赖构建机的 `rc.exe`），
//! 所以一旦 `.res` 缺失或与 `.ico` 脱节，CI 的 msvc 产物就会静默失去图标。
//! 这里把「文件存在 + 7 个尺寸全部嵌入」变成可在任意平台运行的单元测试。

use std::path::{Path, PathBuf};

fn assets_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
}

/// 解析 ICO 目录，返回每个尺寸的图像字节（用于比对 .res 是否真正嵌入）。
fn ico_images(ico: &[u8]) -> Vec<Vec<u8>> {
    assert!(ico.len() > 6, "ICO 文件过短");
    assert_eq!(&ico[0..4], &[0, 0, 1, 0], "不是 ICO 文件头");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let entry = 6 + i * 16;
        let size = u32::from_le_bytes([
            ico[entry + 8],
            ico[entry + 9],
            ico[entry + 10],
            ico[entry + 11],
        ]) as usize;
        let offset = u32::from_le_bytes([
            ico[entry + 12],
            ico[entry + 13],
            ico[entry + 14],
            ico[entry + 15],
        ]) as usize;
        assert!(offset + size <= ico.len(), "ICO 目录越界");
        out.push(ico[offset..offset + size].to_vec());
    }
    out
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.len() <= hay.len() && hay.windows(needle.len()).any(|w| w == needle)
}

/// 资源脚本必须存在并指向同一份 .ico（供 gnu 链路与人工重生成使用）。
#[test]
fn rc_defines_icon_id_1() {
    let rc = assets_dir().join("stillvault.rc");
    let body =
        std::fs::read_to_string(&rc).unwrap_or_else(|e| panic!("读取 {} 失败：{e}", rc.display()));
    assert!(
        body.contains("1 ICON \"stillvault.ico\""),
        "资源 ID 必须是 1（托盘用 LoadIconW(hinstance, 1)）：{body}"
    );
}

/// 预生成的 .res 必须存在、非空，且是 COFF 资源（0x00000000 / 0xFFFF 头）。
#[test]
fn res_file_is_coff_resource() {
    let res_path = assets_dir().join("stillvault.res");
    let res = std::fs::read(&res_path).unwrap_or_else(|e| {
        panic!(
            "读取 {} 失败：{e}（msvc 产物会没有图标）",
            res_path.display()
        )
    });
    assert!(res.len() > 1024, "stillvault.res 过小：{} 字节", res.len());
    assert_eq!(
        &res[0..4],
        &[0, 0, 0, 0],
        "COFF 资源头缺失（应为 00 00 00 00 20 00 00 00 FF FF …）"
    );
    assert_eq!(&res[8..12], &[0xFF, 0xFF, 0, 0], "COFF 资源类型表缺失");
}

/// `.res` 里必须嵌有 `stillvault.ico` 的全部 7 个尺寸图像（16/24/32/48/64/128/256）。
#[test]
fn res_embeds_all_icon_sizes() {
    let ico_path = assets_dir().join("stillvault.ico");
    let ico = std::fs::read(&ico_path)
        .unwrap_or_else(|e| panic!("读取 {} 失败：{e}", ico_path.display()));
    let images = ico_images(&ico);
    assert_eq!(
        images.len(),
        7,
        "stillvault.ico 应含 7 个尺寸，实际 {}",
        images.len()
    );

    let res = std::fs::read(assets_dir().join("stillvault.res")).expect("读取 stillvault.res 失败");
    for (i, img) in images.iter().enumerate() {
        // 只取前 64 字节做指纹，避免 PNG 压缩数据里出现偶然命中带来的误判。
        let probe = &img[..img.len().min(64)];
        assert!(
            contains(&res, probe),
            "stillvault.res 缺少第 {i} 个尺寸的图像（{img_len} 字节）：请用 `zig rc /fo assets/stillvault.res assets/stillvault.rc` 重新生成",
            img_len = img.len()
        );
    }
}
