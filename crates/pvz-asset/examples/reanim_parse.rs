//! Parse a real .reanim from main.pak and print stats.
//!   cargo run -p pvz-asset --example reanim_parse -- main.pak reanim/SunFlower.reanim
use pvz_asset::reanim::load_reanim_from_bytes;
use pvz_asset::PakInterface;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak_path = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let entry = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "reanim/SunFlower.reanim".into());
    let mut pi = PakInterface::new();
    pi.add_pak_file(&pak_path).expect("pak");
    let bytes = pi.read(&entry).expect("entry");
    let def = load_reanim_from_bytes(&bytes).expect("parse");
    let frames = def.tracks.first().map(|t| t.transforms.len()).unwrap_or(0);
    let named: Vec<&str> = def
        .tracks
        .iter()
        .map(|t| t.name.as_str())
        .take(12)
        .collect();
    println!(
        "OK: {} tracks, {} frames, fps={}",
        def.tracks.len(),
        frames,
        def.fps
    );
    println!("tracks: {}", named.join(", "));
    // every track must have the same frame count as track 0
    // ref: PVZP_ASSERT(aTrack->mTransforms.count == tracks[0].count)
    let mismatch = def
        .tracks
        .iter()
        .filter(|t| t.transforms.len() != frames)
        .count();
    println!("frame-count mismatches: {}", mismatch);
}
