//! Diagnostic dump of a parsed MO3 module.
//! Usage: cargo run -p pvz-mo3 --example dump -- <file.mo3>

use pvz_mo3::parse_module;

fn main() {
    let path = std::env::args().nth(1).expect("usage: dump <file.mo3>");
    let bytes = std::fs::read(&path).expect("read file");
    match parse_module(&bytes) {
        Ok(m) => {
            println!(
                "song={:?} type={:?} channels={} orders={} speed={} tempo={}",
                m.song_name,
                m.mod_type,
                m.num_channels,
                m.orders.len(),
                m.default_speed,
                m.default_tempo
            );
            println!(
                "patterns={} instruments={} samples={}",
                m.patterns.len(),
                m.instruments.len(),
                m.samples.len()
            );
            for (i, s) in m.samples.iter().enumerate() {
                if i == 0 {
                    continue;
                }
                println!(
                    "  smp[{i}] name={:?} len={} comp=0x{:04x} chans={} 16bit={} decoded={}",
                    s.name,
                    s.length,
                    s.compression(),
                    s.num_channels(),
                    s.is_16bit(),
                    s.data.is_some()
                );
            }
        }
        Err(e) => {
            println!("parse error: {e:?}");
            std::process::exit(1);
        }
    }
}
