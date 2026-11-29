//! End-to-end tests against the user's real main.pak (skipped when absent).

use pvz_asset::PakInterface;
use pvz_reanim::{ReanimLoopType, Reanimation};

fn load_reanim(entry: &str) -> Option<Reanimation> {
    // locate main.pak: cwd (workspace root when run via cargo test --workspace)
    // or the crate dir's parent (cargo test -p runs from the crate dir)
    let candidates = ["main.pak", "../../main.pak", "../../../main.pak"];
    let pak = candidates
        .iter()
        .map(std::path::Path::new)
        .find(|p| p.is_file())?;
    let mut pi = PakInterface::new();
    pi.add_pak_file(pak).ok()?;
    let bytes = pi.read(entry)?;
    let def = pvz_asset::reanim::load_reanim_from_bytes(&bytes).ok()?;
    Some(Reanimation::new(def))
}

#[test]
fn sunflower_parse_and_play() {
    let Some(mut r) = load_reanim("reanim/SunFlower.reanim") else {
        return; // no main.pak next to the crate
    };
    assert_eq!(r.definition.tracks.len(), 29);
    // default anim rate = fps = 12
    assert!((r.anim_rate - 12.0).abs() < 1e-6);

    // play the idle layer
    r.play_reanim("anim_idle", ReanimLoopType::Loop, 0, 12.0);
    assert!(!r.dead);

    // advance half a second (50 updates at 10 ms)
    for _ in 0..50 {
        r.update();
    }
    assert!(r.anim_time > 0.0 && r.anim_time < 1.0);

    // at every point the head track must emit commands while visible
    let cmds = r.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    assert!(
        !cmds.is_empty(),
        "a looping sunflower frame must draw something"
    );
    for c in &cmds {
        assert!(c.alpha > 0.0);
        assert!(c.image.is_some() || !c.track_name.is_empty());
    }
}

#[test]
fn zombie_504_frames_consistent() {
    let Some(r) = load_reanim("reanim/Zombie.reanim") else {
        return;
    };
    // the C++ asserts every track has the same transform count
    let n = r.definition.tracks[0].transforms.len();
    assert_eq!(n, 504);
    for t in &r.definition.tracks {
        assert_eq!(t.transforms.len(), n, "track {}", t.name);
    }
}

#[test]
fn determinism_same_input_same_commands() {
    // contract: same input -> same command stream (M3 replay prerequisite)
    let a = load_reanim("reanim/SunFlower.reanim");
    let b = load_reanim("reanim/SunFlower.reanim");
    let (Some(mut a), Some(mut b)) = (a, b) else {
        return;
    };
    a.play_reanim("anim_idle", ReanimLoopType::Loop, 0, 12.0);
    b.play_reanim("anim_idle", ReanimLoopType::Loop, 0, 12.0);
    for _ in 0..33 {
        a.update();
        b.update();
    }
    let ca = a.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    let cb = b.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    assert_eq!(ca, cb);
}
