# 构建与验证报告（V1.0.3）

本文件只记录**实际执行并观察到结果**的测量；未在 Windows 实机验证的项目单独列出。
日期：2026-12-23。上一版（V1.0.2）报告数据保留在 git 历史中。

## 1. 版本与缺陷修复

版本由 `1.0.2` 升为 **`1.0.3`**（补丁版本）：修复测试终版复核发现的 R-01，并借此做了一次
**全量写路径审计**，把所有会写库的 UI 操作统一改为「克隆 → 在副本上修改 → 落盘成功（含滚动备份）
→ 提交内存」。容器格式、库文件兼容性、配置格式、KDF 参数均未变化，1.0.0/1.0.1/1.0.2 的库可直接打开。

| 编号 | 级别 | 根因 | 修复 | 回归验证 |
| --- | --- | --- | --- | --- |
| R-01 删除系统/环境先改内存后落盘 | P2 | 与 N-02 同构：`remove_system` / `remove_environment` 先改 `unlocked.vault` 再 `save_vault`，写盘失败时不回滚，选中项也会被改坏 | 新增 `app::update_transactional`（候选副本 → 修改 → `serialize` → 原子写入 → 提交）与 `App::commit_update` 统一入口；`delete_system_now` / `delete_env_now` 改为事务式，成功后重置选中项与详情 | 5 个单元测试（删除系统/环境成功与失败回滚、编辑类失败回滚）+ GUI 回归 `R-01a/R-01b`（含名称确认、备份、列表与详情同步） |

## 2. 全量写路径审计（本次重点）

审计口径：凡调用 `serialize` / `store.write` / `store.overwrite` 的路径，以及所有会修改
`unlocked.vault` 的 UI 操作。

| # | 写操作 | 位置 | 之前 | 现在 |
| --- | --- | --- | --- | --- |
| 1 | 新建 / 编辑系统 | `screens/dialogs.rs` SystemForm | 先改内存再保存 | `commit_update("保存系统")` |
| 2 | 新建 / 编辑环境 | `screens/dialogs.rs` EnvForm | 先改内存再保存 | `commit_update("保存环境")` |
| 3 | 新建 / 编辑账号 | `screens/dialogs.rs` AccountForm | 先改内存再保存 | `commit_update("保存账号")`，密码在副本内用 DEK 加密 |
| 4 | 删除账号 | `app.rs` | 1.0.2 已事务化（N-02） | 收敛到 `update_transactional` |
| 5 | **删除系统** | `screens/dialogs.rs` DeleteSystem | **先改内存再保存（缺陷）** | `App::delete_system_now` → `commit_update` |
| 6 | **删除环境** | `screens/dialogs.rs` DeleteEnv | **先改内存再保存（缺陷）** | `App::delete_env_now` → `commit_update` |
| 7 | 按名称重排系统 | `screens/workspace.rs` | 先改内存再保存 | `commit_update("重排系统顺序")` |
| 8 | 修改安全设置（自动锁定/剪贴板/最小化） | `screens/settings.rs` | 先改内存再保存 | `commit_update("修改安全设置")` |
| 9 | 重命名密码库 | `screens/settings.rs` | 先改内存再保存 | `commit_update("重命名密码库")` |
| 10 | 关闭剪贴板自动清除 | `screens/dialogs.rs` ClipboardRisk | 先改内存再保存 | `commit_update("修改剪贴板设置")` |
| 11 | CSV 导入 | `screens/import.rs` | 先应用再保存 | `commit_update("导入 CSV 前备份")`，`apply` 作用在副本上 |
| 12 | 备份合并 / 覆盖恢复 | `screens/backup.rs` | 先合并再保存 | `commit_update("恢复备份前备份")`，`merge`/`adopt` 作用在副本上 |
| 13 | 手动保存 / 创建快照 | `screens/settings.rs`、`backup.rs` | 直接写盘 | `save_vault` = 无修改的 `commit_update` |
| 14 | 修改主密码 | `screens/auth.rs` | 已是「先写新库，成功后才换会话」 | 保持不变（头部参数整体替换，不能只换 vault） |
| 15 | 异常恢复（覆盖库文件） | `screens/auth.rs` | 已是「覆盖成功后才重建会话」 | 保持不变 |

结论：
- `crates/stillvault-app/src` 中已不存在 `unlocked.as_mut()` 直接改库再保存的代码；UI 层对 `unlocked`
  的访问只剩下 `as_ref()` 只读。
