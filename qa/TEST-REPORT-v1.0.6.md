# 静匣 StillVault v1.0.6 独立测试报告

| 项 | 值 |
| --- | --- |
| 被测版本 | 1.0.6（首轮 `ebdb5a3` → 复测 `c4c3c48` → **最终复测 `8648840`**，见第 8、9 章），分支 `trae/agent-74e75b23e9301ec2` |
| 基线 | v1.0.5（`main` / `tag v1.0.5` = `b8648b4`） |
| 交付物 | `/home/trae/stillvault-1.0.6/repo-src/still-vault-v1.0.6.bundle` |
| 测试性质 | 独立测试（测试人员自行设计用例，未修改任何被测代码） |
| 测试日期 | 2026-12-28 |
| 测试环境 | Linux x86_64（Debian 13 / trixie）、X11 `:99`（1364×1024）、Rust stable、cargo 离线模式 |
| 结论 | **可以发布**（最终复测 `8648840`：QA-1601～1605、QA-1701～1703 共 8 项全部闭环；169 项测试全绿；msvc 产物静态 CRT 零外部依赖、GUI 子系统、图标 7/7、安装包 1.0.6.0）。**剩余事项仅为 Windows 真机 5 项验证**，详见第 9 章 |

---

## 1. 测试范围

| 域 | 内容 |
| --- | --- |
| 功能 R1 | 列宽：1280 锚点 190/284/88/136、1120–1920 区间、断点 568、文本上限 244、合计不溢出、表头与行对齐、地址列隐藏/显示 |
| 功能 R2 | 复制按钮贴合：短/长/空地址、右缘 6 DIP、文本截断与 tooltip、禁用态、复制后剪贴板内容 |
| 功能 R3 | 复制账号：右键菜单与详情栏双入口、预填、密码留空、焦点全选、同环境紧随/跨环境追加、取消不写库、保存失败无半条记录、疑似重复提示 |
| 功能 R4 | 折叠：默认展开、热区、chip/按钮不折叠、搜索回跳自动展开、锁定复位、双击保护、组头折叠态信息完整 |
| 回归 | 库格式/加密/KDF/备份/导入/托盘/剪贴板行为不变；1.0.5 库可打开；1.0.6 写出的库可被 1.0.5 打开 |
| 非功能 | 离线（无新增依赖、无网络调用）、体积与内存、构建、性能（大数据量折叠/滚动） |
| 兼容性 | Linux 实机可验证范围 + Windows 待验证清单；发布工作流能否产出版本号 1.0.6 的安装包/免安装包（不实际发布） |
| 代码审查 | diff 范围、凭据/隐私泄露、误改、格式 |

---

## 2. 环境与方法

### 2.1 环境搭建（关键坑位已记录，供复现）

1. bundle 校验通过（`git bundle verify` 显示“完整历史”，前提是仓库内已存在 `b8648b4` 及其祖先）。**直接 `git clone <bundle> 空目录` 会失败**（见 QA-1602），因此流程为：先克隆含 v1.0.5 历史的仓库，再 `git fetch bundle refs/heads/trae/...`，得到独立工作区 `/home/trae/qa-106/repo`，`HEAD=ebdb5a3`。
2. 本沙箱无 C 编译器，用 ziglang 作为 `cc`/`ar` shim（`CARGO_TARGET_X11_UNKNOWN_LINUX_GNU_LINKER`），仅影响构建环境，不改变被测代码与依赖。
3. GUI 冒烟需要 `libxkbcommon-x11.so.0` / `libxcb-xkb.so.1`（沙箱默认缺失），从 Debian 仓库取包解压后以 `LD_LIBRARY_PATH` 注入，未安装系统包。
4. 截图与量测：`scrot` + Pillow 自写像素量测脚本（`/home/trae/qa-106/gui/measure2.py`、`measure_sizes.py`、`locate_header.py`），不读取被测代码内部常量；点击用 `xdotool`，坐标全部由截图像素定位后换算，避免人工估读误差。
5. 测试数据：`--smoke` 内置数据（6 系统；主用「订单库 MySQL」下的生产/测试/预发三个环境）用于常规用例；另用独立小程序（仅链接 `stillvault-core`，不属于被测仓库）生成 100 环境 × 20 账号（共 2000 条，环境名与预设标签不同，用于 chip 用例）与 1.0.5-core 生成的对照库。全部为虚构数据。

### 2.2 本环境无法验证 / 属于 Windows 待验证

Linux/X11 下无 GPU（软件光栅），且屏幕仅 1364×1024，故以下项在本报告中标为“未验证”，不计入通过：

- 1440 / 1920 宽度下的列宽（超出物理屏宽）；
- 折叠/展开 ≤50ms、滚动 ≥50fps 的帧耗时量化（无 GPU，测量结果无代表性）——仅确认 2000 账号库可正常打开、折叠/展开/滚动可用、无卡死；
- Windows 125%/150% DPI、字体度量差异下的列宽与文本截断；
- Windows 托盘、任务栏、单实例、剪贴板置位/20 秒清除的真实表现；
- 安装包/免安装包的实际构建与产物校验（仅做脚本与版本号静态检查，未在 Windows 运行 CI）。

---

## 3. 用例与结果

统计：设计并执行 **65 条用例：通过 57、部分通过 1、受限未验证 6、偏离 1**（QA-1601，仅像素口径）；另有 3 项文档/交付类问题记录在 §4。

### 3.1 R1 列宽

量测口径：`content_left = 卡片左描边 + 17`；列宽 = 相邻列文字起点之差（文字左bearing ≤1px，误差 ±2）。所有数值取自实际截图，未使用被测代码常量。

| 编号 | 用例 | 期望 | 实测 | 结果 |
| --- | --- | --- | --- | --- |
| R1-01 | 1280×800，账号少（无滚动条） | 190/284/88/136，合计 698 | 190/284/88/136，inner 699 | 通过 |
| R1-02 | 1280×800，2000 账号（**有滚动条**） | 同上 ±2 | 186/275/88/136，inner 685 | **偏离**（QA-1601） |
| R1-03 | 1200×800 | 168/226 | 168/226 | 通过 |
| R1-04 | 1120×800 | 146/168 | 146/168 | 通过 |
| R1-05 | 1080×800 | 147/171 | 147/171 | 通过 |
| R1-06 | 1060×800 | 隐藏地址列 | 隐藏（仅日期/操作） | 通过 |
| R1-07 | 1040×800 | 隐藏地址列 | 隐藏 | 通过 |
| R1-08 | 960×640（最小尺寸） | 隐藏地址列 | 隐藏；inner 409（有滚动条） | 通过 |
| R1-09 | 四列合计 = inner，无横向溢出 | 成立 | 各宽度均成立（含 R1-02 的 685） | 通过 |
| R1-10 | 表头与数据行左对齐一致 | ≤1px | 各宽度一致（759→759、440→440 等） | 通过 |
| R1-11 | 地址列隐藏时不渲染复制按钮/无残留热区 | 无 | 无图标、无高亮 | 通过 |
| R1-12 | 2.0 倍缩放下 190 DIP 折合 380 物理像素 | 380 | 未验证（物理屏宽不足） | 未验证 |

> 说明：R1-02 与 R1-01 的差异不是实现分支错误，而是垂直滚动条占用约 13 DIP，使 `inner` 由 698 变为 685，`round(685×0.272)=186`、`685-186-224=275`，**proportional 规则本身正确、合计仍等于 inner**。PRD P-01 速查表的 698 锚点未计入滚动条。

