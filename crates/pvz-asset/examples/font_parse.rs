// Parse a real font definition from main.pak and print metrics.
//   cargo run -p pvz-asset --example font_parse -- main.pak DATA/BRIANNETOD16.TXT
use pvz_asset::font::load_font_from_bytes;
use pvz_asset::PakInterface;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak_path = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let entry = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "DATA/BRIANNETOD16.TXT".into());
    let mut pi = PakInterface::new();
    pi.add_pak_file(&pak_path).expect("pak");
    let bytes = pi.read(&entry).expect("entry");
    let font = load_font_from_bytes(&bytes).expect("parse");
    println!(
        "OK: {} layers, default_point_size={}",
        font.layers.len(),
        font.default_point_size
    );
    for l in &font.layers {
        println!(
            "layer {} image={} ascent={} chars={} default_height={}",
            l.name,
            l.image,
            l.ascent,
            l.chars.len(),
            l.default_height
        );
    }
    if let Some(m) = font.layer("Main") {
        let a = m.chars.get(&'A');
        println!("'A' = {:?}", a);
        println!("string_width(\"HELLO\") = {}", font.string_width("HELLO"));
    }
}
