# 构建与验证报告（V1.0.2）

本文件只记录**实际执行并观察到结果**的测量；未在 Windows 实机验证的项目单独列出。
日期：2026-12-23。上一版（V1.0.1）报告数据保留在 git 历史中。

## 1. 版本与缺陷修复

版本由 `1.0.1` 升为 **`1.0.2`**（补丁版本）：修复复测提出的 2 个 P2 缺陷（N-01、N-02），
容器格式、库文件兼容性、配置格式、KDF 参数均未变化，1.0.1 的库可直接打开。

| 编号 | 级别 | 根因 | 修复 | 回归验证 |
| --- | --- | --- | --- | --- |
| N-01 非敏感字段无法选中/复制 | P2 | 1.0.1 为修复 B-01/B-03 全局关闭了标签可选（`selectable_labels=false`），顺带让库路径、文件指纹、关于页路径、错误提示都无法选中复制 | 不恢复全局可选（否则右键菜单会再次被吞）；改为**显式复制按钮**：新增 `widgets::copy_icon`（点击 `ctx.copy_text`，1.5 s「已复制」反馈）与 `widgets::kv_row_copy`（键值行右侧复制按钮）；应用于设置→库信息的「库文件」「文件指纹」、关于页「数据位置」（密码库/滚动备份/配置）与「构建与可验证信息」（版本/构建目标/程序 SHA-256/库文件 SHA-256）、Danger/Warn 提示条（`notice`）与致命错误页（`render_fatal`） | GUI 回归断言剪贴板内容等于库路径、等于库文件 SHA-256、等于错误提示原文；截图 `N-01-*.png` |
| N-02 删除账号先改内存再落盘 | P2 | `remove_account` 先修改 `unlocked.vault` 再调用 `save_vault`，保存失败时内存已被改动（不回滚），选中项仍指向已删除账号 | 新增 `format::UnlockedVault::serialize_with(&Vault)`（不改 `self.vault`）与 `app::delete_account_transactional`：**克隆库 → 在副本上删除 → 序列化 → 原子写入（含滚动备份）→ 写入成功后才提交内存**；失败时提示「删除失败，库未做任何更改」并保持对话框与选中项 | 单元测试 `delete_account_persists_before_commit`、`delete_account_keeps_vault_when_save_fails`；GUI 回归断言删除后库哈希变化、生成 `.bak` 快照、账号列表变化 |

V1.0.1 已修复的 6 个缺陷（B-01～B-06）说明保留在 git 历史与本文件 §8 的回归清单中。

## 2. 构建环境

| 项目 | 值 |
| --- | --- |
| 系统 | Debian GNU/Linux 13 (trixie)，内核 6.18.5，x86-64 |
| CPU / 内存 | Intel Xeon Platinum 8582C，5 vCPU / 10 GB |
| Rust | rustc 1.96.0，Cargo 1.96.0 |
| 目标 | `x86_64-unknown-linux-gnu`、`x86_64-pc-windows-gnu`（mingw-w64） |
| 打包 | NSIS 3（makensis）、zip 3.0 |
| 辅助验证 | Xvfb 1280×800×24、Mesa llvmpipe 软件 GL、Wine 10.0、strace 6.13 |

## 3. 测试结果

```
cargo test --workspace
  stillvault（应用层 bin）    : 10 passed
  stillvault_core（单元测试） : 81 passed
  tests/pipeline.rs（集成）   : 6 passed
  合计 97 passed / 0 failed
```

日志：`test-evidence/retest-1.0.2/logs/cargo-test-workspace.log`、
`test-evidence/retest-1.0.2/logs/n02-app-unit-tests.log`。

V1.0.1 为 94 个；本次新增 3 个：

