# ADR 0002：Argon2id 默认参数调整（响应测试 B-02）

- 状态：已接受（Accepted）
- 日期：2026-12-23
- 取代：ADR 0001 中「默认 m=47104 KiB / t=3 / p=1」与「解锁 250–600 ms」两项具体数值
- 关联：`docs/04-test-report.md` B-02 / S-03

## 1. 背景

ADR 0001 选定的默认参数为 Argon2id `m=47104 KiB, t=3, p=1`，预估解锁 0.25–0.6 s。
独立测试在 release 构建上实测 **77.3 ms**（75–83 ms），低于 PRD S-03 的 **0.3 s 下限**，
安全验收不通过。参数与随机盐本身合规，问题只在工作因子偏低。

## 2. 决策

默认参数改为 **Argon2id `m=65536 KiB（64 MiB）, t=12, p=1`，盐 16 B 随机**。

- 将 `MAX_T_COST` 由 10 放宽到 16，使默认值在格式校验范围内；`m` 仍不超过 PRD 的 64 MiB 上限。
- `MIN/MAX` 内存范围不变（8 MiB–1 GiB），不改变容器格式，不改变已有库的兼容性。
- 旧库继续用自身存储的参数解锁（速度不变）；「修改主密码」会用新默认参数重写头部，可作为升级路径。

## 3. 测量方法与结果

工具：`cargo run --release -p stillvault-core --example kdf_bench`

```
# 端到端解锁（建库 → format::unlock，含 KDF + 解密 + 结构校验），7 次采样
cargo run --release -p stillvault-core --example kdf_bench -- e2e 7
e2e unlock min=582.3ms mean=604.2ms max=690.4ms

# 单次派生，5 次采样
cargo run --release -p stillvault-core --example kdf_bench -- 65536 12 1 5
m=65536 KiB t=12 p=1  min=584.0ms mean=602.2ms max=635.6ms
```

测量环境：Debian 13，5 vCPU Intel Xeon Platinum 8582C，10 GB 内存，release 构建。
同一台机器上旧参数 `47104/3` 实测 mean 118 ms（测试报告在同级环境测得 77 ms，约快 1.5 倍）；
按该比例估算新参数在测试环境约 **0.39–0.45 s**，仍高于 0.3 s 下限。

### 候选参数对比（同机，mean）

| m (KiB) | t | 单次派生 mean | 评价 |
| --- | --- | --- | --- |
| 47104 | 3 | 118 ms | 原参数，低于下限 |
| 65536 | 8 | 393 ms | 余量偏小 |
| 65536 | 10 | 500 ms | 可用，快速机器可能贴近下限 |
| **65536** | **12** | **602 ms** | **采用，余量与上限兼顾** |
| 65536 | 16 | ~800 ms（线性估算） | 慢机可能超过 1.5 s |

## 4. 后果

- 新库与改密后的库解锁约 0.6 s（本机），符合 0.3–1.5 s；KDF 峰值内存 64 MiB，符合上限。
- 低配机器可能接近 1.5 s 上限，V1 不做自适应（已记入 README 已知限制）。
- 既有 1.0.0 库不会自动变慢，也不会自动升级；需要时通过「修改主密码」重写参数。
- 容器格式与版本号不变，无需迁移脚本。

## 5. 验证

- `crates/stillvault-core/src/crypto.rs::tests::default_kdf_params_meet_security_budget`
  断言默认值、64 MiB 内存上限与最低工作因子。
- 基准命令与结果复现：`examples/kdf_bench.rs`。
