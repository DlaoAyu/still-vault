# 静匣 StillVault V1.0 测试用例明细

> **1.0.3 终版（2026-12-23）**：A～Z 段为 V1.0.0 原始执行记录（原样保留），受后续版本影响的用例已追加终态标注；文末「1.0.3 终版结论」给出重算统计与新增用例 TC-152～TC-155。
> **证据来源**：标「开发环境执行、测试复核」的用例，运行时由开发环境跑出（`test-evidence/retest-1.0.2/`、`retest-1.0.3/`），测试方复核脚本、截图、日志与哈希自洽性，**非测试方独立执行**。

- 被测版本：V1.0.0（原始）／V1.0.1、V1.0.2（历史）／**V1.0.3（终版）**（Linux release/debug 构建；Windows 便携包 / NSIS 包来自 `dist/`）
- 用例来源：`docs/01-PRD.md` 的 17 项 P0（F-01～F-17）、15 项安全验收（S-01～S-15）、`design/02-ui-spec.md` 与 `design/03-handoff.md` 的关键状态
- 执行方式：Linux GUI 由 Xvfb + openbox + xdotool 驱动真实窗口；核心层另建独立测试工程（不复用开发自带测试断言）；Windows 包在 Wine 下冒烟
- 结果标记：**通过**／**失败**／**未验证**（无证据或不具备条件，一律不记为通过）／**部分**（同一用例中部分断言通过）
- 证据目录：`test-evidence/screenshots/`、`test-evidence/logs/`、`test-evidence/scripts/`

## A. 初始化与主密码（F-01）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-001 | 无配置首次启动 | 进入 3 步初始化向导 | 通过 | screenshots/01-init-step1.png |
| TC-002 | 第 1 步默认库路径 | 默认位于用户文档目录 `StillVault/vault.svvault` | 通过 | screenshots/01-init-step1.png |
| TC-003 | 第 1 步路径可修改后下一步 | 保留输入并进入第 2 步 | 通过 | screenshots/02-init-step2.png |
| TC-004 | 主密码 8 字符 | 拒绝并提示至少 12 字符 | 通过 | screenshots/03-init-weak-password.png |
| TC-005 | 主密码与确认不一致 | 拒绝并提示两次不一致 | 通过 | screenshots/04-init-mismatch.png |
| TC-006 | 修正确认框后错误提示清除 | 提示随输入即时消失 | **失败**（B-04）→ **1.0.2 通过**（开发环境执行、测试复核：截图 `B-04-04/05` 显示提示自动清除） | screenshots/06-init-step3.png、05b-init-show-password.png；retest-1.0.2/screenshots/B-04-04-mismatch-error.png、B-04-05-mismatch-error-cleared.png |
| TC-007 | 强度提示 | 输入过程中显示弱/中/强指示 | 通过 | screenshots/03-init-weak-password.png |
| TC-008 | 未勾选“忘记无法找回” | “创建密码库”保持禁用 | 通过 | screenshots/11-create-disabled.png（勾选前不可点） |
| TC-009 | 勾选后创建 | 创建成功并进入工作区 | 通过 | screenshots/12-init-checked.png、13-workspace-empty.png |
| TC-010 | 库文件落盘与权限 | 生成单一容器文件，权限 0600 | 通过 | `stat`: `vault.svvault 600 471B`（logs/fs-vault-state.txt） |
| TC-011 | 初始化不得覆盖已有库 | 已存在文件时 write_new 失败 | 通过 | logs/qa-independent-tests.log（t16） |
| TC-012 | 空库名/超长库名 | 校验拒绝 | 未验证（GUI 未操作；核心层未单独覆盖库名） | — |

## B. 解锁、手动锁定与错误节流（F-02、S-07）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-013 | 正确主密码解锁 | 进入工作区并提示“已解锁” | 通过 | screenshots/28-workspace-after-unlock.png |
| TC-014 | 错误主密码 | 提示错误并给出剩余次数 | 通过 | screenshots/27-unlock-wrong-error.png |
| TC-015 | 连续 5 次错误 | 进入 30 秒等待，解锁按钮禁用 | 通过 | screenshots/107-throttle-5.png、logs/throttle-state.json |
| TC-016 | 等待期提交正确密码 | 仍被拒绝并显示剩余秒数 | 通过 | screenshots/111-throttle-enforced-after-restart.png |
| TC-017 | 节流跨重启 | 重启后等待期仍生效 | 通过 | screenshots/111-throttle-enforced-after-restart.png |
| TC-018 | 第 6 次失败递增等待 | 60 秒，之后逐次翻倍并封顶 900 秒 | 通过 | logs/qa-independent-tests.log（t14） |
| TC-019 | 成功解锁后计数清零 | 节流状态被清除 | 通过 | 解锁后 `.throttle` 文件消失（logs/fs-vault-state.txt） |
| TC-020 | 空密码提交 | 提示“请输入主密码” | 通过 | screenshots/100-big-vault-unlocked_000.png（锁定态） |
| TC-021 | 手动锁定 Ctrl+L | 立即进入锁屏，提示手动锁定 | 通过 | screenshots/66-locked.png |
| TC-022 | 锁屏后解锁入口 | 点“输入主密码解锁”出现输入面板 | 通过 | screenshots/67-lock-unlock-input.png |
| TC-023 | 锁定原因区分 | 手动/空闲/系统锁屏文案不同 | 通过（手动、空闲两种） | screenshots/66-locked.png、77-autolock-fired.png |
| TC-024 | 锁定会重新遮蔽已显示密码 | 解锁后密码回到掩码 | 通过 | screenshots/67-lock-unlock-input.png 提示文案 + 68-unlocked-again.png |
| TC-025 | 锁屏/休眠/注销即锁（Windows 真机） | 恢复后必须重新解锁 | 未验证（无 Windows 真机） | — |
| TC-026 | 最小化时锁定（可选） | 勾选后最小化即锁 | 未验证（未操作该开关） | — |