| 测试 | 覆盖 |
| --- | --- |
| `app::tests::delete_account_persists_before_commit` | N-02（成功路径：库文件已写、内存提交、选中项清空） |
| `app::tests::delete_account_keeps_vault_when_save_fails` | N-02（失败路径：父路径是文件制造写失败，库与选中项完全不变） |
| `app::tests::dek_is_zeroizing_and_wipe_clears_buffers` | S-05（`Dek` 为 `Zeroizing`，`wipe` 后缓冲区全 0） |

## 4. KDF 基准（B-02，1.0.1 起沿用）

默认参数 **Argon2id 64 MiB / t=12 / p=1**。本机实测端到端解锁 mean 604 ms；
测试方在复测环境独立实测 **mean 591.9 ms**，落在 PRD S-03 的 0.3–1.5 s 区间内，1.0.2 未改动。

```bash
cargo run --release -p stillvault-core --example kdf_bench -- e2e 7
```

## 5. 产物体积（实测，1.0.2 重新构建）

| 产物 | 字节 | 人类可读 |
| --- | --- | --- |
| Linux debug 单文件（测试用） | 211,518,632 | 201 MiB |
| **Windows x64 exe** | **3,868,160** | **3.69 MiB** |
| 便携 ZIP | 2,022,233 | 1.93 MiB |
| **NSIS 安装包** | **1,822,491** | **1.74 MiB** |

对照 PRD 预算（安装包 ≤15 MB、安装后 ≤40 MB）：**达标**。便携 ZIP 内含 `stillvault.exe` + `离线说明.txt`；
NSIS 安装包已用 7-Zip 解析确认包含 `stillvault.exe`。

产物位置：

```
dist/StillVault-1.0.2-x64-portable.zip
dist/StillVault-Setup-1.0.2-x64.exe
target/x86_64-pc-windows-gnu/release/stillvault.exe
```

SHA-256（本次构建）：

```
ed0ed35f3270d748ae6d0b3ae0d33b79bdccf02aeece418c2e7f8519ed33f0b0  stillvault.exe
487a8e1e62effb52ee99c2cde8939d513d06c2b4ea0288997d522f4728bfbfc4  StillVault-1.0.2-x64-portable.zip
5451b625de4e85bd88a9a855d65bc82fcb7c7e0d049ed5a98ca75f5a4a386595  StillVault-Setup-1.0.2-x64.exe
```

便携包内 `stillvault.exe` 的 SHA-256 经 Wine 解压后复算一致
（`test-evidence/retest-1.0.2/logs/wine102-exe-sha256.txt`）。

## 6. 启动与内存（实测）

| 指标 | 实测 | 说明 |
| --- | --- | --- |
| Linux 冷启动首帧 | 46 ms（多次 `--smoke` 落在 41–53 ms） | 与 1.0.1 持平 |
| Linux 解锁后空闲 RSS | 173.4 MB（HWM 176.0 MB） | Xvfb + Mesa llvmpipe 软件渲染，含驱动与字体开销 |
| Windows exe（Wine 10）启动首帧 | 254 ms | 非真机，含 Wine 加载开销 |
| 解锁（新参数，本机 release） | 604 ms | 见 §4 |

日志：`logs/mem-rss.txt`、`logs/mem-app.log`、`logs/wine102-smoke.log`。
PRD 空闲内存预算 ≤80 MB；Linux 软件渲染环境未达标，Windows 真机私有工作集仍未实测。

## 7. 离线验证（S-13，可复现）

`scripts/security-checks.sh` 的检查项与结果（日志 `logs/security-checks.log`）：

