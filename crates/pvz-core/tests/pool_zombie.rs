//! The pool-level zombie logic: walking into and out of the water, the pool
//! height transitions and the freeze interactions.
//!
//! ref: Zombie::CheckForPool (Zombie.cpp:6920-6960), Zombie::UpdateZombiePool
//! (3262-3294), Zombie::PoolSplash (6897-6918) and ZombieTypeCanGoInPool
//! (8277-8291).

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, GameMode, HelmType, ParticleEffect, PlantRowType, SeedType, ShieldType,
    ZombieHeight, ZombiePhase, ZombieType,
};
use pvz_core::level_init::{init_level, InitLevelFacts};

fn pool_board(level: i32) -> Board {
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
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

fn zombie(x: f32, row: i32, pos_y: f32) -> pvz_core::zombie::Zombie {
    pvz_core::zombie::Zombie {
        zombie_type: ZombieType::ZombieNormal,
        zombie_phase: ZombiePhase::PhaseZombieNormal,
        zombie_height: ZombieHeight::HeightZombieNormal,
        pos_x: x,
        pos_y,
        vel_x: 0.25,
        vel_z: 0.0,
        row,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: false,
        has_head: true,
        has_arm: true,
        has_object: false,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 200,
        body_max_health: 200,
        helm_type: HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: ShieldType::ShieldtypeNone,
        shield_health: 0,
        shield_max_health: 0,
        flying_health: 0,
        flying_max_health: 0,
        just_got_shot_counter: 0,
        shield_just_got_shot_counter: 0,
        shield_recoil_counter: 0,
        chilled_counter: 0,
        buttered_counter: 0,
        ice_trap_counter: 0,
        blowing_away: false,
        target_col: -1,
        related_zombie_id: 0,
        width: 40,
        height: 40,
        render_order: 0,
        zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
        zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
        from_wave: 0,
        zombie_age: 0,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        dropped_loot: false,
        zombie_fade: -1,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        groan_counter: 0,
        variant: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
    }
}

/// First pool square that leaves room for both body probes in front.
fn first_pool_square(board: &Board) -> (i32, i32) {
    for row in 0..6 {
        for col in 0..9 {
            if board.is_pool_square(col, row) {
                let x = board.grid_to_pixel_x(col) as f32 + 20.0;
                if x as i32 + 75 < 680 {
                    return (col, row);
                }
            }
        }
    }
    panic!("the level has a pool square");
}

#[test]
fn the_pool_allowed_zombie_types_match_the_cpp_table() {
    use pvz_core::level_init::zombie_type_can_go_in_pool;
    for allowed in [
        ZombieType::ZombieNormal,
        ZombieType::ZombieTrafficCone,
        ZombieType::ZombiePail,
        ZombieType::ZombieFlag,
        ZombieType::ZombieSnorkel,
        ZombieType::ZombieDolphinRider,
        ZombieType::ZombiePeaHead,
        ZombieType::ZombieWallnutHead,
        ZombieType::ZombieJalapenoHead,
        ZombieType::ZombieGatlingHead,
        ZombieType::ZombieTallnutHead,
    ] {
        assert!(zombie_type_can_go_in_pool(allowed), "{allowed:?} may enter the pool");
    }
    for denied in [
        ZombieType::ZombieDuckyTube,
        ZombieType::ZombieZamboni,
        ZombieType::ZombieBobsled,
        ZombieType::ZombieGargantuar,
        ZombieType::ZombieBungee,
    ] {
        assert!(!zombie_type_can_go_in_pool(denied), "{denied:?} stays out of the pool");
    }
}

#[test]
fn a_walking_zombie_enters_the_pool_sinks_and_splashes() {
    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    assert_eq!(board.plant_row(row), PlantRowType::PlantrowPool);
    let pos_x = board.grid_to_pixel_x(col) as f32 + 20.0;
    let pos_y = board.pos_y_based_on_row(pos_x, row);
    let index = board.zombies.alloc(zombie(pos_x, row, pos_y)).expect("zombie").index() as usize;
    board.pending_particles.clear();
    board.pending_sounds.clear();

    // ref: CheckForPool 6940-6952 -- the first tick inside the pool starts the
    // sink and plays the pool-in splash
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert!(z.in_pool, "the zombie is in the pool");
    assert_eq!(z.zombie_height, ZombieHeight::HeightInToPool);
    let splash = board
        .pending_particles
        .iter()
        .find(|request| request.effect == ParticleEffect::ParticlePlantingPool)
        .expect("the pool splash particle is queued");
    // ref: PoolSplash 6907-6908 -- the particle sits +60/+120 of mX/mY; mY is
    // the C++ row line, 30 px above the port's pos_y for a normal zombie
    let m_x = z.pos_x as i32;
    let m_y = (z.pos_y + pvz_core::zombie::row_y_anchor(z.zombie_type)) as i32;
    assert_eq!(splash.x, m_x as f32 + 60.0);
    assert_eq!(splash.y, m_y as f32 + 120.0);
    assert_eq!(splash.render_order, z.render_order + 1);
    assert!(board.pending_sounds.contains(&"FOLEY_ZOMBIESPLASH"));

    // ref: UpdateZombiePool 3279-3288 -- the altitude falls 1 px a tick to
    // -40 (scale 1) and then returns to the normal height (40 ticks after
    // the entry tick)
    for _ in 0..40 {
        board.update(true);
    }
    let sinking = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(sinking.altitude, -40.0);
    assert_eq!(sinking.zombie_height, ZombieHeight::HeightZombieNormal);
    assert!(sinking.in_pool, "still swimming");
    // the sink only splashed once
    let splashes = board
        .pending_particles
        .iter()
        .filter(|request| request.effect == ParticleEffect::ParticlePlantingPool)
        .count();
    assert_eq!(splashes, 1, "no repeated splash while sinking");
}

#[test]
fn a_zombie_leaving_the_pool_rises_and_clears_in_pool() {
    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    let pos_x = board.grid_to_pixel_x(col) as f32 + 20.0;
    let pos_y = board.pos_y_based_on_row(pos_x, row);
    let mut swimmer = zombie(pos_x, row, pos_y);
    swimmer.in_pool = true;
    swimmer.altitude = -40.0;
    let index = board.zombies.alloc(swimmer).expect("zombie").index() as usize;
    // past the pool's right end (x >= 680) the two probes are off the pool
    board.zombies.get_at_mut(index as u32).unwrap().pos_x = 700.0;
    board.pending_particles.clear();
    board.pending_sounds.clear();

    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_height, ZombieHeight::HeightOutOfPool);
    assert!(z.in_pool, "in_pool clears only when the body is back at altitude 0");
    assert!(
        board.pending_sounds.contains(&"FOLEY_PLANT_WATER"),
        "the out-of-pool splash uses the plant-water foley (6896/6916)"
    );
    assert!(board
        .pending_particles
        .iter()
        .any(|request| request.effect == ParticleEffect::ParticlePlantingPool));

    // ref: UpdateZombiePool 3264-3277 -- rise 1 px a tick, then clear in_pool
    for _ in 0..45 {
        board.update(true);
    }
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.altitude, 0.0);
    assert_eq!(z.zombie_height, ZombieHeight::HeightZombieNormal);
    assert!(!z.in_pool, "the zombie is back on land");
}

