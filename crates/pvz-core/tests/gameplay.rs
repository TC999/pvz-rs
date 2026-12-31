//! The adventure loop: sun, waves, planting and eating.
//!
//! These drive the real board through the gameplay functions the app calls
//! each tick, so a regression in the spawn order or the planting rules shows
//! up here first.

use pvz_core::board::Board;
use pvz_core::enums::{
    AdviceType, BackgroundType, CoinType, GameMode, MessageStyle, ParticleEffect, PlantingReason,
    SeedType, ZombieType,
};
use pvz_core::gameplay::{
    add_plant, board_mouse_down, update_sun_spawning, update_zombie_spawning, zombie_eating,
    ClickOutcome, GameEvent, TutorialEffect,
};
use pvz_core::level_init::{init_level, init_zombie_waves, InitLevelFacts, WaveFacts};

fn lawn(level: i32) -> Board {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: false,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    board
}

fn wave_facts(level: i32) -> WaveFacts {
    WaveFacts {
        mode: GameMode::GamemodeAdventure,
        level,
        first_time_adventure: true,
        finished_adventure: false,
        is_mini_boss: matches!(level, 10 | 20 | 30),
        is_whack_a_zombie: level == 15,
        is_bungee_blitz: level == 45,
        is_little_trouble: level == 25,
        is_wallnut_bowling: level == 5,
        is_stormy_night: level == 40,
        is_shovel: false,
        can_spawn_yetis: false,
        saw_yeti: false,
        survival_stage: 0,
    }
}

// =====================================================================
// Sun
// =====================================================================

#[test]
fn the_sky_drops_a_sun_when_the_timer_runs_out() {
    // ref: UpdateSunSpawning (5204-5211)
    let mut board = lawn(6);
    board.base.sun_countdown = 1;
    let coins_before = board.coins.size();
    assert!(update_sun_spawning(&mut board, true));
    assert_eq!(board.coins.size(), coins_before + 1);
    assert_eq!(board.base.num_suns_fallen, 1);
    // ref: 5209 -- the next delay is 425 + fallen*10 .. 950 + 275
    assert!(board.base.sun_countdown > 425);
    assert!(board.base.sun_countdown <= 950 + 275);
}

#[test]
fn the_sun_lands_as_a_real_coin() {
    let mut board = lawn(6);
    board.base.sun_countdown = 1;
    update_sun_spawning(&mut board, true);
    let coin = board
        .coins
        .iter()
        .map(|(_, c)| c)
        .next()
        .expect("a sun coin");
    assert_eq!(coin.coin_type, CoinType::CoinSun);
    // ref: Coin.cpp:315-319 -- a sky coin falls from y=60 to 300..550
    assert_eq!(coin.pos_y, 60.0);
    assert!(coin.ground_y >= 300);
    assert!(coin.ground_y < 550);
    assert!(coin.vel_y > 0.0);
}

#[test]
fn a_night_level_never_drops_sky_sun() {
    // ref: 5179 -- StageIsNight is the first early-out
    let mut board = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeAdventure,
    );
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level: 12,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: false,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    board.base.sun_countdown = 1;
    assert!(!update_sun_spawning(&mut board, true));
    assert_eq!(board.coins.size(), 0);
}

#[test]
fn a_paused_board_does_not_spend_its_sun_timer() {
    let mut board = lawn(6);
    board.base.sun_countdown = 100;
    assert!(!update_sun_spawning(&mut board, false));
    assert_eq!(board.base.sun_countdown, 100);
}

// =====================================================================
// Waves
// =====================================================================

#[test]
fn the_first_wave_spawns_when_the_countdown_hits_zero() {
    // ref: UpdateZombieSpawning (5350-5352)
    let mut board = lawn(3);
    board.base.zombie_countdown = 1;
    let mut events = Vec::new();
    update_zombie_spawning(&mut board, &mut events);
    assert_eq!(board.base.current_wave, 1);
    assert_eq!(board.base.total_spawned_waves, 1);
    assert!(board.zombies.size() > 0, "the wave put zombies on the lawn");
}

#[test]
fn the_first_wave_announces_itself() {
    // ref: NextWaveComing (5225-5228) -- SOUND_AWOOGA on wave 0
    let mut board = lawn(3);
    // ref: 5325 decrements first, 5339 then compares against 5
    board.base.zombie_countdown = 6;
    let mut events = Vec::new();
    update_zombie_spawning(&mut board, &mut events);
    assert!(events.contains(&GameEvent::WaveStart));
}

#[test]
fn spawned_zombies_start_off_the_right_edge() {
    // ref: Zombie.cpp:161 -- mPosX = 780 + Rand(40)
    let mut board = lawn(3);
    board.base.zombie_countdown = 1;
    update_zombie_spawning(&mut board, &mut Vec::new());
    for (_, zombie) in board.zombies.iter() {
        assert!(zombie.pos_x >= 780.0, "x = {}", zombie.pos_x);
        assert!(zombie.pos_x <= 820.0, "x = {}", zombie.pos_x);
        assert!(zombie.body_health > 0);
        assert_eq!(zombie.from_wave, 0);
    }
}

#[test]
fn a_plain_zombie_has_270_health_and_a_random_walk_speed() {
    // ref: Zombie.cpp:238 + 1215
    let mut board = lawn(3);
    board.base.zombie_countdown = 1;
    update_zombie_spawning(&mut board, &mut Vec::new());
    let zombie = board.zombies.iter().next().unwrap().1;
    assert_eq!(zombie.zombie_type, ZombieType::ZombieNormal);
    assert_eq!(zombie.body_health, 270);
    assert!(
        zombie.vel_x >= 0.23 && zombie.vel_x < 0.37,
        "{}",
        zombie.vel_x
    );
}

#[test]
fn a_conehead_carries_a_cone() {
    // ref: Zombie.cpp:258-264
    let mut board = lawn(3);
    let index =
        pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieTrafficCone, 2, 0)
            .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(
        zombie.helm_type,
        pvz_core::enums::HelmType::HelmtypeTrafficCone
    );
    assert_eq!(zombie.helm_health, 370);
    assert_eq!(zombie.helm_max_health, 370);
    assert_eq!(zombie.body_health, 270);
}

#[test]
fn a_buckethead_carries_a_pail() {
    // ref: Zombie.cpp:266-272
    let mut board = lawn(8);
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombiePail, 1, 0)
        .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.helm_health, 1100);
    assert_eq!(zombie.body_health, 270);
}

#[test]
fn a_football_zombie_has_a_helmet_and_a_faster_walk() {
    // ref: Zombie.cpp:341-348 + PickRandomSpeed 1200-1203
    let mut board = lawn(16);
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieFootball, 0, 0)
        .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.helm_health, 1400);
    assert!(
        zombie.vel_x >= 0.66 && zombie.vel_x < 0.68,
        "{}",
        zombie.vel_x
    );
}

#[test]
fn a_screen_door_zombie_carries_a_door() {
    // ref: Zombie.cpp:274-279
    let mut board = lawn(13);
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieDoor, 3, 0)
        .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.shield_health, 1100);
}

#[test]
fn a_gargantuar_is_big_and_tough() {
    // ref: Zombie.cpp:413-455
    let mut board = lawn(23);
    let index =
        pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieGargantuar, 2, 0)
            .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.body_health, 3000);
    assert_eq!(zombie.width, 180);
    assert_eq!(zombie.height, 180);
}

#[test]
fn the_red_eyed_gargantuar_has_double_health() {
    // ref: Zombie.cpp:449-453
    let mut board = lawn(48);
    let index =
        pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieRedeyeGargantuar, 2, 0)
            .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.body_health, 6000);
}

#[test]
fn little_trouble_quarters_every_health_pool() {
    // ref: Zombie.cpp:871-878
    let mut board = Board::new(
        BackgroundType::Background3Pool,
        GameMode::GamemodeChallengeLittleTrouble,
    );
    board.base.level = 0;
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombiePail, 1, 0)
        .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.helm_health, 1100 / 4);
    assert_eq!(zombie.body_health, 270 / 4);
    assert_eq!(zombie.scale_zombie, 0.5);
}

#[test]
fn adventure_3_5_shrinks_zombies_but_other_levels_do_not() {
    // ref: LawnApp.cpp:2103-2106 -- adventure level 25 (3-5) is Little
    // Trouble; Zombie.cpp:871-878 shrinks its zombies to 0.5 and quarters
    // every health pool. Neighbouring levels stay at full scale.
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    board.base.level = 25;
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 1, 0)
        .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.scale_zombie, 0.5);
    assert_eq!(zombie.body_health, 270 / 4);
    assert_eq!(zombie.body_max_health, 270 / 4);

    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    board.base.level = 24;
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 1, 0)
        .expect("a slot");
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(zombie.scale_zombie, 1.0);
    assert_eq!(zombie.body_health, 270);
}

#[test]
fn the_dancer_pair_spawns_at_eight_tenths_scale() {
    // ref: Zombie.cpp:648-666 -- mScaleZombie = 0.8 for both dancer types
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 1;
    for zombie_type in [ZombieType::ZombieDancer, ZombieType::ZombieBackupDancer] {
        let index = pvz_core::gameplay::add_zombie_in_row(&mut board, zombie_type, 1, 0)
            .expect("a slot");
        let zombie = board.zombies.get_at(index as u32).unwrap();
        assert_eq!(zombie.scale_zombie, 0.8);
    }
}

#[test]
fn little_trouble_dropped_parts_and_seaweed_use_the_zombie_scale() {
    // ref: Zombie::OverrideParticleScale (Zombie.cpp:3342-3348) and the
    // RiseFromGrave pool branch (8212/8230/8237): the dropped head/arm
    // particles and all three seaweed systems draw at mScaleZombie.
    use pvz_core::enums::ParticleEffect;
    use pvz_core::zombie::{HeadDropKind, MoweredFlavour, ZombieDamageEvent};
    let events = [
        ZombieDamageEvent::DroppedHead(HeadDropKind::Normal),
        ZombieDamageEvent::DroppedArm(MoweredFlavour::Ordinary),
    ];
    for (level, expected_scale) in [(25, 0.5), (24, 1.0)] {
        let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
        board.base.level = level;
        // row 2 is a pool lane on the level-3 backdrop
        let index =
            pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 2, 0)
                .expect("a slot");
        let zombie = board.zombies.get_at(index as u32).expect("zombie").clone();
        let parts = pvz_core::board_update::zombie_drop_particles(&zombie, &events);
        assert_eq!(parts.len(), 2, "head + arm");
        assert_eq!(parts[0].0, ParticleEffect::ParticleZombieHead);
        assert_eq!(parts[1].0, ParticleEffect::ParticleZombieArm);
        assert!(
            parts.iter().all(|part| part.4 == expected_scale),
            "level {level}: dropped parts draw at the zombie scale"
        );

        board.pending_particles.clear();
        pvz_core::gameplay::rise_zombie_from_grave(&mut board, index, 1, 2);
        let seaweed: Vec<_> = board
            .pending_particles
            .iter()
            .filter(|request| request.effect == ParticleEffect::ParticleZombieSeaweed)
            .collect();
        assert_eq!(seaweed.len(), 3, "three seaweed systems");
        assert!(
            seaweed
                .iter()
                .all(|request| request.scale_override == expected_scale),
            "level {level}: seaweed draws at the zombie scale"
        );
    }
}

// =====================================================================
// Planting
// =====================================================================

#[test]
fn a_peashooter_goes_onto_the_grass() {
    let mut board = lawn(6);
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedPeashooter),
        PlantingReason::PlantingOk
    );
    let index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .expect("a plant slot");
    let plant = board.plants.get_at(index as u32).unwrap();
    assert_eq!(plant.seed_type, SeedType::SeedPeashooter);
    assert_eq!(plant.plant_col, 2);
    assert_eq!(plant.row, 2);
    assert_eq!(plant.plant_health, 300);
    // ref: GridToPixelX (8846) -- 2 * 80 + 40
    assert_eq!(plant.x, 200);
    // ref: GridToPixelY (8879) -- 2 * 100 + 80
    assert_eq!(plant.y, 280);
}

#[test]
fn two_plants_cannot_share_a_square() {
    // ref: CanPlantAt (2861-2883)
    let mut board = lawn(6);
    add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedSunflower),
        PlantingReason::PlantingNotHere
    );
}

#[test]
fn an_upgrade_replaces_its_base_plant() {
    // ref: 2863-2866
    let mut board = lawn(6);
    add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedSunflower,
        SeedType::SeedNone,
    );
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedTwinsunflower),
        PlantingReason::PlantingOk
    );
}

