//! The board drives its entities: the zombies walk, the plants fire.
//!
//! These pin the wiring that the C++ `Board::UpdateGameObjects`
//! (Board.cpp:4953-5001) sets up: the board walks its six entity arrays in
//! order and hands each entity the board services it asks for.
//!
//! The entity logic itself was translated earlier; what was missing was the
//! driver -- the board never called any of it, so the zombies stood still.

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, CoinMotion, GameMode, HelmType, SeedType, ShieldType, ZombieHeight, ZombiePhase,
    ZombieType,
};
use pvz_core::plant::PlantState;

/// A plain zombie on the given row.
fn zombie(x: f32, row: i32) -> pvz_core::zombie::Zombie {
    pvz_core::zombie::Zombie {
        zombie_type: ZombieType::ZombieNormal,
        zombie_phase: ZombiePhase::PhaseZombieNormal,
        zombie_height: ZombieHeight::HeightZombieNormal,
        pos_x: x,
        pos_y: 80.0,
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

/// A ready peashooter on the given row.
fn peashooter(row: i32, col: i32) -> pvz_core::plant::Plant {
    let mut plant = pvz_core::plant::Plant::new(SeedType::SeedPeashooter, row, col, 100, 80);
    plant.state = PlantState::Ready;
    plant
}

/// A ready sunflower on the given square.
fn sunflower(row: i32, col: i32) -> pvz_core::plant::Plant {
    let mut plant = pvz_core::plant::Plant::new(SeedType::SeedSunflower, row, col, 100, 80);
    plant.state = PlantState::Ready;
    plant
}

#[test]
fn the_board_walks_its_zombies() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let _ = board.zombies.alloc(zombie(700.0, 0));

    let start = board.zombies.get_at(0).expect("the zombie is there").pos_x;
    for _ in 0..100 {
        board.update(true);
    }
    let end = board.zombies.get_at(0).expect("the zombie is there").pos_x;

    // ref: UpdateZombieWalking (Zombie.cpp:4104-4217) -- the zombie only moves
    // on the walk frames of its 12-frame cycle (mFrame 0-2 and 6-8, i.e. the
    // anim counter in [1,35] and [72,107] here). Over 100 ticks that is 64 walk
    // ticks at 0.25 px each, so it covers ~16 px -- not the naive 25 px a
    // move-every-tick port produced (that was the "too fast" bug).
    assert_eq!(
        (start - end).round() as i32,
        16,
        "100 ticks at 0.25 px/tick on 64 walk frames is 16 px"
    );
}

#[test]
fn the_board_counts_its_own_ticks() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    for _ in 0..10 {
        board.update(true);
    }
    // ref: mMainCounter++ (Board.cpp:5654) -- the board counts its ticks.
    assert_eq!(board.base.main_counter, 10);
}

#[test]
fn the_board_counts_its_updates_even_outside_play() {
    // ref: Board.cpp:5700 -- mBoardUpdateCounter advances every Board::Update,
    // unlike mMainCounter which UpdateGame only advances in SCENE_PLAYING
    // (5651-5654). The normal level intro passes scene_playing = false.
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.update(false);
    board.update(false);
    assert_eq!(board.board_update_counter, 2);
    assert_eq!(
        board.base.main_counter, 0,
        "the wave clock stays frozen during the intro"
    );
}

#[test]
fn the_opening_film_keeps_its_wave_clock_running() {
    // ref: CutScene::ShouldRunUpsellBoard (2312-2315) is true for
    // GAMEMODE_INTRO, so UpdateGame (5651) does not return early and
    // mMainCounter still advances
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeIntro);
    board.update(false);
    assert_eq!(board.base.main_counter, 1);
    assert_eq!(board.board_update_counter, 1);
}

#[test]
fn the_upsell_board_clock_stops_while_the_board_is_hidden() {
    // ref: CutScene.cpp:825-830 + 2312-2315 -- the upsell mode starts with
    // mUpsellHideBoard raised, so ShouldRunUpsellBoard is false
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeUpsell);
    board.upsell_hide_board = true;
    board.update(false);
    assert_eq!(board.base.main_counter, 0);
    board.upsell_hide_board = false;
    board.update(false);
    assert_eq!(board.base.main_counter, 1);
}

