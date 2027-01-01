//! The almanac shows its selected zombie as a live `Zombie` in the C++
//! (`AlmanacDialog::SetupZombie`/`Update`). Off the board its
//! `UpdateZombiePogo` still runs, so the showcase pogo hops in place; the
//! port draws the showcase from a reanimation instance, so the asset store
//! carries the same bounce clock.

use pvz_app::assets::AssetStore;
use pvz_core::curve::animate_curve_f32;
use pvz_core::enums::PvzpCurves;
use pvz_core::gameplay::POGO_BOUNCE_TIME;

fn altitude_at(phase_counter: i32) -> f32 {
    animate_curve_f32(
        POGO_BOUNCE_TIME,
        0,
        phase_counter,
        9.0,
        49.0,
        PvzpCurves::CurveBounceSlowMiddle,
    )
}

#[test]
fn the_almanac_pogo_showcase_hops_on_the_update_pogo_curve() {
    let mut store = AssetStore::empty();
    store.ensure_almanac_pogo_showcase();
    assert_eq!(store.almanac_pogo_altitude(), 9.0);

    // phase_counter 80 -> 79: the altitude leaves the 9 px rest height
    store.update_reanim_instances(false);
    assert!((store.almanac_pogo_altitude() - altitude_at(79)).abs() < 1e-5);

    // 40 ticks later the bounce reaches its 40 px peak (9 + 40 = 49)
    for _ in 0..39 {
        store.update_reanim_instances(false);
    }
    assert!((store.almanac_pogo_altitude() - 49.0).abs() < 1e-4);

    // the counter reaches zero at tick 80 and bounces again from 80
    for _ in 0..40 {
        store.update_reanim_instances(false);
    }
    assert!((store.almanac_pogo_altitude() - 9.0).abs() < 1e-4);

    // the next tick is the first tick of the second bounce
    store.update_reanim_instances(false);
    assert!((store.almanac_pogo_altitude() - altitude_at(79)).abs() < 1e-5);
}

#[test]
fn ensure_does_not_restart_a_running_showcase_bounce() {
    let mut store = AssetStore::empty();
    store.ensure_almanac_pogo_showcase();
    for _ in 0..20 {
        store.update_reanim_instances(false);
    }
    let altitude = store.almanac_pogo_altitude();
    store.ensure_almanac_pogo_showcase();
    assert_eq!(store.almanac_pogo_altitude(), altitude);
}