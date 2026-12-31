//! The remaining plant behaviour: the invulnerable start of the flower pot
//! and lily pad, the scaredy shroom's hide/raise, the cactus's rise/lower,
//! the imitater's morph, the threepeater/star fruit multi-shots, the cob
//! cannon's arming and firing, the magnet shroom's item pull, the blover's
//! gust and the umbrella leaf's reflect.

use pvz_core::board::Board;
use pvz_core::coin::Coin;
use pvz_core::enums::{
    BackgroundType, CoinMotion, CoinType, GameMode, HelmType, MagnetItemType, ParticleEffect,
    ProjectileMotion, ProjectileType, SeedType, ZombiePhase, ZombieType,
};
use pvz_core::gameplay::add_plant;
use pvz_core::plant::{Plant, PlantState};
use pvz_core::projectile::Projectile;
use pvz_core::zombie::Zombie;

fn lawn() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

fn zombie(x: f32, row: i32) -> Zombie {
    Zombie {
        pos_x: x,
        pos_y: (row * 100 + 80) as f32,
        row,
        ..Zombie::default()
    }
}

fn add_ready(board: &mut Board, seed_type: SeedType, row: i32, col: i32) -> usize {
    let x = board.grid_to_pixel_x(col);
    let y = board.grid_to_pixel_y(col, row);
    let mut plant = Plant::new(seed_type, row, col, x, y);
    plant.state = PlantState::Ready;
    board.plants.alloc(plant).expect("plant slot").index() as usize
}

#[test]
fn a_flower_pot_spends_its_invulnerable_countdown() {
    // ref: PlantInitialize 466-472 -- FLOWERPOT_INVULNERABLE for 100 ticks;
    // UpdateFlowerPot (1622-1626) turns it to NOTREADY when the countdown ends.
    let mut board = lawn();
    let index = add_plant(&mut board, 1, 1, SeedType::SeedFlowerpot, SeedType::SeedNone).unwrap();
    let plant = board.plants.get_at(index as u32).unwrap();
    assert_eq!(plant.state, PlantState::FlowerpotInvulnerable);
    assert_eq!(plant.state_countdown, 100);
    for _ in 0..99 {
        board.update(true);
    }
    assert_eq!(
        board.plants.get_at(index as u32).unwrap().state,
        PlantState::FlowerpotInvulnerable
    );
    board.update(true);
    assert_eq!(
        board.plants.get_at(index as u32).unwrap().state,
        PlantState::Notready
    );
}

#[test]
fn a_plant_on_a_pot_freezes_the_pot_and_its_death_resumes_it() {
    // ref: PlantInitialize 494-500 -- a non-flowerpot plant planted on a pot
    // sets the pot's body reanimation rate to 0; Plant::Die 4954-4963 -- when
    // the pot is the top plant left on the square it resumes at
    // RandRangeFloat(10, 15).
    let mut board = lawn();
    let pot = add_plant(&mut board, 2, 2, SeedType::SeedFlowerpot, SeedType::SeedNone).unwrap();
    assert!(!board.plants.get_at(pot as u32).unwrap().pot_anim_frozen);
    let shooter =
        add_plant(&mut board, 2, 2, SeedType::SeedPeashooter, SeedType::SeedNone).unwrap();
    assert!(board.plants.get_at(pot as u32).unwrap().pot_anim_frozen);

    // the occupant dies: Die's board half sees the pot as the top plant
    let mut dying = board.plants.get_at(shooter as u32).unwrap().clone();
    dying.die(&mut board);
    let pot_plant = board.plants.get_at(pot as u32).unwrap();
    assert!(!pot_plant.pot_anim_frozen, "the pot resumes its idle animation");
    assert!(
        (10.0..=15.0).contains(&pot_plant.pot_anim_rate),
        "the resumed rate is RandRangeFloat(10, 15), got {}",
        pot_plant.pot_anim_rate
    );
    assert!(
        board.plants.get_at(shooter as u32).unwrap().dead,
        "Die marks the board copy dead before the pot lookup"
    );
}

#[test]
fn a_lily_pad_spends_its_invulnerable_countdown() {
    // ref: PlantInitialize 473-479 + UpdateLilypad (1628-1632)
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    let index = add_plant(&mut board, 1, 2, SeedType::SeedLilypad, SeedType::SeedNone).unwrap();
    let plant = board.plants.get_at(index as u32).unwrap();
    assert_eq!(plant.state, PlantState::LilypadInvulnerable);
    assert_eq!(plant.state_countdown, 100);
    for _ in 0..100 {
        board.update(true);
    }
    assert_eq!(board.plants.get_at(index as u32).unwrap().state, PlantState::Notready);
}