## C. 系统 / 环境 / 账号管理（F-03、F-04、F-05）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-027 | Ctrl+N 新建系统 | 打开“新建系统”对话框 | 通过 | screenshots/14-system-dialog.png |
| TC-028 | 空系统名保存 | 拒绝并提示 1–100 字符 | 通过 | screenshots/15-system-empty-name.png |
| TC-029 | 正常创建系统 | 列表新增并提示“系统已保存” | 通过 | screenshots/41-system-created.png |
| TC-030 | 系统类型下拉选择 | 键盘 Enter 可展开并选择“数据库” | 通过 | screenshots/39b-combo-enter.png、40-type-selected.png |
| TC-031 | 系统类型下拉鼠标点击 | 点击即展开 | 部分（自动化下鼠标点击未展开，键盘可用；未判定为缺陷） | screenshots/39b-combo-enter.png |
| TC-032 | 环境预设“生产” | 自动填入名称并选中 | 通过 | screenshots/43-env-preset.png |
| TC-033 | 新建环境（含地址） | 环境出现，显示账号数 0 | 通过 | screenshots/44-env-created.png |
| TC-034 | 同系统环境名大小写唯一 | 重复（含大小写）被拒绝 | 通过 | logs/qa-independent-tests.log（t18） |
| TC-035 | 新建账号（用户名+生成密码） | 保存成功，详情显示强度 | 通过 | screenshots/49-account-filled.png、50-account-saved.png |
| TC-036 | 编辑账号改名改密 | 列表与详情同步更新 | 通过 | screenshots/59-account-edit-dialog.png、61-weak-save-result.png |
| TC-037 | 弱密码保存 | 强度显示“很弱”，允许保存并提示 | 通过（PRD 未要求二次确认） | screenshots/60-weak-password-strength.png、61-weak-save-result.png |
| TC-038 | 必填校验（用户名空白） | 拒绝 | 通过 | logs/qa-independent-tests.log（t18） |
| TC-039 | 端口边界（0 / 65535 / 非数字） | 0 拒绝、65535 允许、非数字拒绝 | 部分（核心层验证 0 与非法；UI 输入框未逐项验证） | logs/qa-independent-tests.log（t18、t10） |
| TC-040 | 删除系统需输入名称 | 名称不匹配时“永久删除”禁用 | 通过 | screenshots/124-delete-system-confirm.png、127-delete-name-typed.png |
| TC-041 | 删除系统执行 | 删除并自动生成快照备份 | 通过 | screenshots/129-delete-system-done.png、logs/fs-vault-state.txt |
| TC-042 | 删除环境 | 二次确认后删除 | 未验证（仅确认删除按钮存在） | screenshots/129-delete-system-done.png |
| TC-043 | 删除账号 | 右键菜单“删除账号…”可用 | **失败**（B-01）→ **1.0.2 通过**（开发环境执行、测试复核：右键菜单含删除项、行内删除图标可用，删除后库哈希变化并生成 .bak） | screenshots/123-context-account.png；retest-1.0.2/screenshots/B-01-01-account-context-menu.png、N-02-03-after-delete.png |
| TC-044 | 系统行右键菜单 | 出现编辑/新建环境/删除系统 | 通过 | screenshots/122-context-system.png |
| TC-045 | 账号行右键菜单 | 与系统行一致的菜单 | **失败**（B-01，同 TC-043）→ **1.0.2 通过**（开发环境执行、测试复核：菜单含复制密码/复制用户名/编辑账号/删除账号…，前两项剪贴板断言命中） | retest-1.0.2/screenshots/B-01-01-account-context-menu.png、logs/gui-regression.log |
| TC-046 | 按名称排序 | 点击排序后列表按名称重排 | 部分（控件存在，自动化点击落点不稳，未取得顺序变化前后对比） | screenshots/130-sort-by-name_000.png |
| TC-047 | 按类型筛选 | 下拉含 全部/软件/数据库/网站/服务器 | 通过（下拉展开可见选项） | screenshots/130-sort-by-name_000.png |
| TC-048 | 选中系统后详情面板一致性 | 详情跟随当前选择 | **失败**（B-05）→ **1.0.2 通过**（开发环境执行、测试复核：新建系统后详情显示「未选择账号」空态） | retest-1.0.2/screenshots/B-05-03-after-new-system.png |
| TC-049 | 密码与账号绑定 | 换账号 ID 或换库密钥无法解密 | 通过 | logs/qa-independent-tests.log（t17） |
| TC-050 | 系统名超长（>100） | 拒绝 | 通过 | logs/qa-independent-tests.log（t18） |