#[test]
fn an_upgrade_without_its_base_is_refused() {
    // ref: 2886-2889
    let board = lawn(6);
    assert_eq!(
        board.can_plant_at(3, 3, SeedType::SeedTwinsunflower),
        PlantingReason::PlantingNeedsUpgrade
    );
}

#[test]
fn the_dirt_rows_of_level_one_refuse_a_plant() {
    // ref: 2768-2771
    let board = lawn(1);
    assert_eq!(
        board.can_plant_at(2, 0, SeedType::SeedPeashooter),
        PlantingReason::PlantingNotHere
    );
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedPeashooter),
        PlantingReason::PlantingOk
    );
}

#[test]
fn a_roof_needs_a_flower_pot_first() {
    // ref: 2806-2809
    let mut board = Board::new(BackgroundType::Background5Roof, GameMode::GamemodeAdventure);
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level: 41,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: false,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedPeashooter),
        PlantingReason::PlantingNeedsPot
    );
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedFlowerpot),
        PlantingReason::PlantingOk
    );
}

#[test]
fn roof_levels_start_with_their_free_flower_pots() {
    // ref: CutScene::AddFlowerPots (CutScene.cpp:1055-1089) -- the opening
    // puts a pot on every plantable cell of the first N columns of a roof
    // level (5 for level 41, 4 for 42, 3 for 43-50)
    use pvz_core::plant::PlantState;
    for (level, columns) in [(41, 5i32), (42, 4), (43, 3), (50, 3)] {
        let mut board =
            Board::new(BackgroundType::Background5Roof, GameMode::GamemodeAdventure);
        init_level(
            &mut board,
            &InitLevelFacts {
                mode: GameMode::GamemodeAdventure,
                level,
                first_time_adventure: true,
                adventure_mode: true,
                is_izombie: false,
                is_scary_potter: false,
                is_whack_a_zombie: false,
                packet_upgrades: 0,
                seeds_available: 49,
                can_spawn_yetis: false,
                player_id: 0,
            },
        );
        pvz_core::cutscene::add_flower_pots(&mut board);
        let pots: Vec<(i32, i32)> = board
            .plants
            .iter()
            .filter(|(_, p)| !p.dead && p.seed_type == SeedType::SeedFlowerpot)
            .map(|(_, p)| (p.plant_col, p.row))
            .collect();
        assert_eq!(pots.len(), (columns * 5) as usize, "level {level}");
        for x in 0..columns {
            for y in 0..5 {
                assert!(pots.contains(&(x, y)), "level {level} pot at ({x},{y})");
            }
        }
        // ref: PlantInitialize 466-472 -- a pot on the lawn is invulnerable
        // for 100 ticks
        for (_, p) in board.plants.iter() {
            if p.seed_type == SeedType::SeedFlowerpot {
                assert_eq!(p.state, PlantState::FlowerpotInvulnerable);
                assert_eq!(p.state_countdown, 100);
            }
        }
    }

    // a non-roof level gets no free pots
    let mut board = lawn(1);
    pvz_core::cutscene::add_flower_pots(&mut board);
    assert!(board
        .plants
        .iter()
        .all(|(_, p)| p.seed_type != SeedType::SeedFlowerpot));
}

#[test]
fn the_shovel_highlights_the_plant_under_the_pointer_and_clears_it() {
    // ref: Board::UpdateMousePosition (Board.cpp:3099-3157) +
    // HighlightPlantsForMouse (3062-3097)
    use pvz_core::board::CursorTool;
    use pvz_core::gameplay::update_plant_highlight;
    let mut board = lawn(6);
    let index = add_plant(&mut board, 2, 2, SeedType::SeedPeashooter, SeedType::SeedNone).unwrap();
    board.cursor_tool = Some(CursorTool::Shovel);
    let plant = board.plants.get_at(index as u32).unwrap().clone();
    update_plant_highlight(&mut board, plant.x + 30, plant.y + 30);
    assert!(board.plants.get_at(index as u32).unwrap().highlighted);
    // moving off the plant clears it
    update_plant_highlight(&mut board, 0, 0);
    assert!(!board.plants.get_at(index as u32).unwrap().highlighted);
}

#[test]
fn a_coffee_bean_lights_up_a_sleeping_plant_under_the_pointer() {
    // ref: 3160-3170 -- the coffee bean hint highlights the sleeping normal
    // plant when the bean can be planted
    use pvz_core::gameplay::update_plant_highlight;
    let mut board = lawn(6);
    let index = add_plant(&mut board, 2, 2, SeedType::SeedPuffshroom, SeedType::SeedNone).unwrap();
    assert!(board.plants.get_at(index as u32).unwrap().is_asleep);
    board.cursor_plant = Some(pvz_core::board::CursorPlant {
        seed_type: SeedType::SeedInstantCoffee,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    let plant = board.plants.get_at(index as u32).unwrap().clone();
    update_plant_highlight(&mut board, plant.x + 40, plant.y + 40);
    assert!(board.plants.get_at(index as u32).unwrap().highlighted);
}

#[test]
fn the_gold_watering_can_highlights_every_plant_in_range() {
    // ref: 3064-3079 + IsPlantInGoldWateringCanRange (3039-3060)
    use pvz_core::gameplay::update_plant_highlight;
    use pvz_core::zen_garden::ZenTool;
    let mut board = Board::new(
        BackgroundType::BackgroundGreenhouse,
        GameMode::GamemodeChallengeZenGarden,
    );
    let pot = add_plant(&mut board, 1, 1, SeedType::SeedFlowerpot, SeedType::SeedNone).unwrap();
    let near = add_plant(&mut board, 1, 1, SeedType::SeedPeashooter, SeedType::SeedNone).unwrap();
    let far = add_plant(&mut board, 3, 1, SeedType::SeedPeashooter, SeedType::SeedNone).unwrap();
    board.zen.purchases[pvz_core::enums::StoreItem::StoreItemGoldWateringcan as usize] = 1;
    board.zen.cursor_tool = ZenTool::WateringCan;
    let plant = board.plants.get_at(near as u32).unwrap().clone();
    update_plant_highlight(&mut board, plant.x + 40, plant.y + 40);
    assert!(board.plants.get_at(near as u32).unwrap().highlighted);
    assert!(
        board.plants.get_at(pot as u32).unwrap().highlighted,
        "the flower pot under the plant highlights too"
    );
    assert!(!board.plants.get_at(far as u32).unwrap().highlighted);
}

#[test]
fn a_bought_rake_lands_on_the_right_edge() {
    // ref: Board::PlaceRake (Board.cpp:1536-1570)
    use pvz_core::enums::{GridItemState, GridItemType};
    let mut board = lawn(6);
    let mut purchase = 1u32;
    assert!(pvz_core::cutscene::place_rake(&mut board, &mut purchase));
    assert_eq!(purchase, 0, "placing the rake consumes one");
    let rakes: Vec<_> = board
        .grid_items
        .iter()
        .filter(|(_, item)| item.grid_item_type == GridItemType::GriditemRake)
        .collect();
    assert_eq!(rakes.len(), 1);
    let rake = rakes[0].1;
    assert_eq!(rake.grid_x, 7);
    assert!((0..5).contains(&rake.grid_y), "normal rows only, got {}", rake.grid_y);
    assert_eq!(rake.grid_item_state, GridItemState::GriditemStateRakeAttracting);
    assert_eq!(rake.pos_x, board.grid_to_pixel_x(7) as f32);
    assert_eq!(rake.pos_y, board.grid_to_pixel_y(7, rake.grid_y) as f32);

    // no purchase, no rake
    let mut empty = lawn(6);
    let mut purchase = 0u32;
    assert!(!pvz_core::cutscene::place_rake(&mut empty, &mut purchase));
    assert!(empty
        .grid_items
        .iter()
        .all(|(_, item)| item.grid_item_type != GridItemType::GriditemRake));
}

#[test]
fn a_scary_potter_rake_sits_left_of_the_leftmost_pot() {
    // ref: 1543-1552 -- the vase-breaker stage's rake lands left of the pots
    use pvz_core::enums::{GridItemState, GridItemType};
    use pvz_core::grid_item::GridItem;
    let mut board =
        Board::new(BackgroundType::Background1Day, GameMode::GamemodeScaryPotter1);
    let mut pot = GridItem {
        grid_item_type: GridItemType::GriditemScaryPot,
        grid_x: 3,
        grid_y: 1,
        ..Default::default()
    };
    pot.grid_item_state = GridItemState::GriditemStateNormal;
    let _ = board.add_grid_item(pot);
    let mut purchase = 1u32;
    assert!(pvz_core::cutscene::place_rake(&mut board, &mut purchase));
    let rake = board
        .grid_items
        .iter()
        .find(|(_, item)| item.grid_item_type == GridItemType::GriditemRake)
        .expect("rake");
    assert_eq!(rake.1.grid_x, 2);
}

#[test]
fn a_rake_that_is_attracting_pulls_the_next_zombie_into_its_row() {
    // ref: PickRowForNewZombie 2548-2555 -- the attracting rake claims the
    // next zombie's row, then waits for the zombie itself
    use pvz_core::enums::{GridItemState, GridItemType};
    use pvz_core::grid_item::GridItem;
    use pvz_core::level_init::pick_row_for_new_zombie;
    let mut board = lawn(6);
    let item = GridItem {
        grid_item_type: GridItemType::GriditemRake,
        grid_item_state: GridItemState::GriditemStateRakeAttracting,
        grid_x: 7,
        grid_y: 3,
        ..Default::default()
    };
    let _ = board.add_grid_item(item);
    assert_eq!(pick_row_for_new_zombie(&mut board, ZombieType::ZombieNormal), 3);
    let rake = board
        .grid_items
        .iter()
        .find(|(_, item)| item.grid_item_type == GridItemType::GriditemRake)
        .expect("rake");
    assert_eq!(
        rake.1.grid_item_state,
        GridItemState::GriditemStateRakeWaiting,
        "the rake stops attracting once the zombie is claimed"
    );
}

#[test]
fn a_lily_pad_only_goes_into_the_pool() {
    // ref: 2773-2781
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level: 22,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: false,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedLilypad),
        PlantingReason::PlantingOk
    );
    assert_eq!(
        board.can_plant_at(2, 0, SeedType::SeedLilypad),
        PlantingReason::PlantingOnlyInPool
    );
}

#[test]
fn a_land_plant_needs_a_lily_pad_in_the_pool() {
    // ref: 2795-2801
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level: 22,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: false,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedPeashooter),
        PlantingReason::PlantingNotOnWater
    );
    add_plant(&mut board, 2, 2, SeedType::SeedLilypad, SeedType::SeedNone);
    assert_eq!(
        board.can_plant_at(2, 2, SeedType::SeedPeashooter),
        PlantingReason::PlantingOk
    );
}

// =====================================================================
// The click path
// =====================================================================

#[test]
fn a_packet_pick_up_follows_the_click() {
    // ref: Board::MouseDown (4460) + SeedPacket::CanPickUp
    let mut board = lawn(6);
    // ref: CanPickUp (711-715) -- the card has to be affordable first
    board.base.sun_money = 100;
    board.seed_bank.num_packets = 2;
    board.seed_packets[0].set_packet_type(
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
        false,
        false,
    );
    board.seed_packets[0].x = 85;
    board.seed_packets[0].y = 8;
    board.seed_bank.x = 10;

    let outcome = board_mouse_down(&mut board, 85 + 10 + 5, 8 + 5);
    assert_eq!(outcome, ClickOutcome::PickedUp { packet: 0 });
    assert_eq!(board.seed_type_in_cursor(), SeedType::SeedPeashooter);
    assert!(!board.seed_packets[0].active);
}