- `save_vault` 只剩两个纯落盘调用点（导出前保存、手动快照），本身也走事务（`updated_at` 只在副本上改）。
- 写失败时统一表现：内存与磁盘都不变，界面弹「保存失败，库未做任何更改：…」，对话框保持打开，
  选中项不被破坏。

## 3. 构建环境

| 项目 | 值 |
| --- | --- |
| 系统 | Debian GNU/Linux 13 (trixie)，内核 6.18.5，x86-64 |
| CPU / 内存 | Intel Xeon Platinum 8582C，5 vCPU / 10 GB |
| Rust | rustc 1.96.0，Cargo 1.96.0 |
| 目标 | `x86_64-unknown-linux-gnu`、`x86_64-pc-windows-gnu`（mingw-w64） |
| 打包 | NSIS 3（makensis）、zip 3.0 |
| 辅助验证 | Xvfb 1280×800×24、Mesa llvmpipe 软件 GL、Wine 10.0、strace 6.13 |

## 4. 测试结果

```
cargo test --workspace
  stillvault（应用层 bin）    : 15 passed
  stillvault_core（单元测试） : 81 passed
  tests/pipeline.rs（集成）   : 6 passed
  合计 102 passed / 0 failed
```

日志：`test-evidence/retest-1.0.3/logs/cargo-test-workspace.log`。

V1.0.2 为 97 个；本次新增 5 个：

| 测试 | 覆盖 |
| --- | --- |
| `app::tests::delete_system_persists_before_commit` | R-01（删除系统成功：内存与落盘都删除、生成 .bak） |
| `app::tests::delete_system_keeps_vault_when_save_fails` | R-01（删除系统失败：内存与磁盘都不变） |
| `app::tests::delete_environment_persists_before_commit` | R-01（删除环境成功） |
| `app::tests::delete_environment_keeps_vault_when_save_fails` | R-01（删除环境失败：环境与账号都保留） |
| `app::tests::edit_rolls_back_when_save_fails` | R-01（编辑类写操作失败回滚，可写时正常提交） |

## 5. 产物体积（实测，1.0.3 重新构建）

| 产物 | 字节 | 人类可读 |
| --- | --- | --- |
| Linux debug 单文件（测试用） | 211,518,632 | 201 MiB |
| **Windows x64 exe** | **3,877,888** | **3.70 MiB** |
| 便携 ZIP | 2,027,189 | 1.93 MiB |
| **NSIS 安装包** | **1,824,771** | **1.74 MiB** |

对照 PRD 预算（安装包 ≤15 MB、安装后 ≤40 MB）：**达标**。便携 ZIP 内含 `stillvault.exe` + `离线说明.txt`；
NSIS 安装包已用 7-Zip 解析确认包含 `stillvault.exe`。

产物位置：

```
dist/StillVault-1.0.3-x64-portable.zip
dist/StillVault-Setup-1.0.3-x64.exe
target/x86_64-pc-windows-gnu/release/stillvault.exe
```

SHA-256（本次构建）：

```
56a9239b774a31a8340400e77773c25eba4fcc13df341fb457803530f97fa47e  stillvault.exe
d2756e5ebe2b965d7bcecbe8c00c461446e1f23248fee99b1c23977600c4cce4  StillVault-1.0.3-x64-portable.zip
9d0ee3d81fa1c6e7504c7f630c24ef2ce96a6c7eb802fc0d173efdf536852952  StillVault-Setup-1.0.3-x64.exe
```

便携包内 `stillvault.exe` 的 SHA-256 经 Wine 解压后复算一致
（`test-evidence/retest-1.0.3/logs/wine103-exe-sha256.txt`）。

## 6. 启动与内存（实测）

| 指标 | 实测 | 说明 |
| --- | --- | --- |
| Linux 冷启动首帧 | 41 ms（多次 `--smoke` 落在 41–53 ms） | 与 1.0.2 持平 |
| Linux 解锁后空闲 RSS | 174.7 MB（HWM 177.3 MB） | Xvfb + Mesa llvmpipe 软件渲染，含驱动与字体开销 |
| Windows exe（Wine 10）启动首帧 | 299 ms | 非真机，含 Wine 加载开销 |
| 解锁（Argon2id 64 MiB/t=12，本机 release） | 604 ms（1.0.1 实测，1.0.3 未改参数） | 测试方独立实测 591.9 ms |

