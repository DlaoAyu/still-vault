# 构建与验证报告（V1.0.4）

本文件只记录**实际执行并观察到结果**的测量；未在 Windows 实机验证的项目单独列出（§11）。
日期：2026-12-23。上一版（V1.0.3）报告保留在 git 历史中。

## 1. 版本与修复清单

版本由 `1.0.3` 升为 **`1.0.4`**（补丁版本）。本轮来自用户实机反馈的 4 项问题与后续追加的 3 项需求，
全部包含在同一个补丁内：

| 编号 | 问题 | 根因 | 修复 | 验证 |
| --- | --- | --- | --- | --- |
| L-01 | 布局贴边：页面/弹窗/空状态/Toast/错误页外边距不统一 | 各页面各自写死 `inner_margin`，工作区中央面板与环境标题栏没有统一内边距；窄窗口下环境标题栏内容互相挤压 | `theme.rs` 新增 `PAGE_PAD_X/PAGE_PAD_Y/CARD_PAD/GROUP_GAP/FIELD_GAP` 基线；三栏工作区中央面板加 16px 外边距、系统栏加 6px；环境标题栏改为「右侧操作区先占位 → 左侧标题/主机截断」；设置页分节间距统一 | 3 尺寸 × 3 缩放矩阵（9 张）+ 15 张页面/弹窗截图 |
| L-02 | 账号表格表头与内容不对齐 | `ui.allocate_ui_with_layout` 会收缩到内容宽度、`ui.add_sized` 会把文本居中，表头与数据行各写一套宽度 | 新增 `workspace::account_columns()` 单一口径计算列宽 + `place()` 精确矩形放置；表头与行共用同一结构体；窄窗口按 `ROW_PAD_X*2 + 120 + 固定列` 判定是否隐藏地址列 | 单元测试 3 条 + 截图像素检测（100% / 200% 偏差 0–1 px） |
| L-03 | 「地址/主机」列不能复制 | 仅密码/用户名有复制入口 | 账号行地址列、环境下主机各加复制按钮；账号右键菜单增加「复制地址」；复用 `ClipboardGuard` + 倒计时清除 + Toast | GUI：剪贴板 `db.internal`、Toast「地址已复制，20 秒后自动清除剪贴板」 |
| L-04 | 环境之间分割不明显 | 环境之间只有一个标题行，没有容器边界 | 环境改为卡片：1px 边框 + 8px 圆角 + 12px 组间距；44px 标题栏（`SURFACE_2` 背景、4px 主题色竖条、名称加粗、账号数徽标、底部分隔线）；空环境有独立空状态行 | 完整数据 + 空环境截图 |
| L-05 | 锁屏/休眠自动锁定无法关闭 | 系统事件与休眠检测硬编码为必然锁定 | `AppConfig.lock_on_session_lock`（`#[serde(default = "default_true")]`，旧配置默认 true）；设置页开关；判定收敛到 `behavior::session_event_locks(enabled, unlocked, event)`；空闲锁定独立判定不受影响 | 单元测试 4 条 + GUI `config.json` 断言 |
| L-06 | 缺应用图标 | 只有程序化绘制的标题栏标记 | 统一「盾 + 锁」图标（`scripts/make-icon.py`，Pillow 超采样）；生成 16/24/32/48/64/128/256 的 `.ico`；窗口图标 `ViewportBuilder::with_icon`；exe 资源 `build.rs` + `windres`；NSIS `MUI_ICON/MUI_UNICON`；快捷方式继承 exe | `icotool -l` 校验 exe 7 个尺寸 + group icon；安装包同样含 7 个尺寸 |
| L-07 | 最小化/关闭行为不可配置 | 无配置项，也没有托盘 | `AppConfig.close_behavior`（`Quit` / `MinimizeToTray`）；Windows 托盘线程（`Shell_NotifyIconW` + 隐藏消息窗口 + 右键菜单）；关闭到托盘首次提示；托盘「退出静匣」先 `lock_now` + 清剪贴板再关闭 | 状态机单测 4 条 + GUI 选项持久化；Linux 无托盘如实提示 |
| L-08 | 数据库账号缺「服务名」 | 数据模型无该字段 | `Account.service_name`（`#[serde(default)]`）`MAX_SERVICE_NAME = 120`；仅数据库类型系统展示；详情页空值「—」；保存/清空走 `commit_update` 事务路径 | 单元测试 3 条 + 应用层 1 条 + GUI 值复制校验 |
| L-09 | 账号无法修改所属环境 | 账号表单只展示环境，保存时位置固定 | 表单顶部环境下拉（同系统内全部环境，必填）；新增 `Vault::move_account_to_env`（同系统校验、同环境空操作、跨系统拒绝）；保存成功后选中项同步到新环境 | 核心 6 条 + 应用层 2 条 + GUI 切换环境截图与库文件改写断言 |