### 3.2 R2 复制按钮贴合

| 编号 | 用例 | 期望 | 实测 | 结果 |
| --- | --- | --- | --- | --- |
| R2-01 | 短地址（`db`）按钮左缘 | 文本右缘 + 6 ±1 | 按钮 460–487；文本 advance 右 ≈454 → 间隔 6 | 通过 |
| R2-02 | 常规地址（`db.internal`） | 同上 | 按钮 523–550；文本墨迹 440–515、advance ≈517 → 间隔 6 | 通过 |
| R2-03 | 60 字符长地址 | 被 244 上限夹住，按钮右缘距列右 6 | 按钮 690–717，列右 724 → 间隔 6，文本省略显示 | 通过 |
| R2-04 | 空地址 | 显示“—”；按钮 40% 透明、禁用、tooltip“该账号没有地址” | 显示“—”，图标明显变淡，悬停无高亮底 | 通过 |
| R2-05 | 点击空地址按钮 | 无任何响应 | 无 toast、剪贴板未变 | 通过 |
| R2-06 | 点击可用按钮 | 复制完整地址；toast“地址已复制，20 秒后自动清除剪贴板”；不改变选中行 | 剪贴板 = `db.internal`；toast 与文案一致；详情栏仍停留在另一行（root） | 通过 |
| R2-07 | 按钮与行点击互不串扰 | 点按钮不触发行选中 | 已确认：点按钮后详情栏仍停留在先前选中的另一行；反向（点行是否触发复制）未单独取证 | 部分通过 |

### 3.3 R3 复制账号

| 编号 | 用例 | 期望 | 实测 | 结果 |
| --- | --- | --- | --- | --- |
| R3-01 | 右键菜单入口与顺序 | 「复制为新账号…」在「复制地址」之后、分隔线之前 | 复制密码 / 复制用户名 / 复制地址 / **复制为新账号…** / 编辑账号 / ─ / 删除账号… | 通过 |
| R3-02 | 详情栏入口 | 存在次级按钮 | 详情栏有「复制为新账号」次级按钮 | 通过 |
| R3-03 | 对话框标题/来源/提示 | 标题「复制为新账号」；副标题「来源：系统 › 环境 › 用户名」；提示「密码不会从原账号带出，请重新输入或生成。」 | 与设计一致 | 通过 |
| R3-04 | 预填范围 | 用户名/角色/地址/端口/服务名/备注/目标环境预填；**密码为空** | 均预填；密码为空（对照：编辑账号对话框显示已存密码圆点） | 通过 |
| R3-05 | 强度条初始 | 空 | 空 | 通过 |
| R3-06 | 焦点与全选 | 打开即聚焦用户名且全选，直接键入即整体替换 | 打开后直接键入 `app_ro`，字段值恰为 `app_ro`（未拼接成 `app_roapp_rw`） | 通过 |
| R3-07 | Esc 取消（无改动） | 直接关闭，不弹“放弃未保存的更改”，库不变 | 直接关闭；账号数不变 | 通过 |
| R3-08 | 密码留空保存 | 报「密码必须为 1–4096 个字符」，对话框不关闭，不写库 | 红字提示出现，对话框保留，库未变 | 通过 |
| R3-09 | 保存成功 | toast「账号已复制并保存」；新记录紧随源记录；选中新记录 | 全部满足（生产：app_rw → **app_ro(新)**） | 通过 |
| R3-10 | 同环境插入位置 | 紧随源记录之后 | 紧随其后 | 通过 |
| R3-11 | 跨环境插入位置 | 追加到目标环境末尾 | **未验证**：环境下拉在本环境无法用 xdotool 展开（两种版本表现相同，判定为工具/环境限制），改由单测 `copy_insert_index_cross_env` 覆盖 | 未验证 |
| R3-12 | 疑似重复 | 仍保存，toast 追加「注意：同一环境下已有相同用户名与地址」 | toast「账号已复制并保存。注意：同一环境下已有相同用户名与地址」，记录已写入 | 通过 |
| R3-13 | 保存失败后重试成功 | 失败不改库，补密码后正常保存 | 空密码失败 → 输入密码保存成功，库中仅新增一条 | 通过 |
| R3-14 | 保存失败无半条记录 | 失败时列表/详情不出现半条记录 | 空密码失败后账号数不变、无新行 | 通过 |
| R3-15 | 复制不污染源记录 | 源记录用户名/密码/更新时间不变 | 源行仍在原位、可正常解锁使用 | 通过 |
| R3-16 | 连续两次复制 | 产生两条独立记录 | 生产出现 app_ro、app_ro 两条独立记录 | 通过 |

### 3.4 R4 折叠

| 编号 | 用例 | 期望 | 实测 | 结果 |
| --- | --- | --- | --- | --- |
| R4-01 | 默认状态 | 全部展开 | 全部展开 | 通过 |
| R4-02 | 点组头空白处折叠 | 收起到组头，其他环境不变 | 生产收起，测试/预发不受影响 | 通过 |
| R4-03 | 折叠态信息完整 | 环境名/chip/主机/「N 个账号」/三按钮仍在 | 全部保留，箭头变为 › | 通过 |
| R4-04 | 组头内按钮不折叠 | 新建账号/编辑/删除/复制主机只做各自的事 | 新建账号打开对话框且不折叠；复制主机写入剪贴板 `db.internal:3306` 且不折叠 | 通过 |
| R4-05 | 再点组头展开 | 行恢复 | 行恢复，箭头向下 | 通过 |
| R4-06 | chip 不折叠 | 点预设 chip 无折叠 | 点「生产」chip，环境仍展开 | 通过 |
| R4-07 | 折叠态不显示表头/空态提示 | 无 | 收起后无表头、无“还没有账号”占位 | 通过 |
| R4-08 | 锁定复位 | Ctrl+L 再解锁后全部展开 | 解锁后三个环境均展开 | 通过 |
| R4-09 | 搜索命中回跳自动展开 | 自动展开归属环境并选中账号 | 折叠「测试」→ 搜索 root → Enter：测试自动展开、root 被选中、生产保持折叠 | 通过 |
| R4-10 | 搜索/新建/复制后自动展开（取消场景） | 弹窗后取消不改变折叠状态 | 折叠态下点组头「新建账号」→ Esc：折叠状态不变 | 通过 |
| R4-11 | 账号数不随折叠变化 | 「N 个账号」不变 | 收起后仍为「1 个账号」「20 个账号」 | 通过 |
| R4-12 | 双击保护 | 双击只折叠一次 | 双击后仅收起一次 | 通过 |
| R4-13 | 键盘操作 | 焦点在组头时可用键盘切换 | **未验证**：本环境无法稳定建立 egui 键盘焦点序列（Tab 顺序受搜索框/Tab 链影响），仅代码审查确认 `Space/Enter` 分支存在 | 未验证 |
| R4-14 | 大数据量折叠/展开/滚动 | 折叠≤50ms、滚动≥50fps | 2000 账号库可打开、折叠/展开/滚动可用、无卡死；**帧耗时未量化**（无 GPU） | 未验证（部分） |
| R4-15 | 折叠态随窗口缩放保持 | 改变窗口宽高不改变折叠状态 | **未验证**：缩放量测阶段各环境均为展开态，未构造“折叠 + 缩放”组合取证 | 未验证 |

### 3.5 回归