#[test]
fn a_ready_plant_shoots_at_a_zombie_in_its_row() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let _ = board.zombies.alloc(zombie(700.0, 0));
    let _ = board.plants.alloc(peashooter(0, 0));

    board.update(true);

    assert_eq!(
        board.projectiles.len(),
        1,
        "the peashooter fires a pea at the zombie in its row"
    );
    let pea = board.projectiles.get_at(0).expect("the pea is there");
    assert_eq!(
        pea.projectile_type,
        pvz_core::enums::ProjectileType::ProjectilePea
    );
    // ref: Plant::GetDamageRangeFlags (Plant.cpp:604-638) -- the pea carries
    // the plant's damage mask, the DAMAGES_GROUND bit.
    assert_eq!(pea.damage_range_flags, 1);
}

#[test]
fn a_pea_travels_right_and_hits_the_zombie() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let _ = board.zombies.alloc(zombie(700.0, 0));
    let _ = board.plants.alloc(peashooter(0, 0));

    let mut hit = false;
    for _ in 0..200 {
        board.update(true);
        if board
            .zombies
            .get_at(0)
            .map(|z| z.body_health)
            .unwrap_or(200)
            < 200
        {
            hit = true;
            break;
        }
    }

    assert!(hit, "the pea reaches the zombie and damages it");
    // ref: PROJECTILE_DEFS -- the pea deals 20 damage.
    assert_eq!(
        board
            .zombies
            .get_at(0)
            .expect("the zombie is there")
            .body_health,
        180
    );
}

#[test]
fn a_plant_does_not_shoot_at_a_zombie_in_another_row() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let _ = board.zombies.alloc(zombie(700.0, 2));
    let _ = board.plants.alloc(peashooter(0, 0));

    for _ in 0..50 {
        board.update(true);
    }

    assert_eq!(
        board.projectiles.len(),
        0,
        "a row-0 peashooter does not shoot at a row-2 zombie"
    );
}

#[test]
fn a_dead_zombie_is_reaped_instead_of_updated() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let mut corpse = zombie(700.0, 0);
    corpse.dead = true;
    let _ = board.zombies.alloc(corpse);

    // ref: Board::ProcessDeleteQueue (Board.cpp:8489) -- a dead entity is
    // freed before the arrays are walked, so it neither moves nor stays in
    // its slot for the rest of the level.
    board.update(true);

    assert!(
        board.zombies.get_at(0).is_none(),
        "a dead zombie is freed by the delete queue"
    );
    assert_eq!(board.zombies.len(), 0);
}

#[test]
fn a_dying_zombie_fades_out_and_is_reaped() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    // put a peashooter right next to a weak zombie so the pea kills it quickly
    let mut z = zombie(300.0, 0);
    z.body_health = 20; // one pea (20 dmg) kills it
    z.body_max_health = 20;
    let _ = board.zombies.alloc(z);
    let _ = board.plants.alloc(peashooter(0, 0));

    // run until the zombie dies
    let mut died = false;
    for _ in 0..500 {
        board.update(true);
        if board
            .zombies
            .get_at(0)
            .map(|z| z.zombie_phase == ZombiePhase::PhaseZombieDying)
            .unwrap_or(false)
        {
            died = true;
            break;
        }
    }
    assert!(died, "the pea kills the zombie");

    // the core counts the fade down from the seeded value; the view seeds it,
    // so seed it directly here to prove the reap.
    if let Some(z) = board.zombies.get_at_mut(0) {
        z.zombie_fade = 3;
    }
    // reaping happens inside update_death_fade, reached through zombie.update
    board.update(true);
    board.update(true);
    board.update(true);
    assert!(
        board.zombies.get_at(0).map(|z| z.dead).unwrap_or(false),
        "the fading zombie is reaped when the fade reaches zero"
    );
}
#[test]
fn a_sunflower_sun_pops_out_of_the_plant() {
    // ref: Plant::UpdateProductionPlant (Plant.cpp:1048-1051) -- the sun is
    // added with COIN_MOTION_FROM_PLANT, so CoinInitialize (327-332) gives it
    // an upward launch velocity, a landing row just under the plant and the
    // 0.4 grow-in scale. The port spawned it with the sky motion and no
    // velocity at all, so the sun dropped on the spot the moment it appeared.
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let _ = board.plants.alloc(sunflower(0, 0));

    let mut spawned = None;
    for _ in 0..4000 {
        board.update(true);
        spawned = (0..board.coins.max_used_count()).find(|&i| {
            board
                .coins
                .get_at(i)
                .map(|c| c.coin_motion == CoinMotion::CoinMotionFromPlant)
                .unwrap_or(false)
        });
        if spawned.is_some() {
            break;
        }
    }
    let index = spawned.expect("the sunflower drops a sun");
    let start = board.coins.get_at(index).cloned().expect("the sun is there");
    assert!(start.vel_y < 0.0, "the sun leaves the plant upwards");
    assert!(start.scale < 1.0, "the sun grows in from 0.4");

    let mut highest = start.pos_y;
    for _ in 0..120 {
        board.update(true);
        if let Some(coin) = board.coins.get_at(index) {
            highest = highest.min(coin.pos_y);
        }
    }
    assert!(
        highest < start.pos_y - 5.0,
        "the sun rises well above its spawn point before falling"
    );
    let landed = board.coins.get_at(index).cloned().expect("the sun is there");
    assert!(landed.hit_ground, "the sun falls back onto the lawn");
    assert!(landed.pos_y > highest, "and lands below where it spawned");
}