约束遵守情况：

- 未改动既有安全模型：KDF 参数、AES-256-GCM 容器、锁定时清剪贴板/清显示逻辑、错误节流均未变。
- 未改动写库事务：新增字段与设置走既有 `commit_update`（库内设置）与 `AppConfig::save()`（应用级设置，
  `config.json.tmp` → rename 原子替换）。

## 2. 布局审计

### 2.1 方法与基线

- 统一尺寸常量：`PAGE_PAD_X = 16`、`PAGE_PAD_Y = 16`、`CARD_PAD = 14`、`GROUP_GAP = 12`、`FIELD_GAP = 12`。
- 检查对象：三栏工作区、初始化向导、解锁、异常恢复、设置（4 个分栏）、备份、导入、关于、锁定遮罩、
  新建系统/编辑账号/删除确认弹窗、Toast、空状态（空环境、未选择账号）。
- 判定标准：文字/按钮/表头/弹窗不贴边、不截断、不重叠；长文本、长路径、长系统名省略或换行。

### 2.2 矩阵（真实窗口截图，非模拟）

物理窗口 = 逻辑尺寸 × 缩放，`--ui-scale` 设置 egui 缩放，因此每张截图验证的是对应逻辑视口：

| 窗口（逻辑） | 100% | 150% | 200% | 实际截图尺寸 |
| --- | --- | --- | --- | --- |
| 960×640 | ✓ | ✓ | ✓ | 960×640 / 1440×960 / 1920×1280 |
| 1280×800 | ✓ | ✓ | ✓ | 1280×800 / 1920×1200 / 2560×1600 |
| 1440×900 | ✓ | ✓ | ✓ | 1440×900 / 2160×1350 / 2880×1800 |

脚本对每张截图打印 `identify` 得到的真实像素尺寸；全部截图跑完后调用
`scripts/verify-shot-sizes.sh`，用 `identify` 逐一比对 9 张矩阵图的期望尺寸并给出 PASS/FAIL，
同时列出全部 30 张截图的尺寸。核对结果写入
`test-evidence/retest-1.0.4/regression/gui-shots.log`（当前 **9 / 9 PASS**，30 张尺寸齐全）。

### 2.3 结论与响应式降级

- 所有页面左右留白一致，按钮/表头/弹窗均未贴边；`960×640` 下无重叠、无截断。
- 窄窗口（内容区 < 512px）时自动隐藏账号表「地址/主机」列，主机信息仍在右侧详情显示；
  环境标题栏在同一阈值下隐藏主机与重复的预设标签，标题与账号数保持可见。截图
  `workspace-960x640-100.png` 为证。
- 表头与数据列对齐由「同源列宽 + 精确矩形」保证，并用像素检测脚本复核：
  `scripts/check-table-alignment.py` 在 1280×800@100% 与 1280×800@200% 均为 4 列偏差 0–1 px。

### 2.4 截图清单

`test-evidence/retest-1.0.4/screenshots/`：

| 类别 | 文件 |
| --- | --- |
| 三栏工作区（数据） | `01-workspace-data.png`、`workspace-{960x640,1280x800,1440x900}-{100,150,200}.png`（9 张） |
| 服务名 | `02-service-name-detail.png`、`03-account-form-service-name.png` |
| 空状态 | `04-empty-environment-group.png`（空环境分组）、`B-12-environment-grouping.png` |
| 弹窗 | `07-dialog-new-system.png`、`03-account-form-service-name.png` |
| 右键菜单 / Toast | `05-account-context-menu.png`、`06-toast-address-copied.png` |
| 设置（含新开关） | `08-settings-lock.png`、`09-settings-window-tray.png` |
| 备份 / 导入 / 关于 | `10-backup.png`、`11-import.png`、`12-about.png` |
| 锁定遮罩 | `13-lock-mask.png` |
| 初始化 / 解锁 / 异常恢复 | `14-init-wizard.png`、`15-unlock.png`、`16-recovery.png` |
| 图标 | `18-app-icon-sizes.png`（各尺寸预览）、`17-app-icon-titlebar.png`（窗口标题栏） |
| 切换环境 | `19-account-env-selector.png`、`20-account-env-dropdown.png`、`21-account-env-switched.png` |

