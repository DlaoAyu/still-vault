# 构建与验证报告（V1.0.5）

本文件只记录**实际执行并观察到结果**的测量；未在 Windows 实机验证的项目单独列出（§8）。
日期：2026-12-23。上一版（V1.0.4）报告保留在 git 历史中。

## 1. 版本与修复清单

版本由 `1.0.4` 升为 **`1.0.5`**（补丁版本）。加密容器、KDF 参数、AAD 绑定与写库事务
均未改动，1.0.0–1.0.4 的库可直接打开。

> KDF 口径（D-01 更正）：正式库默认 **Argon2id m=65536 KiB（64 MiB）/ t=12 / p=1，盐 16 B**
> （见 `crates/stillvault-core/src/crypto.rs` 与 ADR 0002）；`8 MiB / t=1` 只是 `--smoke`
> 冒烟临时库的快速参数，关于页在冒烟模式下显示的正是该值，不能当作正式参数。

| 编号 | 问题 | 根因 | 修复 | 验证 |
| --- | --- | --- | --- | --- |
| T-01 | 关闭到托盘后，左键点击托盘图标无法重新打开主窗口 | 隐藏到托盘调用 `ViewportCommand::Visible(false)`：winit 认为窗口不可见后不再派发重绘，`App::update → tick → tray.poll()` 随之停摆，托盘投递的 `ShowWindow` 永远无人处理 | 隐藏改用 Win32 `ShowWindow(SW_HIDE)`（winit 仍认为可见，250ms 轮询照常）；托盘线程收到左键/双击/菜单「显示」时**先直接** `platform::show_main_window()` 再投递指令 | Wine 冒烟 W-04/W-05/W-06：隐藏后左键、双击、菜单三路均恢复可见且聚焦 |
| T-02 | 恢复时未处理最小化状态；只设可见不置前 | `focus_existing_window()` 只有 `FindWindowW(标题)` + `SW_RESTORE` + `SetForegroundWindow`，对隐藏窗口、前台锁、其他进程同名窗口都不可靠 | 新增 `platform::main_hwnd()`（`EnumWindows` + 进程号过滤 + 排除托盘窗口/无标题辅助窗口）、`show_main_window()`（`IsIconic` → `SW_RESTORE`，再 `SW_SHOW` + `BringWindowToTop` + `SetForegroundWindow`，失败时 `AttachThreadInput` 后重试并 `SetFocus`）、`hide_main_window()`（`SW_HIDE`） | GUI 等价回归 S-03；Wine W-04–W-07 断言 `_NET_ACTIVE_WINDOW` 为静匣窗口 |
| T-03 | 隐藏状态下再次启动会开第二个窗口/进程，或唤不出已有窗口 | 单实例只有文件锁 + 按标题找窗口，缺主动信令；已有实例窗口尚未创建时找不到窗口 | 保留 `instance.lock` 文件锁为唯一性权威；Windows 新增自动复位命名事件 `Local\StillVault.Show.1`：主实例 `CreateEventW` + watcher 线程，第二个进程 `OpenEventW` 重试（上限 2s）后 `SetEvent` 并退出；watcher 收到信号后在 3s 内反复 `show_main_window()`，覆盖「窗口尚未创建」的竞态。事件不可用（旧版本实例）时退化为按标题/进程号查找 | Wine W-07：隐藏后二次启动 → 第二个进程 0 退出（约 1.6s 含 Wine 启动），已有窗口可见且聚焦、原实例仍在；Linux S-02/S-03：二次启动 42ms 退出、仍只有 1 进程 1 窗口 |
| T-04 | 隐藏状态下点托盘「退出静匣」不退出（隐患） | 与 T-01 同源：窗口隐藏后主线程不再轮询托盘指令，`TrayCommand::Quit` 无人处理 | 托盘线程收到「退出」时：①立即清空剪贴板；②先投递 `Quit` 再 `wake_main_window()`（投递一次 `WM_PAINT` 唤醒主线程）；③兜底 1.5s 后强制退出（库文件均为临时文件 + 原子替换，不会损坏）。主线程能跑到时仍走 1.0.4 的「锁定 → 清剪贴板 → 关闭」流程 | Wine W-08：隐藏后菜单退出 → 进程退出、无遗留进程；W-09 退出后可再次启动（实例锁已释放） |
| R-05 | 隐藏到托盘后「20 秒自动清除剪贴板」暂停，复制密码后隐藏超 20s 仍可粘贴 | 清除挂在 `App::tick`，隐藏后 egui 帧循环静止，到期判定不再执行 | 新增独立线程 `clipwatch.rs`：按绝对 deadline `recv_timeout`，到期读剪贴板比对 SHA-256 指纹，只清仍属本次复制的内容；新复制覆盖旧 deadline；锁定/退出立即清；`Drop` 结束线程。测试开关 `STILLVAULT_CLIPBOARD_TTL_SECS` | 单测 6 条（含短 TTL + 注入后端/时钟）；Linux GUI S-05（TTL=2s）5 条断言；Wine W-10 隐藏状态下到期清空 |

