# 构建与验证报告（V1.0.1）

本文件只记录**实际执行并观察到结果**的测量；未在 Windows 实机验证的项目单独列出。
日期：2026-12-23。上一版（V1.0.0）报告数据保留在 git 历史中。

## 1. 版本与缺陷修复

版本由 `1.0.0` 升为 **`1.0.1`**（补丁版本）：修复 6 个测试缺陷并调整默认 KDF 参数；
容器格式、库文件兼容性、配置格式均未变化，旧库可直接打开。

| 编号 | 级别 | 根因 | 修复 | 回归验证 |
| --- | --- | --- | --- | --- |
| B-01 账号无法删除 | P1 | egui 0.29 的 `Label` 默认可选中（`selectable_labels=true`），会 `Sense::click_and_drag` 吞掉账号行文字区域的右键；行内也没有删除按钮 | 全局关闭标签文本选择（`theme.rs`），账号行新增「删除账号」图标；右键菜单原有逻辑恢复生效 | `scripts/gui-regression.sh`（右键→菜单→复制密码）+ 手工删除确认框截图 |
| B-02 KDF 低于下限 | P1 | 默认 Argon2id 工作因子偏低：47 MiB / t=3，实测 77–118 ms | 默认改为 **64 MiB / t=12 / p=1**，`MAX_T_COST` 放宽到 16；新增基准工具与参数断言 | `examples/kdf_bench.rs` 端到端解锁 mean **604 ms**；单元测试 `default_kdf_params_meet_security_budget` |
| B-03 Ctrl+C 不复制密码 | P2 | ① 可选中标签抢走 `Event::Copy`，把表格占位符「—」写入剪贴板；② 行控件可聚焦导致 `wants_keyboard_input()` 为真；③ egui/winit 把 Ctrl+C 转成 `Event::Copy`，原代码检查 `Key::C` 永远为假 | 关闭标签选择；行控件改为不可聚焦；快捷键改为读取 `Event::Copy`（Shift 区分用户名/密码）；仅在 Workspace 生效 | GUI 回归断言剪贴板等于密码；`copy_shortcut` 单元测试 |
| B-04 确认框改对后错误不消失 | P2 | 「两次不一致」错误只在点击下一步时写入，输入变化不会清除 | 新增 `refresh_confirm_error`，每帧在密码一致/确认框为空时清除该错误 | 3 个单元测试 + GUI 截图（修正后错误立即消失） |
| B-05 新建系统残留旧账号详情 | P2 | 新建系统只更新 `selection.system`，未清除 `env`/`account` | 新增 `Selection::reset_for_new_system`，新建系统后清空环境/账号与密码显示 | 单元测试 + GUI 截图（详情显示「未选择账号」空态） |
| B-06 `--smoke` 污染配置 | P2 | 冒烟进程把临时库路径写入真实配置，且不删除临时库 | 冒烟强制使用一次性配置目录（`stillvault-smoke-cfg-*`），退出时删除配置目录与临时库，且跳过配置保存 | GUI 回归断言无 `config.json`、无残留临时目录；Wine 冒烟后同样无残留 |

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
  stillvault（应用层 bin）    : 7 passed
  stillvault_core（单元测试） : 81 passed
  tests/pipeline.rs（集成）   : 6 passed
  合计 94 passed / 0 failed