## D. 密码生成器（F-06）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-051 | 默认生成 | 长度 20，四类字符齐全 | 通过 | screenshots/47-account-reveal.png、logs/qa-independent-tests.log（t15） |
| TC-052 | 排除易混字符 0O1lI | 生成结果不含这些字符 | 通过 | logs/qa-independent-tests.log（t15） |
| TC-053 | 长度 12 生成 | 结果长度 12 | 通过 | screenshots/48-generator-12.png |
| TC-054 | 长度边界 12/64 允许、11/65 拒绝 | 与预期一致 | 通过 | logs/qa-independent-tests.log（t15） |
| TC-055 | 仅数字字符集 | 只出现数字 | 通过 | logs/qa-independent-tests.log（t15） |
| TC-056 | 字符分布均匀性 | 2000×12 数字样本各数字偏差 <15% | 通过 | logs/qa-independent-tests.log（t15，最大偏差见日志） |
| TC-057 | 随机性与唯一性 | 3000 次生成无重复 | 通过 | logs/qa-independent-tests.log（t15） |
| TC-058 | “使用此密码”回填 | 账号表单密码被填入并关闭生成器 | 通过 | screenshots/49-account-filled.png |
| TC-059 | 独立生成器入口（工具栏“生成密码”） | 可打开并复制到剪贴板 | 未验证（仅账号内生成器已覆盖） | screenshots/47-account-reveal.png |

## E. 复制、剪贴板与密码遮罩（F-07、F-12、S-06）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-060 | 复制密码按钮 | 剪贴板 = 明文密码 | 通过 | logs/clipboard-observations.txt（第 1 条，13 位一致） |
| TC-061 | 复制后 20 秒自动清除 | 到时剪贴板为空 | 通过 | screenshots/52-copied-toast.png、54-clipboard-cleared.png、logs/clipboard-observations.txt |
| TC-062 | 复制提示与倒计时 | toast + 顶栏剩余秒数 | 通过 | screenshots/52-copied-toast.png |
| TC-063 | 不误伤用户新内容 | 内容被替换后不执行清除 | 通过（核心层内容比对；GUI 未另测） | logs/qa-independent-tests.log（t13） |
| TC-064 | 关闭自动清除需二次确认 | 弹出风险确认，取消则保持开启 | 通过 | screenshots/73-clipboard-dropdown.png、74-clipboard-off-confirm.png |
| TC-065 | 复制用户名按钮 | 剪贴板 = 用户名 | 未验证（点击时应用已因空闲锁定，无法判定） | — |
| TC-066 | Ctrl+C 复制密码 | 剪贴板 = 密码，并提示 | **失败**（B-03）→ **1.0.2 通过**（开发环境执行、测试复核：Ctrl+C=密码、Ctrl+Shift+C=用户名，均命中剪贴板并出现 20 秒清除提示） | retest-1.0.2/screenshots/B-03-01-ctrl-c.png、logs/gui-regression.log |
| TC-067 | 显示密码 | 点击眼睛显示明文 | 通过 | screenshots/51-password-revealed.png、51b-password-zoom.png |
| TC-068 | 显示 10 秒自动复原 | 到时回到掩码 | 通过 | screenshots/53-reveal-restored.png |
| TC-069 | 锁定清空剪贴板 | Ctrl+L 后剪贴板为空 | 通过 | logs/clipboard-observations.txt（第 3 条） |
| TC-070 | 剪贴板历史/云剪贴板标记（Windows） | 不进入历史与云同步 | 未验证（无 Windows 真机） | — |
| TC-071 | 切页/失焦复原显示 | 切页或失焦即复原 | 未验证（仅验证 10 秒超时） | — |

## F. 搜索（F-08、S-12）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-072 | Ctrl+F / 点击搜索框 | 进入搜索页 | 通过 | screenshots/55-search-app.png |
| TC-073 | 用户名/系统名子串命中 | 结果按层级展示并高亮 | 通过 | screenshots/55-search-app.png |
| TC-074 | 大小写不敏感 | `USER_1_2` 命中 `user_1_2` | 通过 | logs/qa-independent-tests.log（t12） |
| TC-075 | 密码片段不参与搜索 | 命中 0 条 | 通过 | screenshots/56-search-password-fragment_000.png（界面明示“密码密文不参与搜索”） |
| TC-076 | 空结果状态 | 显示空态与说明 | 通过 | screenshots/22-search-typing.png |
| TC-077 | 2000 账号检索耗时 | 平均 <100 ms | 通过（平均 5.35 ms） | logs/qa-independent-tests-nocapture.log |
| TC-078 | 结果键盘可达 | 上下键切换结果 | 未验证 | — |
| TC-079 | 搜索范围筛选（系统/环境/账号） | 可切换范围 | 未验证（仅见控件） | screenshots/55-search-app.png |