合计 30 张，全部由 `scripts/gui-shots.sh` 一次跑出，可复现。

## 3. 应用图标

| 项目 | 内容 |
| --- | --- |
| 设计 | 深青绿圆角底（`#0C4A44` → `#166A61` 渐变）+ 白色盾形 + 品牌色锁梁/锁体 + 负空间锁孔，与 UI 主色一致 |
| 源文件 | `scripts/make-icon.py`（Pillow，1024 母版超采样）；`assets/icon-1024.png`、`assets/icon-256.png`、`assets/stillvault.ico`、`assets/icon-preview.png` |
| 尺寸 | 16 / 24 / 32 / 48 / 64 / 128 / 256 |
| 接入点 1 | 窗口图标：`main.rs` → `ViewportBuilder::with_icon`（解码内嵌 PNG） |
| 接入点 2 | exe 资源：`crates/stillvault-app/build.rs` 调用 `x86_64-w64-mingw32-windres` 编译 `1 ICON "assets/stillvault.ico"`，`cargo:rustc-link-arg` 参与链接 |
| 接入点 3 | 托盘图标：`LoadIconW(hinstance, 1)` 读取同一份 exe 资源 |
| 接入点 4 | NSIS：`MUI_ICON` / `MUI_UNICON` 指向 `assets/stillvault.ico`；开始菜单/桌面快捷方式指向 exe，图标一致 |
| 接入点 5 | 便携包：zip 内 `stillvault.exe` 自带图标资源 |
| 验证 | `wrestool -l` + `icotool -l`：exe 资源含 7 个 icon（16–256，32bpp）+ 1 个 group icon；安装包同样 7 个。日志 `logs/icotool-exe-icon.txt` |

未能截图的部分：本环境无 Windows 任务栏（Xvfb 无面板，应用又是自绘标题栏），
因此「任务栏图标」只能以资源校验与图标预览图代替，如实记入 §11。

## 4. 最小化 / 关闭行为与托盘

- 最小化：保持任务栏条目（Windows 默认行为，未做隐藏）。
- 关闭：`AppConfig.close_behavior`，默认 `Quit`（与 1.0.3 一致）。
- 关闭拦截：`App::handle_close_request` 读取 `viewport().close_requested()`；
  `behavior::resolve_close(行为, 托盘可用)` 决定「退出」或「取消关闭 + 隐藏窗口」。
  托盘不可用时一律退化为退出，避免窗口消失后无法找回。
- 托盘（Windows）：`tray.rs` 在独立线程创建隐藏窗口，`Shell_NotifyIconW(NIM_ADD)` 注册图标，
  右键菜单「显示主窗口 / 退出静匣」，双击图标显示主窗口；主线程每帧 `poll()` 取指令。
- 首次关闭到托盘：`AppConfig.tray_hint_shown` 只提示一次（写入 config）。
- 托盘退出：先 `lock_now(Manual)`（清显示密码、清剪贴板），再 `ViewportCommand::Close`。
- 测试：`behavior::tests`（关闭动作矩阵、托盘能力降级、菜单映射）+ GUI `B-10`/`B-11` 持久化断言。
- 平台限制：Linux 构建没有系统托盘，`Tray::new()` 返回 `None`；设置页会显示
  「当前构建没有系统托盘…关闭时会退化为直接退出」的提示，并在勾选时再次 toast 说明。

## 5. 锁屏 / 休眠自动锁定开关