`1.0.4` 已有能力保持不动：托盘退出前 `lock_now(Manual)` + 清剪贴板、单实例文件锁、
exe/托盘/安装包 7 尺寸图标、关闭行为持久化、锁屏锁开关。本轮仅新增 1 个模块
（`instance.rs`）、扩展 `platform.rs` 与 `tray.rs`、把 `app.rs` 的两处托盘分支改为
「窗口命令」驱动。

## 2. 托盘交互实现（T-01 / T-02）

窗口命令映射抽成纯函数（`behavior.rs`），窗口代码只按命令执行：

| 输入 | 映射函数 | 窗口命令 | 实际动作 |
| --- | --- | --- | --- |
| 左键单击 `WM_LBUTTONUP` | `tray::event_action` → `behavior::tray_click_command` | `ShowAndFocus` | 还原/显示 + 置前 + 聚焦 |
| 双击 `WM_LBUTTONDBLCLK` | 同上 | `ShowAndFocus` | 同上 |
| 右键 `WM_RBUTTONUP` | 同上 | `Ignore` | 只弹菜单，不改窗口状态 |
| 菜单「显示主窗口」（ID 1） | `tray_menu_action` → `tray_menu_command` | `ShowAndFocus` | 同上 |
| 菜单「退出静匣」（ID 2） | 同上 | `QuitLocked` | 清剪贴板 → 锁定 → 关闭 |
| 关闭按钮（关闭行为=托盘） | `close_command` | `HideToTray` | `SW_HIDE` 隐藏，进程与托盘继续 |
| 关闭按钮（关闭行为=退出） | `close_command` | `QuitLocked` | 直接退出 |

实现要点：

- `tray.rs` 的窗口过程不再直接比较消息常量，统一走 `event_action()`；
  `request_show()` 先 `platform::show_main_window()` 再 `send(TrayCommand::ShowWindow)`，
  即使主线程此刻没有重绘也不会丢动作。
- `app.rs::show_window()` 补发 `Minimized(false)` / `Visible(true)` / `Focus` 同步 egui 侧状态。
- `main_hwnd()` 只认本进程窗口：`EnumWindows` + `GetWindowThreadProcessId` 过滤 pid，
  跳过类名 `StillVaultTrayWnd` 与无标题的 winit 辅助窗口，再按标题 `静匣 StillVault`
  精确命中，最后才退化为同进程第一个有标题窗口。
- 首次关闭到托盘的提示文案由「双击托盘图标」改为「单击或双击托盘图标」。

## 3. 单实例信令（T-03）