## G. 加密存储、滚动备份、恢复（F-09、F-10）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-080 | 库文件无明文 | 账号/密码/备注/主密码标记零命中 | 通过 | logs/qa-independent-tests.log（t02） |
| TC-081 | 备份文件无明文 | bak1–bak5、导出备份同样零命中 | 通过 | logs/qa-independent-tests.log（t02、t07） |
| TC-082 | 随机位翻转 300 次 | 全部拒绝 | 通过 | logs/qa-independent-tests.log（t03） |
| TC-083 | 截断 15 种长度 + 尾部追加 | 全部拒绝 | 通过 | logs/qa-independent-tests.log（t04） |
| TC-084 | 篡改后重算校验和 | 仍被 AEAD 拒绝 | 通过 | logs/qa-independent-tests.log（t05） |
| TC-085 | 替换 KDF 头部参数 | 拒绝 | 通过 | logs/qa-independent-tests.log（t06） |
| TC-086 | 滚动备份数量 | 8 次保存后恰好 5 份 | 通过 | logs/qa-independent-tests.log（t07）、logs/fs-vault-state.txt |
| TC-087 | bak1 内容 = 上一版本 | 逐字节一致 | 通过 | logs/qa-independent-tests.log（t07） |
| TC-088 | 备份原因记录 | 每份备份有原因文本 | 通过 | screenshots/95-recovery-screen.png（列表含原因）、logs/qa-independent-tests.log |
| TC-089 | 非法容器写入 | 拒绝且原库不变、无临时文件残留 | 通过 | logs/qa-independent-tests.log（t16） |
| TC-090 | 只读目录写入 | 报错且不产生文件 | 通过 | logs/qa-independent-tests.log（t16） |
| TC-091 | 超大文件（70 MiB） | 拒绝读取 | 通过 | logs/qa-independent-tests.log（t16） |
| TC-092 | 导出备份需校验当前主密码 | 错误口令不导出 | 通过 | screenshots/85-backup-wrong-pass.png |
| TC-093 | 导出成功信息 | 显示大小与 SHA-256，文件权限 0600 | 通过（2.6 KB，SHA 与文件一致） | screenshots/86-backup-exported.png |
| TC-094 | 备份口令独立设置 | 可用独立口令导出/恢复 | 未验证（仅验证“使用当前主密码”） | — |
| TC-095 | 恢复前预览 | 显示系统/环境/账号数量与 KDF 参数 | 通过 | screenshots/89-restore-preview.png |
| TC-096 | 错误备份口令恢复 | 拒绝且不改变当前库 | 通过 | screenshots/88-restore-wrong-pass.png、logs/qa-independent-tests.log（t08） |
| TC-097 | 合并恢复去重 | 重复账号跳过，统计正确 | 通过（跳过 4 个） | screenshots/90-merge-result.png |
| TC-098 | 覆盖恢复二次确认 | 风险确认后才执行 | 通过 | screenshots/92-overwrite-selected.png、93-overwrite-confirm.png |
| TC-099 | 覆盖恢复结果 | 数据与备份一致，恢复前自动备份 | 通过 | screenshots/94-overwrite-done.png、logs/fs-vault-state.txt |
| TC-100 | 启动检测到篡改 | 进入异常恢复页并列出 5 份备份 | 通过 | screenshots/95-recovery-screen.png |
| TC-101 | 从备份恢复 | 恢复成功，保留损坏文件副本 | 通过 | screenshots/97-recovered.png、`vault.svvault.corrupt-*`（600） |
| TC-102 | 恢复后密码用当前库 DEK 重新封装 | 恢复出的密码可正常解密 | 通过 | logs/qa-independent-tests.log（t08）+ logs/fs-vault-state.txt |

## H. CSV 导入（F-11）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-103 | UTF-8 BOM / UTF-16LE / GBK 识别 | 编码标注正确、无乱码 | 通过 | logs/qa-independent-tests.log（t10）、screenshots/80-import-mapping.png（GBK 文件） |
| TC-104 | 自动列映射 | 中英文表头均自动匹配 | 通过 | screenshots/80-import-mapping.png |
| TC-105 | 引号内换行 | 单元格保留换行 | 通过 | logs/qa-independent-tests.log（t10） |
| TC-106 | 未闭合引号 | 报解析错误 | 通过 | logs/qa-independent-tests.log（t10） |
| TC-107 | 空文件 | 报错提示 | 通过 | logs/qa-independent-tests.log（t10） |
| TC-108 | 错误行报告 | 逐行给出行号与原因，不阻塞其它行 | 通过（第 4 行“系统名为空”） | screenshots/81b-import-preview.png、83-import-result.png |
| TC-109 | 导入执行与统计 | 新增 2 系统/2 环境/3 账号，失败 1 行 | 通过 | screenshots/83-import-result.png、logs/qa-independent-tests.log（t11）、screenshots/83-import-result.png |
| TC-110 | 导入后密码加密且可解密 | 落库为密文，可正常读取 | 通过 | logs/qa-independent-tests.log（t11）、logs/qa-independent-tests.log（t11）、screenshots/83-import-result.png |
| TC-111 | 重复策略 跳过/覆盖/新建 | 三种策略结果符合预期 | 通过 | logs/qa-independent-tests.log（t11） |
| TC-112 | 500 行导入性能 | <10 s | 通过（1 ms） | logs/qa-independent-tests-nocapture.log |
| TC-113 | 导入到指定系统/环境 | 可选目标而非 CSV 层级 | 未验证 | — |
| TC-114 | 导入不产生明文临时文件 | 全程内存处理 | 通过（strace 未见临时明文文件；库文件无明文） | logs/strace-session.log |

## I. 单实例与文件锁（F-13）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-115 | 启动第二个实例 | 提示已在运行、退出码 0、聚焦首实例 | 通过 | logs/second-instance.log |
| TC-116 | 写入锁互斥 | 两个写者不能同时持锁 | 通过 | logs/qa-independent-tests.log（t16/流水线测试） |
| TC-117 | 异常退出后可重新启动 | 无残留锁阻塞 | 通过（多次 kill 后启动正常） | screenshots/28-workspace-after-unlock.png 等 |
| TC-118 | 库被其它进程占用时的只读提示 | 明确提示只读 | 未验证（GUI 未构造该场景） | — |

## J. 锁定策略补充（F-02）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-119 | 空闲自动锁定 | 设为 1 分钟后到时自动锁定，提示空闲超时 | 通过 | screenshots/76-autolock-1min.png、77-autolock-fired.png |
| TC-120 | 自动锁定时间选项 | 提供 1/5/10/15/30 分钟 | 通过 | screenshots/75-autolock-dropdown.png |
| TC-121 | 默认自动锁定 5 分钟 | 默认为 5 分钟 | 通过 | screenshots/72-settings.png |

