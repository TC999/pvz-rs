//! The night-fog grid: LeftFogColumn, InitLevel's fog setup, UpdateFog /
//! ClearFogAroundPlant, the blow-back offset curve and the intro's fog roll-in.
//!
//! Every expectation cites the C++ line it pins. The numbers are the C++'s own
//! (Board.cpp is the spec): no invented smoothing, no rounded-off rates.

use pvz_core::board::{Board, MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use pvz_core::curve::animate_curve_f32;
use pvz_core::cutscene::{compute_durations, Cutscene, IntroFacts, TIME_FOG_ROLL_IN};
use pvz_core::enums::{BackgroundType, GameMode, PvzpCurves, SeedType};
use pvz_core::fog::FOG_BLOW_RETURN_TIME;
use pvz_core::gameplay::add_plant;
use pvz_core::level_init::{init_level, InitLevelFacts};

fn fog_board(level: i32) -> Board {
    let mut board = Board::new(BackgroundType::Background4Fog, GameMode::GamemodeAdventure);
    board.base.level = level;
    board
}

fn empty_fog() -> [[i32; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X] {
    [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X]
}

fn facts(mode: GameMode, level: i32, first_time: bool, is_scary_potter: bool) -> InitLevelFacts {
    InitLevelFacts {
        mode,
        level,
        first_time_adventure: first_time,
        adventure_mode: mode == GameMode::GamemodeAdventure,
        is_izombie: false,
        is_scary_potter,
        is_whack_a_zombie: false,
        packet_upgrades: 0,
        seeds_available: 49,
        can_spawn_yetis: false,
        player_id: 0,
    }
}

#[test]
fn left_fog_column_matches_the_cpp_table() {
    // ref: Board::LeftFogColumn (Board.cpp:8693-8703)
    let mut board = fog_board(31);
    assert_eq!(board.left_fog_column(), 6, "adventure 4-1");
    board.base.level = 32;
    assert_eq!(board.left_fog_column(), 5, "adventure 4-2..4-6");
    board.base.level = 36;
    assert_eq!(board.left_fog_column(), 5, "adventure 4-6");
    board.base.level = 37;
    assert_eq!(board.left_fog_column(), 4, "adventure 4-7");
    board.base.level = 40;
    assert_eq!(board.left_fog_column(), 4, "adventure 4-10");

    // every non-adventure mode sits at column 5 ...
    board.game_mode = GameMode::GamemodeSurvivalNormalStage4;
    board.base.level = 1;
    assert_eq!(board.left_fog_column(), 5, "survival fog");
    // ... except Air Raid, which pushes it to 6 before the adventure check.
    board.game_mode = GameMode::GamemodeChallengeAirRaid;
    assert_eq!(board.left_fog_column(), 6, "air raid");
}

#[test]
fn init_level_starts_fog_levels_with_the_fog_pushed_right() {
    // ref: Board::InitLevel (Board.cpp:1519-1523)
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 31, false, false));
    assert!(board.stage_has_fog());
    assert_eq!(board.base.fog_blown_countdown, 200);
    assert_eq!(board.base.fog_offset, 1065.0 - 6.0 * 80.0);

    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 33, false, false));
    assert_eq!(board.left_fog_column(), 5);
    assert_eq!(board.base.fog_offset, 1065.0 - 5.0 * 80.0);

    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 37, false, false));
    assert_eq!(board.left_fog_column(), 4);
    assert_eq!(board.base.fog_offset, 1065.0 - 4.0 * 80.0);

    // non-fog levels keep the Board::new defaults
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 1, true, false));
    assert!(!board.stage_has_fog());
    assert_eq!(board.base.fog_blown_countdown, 0);
    assert_eq!(board.base.fog_offset, 0.0);
}

#[test]
fn init_level_skips_the_fog_setup_when_the_stage_has_no_fog() {
    // ref: StageHasFog (Board.cpp:8680-8683) excludes stormy night (4-10) and
    // Invisighoul even though both pick Background4Fog.
    for (mode, level, scary) in [
        (GameMode::GamemodeAdventure, 40, false), // 4-10 stormy night
        (GameMode::GamemodeAdventure, 35, true),  // 4-5 scary potter runs at night
        (GameMode::GamemodeChallengeInvisighoul, 1, false),
        (GameMode::GamemodeChallengeStormyNight, 1, false),
    ] {
        let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
        init_level(&mut board, &facts(mode, level, false, scary));
        assert!(!board.stage_has_fog(), "{mode:?} level {level}");
        assert_eq!(board.base.fog_blown_countdown, 0, "{mode:?} level {level}");
        assert_eq!(board.base.fog_offset, 0.0, "{mode:?} level {level}");
    }
}