| 项目 | 内容 |
| --- | --- |
| 唯一性 | 仍是 `platform::acquire_app_lock()`：`config_dir()/instance.lock` + `fs2::try_lock_exclusive()`，未改动 |
| 信号 | Windows 命名事件 `Local\StillVault.Show.1`（自动复位），`Local\` 限定当前登录会话 |
| 主实例 | `instance::install()`：`CreateEventW` 成功后起 `stillvault-instance` 线程，`WaitForSingleObject(500ms)` 循环；收到信号 → `show_main_window_retry(3s)` |
| 第二实例 | 文件锁失败 → `instance::notify_existing(2s)`：`OpenEventW` + `SetEvent` 成功后立即退出；事件不存在（旧版本实例）时退化为 `show_main_window_retry(2s)` |
| 竞态 | 事件在 `run_native` 之前创建，第二个进程即使更早启动也会在 2s 内重试 `OpenEventW`；watcher 侧再等窗口创建 |
| 非 Windows | 无事件能力，`notify_existing` 与 `show_main_window_retry` 立即返回，第二进程立刻退出（不白等） |
| 单测 | `instance::tests`：`role_for` 映射、`keep_retrying`（成功/超时）、事件名为会话本地且超时为正 |

### 3.1 剪贴板到期清除（R-05）

| 项目 | 内容 |
| --- | --- |
| 模块 | 新增 `crates/stillvault-app/src/clipwatch.rs`（后台线程 + 可注入剪贴板后端与时钟） |
| 计时 | `arm(digest, seconds, now)` 计算绝对 deadline，线程 `recv_timeout` 到点即处理，**不依赖 egui 帧循环** |
| 安全判别 | 到期读取剪贴板并比对 SHA-256；仅当内容仍等于本次复制写入值且非空才清空，用户之后复制的内容保留 |
| 取消 | 新复制覆盖旧 deadline；锁定调 `clear_now()`（立即清 + 取消）；`Drop` 发送 `Shutdown` 结束线程 |
| 提示 | 到期结果通过 mpsc 回传，UI 恢复后显示「剪贴板已清除」Toast（提示不影响清除本身） |
| 测试开关 | `STILLVAULT_CLIPBOARD_TTL_SECS` 覆盖 TTL（GUI/Wine 用 2 秒），不写入配置、不影响正式用户 |

## 4. 测试结果

### 4.1 单元 / 集成

```
cargo test --workspace
  stillvault（应用层 bin）    : 42 passed   （1.0.4 为 28，本轮 +14）
  stillvault-core（核心库）   : 90 passed
  tests/pipeline.rs（集成）   :  6 passed
  合计                        : 138 passed / 0 failed