| 编号 | 用例 | 结果 |
| --- | --- | --- |
| REG-01 | `crates/stillvault-core` 零改动（加密/格式/KDF/仓储/备份逻辑代码路径 diff 为空） | 通过（`git diff --name-only b8648b4..ebdb5a3` 不含 core） |
| REG-02 | 1.0.5 写出的库用 1.0.6 打开 | 通过（3 环境 × 5 账号、chip、详情、密码解密均正常） |
| REG-03 | 1.0.6 写出的库用 1.0.5 打开（双向兼容） | 通过（100 环境/2000 账号库可被 1.0.5 正常打开并显示） |
| REG-04 | 剪贴板 20 秒自动清除提示 | 通过（toast 文案一致，未改动） |
| REG-05 | 备份/导入/托盘代码未改动 | 通过（`backup.rs` diff 仅 17 行格式与调用签名适配，逻辑未变；托盘相关文件无 diff） |
| REG-06 | 关于页“完全离线/加密实现/数据位置”说明完好 | 通过（截图） |

### 3.6 非功能

| 编号 | 用例 | 结果 |
| --- | --- | --- |
| NF-01 | `cargo test --offline --workspace` | 通过：app 67 + core 90 + pipeline 6 = **163 passed, 0 failed**（基线 138，新增 25 条） |
| NF-02 | `cargo clippy --offline --workspace --all-targets` | 通过：0 error；app bin 69 warning（基线 71），无新增告警来源 |
| NF-03 | `rustfmt --check`（5 个改动文件） | 通过（退出码 0） |
| NF-04 | `cargo build --release` | 通过（Linux x86_64，LTO） |
| NF-05 | 体积预算 ≤60KB / ≤1.5% | 通过：5,491,800 B vs 基线 5,478,264 B，**+13,536 B（+0.25%）**（Linux 口径，Windows 需复测） |
| NF-06 | 无新增依赖 | 通过：`Cargo.toml` 依赖段无 diff，`Cargo.lock` 仅版本号变更 |
| NF-07 | 无网络调用 | 通过：diff 内无 socket/HTTP/更新检查相关代码；关于页声明不变 |
| NF-08 | 关于页版本号 | 通过：显示「版本 1.0.6 · linux-x86_64 · V1.0」（取 `CARGO_PKG_VERSION`） |
| NF-09 | 发布工作流版本号正确性 | 通过（静态检查）：`Cargo.toml`/`Cargo.lock`/`installer/stillvault.nsi` 默认值均为 1.0.6；CI 从 `Cargo.toml` 动态取版本 → `dist/StillVault-1.0.6-x64-portable.zip`、`dist/StillVault-Setup-1.0.6-x64.exe` |
| NF-10 | 实际构建安装包/免安装包 | 未验证（需 Windows + NSIS，本环境不具备；且不实际发布） |

### 3.7 代码审查

| 检查点 | 结论 |
| --- | --- |
| diff 范围 | 14 个文件：`app.rs`、`workspace.rs`、`dialogs.rs`、`search.rs`、`backup.rs` + `Cargo.toml/lock`、`installer/stillvault.nsi`、`CHANGELOG/README`、`.github/workflows/windows.yml`、`docs/releases/v1.0.6/*`（4 个文档副本）。与“列宽/复制按钮/复制账号/折叠 + 打包”预期一致，无越界改动 |
| 是否误改 | `dialogs.rs` 表面 1338 行变更，`git diff -w` 后语义变更集中在账号表单（复制分支、按钮文案、保存校验），其余为 rustfmt 行宽重排；`app.rs` 同理（格式 + 折叠状态/复制入口）。未发现无关逻辑改动 |
| 凭据/隐私 | 新增文案与 toast 常量无语义泄露；复制流程克隆账号结构体但**不解密**密码（对话框中密码为空、强度条为空）；测试数据全部虚构；diff 内无 `.env`/密钥/真实地址 |
| 危险代码 | 无新增 `unwrap()`（保存路径错误均转成界面文案）、无新增日志打印明文密码、无 `unsafe` |
| 版本一致性 | `Cargo.toml` 1.0.6、`Cargo.lock` 1.0.6、nsi 回退默认 1.0.6 三处一致 |

---

## 4. 问题清单（首轮，状态见 §8.8）

### QA-1601 有垂直滚动条时列宽偏离 P-01 速查表（Low）

- 复现步骤：
  1. 准备 100 环境 × 20 账号的库（或任意使账号区出现垂直滚动条的数据），1280×800 打开；
  2. 量测账号列/地址列宽度；
  3. 与 PRD P-01「1280 → 190/284/88/136、inner 698」对比。
- 期望：190/284（AC-R1-01/AC-R1-02，容差 ±2）。
- 实际：186/275（inner 685）；1200/1120/1080 等无滚动条情况下与速查表完全一致（168/226、146/168、147/171）。
- 证据：`shots/01-workspace-1280.png`、`shots/size-*x*.png` 量测输出；`gui/measure2.py` 结果 `name_w=186, url_w=275, inner=685`。
- 分析：滚动条（`bar_width=10` + 间距）占 13 DIP，`inner` 由 698 降为 685；`account_columns` 的比例规则与合计不变，属“口径未覆盖”而非实现分支错误。
- 影响：仅像素口径，无溢出、无错位；地址列少 9 DIP 可视宽度。
- 建议：PRD 速查表补注“无滚动条口径”，或 AC 容差按“有滚动条 -13”修正。

### QA-1602 交付 bundle 非自包含，无法克隆到空目录（Low，交付包装）

- 复现步骤：`git clone /home/trae/stillvault-1.0.6/repo-src/still-vault-v1.0.6.bundle repo`
- 期望：按任务描述“完整历史”可直接克隆。
- 实际：`fatal: 远程没有发送所有必需的对象 … Failed to traverse parents of commit b8648b4`；在已含 v1.0.5 历史的仓库中 `git bundle verify` 通过，`git fetch bundle` 成功。
- 证据：克隆报错原文；`git bundle verify` 输出「完整历史」，prerequisite 为 `b8648b4` 及其祖先。
- 影响：不影响产品；影响交付可用性（接收方必须先持有基线仓库）。
- 建议：改用 `git bundle create … --all`（或在说明中显式写明 prerequisite）。

### QA-1603 实现说明与实测不一致（Low，文档）

- 现象一：`dev/IMPLEMENTATION.md` §3 称“1080 窗口实测 152/185，与速查表差 5–14 DIP，属已知偏差”。本次独立量测 1080 下为 **147/171**（与速查表一致，偏差 0）；1200/1120 同样与速查表一致。该“已知偏差”结论未被复现，疑为量测时未计入 13 DIP 滚动条/面板边界。
- 现象二：自述“新增 28 条测试”，实测 163−138 = **25 条**。
- 证据：`shots/size-1080x800.png` 量测；`cargo test` 计数（基线 42+90+6=138，现 67+90+6=163）。
- 影响：文档误导后续验收口径（会把正常项当风险项，或漏掉真正的滚动条口径问题）。

### QA-1604 发布流水线安装包步骤失败不报警（Low，既有）

- 现象：`.github/workflows/windows.yml` 中 NSIS 步骤 `continue-on-error: true`，上传步骤 `if-no-files-found: warn`；若 makensis 失败，流水线仍为绿色，产物静默缺少 `StillVault-Setup-1.0.6-x64.exe`。
- 证据：workflow 第 56–71 行；基线同样存在（非 1.0.6 引入）。
- 影响：发布环节可能“看起来成功”但没有安装包。建议对安装包步骤改为硬失败，或增加产物存在性断言。

### 观察项（不构成缺陷）

- 保存路径中“环境已不存在”分支理论上静默返回成功（预检已拦截，单线程 egui 下不可达，且为基线既有写法）。
- clippy 仍有 69 条告警（基线 71），CI 未设 `-D warnings`，与 1.0.5 策略一致。