#[test]
fn walking_into_a_frozen_pool_traps_the_zombie_in_ice_instead_of_splashing() {
    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    let pos_x = board.grid_to_pixel_x(col) as f32 + 20.0;
    let pos_y = board.pos_y_based_on_row(pos_x, row);
    let index = board.zombies.alloc(zombie(pos_x, row, pos_y)).expect("zombie").index() as usize;
    board.base.ice_trap_counter = 100;
    board.pending_particles.clear();
    board.pending_sounds.clear();

    // ref: CheckForPool 6942-6945
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert!(!z.in_pool, "it never enters the water");
    assert_eq!(z.zombie_height, ZombieHeight::HeightZombieNormal);
    assert!(z.ice_trap_counter > 0, "it is ice-trapped");
    assert!(z.chilled_counter >= 2000, "apply_chill(true) sets the 2000-tick chill");
    assert!(
        !board
            .pending_particles
            .iter()
            .any(|request| request.effect == ParticleEffect::ParticlePlantingPool),
        "no splash"
    );
    assert!(board.pending_sounds.contains(&"FOLEY_FROZEN"));
}

#[test]
fn non_pool_zombies_never_enter_the_pool() {
    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    let pos_x = board.grid_to_pixel_x(col) as f32 + 20.0;
    let pos_y = board.pos_y_based_on_row(pos_x, row);
    let mut bungee = zombie(pos_x, row, pos_y);
    bungee.zombie_type = ZombieType::ZombieBungee;
    let index = board.zombies.alloc(bungee).expect("zombie").index() as usize;
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert!(!z.in_pool);
    assert_eq!(z.zombie_height, ZombieHeight::HeightZombieNormal);
}

fn typed_zombie(
    zombie_type: ZombieType,
    phase: ZombiePhase,
    x: f32,
    row: i32,
    pos_y: f32,
) -> pvz_core::zombie::Zombie {
    let mut z = zombie(x, row, pos_y);
    z.zombie_type = zombie_type;
    z.zombie_phase = phase;
    z
}