#[test]
fn a_zombie_losing_its_head_reports_the_right_flavour() {
    use pvz_core::zombie::{HeadDropKind, ZombieDamageEvent, ZombieDamageFlags};
    // ref: DropHead (Zombie.cpp:3544-3570) -- the head line is a third of the
    // body's maximum, and the flavour follows the phase and the zombie type
    let drop = |mut z: pvz_core::zombie::Zombie| -> Option<HeadDropKind> {
        z.body_max_health = 300;
        z.body_health = 101;
        let events = z.take_damage(20, ZombieDamageFlags(0));
        events.iter().find_map(|e| match e {
            ZombieDamageEvent::DroppedHead(kind) => Some(*kind),
            _ => None,
        })
    };

    assert_eq!(drop(zombie(700.0, 0)), Some(HeadDropKind::Normal));

    // the mowered flavour is chosen by the mower's own death path
    // (`mow_zombie_died`), not by body damage: a mowered zombie is already
    // treated as dying, so it never reaches the head line here.

    let mut pool = zombie(700.0, 0);
    pool.in_pool = true;
    assert_eq!(drop(pool), Some(HeadDropKind::Pool));

    // ref: 3564-3570 -- the pogo / balloon / newspaper types win over the phase
    let mut pogo = zombie(700.0, 0);
    pogo.zombie_type = ZombieType::ZombiePogo;
    assert_eq!(drop(pogo), Some(HeadDropKind::Pogo));
}

#[test]
fn a_pea_hit_queues_the_splat_particle_at_the_hit_point() {
    use pvz_core::enums::ParticleEffect;
    // ref: Projectile::DoImpact (Projectile.cpp:864-866, 933) -- a pea splat at
    // (mPosX - 15, mPosY + mPosZ) on the projectile's own layer + 1
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let _ = board.zombies.alloc(zombie(700.0, 0));
    let _ = board.plants.alloc(peashooter(0, 0));

    let mut splat = None;
    for _ in 0..200 {
        board.update(true);
        if let Some(request) = board
            .pending_particles
            .iter()
            .find(|r| r.effect == ParticleEffect::ParticlePeaSplat)
        {
            splat = Some(*request);
            break;
        }
    }
    let splat = splat.expect("the pea leaves a splat when it lands");
    assert!(
        splat.x > 500.0,
        "the splat sits near the zombie, got {}",
        splat.x
    );
}

#[test]
fn the_mower_puffs_the_zombies_it_cannot_fling() {
    use pvz_core::enums::ParticleEffect;
    use pvz_core::lawn_mower::MowerBoard;
    // ref: Zombie::MowDown (Zombie.cpp:8579-8610) -- a gargantuar cannot be
    // mowed, so the mower puffs it: a MOWER_CLOUD plus the head and arm it
    // leaves behind
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let mut big = zombie(300.0, 2);
    big.zombie_type = ZombieType::ZombieGargantuar;
    big.helm_type = HelmType::HelmtypeTrafficCone;
    let _ = board.zombies.alloc(big);
    board.pending_particles.clear();

    MowerBoard::mow_zombie_died(&mut board, 0, false);

    let effects: Vec<ParticleEffect> = board.pending_particles.iter().map(|r| r.effect).collect();
    assert!(
        effects.contains(&ParticleEffect::ParticleMowerCloud),
        "the mower cloud, got {effects:?}"
    );
    assert!(
        effects.contains(&ParticleEffect::ParticleMoweredZombieHead),
        "and the head it leaves, got {effects:?}"
    );
    assert!(
        effects.contains(&ParticleEffect::ParticleMoweredZombieArm),
        "and the arm, got {effects:?}"
    );
    assert!(
        effects.contains(&ParticleEffect::ParticleZombieTrafficCone),
        "and the cone, got {effects:?}"
    );
    // ref: 8598 -- the cloud sits 110 px in front of the zombie
    let cloud = board
        .pending_particles
        .iter()
        .find(|r| r.effect == ParticleEffect::ParticleMowerCloud)
        .expect("the cloud is queued");
    assert_eq!(cloud.x, 300.0 + 110.0);

    // a plain zombie is mowed normally: no cloud
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let _ = board.zombies.alloc(zombie(300.0, 2));
    board.pending_particles.clear();
    MowerBoard::mow_zombie_died(&mut board, 0, false);
    assert!(
        !board
            .pending_particles
            .iter()
            .any(|r| r.effect == ParticleEffect::ParticleMowerCloud),
        "an ordinary zombie is flung, not puffed"
    );
}