#[test]
fn the_packet_tooltip_names_the_card_and_its_blocker() {
    // ref: Board::UpdateToolTip (3349-3561) -- the box under the card
    let mut board = lawn(6);
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].packet_type = SeedType::SeedPeashooter;
    board.seed_packets[0].active = true;
    board.seed_packets[0].x = 85;
    board.seed_packets[0].y = 8;
    board.seed_bank.x = 10;
    board.base.sun_money = 500;

    let tip =
        pvz_core::gameplay::seed_packet_tip(&board, 95, 13).expect("a card under the pointer");
    assert_eq!(tip.label_key, "[PEASHOOTER]");
    assert_eq!(
        tip.warning_key, "",
        "a ready, affordable card has no warning"
    );
    assert_eq!(tip.packet_x, 95);
    assert_eq!(tip.packet_y, 8);

    // ref: 3498-3501 -- the card is dark because the wallet is empty
    board.base.sun_money = 0;
    let tip = pvz_core::gameplay::seed_packet_tip(&board, 95, 13).expect("still a card there");
    assert_eq!(tip.warning_key, "[NOT_ENOUGH_SUN]");

    // ref: 3494-3497 -- a card that is still recharging waits
    board.seed_packets[0].active = false;
    board.seed_packets[0].refreshing = true;
    board.seed_packets[0].refresh_time = 750;
    let tip = pvz_core::gameplay::seed_packet_tip(&board, 95, 13).expect("still a card there");
    assert_eq!(tip.warning_key, "[WAITING_FOR_SEED]");

    // nothing under the pointer, nothing to show
    assert!(pvz_core::gameplay::seed_packet_tip(&board, 400, 400).is_none());
}

#[test]
fn a_card_the_player_cannot_afford_stays_in_the_bank() {
    // ref: SeedPacket::CanPickUp (711-715) -- a 100-sun card with 50 in the
    // wallet does not leave the bank. The port used to lift it anyway and only
    // the planting click refused it.
    let mut board = lawn(6);
    board.base.sun_money = 50;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].set_packet_type(
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
        false,
        false,
    );
    board.seed_packets[0].x = 85;
    board.seed_packets[0].y = 8;
    board.seed_bank.x = 10;

    let outcome = board_mouse_down(&mut board, 85 + 10 + 5, 8 + 5);
    assert_eq!(outcome, ClickOutcome::Nothing);
    assert!(
        board.cursor_plant.is_none(),
        "nothing may follow the pointer"
    );
    assert!(board.seed_packets[0].active, "the card is still charged");
    assert!(!board.packet_can_pick_up(0));
    // ref: 764-765 -- the original answers with the buzzer and the red sun
    // counter, so the player learns why the card did not move
    assert!(board.pending_sounds.contains(&"SOUND_BUZZER"));
    assert_eq!(board.base.out_of_money_counter, 70);
}

#[test]
fn an_upgrade_card_needs_its_base_plant_on_the_lawn() {
    // ref: SeedPacket::CanPickUp (717-720) + Board::PlantingRequirementsMet
    // (9276-9290) -- a gatling pea is not even liftable without a repeater
    let mut board = lawn(6);
    board.base.sun_money = 500;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].packet_type = SeedType::SeedGatlingpea;
    board.seed_packets[0].active = true;
    board.seed_packets[0].x = 85;
    board.seed_packets[0].y = 8;
    board.seed_bank.x = 10;

    let outcome = board_mouse_down(&mut board, 85 + 10 + 5, 8 + 5);
    assert_eq!(outcome, ClickOutcome::Nothing);
    assert!(!board.planting_requirements_met(SeedType::SeedGatlingpea));
    // ref: 773-775 -- the missing base plant gets the buzzer, not the sun flash
    assert!(board.pending_sounds.contains(&"SOUND_BUZZER"));
    assert_eq!(board.base.out_of_money_counter, 0);

    add_plant(&mut board, 2, 2, SeedType::SeedRepeater, SeedType::SeedNone);
    assert!(board.planting_requirements_met(SeedType::SeedGatlingpea));
    let outcome = board_mouse_down(&mut board, 85 + 10 + 5, 8 + 5);
    assert_eq!(outcome, ClickOutcome::PickedUp { packet: 0 });
}

#[test]
fn planting_spends_the_seeds_sun() {
    // ref: 3774-3780 + GetCurrentPlantCost
    let mut board = lawn(6);
    board.base.sun_money = 150;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].set_packet_type(
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
        false,
        false,
    );
    board.seed_packets[0].x = 0;
    board.seed_packets[0].y = 0;
    board.cursor_plant = Some(pvz_core::board::CursorPlant {
        seed_type: SeedType::SeedPeashooter,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    // the lawn square for column 2, row 2
    let outcome = pvz_core::gameplay::mouse_down_with_plant(&mut board, 200, 280);
    assert_eq!(outcome, ClickOutcome::Planted { col: 2, row: 2 });
    assert_eq!(board.base.sun_money, 50);
    assert_eq!(board.plants.size(), 1);
}

#[test]
fn a_seed_the_player_cannot_afford_stays_in_hand() {
    // ref: 3774-3780 -- TakeSunMoney fails and the cursor keeps the seed
    let mut board = lawn(6);
    board.base.sun_money = 25;
    board.cursor_plant = Some(pvz_core::board::CursorPlant {
        seed_type: SeedType::SeedPeashooter,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    let outcome = pvz_core::gameplay::mouse_down_with_plant(&mut board, 200, 280);
    assert_eq!(outcome, ClickOutcome::NotEnoughSun);
    assert_eq!(board.base.sun_money, 25);
    assert!(board.cursor_plant.is_some());
    assert_eq!(board.base.out_of_money_counter, 70);
}

#[test]
fn planting_starts_the_packet_recharge() {
    // ref: SeedPacket::WasPlanted
    let mut board = lawn(6);
    board.base.sun_money = 500;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].set_packet_type(
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
        false,
        false,
    );
    board.cursor_plant = Some(pvz_core::board::CursorPlant {
        seed_type: SeedType::SeedPeashooter,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    pvz_core::gameplay::mouse_down_with_plant(&mut board, 200, 280);
    assert!(board.seed_packets[0].refreshing);
    assert!(!board.seed_packets[0].active);
    // ref: Plant.cpp:49 -- gPlantDefs' mRefreshTime for the peashooter is 750,
    // and mRefreshCounter counts logic ticks, so the two are the same unit.
    // This assertion used to demand 750 * 100, which pinned the bug that made
    // every packet take 12.5 minutes to recharge.
    assert_eq!(board.seed_packets[0].refresh_time, 750);
}

#[test]
fn the_packet_recharges_after_its_timer() {
    let mut board = lawn(6);
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].set_packet_type(
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
        false,
        false,
    );
    pvz_core::gameplay::packet_was_planted(&mut board, 0);
    for _ in 0..board.seed_packets[0].refresh_time {
        pvz_core::gameplay::update_seed_packets(&mut board);
    }
    assert!(board.seed_packets[0].active);
    assert!(!board.seed_packets[0].refreshing);
}

// =====================================================================
// Eating
// =====================================================================

#[test]
fn a_zombie_bites_a_plant_in_front_of_it() {
    // ref: UpdateZombieEating (6876-6884) + EatPlant (7099-7100)
    let mut board = lawn(6);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    // put a zombie right on the plant's square
    let zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 2, 0, false);
    let mut zombie = zombie;
    zombie.pos_x = plant_x as f32 - 40.0;
    zombie.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    zombie.zombie_age = 0;
    let zombie_id = board.add_zombie(zombie).unwrap();

    let mut events = Vec::new();
    let bitten = zombie_eating(&mut board, zombie_id.index() as usize, &mut events);
    assert_eq!(bitten, Some(plant_index));
    let plant = board.plants.get_at(plant_index as u32).unwrap();
    assert_eq!(plant.plant_health, 300 - 4, "DAMAGE_PER_EAT");
    assert_eq!(plant.recently_eaten_countdown, 50);
}

#[test]
fn a_plant_dies_after_75_bites() {
    // ref: DAMAGE_PER_EAT (Zombie.cpp:68) -- 300 hp / 4 per bite
    let mut board = lawn(6);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    let mut zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 2, 0, false);
    zombie.pos_x = plant_x as f32 - 40.0;
    zombie.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    let zombie_id = board.add_zombie(zombie).unwrap();
    let mut events = Vec::new();
    for age in 0..300 {
        if let Some(slot) = board.zombies.get_at_mut(zombie_id.index()) {
            slot.zombie_age = age;
        }
        zombie_eating(&mut board, zombie_id.index() as usize, &mut events);
        if board
            .plants
            .get_at(plant_index as u32)
            .map(|p| p.dead)
            .unwrap_or(false)
        {
            break;
        }
    }
    assert!(
        board
            .plants
            .get_at(plant_index as u32)
            .map(|p| p.dead)
            .unwrap_or(false),
        "the peashooter should be eaten"
    );
    assert_eq!(board.base.plants_eaten, 1);
    assert!(events.contains(&GameEvent::PlantEaten));
}

#[test]
fn eating_a_plantern_detaches_its_lantern_shine() {
    // ref: Zombie::EatPlant (Zombie.cpp:7109-7114) -- the bite empties the
    // plant and calls `thePlant->Die()`, whose RemoveEffects kills the
    // lantern-shine particle. Marking the slot dead directly left the glow
    // hanging in the night fog.
    // 1-6 is a plain day lawn; 4-1 has a pool on row 2, where a land zombie
    // refuses to chew a plantern planted without a lily pad (Zombie.cpp:6351).
    let mut board = lawn(6);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPlantern,
        SeedType::SeedNone,
    )
    .unwrap();
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    let mut zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 2, 0, false);
    zombie.pos_x = plant_x as f32 - 40.0;
    zombie.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    let zombie_id = board.add_zombie(zombie).unwrap();
    // the plantern owns its shine particle, so the board tracked its detach
    let attachment = board
        .plants
        .get_at(plant_index as u32)
        .unwrap()
        .particle_attachment
        .expect("the plantern keeps its shine handle");
    board.pending_particle_detaches.clear();

    let mut events = Vec::new();
    // zombie_eating returns the bitten index only while the plant is alive;
    // once Die empties it the next call has no target. Track the last bite.
    let mut last_bitten = None;
    for age in 0..300 {
        if let Some(slot) = board.zombies.get_at_mut(zombie_id.index()) {
            slot.zombie_age = age;
        }
        if let Some(bitten) =
            zombie_eating(&mut board, zombie_id.index() as usize, &mut events)
        {
            last_bitten = Some(bitten);
        }
        if board
            .plants
            .get_at(plant_index as u32)
            .map(|p| p.dead)
            .unwrap_or(false)
        {
            break;
        }
    }
    assert_eq!(last_bitten, Some(plant_index), "the plantern was bitten");
    assert!(
        events.contains(&GameEvent::PlantEaten),
        "the eaten-plant event fired"
    );
    assert!(
        board
            .plants
            .get_at(plant_index as u32)
            .map(|p| p.dead)
            .unwrap_or(false),
        "the plantern is eaten"
    );
    assert!(
        board.pending_particle_detaches.iter().any(|detach| {
            detach.attachment == attachment
                && detach.effect == ParticleEffect::ParticleLanternShine
        }),
        "Die removed the plantern's lantern shine"
    );
}

#[test]
fn a_zombie_with_no_plant_in_reach_stops_eating() {
    // ref: 6891-6894
    let mut board = lawn(6);
    let mut zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 2, 0, false);
    zombie.pos_x = 400.0;
    zombie.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    zombie.is_eating = true;
    let zombie_id = board.add_zombie(zombie).unwrap();
    let mut events = Vec::new();
    assert_eq!(
        zombie_eating(&mut board, zombie_id.index() as usize, &mut events),
        None
    );
    assert!(!board.zombies.get_at(zombie_id.index()).unwrap().is_eating);
}

#[test]
fn a_gargantuar_never_bites_a_plant() {
    // ref: CheckIfPreyCaught (6819-6824) -- the smashers are excluded
    let mut board = lawn(23);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    let mut zombie = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieGargantuar,
        2,
        0,
        false,
    );
    zombie.pos_x = plant_x as f32 - 40.0;
    zombie.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    let zombie_id = board.add_zombie(zombie).unwrap();
    let mut events = Vec::new();
    assert_eq!(
        zombie_eating(&mut board, zombie_id.index() as usize, &mut events),
        None
    );
    assert_eq!(
        board
            .plants
            .get_at(plant_index as u32)
            .unwrap()
            .plant_health,
        300
    );
}

// =====================================================================
// Hypno-shroom
// =====================================================================

/// A normal zombie at the bite distance of the given plant, on its row.
fn add_chewing_zombie(board: &mut Board, plant_index: usize, zombie_age: i32) -> usize {
    let (plant_x, col, row) = {
        let plant = board.plants.get_at(plant_index as u32).expect("plant");
        (plant.x, plant.plant_col, plant.row)
    };
    let mut zombie = pvz_core::gameplay::initialize_zombie(
        board,
        ZombieType::ZombieNormal,
        row,
        0,
        false,
    );
    zombie.pos_x = plant_x as f32 - 40.0;
    zombie.pos_y = board.grid_to_pixel_y(col, row) as f32;
    zombie.zombie_age = zombie_age;
    let id = board.add_zombie(zombie).expect("zombie");
    id.index() as usize
}