- 设置：安全与锁定分栏新增「锁屏 / 休眠时自动锁定」，默认开启。
- 持久化：`AppConfig.lock_on_session_lock`，`AppConfig::save()` 原子写入 `config.json`。
- 行为：`platform::spawn_session_lock_watcher()` 的标记与「帧间隔 > 120s 视为挂起」两条路径，
  统一经 `behavior::session_event_locks(开关, 已解锁, 事件)` 判定；关闭后两者都不再锁定。
- 空闲自动锁定：仍由 `auto_lock_minutes` 独立判定，不受该开关影响（单测覆盖）。
- 旧配置兼容：字段缺失时 `#[serde(default = "default_true")]` 为 `true`，升级后行为不变。

## 6. 服务名（Service Name）

| 项目 | 内容 |
| --- | --- |
| 数据模型 | `Account.service_name: String`，`#[serde(default)]`，`MAX_SERVICE_NAME = 120`，`validate()` 校验长度 |
| 兼容性 | 旧库 JSON 无该字段 → 反序列化为空串并通过校验；容器格式、KDF、AAD 绑定字段均未变 |
| 表单 | 仅 `SystemType::Database` 系统显示「服务名」输入（提示「Service Name，可留空」）；非数据库类型不显示，保存时强制清空 |
| 详情 | 数据库类型系统显示「服务名」，为空显示「—」；非数据库系统不显示该行 |
| 写路径 | 新建/编辑账号走 `commit_update`（副本修改 → 序列化 → 原子写 + 滚动备份 → 提交内存） |
| 测试 | `model::service_name_tests`（往返、旧库兼容、超长拒绝）+ `app::tests::service_name_persists_and_clears`（落盘/清空）+ GUI 表单值复制校验 `FINPDB` |

### 6.1 账号切换环境（1.0.4 追加）

- 入口：编辑账号弹窗顶部「系统 › 环境下拉」，只列该系统的环境，环境仍为必填。
- 写路径：`commit_update("保存账号", ...)` 内先按原逻辑改写字段，再调用
  `u.vault.move_account_to_env(account_id, env_id)`；任何一步失败都返回 `Err`，
  由 `update_transactional` 丢弃副本、保持库与内存原状并提示错误。
- 分组与选中：成功后 `selection.env` 指向新环境，左侧分组计数、账号行位置、右侧详情
  （环境行）与 Toast 同步刷新；账号 id、密码密文、创建时间不变。
- 约束：不支持跨系统移动；目标环境不属于当前系统时返回校验错误，库不变。

## 7. 构建环境

| 项目 | 值 |
| --- | --- |
| 系统 | Debian GNU/Linux 13 (trixie)，内核 6.18.5，x86-64 |
| CPU / 内存 | 5 vCPU / 9 GiB |
| Rust | rustc 1.96.0，Cargo 1.96.0 |
| 目标 | `x86_64-unknown-linux-gnu`、`x86_64-pc-windows-gnu`（mingw-w64） |
| 打包 | NSIS 3（makensis 3.11）、zip 3.0 |
| GUI 证据 | Xvfb 2560×1600×24 / 3200×2000×24、Mesa llvmpipe 软件 GL、xdotool、xclip、ImageMagick、openbox（仅图标截图） |
| 图标工具 | icoutils（wrestool/icotool）、Pillow |

## 8. 测试结果

```
cargo test --workspace
  stillvault（应用层 bin）    : 28 passed
  stillvault_core（单元）     : 90 passed
  tests/pipeline.rs（集成）   : 6 passed
  合计 124 passed / 0 failed
```

1.0.3 为 102；本次新增 22 个（应用层 13、核心层 9），明细见 `docs/04-test-report.md` 的
「1.0.4 补丁回归」段。

GUI 回归：

```
./scripts/gui-regression.sh          → PASS=15 FAIL=0（既有主流程，本轮重跑）
./scripts/gui-regression-1.0.4.sh    → PASS=8  FAIL=0（新增 B-07…B-14）
```

## 9. 产物与 SHA-256

| 产物 | 字节 | 人类可读 |
| --- | --- | --- |
| Windows x64 exe | 3,957,760 | 3.77 MiB |
| 便携 ZIP | 2,089,457 | 1.99 MiB |
| NSIS 安装包 | 1,875,971 | 1.79 MiB |
| Linux debug（测试用） | 约 245 MiB | — |