## K. 完全离线与隐私（F-14、S-10）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-122 | 全生命周期无 IP socket | 无 AF_INET/AF_INET6 创建与连接 | 通过（0 条；仅 2 个 AF_UNIX） | logs/strace-session.log |
| TC-123 | 无 DNS 查询 | 无 53 端口连接 | 通过 | logs/strace-session.log |
| TC-124 | 无更新/遥测线程 | 代码与 syscall 均无相关网络行为 | 通过 | logs/strace-session.log、关于页说明 |
| TC-125 | 诊断信息不含凭据 | 诊断包脱敏 | 未验证（未导出诊断包） | screenshots/95-recovery-screen.png（存在导出诊断信息入口） |
| TC-126 | 全盘无主密码明文 | 库、备份、配置、临时目录中无主密码 | 通过（扫描库目录、备份、Wine 配置目录） | logs/qa-independent-tests.log（t02） |
| TC-127 | 内存中不常驻全库明文 | 锁定/切页释放明文 | 未验证（无内存取证手段；仅代码审查） | — |
| TC-128 | 依赖与供应链 | 依赖清单与许可合规 | 未验证（未做 cargo-audit / 许可证审计） | — |
| TC-129 | 代码签名/杀软误报 | 有签名或明确校验说明 | 未验证（无签名产物、无真机杀软） | — |

## L. 中文、键盘与缩放（F-15）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-130 | 全中文文案 | 所有页面文案为中文且无乱码 | 通过 | 全部截图 |
| TC-131 | 中文数据展示 | 中文系统名/备注正常 | 通过 | screenshots/100-big-vault-unlocked_000.png、121-delete-account-dialog.png |
| TC-132 | 快捷键 Ctrl+N/Ctrl+F/Ctrl+L | 分别新建/搜索/锁定 | 通过 | screenshots/14-system-dialog.png、55-search-app.png、66-locked.png |
| TC-133 | Tab 焦点可见 | 焦点环可见、可键盘操作 | 通过 | screenshots/32-tab-focus.png（焦点环） |
| TC-134 | 窗口缩小（1000×700） | 布局自适应、不截断不重叠 | 通过 | screenshots/112-resize-1000x700_000.png |
| TC-135 | 最小窗口尺寸限制 | 不允许缩到不可用尺寸 | 未验证 | — |
| TC-136 | 100%–200% 高 DPI（Windows） | 字体与控件不截断 | 未验证（无 Windows 真机） | — |
| TC-137 | 中文输入法输入 | IME 组字正常 | 未验证（自动化无法驱动 IME；已用剪贴板/ASCII 验证输入链路） | — |

## M. 设置与关于（F-16、F-17）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-138 | 设置页分区 | 安全与锁定/备份/外观/库信息 | 通过 | screenshots/72-settings.png、114-library-info.png |
| TC-139 | 库信息展示 | 路径、大小、条目数、KDF、指纹 | 通过 | screenshots/115-library-info.png（Argon2id m=46MiB t=3 p=1） |
| TC-140 | 修改主密码（旧密码错误） | 拒绝且不改库 | 通过 | screenshots/117-change-wrong-old.png |
| TC-141 | 修改主密码（成功） | 旧密码失效、新密码可解锁 | 通过 | screenshots/118-change-password-done.png、119-old-password-rejected.png、120-new-password-unlock.png |
| TC-142 | 关于页信息 | 版本/构建、SHA-256、离线声明、许可证 | 未验证（关于页未单独截图；便携包“离线说明.txt”标注 License: TBD） | test-evidence/logs/wine-smoke-summary.txt |
| TC-143 | 外观页主题 | 浅色固定，暗色为 V1.1 | 通过 | screenshots/114-library-info.png |

## N. 安装包、性能与体积

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-144 | 便携 ZIP 可启动（Wine） | 退出码 0，输出首帧耗时 | 通过（非真机，first_frame_ms=281） | logs/wine-smoke-summary.txt |
| TC-145 | NSIS 安装包静默安装（Wine） | 安装成功并可启动 | 未验证（容器缺 32 位 WoW64，安装器无法运行） | logs/wine-nsis-install.log |
| TC-146 | 安装包载荷一致性 | 与便携版 exe 哈希一致 | 通过 | logs/nsis-extract.log |
| TC-147 | 冷启动（Linux） | ≤2 s | 通过（首帧 41–61 ms，窗口出现 138 ms） | logs/ui-timing.txt |
| TC-148 | 空闲内存（Linux，含软件渲染） | 记录并注明平台 | 通过记录（锁定态 162.9 MB；2000 账号大库已解锁 174.6 MB）：Windows 80 MB 预算未验证 | logs/ui-timing.txt |
| TC-149 | 体积核对 | 便携包 1.92 MiB、安装包 1.73 MiB、exe 3.68 MiB | 通过 | logs/dist-sha256.txt |
| TC-150 | 卸载与残留（Windows 真机） | 卸载后仅保留库与备份 | 未验证 | — |
| TC-151 | CI 与代码签名 | 有 CI 且产物签名 | 未验证（构建报告亦列为未验证） | — |

## 结果汇总

| 结果 | 数量 | 说明 |
|---|---|---|
| 用例总数 | 151 | 覆盖 17 项 P0 与 15 项安全验收的可测项 |
| 通过 | 119 | 含“通过（附限定说明）”的用例 |
| 部分通过 | 3 | TC-031、TC-039、TC-046（同一用例部分断言无证据） |
| 失败 | 5 | TC-006、TC-043、TC-045、TC-048、TC-066 |
| 未验证 | 24 | 无 Windows 真机、无 IME、无内存取证等条件缺失项 |

- 已执行用例通过率：119 /（151 − 24）= **93.7%**
- 全量用例通过率：119 / 151 = **78.8%**
- 未取得证据的项一律记为“未验证”，不折算为通过。

---