日志：`logs/mem-rss.txt`、`logs/mem-app.log`、`logs/wine103-smoke.log`。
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
| 运行时 `strace -f -e trace=network` | AF_INET/AF_INET6 连接 **0 次**（941 行网络系统调用记录，全部为本机 X11 的 AF_UNIX） | `s13-strace-network.log` |
| 依赖许可证清单 | 376 个包已列出，供安全审查 | `s13-licenses.txt` |

## 8. S-05 密钥清零证据

| 证据 | 内容 | 文件 |
| --- | --- | --- |
| 源码清单 | 34 处 `Zeroizing` / `zeroize()` / `wipe()` 使用点（排除测试） | `logs/s05-zeroize-inventory.txt` |
| 类型与行为测试 | `Dek = Zeroizing<[u8;32]>`；`wipe(&mut [u8])` 后缓冲区全部为 0 | `logs/s05-dek-wipe-test.log` |
| 落盘明文扫描 | 冒烟库副本中检索主密码、账号密码、用户名、系统名，命中数均为 0 | `logs/s05-plaintext-scan.log` |

**未执行项（如实说明）**：运行中进程的堆内存扫描（gcore/Volatility 级取证）。测试沙箱无 root、
无 ptrace 权限、无内存取证工具，且不属于可复现的自动化检查（见 `logs/s05-not-executed.txt`）。

## 9. GUI 回归（本环境实跑，Xvfb + xdotool 驱动真实窗口）

```
./scripts/gui-regression.sh
PASS B-01  账号行右键菜单可打开，首项「复制密码」写入剪贴板
PASS B-01b 右键菜单「复制用户名」生效
PASS B-03  Ctrl+C 复制密码生效
PASS B-03b Ctrl+Shift+C 复制用户名生效
PASS B-05  新建系统后详情面板切换到「未选择账号」空态
PASS N-02  删除账号已落盘（库哈希变化、生成 .bak、账号列表变化）
PASS N-01  库信息页「库文件」复制按钮写入完整库路径
PASS N-01b 库信息页「文件指纹」复制按钮写入与库文件一致的 SHA-256
PASS N-01c 关于页「数据位置 → 密码库」复制按钮写入完整库路径
PASS R-01a 删除环境已落盘（哈希变化、备份 4->6、列表与详情同步刷新 77679 像素）
PASS R-01b0 未输入系统名时「永久删除」不可用，库文件未被改写
PASS R-01b 删除系统已落盘（输入名称确认后生效、备份 6->8、列表与详情同步 92407 像素）
PASS B-04  确认口令不一致有错误提示，改正后提示自动清除
PASS N-01d 解锁页「库文件缺失」错误提示复制按钮可用
PASS B-06  冒烟模式退出后清理临时库且不写真实配置（退出码 0，残留 0）
==== GUI 回归结果：PASS=15 FAIL=0 ====
```

R-01 的 GUI 覆盖点：
- 删除环境确认框展示「将删除环境「生产」及其下 1 个账号。此操作不可撤销，保存前会自动生成滚动备份」；
- 删除系统确认框要求**逐字输入系统名**（macOS/中文均可，通过剪贴板粘贴），未输入时按钮禁用且不写盘；
- 两次删除后 `.bak` 数量 4→6→8，库文件 SHA-256 均变化，左侧系统/环境列表与右侧详情同步刷新；
- 删除后 toast 分别为「环境已删除，已自动生成快照备份」「系统已删除，已自动生成快照备份」。

证据目录：`test-evidence/retest-1.0.3/`

```
screenshots/   B-*/N-*/R-01-* 共 31 张真实窗口截图
logs/gui-regression.log        回归脚本完整输出（含每一步的剪贴板/哈希/像素断言值）
logs/session-{a,b,c,d}-app.log 四个会话的应用输出
logs/r01-vault-dir.txt         删除系统后的库目录（含 .bak1…）
logs/wine103-summary.txt       Wine 10.0 下 1.0.3 便携版冒烟结果
```

逐项截图对应关系：

| 项 | 截图 |
| --- | --- |
| B-01 / B-03 | `B-01-01`、`B-01-02`、`B-03-01-ctrl-c.png` |
| B-04 | `B-04-03`…`B-04-07` |
| B-05 | `B-05-01`…`B-05-03` |
| N-01 | `N-01-01`…`N-01-07` |
| N-02 | `N-02-01`…`N-02-03` |
| **R-01 删除环境** | `R-01-01-before-delete-env.png`、`R-01-02-delete-env-dialog.png`、`R-01-03-after-delete-env.png` |
| **R-01 删除系统** | `R-01-04-before-delete-system.png`、`R-01-05-delete-system-dialog.png`、`R-01-06-delete-system-typed.png`、`R-01-07-after-delete-system.png` |

