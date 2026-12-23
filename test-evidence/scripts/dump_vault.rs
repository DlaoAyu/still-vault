//! 只读导出：解锁库文件并打印结构（用于核验 GUI 操作后的真实数据状态）。
use stillvault_core::format;
use stillvault_core::secrets::open_password;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("需要库文件路径");
    let master = args.next().expect("需要主密码");
    let bytes = std::fs::read(&path).unwrap();
    let u = format::unlock(&bytes, &master).expect("解锁失败");
    println!("vault={} systems={}", u.vault.name, u.vault.systems.len());
    for s in &u.vault.systems {
        println!("[系统] {} ({})", s.name, s.system_type.label());
        for e in &s.environments {
            println!("  [环境] {} host={}", e.name, e.host);
            for a in &e.accounts {
                let pw = open_password(&u.dek, a.id, &a.password)
                    .map(|p| p.to_string())
                    .unwrap_or_else(|_| "<解密失败>".into());
                println!(
                    "    [账号] user={} pw={} url={} port={:?} strength={}",
                    a.username,
                    pw.as_str(),
                    a.url,
                    a.port,
                    a.strength
                );
            }
        }
    }
}