## 1.0.1 复测结论（历史记录，已被 1.0.2 终版取代）

**复测条件**：源码/产物已确认为 1.0.1（`c6a571a` 修复提交，包体 SHA-256 与构建报告逐位一致）；`cargo test --workspace` 94 passed；KDF 用 release 构建的 `kdf_bench` 实测。**本沙箱缺 `libxkbcommon-x11`（GUI 无法开窗）、缺 Wine、缺 C 工具链且 apt 无网络**，因此所有鼠标/键盘交互类用例本次**无法复跑**。详见 `logs/retest-env.txt`。

### 受影响用例的复测判定

| 用例 | 1.0.0 结果 | 1.0.1 复测判定 | 判定依据 |
|---|---|---|---|
| TC-006 | 失败（B-04） | **待复验** | `refresh_confirm_error` 每帧清理 + 4 个单元测试通过；无 GUI 未复验 |
| TC-043 | 失败（B-01） | **待复验** | 行内 `Icon::Trash`「删除账号」+ `Dialog::DeleteAccount`（自动备份）已在代码与发布 exe 中；无 GUI 未复验 |
| TC-045 | 失败（B-01） | **待复验** | 账号右键菜单已含「删除账号…」；无 GUI 未复验 |
| TC-048 | 失败（B-05） | **待复验** | `Selection::reset_for_new_system` + 单元测试；无 GUI 未复验 |
| TC-066 | 失败（B-03） | **待复验** | 识别 `Event::Copy`，Ctrl+C/Ctrl+Shift+C 分流 + 3 个单元测试；无 GUI 未复验 |
| TC-013/TC-021 等解锁相关 | 通过 | **通过（不变）** | KDF 变更后解锁链路由 `kdf_bench e2e` 实测 582–689 ms 覆盖 |
| S-03（安全清单，非用例） | 未通过 | **通过** | 默认参数实测 580.4–600.5 ms，落在 0.3–1.5 s |

### 新增回归观察（非原用例）

| 编号 | 内容 | 判定 |
|---|---|---|
| N-01 | 全局 `selectable_labels=false` 后，「设置 → 库信息」的**库路径**与**文件指纹**、关于页与错误提示均不可选中，且无复制按钮 → 无法复制核对/报障 | 1.0.2 **已修复**（见 TC-152） |
| N-02 | `DeleteAccount` 先改内存再保存，保存失败时未回滚内存、未重置选中项 | 1.0.2 **已修复**（见 TC-153，失败路径仅单测） |
| 回归：960×640 列宽 | 操作列 86→140 px、账号列 `-300`→`-340`，窄宽度下自动隐藏地址列；算术上不溢出 | **未验证**（无 960×640 截图） |
| 回归：非工作区快捷键 | 复制判定前对 `screen != Workspace` 提前返回，`Esc`/`Ctrl+L/F/N/G` 处理在此之前 | 代码逻辑正确，**运行时未验证** |
| 回归：冒烟配置清理 | 冒烟用一次性配置目录且退出删除；临时库 `smoke_dir` 在 `on_exit` 删除并在写 config 前 return | 代码逻辑正确，**无 Wine 未验证** |

### 统计（1.0.1 口径，历史）

| 结果 | 数量 | 说明 |
|---|---|---|
| 用例总数 | 151 | 不变 |
| 已验证通过 | 119 | 78.8%；不因修复上调 |
| 待复验（原失败） | 5 | TC-006、TC-043、TC-045、TC-048、TC-066 |
| 部分通过 | 3 | TC-031、TC-039、TC-046 |
| 未验证 | 24 | 条件缺失项（含本次无法运行的 GUI/Wine 项） |

> 结论：1.0.1 的修复**在代码、单元测试与发布产物三个层面均可确认存在**，但**运行时行为未取得独立证据**。要得到「已验证修复」的判定，须在具备 X11 依赖与 Wine 的环境重跑 TC-006/043/045/048/066 与 0.7 的回归项。

---

## 1.0.2 终版结论（2026-12-23）

**证据来源**：1.0.2 的运行时证据由**开发环境执行**（`test-evidence/retest-1.0.2/`：12 项 GUI 回归 PASS、24 张截图、S-05/S-13 安全检查 10 项 PASS、Wine 冒烟），测试方做**证据链复核**；测试方**独立执行**的是 `cargo test --workspace`（97 passed）、KDF 基准（598.7 ms / 端到端 592.0 ms）、产物哈希与 exe 字符串、依赖与导入表自检。

### 原失败用例的终态

| 用例 | 1.0.1 | 1.0.2 终态 | 复核依据 |
|---|---|---|---|
| TC-006 | 待复验 | **通过**（开发环境执行、测试复核） | 提示出现→改正后自动消失的截图对比；区域像素差异 3616 |
| TC-043 | 待复验 | **通过**（同上） | 行内删除图标 + 确认框 + 删除后库哈希变化、生成 .bak |
| TC-045 | 待复验 | **通过**（同上） | 右键菜单四项齐全，复制密码/用户名剪贴板断言命中 |
| TC-048 | 待复验 | **通过**（同上） | 新建系统后详情为「未选择账号」空态 |
| TC-066 | 待复验 | **通过**（同上） | Ctrl+C=密码、Ctrl+Shift+C=用户名，双 toast 可见 |