手工核对补充（V1.0.0–1.0.2 已完成并保持通过）：初始化 4 步、错误密码节流、增删改、生成器、
显示 10 秒复原、搜索高亮、手动/自动锁定、单实例、库占用提示、损坏库恢复、备份导出/预览/合并、CSV 导入全流程。

## 10. 未验证 / 未覆盖项（如实列出）

1. **写失败的 GUI 路径**：GUI 无法可靠制造「磁盘不可写」（需只读介质或占满磁盘），
   系统/环境/账号/编辑类回滚均由单元测试覆盖（父路径为普通文件制造 `write` 失败）。
2. **`--smoke` 遗留配置污染（开发环境限定，本次不改）**：1.0.0 的冒烟模式会把临时库路径写进真实
   `config.json`；1.0.1 起冒烟强制使用一次性配置目录并在退出时清理，但**旧版本留下的配置文件不会自动
   修正**，在 Wine 前缀/开发机上再次启动会提示「库文件缺失」并进入恢复页。该文件只存在于开发与测试
   环境（`%APPDATA%\StillVault\config.json`），普通用户不会使用 `--smoke`，故按「开发环境限定」不修，
   删除该文件或用 `--vault` 指定库即可恢复。
3. **S-05 运行中进程堆内存取证**：环境无 root/ptrace 与取证工具，未执行（见 §8）。
4. Windows 10/11 真机运行：仅在 Wine 10 下冒烟通过；DPI、字体、GPU 驱动行为未验证。
5. Windows 剪贴板历史/云剪贴板排除标记未在真实系统验证。
6. 锁屏/休眠即锁（`OpenInputDesktop`）未在真实锁屏、休眠、多用户切换下验证。
7. `MoveFileExW` 原子替换的断电/强杀场景未在 NTFS 实机验证。
8. 单实例 `FindWindowW`+`SetForegroundWindow` 聚焦未实机验证。
9. NSIS 安装/卸载全流程未在 Windows 执行（安装包内容已校验；Wine 缺 32 位 WoW64，安装器无法运行）。
10. GitHub Actions 工作流未在真实 CI 运行。
11. 代码签名缺失，SmartScreen 会提示未知发布者。
12. 高 DPI 100%/125%/150%/200% 未逐档验证。
13. 低配机器解锁耗时未实测；按参数推算可能接近 1.5 s 上限。
14. **许可证文案不一致**：产物构建时写入的是 `License: TBD`（应用内「关于与安全说明」、
    便携包 `离线说明.txt`、NSIS 安装包说明），而仓库已在 v1.0.3 发布准备中确定为 **MIT**。
    本次只加许可证文件、未改产品代码、未重新构建，该文案在下一补丁版本修正。

## 11. 可复现构建

```bash
# Linux
cargo build --release -p stillvault-app

# 测试与回归
cargo test --workspace
./scripts/gui-regression.sh          # 输出到 test-evidence/retest-1.0.3/
STILLVAULT_EVID=$PWD/test-evidence/retest-1.0.3 ./scripts/security-checks.sh

# Windows x64（需 rustup target add x86_64-pc-windows-gnu + mingw-w64 + nsis）
./scripts/build-windows.sh

# KDF 基准
cargo run --release -p stillvault-core --example kdf_bench -- e2e 7
```

GUI 回归依赖 Xvfb + xdotool + xclip + ImageMagick，屏幕固定 1280×800；
本机 egui 缩放系数为 1.25，脚本内坐标均为物理像素；中文输入走剪贴板粘贴（`xdotool type` 不支持 CJK）。

CI：`.github/workflows/windows.yml`（windows-latest：测试 → release → 冒烟 → 上传产物）。
本仓库未在 GitHub 上实际运行过该工作流。

## 12. 许可证

本项目采用 **MIT** 许可证，全文见仓库根目录 `LICENSE`（Copyright (c) 2026 DlaoAyu），
公开仓库地址：`https://github.com/DlaoAyu/still-vault`。

发布准备说明：`LICENSE` 与许可证文案变更发生在 v1.0.3 的发布准备提交上，`v1.0.3` 标签
指向包含该提交的版本（产品代码与二进制内容与 §5 中的哈希一致，未重新构建）。
应用内与安装包内的 `License: TBD` 文案属于已知问题（见 §10 第 14 条），下一补丁修正。
