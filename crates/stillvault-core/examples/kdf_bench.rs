//! Argon2id KDF 基准工具（B-02 复核用）。
//!
//! 用法：
//!   cargo run --release -p stillvault-core --example kdf_bench
//!   cargo run --release -p stillvault-core --example kdf_bench -- 65536 5 1 7
//!
//! 参数依次为 m_cost_kib、t_cost、p_cost、采样次数（默认按常见候选组合各跑 5 次）。
//! 输出每次耗时与 min/mean/max，便于按 PRD S-03（0.3–1.5 s）选择参数。

use std::time::Instant;

use stillvault_core::crypto::{derive_kek, random_array, KdfParams};

fn bench(m_kib: u32, t: u32, p: u32, rounds: usize) -> (f64, f64, f64) {
    let salt = random_array::<16>().expect("rng");
    let params = KdfParams::new(m_kib, t, p, salt).expect("params");
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let started = Instant::now();
        let kek = derive_kek("StillVault-Bench-Passphrase", &params).expect("kdf");
        std::hint::black_box(&*kek);
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let min = samples.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = samples.iter().cloned().fold(0.0_f64, f64::max);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    (min, mean, max)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("e2e") {
        // 端到端解锁：建库（默认参数）后计时 format::unlock（KDF + 解密 + 校验）。
        let rounds: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(5);
        let (bytes, _) = stillvault_core::format::create(
            "StillVault-Bench-Passphrase",
            "基准库",
            KdfParams::default_random().expect("kdf"),
            stillvault_core::model::now_unix(),
        )
        .expect("create");
        let mut samples = Vec::new();
        for _ in 0..rounds {
            let started = Instant::now();
            let unlocked = stillvault_core::format::unlock(&bytes, "StillVault-Bench-Passphrase")
                .expect("unlock");
            std::hint::black_box(&unlocked.vault);
            samples.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let min = samples.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = samples.iter().cloned().fold(0.0_f64, f64::max);
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        println!("e2e unlock min={min:.1}ms mean={mean:.1}ms max={max:.1}ms");
        return;
    }
    if args.len() >= 3 {
        let m: u32 = args[0].parse().expect("m_cost_kib");
        let t: u32 = args[1].parse().expect("t_cost");
        let p: u32 = args[2].parse().expect("p_cost");
        let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
        let (min, mean, max) = bench(m, t, p, rounds);
        println!("m={m} KiB t={t} p={p}  min={min:.1}ms mean={mean:.1}ms max={max:.1}ms");
        return;
    }

    println!("Argon2id 基准（单次派生耗时，含盐生成外的全部计算）");
    for (m, t) in [
        (47_104, 3),
        (65_536, 4),
        (65_536, 5),
        (65_536, 6),
        (49_152, 6),
        (65_536, 8),
    ] {
        let (min, mean, max) = bench(m, t, 1, 5);
        println!("m={m} KiB t={t} p=1  min={min:.1}ms mean={mean:.1}ms max={max:.1}ms");
    }
}