#[test]
fn a_scaredy_shroom_hides_and_comes_back() {
    // ref: UpdateScaredyShroom (1313-1375) -- a zombie within 120 px of
    // (mX, mY+20) lowers the shroom; once it is gone the shroom grows back.
    let mut board = lawn();
    let pid = add_ready(&mut board, SeedType::SeedScaredyshroom, 1, 2);
    let x = board.grid_to_pixel_x(2);
    let zid = board
        .zombies
        .alloc(zombie((x + 60) as f32, 1))
        .expect("zombie slot");
    board.update(true);
    assert_eq!(
        board.plants.get_at(pid as u32).unwrap().state,
        PlantState::ScaredyshroomLowering
    );
    // Move the zombie out of reach; the crouch plays for 130 ticks.
    board.zombies.get_at_mut(zid.index()).unwrap().pos_x = 700.0;
    for _ in 0..130 {
        board.update(true);
    }
    assert_eq!(
        board.plants.get_at(pid as u32).unwrap().state,
        PlantState::ScaredyshroomScared
    );
    let mut ready = false;
    for _ in 0..300 {
        board.update(true);
        if board.plants.get_at(pid as u32).unwrap().state == PlantState::Ready {
            ready = true;
            break;
        }
    }
    assert!(ready, "the shroom raises back to READY");
}

#[test]
fn a_low_cactus_spike_has_the_ground_mask_and_damages_a_ground_zombie() {
    // ref: Plant::Fire (Plant.cpp:4690) passes the firing weapon to
    // GetDamageRangeFlags (Plant.cpp:604-609): the cactus' secondary weapon
    // (the low stance) carries mask 1 (DAMAGES_GROUND), the primary (high
    // stance) mask 2 (DAMAGES_FLYING). The low cactus shoots at ground zombies,
    // so its spike must actually damage one.
    let mut board = lawn();
    let pid = add_ready(&mut board, SeedType::SeedCactus, 1, 2);
    board.plants.get_at_mut(pid as u32).unwrap().state = PlantState::CactusLow;
    let zid = board.zombies.alloc(zombie(700.0, 1)).expect("zombie slot");
    let mut spike_mask = None;
    for _ in 0..250 {
        board.update(true);
        if let Some((_, p)) = board
            .projectiles
            .iter()
            .find(|(_, p)| p.projectile_type == ProjectileType::ProjectileSpike)
        {
            spike_mask = Some(p.damage_range_flags);
            break;
        }
    }
    assert_eq!(
        spike_mask,
        Some(1),
        "the low cactus fires a ground-masked spike"
    );
    let health_before = board.zombies.get_at(zid.index()).unwrap().body_health;
    for _ in 0..200 {
        board.update(true);
    }
    let health_after = board.zombies.get_at(zid.index()).unwrap().body_health;
    assert!(
        health_after < health_before,
        "the ground spike damages the ground zombie (before {health_before}, after {health_after})"
    );
}

#[test]
fn a_cactus_raises_for_a_flying_target_and_lowers_when_it_goes() {
    // ref: UpdateCactus (1707-1749) asks FindTargetZombie(row, PRIMARY):
    // GetDamageRangeFlags 608-609 gives the cactus primary the flying mask
    // (2) and the secondary the ground mask (1), so a ground zombie leaves
    // it low, and only a balloon raises it.
    let mut board = lawn();
    let pid = add_ready(&mut board, SeedType::SeedCactus, 1, 2);
    board.plants.get_at_mut(pid as u32).unwrap().state = PlantState::CactusLow;
    let zid = board.zombies.alloc(zombie(700.0, 1)).expect("zombie slot");
    // A ground zombie: the cactus stays low and sprays a ground spike.
    let mut sprayed = false;
    for _ in 0..250 {
        board.update(true);
        if board
            .projectiles
            .iter()
            .any(|(_, p)| p.projectile_type == ProjectileType::ProjectileSpike)
        {
            sprayed = true;
            break;
        }
    }
    assert!(sprayed, "the low cactus sprays ground spikes");
    assert_eq!(board.plants.get_at(pid as u32).unwrap().state, PlantState::CactusLow);
    // Turn it into a flying balloon: now the cactus rises.
    {
        let z = board.zombies.get_at_mut(zid.index()).unwrap();
        z.zombie_type = ZombieType::ZombieBalloon;
        z.zombie_phase = ZombiePhase::PhaseBalloonFlying;
        z.flying_health = 100;
        z.flying_max_health = 100;
    }
    let mut high = false;
    for _ in 0..300 {
        board.update(true);
        if board.plants.get_at(pid as u32).unwrap().state == PlantState::CactusHigh {
            high = true;
            break;
        }
    }
    assert!(high, "the cactus rises for a flying zombie");
    // Send the balloon out of the lane: the cactus lowers again.
    board.zombies.get_at_mut(zid.index()).unwrap().row = 4;
    let mut lowering = false;
    for _ in 0..200 {
        board.update(true);
        if board.plants.get_at(pid as u32).unwrap().state == PlantState::CactusLowering {
            lowering = true;
            break;
        }
    }
    assert!(lowering, "the cactus lowers once its lane is clear");
    for _ in 0..110 {
        board.update(true);
    }
    assert_eq!(board.plants.get_at(pid as u32).unwrap().state, PlantState::CactusLow);
}