---

## 5. 遗留风险

1. **Windows 未实测**（最高优先级）：安装包/免安装包产物、DPI 125%/150% 下的列宽与截断、Windows 字体度量导致的 190/284 偏差、托盘与单实例、剪贴板真实置位/清除、系统锁定复位（Windows 会话锁）。
2. **1440/1920 宽度未实测**：仅有 1080–1364 的实测与单测覆盖。
3. **折叠/滚动性能未量化**：无 GPU 环境下帧耗时不可信；2000 条数据下功能可用但需 Windows 真机出数据。
4. **跨环境下拉与折叠键盘操作**未能自动化：分别依赖单测 `copy_insert_index_cross_env` 与代码审查，建议补 Windows 手工用例。
5. 滚动条口径问题（QA-1601）若不修文档，后续版本验收会反复踩。

---

## 6. 结论与发布建议

**结论：可以发布（附条件）。**

- 新增的列宽重排、地址复制按钮、复制账号、环境折叠四组功能在 Linux 实测中行为与 PRD/UI-SPEC 一致；163 条自动化测试全绿，clippy 0 error，改动文件格式合规，二进制仅 +13,536 B（+0.25%），无新增依赖与网络调用，diff 范围收敛。
- 1.0.5 ↔ 1.0.6 库双向兼容，core 零改动，回归面无风险信号。
- 未发现安全/数据完整性缺陷：复制流程不解密密码、失败无半条记录、疑似重复仅提示。

**放行条件（建议）**：

1. Windows 真机执行 §5 第 1 项清单（安装包与免安装包、125%/150% DPI、托盘/剪贴板/锁屏），通过后再发 v1.0.6 tag；
2. 修正 QA-1601 的文档口径（或在 PRD 速查表注明滚动条影响），并对 QA-1603 的错误结论做澄清；
3. 视发布要求处理 QA-1604（安装包步骤改为硬失败）。

---

## 7. 证据索引（本机路径）

| 类型 | 路径 |
| --- | --- |
| R1 量测截图 | `/home/trae/qa-106/shots/01-workspace-1280.png`、`shots/size-{960,1040,1060,1080,1120,1200}x*.png` |
| R2 按钮贴合 | `shots/r2-hover-1.png`（523–550）、`shots/r2-short-hover.png`（460–487）、`shots/r2-long-hover.png`（690–717）、`shots/r2-empty-hover.png`、`shots/r2-copy-toast.png` |
| R3 复制账号 | `shots/r3-menu.png`、`shots/copy-typed.png`（全选替换）、`shots/r3-empty-pw.png`（校验文案）、`shots/r3-saved.png`、`shots/r2-copy-toast.png`（重复提示）、`shots/r3-esc.png` |
| R4 折叠 | `shots/a2.png`（折叠）、`shots/r4-expanded.png`、`shots/g1.png`（组头新建不折叠）、`shots/r4-dblclick.png`、`shots/r4-search-return.png`、`shots/r4-unlocked.png`、`shots/r4-chip.png` |
| 兼容性 | `shots/compat-v105-in-106.png`、`shots/compat-106vault-in-105.png`、`shots/about-small.png`（版本 1.0.6） |
| 量测脚本 | `/home/trae/qa-106/gui/measure2.py`、`measure_sizes.py`、`locate_header.py`、`grid.py` |
| 构建/测试日志 | 见 §3.6 命令回放（`cargo test/clippy/fmt/build`） |

---

# 8. 复测（修复后 · 提交 `c4c3c48`）

| 项 | 值 |
| --- | --- |
| 复测对象 | `c4c3c48bd04b530a59d4a71153e913e3f68cca03`（分支 `trae/agent-74e75b23e9301ec2`，含 `be5ef86` + `c4c3c48` 两个修复提交） |
| 复测工作区 | `/home/trae/qa-106b/repo`（**从 bundle 直接 clone 到空目录**，未复用上一轮仓库） |
| Windows 产物 | `/home/trae/stillvault-1.0.6/release/`（3 个文件 + `SHA256SUMS-Windows.txt` + `README.md`） |
| 复测日期 | 2026-12-28 |
| 复测结论 | **5 项原问题全部闭环**（QA-1601 按修订 02 判定为「非缺陷/接受」）；**新发现 2 项发布链路问题（QA-1701/QA-1702）与 1 项文档残留**，均不改变功能结论；最终判定**仍为「可以发布（附条件）」**，条件新增「确定 CRT 依赖策略」与「修正 CI 打包构建顺序」 |

## 8.1 修复提交与改动范围

`git diff --name-status ebdb5a3..c4c3c48`：11 个文件、+441 / −62。

| 文件 | 性质 | 说明 |
| --- | --- | --- |
| `.github/workflows/windows.yml` | CI | 版本号单源化 + NSIS 失败硬失败 + 产物齐全性断言 + 上传 `if-no-files-found: error` |
| `crates/stillvault-app/src/screens/workspace.rs` | **仅测试** | +76 行，全部位于 `mod tests`（3 条两态列宽用例），生产逻辑零改动 |
| `crates/stillvault-app/build.rs` | 构建（链接期） | msvc 分支由「直接 return」改为链接预生成 `.res`；gnu 分支行为不变 |
| `assets/stillvault.rc` / `assets/stillvault.res` | 资源 | 新增；`.res` 30,496 B（COFF 资源，ID=1） |
| `crates/stillvault-app/tests/windows_icon_resource.rs` | 新增测试 | 3 条：RC 定义 ID=1、`.res` 为 COFF 资源、`.res` 内嵌 ico 全部 7 尺寸 |
| `CHANGELOG.md` | 文档 | 增补发布链路图标修复说明 |
| `docs/releases/v1.0.6/PRD.md`、`UI-SPEC.md`、`prototype.html`、`验收追溯与实现风险.md` | 文档 | 同步到「修订 02」双态口径（Q-01/Q-02/Q-03、AC-R1-12/13） |

**误改风险判断**：无生产渲染/交互逻辑改动（唯一源码改动在测试模块内），因此 R1–R4 的既有行为不因修复而改变；`build.rs` 改动只在 Windows 链接期生效，不影响 Linux/运行时。

## 8.2 QA-1601～1605 逐项闭环核验