### 新增用例（1.0.2）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-152 | N-01 非敏感字段复制按钮 | 库信息页「库文件」「文件指纹」、关于页「数据位置」、Danger/Warn 提示条均有复制按钮，剪贴板内容与显示值一致 | **通过**（开发环境执行、测试复核） | retest-1.0.2/screenshots/N-01-02…07、logs/gui-regression.log（剪贴板=库路径/库文件 SHA-256） |
| TC-153 | N-02 删除账号事务化 | 先落盘后提交；写失败时库与选中项不变 | **部分通过**：成功路径 GUI 证实（哈希变化+快照+列表变化）；失败路径仅单元测试 `delete_account_keeps_vault_when_save_fails`，GUI 无法制造写失败 | retest-1.0.2/logs/n02-vault-dir.txt、cargo test |

### 新增用例（1.0.3）

| ID | 用例 | 预期 | 结果 | 证据 |
|---|---|---|---|---|
| TC-154 | R-01a 删除环境（事务式） | 确认框含账号数与「自动生成滚动备份」；删除后库哈希变化、备份增加、列表/详情同步 | **通过**（开发环境执行、测试复核：哈希变化、备份 4→6、像素差 77679） | retest-1.0.3/screenshots/R-01-01…03、logs/gui-regression.log |
| TC-155 | R-01b 删除系统（名称确认 + 事务式） | 未输入名称时「永久删除」禁用且库不改写；输入后删除生效、生成快照、列表与详情同步 | **通过**（开发环境执行、测试复核：R-01b0 禁用态+库未改写；R-01b 哈希变化、备份 6→8、系统 5→4、toast） | retest-1.0.3/screenshots/R-01-04…07、logs/r01-vault-dir.txt |

### 统计（1.0.2 口径，历史，153 条）

| 结果 | 数量 | 说明 |
|---|---|---|
| 用例总数 | **153** | 151 原始 + TC-152/TC-153 |
| 通过 | **125** | 含 5 条经开发环境证据+测试复核改判的用例 |
| 部分通过 | 4 | TC-031、TC-039、TC-046、TC-153 |
| 未验证 | 24 | Windows 真机、IME、内存取证等条件缺失项 |
| 失败 | **0** | — |

- 已执行用例通过率：**125 / 129 = 96.9%**
- 全量用例通过率：**125 / 153 = 81.7%**

### 仍存在的风险项（不计入用例失败）

| 编号 | 级别 | 内容 | 状态 |
|---|---|---|---|
| R-01 | P2 | 删除系统（`dialogs.rs:507`）/删除环境（`:544`）仍「先改内存后落盘」，与 N-02 修复前同构 | **1.0.3 已修复**（见 TC-154/TC-155） |
| — | 中 | 产物与关于页仍标 `License: TBD`，注明「许可证明确前不应对外再分发」 | 公开发布阻断项 |
| — | 中 | Windows 真机项（DPI/剪贴板历史/锁屏即锁/断电/安装卸载/内存）全部未验证 | 未验证 |

---

## 1.0.3 终版结论（2026-12-23）

**证据来源**：1.0.3 运行时证据由**开发环境执行**（`test-evidence/retest-1.0.3/`：GUI 回归 15/15 PASS、31 张截图、安全自查 10 项 PASS、Wine 冒烟），测试方做**证据链复核**；测试方**独立执行** `cargo test --workspace`（102 passed）、KDF（617.6 ms / 端到端 625.5 ms）、产物哈希与 exe 字符串、依赖与导入自检、**写路径源码审计**。

### 新增用例

| ID | 用例 | 结果 | 复核要点 |
|---|---|---|---|
| TC-154 | R-01a 删除环境 | **通过** | 确认框含账号数与「自动生成滚动备份」；删除后哈希变化、备份 4→6、列表/详情同步 |
| TC-155 | R-01b 删除系统 | **通过** | 未输入名称时按钮禁用且库未改写；输入后删除生效、备份 6→8、系统 5→4、toast |

### 统计（1.0.3 终版口径，155 条）

| 结果 | 数量 | 说明 |
|---|---|---|
| 用例总数 | **155** | 151 原始 + TC-152/153（1.0.2）+ TC-154/155（1.0.3） |
| 通过 | **127** | 含各轮依据开发环境证据+测试复核改判的用例 |
| 部分通过 | 4 | TC-031、TC-039、TC-046、TC-153 |
| 未验证 | 24 | Windows 真机、IME、内存取证等条件缺失项 |
| 失败 | **0** | — |

- 已执行用例通过率：**127 / 131 = 96.9%**
- 全量用例通过率：**127 / 155 = 81.9%**

### 写路径审计结论（测试方独立核对）

- `crates/stillvault-app/src` 中**已无** `unlocked.as_mut()` 直接改库后落盘的路径；读写分离为 `as_ref()` 只读 + `commit_update`。
- 逐项核对 15 类写操作：新建/编辑系统、环境、账号、删除账号/系统/环境、重排、安全设置、重命名、剪贴板设置、CSV 导入、备份合并/覆盖恢复 → 均走 `commit_update`；改主密码（`auth.rs:798`）与异常恢复（`:1000`）保持「先写盘成功后才换会话」。
- **未发现遗漏的用户写路径**；仅 `--smoke` 播种路径（`app.rs:591-680`）仍直接构造内存后落盘，属一次性创建丢弃型冒烟库，不涉及用户数据（建议在审计表补一行说明）。



---

## 1.0.4 新增用例（2026-12-23）

> 覆盖 1.0.4 的 4 项实机反馈 + 3 项追加需求。执行环境：Linux Xvfb（`WINIT_X11_SCALE_FACTOR=1`，
> 物理像素 = 逻辑像素 × 缩放），脚本 `scripts/gui-shots.sh`、`scripts/gui-regression-1.0.4.sh`，
> 证据 `test-evidence/retest-1.0.4/`。

