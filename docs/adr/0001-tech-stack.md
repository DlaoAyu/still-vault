# ADR 0001：技术栈选型（Rust + eframe/egui）

- 状态：已接受（Accepted）
- 日期：2026-12-23
- 决策者：软件开发工程师
- 影响版本：V1.0 P0

## 1. 背景与约束

静匣 / StillVault V1.0 是一个**完全离线、只在本机运行**的 Windows 桌面密码管理器，必须满足：

1. **安全实现必须真实可审计**：Argon2id 派生、AES-256-GCM 加密库文件、明文不落盘、内存清零、原子写入、完整性校验、单实例文件锁、CSPRNG 密码生成器。
2. **完全离线**：运行期零网络请求，无遥测、无自动更新、无崩溃上报，依赖不得引入联网运行时。
3. **Windows 10/11 x64** 支持，安装体积小、启动快、内存占用低（PRD NFR：启动 < 2 s、空闲内存 < 200 MB、安装包尽量小）。
4. **中文界面、全键盘可达、100%–200% 高 DPI 不截断**。
5. 构建可行：当前 CI 环境为 Linux，需能产出 Windows x64 产物或给出可复现构建脚本 + GitHub Actions。

## 2. 候选方案

| 方案 | 优点 | 致命问题 |
| --- | --- | --- |
| Electron + Node | 生态成熟、UI 开发快 | 安装包 ≥ 80 MB、常驻内存 ≥ 150 MB、依赖 npm 供应链（易引入联网/遥测依赖）、V8 无法可靠清零敏感内存 |
| Tauri + Web 前端 | 体积小于 Electron | Windows 依赖 **WebView2 运行时**（可能需联网安装）、Rust↔JS 桥接会复制密码字符串、WebView 进程内存不可控 |
| .NET WPF / WinUI | 原生 Windows、体积适中 | 依赖 .NET 运行时或自包含打包体积大；当前 Linux 环境无法交叉编译 WPF；需 Windows 才能验证 |
| Qt (C++) | 原生、体积可控 | C++ 内存安全风险高，加密逻辑易出错；交叉编译 Qt 工具链复杂 |
| **Rust + eframe/egui（glow 后端）** | 单二进制、内存安全、零 GC、依赖可审计、可交叉编译到 `x86_64-pc-windows-gnu`、`zeroize` 生态用于内存清零、纯 CPU 渲染无 WebView | GUI 生态较新，复杂控件需自绘（本项目表单/列表已足够） |

## 3. 决策

采用 **Rust 2021 + eframe/egui 0.29.1（glow/OpenGL 后端，不用 WebView）**，工程为 Cargo workspace：

```
crates/stillvault-core   纯逻辑与密码学（无 GUI 依赖，可单测）
crates/stillvault-app    egui 桌面应用（窗口、剪贴板、文件对话框、平台适配）
```

### 3.1 选择理由

1. **内存安全 + 可清零**：密码/密钥保存在 `Zeroizing<[u8;32]>` / `Zeroizing<String>` 中，`Drop` 时用 `zeroize` 覆盖；Rust 无 GC，不存在「对象被复制到托管堆无法擦除」的问题（Electron/Tauri 的 JS 侧做不到）。字符串在应用层统一走 `wipe()` 显式清零。
2. **完全离线可证明**：`Cargo.lock` 固定依赖树，`cargo tree` 可审计；不引入任何 HTTP 客户端（无 `reqwest`/`hyper`/`ureq`），无遥测/更新 SDK。构建产物运行期不发起网络连接。
3. **密码学库成熟**：RustCrypto 的 `argon2`、`aes-gcm`、`hkdf`、`sha2`、`hmac`、`getrandom` 均为审计过的纯 Rust 实现，`getrandom` 在 Windows 上调用 `BCryptGenRandom`（CSPRNG）。
4. **单文件二进制、启动快**：无运行时依赖（不装 WebView2、不装 .NET），`opt-level="z" + lto + strip` 后为单个 exe，冷启动只做一次 KDF。
5. **可交叉编译**：`x86_64-pc-windows-gnu` 目标 + `mingw-w64` 可在 Linux 直接产出 PE 文件；同时提供 GitHub Actions `windows-latest` 原生构建，覆盖 MSVC 路径。
6. **UI 自绘可控**：egui 即时模式渲染，主题令牌集中管理（[theme.rs](../../crates/stillvault-app/src/theme.rs)），可精确复刻设计稿的中文排版、三栏布局与高 DPI 缩放。