#[test]
fn an_imitater_waits_and_then_morphs_into_its_plant() {
    // ref: PlantInitialize 315-319 (mStateCountdown = 200) + UpdateImitater
    // (4436-4458) + ImitaterMorph (4406-4409): Die() then AddPlant with the
    // imitated seed and SEED_IMITATER.
    let mut board = lawn();
    let index = add_plant(&mut board, 2, 1, SeedType::SeedImitater, SeedType::SeedSunflower)
        .expect("the imitater is planted");
    {
        let plant = board.plants.get_at(index as u32).unwrap();
        assert_eq!(plant.state, PlantState::Notready);
        assert_eq!(plant.state_countdown, 200);
    }
    for _ in 0..200 {
        board.update(true);
    }
    assert_eq!(
        board.plants.get_at(index as u32).unwrap().state,
        PlantState::ImitaterMorphing
    );
    for _ in 0..120 {
        board.update(true);
    }
    let morph = board
        .plants
        .iter()
        .find(|(_, p)| !p.dead && p.seed_type == SeedType::SeedSunflower);
    let morph = morph.expect("the imitated sunflower exists");
    assert_eq!(morph.1.imitater_type, SeedType::SeedImitater);
    assert_eq!(morph.1.plant_col, 2);
    assert_eq!(morph.1.row, 1);
    assert!(
        !board.plants.iter().any(|(_, p)| !p.dead && p.seed_type == SeedType::SeedImitater),
        "the imitater itself is gone"
    );
}

#[test]
fn a_threepeater_fires_into_every_row_that_can_hold_zombies() {
    // ref: LaunchThreepeater (820-856) + UpdateShooting 3249-3268 -- one target
    // row is enough; the shot covers the plant's row and the rows above and
    // below when RowCanHaveZombies allows it.
    let mut board = lawn();
    let _ = add_plant(&mut board, 2, 2, SeedType::SeedThreepeater, SeedType::SeedNone);
    let _ = board.zombies.alloc(zombie(700.0, 1));
    let mut fired = false;
    for _ in 0..200 {
        board.update(true);
        let peas = board
            .projectiles
            .iter()
            .filter(|(_, p)| p.projectile_type == ProjectileType::ProjectilePea)
            .count();
        if peas >= 3 {
            fired = true;
            break;
        }
    }
    assert!(fired, "the threepeater fired a pea into each row");
    let mut rows: Vec<i32> = board
        .projectiles
        .iter()
        .filter(|(_, p)| p.projectile_type == ProjectileType::ProjectilePea)
        .map(|(_, p)| p.row)
        .collect();
    rows.sort();
    assert_eq!(rows, vec![1, 2, 3]);
    let above = board
        .projectiles
        .iter()
        .find(|(_, p)| p.row == 1 && p.projectile_type == ProjectileType::ProjectilePea)
        .unwrap()
        .1;
    assert_eq!(above.motion_type, ProjectileMotion::MotionThreepeater);
    // The threepeater motion decays vel_y by 0.97 per tick (MotionThreepeater),
    // so after the one update that fired it the upward speed is just shy of 3.
    assert!((above.vel_y + 3.0).abs() < 0.2, "vel_y = {}", above.vel_y);
}