#[test]
fn an_awake_hypnoshroom_hypnotises_the_zombie_that_bites_it() {
    // ref: AnimateChewSound (4831-4843) + StartMindControlled (6984-7024)
    let mut board = lawn(6);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedHypnoshroom,
        SeedType::SeedNone,
    )
    .unwrap();
    // a daytime hypno-shroom sleeps until something wakes it (coffee bean)
    board
        .plants
        .get_at_mut(plant_index as u32)
        .unwrap()
        .is_asleep = false;
    let zombie_id = add_chewing_zombie(&mut board, plant_index, 4);

    let mut events = Vec::new();
    assert_eq!(
        zombie_eating(&mut board, zombie_id, &mut events),
        Some(plant_index)
    );

    assert!(board.plants.get_at(plant_index as u32).unwrap().dead);
    {
        let zombie = board.zombies.get_at(zombie_id as u32).unwrap();
        assert!(zombie.mind_controlled);
        // ref: 4840-4842 -- mVelX = 0.17f, mAnimTicksPerFrame = 18
        assert!((zombie.vel_x - 0.17).abs() < 1e-6);
        assert_eq!(zombie.anim_ticks_per_frame, 18);
        assert!(zombie.is_eating, "the C++ StartEating runs before the check");
        // ref: 4837 -- AddPvzpParticle(mPosX + 60, mPosY + 40, mRenderOrder + 1)
        let particle = board
            .pending_particles
            .last()
            .expect("the mind-control particle request");
        assert_eq!(
            particle.effect,
            pvz_core::enums::ParticleEffect::ParticleMindControl
        );
        assert_eq!(particle.x, zombie.pos_x + 60.0);
        assert_eq!(particle.y, zombie.pos_y + 40.0);
        assert_eq!(particle.render_order, zombie.render_order + 1);
    }
    // ref: 4833 FOLEY_FLOOP, then 6986 SOUND_MINDCONTROLLED
    assert_eq!(events, vec![GameEvent::Floop, GameEvent::MindControl]);
}

#[test]
fn a_sleeping_hypnoshroom_is_eaten_like_any_plant() {
    // ref: EatPlant (7051-7065) -- the special-plant gate only skips an
    // awake plant; a sleeping one is chewed normally.
    let mut board = lawn(6);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedHypnoshroom,
        SeedType::SeedNone,
    )
    .unwrap();
    let before = board
        .plants
        .get_at(plant_index as u32)
        .unwrap()
        .plant_health;
    assert!(
        board.plants.get_at(plant_index as u32).unwrap().is_asleep,
        "a hypno-shroom sleeps in the daytime"
    );
    let zombie_id = add_chewing_zombie(&mut board, plant_index, 4);

    let mut events = Vec::new();
    assert_eq!(
        zombie_eating(&mut board, zombie_id, &mut events),
        Some(plant_index)
    );
    let plant = board.plants.get_at(plant_index as u32).unwrap();
    assert!(!plant.dead);
    assert_eq!(plant.plant_health, before - 4);
    let zombie = board.zombies.get_at(zombie_id as u32).unwrap();
    assert!(!zombie.mind_controlled);
    assert!(events.is_empty());
}

#[test]
fn a_hypnotised_zombie_gets_a_normal_walking_speed_when_it_stops_eating() {
    // ref: StopEating (6793-6815) -> StartWalkAnim (6747-6753) ->
    // PickRandomSpeed (1165-1227) -- the 0.17 chew speed set by the trigger
    // only lasts while the zombie is still in its eat loop.
    let mut board = lawn(6);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedHypnoshroom,
        SeedType::SeedNone,
    )
    .unwrap();
    board
        .plants
        .get_at_mut(plant_index as u32)
        .unwrap()
        .is_asleep = false;
    let zombie_id = add_chewing_zombie(&mut board, plant_index, 4);
    let mut events = Vec::new();
    zombie_eating(&mut board, zombie_id, &mut events);
    assert_eq!(
        board.zombies.get_at(zombie_id as u32).unwrap().vel_x,
        0.17
    );

    // the next bite tick: the plant is gone and no enemy zombie is in reach,
    // so the charmed zombie stops eating and starts walking again
    board
        .zombies
        .get_at_mut(zombie_id as u32)
        .unwrap()
        .zombie_age = 8;
    assert_eq!(zombie_eating(&mut board, zombie_id, &mut events), None);
    let zombie = board.zombies.get_at(zombie_id as u32).unwrap();
    assert!(!zombie.is_eating);
    assert!(
        (0.23..=0.37).contains(&zombie.vel_x),
        "a normal walk speed, got {}",
        zombie.vel_x
    );
    assert!(matches!(zombie.anim_ticks_per_frame, 12 | 15));
}

#[test]
fn a_hypnotised_zombie_ignores_plants_and_walks_right() {
    // ref: UpdateZombieEating (6876-6884) + IsWalkingBackwards (5074-5077)
    let mut board = lawn(6);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    let (plant_x, col, row) = {
        let plant = board.plants.get_at(plant_index as u32).unwrap();
        (plant.x, plant.plant_col, plant.row)
    };
    let mut zombie = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        row,
        0,
        false,
    );
    zombie.pos_x = plant_x as f32 - 40.0;
    zombie.pos_y = board.grid_to_pixel_y(col, row) as f32;
    zombie.mind_controlled = true;
    zombie.vel_x = 0.17;
    zombie.zombie_age = 4;
    let zombie_id = board.add_zombie(zombie).unwrap();

    let mut events = Vec::new();
    assert_eq!(
        zombie_eating(&mut board, zombie_id.index() as usize, &mut events),
        None
    );
    assert_eq!(
        board.plants.get_at(plant_index as u32).unwrap().plant_health,
        300,
        "a hypnotised zombie does not eat plants"
    );
    assert!(!board.zombies.get_at(zombie_id.index()).unwrap().is_eating);

    let mut walker = board.zombies.get_at(zombie_id.index()).unwrap().clone();
    let x0 = walker.pos_x;
    walker.update_zombie_walking();
    assert!(walker.pos_x > x0, "a hypnotised zombie walks to the right");
}

#[test]
fn a_hypnotised_zombie_bites_a_normal_zombie_and_bypasses_its_shield() {
    // ref: FindZombieTarget (6443-6474) + EatZombie (7127-7135)
    let mut board = lawn(6);
    let mut victim = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        2,
        0,
        false,
    );
    victim.pos_x = 400.0;
    victim.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    victim.shield_type = pvz_core::enums::ShieldType::ShieldtypeDoor;
    victim.shield_health = 1100;
    victim.shield_max_health = 1100;
    let victim_health = victim.body_health;
    let victim_id = board.add_zombie(victim).unwrap();

    let mut attacker = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        2,
        0,
        false,
    );
    attacker.pos_x = 400.0;
    attacker.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    attacker.mind_controlled = true;
    attacker.zombie_age = 4;
    let attacker_id = board.add_zombie(attacker).unwrap();

    let mut events = Vec::new();
    assert_eq!(
        zombie_eating(&mut board, attacker_id.index() as usize, &mut events),
        None
    );
    let victim_after = board.zombies.get_at(victim_id.index()).unwrap();
    assert_eq!(victim_after.shield_health, 1100, "the bite bypasses the door");
    assert_eq!(victim_after.body_health, victim_health - 4);
    assert_eq!(
        victim_after.just_got_shot_counter, 0,
        "9U includes DAMAGE_DOESNT_CAUSE_FLASH"
    );
    assert!(
        board
            .zombies
            .get_at(attacker_id.index())
            .unwrap()
            .is_eating
    );
    assert!(events.is_empty(), "no gulp before the body is gone");
}

#[test]
fn an_ordinary_zombie_bites_a_hypnotised_zombie() {
    // ref: 6454 -- the two sides bite each other, not just the charmed one
    let mut board = lawn(6);
    let mut charmed = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        2,
        0,
        false,
    );
    charmed.pos_x = 400.0;
    charmed.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    charmed.mind_controlled = true;
    let charmed_health = charmed.body_health;
    let charmed_id = board.add_zombie(charmed).unwrap();

    let mut zombie = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        2,
        0,
        false,
    );
    zombie.pos_x = 400.0;
    zombie.pos_y = board.grid_to_pixel_y(2, 2) as f32;
    zombie.zombie_age = 4;
    let zombie_id = board.add_zombie(zombie).unwrap();

    let mut events = Vec::new();
    assert_eq!(
        zombie_eating(&mut board, zombie_id.index() as usize, &mut events),
        None
    );
    assert_eq!(
        board.zombies.get_at(charmed_id.index()).unwrap().body_health,
        charmed_health - 4
    );
    assert!(board.zombies.get_at(zombie_id.index()).unwrap().is_eating);
}

#[test]
fn a_hypnotised_zombie_drops_out_of_the_wave_health() {
    // ref: TotalZombiesHealthInWave (Board.cpp:4879-4893)
    let mut board = lawn(6);
    let mut zombie = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        2,
        3,
        false,
    );
    zombie.pos_x = 400.0;
    let zombie_id = board.add_zombie(zombie).unwrap();
    let before = pvz_core::gameplay::total_zombies_health_in_wave(&board, 3);
    assert!(before > 0, "the wave counts an ordinary zombie");

    board
        .zombies
        .get_at_mut(zombie_id.index())
        .unwrap()
        .mind_controlled = true;
    assert_eq!(
        pvz_core::gameplay::total_zombies_health_in_wave(&board, 3),
        0,
        "a hypnotised zombie no longer belongs to the enemy wave"
    );
}

// =====================================================================
// The wave counter and the level end
// =====================================================================

#[test]
fn the_wave_counter_advances_once_per_wave() {
    // ref: SpawnZombieWave (4949-4950)
    let mut board = lawn(3);
    init_zombie_waves(&mut board, &wave_facts(3));
    let total = board.base.num_waves;
    for _ in 0..total {
        board.base.zombie_countdown = 1;
        update_zombie_spawning(&mut board, &mut Vec::new());
    }
    assert_eq!(board.base.current_wave, total);
    assert_eq!(board.base.total_spawned_waves, total);
}

#[test]
fn no_wave_spawns_after_the_last_one() {
    // ref: 5309-5323
    let mut board = lawn(3);
    board.base.current_wave = board.base.num_waves;
    let before = board.zombies.size();
    for _ in 0..50 {
        board.base.zombie_countdown = 1;
        update_zombie_spawning(&mut board, &mut Vec::new());
    }
    assert_eq!(board.zombies.size(), before);
}

// =====================================================================
// Zombie damage / head loss
// =====================================================================

#[test]
fn a_plain_zombie_dies_after_ten_peas_by_losing_its_head() {
    // ref: Zombie.cpp:238 (270 body health) + UpdateDamageStates (3904-3930) --
    // a plain zombie drops its head below 270/3 = 90 health, and a headless
    // zombie is dead. Ten 20-damage peas take it 270 -> 70, crossing the line
    // on the tenth, so the original kills a plain zombie with ten peas instead
    // of grinding its 270 health to zero (which the port used to do, needing
    // fourteen).
    let mut board = lawn(1);
    let mut zombie = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        0,
        0,
        false,
    );
    assert_eq!(zombie.body_health, 270);
    assert!(zombie.has_head);

    let mut died_at = None;
    for pea in 1..=14 {
        let events = zombie.take_damage(20, pvz_core::zombie::ZombieDamageFlags::default());
        if events.contains(&pvz_core::zombie::ZombieDamageEvent::Died) {
            died_at = Some(pea);
            break;
        }
    }
    let peas = died_at.expect("the zombie dies eventually");
    assert_eq!(peas, 10, "head loss kills on the tenth pea");
    assert!(!zombie.has_head, "the head came off");
}

// =====================================================================
// Plant initial health + the instant-effect fuses
// =====================================================================

#[test]
fn a_wall_nut_gets_the_wall_family_health() {
    // ref: PlantInitialize (Plant.cpp:288-310, 460-461, 400-408) -- the
    // per-seed overrides. Without them every plant kept the generic 300 health
    // and a wall-nut was chewed through in fifteen bites instead of two
    // hundred.
    let mut board = lawn(1);
    let cases = [
        (SeedType::SeedWallnut, 4000),
        (SeedType::SeedTallnut, 8000),
        (SeedType::SeedGarlic, 400),
        (SeedType::SeedPumpkinshell, 4000),
        (SeedType::SeedSpikerock, 450),
        (SeedType::SeedPeashooter, 300),
    ];
    for (col, (seed, health)) in cases.into_iter().enumerate() {
        let index = add_plant(&mut board, col as i32, 0, seed, SeedType::SeedNone)
            .unwrap_or_else(|| panic!("{seed:?} planted"));
        let plant = board.plants.get_at(index as u32).expect("planted");
        assert_eq!(plant.plant_health, health, "{seed:?} health");
        assert_eq!(plant.plant_max_health, health, "{seed:?} max health");
    }
}