| ID | 用例 | 预期 | 结果 | 证据 |
| --- | --- | --- | --- | --- |
| TC-156 | 960×640 @100% 三栏工作区 | 无贴边/截断/重叠；窄窗口隐藏地址列但详情可查 | 通过 | `screenshots/workspace-960x640-100.png` |
| TC-157 | 1280×800 @100% | 三栏完整、环境分组清晰 | 通过 | `screenshots/workspace-1280x800-100.png` |
| TC-158 | 1440×900 @100% | 同上，内容区留白一致 | 通过 | `screenshots/workspace-1440x900-100.png` |
| TC-159 | 960×640/1280×800/1440×900 @150% | 高 DPI 下逻辑布局不变、不截断 | 通过 | `screenshots/workspace-*-150.png`（3 张） |
| TC-160 | 960×640/1280×800/1440×900 @200% | 同上 | 通过 | `screenshots/workspace-*-200.png`（3 张） |
| TC-161 | 表头与数据列对齐 | 四列偏差 ≤3px | 通过 | `regression/B-07-alignment.txt`（1/0/1/1 px） |
| TC-162 | 200% 下表头对齐 | 四列偏差 ≤3px | 通过 | 本轮运行 `check-table-alignment.py --scale 2.0` |
| TC-163 | 账号「地址/主机」复制 | 剪贴板内容 = `db.internal`，Toast 提示 20 秒清除 | 通过 | `regression/B-09-*.png`、日志剪贴板断言 |
| TC-164 | 环境主机复制 | 主机旁复制按钮写入同一路径（ClipboardGuard） | 通过 | `02-service-name-detail.png`（按钮可见）+ 代码路径复用 |
| TC-165 | 环境分组可辨识 | 卡片边框 + 组间距 + 标题栏背景 + 主题色竖条，至少两种手段 | 通过 | `screenshots/04-empty-environment-group.png`、`regression/B-12-*.png` |
| TC-166 | 空环境状态 | 显示「这个环境还没有账号。新建账号」，卡片不塌陷 | 通过 | `screenshots/04-empty-environment-group.png` |
| TC-167 | 锁屏/休眠开关默认开启 | 设置页默认勾选；旧配置升级后仍为开启 | 通过 | 单元测试 `old_config_defaults_keep_previous_behavior`；`08-settings-lock.png` |
| TC-168 | 关闭锁屏/休眠锁定 | `config.json` 写入 `lock_on_session_lock: false`；空闲锁定不受影响 | 通过 | `regression/B-11-*`、单元测试 `session_lock_respects_toggle` |
| TC-169 | 关闭行为默认「直接退出」 | 旧配置升级后仍为退出 | 通过 | 单元测试 `old_config_defaults_keep_previous_behavior` |
| TC-170 | 关闭行为切到托盘并持久化 | `config.json` 写入 `minimize_to_tray` | 通过 | `regression/B-10-close-behavior.png`、日志 grep |
| TC-171 | 无托盘平台降级 | 选择托盘后如实提示「当前构建没有系统托盘，关闭时仍会直接退出」 | 通过 | 单元测试 `tray_behavior_hides_only_when_tray_available` |
| TC-172 | 托盘菜单映射 | 菜单项 1/2 分别对应显示主窗口/退出；未知项忽略 | 通过 | 单元测试 `tray_menu_items_map_to_actions` |
| TC-173 | 应用图标资源 | exe 内含 16/24/32/48/64/128/256 七个尺寸 + group icon | 通过 | `logs/icotool-exe-icon.txt` |
| TC-174 | 服务名保存/读取/清空 | 数据库账号写入后重开仍在；清空后为空 | 通过 | `app::tests::service_name_persists_and_clears`、`03-account-form-service-name.png` |
| TC-175 | 服务名旧库兼容 | 无该字段的库正常解析为空并通过校验 | 通过 | `model::service_name_tests::old_library_without_service_name_still_loads` |
| TC-176 | 服务名仅数据库类型出现 | 非数据库系统表单无该字段，详情不显示 | 通过 | 代码分支 `is_database`；`03-account-form-service-name.png`（数据库）/ 官网后台截图 |
| TC-177 | 1.0.4 回归不破坏既有主流程 | 既有 15 项 GUI 断言全部通过 | 通过 | `test-evidence/retest-1.0.4/legacy/logs/gui-regression.log` |
| TC-178 | 账号切换环境入口 | 编辑弹窗顶部环境下拉列出该系统 3 个环境，环境必填 | 通过 | `screenshots/19-account-env-selector.png`、`20-account-env-dropdown.png` |
| TC-179 | 切换环境后分组与计数同步 | 生产 1→0、测试 1→2；账号行移动；详情「环境」同步 | 通过 | `screenshots/21-account-env-switched.png`、`regression/B-14-account-env-switched.png` |
| TC-180 | 切换环境持久化 | 库文件哈希变化；重开库账号仍在新环境 | 通过 | `app::tests::account_env_switch_persists_and_regroups`、B-14 哈希断言 |
| TC-181 | 取消编辑不改变环境 | 关闭弹窗不改库、分组不变 | 通过 | 单元测试（对话框取消不调用 `commit_update`）+ 代码审查 |
| TC-182 | 无效/跨系统环境 | 返回校验错误，库与内存保持原状 | 通过 | `model::env_move_tests::move_account_to_unknown_environment_is_rejected`、`move_account_across_systems_is_rejected`、`app::tests::account_env_switch_failure_keeps_vault` |
| TC-183 | 旧库兼容（切换环境后） | 序列化/反序列化往返通过，无新增必填字段 | 通过 | `model::env_move_tests::moved_account_round_trips_through_json` |