| 检查 | 结果 | 证据文件 |
| --- | --- | --- |
| `cargo tree` 依赖树（Linux / Windows 两个目标） | 0 个 HTTP/TLS/socket 客户端依赖 | `s13-cargo-tree-*.log` |
| `Cargo.lock` 包名核对 | 无 reqwest/hyper/curl/openssl/rustls 等 | `s13-cargo-lock-packages.txt` |
| `Cargo.lock` 中的 `tokio` 来源 | 仅经 `wasm-bindgen-futures` 的 WASM 目标引入，不参与 Linux/Windows 编译 | `s13-tokio-provenance.txt` |
| Windows 产物 PE 导入表 | 26 个 DLL，无 WININET/WINHTTP/WS2_32/WSOCK32/URLMON/WLDAP32 | `s13-pe-imports.txt` |
| Linux ELF 依赖 | 未链接 libcurl/libssl/crypto | `s13-elf-needed.txt` |
| 运行时 `strace -f -e trace=network` | AF_INET/AF_INET6 连接 **0 次**（942 行网络系统调用记录，全部为本机 X11 的 AF_UNIX） | `s13-strace-network.log` |
| 依赖许可证清单 | 376 个包已列出，供安全审查 | `s13-licenses.txt` |

复跑：

```bash
./scripts/security-checks.sh
```

## 8. S-05 密钥清零证据

| 证据 | 内容 | 文件 |
| --- | --- | --- |
| 源码清单 | 34 处 `Zeroizing` / `zeroize()` / `wipe()` 使用点（排除测试） | `logs/s05-zeroize-inventory.txt` |
| 类型与行为测试 | `Dek = Zeroizing<[u8;32]>`；`wipe(&mut [u8])` 后缓冲区全部为 0；`Dek` 归还堆内存时由 `Zeroizing` 擦除 | `logs/s05-dek-wipe-test.log` |
| 落盘明文扫描 | 冒烟库副本中检索主密码、账号密码、用户名、系统名，命中数均为 0 | `logs/s05-plaintext-scan.log` |

**未执行项（如实说明）**：运行中进程的堆内存扫描（gcore/Volatility 级取证）。原因是测试沙箱无 root、
无 ptrace 权限、无内存取证工具，且对运行中进程做可靠扫描需要「停止—扫描—恢复」与调试符号，
不属于可复现的自动化检查。现有证据为类型保证 + 行为测试 + 落盘明文扫描三者组合
（见 `logs/s05-not-executed.txt`）。

## 9. GUI 回归（本环境实跑，Xvfb + xdotool 驱动真实窗口）

```
./scripts/gui-regression.sh
PASS B-01  账号行右键菜单可打开，首项「复制密码」写入剪贴板（Smoke#Prod-2026）
PASS B-01b 右键菜单「复制用户名」生效（app_rw）
PASS B-03  Ctrl+C 复制密码生效（Smoke#Prod-2026）
PASS B-03b Ctrl+Shift+C 复制用户名生效（app_rw）
PASS B-05  新建系统后详情面板切换到「未选择账号」空态（详情区像素差异 52308）
PASS N-02  删除账号已落盘（库哈希变化、生成 .bak 快照、账号列表变化 64569 像素）
PASS N-01  库信息页「库文件」复制按钮写入完整库路径
PASS N-01b 库信息页「文件指纹」复制按钮写入与库文件一致的 SHA-256
PASS N-01c 关于页「数据位置 → 密码库」复制按钮写入完整库路径
PASS N-01d 解锁页「库文件缺失」错误提示复制按钮可用
PASS B-04  确认口令不一致有错误提示，改正后提示自动清除（区域差异 3616 像素）
PASS B-06  冒烟模式退出后清理临时库且不写真实配置（退出码 0，残留 0）
==== GUI 回归结果：PASS=12 FAIL=0 ====
```

证据目录：`test-evidence/retest-1.0.2/`

```
screenshots/   B-01/B-03/B-04/B-05/B-06/N-01/N-02 共 24 张真实窗口截图
logs/gui-regression.log        回归脚本完整输出（含每一步的剪贴板/像素断言值）
logs/session-{a,b,c,d}-app.log 四个会话的应用输出
logs/n02-vault-dir.txt         删除账号后的库目录（含 .bak1/.bak1.meta）
logs/wine102-summary.txt       Wine 10.0 下 1.0.2 便携版冒烟结果
```

