//! Whack-a-Zombie (adventure 2-5, level 15) — the hammer cursor.
//!
//! ref: Challenge::StartLevel (185-199), Challenge::MouseDownWhackAZombie
//! (945-991), Challenge::ClearCursor (1120-1131), Challenge::WhackAZombieUpdate
//! (4905-4921), Board::UpdateCursor (2902-3001).

use pvz_core::board::{Board, CursorPlant, CursorTool};
use pvz_core::challenge::{
    apply_board_effects, challenge_start_level, update_challenge_seed_bank, whack_a_zombie_update,
};
use pvz_core::enums::{
    BackgroundType, CoinMotion, CoinType, GameMode, HelmType, ParticleEffect, RenderLayer,
    TutorialState, ZombieType,
};
use pvz_core::gameplay::{
    add_zombie_in_row, board_mouse_down_with_tool, cancel_cursor_with_effects, clear_cursor,
    cursor_kind, ClickOutcome, CursorKind, ShovelButtonRect,
};
use pvz_core::level_init::{init_level, InitLevelFacts};

fn whack_board() -> Board {
    let mut board = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeAdventure,
    );
    board.base.level = 15;
    board.base.num_waves = 8;
    board.base.current_wave = 0;
    board.cursor_tool = Some(CursorTool::Hammer);
    board.cursor_hammer_anim_time = 1.0;
    board
}

/// Spawn a zombie and park it at (x, 280) so `rect()` is (x+36, 280, 42, 115).
fn spawn(board: &mut Board, zombie_type: ZombieType, row: i32, x: f32) -> usize {
    let index = add_zombie_in_row(board, zombie_type, row, 0).expect("zombie spawns");
    let z = board.zombies.get_at_mut(index as u32).expect("slot");
    z.pos_x = x;
    z.pos_y = 280.0;
    z.vel_x = 0.0;
    index
}

/// The click whose circle (pointer, y-20, r=45) lands squarely on the body.
const CLICK: (i32, i32) = (357, 330);

#[test]
fn start_level_hands_out_the_hammer_and_holds_its_last_frame() {
    // ref: Challenge::StartLevel (187-199) + Challenge::ClearCursor (1127-1130)
    let mut board = whack_board();
    board.cursor_tool = None;
    let effects = challenge_start_level(&board);
    let for_shell = apply_board_effects(&mut board, &effects);
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
    assert_eq!(board.cursor_hammer_anim_time, 1.0);
    assert_eq!(board.base.zombie_countdown, 200);
    assert!(!for_shell
        .iter()
        .any(|e| matches!(e, pvz_core::challenge::ChallengeEffect::SetCursorHammer)));
}

#[test]
fn a_bare_zombie_dies_to_one_swing_with_bonk_pow_and_the_hammer_returns() {
    // ref: Challenge::MouseDownWhackAZombie (945-991)
    let mut board = whack_board();
    let index = spawn(&mut board, ZombieType::ZombieNormal, 2, 300.0);
    board.pending_sounds.clear();
    board.pending_particles.clear();

    let (outcome, effects) =
        board_mouse_down_with_tool(&mut board, CLICK.0, CLICK.1, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::Hammered);
    assert!(
        effects.is_empty(),
        "the whack lesson has no tutorial effects"
    );

    // the swing resets the cursor reanimation to 0.2 and plays FOLEY_SWING
    assert_eq!(board.cursor_hammer_anim_time, 0.2);
    assert!(board.pending_sounds.contains(&"FOLEY_SWING"));
    assert!(board.pending_sounds.contains(&"FOLEY_BONK"));
    // DieWithLoot: dead at once, no death animation, award not due mid-level
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert!(zombie.dead);
    assert!(!board.base.level_award_spawned);
    // PARTICLE_POW at (x-3, y+9) on RENDER_LAYER_ABOVE_UI
    let pow = board
        .pending_particles
        .iter()
        .find(|p| p.effect == ParticleEffect::ParticlePow)
        .expect("the POW particle");
    assert_eq!((pow.x, pow.y), ((CLICK.0 - 3) as f32, (CLICK.1 + 9) as f32));
    assert_eq!(
        pow.render_order,
        Board::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0)
    );
    // ClearCursor empties the hand, then the challenge hands the hammer back
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
}

#[test]
fn a_traffic_cone_takes_the_hit_and_clanks_but_the_zombie_survives() {
    // ref: 970-982 -- HELMTYPE_TRAFFIC_CONE plays FOLEY_PLASTIC_HIT and takes 900
    let mut board = whack_board();
    let index = spawn(&mut board, ZombieType::ZombieTrafficCone, 2, 300.0);
    assert_eq!(
        board.zombies.get_at(index as u32).unwrap().helm_type,
        HelmType::HelmtypeTrafficCone
    );
    board.pending_sounds.clear();

    let (outcome, _) =
        board_mouse_down_with_tool(&mut board, CLICK.0, CLICK.1, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::Hammered);
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert!(!zombie.dead, "the armour, not the body, took the swing");
    assert_eq!(
        zombie.helm_type,
        HelmType::HelmtypeNone,
        "the cone is knocked off"
    );
    assert!(board.pending_sounds.contains(&"FOLEY_PLASTIC_HIT"));
    assert!(!board.pending_sounds.contains(&"FOLEY_BONK"));
    assert!(board.pending_particles.is_empty());
    assert_eq!(board.cursor_hammer_anim_time, 0.2);
}