```

本轮新增 14 条单测（8 条托盘/单实例 + 6 条剪贴板计时）：

| 模块 | 测试 | 覆盖点 |
| --- | --- | --- |
| `behavior` | `tray_clicks_restore_window` | 左键/双击 → `ShowAndFocus`；右键/未知 → `Ignore` |
| `behavior` | `tray_menu_maps_to_window_commands` | 菜单显示 → `ShowAndFocus`；菜单退出 → `QuitLocked` |
| `behavior` | `close_maps_to_hide_or_quit` | 关闭行为 × 托盘可用性 → `HideToTray` / `QuitLocked` |
| `tray` | `tray_messages_map_to_clicks` | `WM_LBUTTONUP`/`WM_LBUTTONDBLCLK`/`WM_RBUTTONUP`/其他消息 |
| `tray` | `left_and_double_click_restore_window` | 消息 → 点击类型 → 窗口命令全链路 |
| `instance` | `lock_result_decides_role` | 文件锁结果 → 主/从角色 |
| `instance` | `retry_stops_on_success_or_timeout` | 找到即停、超时放弃 |
| `instance` | `event_name_is_session_local` | 事件名限定会话、超时为正 |
| `clipwatch` | `expiry_action_only_clears_own_content` | 内容指纹一致才清，用户新内容保留 |
| `clipwatch` | `wait_until_never_negative` | 绝对 deadline 等待时长不为负 |
| `clipwatch` | `clears_after_deadline_without_ui_ticks` | 无任何 UI 调用，后台线程到期清除 |
| `clipwatch` | `keeps_user_replacement` | 到期时内容已被替换则不清 |
| `clipwatch` | `new_copy_replaces_old_deadline` | 新复制取消旧计时 |
| `clipwatch` | `cancel_and_clear_now` | 取消 / 立即清除两条路径 |

### 4.2 GUI / 等效回归（Linux + Xvfb）

| 脚本 | 结果 | 覆盖 |
| --- | --- | --- |
| `scripts/gui-regression.sh`（历史主流程） | **15 / 15 PASS** | B-01/B-01b/B-03/B-03b/B-04/B-05/B-06/N-01/N-01b/N-01c/N-01d/N-02/R-01a/R-01b0/R-01b |
| `scripts/gui-regression-1.0.4.sh` | **8 / 8 PASS** | 表头对齐、服务名、地址复制、关闭行为、锁屏开关、环境分组、切换环境、Ctrl+C |
| `scripts/gui-regression-1.0.5.sh`（新增） | **14 / 14 PASS** | 二次启动进程退出码 0 且 42ms 退出；仍 1 进程 / 1 窗口；窗口可见、标题不变；关闭窗口后进程退出、实例锁释放、可再次启动；**S-05 剪贴板 TTL=2s**：复制后 1s 保留、到期清空、新复制取消旧计时 |

说明：Linux 构建没有系统托盘（`Tray::new()` → `None`），「隐藏到托盘 → 托盘命令 → 恢复」
无法在本层验证，改由 §4.3 的 Wine 真实 Windows 二进制冒烟覆盖；Linux 侧只验证
「单实例」「退出释放锁」等与平台无关的部分，已在脚本头部注明。

### 4.3 Windows 二进制冒烟（Wine + Xvfb + openbox）

`scripts/win-tray-smoke.sh` 直接运行交叉编译出的 **Windows exe**，托盘动作用
`tools/win/tray_probe.c` 编译的小工具向托盘消息窗口投递与真实交互完全一致的消息
（`WM_APP+1` + `WM_LBUTTONUP` / `WM_LBUTTONDBLCLK`；`WM_COMMAND` + 菜单 ID），
二次启动则真的再 `wine` 跑一次 exe。日志：`test-evidence/retest-1.0.5/wine/win-tray-smoke.log`。

| 编号 | 断言 | 结果 |
| --- | --- | --- |
| W-01 | exe 在 Wine 下启动，主窗口标题为「静匣 StillVault」 | PASS |
| W-02 | 托盘消息窗口存在（`Shell_NotifyIconW` 注册成功，托盘能力为真） | PASS |
| W-03 | 关闭到托盘：窗口从可见列表消失，进程继续运行 | PASS |
| W-04 | 隐藏后左键单击托盘 → 窗口可见且处于前台 | PASS |
| W-05 | 隐藏后双击托盘 → 窗口可见且处于前台 | PASS |
| W-06 | 隐藏后菜单「显示主窗口」 → 窗口可见且处于前台 | PASS |
| W-07 | 隐藏后二次启动：第二个进程退出码 0、约 1.6s 退出；已有窗口可见且聚焦；原实例仍在 | PASS |
| W-08 | 隐藏后菜单「退出静匣」 → 进程退出（约 2.8s，含探针启动与兜底）、无遗留进程 | PASS |
| W-09 | 退出后再次启动成功（实例锁已释放） | PASS |
| W-10 | **隐藏状态下剪贴板到期自动清除**（R-05）：TTL=2s，Ctrl+C 复制密码 → 关闭到托盘 → 等 4s → 剪贴板为空 → 恢复后仍为空 | PASS（4 条断言） |

合计 **24 条断言全部 PASS**（W-03/W-05/W-06 各含 2 条「隐藏」子断言，W-10 含 4 条）。
截图：`test-evidence/retest-1.0.5/wine/shots/`（W-01 启动、W-03 隐藏、W-04 左键恢复、
W-05 双击恢复、W-06 菜单恢复、W-07 二次启动后、W-09 重启、W-10 复制/到期/恢复）。

**证据口径（D-02）**：本表以 `win-tray-smoke.log` 的断言日志为主证据；截图为辅，每张图左上角
都叠加了「步骤 + 时间戳」，并因界面状态不同而各自不同（W-04～W-07 的 MD5 已互不相同，
可直接 `md5sum` 核对）。Wine 前缀内已注入 Noto CJK 作为 `msyh.ttc`，截图中文可读。

### 4.4 关于页版本

`test-evidence/retest-1.0.5/regression/15-about-1.0.5.png`：关于页显示
「版本 1.0.5 · linux-x86_64 · V1.0」，版本号取自 `CARGO_PKG_VERSION`，随构建自动更新。

## 5. 构建环境

| 项目 | 值 |
| --- | --- |
| 系统 | Debian GNU/Linux 13 (trixie)，x86-64 |
| Rust | rustc 1.96.0 |
| 目标 | `x86_64-unknown-linux-gnu`、`x86_64-pc-windows-gnu`（mingw-w64） |
| 打包 | NSIS 3（makensis）、zip 3.0 |
| GUI 证据 | Xvfb 1920×1200×24 / 2560×1600×24、Mesa llvmpipe 软件 GL、xdotool、xclip、ImageMagick、openbox |
| Windows 冒烟 | Wine 10.0（Debian `wine`/`wine64` 包）+ Xvfb + openbox |
| 图标工具 | icoutils（wrestool/icotool 0.32）、Pillow 11.1 |

## 6. 产物与 SHA-256

| 产物 | 字节 | SHA-256 |
| --- | --- | --- |
| StillVault-Setup-1.0.5-x64.exe | 1,880,943 | `1f131f392a7045f29ba0bca3bcfe0d3dcba679000a53dccc2d31ef22b0c3400d` |
| StillVault-1.0.5-x64-portable.zip | 2,097,859 | `92a4b2f2f00a2093106c029e6d237f4d67dfc34099794c6a6c82667249166315` |
| stillvault.exe（包内 / 交叉编译输出） | 3,975,168 | `b697f0638a5fcd71b0608917e7f8030e576aa6d1fadcdeb3b14bfbaba5321ce8` |

校验：`sha256sum -c` 全通过；`unzip -t` 无错误；便携包内 `stillvault.exe` 与交叉编译输出
哈希一致；`wrestool -l` 显示 exe 与安装包各含 7 个 icon（16/24/32/48/64/128/256）+ 1 个
group icon，`icotool -l assets/stillvault.ico` 同为 7 个尺寸。

## 7. 已知限制与未验证项

1. **Windows 10/11 实机未运行**：本轮只在 Wine 10.0 下跑了真实 Windows 二进制。
   Wine 的消息循环与 Shell 托盘实现与真机存在差异（例如隐藏窗口的 `WM_PAINT`
   是否派发），因此「隐藏状态点退出」在真机上可能走 1.5s 兜底退出而不是优雅关闭；
   两种路径都保证进程退出且剪贴板已清空。真机验证步骤见发布说明第 6 节。
2. **托盘图标外观 / 悬停提示 / 任务栏图标**：Wine 下无法呈现 Windows 通知区域外观，
   仍以资源校验（7 尺寸 + group icon）与图标预览图代替。
3. **前台聚焦的极端情况**：`SetForegroundWindow` 受 Windows 前台锁限制，已加
   `AttachThreadInput` 兜底；若系统策略更严（如被其他应用全屏独占），聚焦可能只到
   任务栏闪烁级别，属系统限制。
4. 高 DPI 截图取自 Xvfb + 软件渲染，字体栅格与 Windows 有差异，逻辑布局一致。
5. 代码签名缺失，SmartScreen 会提示未知发布者。
6. 隐藏到托盘期间 UI 帧循环基本静止，Toast 与倒计时文案等界面提示会等窗口恢复才更新；
   剪贴板到期清除已移到独立线程（R-05），不再受影响；托盘「退出」仍在托盘线程立即清剪贴板。
7. 源码包用 `git archive` 生成（不含 `.git`、`target`），与 1.0.4 的整目录 zip 不同。