#[test]
fn the_fog_modes_start_their_own_left_edge() {
    // survival fog / air raid are not adventure: the offset uses their own
    // LeftFogColumn (5 and 6).
    for (mode, left) in [
        (GameMode::GamemodeSurvivalNormalStage4, 5),
        (GameMode::GamemodeChallengeRainingSeeds, 5),
        (GameMode::GamemodeChallengeAirRaid, 6),
    ] {
        let mut board = Board::new(BackgroundType::Background1Day, mode);
        init_level(&mut board, &facts(mode, 1, false, false));
        assert!(board.stage_has_fog(), "{mode:?}");
        assert_eq!(board.left_fog_column(), left, "{mode:?}");
        assert_eq!(board.base.fog_blown_countdown, 200, "{mode:?}");
        assert_eq!(board.base.fog_offset, 1065.0 - left as f32 * 80.0, "{mode:?}");
    }
}

#[test]
fn update_fog_fills_from_the_left_fog_column_at_three_per_tick() {
    // ref: Board::UpdateFog (Board.cpp:7292-7300) -- x from aLeft, y 0..=6,
    // the left column capped at 200, the rest at 255.
    let mut board = fog_board(31); // left = 6
    board.base.fog_blown_countdown = 0;
    board.base.grid_cel_fog = [[10; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
    board.base.grid_cel_fog[1][1] = 17; // left of the fog: untouched
    board.base.grid_cel_fog[6][0] = 198; // left column: caps at 200
    board.base.grid_cel_fog[8][2] = 254; // other column: caps at 255

    board.update_fog();

    assert_eq!(board.base.grid_cel_fog[1][1], 17, "left of the fog is never touched");
    assert_eq!(board.base.grid_cel_fog[5][0], 10, "x = left - 1 is untouched");
    assert_eq!(board.base.grid_cel_fog[6][0], 200, "left column caps at 200");
    assert_eq!(board.base.grid_cel_fog[6][1], 13, "every other left cell +3");
    assert_eq!(board.base.grid_cel_fog[7][0], 13, "+3 in the next column");
    assert_eq!(board.base.grid_cel_fog[8][2], 255, "non-left column caps at 255");
    assert_eq!(board.base.grid_cel_fog[8][6], 13, "the extra fog row 6 fills too");
}

#[test]
fn update_fog_speed_follows_the_blow_back_countdown() {
    // ref: 7278-7290 -- countdown 0 -> 3, 0 < countdown < 2000 -> 1, > 0 else -> 20
    let cases = [(0, 3), (1, 1), (1999, 1), (2000, 20), (4000, 20)];
    for (countdown, speed) in cases {
        let mut board = fog_board(31);
        board.base.fog_blown_countdown = countdown;
        board.base.grid_cel_fog = empty_fog();
        board.update_fog();
        assert_eq!(
            board.base.grid_cel_fog[7][0], speed,
            "countdown {countdown} should fade in at {speed}/tick"
        );
    }
}

#[test]
fn update_fog_is_a_no_op_off_the_fog_background() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.grid_cel_fog = [[42; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
    board.update_fog();
    assert_eq!(board.base.grid_cel_fog[0][0], 42);
}

#[test]
fn a_plantern_clears_its_four_cell_diamond() {
    // ref: ClearFogAroundPlant (Board.cpp:7224-7274), size 4 branch
    let mut board = fog_board(37); // left = 4
    board.base.grid_cel_fog = [[255; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
    board.base.fog_blown_countdown = 0; // fade-out speed 6
    board.clear_fog_around_plant(4, 2, 4);

    for x in 0..MAX_GRID_SIZE_X as i32 {
        for y in 0..=MAX_GRID_SIZE_Y as i32 {
            let dx = (x - 4).abs();
            let dy = (y - 2).abs();
            let cleared = x >= 4 && dx <= 3 && dy <= 2 && dx + dy != 5;
            let expected = if cleared { 255 - 6 } else { 255 };
            assert_eq!(
                board.base.grid_cel_fog[x as usize][y as usize],
                expected,
                "cell ({x},{y})"
            );
        }
    }
    // spot-check the C++ corners: distX + distY == 5 and distY == 3 stay foggy
    assert_eq!(board.base.grid_cel_fog[4][5], 255);
    assert_eq!(board.base.grid_cel_fog[7][0], 255);
    assert_eq!(board.base.grid_cel_fog[7][4], 255);
    // the cell left of the fog's left column is never touched
    assert_eq!(board.base.grid_cel_fog[3][2], 255);
}

#[test]
fn a_torchwood_clears_only_its_plus_shape() {
    // ref: 7266-7269 -- distX + distY > theSize is skipped
    let mut board = fog_board(37); // left = 4
    board.base.grid_cel_fog = [[255; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
    board.base.fog_blown_countdown = 0;
    board.clear_fog_around_plant(4, 2, 1);

    assert_eq!(board.base.grid_cel_fog[4][2], 249, "the centre");
    assert_eq!(board.base.grid_cel_fog[4][1], 249, "above");
    assert_eq!(board.base.grid_cel_fog[4][3], 249, "below");
    assert_eq!(board.base.grid_cel_fog[5][2], 249, "right");
    assert_eq!(board.base.grid_cel_fog[3][2], 255, "left of the fog column");
    assert_eq!(board.base.grid_cel_fog[5][1], 255, "diagonal");
}

#[test]
fn the_clear_speed_follows_the_blow_back_countdown() {
    // ref: 7226-7235 -- 0 -> 6, 0 < countdown < 2000 -> 2, >= 2000 -> 40
    for (countdown, speed) in [(0, 6), (1, 2), (1999, 2), (2000, 40), (4000, 40)] {
        let mut board = fog_board(37);
        board.base.grid_cel_fog = [[255; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.fog_blown_countdown = countdown;
        board.clear_fog_around_plant(4, 2, 1);
        assert_eq!(
            board.base.grid_cel_fog[4][2],
            255 - speed,
            "countdown {countdown} should fade out at {speed}/tick"
        );
    }
}

#[test]
fn the_clear_is_shifted_by_the_fog_offset() {
    // ref: 7237-7240 -- aFogOffsetX = (mFogOffset + 50) / 100 shifts the
    // diamond so the cleared spot follows the drifting fog.
    let mut board = fog_board(37);
    board.base.grid_cel_fog = [[255; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
    board.base.fog_blown_countdown = 0;
    board.base.fog_offset = 100.0; // (100 + 50) / 100 == 1
    // The plant at column 6 is cleared as if it stood at column 5.
    board.clear_fog_around_plant(6, 2, 1);

    assert_eq!(board.base.grid_cel_fog[5][2], 249, "the shifted centre");
    assert_eq!(board.base.grid_cel_fog[6][2], 249, "distX = |6 + 1 - 6| = 1");
    assert_eq!(board.base.grid_cel_fog[5][1], 249, "above the shifted centre");
    assert_eq!(board.base.grid_cel_fog[5][3], 249, "below the shifted centre");
    assert_eq!(board.base.grid_cel_fog[4][2], 249, "distX = |4 + 1 - 6| = 1");
    assert_eq!(board.base.grid_cel_fog[7][2], 255, "outside the loop's bounded span");
    assert_eq!(board.base.grid_cel_fog[4][1], 255, "no diagonal in the plus");
}

#[test]
fn update_fog_lets_live_planterns_and_torchwoods_clear_but_not_dead_or_airborne_ones() {
    // ref: 7302-7317 -- live, on-ground plants only
    let mut board = fog_board(37);
    board.base.fog_blown_countdown = 0; // fade-in 3, fade-out 6
    board.base.grid_cel_fog = empty_fog();
    let plantern = add_plant(&mut board, 4, 2, SeedType::SeedPlantern, SeedType::SeedNone)
        .expect("plantern");
    let torchwood = add_plant(&mut board, 7, 4, SeedType::SeedTorchwood, SeedType::SeedNone)
        .expect("torchwood");
    board.update_fog();

    // every covered cell filled by 3 first, then the clears (speed 6) zero them
    assert_eq!(board.base.grid_cel_fog[4][2], 0, "plantern centre cleared");
    assert_eq!(board.base.grid_cel_fog[7][2], 0, "plantern reaches three columns right");
    assert_eq!(
        board.base.grid_cel_fog[4][5], 3,
        "the plantern does not reach three rows down"
    );
    // torchwood clears its plus
    assert_eq!(board.base.grid_cel_fog[7][4], 0, "torchwood centre cleared");
    assert_eq!(board.base.grid_cel_fog[8][4], 0, "torchwood right cleared");
    // far from either plant the fog stays
    assert_eq!(board.base.grid_cel_fog[8][0], 3, "far cell keeps the fade-in");
    assert_eq!(board.base.grid_cel_fog[0][0], 0, "left of the fog column never fills");

    let _ = (plantern, torchwood);
    // a dead plantern and a squished ("not on ground") torchwood clear nothing
    let mut board = fog_board(37);
    board.base.fog_blown_countdown = 0;
    board.base.grid_cel_fog = empty_fog();
    let plantern = add_plant(&mut board, 4, 2, SeedType::SeedPlantern, SeedType::SeedNone)
        .expect("plantern");
    let torchwood = add_plant(&mut board, 7, 4, SeedType::SeedTorchwood, SeedType::SeedNone)
        .expect("torchwood");
    board.plants.get_at_mut(plantern as u32).expect("plantern").dead = true;
    board.plants.get_at_mut(torchwood as u32).expect("torchwood").squished = true;
    board.update_fog();
    assert_eq!(board.base.grid_cel_fog[4][2], 3, "a dead plantern clears nothing");
    assert_eq!(board.base.grid_cel_fog[7][4], 3, "an airborne torchwood clears nothing");
}

fn playing_offset(countdown: i32, max: f32) -> f32 {
    animate_curve_f32(2000, 0, countdown, max, 0.0, PvzpCurves::CurveEaseOut)
}

#[test]
fn the_fog_offset_uses_the_level_intro_curve_during_the_intro() {
    // ref: 5637-5639 -- SCENE_LEVEL_INTRO: PvzpAnimateCurveFloat(200, 0, ...)
    let mut board = fog_board(31); // LeftFogColumn 6 -> max offset 585
    assert_eq!(board.base.fog_blown_countdown, 0, "Board::new starts with no blow-back");
    board.base.fog_blown_countdown = 200;
    board.base.fog_offset = 0.0;
    board.update_fog_offset(true);
    assert_eq!(board.base.fog_offset, 585.0, "countdown 200 is the curve's start");

    board.base.fog_blown_countdown = 100;
    board.update_fog_offset(true);
    let expected = animate_curve_f32(200, 0, 100, 585.0, 0.0, PvzpCurves::CurveEaseOut);
    assert!((board.base.fog_offset - expected).abs() < 1e-3, "got {}", board.base.fog_offset);
    assert!((board.base.fog_offset - 146.25).abs() < 1e-3, "ease-out midpoint");
}

#[test]
fn the_fog_offset_eases_in_while_playing_and_grows_when_blown() {
    // ref: 5641-5648
    let max = 585.0;
    let mut board = fog_board(31);
    board.base.fog_offset = 0.0;

    board.base.fog_blown_countdown = 200; // the InitLevel countdown, first playing tick
    board.update_fog_offset(false);
    assert!(
        (board.base.fog_offset - playing_offset(200, max)).abs() < 1e-4,
        "countdown 200 uses the (2000, 0) curve: got {}",
        board.base.fog_offset
    );
    assert!((board.base.fog_offset - 5.85).abs() < 1e-3);

    board.base.fog_blown_countdown = 1000;
    board.update_fog_offset(false);
    assert!((board.base.fog_offset - 146.25).abs() < 1e-3, "midpoint of the (2000,0) curve");

    // >= 2000 (the blower): the linear grow from the current offset
    board.base.fog_offset = 100.0;
    board.base.fog_blown_countdown = 4000;
    board.update_fog_offset(false);
    let expected = animate_curve_f32(-5, 585, (100.0f32 * 1.1) as i32, 0.0, max, PvzpCurves::CurveLinear);
    assert!((board.base.fog_offset - expected).abs() < 1e-3, "got {}", board.base.fog_offset);
    assert!(board.base.fog_offset > 100.0, "the fog is blown to the right");

    // already at the max: the grow branch leaves it alone
    board.base.fog_offset = max;
    board.update_fog_offset(false);
    assert_eq!(board.base.fog_offset, max);

    // countdown 0: the offset no longer moves
    board.base.fog_offset = 123.0;
    board.base.fog_blown_countdown = 0;
    board.update_fog_offset(false);
    assert_eq!(board.base.fog_offset, 123.0);
}

#[test]
fn the_fog_offset_only_runs_on_fog_stages() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.fog_blown_countdown = 200;
    board.base.fog_offset = 7.0;
    board.update_fog_offset(true);
    board.update_fog_offset(false);
    assert_eq!(board.base.fog_offset, 7.0);
}

#[test]
fn update_ticks_the_fog_in_the_cpp_order() {
    // ref: Board::Update 5785-5786 (UpdateGame -> UpdateFog) and UpdateGame
    // 5634-5649 / 5671-5674: the offset reads the countdown BEFORE the tick's
    // decrement, and UpdateFog runs with the decremented value.
    let mut board = fog_board(31);
    board.base.fog_blown_countdown = 200;
    board.base.fog_offset = 585.0;
    board.base.grid_cel_fog = empty_fog();

    board.update(true);

    assert_eq!(board.base.fog_blown_countdown, 199, "the counter ticked down");
    let expected = playing_offset(200, 585.0);
    assert!(
        (board.base.fog_offset - expected).abs() < 1e-3,
        "the offset used the pre-decrement countdown: {} vs {expected}",
        board.base.fog_offset
    );
    assert_eq!(
        board.base.grid_cel_fog[7][0], 1,
        "UpdateFog ran this tick at the 0 < 2000 speed (1)"
    );
}

#[test]
fn the_intro_roll_in_clamps_the_countdown_to_200_and_ticks_it() {
    // ref: CutScene::AnimateBoard (CutScene.cpp:1267-1279)
    assert_eq!(FOG_BLOW_RETURN_TIME, 2000, "ref: Board.cpp:67");

    let mut board = fog_board(31);
    board.base.fog_blown_countdown = 4000;
    board.roll_in_fog_for_intro();
    assert_eq!(board.base.fog_blown_countdown, 199, "4000 is clamped to 200, then -1");

    board.base.fog_blown_countdown = 200;
    board.roll_in_fog_for_intro();
    assert_eq!(board.base.fog_blown_countdown, 199);

    board.base.fog_blown_countdown = 1;
    board.roll_in_fog_for_intro();
    assert_eq!(board.base.fog_blown_countdown, 0);

    board.base.fog_blown_countdown = 0;
    board.roll_in_fog_for_intro();
    assert_eq!(board.base.fog_blown_countdown, 0, "countdown 0 is left alone");
}

#[test]
fn animate_board_reports_the_fog_roll_in_point() {
    // ref: CutScene::AnimateBoard 1267-1279 -- roll-in starts strictly after
    // TimeFogRollIn + sod + grave + Dave
    let board = fog_board(31);
    let durations = compute_durations(&IntroFacts {
        board: &board,
        finished_adventure: true,
        level: 31,
        survival_stage: 0,
        is_restart: false,
        packet_upgrade_ready: false,
        second_packet_upgrade_ready: false,
        tree_food_owned: false,
    });
    assert!(durations.fog_time > 0, "a fog level has the fog roll-in phase");
    let roll_at = TIME_FOG_ROLL_IN + durations.sod_time + durations.grave_stone_time + durations.crazy_dave_time;

    let mut scene = Cutscene::new(durations);
    scene.cutscene_time = roll_at;
    assert!(!scene.animate_board(false, 87, 800, false, 0).fog_roll_in);
    scene.cutscene_time = roll_at + 1;
    assert!(scene.animate_board(false, 87, 800, false, 0).fog_roll_in);
}

#[test]
fn planting_a_plantern_spawns_its_lantern_shine_above_the_fog() {
    // ref: Plant.cpp:412-425 -- PlanternInitialize: mStateCountdown = 50;
    // AddAttachedParticle(mX + 40, mY + 40, RENDER_LAYER_FOG + 1,
    // PARTICLE_LANTERN_SHINE); PlaySample(SOUND_PLANTERN).
    use pvz_core::enums::{ParticleEffect, RenderLayer};

    let mut board = fog_board(31);
    let index = add_plant(&mut board, 4, 2, SeedType::SeedPlantern, SeedType::SeedNone)
        .expect("a plantern plants");
    let plant = board.plants.get_at(index as u32).expect("plantern");
    let (x, y) = (plant.x as f32, plant.y as f32);
    assert_eq!(plant.state_countdown, 50, "ref: 414 -- mStateCountdown = 50");
    let attachment = plant
        .particle_attachment
        .expect("the plantern keeps its particle handle");

    let shine: Vec<_> = board
        .pending_particles
        .iter()
        .filter(|request| request.effect == ParticleEffect::ParticleLanternShine)
        .collect();
    assert_eq!(shine.len(), 1, "one lantern shine per plantern");
    assert_eq!(shine[0].x, x + 40.0, "ref: 418 -- mX + 40");
    assert_eq!(shine[0].y, y + 40.0, "ref: 418 -- mY + 40");
    assert_eq!(
        shine[0].render_order,
        RenderLayer::RenderLayerFog as i32 + 1,
        "ref: 418 -- the shine rides just above the fog veil"
    );
    assert_eq!(
        shine[0].attachment,
        Some(attachment),
        "the plant owns the system so RemoveEffects can kill it"
    );
    assert_eq!(
        attachment,
        Board::plant_attachment_id(index),
        "the handle is derived from the plant slot"
    );
    assert!(
        board.pending_sounds.contains(&"SOUND_PLANTERN"),
        "ref: 420-423 -- PlaySample(SOUND_PLANTERN)"
    );
}

#[test]
fn the_lantern_shine_dies_with_the_plantern() {
    // ref: Plant::RemoveEffects (Plant.cpp:2308-2318) from Die (4943) and
    // Squish (2347): mApp->RemoveParticle(mParticleID).
    use pvz_core::enums::ParticleEffect;

    for squish in [false, true] {
        let mut board = fog_board(31);
        let index = add_plant(&mut board, 4, 2, SeedType::SeedPlantern, SeedType::SeedNone)
            .expect("a plantern plants");
        let attachment = board
            .plants
            .get_at(index as u32)
            .expect("plantern")
            .particle_attachment
            .expect("the plantern keeps its particle handle");
        board.pending_particles.clear();
        board.pending_particle_detaches.clear();

        let mut plant = board.plants.get_at(index as u32).expect("plantern").clone();
        if squish {
            plant.squish(&mut board);
        } else {
            plant.die(&mut board);
        }
        assert_eq!(
            plant.particle_attachment, None,
            "squish={squish}: RemoveEffects drops the handle"
        );
        assert!(
            board.pending_particle_detaches.iter().any(|detach| {
                detach.attachment == attachment
                    && detach.effect == ParticleEffect::ParticleLanternShine
            }),
            "squish={squish}: the shine is queued to die with the plant"
        );
    }
}

#[test]
fn the_zen_garden_plantern_has_no_lantern_shine() {
    // ref: Plant.cpp:416-423 -- the zen garden skips AddAttachedParticle and
    // IsInPlay() is false there, so no particle and no sample.
    use pvz_core::enums::ParticleEffect;

    let mut board = Board::new(
        BackgroundType::Background4Fog,
        GameMode::GamemodeChallengeZenGarden,
    );
    let index = add_plant(&mut board, 4, 2, SeedType::SeedPlantern, SeedType::SeedNone)
        .expect("a plantern plants");
    let plant = board.plants.get_at(index as u32).expect("plantern");
    assert_eq!(plant.particle_attachment, None, "no shine in the zen garden");
    assert!(
        !board
            .pending_particles
            .iter()
            .any(|request| request.effect == ParticleEffect::ParticleLanternShine),
        "no lantern-shine request in the zen garden"
    );
    assert!(
        !board.pending_sounds.contains(&"SOUND_PLANTERN"),
        "no plant sample in the zen garden"
    );
}
