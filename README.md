# still-vault
Offline, local-only password vault for Windows

# 静匣 StillVault 1.0.6

完全离线、只在本机运行的 Windows 桌面密码管理器。按「系统 → 环境 → 账号」三级模型组织凭据，所有内容用一个加密库文件保存；没有账号体系、没有云端、没有遥测、没有自动更新。

- 库文件扩展名：`.svvault`（默认位置 `%USERPROFILE%\Documents\StillVault\vault.svvault`）
- 加密备份扩展名：`.svbak`
- 许可证：**MIT**（见 [LICENSE](LICENSE)）

## 1. 功能范围（V1.0 P0）

| ID | 功能 | 实现要点 |
| --- | --- | --- |
| F-01 | 首次初始化 | 4 步向导：库位置 → 主密码（≥12 字符 + 强度提示）→「忘记无法找回」强制勾选 → 创建空库 |
| F-02 | 解锁 / 锁定 | 错误节流（第 5 次起 30/60/120… 上限 900 s）、Ctrl+L 手动锁定、空闲自动锁定（默认 5 min）、Windows 锁屏/休眠即锁（1.0.4 起可在设置中关闭，默认开启）、锁定后清剪贴板/清显示/关弹窗 |
| F-03 | 系统管理 | 新建/编辑/删除/排序/类型筛选；删除需输入系统名确认并先做滚动备份 |
| F-04 | 环境管理 | 新建/编辑/删除/排序；同系统内名称不区分大小写唯一；预设生产/测试/开发/预发 |
| F-05 | 账号管理 | 新建/编辑/删除；用户名/密码/地址/端口/备注；**数据库类型系统额外提供可选「服务名」（1.0.4）**；**编辑时可在同一系统内切换所属环境（1.0.4，分组与计数即时刷新）**；必填与长度校验；保存即加密 |
| F-06 | 密码生成器 | 长度 12–64（默认 20）、大小写/数字/符号开关、排除易混字符 `0O1lI`、CSPRNG、保证每类至少一个 |
| F-07 | 复制与剪贴板 | 复制用户名/密码/地址（1.0.4 账号表与主机）；默认 20 s 清除（可选 10/20/30/60，选「不自动清除」需二次确认），**1.0.5 起由独立线程按绝对时间清除，隐藏到托盘/窗口静止也照常生效，且只清本次复制的内容**；Windows 上标记不进入剪贴板历史与云剪贴板 |
| F-08 | 搜索与筛选 | 系统名/环境名/系统备注/账号用户名/地址/端口/账号备注子串搜索，不区分大小写，分组 + 高亮 + ↑↓/Enter；**密码永不参与搜索** |
| F-09 | 加密保存与抗损坏 | 全内容 AES-256-GCM；临时文件 → 刷盘 → 回读校验 → 原子替换 → 目录刷盘；保存前滚动备份 5 份；启动/读取完整性校验 |
| F-10 | 加密备份与恢复 | 导出 `.svbak`（可用当前主密码或独立口令）；恢复前预览数量并选择覆盖/合并；恢复前自动备份当前库 |
| F-11 | CSV 导入 | 选文件 → 列映射 → 预览/错误行 → 重复策略（跳过/覆盖/新建）→ 固定目标系统/环境 → 结果统计；支持 UTF-8/UTF-16/GBK/GB18030，RFC4180 引号与多行；不产生明文临时文件 |
| F-12 | 密码遮罩 | 默认隐藏，点击显示 10 s 后自动复原；失焦/锁定/切页立即复原 |
| F-13 | 单实例与文件锁 | 配置目录实例锁 + 库文件独占锁；重复启动时先通过命名事件（`Local\StillVault.Show.1`）唤醒已有实例并聚焦，事件不可用时按窗口标题/进程号兜底，新进程立即退出（1.0.5 修复隐藏到托盘后无法唤起的启动竞态）；库被占用时提示只读 |
| F-14 | 完全离线 | 运行期零网络请求，无遥测/更新/崩溃上报；依赖树不含 HTTP 客户端 |
| F-15 | 中文/键盘/高 DPI | 全中文；Tab 顺序、快捷键（Ctrl+L/F/N/G/C/Ctrl+Shift+C、Esc）；100%–200% 缩放不截断（egui 原生缩放） |
| F-16 | 设置 | 自动锁定分钟数、锁屏/休眠自动锁定开关、剪贴板清除秒数、关闭按钮行为（退出/最小化到托盘）、备份路径、修改主密码、库信息、浅色主题；修改即时保存 |
| F-17 | 关于与安全说明 | 版本/构建目标、离线声明、威胁模型、数据位置、SHA-256 指纹、许可证（MIT） |
| F-18 | 托盘与关闭行为（1.0.4，1.0.5 修复唤起） | 最小化保留任务栏；关闭可配置为「直接退出」或「最小化到系统托盘」；托盘**左键单击 / 双击 / 菜单「显示主窗口」**均恢复窗口（最小化还原、置前聚焦）；托盘菜单：显示主窗口 / 退出静匣；托盘退出先锁定并清理剪贴板 |
| F-19 | 应用图标（1.0.4） | 统一图标（盾 + 锁），多尺寸 .ico（16–256），窗口图标、exe 资源、安装包、快捷方式、便携包一致 |
| F-20 | 账号表列宽重排（1.0.6） | 账号列按窗口宽按比例伸缩、地址列吸收余量；窗口变窄时自动隐藏地址列，「操作」列不再越出卡片 |
| F-21 | 复制为新账号（1.0.6） | 账号行右键菜单 / 详情栏入口；继承用户名、角色、地址、端口、服务名、备注，**密码留空必填**；保存走同一事务，新记录紧随源记录 |
| F-22 | 环境分组折叠（1.0.6） | 点击环境组头折叠/展开，会话内有效；搜索命中、新建、复制的目标环境自动展开；锁定后恢复全部展开 |