fn has_pool_particle(board: &Board) -> bool {
    board
        .pending_particles
        .iter()
        .any(|request| request.effect == ParticleEffect::ParticlePlantingPool)
}

#[test]
fn a_dolphin_rider_jumps_in_rides_and_splashes() {
    use pvz_core::gameplay::DOLPHIN_INTO_POOL_TICKS;
    let mut board = pool_board(22);
    let (_, row) = first_pool_square(&board);
    let pos_y = board.pos_y_based_on_row(705.0, row);
    let z = typed_zombie(
        ZombieType::ZombieDolphinRider,
        ZombiePhase::PhaseDolphinWalking,
        705.0,
        row,
        pos_y,
    );
    let index = board.zombies.alloc(z).expect("zombie").index() as usize;
    board.pending_particles.clear();
    board.pending_sounds.clear();

    // ref: UpdateZombieDolphinRider 1818-1825 -- the right-edge trigger
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDolphinIntoPool);
    assert_eq!(z.phase_counter, DOLPHIN_INTO_POOL_TICKS);

    // ref: 1829-1835 -- the 0.56 timed event splashes on elapsed tick 158
    for _ in 0..157 {
        board.update(true);
    }
    assert!(!has_pool_particle(&board), "no splash before the 0.56 event");
    let before = board.zombies.get_at(index as u32).unwrap().clone();
    board.update(true);
    assert!(has_pool_particle(&board), "the 0.56 splash particle fires");
    assert!(board.pending_sounds.contains(&"FOLEY_ZOMBIE_ENTERING_WATER"));
    // ref: 1831-1833 -- the splash reanim sits at (mX - 83, mY + 73), scale (1.2, 0.8);
    // the C++ mX is the integer anchor from before the position update
    assert_eq!(board.splash_reanims.len(), 1, "the 0.56 splash reanim is queued");
    let splash = board.splash_reanims[0].clone();
    let now = &before;
    let m_x = now.pos_x as i32 as f32;
    let m_y = (now.pos_y + pvz_core::zombie::row_y_anchor(now.zombie_type)) as i32 as f32;
    assert!((splash.x - (m_x - 83.0)).abs() < 0.01, "splash x {}", splash.x);
    assert!((splash.y - (m_y + 73.0)).abs() < 0.01, "splash y {}", splash.y);
    assert_eq!(splash.render_order, now.render_order + 1);
    assert_eq!((splash.scale_x, splash.scale_y), (1.2, 0.8));
    assert_eq!(
        board.zombies.get_at(index as u32).unwrap().zombie_phase,
        ZombiePhase::PhaseDolphinIntoPool
    );

    // ref: 1837-1844 -- the loop completes on tick 282: ride in the pool
    for _ in 0..(DOLPHIN_INTO_POOL_TICKS - 158) {
        board.update(true);
    }
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDolphinRiding);
    assert!(z.in_pool, "the rider is in the water");
    assert_eq!(z.zombie_attack_rect, pvz_core::rect::Rect::new(-29, 0, 70, 115));
}

#[test]
fn a_dolphin_rider_vaults_a_pool_plant_and_lands() {
    use pvz_core::gameplay::DOLPHIN_JUMP_TICKS;
    let mut board = pool_board(22);
    let (_, row) = first_pool_square(&board);
    let pos_y = board.pos_y_based_on_row(400.0, row);
    let mut z = typed_zombie(
        ZombieType::ZombieDolphinRider,
        ZombiePhase::PhaseDolphinRiding,
        400.0,
        row,
        pos_y,
    );
    z.in_pool = true;
    z.zombie_attack_rect = pvz_core::rect::Rect::new(-29, 0, 70, 115);
    let index = board.zombies.alloc(z).expect("zombie").index() as usize;
    let mut plant = pvz_core::plant::Plant::new(
        SeedType::SeedPeashooter,
        row,
        2,
        380,
        pos_y as i32,
    );
    plant.state = pvz_core::plant::PlantState::Ready;
    board.plants.alloc(plant).expect("plant");
    board.pending_particles.clear();
    board.pending_sounds.clear();

    // ref: 1860-1872 -- the plant in vault range starts the jump
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDolphinInJump);
    assert_eq!(z.phase_counter, DOLPHIN_JUMP_TICKS);
    assert!(board.pending_sounds.contains(&"FOLEY_DOLPHIN_BEFORE_JUMPING"));
    assert!(board.pending_sounds.contains(&"FOLEY_PLANT_WATER"));

    // ref: 1895-1902 -- the landing splash fires at 0.49 (tick 113)
    for _ in 0..112 {
        board.update(true);
    }
    assert!(!has_pool_particle(&board));
    let before = board.zombies.get_at(index as u32).unwrap().clone();
    board.update(true);
    assert!(has_pool_particle(&board));
    assert!(board.pending_sounds.contains(&"FOLEY_ZOMBIE_ENTERING_WATER"));
    // ref: 1897-1899 -- the landing splash reanim at (mX - 63, mY + 73)
    assert_eq!(board.splash_reanims.len(), 1);
    let splash = board.splash_reanims[0].clone();
    let now = &before;
    let m_x = now.pos_x as i32 as f32;
    let m_y = (now.pos_y + pvz_core::zombie::row_y_anchor(now.zombie_type)) as i32 as f32;
    assert!((splash.x - (m_x - 63.0)).abs() < 0.01, "splash x {}", splash.x);
    assert!((splash.y - (m_y + 73.0)).abs() < 0.01, "splash y {}", splash.y);
    assert_eq!((splash.scale_x, splash.scale_y), (1.2, 0.8));

    // ref: 1903-1916 -- the loop completes on tick 230 and lands in the pool
    for _ in 0..(DOLPHIN_JUMP_TICKS - 113) {
        board.update(true);
    }
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDolphinWalkingInPool);
    assert_eq!(z.altitude, 0.0);
    assert_eq!(z.zombie_attack_rect, pvz_core::rect::Rect::new(30, 0, 30, 115));
    assert_eq!(z.zombie_rect, pvz_core::rect::Rect::new(20, 0, 42, 115));
}