#[test]
fn a_wall_nut_survives_two_hundred_bites() {
    // ref: TICKS_BETWEEN_EATS = 4 and DAMAGE_PER_EAT = 4 (Zombie.cpp:67-68),
    // so a 4000-health wall-nut takes a thousand chews -- the reason it lasts
    // "a while" in the original and vanished in fifteen bites here.
    let mut board = lawn(1);
    let index = add_plant(&mut board, 3, 0, SeedType::SeedWallnut, SeedType::SeedNone)
        .expect("planted");
    let zombie = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 0, -1)
        .expect("zombie");
    {
        let plant = board.plants.get_at(index as u32).expect("planted");
        let slot = board.zombies.get_at_mut(zombie as u32).expect("zombie");
        slot.pos_x = plant.x as f32;
        slot.pos_y = plant.y as f32;
        slot.zombie_age = 4;
    }
    let mut events = Vec::new();
    zombie_eating(&mut board, zombie, &mut events);
    let plant = board.plants.get_at(index as u32).expect("planted");
    assert_eq!(plant.plant_health, 3996, "one bite is 4");
    assert!(!plant.dead);
}

#[test]
fn a_cherry_bomb_explodes_after_a_hundred_ticks() {
    // ref: PlantInitialize 320-336 (mDoSpecialCountdown = 100) +
    // UpdateAbilities 2582-2589 + DoSpecial 4308-4321 (KillAllZombiesInRadius
    // with a 115 px radius over one row each way, then Die).
    let mut board = lawn(1);
    let cherry = add_plant(&mut board, 2, 2, SeedType::SeedCherrybomb, SeedType::SeedNone)
        .expect("the bomb planted");
    let (plant_x, plant_y) = {
        let plant = board.plants.get_at(cherry as u32).expect("planted");
        assert_eq!(plant.do_special_countdown, 100, "the fuse is lit");
        (plant.x, plant.y)
    };

    // one zombie inside the blast, one three rows away
    let near = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombiePail, 2, -1)
        .expect("near zombie");
    let far = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 5, -1)
        .expect("far zombie");
    for (index, row) in [(near, 2), (far, 5)] {
        let zombie = board.zombies.get_at_mut(index as u32).expect("zombie");
        zombie.pos_x = plant_x as f32;
        zombie.pos_y = plant_y as f32;
        zombie.row = row;
    }

    for _ in 0..100 {
        board.update(true);
    }

    assert!(
        board
            .plants
            .get_at(cherry as u32)
            .map(|p| p.dead)
            .unwrap_or(true),
        "the bomb removed itself"
    );
    assert!(
        board
            .zombies
            .get_at(near as u32)
            .map(|z| z.is_dead_or_dying())
            .unwrap_or(true),
        "the burned zombie died"
    );
    assert!(
        board
            .zombies
            .get_at(far as u32)
            .map(|z| !z.is_dead_or_dying())
            .unwrap_or(false),
        "the zombie outside the blast lives"
    );
}

#[test]
fn an_ordinary_zombie_loses_its_arm_before_its_head() {
    // ref: UpdateDamageStates (3904-3930) -- the arm comes off below
    // 2 * 270 / 3 = 180 and the head below 270 / 3 = 90.
    let mut zombie = pvz_core::zombie::Zombie::default();
    let flags = pvz_core::zombie::ZombieDamageFlags::default();
    zombie.take_damage(80, flags);
    assert_eq!(zombie.body_health, 190);
    assert!(zombie.has_arm, "190 health keeps the arm");
    let events = zombie.take_damage(20, flags);
    assert_eq!(zombie.body_health, 170);
    assert!(!zombie.has_arm, "170 health drops the arm");
    assert!(zombie.has_head, "the head is still on");
    assert!(!events.contains(&pvz_core::zombie::ZombieDamageEvent::Died));
    zombie.take_damage(90, flags);
    assert!(!zombie.has_head, "80 health drops the head");
}

#[test]
fn a_burn_kills_through_the_armour() {
    // ref: Zombie::ApplyBurn (8661-8802) -- a 1800+ body survives the hit;
    // everything else leaves through DieWithLoot without the cone/pail
    // absorbing anything, and an ordinary body leaves a charred corpse.
    use pvz_core::zombie::ZombieDamageEvent as Ev;
    let mut zombie = pvz_core::zombie::Zombie {
        zombie_type: ZombieType::ZombiePail,
        helm_type: pvz_core::enums::HelmType::HelmtypePail,
        helm_health: 1100,
        helm_max_health: 1100,
        ..pvz_core::zombie::Zombie::default()
    };
    let mut events = Vec::new();
    zombie.apply_burn(&mut pvz_core::rng::MTRand::with_seed(7), &mut events);
    assert!(events.contains(&Ev::DieWithLoot));
    assert!(events.iter().any(|e| matches!(e, Ev::Charred(_))));
    assert!(
        !events.contains(&Ev::Died),
        "the charred corpse replaces the falling-over death animation"
    );
    assert_eq!(zombie.helm_health, 1100, "the pail never took the fire");

    let mut tough = pvz_core::zombie::Zombie {
        body_health: 3000,
        body_max_health: 3000,
        ..pvz_core::zombie::Zombie::default()
    };
    let mut events = Vec::new();
    tough.apply_burn(&mut pvz_core::rng::MTRand::with_seed(7), &mut events);
    assert_eq!(tough.body_health, 1200, "a big body only takes 1800");
    assert!(!events.contains(&Ev::Died));
}

#[test]
fn a_burned_zombie_leaves_a_charred_corpse_by_type() {
    // ref: Zombie::ApplyBurn (8726-8802) -- the charred reanimation type and
    // position offsets vary with the zombie type.
    use pvz_core::reanim_defs::ReanimationType;
    use pvz_core::zombie::{CharredCorpse, ZombieDamageEvent as Ev};
    let corpse_of = |zombie_type: ZombieType| -> CharredCorpse {
        let mut zombie = pvz_core::zombie::Zombie {
            zombie_type,
            pos_x: 400.0,
            pos_y: 80.0,
            render_order: 1234,
            ..pvz_core::zombie::Zombie::default()
        };
        let mut events = Vec::new();
        zombie.apply_burn(&mut pvz_core::rng::MTRand::with_seed(11), &mut events);
        events
            .into_iter()
            .find_map(|e| match e {
                Ev::Charred(corpse) => Some(corpse),
                _ => None,
            })
            .expect("an ordinary zombie leaves a charred corpse")
    };

    let normal = corpse_of(ZombieType::ZombieNormal);
    assert_eq!(normal.reanim_type, ReanimationType::ReanimZombieCharred);
    // C++ mPosY is 30 px above the port's row line, and the port's body
    // placement drops the C++ +15 x origin shift: the corpse matches the
    // port's zombie body frame instead of the raw C++ world point.
    assert_eq!((normal.pos_x, normal.pos_y), (407.0, 40.0));
    assert_eq!(normal.render_order, 1234);
    assert_eq!((normal.scale_x, normal.scale_y), (1.0, 1.0));
    assert!(normal.layer.is_none(), "the whole definition plays");
    assert!(normal.blank_tracks.is_empty());
    assert!((0.9..=1.1).contains(&normal.anim_rate_factor));

    let imp = corpse_of(ZombieType::ZombieImp);
    assert_eq!(imp.reanim_type, ReanimationType::ReanimZombieCharredImp);
    assert_eq!((imp.pos_x, imp.pos_y), (401.0, 40.0));

    let zamboni = corpse_of(ZombieType::ZombieZamboni);
    assert_eq!(
        zamboni.reanim_type,
        ReanimationType::ReanimZombieCharredZamboni
    );
    // the port body placement drops the zamboni's +68 x nudge too
    assert_eq!((zamboni.pos_x, zamboni.pos_y), (400.0, 24.0));

    let catapult = corpse_of(ZombieType::ZombieCatapult);
    assert_eq!(
        catapult.reanim_type,
        ReanimationType::ReanimZombieCharredCatapult
    );
    assert_eq!((catapult.pos_x, catapult.pos_y), (396.0, 20.0));

    let gargantuar = corpse_of(ZombieType::ZombieGargantuar);
    assert_eq!(
        gargantuar.reanim_type,
        ReanimationType::ReanimZombieCharredGargantuar
    );
    assert_eq!((gargantuar.pos_x, gargantuar.pos_y), (392.0, 30.0));
    assert_eq!(gargantuar.blank_tracks, &["impblink", "imphead"][..]);

    // the balloon's row anchor is another 30 px up, and the non-flying
    // balloon adds its +31 y charred offset (ref: 8729-8732)
    let balloon = corpse_of(ZombieType::ZombieBalloon);
    assert_eq!((balloon.pos_x, balloon.pos_y), (407.0, 41.0));

    // the pogo's row anchor is -46 instead of -30 (ref: GetPosYBasedOnRow)
    let pogo = corpse_of(ZombieType::ZombiePogo);
    assert_eq!((pogo.pos_x, pogo.pos_y), (407.0, 24.0));
}

#[test]
fn a_burned_digger_uses_its_crumble_layer_and_mirror() {
    // ref: 8738-8745 / 8767-8774 / 8796-8800 -- the digger gets its own
    // charred reanimation; without the axe it plays anim_crumble_noaxe.
    use pvz_core::enums::ZombiePhase;
    use pvz_core::reanim_defs::ReanimationType;
    use pvz_core::zombie::{CharredCorpse, ZombieDamageEvent as Ev};
    let digger = |phase: ZombiePhase| -> CharredCorpse {
        let mut zombie = pvz_core::zombie::Zombie {
            zombie_type: ZombieType::ZombieDigger,
            zombie_phase: phase,
            pos_x: 400.0,
            pos_y: 80.0,
            ..pvz_core::zombie::Zombie::default()
        };
        let mut events = Vec::new();
        zombie.apply_burn(&mut pvz_core::rng::MTRand::with_seed(3), &mut events);
        events
            .into_iter()
            .find_map(|e| match e {
                Ev::Charred(corpse) => Some(corpse),
                _ => None,
            })
            .expect("the digger leaves a charred corpse")
    };

    let walking = digger(ZombiePhase::PhaseDiggerWalking);
    assert_eq!(
        walking.reanim_type,
        ReanimationType::ReanimZombieCharredDigger
    );
    assert_eq!(walking.layer, Some("anim_crumble"));
    // the digger walks backwards: +14 on its x and the -scale mirror with its
    // +60 shift
    assert_eq!((walking.pos_x, walking.pos_y), (481.0, 40.0));
    assert_eq!(walking.scale_x, -1.0);

    let no_axe = digger(ZombiePhase::PhaseDiggerWalkingWithoutAxe);
    assert_eq!(no_axe.layer, Some("anim_crumble_noaxe"));
    assert_eq!(no_axe.scale_x, 1.0, "no axe walk faces forward");
    // not one of the backwards phases in IsWalkingBackwards, so no +14
    assert_eq!((no_axe.pos_x, no_axe.pos_y), (407.0, 40.0));
}

