//! Print the last lines of a text entry from the pak.
//!   cargo run -p pvz-asset --example pak_tail -- main.pak DATA/BRIANNETOD16.TXT 30
use pvz_asset::PakInterface;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak_path = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let entry = args.get(2).cloned().expect("entry path");
    let limit: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(30);
    let mut pi = PakInterface::new();
    pi.add_pak_file(&pak_path).expect("pak");
    let bytes = pi.read(&entry).expect("entry");
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(limit);
    for line in &lines[start..] {
        println!("{}", line);
    }
}