| 编号 | 原级别 | 修复内容 | 独立核验方式与结果 | 状态 |
| --- | --- | --- | --- | --- |
| QA-1601 | Low | 产品判定「非缺陷」；PRD/UI-SPEC/追溯/原型同步修订 02，新增双态口径与 AC-R1-12/13；补 3 条单测（`columns_1280_scrollbar`、`columns_1120_with_scrollbar`、`columns_state_invariant`） | ① 文档：仓库内 `PRD.md` 含「补丁说明 · 修订 02」Q-01/Q-02/Q-03，两态表为 698→190/284 与 685→186/275；`UI-SPEC.md` 明确 `sb=13`、断点 568 不变、1120 跨态翻转列为「接受」；`验收追溯` 增 AC-R1-12/13 与容差规则；`prototype.html` 增滚动条开关。② 仓库内文档与 `/home/trae/stillvault-1.0.6/{PRD.md,design/UI-SPEC.md}` **逐字节一致**（`diff -q` 无差异）。③ 代码：3 条用例断言 685→186/275 且合计=685、1120 有滚动条 559→301/0、十档×两态恒等式，均通过。④ GUI 复测两种状态见 §8.4 | **已闭环**（判定：预期行为，非缺陷） |
| QA-1602 | Low | `git fetch --unshallow` 后用「main 检出 + 全量分支/tag」重建 bundle | `rm -rf` 后 `git clone <bundle> repo` **在空目录直接成功**（上一轮同命令失败）；clone 后 `origin/trae/agent-74e75b23e9301ec2` 存在，`git cat-file -t c4c3c48` = commit，`main` = `b8648b4`。仍需 `git checkout -b … origin/trae/…` 切分支（可接受） | **已闭环** |
| QA-1603 | Low | 删除不可复现的「1080 实测 152/185」；测试条数改为 169 / 净新增 31；注明独立量测 147/171 | `dev/IMPLEMENTATION.md` §4 已写 **169 passed（app 70 + 集成 3 + core 90 + pipeline 6）/ 0 failed**，净新增 **31**（=169−138），并保留「上一版 28 条有误」的更正说明；实测复现 169/31（§8.3）。**残留**：同文件 §1.1 表格仍写「166 passed / 净新增 28」，与 §4 不一致（见 QA-1703） | **主结论已闭环**（文档残留 1 处） |
| QA-1604 | Low | NSIS 步骤去掉 `continue-on-error`、`$LASTEXITCODE` 断言、新增「校验发布产物齐全」、上传改 `if-no-files-found: error` | 审查 `.github/workflows/windows.yml`：makensis 前 `Test-Path` 校验、后 `if ($LASTEXITCODE -ne 0) { throw }`；新增步骤逐项 `Test-Path` + 长度>0 + SHA256 输出；上传 `if-no-files-found: error`。版本号改为「读取一次 → 写 `GITHUB_ENV` → 打包/NSIS 共用」，消除三处各读一次的不一致风险 | **已闭环** |
| QA-1605 | Low（新报） | msvc 分支改为链接预生成 `assets/stillvault.res`；新增 3 条跨平台集成测试守住「7 尺寸全嵌入」 | ① 静态：`assets/stillvault.res` 存在（30,496 B，COFF 资源）；`assets/stillvault.ico` 独立解析 = 7 个尺寸（16/24/32/48/64/128/256，733/1212/1627/2458/3272/6766/14026 B）。② 产物：`stillvault.exe` 的 `.rsrc` 中 `RT_ICON` **7 条**、`RT_GROUP_ICON` id=1 且 `images=7`（pefile 解析），与托盘 `LoadIconW(hinstance, 1)` 的 ID 一致。③ 测试：`windows_icon_resource.rs` 3 条在 Linux 上运行通过（`.res` 缺失或与 `.ico` 脱节会直接失败）。④ 未复验：gnu 链路（本环境无 windres），仅代码审查确认分支未变 | **已闭环**（gnu 链路由代码审查覆盖） |

补充说明（QA-1605 根因确认）：`ebdb5a3` 的 `build.rs` 对非 gnu 的 Windows 目标直接 `return`，而 CI 用 `windows-latest`（msvc）→ 1.0.4 的「应用图标」在 CI 产物上确实失效；修复方向（预生成 `.res` + link-arg）不依赖构建机的 `rc.exe`，也不引入运行时依赖，方案合理。

## 8.3 全量回归

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 单元 + 集成测试 | `cargo test --offline --workspace` | **169 passed / 0 failed**：`stillvault-app` bin 70、集成 `windows_icon_resource` 3、`stillvault-core` 90、`stillvault-pipeline` 6；基线 138 → **净新增 31**，与 IMPLEMENTATION §4 口径一致 |
| clippy | `cargo clippy --offline --workspace --all-targets` | **0 error**；`stillvault-app` bin 69 warning（与修复前同量，未新增） |
| rustfmt | `rustfmt --check`（`build.rs`、`workspace.rs`、`tests/windows_icon_resource.rs`） | 通过（退出码 0） |
| release 构建 | `cargo build --offline --release -p stillvault-app` | 成功（2m50s，LTO）；Linux 二进制 5,491,800 B，与修复前**完全相同**（改动只在测试/链接期/文档，符合预期） |
| 依赖与离线 | `Cargo.toml` / `Cargo.lock` diff | 无新增依赖；全程 `--offline` 构建通过 |

## 8.4 GUI 抽样复测（Linux，确认修复未引入回归）

| 用例 | 期望（修订 02） | 实测 | 结果 |
| --- | --- | --- | --- |
| 1280 无滚动条（smoke） | 190 / 284，inner 698，合计 698 | 190 / 284，inner 699（描边取整 +1），合计一致 | 通过 |
| 1280 有滚动条（2000 账号库） | 186 / 275，inner 685，合计 685 | 186 / 275（地址文本起点 436、更新列 710），inner 685 | 通过 |
| R2 地址复制按钮贴合（有滚动条档） | 按钮左缘 = 文本 advance 右缘 + 6 | 悬停高亮块 575–602（28×28）；文本 19 字符 advance ≈569 → 间隔 6 | 通过 |
| R4 折叠 | 点组头收起，账号数与 chip 保留，其他环境不受影响 | 生产库-001 收起（›）、仍显示「20 个账号」与 chip、生产库-002 正常展开 | 通过 |

> 因本轮生产代码零改动，R1/R2/R3/R4 其余用例沿用第 3 章结论；本轮只对「口径变化点」与「易受链接期改动影响点」做抽样确认。

## 8.5 Windows 产物静态核验（独立工具解析）

工具：`pefile`（第三方 PE 解析）+ `sha256sum` + `unzip`，不依赖产物 README 的自述。

| 检查项 | 期望 | 实测 | 结果 |
| --- | --- | --- | --- |
| `stillvault.exe` 位数/机器 | PE32+ / x64 | `magic=0x20b`、`machine=0x8664` | 通过 |
| 子系统 | GUI（无控制台窗口）= 2 | `subsystem=2` | 通过 |
| `.rsrc` 图标 | 7 个尺寸、ID=1 | `RT_ICON` 7 条；`RT_GROUP_ICON` id=1、`images=7` | 通过 |
| 安装包版本 | FileVersion / ProductVersion = 1.0.6.0 | 字符串与 `VS_FIXEDFILEINFO` 均为 `1.0.6.0 / 1.0.6.0`，ProductName「静匣 StillVault」 | 通过 |
| 安装包图标 | 有应用图标 | `RT_GROUP_ICON` id=103、`images=7` | 通过 |
| 安装包子系统 | GUI | `subsystem=2`（PE32 引导壳，正常） | 通过 |
| portable zip 内容 | 仅 `stillvault.exe` | 1 个文件、3,806,720 B；`unzip -t` CRC 全部 OK | 通过 |
| zip 内 exe 与主 exe 一致 | SHA256 相同 | 两者均 `d4ee4a89…e6fc2` | 通过 |
| `SHA256SUMS-Windows.txt` | 3 个文件全部匹配 | `sha256sum -c` 3/3 OK | 通过 |
| 免安装包可移植性 | 不依赖非系统 DLL | **依赖 `VCRUNTIME140.dll`**（另有 UCRT `api-ms-win-crt-*`，Win10+ 自带） | **不通过 → QA-1701** |
| exe 版本资源 | （无强制要求） | 仅 `RT_ICON`/`RT_GROUP_ICON`，无 `RT_VERSION`（资源管理器「详细信息」不显示文件版本；关于页版本来自 `CARGO_PKG_VERSION`，正常） | 观察项 |
| 安装包内部 exe | 应为 GUI 构建 | 无 7z，无法解包 NSIS 载荷；以安装包 1.83 MB（zip 2.03 MB / exe 3.81 MB，LZMA 压缩比合理）推断已打包，未能逐字节验证 | 未验证 |