#[test]
fn a_star_fruit_fires_five_stars() {
    // ref: LaunchStarFruit (912-919) + StarFruitFire (921-943) -- five stars
    // from (mX+25, mY+25): left, up, down and the two 30-degree diagonals.
    let mut board = lawn();
    let _ = add_plant(&mut board, 2, 2, SeedType::SeedStarfruit, SeedType::SeedNone);
    let _ = board.zombies.alloc(zombie(100.0, 2));
    let mut fired = false;
    for _ in 0..200 {
        board.update(true);
        if board
            .projectiles
            .iter()
            .filter(|(_, p)| p.projectile_type == ProjectileType::ProjectileStar)
            .count()
            >= 5
        {
            fired = true;
            break;
        }
    }
    assert!(fired, "the star fruit fired its five stars");
    let stars: Vec<_> = board
        .projectiles
        .iter()
        .filter(|(_, p)| p.projectile_type == ProjectileType::ProjectileStar)
        .map(|(_, p)| p)
        .collect();
    assert_eq!(stars.len(), 5);
    assert!(stars.iter().all(|p| p.motion_type == ProjectileMotion::MotionStar));
    assert!(stars.iter().any(|p| (p.vel_x + 3.33).abs() < 0.001 && p.vel_y.abs() < 0.001));
    assert!(stars.iter().any(|p| p.vel_x.abs() < 0.001 && (p.vel_y - 3.33).abs() < 0.001));
    assert!(stars.iter().any(|p| p.vel_x.abs() < 0.001 && (p.vel_y + 3.33).abs() < 0.001));
}

#[test]
fn a_cob_cannon_arms_loads_fires_and_rearms() {
    // ref: UpdateCobCannon (1668-1705), CobCannonFire (4460-4474) and the
    // shooting-counter launch at UpdateShooting 3247-3305 + Fire 4757-4766.
    let mut board = lawn();
    let x = board.grid_to_pixel_x(1);
    let y = board.grid_to_pixel_y(1, 1);
    let mut plant = Plant::new(SeedType::SeedCobcannon, 1, 1, x, y);
    plant.state = PlantState::CobcannonArming;
    plant.state_countdown = 500;
    let pid = board.plants.alloc(plant).unwrap().index();
    for _ in 0..500 {
        board.update(true);
    }
    assert_eq!(
        board.plants.get_at(pid).unwrap().state,
        PlantState::CobcannonLoading
    );
    for _ in 0..125 {
        board.update(true);
    }
    assert_eq!(board.plants.get_at(pid).unwrap().state, PlantState::CobcannonReady);
    let (target_x, target_y) = (600, 480);
    board.plants.get_at_mut(pid).unwrap().cobcannon_fire(target_x, target_y);
    {
        let p = board.plants.get_at(pid).unwrap();
        assert_eq!(p.state, PlantState::CobcannonFiring);
        assert_eq!(p.shooting_counter, 206);
        assert_eq!(p.target_x, target_x - 47);
        assert_eq!(p.target_y, target_y);
    }
    for _ in 0..205 {
        board.update(true);
    }
    let cob = board
        .projectiles
        .iter()
        .find(|(_, p)| p.projectile_type == ProjectileType::ProjectileCobbig)
        .expect("the cob left the barrel at counter 1")
        .1;
    assert_eq!(cob.motion_type, ProjectileMotion::MotionLobbed);
    assert_eq!(cob.vel_z, -8.0);
    assert_eq!(cob.cob_target_x, (target_x - 47 - 40) as f32);
    assert_eq!(
        cob.cob_target_row,
        board.pixel_to_grid_y_keep_on_board(target_x - 47, target_y)
    );
    for _ in 0..145 {
        board.update(true);
    }
    let p = board.plants.get_at(pid).unwrap();
    assert_eq!(p.state, PlantState::CobcannonArming);
    assert_eq!(p.state_countdown, 3000);
}