#[test]
fn a_snorkel_dives_swims_surfaces_and_eats() {
    use pvz_core::gameplay::{SNORKEL_INTO_POOL_TICKS, SNORKEL_UP_TO_EAT_TICKS};
    let mut board = pool_board(22);
    let (_, row) = first_pool_square(&board);
    let pos_y = board.pos_y_based_on_row(705.0, row);
    let z = typed_zombie(
        ZombieType::ZombieSnorkel,
        ZombiePhase::PhaseSnorkelWalking,
        705.0,
        row,
        pos_y,
    );
    let index = board.zombies.alloc(z).expect("zombie").index() as usize;
    board.pending_particles.clear();
    board.pending_sounds.clear();

    // ref: UpdateZombieSnorkel 1936-1944
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseSnorkelIntoPool);
    assert_eq!(z.phase_counter, SNORKEL_INTO_POOL_TICKS);
    assert_eq!(z.vel_x, 0.2);

    // ref: 1950-1956 -- the 0.83 splash is tick 99
    for _ in 0..98 {
        board.update(true);
    }
    assert!(!has_pool_particle(&board));
    let before = board.zombies.get_at(index as u32).unwrap().clone();
    board.update(true);
    assert!(has_pool_particle(&board));
    assert!(board.pending_sounds.contains(&"FOLEY_ZOMBIE_ENTERING_WATER"));
    // ref: 1952-1954 -- the splash reanim at (mX - 47, mY + 73)
    assert_eq!(board.splash_reanims.len(), 1);
    let splash = board.splash_reanims[0].clone();
    let now = &before;
    let m_x = now.pos_x as i32 as f32;
    let m_y = (now.pos_y + pvz_core::zombie::row_y_anchor(now.zombie_type)) as i32 as f32;
    assert!((splash.x - (m_x - 47.0)).abs() < 0.01, "splash x {}", splash.x);
    assert!((splash.y - (m_y + 73.0)).abs() < 0.01, "splash y {}", splash.y);
    assert_eq!((splash.scale_x, splash.scale_y), (1.2, 0.8));

    // ref: 1958-1963 -- the loop completes on tick 119 and the snorkel swims
    for _ in 0..(SNORKEL_INTO_POOL_TICKS - 99) {
        board.update(true);
    }
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseSnorkelWalkingInPool);
    assert!(z.in_pool);
    assert!((z.altitude - 10.0).abs() < 1e-3, "altitude ends at the curve top");

    // ref: 1971-1980 -- at the house end it surfaces
    board.zombies.get_at_mut(index as u32).unwrap().pos_x = 20.0;
    board.pending_particles.clear();
    board.pending_sounds.clear();
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseSnorkelWalking);
    assert_eq!(z.zombie_height, ZombieHeight::HeightOutOfPool);
    assert_eq!(z.altitude, -90.0);
    assert!(has_pool_particle(&board));
    assert!(board.pending_sounds.contains(&"FOLEY_PLANT_WATER"));
    // UpdateZombiePool 3264-3277 + 3267-3270: the snorkel rises 2 px a tick
    for _ in 0..45 {
        board.update(true);
    }
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.altitude, 0.0);
    assert_eq!(z.zombie_height, ZombieHeight::HeightZombieNormal);
    assert!(!z.in_pool);

    // ref: 1991-2028 -- eating surfaces the snorkel and dives back after
    {
        let slot = board.zombies.get_at_mut(index as u32).unwrap();
        slot.zombie_phase = ZombiePhase::PhaseSnorkelWalkingInPool;
        slot.in_pool = true;
        slot.altitude = 10.0;
        slot.pos_x = 400.0;
        slot.pos_y = pos_y;
        slot.is_eating = true;
    }
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseSnorkelUpToEat);
    for _ in 0..SNORKEL_UP_TO_EAT_TICKS {
        board.update(true);
    }
    assert_eq!(
        board.zombies.get_at(index as u32).unwrap().zombie_phase,
        ZombiePhase::PhaseSnorkelEatingInPool
    );
    board.zombies.get_at_mut(index as u32).unwrap().is_eating = false;
    board.update(true);
    assert_eq!(
        board.zombies.get_at(index as u32).unwrap().zombie_phase,
        ZombiePhase::PhaseSnorkelDownFromEat
    );
    for _ in 0..SNORKEL_UP_TO_EAT_TICKS {
        board.update(true);
    }
    assert_eq!(
        board.zombies.get_at(index as u32).unwrap().zombie_phase,
        ZombiePhase::PhaseSnorkelWalkingInPool
    );
}