V1.1+ 功能（标签、历史、回收站、明暗主题、便携模式、快速搜索窗、自定义字段）**未实现**，代码中没有预留假入口。

## 2. 技术栈

**Rust 2021 + eframe/egui 0.29（glow/OpenGL，非 WebView）**，Cargo workspace 两个 crate：

```
crates/stillvault-core   纯逻辑 + 密码学 + 库格式 + 导入/搜索/备份（可独立单测，无 GUI）
crates/stillvault-app    egui 桌面应用（窗口、剪贴板、文件对话框、平台适配）
```

完整选型理由、体积/内存/启动预估与备选方案对比见 [ADR 0001](docs/adr/0001-tech-stack.md)。

选择要点：无 WebView/.NET 运行时依赖；`zeroize` 可真实清零密钥与明文；RustCrypto 提供 Argon2id/AES-GCM/HKDF/SHA-256；依赖树无 HTTP 客户端，离线属性可审计；可交叉编译到 `x86_64-pc-windows-gnu`。

## 3. 构建与运行

### 3.1 开发运行（Linux 或 Windows）

```bash
# 依赖：Rust stable（>=1.80）
cargo run -p stillvault-app
```

Linux 需要 X11/Wayland 与 CJK 字体（Noto Sans CJK）；Windows 使用系统微软雅黑/黑体。

### 3.2 测试

```bash
cargo test --workspace              # 全部单元测试 + 集成测试
cargo test -p stillvault-core       # 只跑核心逻辑
./scripts/gui-regression.sh         # GUI 回归（需要 Xvfb/xdotool/xclip）
```

### 3.3 Windows x64 产物（两种方式）