#[test]
fn a_pail_absorbs_the_swing_with_the_shield_clank() {
    // ref: 972-981 -- HELMTYPE_PAIL plays FOLEY_SHIELD_HIT and its 1100 hp
    // survives one 900 hit, so the pail stays on
    let mut board = whack_board();
    let index = spawn(&mut board, ZombieType::ZombiePail, 2, 300.0);
    assert_eq!(
        board.zombies.get_at(index as u32).unwrap().helm_type,
        HelmType::HelmtypePail
    );
    board.pending_sounds.clear();

    board_mouse_down_with_tool(&mut board, CLICK.0, CLICK.1, ShovelButtonRect::default());
    let zombie = board.zombies.get_at(index as u32).unwrap();
    assert!(!zombie.dead);
    assert_eq!(zombie.helm_type, HelmType::HelmtypePail);
    assert!(board.pending_sounds.contains(&"FOLEY_SHIELD_HIT"));
    assert!(!board.pending_sounds.contains(&"FOLEY_BONK"));
}

#[test]
fn the_swing_only_touches_the_front_most_zombie() {
    // ref: 960-963 -- the highest mRenderOrder under the circle wins
    let mut board = whack_board();
    let back = spawn(&mut board, ZombieType::ZombieNormal, 2, 300.0);
    let front = spawn(&mut board, ZombieType::ZombieNormal, 2, 310.0);
    board.zombies.get_at_mut(back as u32).unwrap().render_order = 5;
    board.zombies.get_at_mut(front as u32).unwrap().render_order = 10;

    board_mouse_down_with_tool(&mut board, CLICK.0, CLICK.1, ShovelButtonRect::default());
    assert!(board.zombies.get_at(front as u32).unwrap().dead);
    assert!(!board.zombies.get_at(back as u32).unwrap().dead);
}

#[test]
fn a_swing_at_empty_grass_still_animates_and_swings_at_nothing() {
    // ref: 947-948 -- the animation reset and FOLEY_SWING happen before the
    // zombie scan; a miss has no other effect
    let mut board = whack_board();
    board.pending_sounds.clear();
    let (outcome, effects) =
        board_mouse_down_with_tool(&mut board, 600, 500, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::Hammered);
    assert!(effects.is_empty());
    assert_eq!(board.cursor_hammer_anim_time, 0.2);
    assert_eq!(board.pending_sounds, vec!["FOLEY_SWING"]);
    assert!(board.pending_particles.is_empty());
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
}

#[test]
fn a_coin_blocks_the_hammer_and_gets_collected_instead() {
    // ref: MouseHitTest (4142-4165) -- the coin hit test runs before the
    // challenge sees the click; Challenge::MouseDown (1074-1079) only fires
    // on OBJECT_TYPE_NONE
    let mut board = whack_board();
    board.add_coin_at(
        CLICK.0,
        CLICK.1,
        CoinType::CoinSun,
        CoinMotion::CoinMotionCoin,
    );
    let (outcome, _) =
        board_mouse_down_with_tool(&mut board, CLICK.0, CLICK.1, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::CollectedCoin);
    assert_eq!(
        board.cursor_hammer_anim_time, 1.0,
        "no swing for a coin click"
    );
}

#[test]
fn clear_cursor_hands_the_hammer_back_until_the_award_is_out() {
    // ref: Challenge::ClearCursor (1127-1130)
    let mut board = whack_board();
    board.cursor_plant = None;
    clear_cursor(&mut board, ShovelButtonRect::default());
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
    board.base.level_award_spawned = true;
    clear_cursor(&mut board, ShovelButtonRect::default());
    assert_eq!(board.cursor_tool, None);
}

#[test]
fn a_right_click_does_not_put_the_hammer_away() {
    // ref: Board::MouseDownWithTool's tool list (3982-3988) has no hammer
    let mut board = whack_board();
    board.pending_sounds.clear();
    let (outcome, _) = cancel_cursor_with_effects(&mut board, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::Nothing);
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
    assert!(!board.pending_sounds.contains(&"FOLEY_DROP"));
}

#[test]
fn the_os_cursor_hides_under_the_hammer_except_over_clickable_plates() {
    // ref: Board::UpdateCursor (2930-2999) -- showFinger wins over hideCursor
    let board = whack_board();
    assert_eq!(
        cursor_kind(&board, 600, 500, false, None),
        CursorKind::Hidden
    );
    assert_eq!(cursor_kind(&board, 600, 500, true, None), CursorKind::Hand);
}