## 8.6 文档与 CI 一致性

| 检查项 | 结果 |
| --- | --- |
| 仓库内 PRD 是否为修订 02 | 是：`docs/releases/v1.0.6/PRD.md` 含「补丁说明 · 修订 02」（Q-01 结论/Q-02 两态表/Q-03 容差与 AC） |
| 仓库内 UI-SPEC 是否为修订 02 | 是：口径依据、`sb=13`、两态说明、B-21/B-22 异常表、§4.7 容差均已对齐 |
| 仓库内验收追溯是否为修订 02 | 是：AC-R1-12/13 新增、R-20/R-21 风险项、§1.1 容差表 |
| 仓库内文档与交付目录文档是否一致 | `diff -q` 无差异（PRD、UI-SPEC 均 SAME） |
| CHANGELOG 是否为最新提交 | 是（`c4c3c48` 内含图标修复条目：「两条链路都带图标且不引入任何运行时依赖」） |
| IMPLEMENTATION 是否最新 | 是（13:25 更新，晚于 `c4c3c48`）；§4 为 169/31，§1.1 残留 166/28（QA-1703） |
| CI 能否正确读取版本 | 能：新增「读取并校验版本号」步骤从 `Cargo.toml`（`^version = "(.*)"` → `[workspace.package] version = "1.0.6"`）取值写入 `GITHUB_ENV`，打包与 NSIS 共用 `$env:STILLVAULT_VERSION`；产物名 `StillVault-1.0.6-x64-portable.zip`、`StillVault-Setup-1.0.6-x64.exe` 与 `installer/stillvault.nsi` 的 `$VERSION` 插值一致 |
| CI 版本校验的副作用 | 步骤内硬编码「预期 1.0.6」，仅 `Write-Warning`（不阻塞）：下一个版本会持续告警，建议改为与 tag 比对（观察项） |

## 8.7 新发现问题

### QA-1701 免安装包/安装包依赖 `VCRUNTIME140.dll`（Medium，发布链路）

- 现象：`stillvault.exe` 导入表含 `VCRUNTIME140.dll`（MSVC 动态 CRT）；`StillVault-1.0.6-x64-portable.zip` 内只有 `stillvault.exe`，未附带该 DLL，也未使用 `+crt-static`。
- 复现：`pefile` 读导入表（见 §8.5）；等价于在**未安装 VC++ 2015–2022 运行库**的干净 Windows 上双击 exe，预计报「找不到 VCRUNTIME140.dll」。
- 期望：免安装包在干净机器可直接运行（1.0.5 的 gnu 产物为静态 mingw 运行时，无此依赖）。
- 实际：依赖 VC++ 运行库；README 已自述该风险但未验证。
- 影响：免安装包的核心卖点（拷了就能跑）在部分机器上不成立；安装包同样受影响（未捆绑 redist）。
- 建议（择一）：① 发布构建加 `RUSTFLAGS=-C target-feature=+crt-static`；② 免安装包附带 `vcruntime140.dll`（app-local）；③ 安装包内置 VC redist 静默安装；④ 回到 `x86_64-pc-windows-gnu` 产物。并在 Windows 干净机复验。

### QA-1702 CI 打包的是「console 特性」构建（Medium，发布链路；静态判定）

- 证据链：`main.rs` 用 `#![cfg_attr(all(windows, not(debug_assertions), not(feature = "console")), windows_subsystem = "windows")]`；`windows.yml` 步骤顺序为「构建 release（默认特性）→ 冒烟测试（`cargo build --release --locked --features console`）→ 读取版本 → 打包（取 `target/release/stillvault.exe`）」。
- 推断：冒烟步骤会把同一个 `target/release/stillvault.exe` **覆盖为 console 子系统（CUI）**构建，随后被打进 zip 与 NSIS；即 CI 产物会带控制台窗口。本轮 `release/stillvault.exe` 经核验为 `subsystem=2`，说明该产物是本地 `cargo-xwin` 构建（`release/README.md` 亦如此说明），**并非 CI 产物**，故该缺陷尚未在现有产物上暴露。
- 影响：一旦改由 CI 出包（1.0.6 的发布路径已转向 msvc/CI），用户会看到黑框控制台；新增的「产物齐全性校验」只查存在性与大小，查不出子系统。
- 建议：冒烟构建使用独立 `--target-dir target-smoke`；或在冒烟之后**重建**默认特性 release；或把冒烟步骤前置到 release 构建之前；并在发布前断言 `Subsystem == 2`。

### QA-1703 `dev/IMPLEMENTATION.md` §1.1 测试条数未同步（Very Low，文档）

- 现象：§1.1「本轮 QA 问题闭环」表写「166 passed / 净新增 28」，而 §4 与实测均为 **169 / 31**（`c4c3c48` 又加了 3 条图标集成测试）。
- 影响：后续复核会再次出现口径不一致（正是 QA-1603 的同类问题）。
- 建议：把 §1.1 该格改为「169 passed / 净新增 31」并注明 3 条来自 QA-1605。

## 8.8 Bug 清单状态汇总（截至 `c4c3c48`；最终状态见 §9.6）

| 编号 | 级别 | 首轮状态 | 复测状态 | 备注 |
| --- | --- | --- | --- | --- |
| QA-1601 | Low | 列宽偏离速查表 | **关闭**（判定：预期行为；修订 02 双态口径 + 3 条单测 + 文档同步，GUI 两态实测吻合） | 接受项：1120–1131 有滚动条时地址列隐藏 |
| QA-1602 | Low | bundle 非自包含 | **关闭**（空目录 clone 成功） | clone 后需切到 `origin/trae/...` 分支 |
| QA-1603 | Low | 文档与实测不符 | **基本关闭**（主结论已改；§1.1 残留见 QA-1703） | — |
| QA-1604 | Low | NSIS 失败不报警 | **关闭**（硬失败 + 产物断言 + 上传 error 策略） | 建议补子系统断言，见 QA-1702 |
| QA-1605 | Low | msvc 产物无图标 | **关闭**（`.rsrc` 7 尺寸 + ID=1 + 3 条守卫测试；产物核验通过） | gnu 链路未复验（无 windres） |
| QA-1701 | Medium | — | **新开** | msvc 产物依赖 `VCRUNTIME140.dll` |
| QA-1702 | Medium | — | **新开** | CI 打包 console 构建（静态判定，需 CI 实跑复核） |
| QA-1703 | Very Low | — | **新开** | IMPLEMENTATION §1.1 条数残留 |

## 8.9 复测结论

**功能与验收层面：可发布。** 5 项原问题全部闭环，且修复方式没有触碰生产代码（唯一源码改动在测试模块内），全量 169 项测试、clippy、格式、构建、体积均无回归；修订 02 的双态口径在 Linux 两态实测中完全吻合（190/284 与 186/275），文档与代码口径一致；Windows 产物在静态层面满足「PE32+ / GUI / 7 尺寸图标 / 安装包 1.0.6.0 / CRC / SHA256」全部要求。

**发布链路层面：两项须先决策。**

1. **QA-1701（CRT 依赖）**：免安装包在干净机器可能起不来，属「可发布性」问题，优先于其余事项；建议 `+crt-static` 后重出产物并在干净 Windows 复验。
2. **QA-1702（CI 覆盖 console 构建）**：若 1.0.6 改由 CI 出包，会得到带控制台窗口的 exe；须调整步骤顺序或独立 target-dir，并在打包前断言子系统=2。

