# 构建与验证报告（V1.0.0）

本文件只记录**实际执行并观察到结果**的测量，未在 Windows 实机验证的项目单独列出。
日期：2026-12-23。

## 1. 构建环境

| 项目 | 值 |
| --- | --- |
| 系统 | Debian GNU/Linux 13 (trixie)，内核 6.18.5，x86-64 |
| CPU / 内存 | Intel Xeon Platinum 8582C，5 vCPU / 10 GB |
| Rust | rustc 1.96.0 (2026-05-25)，Cargo 1.96.0 |
| 目标 | `x86_64-unknown-linux-gnu`、`x86_64-pc-windows-gnu`（mingw-w64） |
| 打包 | NSIS 3（makensis）、zip 3.0 |
| 辅助验证 | Xvfb 1280×800×24、Mesa llvmpipe 软件 GL、Wine 10.0、strace 6.13 |

## 2. 测试结果

```
cargo test --workspace
  stillvault（应用层 bin）    : 0 passed
  stillvault_core（单元测试） : 80 passed, 0 failed
  tests/pipeline.rs（集成）   : 6 passed, 0 failed
  doc-tests                   : 0
  合计 86 passed / 0 failed
```

覆盖范围：

| 模块 | 覆盖点（示例） |
| --- | --- |
| crypto | Argon2id 参数校验与派生、AES-GCM 加解/篡改拒绝、DEK 包裹/解包、verifier、HKDF 子密钥、随机性 |
| format | 容器头解析、magic/版本、截断/多余尾部、校验和、错误口令、改主密码、`.svbak` 识别 |
| store | 原子写入、回读校验、滚动备份 5 份与轮转、损坏文件另存、文件锁互斥、大小上限 |
| secrets | 每账号独立 AEAD、AAD 绑定账号 ID、交叉解封失败、改密后重封 |
| backup | 导出、预览计数、覆盖恢复、合并去重（系统名精确/环境名忽略大小写/用户名忽略大小写） |
| import | UTF-8/UTF-16/GBK/GB18030 解码、RFC4180 引号与多行、列映射、错误行号、三种重复策略、固定目标 |
| search | 仅非密码字段、大小写不敏感、分组、高亮区间、密码不命中 |
| generator | 长度边界、字符类别必现、排除易混字符、强度估计 |
| clipboard | 指纹匹配、到期判定、内容被替换时不误清 |
| throttle | 失败计数、递增等待、上限、持久化 |
| pipeline（集成） | 建库→增删改→保存→重开→校验→导出→导入→搜索→双写锁→2000 条性能预算→篡改拒绝 |

性能预算类集成测试：2000 账号的读取+搜索在测试断言阈值内完成（见 `crates/stillvault-core/tests/pipeline.rs`）。

## 3. 产物体积（实测）

| 产物 | 字节 | 人类可读 |
| --- | --- | --- |
| Linux release 单文件 | 5,375,272 | 5.1 MiB |
| **Windows x64 exe** | **3,858,432** | **3.68 MiB** |
| 便携 ZIP | 2,016,966 | 1.92 MiB |
| **NSIS 安装包** | **1,818,198** | **1.73 MiB** |

对照 PRD 预算（安装包 ≤15 MB、安装后 ≤40 MB）：**达标**。
安装包已用 7-Zip 解析确认内含 `stillvault.exe` 与卸载程序资源。

产物位置：

```
dist/StillVault-1.0.0-x64-portable.zip
dist/StillVault-Setup-1.0.0-x64.exe
target/x86_64-pc-windows-gnu/release/stillvault.exe
```

SHA-256（本次构建）：

```
684edbf5ab65701966cd0d6185b62d4796c8273e6faeaabf469da408676e87bf  stillvault.exe
160c6c29364cb21eb816a46fec75672a95421e8411caed8089c5463e87b568b6  StillVault-1.0.0-x64-portable.zip
a0cc69bf94d2c25877eb29559253a22ca62fe0c51a84e5c2de4de1cef44ddcbd  StillVault-Setup-1.0.0-x64.exe
```

## 4. 启动与内存（实测）

### 4.1 Linux（Xvfb + Mesa llvmpipe 软件渲染）

| 指标 | 实测 |
| --- | --- |
| 冷启动到首帧 | **44–45 ms**（`--smoke` 输出 `first_frame_ms`，多次 41–50 ms） |
| 解锁后空闲 RSS | **162.8 MB**（VmHWM 165.6 MB，13 线程） |
| 其中匿名私有 | ~95.9 MB（字体 + egui 网格 + Mesa 缓冲） |
| 其中文件私有 | ~62.9 MB（Mesa/LLVM 共享库） |

说明：该数值含 **Mesa llvmpipe 软件光栅化** 的 JIT 与帧缓冲开销，**不代表 Windows 上 GPU 加速的私有工作集**；Windows 真机内存未实测（见 §6）。
PRD 空闲内存预算为 ≤80 MB，Linux 软件渲染环境下**未达标**，Windows 环境待验证。

### 4.2 Windows exe（Wine 10 兼容层，非真实 Windows）

