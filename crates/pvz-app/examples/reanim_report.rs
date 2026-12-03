//! Diagnostics: what a reanimation emits and what the store can resolve.
//!
//!   cargo run -q -p pvz-app --example reanim_report -- main.pak reanim/SelectorScreen.reanim anim_open

use std::collections::BTreeMap;
use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_reanim::ReanimLoopType;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let path = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "reanim/SelectorScreen.reanim".into());
    let anim = args.get(3).cloned().unwrap_or_else(|| "anim_open".into());

    let mut store = AssetStore::open(Some(Path::new(&pak)));
    let Some(reanim) = store.reanim_mut_with(&path, &anim, ReanimLoopType::PlayOnceAndHold, 30.0)
    else {
        println!("could not load {path}");
        return;
    };
    for _ in 0..200 {
        reanim.update();
    }
    let mut commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    commands.extend(reanim.draw_commands(1));
    println!(
        "tracks={} commands={}",
        reanim.definition.tracks.len(),
        commands.len()
    );
    let dump = std::env::var_os("REANIM_DUMP").is_some();
    let track_rows = if dump {
        let ft = reanim.frame_time();
        let mut rows = Vec::new();
        for (idx, track) in reanim.definition.tracks.iter().enumerate() {
            let t = reanim.current_transform(idx, &ft);
            let group = reanim.track_instances[idx].render_group;
            rows.push(format!(
                "  [g{group}] {} frame={} alpha={:.2} img={:?} at=({:.1},{:.1})",
                track.name,
                pvz_reanim::float_round_to_int(t.frame),
                t.alpha,
                t.image.as_deref().unwrap_or("-"),
                t.trans_x,
                t.trans_y
            ));
        }
        rows
    } else {
        Vec::new()
    };

    let mut missing: BTreeMap<String, usize> = BTreeMap::new();
    let mut sizes: BTreeMap<String, Option<(u32, u32)>> = BTreeMap::new();
    for cmd in &commands {
        let Some(image) = &cmd.image else {
            *missing.entry("<no image>".into()).or_default() += 1;
            continue;
        };
        match store.sprite_of(image) {
            Some(index) => {
                let size = store.size_of(image);
                sizes.entry(image.clone()).or_insert(size);
                if size.is_none() {
                    *missing.entry(image.clone()).or_default() += 1;
                }
                let _ = index;
            }
            None => {
                *missing.entry(image.clone()).or_default() += 1;
            }
        }
    }
    println!("unresolved/undecoded:");
    for (id, count) in &missing {
        println!("  {id} x{count}");
    }
    println!("decoded sizes:");
    for (id, size) in &sizes {
        println!("  {id} -> {size:?}");
    }
    if dump {
        println!("all tracks:");
        for row in track_rows {
            println!("{row}");
        }
    }
}
