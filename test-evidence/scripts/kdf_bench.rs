//! 默认 KDF 解锁耗时测量（对照 PRD §7.1 的 0.3–1.5 s 预算区间）。
use std::time::Instant;

use stillvault_core::crypto::KdfParams;
use stillvault_core::format;

fn main() {
    let rounds: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);
    let (bytes, _) =
        format::create("Kdf-Bench-Master-2026!", "bench", KdfParams::default_random().unwrap(), 0)
            .unwrap();
    let mut times = Vec::new();
    for _ in 0..rounds {
        let t = Instant::now();
        format::unlock(&bytes, "Kdf-Bench-Master-2026!").unwrap();
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let avg = times.iter().sum::<f64>() / times.len() as f64;
    println!(
        "kdf_unlock_ms avg={:.1} min={:.1} max={:.1} samples={:?}",
        avg,
        times.iter().cloned().fold(f64::MAX, f64::min),
        times.iter().cloned().fold(0.0, f64::max),
        times
    );
}