| 指标 | 实测 |
| --- | --- |
| 启动到首帧 | 303–394 ms（含 Wine 自身加载开销） |
| 冒烟 | `SMOKE first_frame_ms=303`，退出码 0 |
| 安装包 | NSIS 32 位引导器，本环境缺 WoW64 组件无法在 Wine 中执行安装（打包内容已用 7-Zip 校验） |

## 5. 离线验证（实测）

在 `strace -f -e trace=network` 下完成「建库→解锁→工作区」冒烟：

```
AF_INET / AF_INET6 套接字数量：0
仅有的 2 个 socket() 均为 AF_UNIX，连接 /tmp/.X11-unix/X*（本地显示服务）
```

即运行期没有任何 IP 网络连接。依赖树中不含 HTTP 客户端（无 reqwest/hyper/ureq），
`egui` 传递依赖里的 `webbrowser` 仅在被要求打开外链时才会调用，本应用没有任何外链入口。

## 6. 未在 Windows 实机验证的部分（如实列出）

1. **Windows 10/11 真机运行**：仅在 Wine 10 下冒烟通过；真实 Windows 的 DPI 缩放、字体、GPU 驱动行为未验证。
2. **Windows 剪贴板增强排除**：`CanIncludeInClipboardHistory` / `CanUploadToCloudClipboard` / `ExcludeClipboardContentFromMonitorProcessing` 私有格式已实现并编译通过，未在真实剪贴板历史/云剪贴板中验证。
3. **锁屏/休眠即锁**：`OpenInputDesktop` 轮询实现已编译，未在真实锁屏、休眠、多用户切换下验证（Wine 下该路径不生效）。
4. **`MoveFileExW` 原子替换**：代码在 Windows 下走该分支，但断电/强杀场景未在 NTFS 实机验证。
5. **单实例窗口聚焦**：`FindWindowW`+`SetForegroundWindow` 聚焦逻辑未实机验证（Linux 下验证了实例锁会拒绝第二实例）。
6. **NSIS 安装/卸载全流程**：安装包可生成且内容正确，但未在 Windows 上执行安装、开始菜单、卸载与注册表项验证。
7. **GitHub Actions**：工作流文件已提交，但本环境无法触发 `windows-latest`；未取得真实 CI 运行结果。
8. **代码签名**：未签名，SmartScreen 会提示未知发布者。
9. **高 DPI 100%/125%/150%/200%**：egui 原生缩放，仅在 100% 下截图检查，未逐档验证。

## 7. 手工 GUI 冒烟（已实际操作并截图核对）

在 Xvfb 下用 xdotool 驱动真实二进制，逐项确认：

| 流程 | 结果 |
| --- | --- |
| 初始化向导 4 步 → 建库 | 通过；生成 471 B 库文件，权限 600，目录无明文文件 |
| 主密码 <12 字符 / 两次不一致 | 拦截（按钮禁用 + 字段错误提示） |
| 错误密码解锁 | 提示「已连续错误 N 次，再错 M 次将进入等待」；正确密码解锁成功 |
| 新建系统 / 环境 / 账号 | 通过；列表、分组、徽章、详情正确 |
| 密码生成器 | 生成 20 位含符号密码，强度显示，可回填表单 |
| 复制密码 | 剪贴板得到生成密码；标题栏 20 s 倒计时；22 s 后剪贴板为空 |
| 显示密码 | 明文显示 10 s 后自动复原，眼睛图标切换 |
| 搜索 | 输入 `tester` 命中导入账号，分组与高亮正确；页面提示密码不参与搜索 |
| 手动锁定 Ctrl+L | 立即锁定，显示锁定遮罩与锁定时间 |
| 空闲自动锁定 | 设为 1 分钟后静置 68 s，自动锁定（提示「空闲超时」） |
| 单实例 | 第二个进程输出「静匣已在运行」并退出，首实例不受影响 |
| 库被占用 | 另一进程持有库锁时，解锁页提示「另一个实例已打开此库…暂不加载数据」 |
| 损坏库检测 | 篡改 1 字节后启动显示「完整性校验未通过：文件已损坏或被修改」，提供备份恢复与诊断导出，不覆盖原文件 |
| 备份导出 | 生成 2.1 KB `.svbak`，显示 SHA-256、大小与「打开所在文件夹」 |
| 备份预览/合并恢复 | 预览「2 系统 · 3 环境 · 3 账号」、KDF 参数；执行合并提示「新增 0…跳过 3 个重复账号」 |
| CSV 导入 6 步 | 自动映射、预览「可导入 2 行/错误 0」、固定目标、导入完成「新增 1 系统 2 环境 2 账号」 |
| 关于页 | 版本、构建目标、离线声明、加密实现、数据位置、指纹、License: TBD |

截图证据保存在交付目录 `/workspace/deliverables/screenshots/`（Linux 环境，中文界面）。

## 8. 可复现构建

```bash
# Linux 开发
cargo build --release -p stillvault-app

# Windows x64（需 rustup target add x86_64-pc-windows-gnu + mingw-w64 + nsis）
./scripts/build-windows.sh
```

CI：`.github/workflows/windows.yml`（windows-latest：`cargo test --workspace` → release → 冒烟 → 上传 exe/zip/安装包）。
本仓库未在 GitHub 上实际运行过该工作流。