**方式 A：Linux 交叉编译（本仓库已验证可产出 exe/便携包/安装包）**

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64 nsis zip        # Debian/Ubuntu
./scripts/build-windows.sh                 # 产出 dist/
```

产物：

- `dist/StillVault-1.0.6-x64-portable.zip`（便携版，解压即用）
- `dist/StillVault-Setup-1.0.6-x64.exe`（NSIS 安装包，安装到 `Program Files\StillVault`）

首次联网 `cargo fetch` 后，可用 `CARGO_OFFLINE=1 ./scripts/build-windows.sh` 完全离线构建。

**方式 B：GitHub Actions（windows-latest 原生构建）**

[.github/workflows/windows.yml](.github/workflows/windows.yml) 在 push/PR 时执行：`cargo test --workspace` → release 构建 → 冒烟 → 上传 exe / 便携 ZIP / 安装包。

### 3.4 命令行参数

| 参数 | 说明 |
| --- | --- |
| `--vault <path>` | 指定库文件路径（覆盖配置） |
| `--smoke` | 冒烟模式：在临时目录建库解锁并打印 `SMOKE first_frame_ms=…`，随后自动退出 |
| `--hold-secs <n>` | 运行 n 秒后自动退出（配合 `--smoke` 用于 CI 与截图取证） |
| `--window-size WxH` | 指定窗口逻辑尺寸（测试/截图用，默认 1280×800，最小 960×640） |
| `--ui-scale <f>` | 指定 UI 缩放（1.0/1.5/2.0，等价 100%/150%/200%，测试/截图用） |

环境变量 `STILLVAULT_CONFIG_DIR` 可覆盖配置目录（测试隔离用）。

## 4. 数据与安全

### 4.1 磁盘布局

| 路径 | 内容 |
| --- | --- |
| `Documents\StillVault\vault.svvault` | 加密库文件（默认） |
| `…\vault.svvault.bak1…bak5` | 滚动备份（最近 5 份，保存前生成） |
| `…\vault.svvault.bakN.meta` | 备份原因与时间 |
| `…\vault.svvault.lock` | 库写入锁（进程退出自动释放） |
| `…\vault.svvault.throttle` | 解锁失败计数与节流截止时间 |
| `…\vault.svvault.corrupt-<时间戳>` | 检测到损坏时的原文件副本 |
| `%APPDATA%\StillVault\config.json` | 窗口尺寸/位置、库路径、锁屏自动锁定开关、关闭按钮行为（**不含任何凭据**） |
| `%APPDATA%\StillVault\instance.lock` | 单实例锁 |

### 4.2 加密设计

- **KDF**：Argon2id，默认 m=65536 KiB（64 MiB）、t=12、p=1，16 B 随机盐；参数随库存储，可在 `8 MiB–1 GiB / t=1–16 / p=1–8` 范围内校验。旧库沿用自身参数，修改主密码时会用新默认参数重写头部。
- **密钥层次**：主密码 → Argon2id → KEK（32 B，仅在栈上短暂存在）→ 包裹随机 DEK（32 B）→ HKDF-SHA256 派生子密钥 → AES-256-GCM。
- **载荷**：库元数据 JSON 整体加密；每个账号密码**单独** AEAD 封装，AAD 绑定账号 UUID，仅在查看/复制时解出单条。
- **完整性**：头部作 AAD；HMAC-SHA256 主密码 verifier；容器尾部 32 B SHA-256 校验和；写入后回读比对。
- **内存**：密钥与明文使用 `Zeroizing`，对话框 `Drop` 时清零；应用层字符串 `wipe()`；不写日志、不写崩溃转储。
- **随机性**：`getrandom`（Windows `BCryptGenRandom`），生成器保证字符类别覆盖。

### 4.3 容器格式（`.svvault` / `.svbak`）

```
magic(8) | version(2) | kdf_algo(1) | m(4) t(4) p(4) | salt_len(1) | salt(16)
| wrap_nonce(12) | dek_len(2) | wrapped_dek(48) | verifier(32)
| payload_nonce(12) | payload_len(8) | ciphertext(...) | sha256(32)
```

`STILLVLT` 为库文件，`STILLVBK` 为导出备份；两者结构相同，仅 magic 不同，便于恢复时区分来源。

### 4.4 威胁模型边界

防护：离线窃取库文件、剪贴板残留、写入中断损坏、误删误覆盖、多开并发写。

**不防**：已控制本机的恶意软件/Rootkit/键盘记录器/截屏；管理员权限的内存读取与冷启动取证；用户主动泄露、弱主密码、肩窥；硬件侧信道；操作系统被攻破。

**无后门**：忘记主密码即无法恢复，无找回、无厂商协助。

## 5. 测试与实测数据

- 单元测试 + 集成测试：见 [docs/05-build-report.md](docs/05-build-report.md)（测试数量、通过结果、覆盖率范围）。
- 独立测试报告（第三阶段）：[docs/04-test-report.md](docs/04-test-report.md)，当前缺陷修复记录见构建报告 §1。
- 体积 / 启动 / 内存实测（标注 Linux 或 Windows）：[docs/05-build-report.md](docs/05-build-report.md)。

## 6. 已知限制与未验证项

- Windows 产物由 Linux 交叉编译（`x86_64-pc-windows-gnu`）产出；**未在 Windows 10/11 实机运行验证**（当前环境无 Windows）。GitHub Actions 提供了 `windows-latest` 原生构建，但本仓库尚未在真实 CI 中跑过。
- Windows 专属能力（剪贴板历史/云剪贴板排除标记、锁屏检测、`MoveFileExW` 原子替换、单实例窗口聚焦）已按 Win32 API 实现，但仅通过编译验证，未实机验证。
- 未做代码签名，SmartScreen 会提示未知发布者。
- 未做自定义应用图标（使用系统默认）。
- 内存清零为「主动覆盖 + Drop 清零」，不是 `mlock`/防换页到页面文件；不承诺抗冷启动攻击。
- Argon2id 参数按基准机固定（64 MiB / t=12），未做低配机器的解锁耗时自适应；极慢机器可能接近 1.5 s 上限。
- 便携版未实现「配置随 exe 走」（V1.1 便携模式范围）。
- 自动锁定依赖应用内计时；系统休眠唤醒后按实际经过时间判断（未单独监听电源事件）。
- 界面为 egui 自绘，未做屏幕阅读器无障碍适配。

## 7. 目录结构

```
docs/                     PRD、创意简报、ADR
design/                   UI 规范、交接清单、可点击原型
crates/stillvault-core/   核心逻辑与密码学（含单元/集成测试）
crates/stillvault-app/    egui 桌面应用
installer/                NSIS 安装包脚本
scripts/                  交叉编译与打包脚本
.github/workflows/        windows-latest CI
```

## 8. 许可证

本项目使用 **MIT** 许可证，全文见仓库根目录 [LICENSE](LICENSE)。

Copyright (c) 2026 DlaoAyu

> v1.0.4 起应用内「关于与安全说明」、便携包 `离线说明.txt`、NSIS 安装包版权信息统一为 MIT。