#[test]
fn a_headless_snorkel_in_the_pool_dies() {
    let mut board = pool_board(22);
    let (_, row) = first_pool_square(&board);
    let pos_x = board.grid_to_pixel_x(2) as f32 + 20.0;
    let pos_y = board.pos_y_based_on_row(pos_x, row);
    let mut z = typed_zombie(
        ZombieType::ZombieSnorkel,
        ZombiePhase::PhaseSnorkelWalkingInPool,
        pos_x,
        row,
        pos_y,
    );
    z.in_pool = true;
    z.altitude = 10.0;
    z.has_head = false;
    let index = board.zombies.alloc(z).expect("zombie").index() as usize;
    // ref: 1967-1970 -- TakeDamage(1800, 9U)
    board.update(true);
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert!(z.is_dead_or_dying(), "the headless snorkel takes the death blow");
}

#[test]
fn pool_grave_seaweed_head_track_follows_the_helmet_type() {
    for (zombie_type, track, offset_x) in [
        (ZombieType::ZombieTrafficCone, "anim_cone", 37.0),
        (ZombieType::ZombiePail, "anim_bucket", 37.0),
        (ZombieType::ZombieNormal, "anim_head1", 30.0),
    ] {
        let mut board = pool_board(22);
        let (col, row) = first_pool_square(&board);
        let pos_y = board.pos_y_based_on_row(400.0, row);
        let mut z = zombie(400.0, row, pos_y);
        z.zombie_type = zombie_type;
        let zombie_index = board.zombies.alloc(z).expect("zombie").index() as usize;
        board.pending_particles.clear();
        pvz_core::gameplay::rise_zombie_from_grave(&mut board, zombie_index, col, row);
        let seaweed: Vec<_> = board
            .pending_particles
            .iter()
            .filter(|request| request.effect == ParticleEffect::ParticleZombieSeaweed)
            .collect();
        assert_eq!(seaweed.len(), 3, "{zombie_type:?}: three seaweed systems");
        let head = seaweed
            .iter()
            .find_map(|request| request.track)
            .filter(|t| t.track == track)
            .unwrap_or_else(|| panic!("{zombie_type:?}: expected head track {track}"));
        assert_eq!(head.offset_x, offset_x);
        assert_eq!(head.offset_y, 20.0);
        assert_eq!(head.zombie_index as usize, zombie_index);
        assert!(seaweed.iter().all(|request| request.track.is_some()), "no track-less seaweed");
    }
}

#[test]
fn a_land_zombie_does_not_bite_a_plant_in_the_pool() {
    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    let pos_x = board.grid_to_pixel_x(col) as f32 + 20.0;
    let pos_y = board.pos_y_based_on_row(pos_x, row);
    let z = zombie(pos_x, row, pos_y);
    let index = board.zombies.alloc(z).expect("zombie").index() as usize;
    let mut plant = pvz_core::plant::Plant::new(
        SeedType::SeedPeashooter,
        row,
        col,
        pos_x as i32 + 30,
        pos_y as i32,
    );
    plant.state = pvz_core::plant::PlantState::Ready;
    let plant_index = board.plants.alloc(plant).expect("plant").index();
    let mut events = Vec::new();
    // land zombie (in_pool false): CanTargetPlant 6351-6352 rejects the pool plant
    assert!(pvz_core::gameplay::zombie_eating(&mut board, index, &mut events).is_none());
    assert_eq!(board.plants.get_at(plant_index).unwrap().plant_health, 300);

    // a swimmer on the pool square can target it
    board.zombies.get_at_mut(index as u32).unwrap().in_pool = true;
    assert!(pvz_core::gameplay::zombie_eating(&mut board, index, &mut events).is_some());
    assert_eq!(board.plants.get_at(plant_index).unwrap().plant_health, 296);
}

