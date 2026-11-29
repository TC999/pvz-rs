//! List pak entries matching a prefix.
//!   cargo run -p pvz-asset --example pak_list -- main.pak REANIM/SUNFLOWER 20
use pvz_asset::PakInterface;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak_path = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let prefix = args.get(2).cloned().unwrap_or_default();
    let limit: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut pi = PakInterface::new();
    pi.add_pak_file(&pak_path).expect("pak");
    let upper = prefix.to_ascii_uppercase();
    let mut n = 0;
    for (k, r) in pi.records() {
        if k.starts_with(&upper) {
            println!("{} ({} bytes)", k, r.size);
            n += 1;
            if n >= limit {
                break;
            }
        }
    }
    println!("-- {n} shown");
}