#[test]
fn the_lesson_climbs_once_the_player_has_sun() {
    // ref: Challenge::WhackAZombieUpdate (4905-4921)
    let mut board = whack_board();
    whack_a_zombie_update(&mut board);
    assert_eq!(board.base.tutorial_state, TutorialState::TutorialOff);

    board.base.sun_money = 25;
    whack_a_zombie_update(&mut board);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialWhackAZombieBeforePickSeed
    );
    assert_eq!(board.base.tutorial_timer, 1500);

    board.base.tutorial_timer = 0;
    whack_a_zombie_update(&mut board);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialWhackAZombiePickSeed
    );
    assert_eq!(board.base.tutorial_timer, 400);

    board.base.tutorial_timer = 0;
    whack_a_zombie_update(&mut board);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialWhackAZombieCompleted
    );
}

#[test]
fn the_hidden_seed_bank_slides_in_only_once_there_is_sun() {
    // ref: Challenge::Update (1923-1933)
    let mut board = whack_board();
    board.seed_bank.y = -50;
    update_challenge_seed_bank(&mut board);
    assert_eq!(board.seed_bank.y, -50);
    board.base.sun_money = 25;
    update_challenge_seed_bank(&mut board);
    assert_eq!(board.seed_bank.y, -48);
    board.seed_bank.y = -1;
    update_challenge_seed_bank(&mut board);
    assert_eq!(board.seed_bank.y, 0);
}

#[test]
fn a_non_whack_level_keeps_its_shovel_behaviour() {
    // regression: the hammer branch must not arm the challenge click on a
    // normal lawn
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 1;
    board.cursor_tool = Some(CursorTool::Shovel);
    let (outcome, _) =
        board_mouse_down_with_tool(&mut board, 600, 500, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::Dropped);
    assert_eq!(board.cursor_tool, None);
}

#[test]
fn adventure_2_5_opens_with_no_sun_and_the_three_grave_risers() {
    // ref: Board::InitLevel (1339-1343) + InitZombieWavesForLevel (1139-1143)
    let mut board = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeAdventure,
    );
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level: 15,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: true,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    assert!(board.is_whack_a_zombie_level());
    assert_eq!(board.base.sun_money, 0, "2-5 opens without sun");
    assert_eq!(board.base.num_waves, 8);
    for zombie in [
        ZombieType::ZombieNormal,
        ZombieType::ZombieTrafficCone,
        ZombieType::ZombiePail,
    ] {
        assert!(
            board.base.zombie_allowed[zombie as usize],
            "{zombie:?} allowed"
        );
    }
    assert!(!board.base.zombie_allowed[ZombieType::ZombieYeti as usize]);
    // the three whack packets: potato mine, grave buster, cherry bomb
    assert_eq!(
        board.seed_packets[0].packet_type,
        pvz_core::enums::SeedType::SeedPotatomine
    );
    assert_eq!(
        board.seed_packets[1].packet_type,
        pvz_core::enums::SeedType::SeedGravebuster
    );
    assert_eq!(
        board.seed_packets[2].packet_type,
        pvz_core::enums::SeedType::SeedCherrybomb
    );
}

#[test]
fn picking_a_packet_trades_the_hammer_for_the_seed() {
    // ref: SeedPacket::MouseDown (830-836) -- one cursor-type field, so the
    // seed in hand replaces the hammer until ClearCursor hands it back
    let mut board = whack_board();
    // the whack lesson only lets a packet be picked up once there is sun
    board.base.sun_money = 100;
    board.seed_bank.num_packets = 1;
    let packet = &mut board.seed_packets[0];
    packet.packet_type = pvz_core::enums::SeedType::SeedPotatomine;
    packet.x = 0;
    packet.y = 8;
    packet.active = true;
    let (outcome, _) = board_mouse_down_with_tool(&mut board, 20, 20, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::PickedUp { packet: 0 });
    assert!(board.cursor_plant.is_some());
    assert_eq!(
        board.cursor_tool, None,
        "the hammer is hidden while a seed is in hand"
    );
}

#[test]
fn an_invalid_whack_planting_returns_the_seed_and_the_hammer() {
    // ref: Board::MouseDownWithPlant (3742-3746) -- the whack-a-zombie level
    // drops an unplantable seed straight back and plays FOLEY_DROP
    let mut board = whack_board();
    board.seed_bank.num_packets = 1;
    let packet = &mut board.seed_packets[0];
    packet.packet_type = pvz_core::enums::SeedType::SeedGravebuster;
    packet.x = 0;
    packet.y = 8;
    packet.active = false;
    board.cursor_plant = Some(CursorPlant {
        seed_type: pvz_core::enums::SeedType::SeedGravebuster,
        imitater_type: pvz_core::enums::SeedType::SeedNone,
        seed_bank_index: 0,
    });
    board.cursor_tool = None;
    board.pending_sounds.clear();
    // a valid lawn cell with no gravestone: the grave buster refuses it
    let (outcome, _) =
        board_mouse_down_with_tool(&mut board, 200, 300, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::NotHere);
    assert!(board.cursor_plant.is_none());
    assert!(board.seed_packets[0].active, "the packet is usable again");
    assert!(board.pending_sounds.contains(&"FOLEY_DROP"));
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
}