#[test]
fn a_magnet_shroom_pulls_a_pail_off_a_zombie_and_recharges() {
    // ref: UpdateMagnetShroom (2007-2158) + MagnetShroomAttactItem (1857-1969)
    let mut board = lawn();
    let pid = add_ready(&mut board, SeedType::SeedMagnetshroom, 1, 1);
    let mut z = zombie(300.0, 1);
    z.helm_type = HelmType::HelmtypePail;
    z.helm_health = 200;
    z.helm_max_health = 200;
    let zid = board.zombies.alloc(z).unwrap();
    board.update(true);
    {
        let plant = board.plants.get_at(pid as u32).unwrap();
        assert_eq!(plant.state, PlantState::MagnetshroomSucking);
        assert_eq!(plant.magnet_items[0].item_type, MagnetItemType::MagnetItemPail1);
        assert!(board.pending_sounds.contains(&"FOLEY_MAGNETSHROOM"));
    }
    {
        let zombie = board.zombies.get_at(zid.index()).unwrap();
        assert_eq!(zombie.helm_type, HelmType::HelmtypeNone);
        assert_eq!(zombie.helm_health, 0);
    }
    for _ in 0..217 {
        board.update(true);
    }
    assert_eq!(
        board.plants.get_at(pid as u32).unwrap().state,
        PlantState::MagnetshroomCharging
    );
    let mut ready = false;
    for _ in 0..400 {
        board.update(true);
        if board.plants.get_at(pid as u32).unwrap().state == PlantState::Ready {
            ready = true;
            break;
        }
    }
    assert!(ready, "the magnet shroom recharges back to READY");
    assert_eq!(
        board.plants.get_at(pid as u32).unwrap().magnet_items[0].item_type,
        MagnetItemType::MagnetItemNone
    );
}

#[test]
fn a_blover_blows_fliers_away_and_turns_the_fog() {
    // ref: DoSpecial 4299-4307 + BlowAwayFliers (4258-4276)
    let mut board = lawn();
    let pid = add_plant(&mut board, 1, 1, SeedType::SeedBlover, SeedType::SeedNone)
        .expect("blover slot");
    let balloon = Zombie {
        zombie_type: ZombieType::ZombieBalloon,
        zombie_phase: ZombiePhase::PhaseBalloonFlying,
        ..zombie(700.0, 1)
    };
    let zid = board.zombies.alloc(balloon).unwrap();
    for _ in 0..50 {
        board.update(true);
    }
    assert!(board.zombies.get_at(zid.index()).unwrap().blowing_away);
    // ref: Board::UpdateGame (Board.cpp:5671-5674) -- the tick's decrement runs
    // AFTER UpdateGameObjects (where BlowAwayFliers sets 4000), so the same tick
    // the blower fires leaves the counter at 3999.
    assert_eq!(board.base.fog_blown_countdown, 3999);
    assert!(board.pending_sounds.contains(&"SOUND_BLOVER"));

    // ref: UpdateAbilities (Plant.cpp:2518-2526) -- DOINGSPECIAL counts the
    // disappear counter (200, Plant.cpp:135) down and Die() removes the
    // blover once it drops below zero. Before the port only ticked that
    // counter for a squished plant, so the blower stayed on the lawn forever.
    let plant = board.plants.get_at(pid as u32).unwrap();
    assert_eq!(plant.state, PlantState::DoingSpecial);
    assert_eq!(plant.disappear_countdown, 200);
    for _ in 0..200 {
        board.update(true);
    }
    assert_eq!(
        board.plants.get_at(pid as u32).unwrap().disappear_countdown,
        0,
        "the countdown reaches zero after 200 more ticks"
    );
    assert!(!board.plants.get_at(pid as u32).unwrap().dead);
    board.update(true);
    assert!(
        board.plants.get_at(pid as u32).unwrap().dead,
        "the blover dies when the counter drops below zero"
    );
}

#[test]
fn an_umbrella_leaf_reflects_a_basketball() {
    // ref: Plant::DoSpecial 4350-4361 + UpdateUmbrella 1646-1666 +
    // Projectile::UpdateLobMotion 597-622 (FindUmbrellaPlant 9187-9197).
    let mut board = lawn();
    let _umbrella = add_ready(&mut board, SeedType::SeedUmbrella, 1, 1);
    let _wallnut = add_ready(&mut board, SeedType::SeedWallnut, 1, 2);
    let mut shot = Projectile::new(
        ProjectileType::ProjectileBasketball,
        ProjectileMotion::MotionLobbed,
        1,
        200.0,
        190.0,
    );
    shot.vel_z = 1.0;
    shot.update_motion(&mut board);
    let umbrella_state = |b: &Board| {
        b.plants
            .iter()
            .find(|(_, p)| p.seed_type == SeedType::SeedUmbrella)
            .unwrap()
            .1
            .state
    };
    assert_eq!(umbrella_state(&board), PlantState::UmbrellaTriggered);
    assert!(!shot.dead, "a triggered umbrella leaf only starts to block");
    assert!(board.pending_sounds.contains(&"FOLEY_UMBRELLA"));
    for _ in 0..5 {
        board.update(true);
    }
    assert_eq!(umbrella_state(&board), PlantState::UmbrellaReflecting);
    let mut shot_again = shot.clone();
    shot_again.update_motion(&mut board);
    assert!(shot_again.dead, "the reflecting umbrella bounces the shot");
    assert!(board.pending_sounds.contains(&"FOLEY_SPLAT"));
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleUmbrellaReflect));
}