```

V1.0.0 为 86 个；本次新增 8 个回归测试：

| 测试 | 覆盖缺陷 |
| --- | --- |
| `app::tests::ctrl_c_copies_password_when_not_typing` | B-03（Ctrl+C/Shift+C 目标判定） |
| `app::tests::ctrl_c_does_not_hijack_text_editing` | B-03（输入框聚焦时不抢占） |
| `app::tests::new_system_selection_drops_previous_account` | B-05 |
| `auth::tests::mismatch_error_clears_after_confirm_fixed` | B-04 |
| `auth::tests::mismatch_error_clears_when_confirm_emptied` | B-04 |
| `auth::tests::mismatch_error_stays_while_still_different` | B-04 |
| `auth::tests::refresh_does_not_touch_unrelated_errors` | B-04 |
| `crypto::tests::default_kdf_params_meet_security_budget` | B-02 |

原有 86 个加密/格式/备份/导入/搜索/校验测试全部保持通过。

## 4. KDF 基准（B-02）

测量工具（已入库，可复现）：

```bash
cargo run --release -p stillvault-core --example kdf_bench -- e2e 7
cargo run --release -p stillvault-core --example kdf_bench -- 65536 12 1 5
```

| 参数（m KiB / t） | 单次派生 mean | 说明 |
| --- | --- | --- |
| 47104 / 3（旧默认） | 118 ms | 低于 0.3 s 下限 |
| 65536 / 8 | 393 ms | 余量偏小 |
| 65536 / 10 | 500 ms | 可用 |
| **65536 / 12（新默认）** | **602 ms** | 采用 |
| 65536 / 16 | ~800 ms（线性估算） | 慢机可能超过 1.5 s |

端到端解锁（建库 → `format::unlock`，含 KDF、解密、结构校验，7 次采样）：

```
e2e unlock min=582.3ms mean=604.2ms max=690.4ms
```

结论：本机落在 PRD S-03 的 0.3–1.5 s 区间；KDF 峰值内存 64 MiB，符合 PRD 上限。
测试报告环境在同参数下约快 1.5 倍，估算新参数在测试环境约 0.39–0.45 s。
既有 1.0.0 库沿用自身参数；修改主密码会以新参数重写头部。详见 `docs/adr/0002-kdf-parameters.md`。

## 5. 产物体积（实测）

| 产物 | 字节 | 人类可读 |
| --- | --- | --- |
| Linux release 单文件 | 5,380,560 | 5.13 MiB |
| **Windows x64 exe** | **3,863,040** | **3.68 MiB** |
| 便携 ZIP | 2,020,629 | 1.93 MiB |
| **NSIS 安装包** | **1,821,096** | **1.74 MiB** |

对照 PRD 预算（安装包 ≤15 MB、安装后 ≤40 MB）：**达标**。安装包已用 7-Zip 解析确认含 `stillvault.exe`。

产物位置：

```
dist/StillVault-1.0.1-x64-portable.zip
dist/StillVault-Setup-1.0.1-x64.exe
target/x86_64-pc-windows-gnu/release/stillvault.exe
```

SHA-256（本次构建）：

```
e4416b9e024077cd5e6a1464d443025913fd15b9602d523ff307999b290cbb02  stillvault.exe
c4cbe0dc71d9e9b8905d51faf52906810b6e3502c313d95aae32a4779402196e  StillVault-1.0.1-x64-portable.zip
534d873b890c12ae2cde02847a74b79618b33043481f942aba0137ba3d5f7303  StillVault-Setup-1.0.1-x64.exe
```

## 6. 启动与内存（实测）

| 指标 | 实测 | 说明 |
| --- | --- | --- |
| Linux 冷启动首帧 | 45–60 ms（多次 `--smoke`） | 与 1.0.0 持平 |
| Linux 解锁后空闲 RSS | 163.3 MB（HWM 165.7 MB） | Xvfb + Mesa llvmpipe 软件渲染，含驱动与字体开销 |
| Windows exe（Wine 10）启动首帧 | 268 ms | 非真机，含 Wine 加载开销 |
| 解锁（新参数，本机 release） | 604 ms | 见 §4 |

PRD 空闲内存预算 ≤80 MB；Linux 软件渲染环境未达标，Windows 真机私有工作集仍未实测。

## 7. 离线验证（实测）

`strace -f -e trace=network` 下完成「建库→解锁→工作区」冒烟：

```
AF_INET / AF_INET6 套接字数量：0
仅有 AF_UNIX（本地 X11 显示服务）
```

V1.0.1 代码变更未引入任何网络能力。

## 8. 回归与冒烟记录

自动（可复跑）：

```
cargo test --workspace                  # 94 passed
./scripts/gui-regression.sh             # B-01 / B-03 / B-06
PASS B-01 账号行右键菜单可打开且“复制密码”生效
PASS B-03 Ctrl+C 复制密码
PASS B-06 冒烟不写配置且清理临时库
```

手工截图核对（Xvfb + xdotool 驱动真实窗口）：

| 流程 | 结果 |
| --- | --- |
| B-01 右键用户名文字 | 菜单出现：复制密码/复制用户名/编辑账号/删除账号… |
| B-01 行内删除图标 | 打开「删除账号」确认框，提示将自动生成滚动备份 |
| B-02 新建库解锁 | 新参数建库，解锁约 0.6 s 进入工作区 |
| B-03 Ctrl+C | 剪贴板为密码，提示「密码已复制，20 秒后自动清除剪贴板」 |
| B-03 Ctrl+Shift+C | 剪贴板为用户名，提示「用户名已复制…」 |
| B-04 初始化第 2 步 | 不一致时显示错误；改正确后错误立即消失，仍停留在第 2 步 |
| B-05 新建系统 | 右侧详情显示「未选择账号」空态，不再残留上一系统账号 |
| B-06 `--smoke` | 不生成 `config.json`，退出后无临时库残留（Linux 与 Wine 均验证） |

V1.0.0 已完成并保持通过的手工项：初始化 4 步、错误密码节流、增删改、生成器、显示 10 秒复原、
搜索高亮、手动/自动锁定、单实例、库占用提示、损坏库恢复、备份导出/预览/合并、CSV 导入全流程。

## 9. 未在 Windows 实机验证的部分（如实列出）

1. Windows 10/11 真机运行：仅在 Wine 10 下冒烟通过；DPI、字体、GPU 驱动行为未验证。
2. Windows 剪贴板历史/云剪贴板排除标记未在真实系统验证。
3. 锁屏/休眠即锁（`OpenInputDesktop`）未在真实锁屏、休眠、多用户切换下验证。
4. `MoveFileExW` 原子替换的断电/强杀场景未在 NTFS 实机验证。
5. 单实例 `FindWindowW`+`SetForegroundWindow` 聚焦未实机验证。
6. NSIS 安装/卸载全流程未在 Windows 执行（安装包内容已校验）。
7. GitHub Actions 工作流未在真实 CI 运行。
8. 代码签名缺失，SmartScreen 会提示未知发布者。
9. 高 DPI 100%/125%/150%/200% 未逐档验证。
10. 低配机器解锁耗时未实测；按参数推算可能接近 1.5 s 上限。

## 10. 可复现构建

```bash
# Linux
cargo build --release -p stillvault-app

# 测试与回归
cargo test --workspace
./scripts/gui-regression.sh

# Windows x64（需 rustup target add x86_64-pc-windows-gnu + mingw-w64 + nsis）
./scripts/build-windows.sh

# KDF 基准
cargo run --release -p stillvault-core --example kdf_bench -- e2e 7
```

CI：`.github/workflows/windows.yml`（windows-latest：测试 → release → 冒烟 → 上传产物）。
本仓库未在 GitHub 上实际运行过该工作流。