#[test]
fn a_burn_keeps_the_body_for_the_frozen_burn_phase_types() {
    // ref: 8705-8723 -- bungee / yeti / zombotany / bobsled with sled / a
    // flying balloon / a headless body freeze in PHASE_ZOMBIE_BURNED for 300
    // ticks and drop loot only.
    use pvz_core::enums::ZombiePhase;
    use pvz_core::zombie::ZombieDamageEvent as Ev;
    let burn = |mut zombie: pvz_core::zombie::Zombie| {
        let mut events = Vec::new();
        zombie.apply_burn(&mut pvz_core::rng::MTRand::with_seed(5), &mut events);
        (zombie, events)
    };

    let bungee = pvz_core::zombie::Zombie {
        zombie_type: ZombieType::ZombieBungee,
        body_health: 500,
        just_got_shot_counter: 12,
        ..pvz_core::zombie::Zombie::default()
    };
    let (bungee, events) = burn(bungee);
    assert_eq!(bungee.zombie_phase, ZombiePhase::PhaseZombieBurned);
    assert_eq!(bungee.phase_counter, 300);
    assert_eq!(bungee.just_got_shot_counter, 0, "the shot flash is cleared");
    assert!(events.contains(&Ev::Burned));
    assert!(!events.contains(&Ev::DieWithLoot));
    assert!(!events.iter().any(|e| matches!(e, Ev::Charred(_))));

    for zombie in [
        pvz_core::zombie::Zombie {
            zombie_type: ZombieType::ZombieYeti,
            ..pvz_core::zombie::Zombie::default()
        },
        pvz_core::zombie::Zombie {
            zombie_type: ZombieType::ZombiePeaHead,
            ..pvz_core::zombie::Zombie::default()
        },
        pvz_core::zombie::Zombie {
            zombie_type: ZombieType::ZombieBobsled,
            has_object: true,
            ..pvz_core::zombie::Zombie::default()
        },
        pvz_core::zombie::Zombie {
            zombie_type: ZombieType::ZombieBalloon,
            zombie_phase: ZombiePhase::PhaseBalloonFlying,
            ..pvz_core::zombie::Zombie::default()
        },
        pvz_core::zombie::Zombie {
            has_head: false,
            ..pvz_core::zombie::Zombie::default()
        },
    ] {
        let (zombie, events) = burn(zombie);
        assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieBurned);
        assert_eq!(zombie.phase_counter, 300);
        assert!(events.contains(&Ev::Burned));
        assert!(!events.contains(&Ev::DieWithLoot));
    }
}

#[test]
fn a_burn_of_a_dying_or_pool_zombie_just_removes_it() {
    // ref: 8687-8704 -- a zombie already dying or in the pool cannot play the
    // charred corpse; it leaves through DieWithLoot with no charred animation.
    use pvz_core::enums::ZombiePhase;
    use pvz_core::zombie::ZombieDamageEvent as Ev;
    for (phase, in_pool) in [
        (ZombiePhase::PhaseZombieDying, false),
        (ZombiePhase::PhaseZombieNormal, true),
        (ZombiePhase::PhaseDiggerTunneling, false),
    ] {
        let mut zombie = pvz_core::zombie::Zombie {
            zombie_phase: phase,
            in_pool,
            ..pvz_core::zombie::Zombie::default()
        };
        let mut events = Vec::new();
        zombie.apply_burn(&mut pvz_core::rng::MTRand::with_seed(9), &mut events);
        assert!(events.contains(&Ev::DieWithLoot));
        assert!(!events.iter().any(|e| matches!(e, Ev::Charred(_))));
        assert!(!events.contains(&Ev::Burned));
    }
}

#[test]
fn a_burn_queues_the_charred_corpse_and_removes_the_zombie() {
    // ref: 8724-8802 -- the board adds the charred reanimation and the zombie
    // itself leaves at once (DieWithLoot) instead of playing anim_death.
    use pvz_core::reanim_defs::ReanimationType;
    let mut board = lawn(1);
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 2, -1)
        .expect("zombie") as u32;
    let (pos_y, render_order) = {
        let zombie = board.zombies.get_at_mut(index).expect("zombie");
        zombie.pos_x = 500.0;
        zombie.render_order = 12345;
        (zombie.pos_y, zombie.render_order)
    };
    board.apply_burn_to_zombie(index as usize);
    let zombie = board.zombies.get_at(index).expect("slot");
    assert!(zombie.dead, "DieWithLoot removes the body at once");
    assert_eq!(board.charred_reanims.len(), 1);
    let entry = &board.charred_reanims[0];
    assert_eq!(entry.id, 0);
    assert_eq!(
        entry.corpse.reanim_type,
        ReanimationType::ReanimZombieCharred
    );
    assert_eq!(entry.corpse.render_order, render_order);
    assert_eq!(
        (entry.corpse.pos_x, entry.corpse.pos_y),
        (507.0, pos_y - 40.0)
    );
}

#[test]
fn the_frozen_burn_body_dies_with_loot_after_three_hundred_ticks() {
    // ref: UpdateBurn (4295-4302) -- PHASE_ZOMBIE_BURNED counts 300 ticks
    // down, then DieWithLoot removes the body.
    use pvz_core::enums::ZombiePhase;
    let mut board = lawn(1);
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 2, -1)
        .expect("zombie") as u32;
    let zombie = board.zombies.get_at_mut(index).expect("zombie");
    zombie.pos_x = 500.0;
    zombie.has_head = false;
    board.apply_burn_to_zombie(index as usize);
    let zombie = board.zombies.get_at(index).expect("slot");
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieBurned);
    assert_eq!(zombie.phase_counter, 300);
    assert!(!zombie.dead, "the frozen body stays on the board");
    for tick in 1..=300 {
        board.update(true);
        let alive = board
            .zombies
            .get_at(index)
            .map(|z| !z.dead)
            .unwrap_or(false);
        if tick < 300 {
            assert!(alive, "still burning at tick {tick}");
        } else {
            assert!(!alive, "DieWithLoot at tick 300");
        }
    }
}

// =====================================================================
// Combat particles (PvzpParticle wiring)
// =====================================================================

#[test]
fn planting_throws_the_dirt_particle_the_cpp_does() {
    use pvz_core::enums::ParticleEffect;
    // ref: Board::DoPlantingEffects (Board.cpp:2027-2069) -- at
    // (GridToPixelX + 41, GridToPixelY + 74) on the top layer
    let mut board = lawn(1);
    board.pending_particles.clear();
    add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    assert_eq!(board.pending_particles.len(), 1);
    let request = board.pending_particles[0];
    assert_eq!(request.effect, ParticleEffect::ParticlePlanting);
    let expected_x = board.grid_to_pixel_x(2) as f32 + 41.0;
    let expected_y = board.grid_to_pixel_y(2, 2) as f32 + 74.0;
    assert_eq!(request.x, expected_x);
    assert_eq!(request.y, expected_y);

    // ref: 2033-2041 -- the lily pad sits 15 px lower, the pot 30
    board.pending_particles.clear();
    add_plant(&mut board, 0, 2, SeedType::SeedLilypad, SeedType::SeedNone);
    let lily = board.pending_particles[0];
    assert_eq!(lily.y, board.grid_to_pixel_y(0, 2) as f32 + 74.0 + 15.0);
}

#[test]
fn a_pool_square_plants_with_the_water_particle() {
    use pvz_core::enums::{GridSquareType, ParticleEffect, PlantRowType};
    // ref: Board.cpp:2059-2062 -- `IsPoolSquare` picks the water flavour
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    board.base.level = 22;
    board.set_plant_row(3, PlantRowType::PlantrowPool);
    board.set_grid_square_type(1, 3, GridSquareType::GridsquarePool);
    assert!(board.is_pool_square(1, 3));
    board.pending_particles.clear();
    add_plant(&mut board, 1, 3, SeedType::SeedLilypad, SeedType::SeedNone);
    assert!(!board.pending_particles.is_empty());
    assert_eq!(
        board.pending_particles[0].effect,
        ParticleEffect::ParticlePlantingPool
    );
}

#[test]
fn a_flying_plant_throws_no_dirt() {
    // ref: Board.cpp:2053-2057 -- flying plants only play the foley
    let mut board = lawn(1);
    board.pending_particles.clear();
    // the coffee bean is not flying; the port's flying set is the balloon
    // family, which no seed packet carries, so assert the gate directly on a
    // seed the table marks as flying
    for seed in SeedType::ALL {
        if pvz_core::plant_table::is_flying(seed) {
            add_plant(&mut board, 2, 2, seed, SeedType::SeedNone);
        }
    }
    assert!(
        board.pending_particles.is_empty(),
        "flying plants do not throw dirt"
    );
}

// =====================================================================
// Plant-side particles (PvzpParticle wiring)
// =====================================================================

#[test]
fn a_ready_packet_blinks_on_the_boards_first_tick() {
    use pvz_core::enums::ParticleEffect;
    // ref: SeedPacket::Update (SeedPacket.cpp:167-170) -- `mMainCounter == 0`
    // flashes every packet that is clickable
    let mut board = lawn(1);
    board.base.main_counter = 0;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].packet_type = SeedType::SeedPeashooter;
    board.seed_packets[0].active = true;
    board.base.sun_money = 500;
    board.pending_particles.clear();
    pvz_core::gameplay::update_seed_packets(&mut board);
    assert!(
        board
            .pending_particles
            .iter()
            .any(|r| r.effect == ParticleEffect::ParticleSeedPacketFlash),
        "the ready packet blinks"
    );
}

#[test]
fn a_packet_that_finishes_recharging_blinks_but_a_poor_player_sees_nothing() {
    use pvz_core::enums::ParticleEffect;
    // ref: 172-181 -- the recharge completion blink, gated by `CanPickUp`
    let mut board = lawn(1);
    board.base.main_counter = 10;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].packet_type = SeedType::SeedPeashooter;
    board.seed_packets[0].active = false;
    board.seed_packets[0].refreshing = true;
    board.seed_packets[0].refresh_counter = 749;
    board.seed_packets[0].refresh_time = 750;
    board.base.sun_money = 500;
    board.pending_particles.clear();
    pvz_core::gameplay::update_seed_packets(&mut board);
    assert!(!board.seed_packets[0].refreshing, "the recharge finished");
    assert!(
        board
            .pending_particles
            .iter()
            .any(|r| r.effect == ParticleEffect::ParticleSeedPacketFlash),
        "the packet that just charged blinks"
    );

    // ref: 704-715 -- with no sun the packet is not clickable, so no blink
    let mut board = lawn(1);
    board.base.main_counter = 10;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].packet_type = SeedType::SeedSunflower;
    board.seed_packets[0].active = false;
    board.seed_packets[0].refreshing = true;
    board.seed_packets[0].refresh_counter = 749;
    board.seed_packets[0].refresh_time = 750;
    board.base.sun_money = 0;
    board.pending_particles.clear();
    pvz_core::gameplay::update_seed_packets(&mut board);
    assert!(
        !board
            .pending_particles
            .iter()
            .any(|r| r.effect == ParticleEffect::ParticleSeedPacketFlash),
        "a packet the player cannot afford stays dark"
    );
}

#[test]
fn a_snow_pea_puffs_at_its_muzzle_on_every_shot() {
    use pvz_core::enums::ParticleEffect;
    // ref: Plant::Fire (Plant.cpp:4662-4666) -- the snow pea's puff, 8 px in and
    // 13 px down from the muzzle
    let mut board = lawn(1);
    let mut pea = pvz_core::plant::Plant::new(SeedType::SeedSnowpea, 0, 2, 240, 80);
    pea.state = pvz_core::plant::PlantState::Ready;
    let index = board.plants.alloc(pea).unwrap().index() as usize;
    board.base.main_counter = 0;
    board.pending_particles.clear();
    let mut zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 0, 0, false);
    // a fresh zombie spawns off-board (mX ~780, body at +36 = 816 > 800) and
    // EffectedByDamage rejects it (Zombie.cpp:8151), so walk it in
    zombie.pos_x = 700.0;
    let _ = board.zombies.alloc(zombie);

    // drive the plant until it fires
    let mut puffed = None;
    for _ in 0..200 {
        let mut plant = board.plants.get_at(index as u32).cloned().unwrap();
        plant.update(&mut board);
        board
            .plants
            .get_at_mut(index as u32)
            .map(|slot| *slot = plant);
        if let Some(r) = board
            .pending_particles
            .iter()
            .find(|r| r.effect == ParticleEffect::ParticleSnowpeaPuff)
        {
            puffed = Some(*r);
            break;
        }
    }
    assert!(puffed.is_some(), "the snow pea puffs when it fires");
}

#[test]
fn the_instant_plants_leave_their_blast_particles() {
    use pvz_core::enums::ParticleEffect;
    use pvz_core::plant::{Plant, PlantState};
    // ref: Plant::DoSpecial (Plant.cpp:4316 / 4366 / 4381) -- the cherry bomb's
    // Powie, the ice-shroom's trap and the potato mine's blast
    let cases = [
        (SeedType::SeedCherrybomb, ParticleEffect::ParticlePowie),
        (SeedType::SeedIceshroom, ParticleEffect::ParticleIceTrap),
        (SeedType::SeedDoomshroom, ParticleEffect::ParticleDoom),
        (SeedType::SeedPotatomine, ParticleEffect::ParticlePotatoMine),
    ];
    for (seed, expected) in cases {
        let mut board = lawn(1);
        board.pending_particles.clear();
        let mut plant = Plant::new(seed, 2, 3, 320, 280);
        plant.state = PlantState::Ready;
        plant.do_special(&mut board);
        assert!(
            board.pending_particles.iter().any(|r| r.effect == expected),
            "{seed:?} leaves {expected:?}, got {:?}",
            board.pending_particles
        );
        assert!(plant.dead, "{seed:?} is consumed");
    }
}