**最终判定：可以发布（附条件）**——条件为：① 解决 QA-1701 并重出 Windows 产物；② 修正 QA-1702 或明确 1.0.6 仍用本地产物发布；③ 完成第 5 章列出的 Windows 真机 8 项验证（安装/卸载、125%/150% DPI、托盘图标实跑、单实例、剪贴板 20 秒清除、会话锁定复位、干净机启动、安装包内载荷确认）。三项全部通过后可打 tag 并发布；仅完成 ①②、未做真机验证时，建议标注「仅 Linux 验证 + Windows 静态验证」的发布说明。

## 8.10 复测证据

| 类型 | 路径 |
| --- | --- |
| 空目录 clone 记录 | `/home/trae/qa-106b/repo`（`git clone <bundle>` 直接成功） |
| 修复 diff | `git diff ebdb5a3..c4c3c48`（11 文件，+441/−62） |
| 测试/构建日志 | §8.3 命令回放（169 passed、clippy 0 error、release 2m50s） |
| GUI 两态截图 | `/home/trae/qa-106b/shots/nobar.png`（190/284）、`shots/withbar.png`（186/275）、`shots/r2-recheck.png`（按钮 575–602）、`shots/r4-recheck2.png`（折叠） |
| PE 解析 | `pefile` 输出（subsystem=2、RT_ICON 7、GROUP_ICON id=1 images=7、Setup 1.0.6.0） |
| 校验和 | `sha256sum -c SHA256SUMS-Windows.txt` → 3/3 OK；`unzip -t` → CRC OK |
| 文档比对 | `diff -q` 仓库副本 vs 交付目录（PRD / UI-SPEC 均一致） |

---

# 9. 最终复测（提交 `8648840`）

| 项 | 值 |
| --- | --- |
| 复测对象 | `8648840ca4bea5f393a6a4d92ceda7b79b540991`（`trae/agent-74e75b23e9301ec2`） |
| 工作区 | `/home/trae/qa-final/repo`（**再次从 bundle 空目录 clone**） |
| Windows 产物 | `/home/trae/stillvault-1.0.6/release/`（exe 3,958,784 B / zip 2,107,145 B / setup 1,895,239 B） |
| 复测日期 | 2026-12-28 |
| 结论 | **QA-1701/1702/1703 全部闭环，无新增缺陷；可发布（附条件：仅剩 Windows 真机验证）** |

## 9.1 改动范围

`git diff c4c3c48..8648840`：**3 个文件**，无生产代码改动。

| 文件 | 性质 | 内容 |
| --- | --- | --- |
| `.cargo/config.toml` | 构建配置 | 新增 `[target.x86_64-pc-windows-msvc] rustflags = ["-C","target-feature=+crt-static"]`（仅影响 msvc 目标） |
| `.github/workflows/windows.yml` | CI | 冒烟改 `--target-dir target-smoke`；新增「断言发布 exe 为 GUI 子系统」步骤 |
| `CHANGELOG.md` | 文档 | 记录静态 CRT 与 CI 冒烟隔离 |

因无 `src/` 改动，R1–R4 的功能行为与第 3/8 章结论完全一致（本轮 GUI 抽样亦复现同样的数值，见 §9.4）。

## 9.2 QA-1701～1703 闭环核验

### QA-1701 免安装包 CRT 依赖 —— **已闭环**

| 检查 | 期望 | 实测（pefile 独立解析） | 结果 |
| --- | --- | --- | --- |
| CRT 相关导入 | 无 `VCRUNTIME140(.dll/_1)`、`MSVCP140`、`api-ms-win-crt-*` | 导入 15 项：`advapi32 / api-ms-win-core-synch-l1-2-0 / bcrypt / bcryptprimitives / dwmapi / gdi32 / imm32 / kernel32 / ntdll / ole32 / opengl32 / shell32 / shlwapi / user32 / uxtheme`；**CRT 类命中 0** | 通过 |
| 位数/机器/子系统 | PE32+ / 0x8664 / 2(GUI) | `magic=0x20b`、`machine=0x8664`、`subsystem=2` | 通过 |
| 图标资源 | 7 尺寸、ID=1 | `RT_ICON` 7 条；`GROUP_ICON` id=1、`images=7`（`.rsrc` 30,720 B） | 通过 |
| 安装包版本 | 1.0.6.0 | `VS_FIXEDFILEINFO` 与字符串表均 `FileVersion=1.0.6.0 / ProductVersion=1.0.6.0`，ProductName「静匣 StillVault」 | 通过 |
| 安装包依赖 | 仅系统 DLL | 导入 7 项（`ADVAPI32/COMCTL32/GDI32/KERNEL32/SHELL32/USER32/ole32`） | 通过 |
| portable zip | 单文件 + CRC + 哈希一致 | 1 个文件 `stillvault.exe`（3,958,784 B）；`unzip -t` CRC OK；zip 内 exe 与独立 exe SHA256 同为 `b9109c65…da983` | 通过 |
| `SHA256SUMS-Windows.txt` | 3/3 匹配 | `sha256sum -c` 全部 OK | 通过 |

> 说明：`api-ms-win-core-synch-l1-2-0.dll` 属 Windows API Set（系统组件），不是 UCRT/CRT，符合「仅系统 DLL」口径。

### QA-1702 CI 打包 console 构建 —— **已闭环**

| 检查 | 期望 | 实测 | 结果 |
| --- | --- | --- | --- |
| 冒烟是否独立 target 目录 | 是 | `cargo build --release --locked --features console --target-dir target-smoke -p stillvault-app`，并运行 `./target-smoke/release/stillvault.exe` | 通过 |
| 打包前是否有 GUI 子系统断言 | 是，且在打包之前 | 步骤 7「断言发布 exe 为 GUI 子系统（QA-1702）」→ 步骤 8「打包便携版」→ 9 NSIS → 10 校验齐全 | 通过 |
| 断言实现是否正确 | 读 PE 头并判 subsystem==2，不等即失败 | 校验 `MZ`、`PE\0\0`，`[BitConverter]::ToUInt16($b, $pe + 24 + 68)`（PE32+ 子系统偏移正确），并打印 size/sha256；`$subsystem -ne 2` 时 `throw` | 通过 |
| workflow YAML 是否可解析 | 是 | `yaml.safe_load` 成功，`jobs.build.steps` 共 12 步，顺序如上 | 通过 |
| 版本号是否单源 | 是，且为 1.0.6 | `Cargo.toml` `[workspace.package] version = "1.0.6"` → 步骤 6 读入 `GITHUB_ENV` → 打包（8）/NSIS（9）/产物校验（10）均用 `$env:STILLVAULT_VERSION` | 通过 |
| 产物名 | 1.0.6 | `StillVault-1.0.6-x64-portable.zip`、`StillVault-Setup-1.0.6-x64.exe`（与 `installer/stillvault.nsi` 的 `$VERSION` 插值一致） | 通过 |

> 遗留观察（不影响结论）：步骤 6 仍硬编码「预期 1.0.6」并只 `Write-Warning`；若发布流程用 tag 触发，建议改为与 tag 比对。另 `.cargo/config.toml` 的 target rustflags 会被环境变量 `RUSTFLAGS` 覆盖，若将来 CI 注入 RUSTFLAGS 需同时带上 `+crt-static`。

### QA-1703 IMPLEMENTATION 计数 —— **已闭环**

