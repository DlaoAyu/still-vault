//! 1.0.4：把多尺寸 .ico 作为 Windows exe 资源链接进二进制。
//!
//! 交叉编译（x86_64-pc-windows-gnu）时调用 mingw 的 windres 生成 .o，再通过
//! `cargo:rustc-link-arg` 参与链接；非 Windows 目标直接跳过。
//! 资源 ID 固定为 1（`IDI_ICON1`），托盘代码用 `LoadIconW(hinstance, 1)` 读取。

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/stillvault.ico");
    println!("cargo:rerun-if-changed=assets/icon-256.png");
    println!("cargo:rerun-if-changed=build.rs");

    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    // 仅处理 gnu 目标；msvc 需要 rc.exe，本项目不发 msvc 产物。
    if !target.contains("gnu") {
        return;
    }

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    // 图标放在仓库根目录 assets/ 下，与设计稿、安装包脚本共用同一份文件。
    let icon = manifest
        .join("..")
        .join("..")
        .join("assets")
        .join("stillvault.ico");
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