```
c801c122b7ca37e10308821672bee48c8734295b15118b3135519d0ab462fb7d  stillvault.exe
de65bb64e621c892b6e2f9e187f1f9f9dcebbfafb15e8b2115c26e79ae8d5d8b  StillVault-1.0.4-x64-portable.zip
a63deb1d5f79c25b015b442cba140dba7346b8e941706de3eb41607f01b31397  StillVault-Setup-1.0.4-x64.exe
```

对照 PRD 预算（安装包 ≤15 MB）：**达标**。便携 ZIP 内含 `stillvault.exe` + `离线说明.txt`（License: MIT）；
NSIS 安装包资源含 7 个尺寸图标。产物位置：

```
dist/StillVault-1.0.4-x64-portable.zip
dist/StillVault-Setup-1.0.4-x64.exe
dist/release-1.0.4/            # 供 GitHub Release 使用的两个资产 + SHA256SUMS + 发布说明
```

## 10. 启动与内存（实测）

| 指标 | 实测 | 说明 |
| --- | --- | --- |
| Linux 冷启动首帧 | 34–71 ms（多轮 `--smoke`） | 软件渲染环境；与 1.0.3（41–53 ms）同量级 |
| Linux 解锁后 RSS | VmRSS 174.9 MB / VmHWM 177.2 MB（debug） | 含 Xvfb + Mesa llvmpipe + Noto CJK 字体开销 |
| 解锁耗时 | 未改动 KDF 参数（Argon2id 64 MiB / t=12），沿用 1.0.3 实测约 0.6 s | 本轮未重新跑 KDF 基准 |

PRD 空闲内存预算 ≤80 MB；软件渲染环境仍不达标，Windows 真机私有工作集未实测（§11）。

## 11. 未验证 / 未覆盖项（如实列出）

1. **Windows 真机**：托盘图标/菜单/双击、关闭到托盘、首次提示、托盘退出、锁屏/休眠与注销事件
   （`OpenInputDesktop` 轮询）、任务栏与窗口图标外观，均未在 Windows 10/11 实机验证。
   本轮只保证：可交叉编译、状态机单测通过、exe 资源图标可被 `icotool` 解析、PE 导入表无网络 DLL。
2. 本环境没有 Wine，未执行 Windows 二进制的运行时冒烟（1.0.3 曾在 Wine 10 下通过）。
3. 布局矩阵在 Xvfb + Mesa llvmpipe 下执行；字体栅格与 Windows DirectWrite 有差异，逻辑布局一致、
   观感以真机为准。
4. 未提供 fatal/启动失败页截图（仅在不可恢复启动异常时出现，本轮未构造出可复现用例）。
5. `--smoke` 遗留的旧配置污染（1.0.0 写入真实 config.json）仍不修复，仅影响开发/测试环境，
   删除该 config.json 或用 `--vault` 指定库即可恢复。
6. 代码签名缺失，SmartScreen 仍会提示未知发布者。
7. GitHub Actions 工作流未在真实 CI 运行；本轮构建为本地交叉编译。

## 12. 可复现构建

```bash
# 测试
cargo test --workspace

# Linux 开发运行
cargo run -p stillvault-app

# 布局矩阵与页面截图（Xvfb + xdotool + ImageMagick + Pillow）
./scripts/gui-shots.sh

# 1.0.4 新增功能 GUI 回归
./scripts/gui-regression-1.0.4.sh

# 既有主流程回归
./scripts/gui-regression.sh

# Windows x64 产物（mingw-w64 + nsis + zip）
./scripts/build-windows.sh

# 重新生成图标
python3 scripts/make-icon.py      # 需要 Pillow
```

本轮新增的测试用启动参数（不改变默认行为）：`--window-size WxH`、`--ui-scale <1.0|1.5|2.0>`；
配合 `WINIT_X11_SCALE_FACTOR=1` 可让物理像素 = 逻辑像素 × 缩放，便于逐档验证高 DPI。

## 13. 许可证

MIT，Copyright (c) 2026 DlaoAyu。`LICENSE` 自 v1.0.3 起在仓库根目录；
1.0.4 已把应用内「关于与安全说明」、便携包 `离线说明.txt`、NSIS 版权信息统一为 MIT，
1.0.3 遗留的 `License: TBD` 文案问题关闭。