| 检查 | 实测 | 结果 |
| --- | --- | --- |
| §1.1 表格 | 已改为「169 passed / 净新增 31，见 §4」（QA-1703 行亦记录此次修正） | 通过 |
| §4 | 「169 passed / 0 failed」+「净新增 31（169−138）」+ 分项 app 70 / 集成 3 / core 90 / pipeline 6 | 通过 |
| 残留「166 / 28」 | 全文仅剩 §4 末尾一句**有意保留的历史更正说明**（「上一版说明自述新增 28 条时实际只有 25 条」），非口径残留 | 通过 |

## 9.3 全量回归

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 测试 | `cargo test --offline --workspace` | **169 passed / 0 failed**（70 + 3 + 90 + 6），与 IMPLEMENTATION 一致 |
| clippy | `cargo clippy --offline --workspace --all-targets` | 0 error；app bin 69 warning（与上轮同量） |
| 格式 | `rustfmt --check`（build.rs / workspace.rs / tests） | 退出码 0 |
| 构建 | `cargo build --offline --release -p stillvault-app` | 成功；Linux 二进制 **5,491,800 B**，与 `c4c3c48` 完全相同（证明 msvc 专属配置未影响其他目标） |

## 9.4 GUI 抽样复测（Linux）

| 用例 | 期望（修订 02） | 实测 | 结果 |
| --- | --- | --- | --- |
| 1280 无滚动条 | 190 / 284 | 190 / 284（inner 699，合计一致） | 通过 |
| 1280 有滚动条（2000 账号） | 186 / 275 | 186 / 274（地址列文本起点 436 → 更新列 710，地址列差 1 为字形 bearing） | 通过 |
| 地址复制按钮贴合 | 文本 advance 右缘 + 6，28×28 | 悬停高亮 575–602（28×28），间隔 6 | 通过 |
| 环境折叠 | 收起、其余环境不受影响、账号数保留 | 生产库-001 收起（›），仍显示「20 个账号」与 chip，生产库-002 正常展开 | 通过 |

## 9.5 静态 CRT 的副作用评估（本轮唯一构建行为变化）

| 维度 | 评估 | 结论 |
| --- | --- | --- |
| 运行时依赖 | 导入表 CRT 类清零，仅系统 DLL；安装包本身也只依赖系统 DLL | 收益（消除干净机启动失败） |
| 体积 | exe 3,806,720 → 3,958,784 B（**+152,064 B / +4.0%**）；对比 **1.0.5 基线 3,975,168 B 反而 −16,384 B**；安装包 1,895,239 B vs 1.0.5 的 1,880,943 B = **+14,296 B（+0.76%）≤40 KB** | 满足 PRD AC-NF-03（exe ≤+60 KB、安装包 ≤+40 KB、≤15 MB） |
| 其他目标 | `.cargo/config.toml` 配置按三元组限定；Linux 二进制与上轮逐字节同尺寸，gnu 链路未受影响 | 无回归 |
| 潜在坑 | ① 环境变量 `RUSTFLAGS` 会覆盖 config 中的 rustflags（需同步带 `+crt-static`）；② 静态 CRT + LTO 已在本产物正常链接，未见符号冲突 | 观察项，不阻塞 |
| 功能 | 无 `src/` 改动，GUI 抽样与上轮一致 | 无回归 |

## 9.6 Bug 清单最终状态（截至 `8648840`）

| 编号 | 级别 | 状态 | 闭环依据 |
| --- | --- | --- | --- |
| QA-1601 | Low | **关闭** | 修订 02 双态口径 + 3 条单测 + GUI 两态实测吻合（§8.2、§9.4） |
| QA-1602 | Low | **关闭** | 两次空目录 clone 成功（§8.2、§9.1 工作区） |
| QA-1603 | Low | **关闭** | IMPLEMENTATION 169/31、147/171 更正（§9.2） |
| QA-1604 | Low | **关闭** | NSIS 硬失败 + 产物齐全性断言 + 上传 error（§8.2） |
| QA-1605 | Low | **关闭** | `.rsrc` 7/7 + ID=1 + 3 条守卫测试 + 产物核验（§9.2） |
| QA-1701 | Medium | **关闭** | 导入表 CRT 类清零、仅系统 DLL（§9.2） |
| QA-1702 | Medium | **关闭** | 冒烟 `target-smoke` + 打包前 subsystem==2 断言 + YAML 可解析（§9.2） |
| QA-1703 | Very Low | **关闭** | §1.1 已同步 169/31（§9.2） |
| — | — | 观察项（不计缺陷） | ① CI 版本校验硬编码 1.0.6（仅告警）；② `RUSTFLAGS` 可覆盖 crt-static；③ 安装包内载荷无 7z 未能逐字节解包；④ exe 无 `RT_VERSION`（文件属性不显示版本，关于页正常） |

## 9.7 最终结论

**可以发布。** 剩余条件仅为 Windows 真机验证，不再有代码/构建/打包层面的阻塞项。

- **功能与验收**：R1–R4 全部通过；169 条自动化测试 0 失败；clippy / 格式 / 构建无回归；两态列宽、复制按钮贴合、折叠行为在最终产物对应的源码上复核一致。
- **发布链路**：官方 msvc 产物已静态链接 CRT（零外部依赖）、图标 7/7、GUI 子系统、安装包版本 1.0.6.0、zip 单文件且哈希一致、校验和可验证；CI 已具备「冒烟不污染发布产物 + 打包前子系统硬断言 + 产物齐全性校验 + 版本单源」四道闸门。
- **体积**：exe 3,958,784 B、安装包 1,895,239 B，均在 PRD AC-NF-03 预算内（相对 1.0.5 的增量分别为 −16,384 B 与 +14,296 B）。

**发布前仍需在 Windows 真机完成（本环境无法验证，如实保留）**：

1. 实际安装 / 卸载、开始菜单与快捷方式、`Programs and Features` 卸载项；
2. 125% / 150% DPI 下的列宽（190/284 两态）与文本截断；
3. 托盘图标实跑（`LoadIconW(hinstance, 1)`）、单实例、剪贴板 20 秒自动清除、会话锁定后的折叠/锁库复位；
4. **干净 Windows（无 VC++ 运行库）启动免安装包** —— 导入表已证明不需要 CRT DLL，仍需实机确认；
5. 安装包内载荷（应为 GUI 构建）解包核对：受工具限制未能逐字节验证，建议真机安装后检查 exe 子系统与图标。

在上述 5 项通过后即可打 `v1.0.6` tag 并发布；若时间受限，可先以「Linux 全量 + Windows 静态核验」口径发布，并在发布说明中标注真机验证进度。

## 9.8 最终复测证据

| 类型 | 路径 / 命令 |
| --- | --- |
| 空目录 clone | `/home/trae/qa-final/repo`（`git clone <bundle> repo` 成功，`HEAD=8648840`） |
| 改动范围 | `git diff c4c3c48..8648840`（3 文件） |
| 测试/构建 | §9.3 命令回放（169 passed / clippy 0 error / 5,491,800 B） |
| PE 解析 | `pefile`：exe `subsystem=2`、导入 15 项无 CRT、`RT_ICON 7`、`GROUP_ICON id=1 images=7`；setup `1.0.6.0`、导入 7 项系统 DLL |
| 校验和 | `sha256sum -c SHA256SUMS-Windows.txt` → 3/3 OK；`unzip -t` → CRC OK；zip 内 exe 哈希 == 独立 exe |
| YAML | `yaml.safe_load` 成功，12 步顺序正确（冒烟 5 → 断言 7 → 打包 8） |
| GUI 截图 | `/home/trae/qa-final/shots/{nobar,withbar,r2,r4}.png` |