### 3.2 安全相关依赖清单

| 用途 | crate | 版本 | 说明 |
| --- | --- | --- | --- |
| 主密钥派生 | `argon2` | 0.5 | Argon2id，默认 m=47104 KiB / t=3 / p=1，盐 16 B |
| 对称加密 | `aes-gcm` | 0.10 | AES-256-GCM，96-bit 随机 nonce，容器头作 AAD |
| 子密钥派生 | `hkdf` + `sha2` | 0.12 / 0.10 | HKDF-SHA256 从 DEK 派生载荷密钥 |
| 校验 | `hmac` + `sha2` | 0.12 / 0.10 | 主密码 verifier、文件 SHA-256 校验和 |
| 随机数 | `getrandom` | 0.2 | 操作系统 CSPRNG（Windows `BCryptGenRandom`） |
| 内存清零 | `zeroize` | 1 | 密钥/明文缓冲 Drop 时覆盖 |
| 文件锁 | `fs2` | 0.4 | 库文件独占锁（单实例第二道防线） |
| CSV 解码 | `encoding_rs` | 0.8 | UTF-8/UTF-16/GBK/GB18030，纯本地解码 |
| 序列化 | `serde` + `serde_json` | 1 | 库内容序列化后整体加密 |

GUI/平台：`eframe`/`egui` 0.29（glow）、`arboard` 3（剪贴板）、`rfd` 0.14（仅 Windows，原生文件对话框）、`windows-sys`（剪贴板私有格式、锁屏检测、原子替换、单实例聚焦）、`chrono`（本地时间展示）、`dirs`（配置目录）。

**明确不引入**：任何 HTTP/gRPC 客户端、WebSocket、DNS 解析、自动更新器、崩溃上报 SDK、云剪贴板 SDK。

## 4. 体积 / 内存 / 启动时间预估

| 指标 | 预估（Windows x64 release） | 依据 |
| --- | --- | --- |
| 单 exe 体积 | 5–9 MB | egui + glow 典型体积，`opt-level=z`+lto+strip |
| 便携 ZIP | 6–10 MB | exe + 说明文件 |
| NSIS 安装包 | 3–6 MB | LZMA 压缩 exe |
| 空闲内存（解锁后无操作） | 40–90 MB | egui 即时模式 + 系统字体，无 WebView 进程 |
| 冷启动到解锁页 | 150–400 ms | 单进程，无运行时加载 |
| 解锁（Argon2id 47 MiB/t=3） | 250–600 ms | 单次 KDF，含解密 |

> 上述为预估区间。实测值（Linux 环境实测 + Windows 交叉编译产物体积）记录在 [docs/05-build-report.md](../05-build-report.md)，并明确标注测量平台。

## 5. 后果

**正面**

- 安全边界清晰：主密码 → Argon2id → KEK → 包裹 DEK → HKDF 子密钥 → AES-256-GCM；明文仅在解锁期存在于进程内存。
- 依赖可审计、可离线 vendor，构建可复现。
- 单二进制、无 WebView/.NET 运行时，安装与启动成本低。

**负面 / 权衡**

- egui 非原生控件，复杂表格/富文本能力弱于 Web 前端；本项目以表单 + 列表为主，影响可控。
- 需自行实现剪贴板私有格式（Windows `CanIncludeInClipboardHistory` 等）与锁屏检测，已在 [platform.rs](../../crates/stillvault-app/src/platform.rs) 完成。
- 字体需内嵌或用系统 CJK 字体；当前加载 Windows `msyh/simhei`、Linux `NotoSansCJK` 系统字体，未内嵌字体（可减小体积）。
- Linux 交叉编译产物需在 Windows 实机复验（见构建报告「未验证项」）。

## 6. 备选未采纳说明

- **Tauri**：WebView2 依赖 + JS 侧密码无法清零，违背「明文不落盘、内存清零」硬约束，否决。
- **Electron**：体积/内存超标，供应链易引入联网依赖，否决。
- **.NET WPF**：Linux 环境无法交叉编译，无法在当前流水线产出 Windows 产物，且自包含打包体积大，否决。