#[test]
fn a_gold_magnet_pulls_a_coin_and_banks_it() {
    // ref: UpdateGoldMagnetShroom (2237-2306) + GoldMagnetFindTargets
    // (2183-2216) + FindGoldMagnetTarget (2160-2181)
    let mut board = lawn();
    let _ = add_plant(&mut board, 1, 1, SeedType::SeedGoldMagnet, SeedType::SeedNone);
    let mut coin = Coin::default();
    coin.coin_type = CoinType::CoinSilver;
    coin.coin_motion = CoinMotion::CoinMotionCoin;
    coin.coin_age = 50;
    coin.pos_x = 300.0;
    coin.pos_y = 200.0;
    coin.ground_y = 200;
    coin.vel_y = 0.0;
    let cid = board.coins.alloc(coin).unwrap();
    let mut collected = false;
    for _ in 0..2000 {
        board.update(true);
        if board.base.coins_collected > 0 {
            collected = true;
            break;
        }
    }
    assert!(collected, "the gold magnet pulls the coin in and banks it");
    assert_eq!(board.base.coins_collected, 1, "Coin::GetCoinValue: silver is worth 1");
    assert!(board.pending_player_coins >= 1);
    assert!(board.coins.get_at(cid.index()).map(|c| c.dead).unwrap_or(true));
}

#[test]
fn a_ready_cob_cannon_is_clicked_twice_to_fire_with_a_misclick_guard() {
    // ref: Plant::MouseDown (4184-4201) -> Board::MouseDownCobcannonFire
    // (3564-3583): the first click on a READY cannon arms the target cursor
    // with a 30-tick delay; a click on the lawn then calls CobCannonFire.
    let mut board = lawn();
    let pid = add_ready(&mut board, SeedType::SeedCobcannon, 1, 2);
    board.plants.get_at_mut(pid as u32).unwrap().state = PlantState::CobcannonReady;
    let x = board.grid_to_pixel_x(2);
    let y = board.grid_to_pixel_y(2, 1);
    let outcome = pvz_core::gameplay::board_mouse_down(&mut board, x + 40, y + 40);
    assert_eq!(
        outcome,
        pvz_core::gameplay::ClickOutcome::CobcannonTargeted,
        "clicking a READY cob cannon arms the target cursor"
    );
    assert_eq!(board.cursor_cobcannon, Some(pid));
    assert_eq!(board.base.cob_cannon_cursor_delay_counter, 30);
    // The misclick guard: a click within 100 px of the crosshair while the
    // delay runs is ignored; the cursor is cleared and nothing fires.
    let outcome = pvz_core::gameplay::board_mouse_down(&mut board, x + 50, y + 100);
    assert_eq!(outcome, pvz_core::gameplay::ClickOutcome::CobcannonFired);
    assert_eq!(
        board.plants.get_at(pid as u32).unwrap().state,
        PlantState::CobcannonReady
    );
    assert!(board.cursor_cobcannon.is_none());
    // Select again, let the 30-tick guard run out, then click the lawn: the
    // cannon fires at that point (target x - 47 is stored as mTargetX).
    let outcome = pvz_core::gameplay::board_mouse_down(&mut board, x + 40, y + 40);
    assert_eq!(outcome, pvz_core::gameplay::ClickOutcome::CobcannonTargeted);
    for _ in 0..30 {
        board.update(true);
    }
    let outcome = pvz_core::gameplay::board_mouse_down(&mut board, 600, 480);
    assert_eq!(outcome, pvz_core::gameplay::ClickOutcome::CobcannonFired);
    let plant = board.plants.get_at(pid as u32).unwrap();
    assert_eq!(plant.state, PlantState::CobcannonFiring);
    assert_eq!(plant.target_x, 600 - 47);
    assert_eq!(plant.target_y, 480);
    assert_eq!(plant.shooting_counter, 206);
}