#[test]
fn a_planted_potato_mine_arms_and_kills_the_zombie_on_it() {
    // ref: Plant.cpp:337-355 + 1145-1195 -- a mine planted during play is
    // buried for 1500 ticks, rises for 106 and then blows up the first zombie
    // that reaches it. Before this the mine was planted already rising and
    // never armed, so zombies strolled over it.
    use pvz_core::plant::{PlantState, POTATO_ARM_DELAY, POTATO_RISE_TICKS};

    let mut board = lawn(1);
    let index = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPotatomine,
        SeedType::SeedNone,
    )
    .expect("the mine is planted");
    let planted = board.plants.get_at(index as u32).expect("it is there");
    assert_eq!(planted.state, PlantState::Notready, "the mine starts buried");
    assert_eq!(planted.state_countdown, POTATO_ARM_DELAY);
    let mine_x = planted.x;
    let row = planted.row;

    // a clean lawn: the mine rises and arms with nothing to shoot at
    for _ in 0..POTATO_ARM_DELAY + POTATO_RISE_TICKS + 2 {
        board.update(true);
    }
    let armed = board
        .plants
        .get_at(index as u32)
        .expect("it is still there");
    assert_eq!(armed.state, PlantState::PotatoArmed);
    assert!(!armed.dead);

    // a zombie walking onto the armed mine is caught by its blast
    let mut zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, row, 0, false);
    // the mine's 55-px attack rect reaches a body rect 36 px right of pos, so
    // the zombie has to be within ~19 px of the mine to be caught
    zombie.pos_x = mine_x as f32 + 10.0;
    let zombie_index = board.zombies.alloc(zombie).expect("it is added").index() as usize;
    board.base.plants_eaten = 0;
    board.update(true);

    assert!(
        board
            .plants
            .get_at(index as u32)
            .map(|p| p.dead)
            .unwrap_or(false),
        "the mine went off"
    );
    let zombie = board
        .zombies
        .get_at(zombie_index as u32)
        .expect("it is there");
    // ref: Board.cpp:9316 + Zombie.cpp:8935-8942 -- the mine passes the
    // damage with `18U` (DAMAGE_HITS_SHIELD_AND_BODY | DAMAGE_DOESNT_LEAVE_BODY),
    // so PlayDeathAnim calls DieNoLoot: the zombie is gone the same frame
    // instead of playing `anim_death` and fading out.
    assert!(zombie.dead, "the blast removes the zombie outright");
    assert_ne!(
        zombie.zombie_phase,
        pvz_core::enums::ZombiePhase::PhaseZombieDying,
        "a blasted zombie never enters the dying (fall-over) phase"
    );
    assert_eq!(zombie.zombie_fade, -1, "and it never fades, it is just gone");
    assert_eq!(board.base.plants_eaten, 0, "the zombie never got a bite in");
}

#[test]
fn the_ice_shroom_freezes_the_lawn() {
    use pvz_core::enums::ZombiePhase;
    use pvz_core::plant::{Plant, PlantState};
    // ref: Plant::IceZombies (Plant.cpp:4203-4214) + HitIceTrap (Zombie.cpp:
    // 8385-8422) -- every live zombie is chilled and trapped
    let mut board = lawn(1);
    let zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 2, 0, false);
    let _ = board.zombies.alloc(zombie);
    let mut plant = Plant::new(SeedType::SeedIceshroom, 2, 3, 320, 280);
    plant.state = PlantState::Ready;
    plant.do_special(&mut board);
    let zombie = board.zombies.get_at(0).expect("the zombie is there");
    assert!(zombie.chilled_counter > 0, "the zombie is chilled");
    assert!(zombie.ice_trap_counter > 0, "and trapped in ice");
    let _ = ZombiePhase::PhaseZombieNormal;
}

#[test]
fn an_awake_ice_shroom_arms_and_freezes_after_a_hundred_ticks() {
    use pvz_core::enums::ParticleEffect;
    use pvz_core::plant::PlantState;
    // ref: Plant::UpdateIceShroom (Plant.cpp:1603-1610) + UpdateAbilities
    // (2557, 2582-2589) + DoSpecial (4362-4369) + IceZombies (4203-4224).
    let mut board = lawn(1);
    board.stage.is_night = true; // a nocturnal ice-shroom stays awake at night
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedIceshroom,
        SeedType::SeedNone,
    )
    .expect("the ice-shroom planted");
    let zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 2, 0, false);
    let zombie_index = board.zombies.alloc(zombie).expect("zombie").index() as usize;

    board.update(true);
    {
        let plant = board.plants.get_at(plant_index as u32).expect("planted");
        assert_eq!(plant.state, PlantState::DoingSpecial);
        // UpdateIceShroom sets 100 and the shared countdown ticks once on the
        // same update (2557 -> 2582), exactly like the C++.
        assert_eq!(plant.do_special_countdown, 99, "a 100-tick fuse is armed");
        assert!(!plant.dead);
    }
    assert_eq!(
        board
            .zombies
            .get_at(zombie_index as u32)
            .expect("zombie")
            .chilled_counter,
        0,
        "the freeze has not fired yet"
    );

    for _ in 0..99 {
        board.update(true);
    }
    assert!(
        board
            .plants
            .get_at(plant_index as u32)
            .map(|p| p.dead)
            .unwrap_or(true),
        "the ice-shroom removes itself"
    );
    let zombie = board.zombies.get_at(zombie_index as u32).expect("zombie");
    // The plant array ticks before the zombie array in the same board update,
    // so the newly frozen zombie ticks its counters once before we look.
    assert_eq!(zombie.chilled_counter, 1999, "hit by ApplyChill(true)");
    assert!(
        (399..=599).contains(&zombie.ice_trap_counter),
        "a fresh zombie is trapped for 400..=600, minus this tick"
    );
    assert_eq!(
        board.base.ice_trap_counter, 300,
        "the lawn-freeze counter starts"
    );
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleIceTrap));
    assert!(
        board.pending_sounds.contains(&"FOLEY_FROZEN"),
        "the freeze plays the frozen foley"
    );
}

#[test]
fn a_sleeping_ice_shroom_waits_for_the_coffee_bean() {
    use pvz_core::plant::PlantState;
    // ref: PlantInitialize (186-187) sleeps a nocturnal plant in daylight;
    // UpdateAbilities returns early while asleep (2541-2542), so UpdateIceShroom
    // never arms; the wake-up counter wakes it and that tick arms the fuse.
    let mut board = lawn(1);
    let plant_index = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedIceshroom,
        SeedType::SeedNone,
    )
    .expect("the ice-shroom planted");
    assert!(
        board
            .plants
            .get_at(plant_index as u32)
            .expect("planted")
            .is_asleep,
        "daylight puts the ice-shroom to sleep"
    );
    for _ in 0..20 {
        board.update(true);
    }
    {
        let plant = board.plants.get_at(plant_index as u32).expect("planted");
        assert_eq!(plant.do_special_countdown, 0, "asleep: no fuse");
        assert!(!plant.dead);
    }
    board
        .plants
        .get_at_mut(plant_index as u32)
        .expect("planted")
        .wake_up_counter = 1;
    board.update(true);
    {
        let plant = board.plants.get_at(plant_index as u32).expect("planted");
        assert!(!plant.is_asleep, "the wake-up counter woke it");
        assert_eq!(plant.state, PlantState::DoingSpecial);
        assert_eq!(plant.do_special_countdown, 99);
    }
    for _ in 0..99 {
        board.update(true);
    }
    assert!(
        board
            .plants
            .get_at(plant_index as u32)
            .map(|p| p.dead)
            .unwrap_or(true),
        "the woken ice-shroom fires its fuse"
    );
}

#[test]
fn an_awake_doom_shroom_explodes_after_a_hundred_ticks_and_leaves_a_crater() {
    use pvz_core::enums::{GridItemType, ParticleEffect};
    use pvz_core::plant::{Plant, PlantState};
    // ref: UpdateDoomShroom (1583-1601) + DoSpecial (4322-4334) +
    // UpdateGridItems (9261-9271).
    let mut board = lawn(1);
    board.stage.is_night = true; // a nocturnal doom shroom stays awake at night
    let plant_index = add_plant(&mut board, 2, 2, SeedType::SeedDoomshroom, SeedType::SeedNone)
        .expect("the doom shroom planted");
    let (plant_x, plant_col, row) = {
        let p = board.plants.get_at(plant_index as u32).expect("planted");
        (p.x + p.width / 2, p.plant_col, p.row)
    };
    let same_square = board
        .plants
        .alloc(Plant::new(SeedType::SeedSunflower, row, plant_col, 1, 1))
        .expect("same square")
        .index();
    let other_square = board
        .plants
        .alloc(Plant::new(SeedType::SeedSunflower, row, plant_col + 2, 1, 1))
        .expect("other square")
        .index();

    let near;
    let two_rows_away;
    let far;
    {
        let add_at = |board: &mut Board, r: i32, x: f32| -> usize {
            let mut z = pvz_core::gameplay::initialize_zombie(
                board,
                ZombieType::ZombieNormal,
                r,
                1,
                false,
            );
            z.pos_x = x;
            board.zombies.alloc(z).expect("zombie").index() as usize
        };
        near = add_at(&mut board, row, plant_x as f32 - 10.0);
        two_rows_away = add_at(&mut board, row - 2, plant_x as f32 - 10.0);
        far = add_at(&mut board, row, plant_x as f32 + 420.0);
    }

    board.update(true);
    {
        let plant = board.plants.get_at(plant_index as u32).expect("planted");
        assert_eq!(plant.state, PlantState::DoingSpecial);
        // UpdateDoomShroom sets 100 and the shared countdown ticks once on the
        // same update (2556 -> 2582-2589).
        assert_eq!(plant.do_special_countdown, 99, "a 100-tick fuse is armed");
        assert!(!plant.dead);
    }
    assert!(board.pending_sounds.contains(&"FOLEY_REVERSE_EXPLOSION"));
    assert!(!board.pending_sounds.contains(&"SOUND_DOOMSHROOM"), "the blast waits for its fuse");

    for _ in 0..99 {
        board.update(true);
    }
    assert!(
        board
            .plants
            .get_at(plant_index as u32)
            .map(|p| p.dead)
            .unwrap_or(true),
        "the doom shroom removes itself"
    );
    assert!(board.pending_sounds.contains(&"SOUND_DOOMSHROOM"));
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleDoom));
    assert!(
        board
            .zombies
            .get_at(near as u32)
            .map(|z| z.dead)
            .unwrap_or(true),
        "the zombie in the blast is killed"
    );
    assert!(
        board
            .zombies
            .get_at(two_rows_away as u32)
            .map(|z| z.dead)
            .unwrap_or(true),
        "the three-row band reaches two rows away"
    );
    assert!(
        board
            .zombies
            .get_at(far as u32)
            .map(|z| !z.dead)
            .unwrap_or(false),
        "the zombie outside the 250 px radius survives"
    );
    assert!(
        board
            .plants
            .get_at(same_square)
            .map(|p| p.dead)
            .unwrap_or(true),
        "KillAllPlantsNearDoom kills the same-square plant"
    );
    assert!(
        board
            .plants
            .get_at(other_square)
            .map(|p| !p.dead)
            .unwrap_or(false),
        "a plant on another square survives"
    );

    let crater = board
        .grid_item_at_type(GridItemType::GriditemCrater, plant_col, row)
        .expect("the blast leaves a crater on the plant's square");
    let crater_index = crater.index();
    assert_eq!(
        board.grid_items.get_at(crater_index).expect("crater").grid_item_counter,
        18000
    );
    assert_eq!(
        board.can_plant_at(plant_col, row, SeedType::SeedSunflower),
        PlantingReason::PlantingNotOnCrater,
        "a crater blocks planting"
    );

    // the crater counter ticks only while the level is playing and removes the
    // item at zero (Board.cpp:9261-9271)
    board
        .grid_items
        .get_at_mut(crater_index)
        .expect("crater")
        .grid_item_counter = 2;
    board.update(false);
    assert_eq!(
        board.grid_items.get_at(crater_index).expect("crater").grid_item_counter,
        2,
        "not playing: the crater counter freezes"
    );
    board.update(true);
    assert_eq!(
        board.grid_items.get_at(crater_index).expect("crater").grid_item_counter,
        1
    );
    board.update(true);
    assert!(
        board
            .grid_items
            .get_at(crater_index)
            .map(|c| c.dead)
            .unwrap_or(true),
        "counter 0 removes the crater"
    );
}