#[test]
fn a_chomper_swallows_a_zombie_in_its_jaws() {
    // ref: Plant::UpdateChomper (Plant.cpp:1751-1837) -- the chomper spots a
    // target, telegraphs the bite for 70 ticks, then eats it (Zombie::
    // DieWithLoot). This drives the real Board, so it also pins the new
    // `die_with_loot` / `is_immobilized` board services.
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let mut chomper = pvz_core::plant::Plant::new(SeedType::SeedChomper, 0, 0, 100, 80);
    chomper.state = PlantState::Ready;
    let _ = board.plants.alloc(chomper);
    // the jaw rect is (100 + 80, 80, 40, 80), and the reach test runs against
    // the zombie's body rect (pos + 36, 42 wide), so 150 is in reach
    let _ = board.zombies.alloc(zombie(150.0, 0));

    // still chewing air: the bite resolves 70 ticks after the target appears
    for _ in 0..60 {
        board.update(true);
    }
    assert!(
        !board.zombies.get_at(0).expect("the zombie is there").dead,
        "the bite is a 70-tick telegraph"
    );

    for _ in 0..20 {
        board.update(true);
    }
    // ProcessDeleteQueue frees the swallowed zombie on the tick after it dies,
    // so an empty slot is just as much proof as the dead flag.
    assert!(
        board.zombies.get_at(0).map(|z| z.dead).unwrap_or(true),
        "the jaws close and the zombie is swallowed whole"
    );
}
#[test]
fn the_projectile_pool_recycles_dead_peas() {
    // ref: Board::ProcessDeleteQueue (Board.cpp:8509-8517) -- dead projectiles
    // are freed every frame. Without it the 1024-slot pool filled up after
    // roughly the first flag wave and every shooter silently stopped firing.
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let mut target = zombie(700.0, 0);
    target.body_health = 1_000_000;
    target.body_max_health = 1_000_000;
    target.vel_x = 0.0;
    let _ = board.zombies.alloc(target);
    let _ = board.plants.alloc(peashooter(0, 0));

    for _ in 0..1024 {
        let mut pea = pvz_core::projectile::Projectile::new(
            pvz_core::enums::ProjectileType::ProjectilePea,
            pvz_core::enums::ProjectileMotion::MotionStraight,
            0,
            0.0,
            0.0,
        );
        pea.dead = true;
        board.add_projectile(pea).expect("the pool has room");
    }
    assert_eq!(board.projectiles.len(), 1024);

    board.update(true);

    assert_eq!(
        board.projectiles.len(),
        1,
        "the 1024 dead peas were reaped and the peashooter fired a fresh one"
    );
    assert!(board.projectiles.iter().all(|(_, pea)| !pea.dead));
}

#[test]
fn a_shot_flash_counter_ticks_down_instead_of_sticking() {
    // ref: Zombie::Update (Zombie.cpp:4371-4379) -- mJustGotShotCounter
    // decrements every tick (it may go negative), and the shield counters
    // stop at zero. Without the decrement a hit left the white body flash on
    // forever instead of flashing once and restoring the normal colour.
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let mut z = zombie(700.0, 0);
    z.just_got_shot_counter = 3;
    z.shield_just_got_shot_counter = 2;
    z.shield_recoil_counter = 1;
    let _ = board.zombies.alloc(z);

    board.update(true);
    let z = board.zombies.get_at(0).expect("still on the board");
    assert_eq!(z.just_got_shot_counter, 2, "the white flash counts down");
    assert_eq!(z.shield_just_got_shot_counter, 1);
    assert_eq!(z.shield_recoil_counter, 0);

    board.update(true);
    let z = board.zombies.get_at(0).expect("still on the board");
    assert_eq!(z.just_got_shot_counter, 1);
    assert_eq!(z.shield_just_got_shot_counter, 0);

    // the body flash gone, the shield counter stays at zero
    board.update(true);
    board.update(true);
    let z = board.zombies.get_at(0).expect("still on the board");
    assert!(z.just_got_shot_counter <= 0, "the flash has expired");
    assert_eq!(z.shield_just_got_shot_counter, 0);
}
