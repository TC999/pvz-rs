//! Report a reanimation layer's frame span and how many 100 Hz ticks one
//! pass lasts at a given playback rate.
//!   cargo run -q -p pvz-app --example layer_report -- main.pak reanim/ScaredyShroom.reanim anim_scared:10 anim_grow:10
use pvz_asset::reanim::load_reanim_from_bytes;
use pvz_asset::PakInterface;
use pvz_reanim::Reanimation;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let path = args.get(2).cloned().unwrap_or_default();
    let mut pi = PakInterface::new();
    pi.add_pak_file(&pak).expect("pak");
    let bytes = pi.read(&path).expect("entry");
    let def = load_reanim_from_bytes(&bytes).expect("parse");
    let fps = def.fps;
    let track_names: Vec<String> = def.tracks.iter().map(|t| t.name.clone()).collect();
    println!("{}: def fps={} frames={}", path, fps, def.tracks.first().map(|t| t.transforms.len()).unwrap_or(0));
    if args.len() <= 3 {
        for name in &track_names {
            println!("  {}", name);
        }
        return;
    }
    let reanim = Reanimation::new(def);
    for spec in &args[3..] {
        let mut parts = spec.split(':');
        let layer = parts.next().unwrap();
        let rate: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(fps);
        let (start, count) = reanim.frames_for_layer(layer);
        // Reanimation::Update advances mAnimTime by 0.01 * rate / frameCount
        // per tick; one pass over the layer's `count` frames therefore takes
        // count * 100 / rate ticks (rounded up to the tick the loop count flips).
        let ticks = if count > 0 && rate > 0.0 {
            (count as f32 * 100.0 / rate).ceil() as i32
        } else {
            -1
        };
        println!("  layer {layer} rate={rate}: start={start} count={count} ticks={ticks} exists={}", track_names.iter().any(|n| *n == layer));
    }
}