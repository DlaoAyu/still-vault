//! 1.0.4：把多尺寸 .ico 作为 Windows exe 资源链接进二进制。
//!
//! 资源定义在 `assets/stillvault.rc`，资源 ID 固定为 1（`IDI_ICON1`），
//! 托盘代码用 `LoadIconW(hinstance, 1)` 读取。
//!
//! 两条链路（均不引入运行时依赖，只影响链接期）：
//! - `*-windows-gnu`：调 mingw 的 windres 现场把 `.rc` 编成 `.o`；
//! - `*-windows-msvc`（= CI 与官方产物）：直接链接仓库内预生成的
//!   `assets/stillvault.res`（COFF 资源，lld-link 原生接受），
//!   因此不需要构建机上存在 `rc.exe`，也不再出现「msvc 产物无图标」（QA-1605）。
//!
//! 非 Windows 目标直接跳过。

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/stillvault.ico");
    println!("cargo:rerun-if-changed=assets/stillvault.rc");
    println!("cargo:rerun-if-changed=assets/stillvault.res");
    println!("cargo:rerun-if-changed=assets/icon-256.png");
    println!("cargo:rerun-if-changed=build.rs");

    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    // 图标放在仓库根目录 assets/ 下，与设计稿、安装包脚本共用同一份文件。
    let assets = manifest.join("..").join("..").join("assets");

    if target.contains("msvc") {
        // QA-1605：msvc 曾因「需要 rc.exe」被整体跳过，CI 产物因此没有图标。
        // 改为链接仓库内预生成的 .res：产物确定性、不需要构建机装 SDK 工具，
        // 也不会给运行期引入任何依赖。
        let res = assets.join("stillvault.res");
        if res.is_file() {
            println!("cargo:rustc-link-arg={}", res.display());
        } else {
            println!(
                "cargo:warning=未找到 assets/stillvault.res，exe 将没有图标资源（用 `zig rc /fo assets/stillvault.res assets/stillvault.rc` 重新生成）"
            );
        }
        return;
    }

    let icon = assets.join("stillvault.ico");
    if !icon.is_file() {
        println!("cargo:warning=未找到 assets/stillvault.ico，exe 将没有图标资源");
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out.join("stillvault-icon.rc");
    let rc_body = format!("1 ICON \"{}\"\n", icon.display());
    if std::fs::write(&rc_path, rc_body).is_err() {
        println!("cargo:warning=写入 .rc 失败，跳过图标资源");
        return;
    }

    let prefix = target.replace("-pc-windows-gnu", "-w64-mingw32");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| format!("{}-windres", prefix));
    let obj = out.join("stillvault-icon.o");
    let status = Command::new(&windres)
        .arg(&rc_path)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj)
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={}", obj.display());
        }
        _ => {
            println!(
                "cargo:warning=未找到 {}，exe 将没有图标资源（安装 mingw-w64 后重试）",
                windres
            );
        }
    }
}