#[test]
fn a_tangle_kelp_grabs_drags_under_and_takes_its_catch() {
    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    let pos_y = board.pos_y_based_on_row(400.0, row);
    let mut z = zombie(400.0, row, pos_y);
    z.in_pool = true;
    z.altitude = -40.0;
    let zombie_index = board.zombies.alloc(z).expect("zombie").index() as usize;
    let mut kelp = pvz_core::plant::Plant::new(SeedType::SeedTanglekelp, row, col, 380, pos_y as i32);
    kelp.state = pvz_core::plant::PlantState::Ready;
    let plant_index = board.plants.alloc(kelp).expect("kelp").index() as usize;
    board.pending_particles.clear();
    board.pending_sounds.clear();

    // ref: UpdateTanglekelp 1199-1230 -- the swimmer in reach is grabbed
    board.update(true);
    let plant = board.plants.get_at(plant_index as u32).expect("kelp").clone();
    assert_eq!(plant.state, pvz_core::plant::PlantState::TanglekelpGrabbing);
    assert_eq!(plant.state_countdown, 100);
    assert!(board.pending_sounds.contains(&"FOLEY_FLOOP"));
    assert!(has_pool_particle(&board), "the grab splashes (1207)");

    // ref: 1234-1242 -- countdown 50 drags the victim under
    board.pending_particles.clear();
    board.pending_sounds.clear();
    for _ in 0..50 {
        board.update(true);
    }
    let plant = board.plants.get_at(plant_index as u32).expect("kelp").clone();
    assert_eq!(plant.state_countdown, 50);
    let z = board.zombies.get_at(zombie_index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_height, ZombieHeight::HeightDraggedUnder);
    assert!(has_pool_particle(&board));

    // ref: 1244-1252 -- countdown 20 is the big splash
    board.pending_particles.clear();
    board.pending_sounds.clear();
    board.splash_reanims.clear();
    for _ in 0..30 {
        board.update(true);
    }
    let plant = board.plants.get_at(plant_index as u32).expect("kelp").clone();
    assert_eq!(plant.state_countdown, 20);
    assert!(has_pool_particle(&board));
    assert!(board.pending_sounds.contains(&"FOLEY_ZOMBIE_ENTERING_WATER"));
    // ref: 1247-1248 -- REANIM_SPLASH at (mX - 23, mY + 7), scaled 1.3
    assert_eq!(board.splash_reanims.len(), 1);
    let splash = &board.splash_reanims[0];
    assert_eq!((splash.x, splash.y), (380.0 - 23.0, pos_y + 7.0));
    assert_eq!((splash.scale_x, splash.scale_y), (1.3, 1.3));

    // ref: 1254-1262 -- countdown 0 kills the kelp and its catch
    for _ in 0..20 {
        board.update(true);
    }
    assert!(board.plants.get_at(plant_index as u32).is_none_or(|p| p.dead));
    let z = board.zombies.get_at(zombie_index as u32).expect("zombie").clone();
    assert!(z.dead || z.is_dead_or_dying(), "the victim dies with loot");
}