#[test]
fn a_sleeping_doom_shroom_waits_for_the_coffee_bean() {
    use pvz_core::plant::PlantState;
    // ref: UpdateDoomShroom (1585) -- asleep keeps the fuse unlit; the
    // wake-up counter wakes it and that tick arms the 100-tick fuse.
    let mut board = lawn(1);
    let plant_index = add_plant(&mut board, 2, 2, SeedType::SeedDoomshroom, SeedType::SeedNone)
        .expect("the doom shroom planted");
    assert!(
        board
            .plants
            .get_at(plant_index as u32)
            .expect("planted")
            .is_asleep,
        "daylight puts the doom shroom to sleep"
    );
    for _ in 0..20 {
        board.update(true);
    }
    {
        let plant = board.plants.get_at(plant_index as u32).expect("planted");
        assert_eq!(plant.do_special_countdown, 0, "asleep: no fuse");
        assert!(!plant.dead);
    }
    board
        .plants
        .get_at_mut(plant_index as u32)
        .expect("planted")
        .wake_up_counter = 1;
    board.update(true);
    let plant = board.plants.get_at(plant_index as u32).expect("planted");
    assert!(!plant.is_asleep, "the wake-up counter woke it");
    assert_eq!(plant.state, PlantState::DoingSpecial);
    assert_eq!(plant.do_special_countdown, 99);
    assert!(board.pending_sounds.contains(&"FOLEY_REVERSE_EXPLOSION"));
}

#[test]
fn a_jalapeno_strips_a_frozen_gargantuars_cold_effects() {
    use pvz_core::plant::{Plant, PlantState};
    // ref: Plant::BurnRow (Plant.cpp:4236) calls RemoveColdEffects before
    // ApplyBurn. A gargantuar (3000 health) takes the 1800-damage branch of
    // ApplyBurn instead of the instant kill, so without the explicit strip it
    // would stay chilled and ice-trapped after the fire.
    let mut board = lawn(1);
    let zombie = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieGargantuar,
        2,
        0,
        false,
    );
    let zombie_index = board.zombies.alloc(zombie).expect("zombie").index() as usize;
    {
        let slot = board
            .zombies
            .get_at_mut(zombie_index as u32)
            .expect("zombie");
        slot.row = 2;
        // on the lawn: EffectedByDamage rejects a zombie past the right edge
        slot.pos_x = 300.0;
        slot.chilled_counter = 2000;
        slot.ice_trap_counter = 500;
    }
    let mut plant = Plant::new(SeedType::SeedJalapeno, 2, 2, 320, 120);
    plant.state = PlantState::Ready;
    plant.do_special(&mut board);
    let zombie = board.zombies.get_at(zombie_index as u32).expect("zombie");
    assert!(!zombie.is_dead_or_dying(), "the 1800 hit does not kill it");
    assert_eq!(zombie.chilled_counter, 0, "the chill is gone");
    assert_eq!(zombie.ice_trap_counter, 0, "the ice block is gone");
}

// =====================================================================
// Chew foley
// =====================================================================

#[test]
fn the_chew_foley_follows_the_plant_being_chewed() {
    // ref: AnimateChewSound (4823-4877)
    use pvz_core::gameplay::zombie_chew_sound;

    let mut board = lawn(1);
    let plant_index = add_plant(&mut board, 2, 2, SeedType::SeedPeashooter, SeedType::SeedNone)
        .expect("planted");
    let zombie_index = add_chewing_zombie(&mut board, plant_index, 0);
    let zombie = board
        .zombies
        .get_at(zombie_index as u32)
        .expect("zombie")
        .clone();
    assert_eq!(zombie_chew_sound(&board, &zombie), Some("FOLEY_CHOMP"));

    // ref: 4854-4864 -- the hard-shelled plants get the softer chomp
    for seed in [
        SeedType::SeedWallnut,
        SeedType::SeedTallnut,
        SeedType::SeedPumpkinshell,
    ] {
        let mut board = lawn(1);
        let plant_index = add_plant(&mut board, 2, 2, seed, SeedType::SeedNone).expect("planted");
        let zombie_index = add_chewing_zombie(&mut board, plant_index, 0);
        let zombie = board
            .zombies
            .get_at(zombie_index as u32)
            .expect("zombie")
            .clone();
        assert_eq!(
            zombie_chew_sound(&board, &zombie),
            Some("FOLEY_CHOMP_SOFT"),
            "{seed:?}"
        );
    }
}

#[test]
fn a_chewing_zombie_without_food_still_chomps() {
    // ref: 4866-4876 -- nothing in reach: a hypnotised zombie chews softly
    use pvz_core::gameplay::zombie_chew_sound;

    let mut board = lawn(1);
    let mut zombie = pvz_core::gameplay::initialize_zombie(
        &mut board,
        ZombieType::ZombieNormal,
        2,
        0,
        false,
    );
    zombie.pos_x = 400.0;
    assert_eq!(zombie_chew_sound(&board, &zombie), Some("FOLEY_CHOMP"));
    zombie.mind_controlled = true;
    assert_eq!(zombie_chew_sound(&board, &zombie), Some("FOLEY_CHOMP_SOFT"));
}

#[test]
fn an_awake_hypnoshroom_chew_is_left_to_the_floop_trigger() {
    // ref: 4825-4843 -- the snorkel surfacing and an awake hypno-shroom do not
    // play the ordinary chomp here
    use pvz_core::enums::ZombiePhase;
    use pvz_core::gameplay::zombie_chew_sound;

    let mut board = lawn(6);
    let plant_index = add_plant(&mut board, 2, 2, SeedType::SeedHypnoshroom, SeedType::SeedNone)
        .expect("planted");
    board
        .plants
        .get_at_mut(plant_index as u32)
        .unwrap()
        .is_asleep = false;
    let zombie_index = add_chewing_zombie(&mut board, plant_index, 0);
    let mut zombie = board
        .zombies
        .get_at(zombie_index as u32)
        .unwrap()
        .clone();
    assert_eq!(zombie_chew_sound(&board, &zombie), None);
    zombie.zombie_phase = ZombiePhase::PhaseSnorkelUpToEat;
    assert_eq!(zombie_chew_sound(&board, &zombie), None);
}

// =====================================================================
// Huge wave / final wave
// =====================================================================

/// A board with real wave plans so spawning a wave is safe.
fn wave_board(level: i32) -> Board {
    let mut board = lawn(level);
    init_zombie_waves(&mut board, &wave_facts(level));
    board
}

#[test]
fn a_flag_wave_raises_the_huge_wave_banner() {
    // ref: 5339-5346 -- ClearAdviceImmediately + DisplayAdviceAgain
    let mut board = wave_board(3);
    board.base.current_wave = board.base.num_waves - 1;
    board.base.zombie_countdown = 6;
    let mut events = Vec::new();
    let effects = update_zombie_spawning(&mut board, &mut events);
    assert_eq!(board.base.huge_wave_countdown, 750);
    assert_eq!(
        effects,
        vec![
            TutorialEffect::ClearAdvice,
            TutorialEffect::Advice {
                label: "[ADVICE_HUGE_WAVE]",
                style: MessageStyle::MessageStyleHugeWave,
            }
        ]
    );
    assert_eq!(board.base.help_index, AdviceType::AdviceHugeWave);
}

#[test]
fn display_advice_again_rearms_the_huge_wave_banner() {
    // ref: 1932-1938 -- DisplayAdviceAgain clears mHelpDisplayed first
    let mut board = wave_board(3);
    board.base.current_wave = board.base.num_waves - 1;
    board.base.help_displayed[AdviceType::AdviceHugeWave as usize] = true;
    board.base.zombie_countdown = 6;
    let mut events = Vec::new();
    let effects = update_zombie_spawning(&mut board, &mut events);
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            TutorialEffect::Advice {
                style: MessageStyle::MessageStyleHugeWave,
                ..
            }
        )),
        "the banner must show again even when mHelpDisplayed was set, got {effects:?}"
    );
}

#[test]
fn the_huge_wave_warning_plays_the_huge_wave_sample() {
    // ref: 5278-5281 -- 725 ticks in, SOUND_HUGE_WAVE; the wave clock keeps
    // running on that tick (the C++ only returns in the else branch)
    let mut board = wave_board(3);
    board.base.current_wave = 0;
    board.base.huge_wave_countdown = 726;
    board.base.zombie_countdown = 100;
    board.base.zombie_countdown_start = 100;
    let mut events = Vec::new();
    update_zombie_spawning(&mut board, &mut events);
    assert_eq!(board.base.huge_wave_countdown, 725);
    assert!(events.contains(&GameEvent::HugeWave));
    assert!(
        !events.contains(&GameEvent::FlagWave),
        "the huge-wave warning is SOUND_HUGE_WAVE, not the siren: {events:?}"
    );
    assert_eq!(
        board.base.zombie_countdown, 99,
        "the wave clock keeps ticking at 725"
    );
}

#[test]
fn the_huge_wave_warning_clears_and_final_wave_banner_spawns() {
    // ref: 5267-5275 + 5214-5222
    let mut board = wave_board(3);
    board.base.current_wave = board.base.num_waves - 1;
    board.base.huge_wave_countdown = 1;
    board.base.help_index = AdviceType::AdviceHugeWave;
    board.base.help_displayed[AdviceType::AdviceHugeWave as usize] = true;
    let mut events = Vec::new();
    let effects = update_zombie_spawning(&mut board, &mut events);
    assert!(effects.contains(&TutorialEffect::ClearAdvice));
    assert!(
        events.contains(&GameEvent::FinalWaveBanner),
        "the last wave shows the FINAL WAVE banner: {events:?}"
    );
    assert_eq!(
        board.base.final_wave_sound_counter, 60,
        "the fanfare is delayed 60 ticks"
    );
}

#[test]
fn the_final_wave_fanfare_plays_when_the_delay_runs_out() {
    // ref: 5240-5247 -- mFinalWaveSoundCounter counts down to SOUND_FINALWAVE
    let mut board = wave_board(3);
    board.base.current_wave = board.base.num_waves;
    board.base.final_wave_sound_counter = 1;
    let mut events = Vec::new();
    update_zombie_spawning(&mut board, &mut events);
    assert_eq!(events, vec![GameEvent::FinalWave]);
}

#[test]
fn torchwood_turns_a_passing_pea_into_a_fireball() {
    // ref: Plant::UpdateTorchwood (Plant.cpp:1377-1402) +
    // Projectile::PeaAboutToHitTorchwood (Projectile.cpp:196-222)
    use pvz_core::enums::{ProjectileMotion, ProjectileType};
    use pvz_core::projectile::{Projectile, ProjectileBoard};

    let mut board = lawn(1);
    let index = add_plant(
        &mut board,
        3,
        0,
        SeedType::SeedTorchwood,
        SeedType::SeedNone,
    )
    .expect("the torchwood is planted");
    let torch = board
        .plants
        .get_at(index as u32)
        .cloned()
        .expect("it is there");
    // a pea just inside the 30-px strip (x+50..x+80); its own rect reaches
    // 25 px further right, so the clip test (x+40, overlap > 10) also holds.
    let x = torch.x + 25;
    let mut pea = Projectile::new(
        ProjectileType::ProjectilePea,
        ProjectileMotion::MotionStraight,
        torch.row,
        x as f32,
        100.0,
    );
    pea.x = x;
    pea.y = 100;
    let pid = board.projectiles.alloc(pea).unwrap().index();

    // a pea about to reach the torchwood skips zombie collision (clip trick)
    let about = board.projectiles.get_at(pid).cloned().unwrap();
    assert!(board.pea_about_to_hit_torchwood(&about));

    board.update(true);

    let converted = board
        .projectiles
        .get_at(pid)
        .expect("the projectile is still alive");
    assert_eq!(
        converted.projectile_type,
        ProjectileType::ProjectileFireball
    );
    assert_eq!(converted.hit_torchwood_grid_x, torch.plant_col);
    assert!(
        !board.pea_about_to_hit_torchwood(converted),
        "a fireball no longer skips zombie collision"
    );
    assert!(board.pending_sounds.contains(&"FOLEY_FIREPEA"));
}