逐项截图对应关系：

| 项 | 截图 |
| --- | --- |
| B-01 右键菜单 / 复制生效 | `B-01-01-account-context-menu.png`、`B-01-02-password-copied.png` |
| B-03 Ctrl+C | `B-03-01-ctrl-c.png` |
| B-04 初始化第 2 步不一致 → 改正 | `B-04-03-confirm-mismatch-filled.png`、`B-04-04-mismatch-error.png`、`B-04-05-mismatch-error-cleared.png`、`B-04-06-init-step3.png`、`B-04-07-workspace-after-create.png` |
| B-05 新建系统后空态 | `B-05-01-before-new-system.png`、`B-05-02-new-system-dialog.png`、`B-05-03-after-new-system.png` |
| B-06 冒烟隔离 | `logs/session-d-app.log` + `gui-regression.log` 中 B-06 段 |
| N-01 库信息/关于/错误提示复制 | `N-01-01`…`N-01-05`、`N-01-06-unlock-missing-vault.png`、`N-01-07-notice-copied.png` |
| N-02 删除账号 | `N-02-01-before-delete.png`、`N-02-02-confirm-dialog.png`、`N-02-03-after-delete.png` |

手工核对补充（V1.0.0/1.0.1 已完成并保持通过）：初始化 4 步、错误密码节流、增删改、生成器、
显示 10 秒复原、搜索高亮、手动/自动锁定、单实例、库占用提示、损坏库恢复、备份导出/预览/合并、CSV 导入全流程。

## 10. 未验证 / 未覆盖项（如实列出）

1. **N-02 保存失败的 GUI 路径**：GUI 无法可靠制造「写盘失败」（需只读介质或占满磁盘），
   该路径由单元测试 `delete_account_keeps_vault_when_save_fails` 覆盖（父路径为文件制造 `write` 失败）。
2. **S-05 运行中进程堆内存取证**：环境无 root/ptrace 与取证工具，未执行（见 §8）。
3. Windows 10/11 真机运行：仅在 Wine 10 下冒烟通过；DPI、字体、GPU 驱动行为未验证。
4. Windows 剪贴板历史/云剪贴板排除标记未在真实系统验证。
5. 锁屏/休眠即锁（`OpenInputDesktop`）未在真实锁屏、休眠、多用户切换下验证。
6. `MoveFileExW` 原子替换的断电/强杀场景未在 NTFS 实机验证。
7. 单实例 `FindWindowW`+`SetForegroundWindow` 聚焦未实机验证。
8. NSIS 安装/卸载全流程未在 Windows 执行（安装包内容已校验；Wine 缺 32 位 WoW64，安装器无法运行）。
9. GitHub Actions 工作流未在真实 CI 运行。
10. 代码签名缺失，SmartScreen 会提示未知发布者。
11. 高 DPI 100%/125%/150%/200% 未逐档验证。
12. 低配机器解锁耗时未实测；按参数推算可能接近 1.5 s 上限。

## 11. 可复现构建

```bash
# Linux
cargo build --release -p stillvault-app

# 测试与回归
cargo test --workspace
./scripts/gui-regression.sh          # 输出到 test-evidence/retest-1.0.2/
./scripts/security-checks.sh         # S-05 / S-13 检查与日志

# Windows x64（需 rustup target add x86_64-pc-windows-gnu + mingw-w64 + nsis）
./scripts/build-windows.sh

# KDF 基准
cargo run --release -p stillvault-core --example kdf_bench -- e2e 7
```

软件 GL 环境差异：GUI 回归依赖 Xvfb + xdotool + xclip + ImageMagick，屏幕固定 1280×800；
本机 egui 缩放系数为 1.25，脚本内坐标均为物理像素。

CI：`.github/workflows/windows.yml`（windows-latest：测试 → release → 冒烟 → 上传产物）。
本仓库未在 GitHub 上实际运行过该工作流。