#[test]
fn a_grabbed_swimmer_counts_as_a_kelp_target_before_it_is_dragged_under() {
    // ref: Zombie::IsTangleKelpTarget (Zombie.cpp:8424-8440) -- the grabbed
    // zombie is a kelp target from the grab tick on, not only once its
    // height turns HEIGHT_DRAGGED_UNDER. That keeps the other plants off it
    // and stops butter from taking on a zombie that is already doomed.
    use pvz_core::plant::{Plant, PlantBoard, PlantState};
    use pvz_core::projectile::ProjectileBoard;

    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    let pos_y = board.pos_y_based_on_row(400.0, row);
    let mut z = zombie(400.0, row, pos_y);
    z.in_pool = true;
    z.altitude = -40.0;
    let zombie_index = board.zombies.alloc(z).expect("zombie").index() as usize;
    let mut kelp = Plant::new(SeedType::SeedTanglekelp, row, col, 380, pos_y as i32);
    kelp.state = PlantState::Ready;
    let plant_index = board.plants.alloc(kelp).expect("kelp").index() as usize;

    board.update(true);
    let kelp = board.plants.get_at(plant_index as u32).expect("kelp").clone();
    assert_eq!(kelp.state, PlantState::TanglekelpGrabbing);
    let z = board.zombies.get_at(zombie_index as u32).expect("zombie").clone();
    assert_ne!(
        z.zombie_height,
        ZombieHeight::HeightDraggedUnder,
        "the drag only starts at countdown 50"
    );
    assert!(board.zombie_is_tangle_kelp_target(zombie_index));
    let snapshot = PlantBoard::zombies(&board);
    let entry = snapshot
        .iter()
        .find(|entry| entry.index == zombie_index)
        .expect("the zombie is in the snapshot");
    assert!(entry.is_tangle_kelp_target, "the plant target sees the grab");

    // squash cannot pick the grabbed zombie
    let squash = Plant::new(SeedType::SeedSquash, row, col, 300, pos_y as i32);
    assert_eq!(squash.find_squash_target(&mut board), None);
    // butter does not take on the grabbed zombie
    ProjectileBoard::apply_butter(&mut board, zombie_index);
    assert_eq!(
        board.zombies.get_at(zombie_index as u32).unwrap().buttered_counter,
        0
    );
}

#[test]
fn killing_a_tangle_kelp_takes_its_catch_with_it() {
    // ref: Plant::Die (Plant.cpp:4931-4940) -- any death (a shovel, a blast)
    // kills the zombie the kelp holds, not only the countdown running out.
    use pvz_core::plant::{Plant, PlantState};

    let mut board = pool_board(22);
    let (col, row) = first_pool_square(&board);
    let pos_y = board.pos_y_based_on_row(400.0, row);
    let mut z = zombie(400.0, row, pos_y);
    z.in_pool = true;
    z.altitude = -40.0;
    let zombie_index = board.zombies.alloc(z).expect("zombie").index() as usize;
    let mut kelp = Plant::new(SeedType::SeedTanglekelp, row, col, 380, pos_y as i32);
    kelp.state = PlantState::TanglekelpGrabbing;
    kelp.state_countdown = 50;
    kelp.target_zombie_index = Some(zombie_index);
    let mut kelp = kelp;
    kelp.die(&mut board);
    let z = board.zombies.get_at(zombie_index as u32).expect("zombie");
    assert!(z.dead, "DieWithLoot removes the held zombie with the kelp");
}
#[test]
fn a_dolphin_rider_spawn_sounds_and_rerolls_its_speed() {
    // ref: ZombieInitialize 404-408 + PlayZombieAppearSound 7444-7458
    let mut board = pool_board(22);
    board.pending_sounds.clear();
    let index =
        pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieDolphinRider, 2, 0)
            .expect("rider");
    assert!(board.pending_sounds.contains(&"FOLEY_DOLPHIN_APPEARS"));
    let z = board.zombies.get_at(index as u32).expect("zombie").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDolphinWalking);
    assert!(
        (0.89..=0.91).contains(&z.vel_x),
        "on-board rider rerolls to the 0.89-0.91 walk: {}",
        z.vel_x
    );

    // off-board props (cut-scene / almanac) stay silent and keep the first roll
    board.pending_sounds.clear();
    let prop = pvz_core::gameplay::add_zombie_in_row(
        &mut board,
        ZombieType::ZombieDolphinRider,
        2,
        pvz_core::level_end::ZOMBIE_WAVE_CUTSCENE,
    )
    .expect("prop");
    assert!(!board.pending_sounds.contains(&"FOLEY_DOLPHIN_APPEARS"));
    let z = board.zombies.get_at(prop as u32).unwrap().clone();
    assert!(
        z.vel_x < 0.5,
        "the off-board rider keeps the initial roll: {}",
        z.vel_x
    );
}

#[test]
fn a_dolphin_rider_only_falls_over_when_walking_in_the_pool() {
    // ref: PlayDeathAnim 8911-8915 -- the rider vanishes (DieNoLoot) unless
    // the dolphin is already gone and it is walking in the pool
    let mut board = pool_board(22);
    let pos_y = board.pos_y_based_on_row(400.0, 2);
    for phase in [
        ZombiePhase::PhaseDolphinWalking,
        ZombiePhase::PhaseDolphinIntoPool,
        ZombiePhase::PhaseDolphinRiding,
        ZombiePhase::PhaseDolphinInJump,
        ZombiePhase::PhaseDolphinWalkingWithoutDolphin,
    ] {
        let mut z = typed_zombie(ZombieType::ZombieDolphinRider, phase, 400.0, 2, pos_y);
        z.in_pool = true;
        let index = board.zombies.alloc(z).expect("zombie").index() as usize;
        board.damage_zombie(index, 10_000, 0);
        let z = board.zombies.get_at(index as u32).expect("slot").clone();
        assert!(z.dead, "{phase:?} vanishes without a death animation");
    }

    let mut z = typed_zombie(
        ZombieType::ZombieDolphinRider,
        ZombiePhase::PhaseDolphinWalkingInPool,
        400.0,
        2,
        pos_y,
    );
    z.in_pool = true;
    let index = board.zombies.alloc(z).expect("zombie").index() as usize;
    board.damage_zombie(index, 10_000, 0);
    let z = board.zombies.get_at(index as u32).expect("slot").clone();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseZombieDying);
    assert!(!z.dead, "in-pool walking falls over like any other body");
}

