
use std::path::Path;
use pvz_app::assets::AssetStore;
use pvz_reanim::ReanimLoopType;
fn main() {
    let mut store = AssetStore::open(Some(Path::new("main.pak")));
    let Some(reanim) = store.reanim_mut_with("reanim/SelectorScreen.reanim", "anim_sign", ReanimLoopType::PlayOnceAndHold, 30.0) else { println!("no reanim"); return; };
    println!("frame_start={} frame_count={} rate={}", reanim.frame_start, reanim.frame_count, reanim.anim_rate);
    for _ in 0..400 { reanim.update(); }
    let ft = reanim.frame_time();
    println!("ft: before={} after={}", ft.frame_before, ft.frame_after);
    for name in ["woodsign1", "woodsign2", "woodsign3", "SelectorScreen_BG_Right"] {
        if let Some(idx) = reanim.find_track_index(name) {
            let t = reanim.current_transform(idx, &ft);
            println!("{name}: at=({:.1},{:.1}) img={:?}", t.trans_x, t.trans_y, t.image);
        }
    }
    // image sizes
    for id in ["IMAGE_REANIM_SELECTORSCREEN_WOODSIGN2_PRESS", "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN3_PRESS", "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN2", "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN3"] {
        store.ensure_resolved(id);
        println!("{id} size={:?}", store.size_of(id));
    }
}