#[test]
fn a_snorkel_vanishes_when_it_dies_before_entering_the_pool() {
    // ref: PlayDeathAnim 8916-8920
    let mut board = pool_board(22);
    let pos_y = board.pos_y_based_on_row(400.0, 2);
    for phase in [
        ZombiePhase::PhaseSnorkelWalking,
        ZombiePhase::PhaseSnorkelIntoPool,
    ] {
        let z = typed_zombie(ZombieType::ZombieSnorkel, phase, 400.0, 2, pos_y);
        let index = board.zombies.alloc(z).expect("zombie").index() as usize;
        board.damage_zombie(index, 10_000, 0);
        let z = board.zombies.get_at(index as u32).expect("slot").clone();
        assert!(z.dead, "{phase:?} vanishes without a death animation");
    }
    for phase in [
        ZombiePhase::PhaseSnorkelWalkingInPool,
        ZombiePhase::PhaseSnorkelEatingInPool,
        ZombiePhase::PhaseSnorkelUpToEat,
    ] {
        let mut z = typed_zombie(ZombieType::ZombieSnorkel, phase, 400.0, 2, pos_y);
        z.in_pool = true;
        let index = board.zombies.alloc(z).expect("zombie").index() as usize;
        board.damage_zombie(index, 10_000, 0);
        let z = board.zombies.get_at(index as u32).expect("slot").clone();
        assert_eq!(z.zombie_phase, ZombiePhase::PhaseZombieDying, "{phase:?}");
        assert!(!z.dead, "{phase:?} falls over");
    }
}

#[test]
fn a_headless_snorkel_in_the_pool_vanishes_on_the_head_drop() {
    // ref: UpdateDamageStates 3925-3928 -- the head drop in the pool calls
    // DropLoot then DieNoLoot rather than starting a death animation
    let mut board = pool_board(22);
    let pos_y = board.pos_y_based_on_row(400.0, 2);
    let mut z = typed_zombie(
        ZombieType::ZombieSnorkel,
        ZombiePhase::PhaseSnorkelWalkingInPool,
        400.0,
        2,
        pos_y,
    );
    z.in_pool = true;
    z.body_health = 80;
    z.body_max_health = 270;
    let index = board.zombies.alloc(z).expect("zombie").index() as usize;
    board.damage_zombie(index, 20, 0);
    let z = board.zombies.get_at(index as u32).expect("slot").clone();
    assert!(!z.has_head);
    assert!(z.dead, "the headless pool snorkel vanishes with loot");
}

#[test]
fn a_snorkel_or_dolphin_head_drop_overrides_the_particle_image() {
    // ref: DropHead 3618-3630 -- the dropped head uses the zombie's own art
    let mut board = pool_board(22);
    let pos_y = board.pos_y_based_on_row(400.0, 2);
    for (zombie_type, image) in [
        (
            ZombieType::ZombieSnorkel,
            "IMAGE_REANIM_ZOMBIE_SNORKLE_HEAD",
        ),
        (ZombieType::ZombieDolphinRider, "IMAGE_ZOMBIEDOLPHINRIDERHEAD"),
    ] {
        let mut z = typed_zombie(
            zombie_type,
            ZombiePhase::PhaseZombieNormal,
            400.0,
            2,
            pos_y,
        );
        z.body_health = 80;
        z.body_max_health = 270;
        let index = board.zombies.alloc(z).expect("zombie").index() as usize;
        board.pending_particles.clear();
        let events = board
            .zombies
            .get_at_mut(index as u32)
            .unwrap()
            .take_damage(20, pvz_core::zombie::ZombieDamageFlags(0));
        board.handle_zombie_damage_events(index, &events, 0);
        let request = board
            .pending_particles
            .iter()
            .find(|request| request.effect == ParticleEffect::ParticleZombieHead)
            .expect("the head particle is queued");
        assert_eq!(request.image_override, Some(image), "{zombie_type:?}");
    }
}
