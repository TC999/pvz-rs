//! Adventure 4-5 (level 35) — the vase-breaker tutorial.
//!
//! ref: Challenge::ScaryPotterPopulate/Start/MalletPot/Update/OpenPot
//! (Challenge.cpp:3534-3940), Board::UpdateLevelEndSequence (1677-1772),
//! PuzzlePhaseComplete/PuzzleNextStageClear (3839-3999).

use pvz_core::board::{Board, CursorPlant};
use pvz_core::challenge::{
    apply_board_effects, challenge_init_level, puzzle_next_stage_clear,
    scary_potter_count_pots, scary_potter_is_completed_on_board,
    scary_potter_open_pot, scary_potter_populate_board,
    scary_potter_start, scary_potter_update,
};
use pvz_core::enums::{
    AdviceType, BackgroundType, CoinMotion, CoinType, GameMode, GridItemState, GridItemType,
    MessageStyle, ParticleEffect, ScaryPotType, SeedType, ZombiePhase, ZombieType,
};
use pvz_core::gameplay::{
    board_mouse_down_with_tool, cancel_cursor_with_effects, ClickOutcome, ShovelButtonRect,
};
use pvz_core::level_end::{self, LevelEndEvent};

fn potter_board() -> Board {
    let mut board = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeAdventure,
    );
    board.base.level = 35;
    board
}

fn populated_board() -> Board {
    let mut board = potter_board();
    scary_potter_populate_board(&mut board);
    board
}

#[test]
fn level_35_init_level_populates_fifteen_pots_for_stage_zero() {
    let mut board = potter_board();
    let effects = challenge_init_level(&board, false);
    apply_board_effects(&mut board, &effects);
    assert_eq!(scary_potter_count_pots(&board), 15);
    assert_eq!(board.challenge.scary_potter_pots, 15);
    assert!(board.grid_items.iter().all(|(_, item)| {
        item.dead || item.grid_item_type == GridItemType::GriditemScaryPot
    }));
    assert!(board
        .grid_items
        .iter()
        .filter(|(_, item)| !item.dead)
        .all(|(_, item)| item.grid_item_state == GridItemState::GriditemStateScaryPotQuestion));
    assert!(!board.is_final_scary_potter_stage());
    board.challenge.survival_stage = 2;
    assert!(board.is_final_scary_potter_stage());
}

#[test]
fn stage_two_and_three_hide_leaf_hints() {
    for (stage, expected) in [(0, 0), (1, 2), (2, 3)] {
        let mut board = potter_board();
        board.challenge.survival_stage = stage;
        scary_potter_populate_board(&mut board);
        let leaves = board
            .grid_items
            .iter()
            .filter(|(_, item)| item.grid_item_state == GridItemState::GriditemStateScaryPotLeaf)
            .count();
        assert_eq!(leaves, expected, "stage {stage}");
        let total = [15, 20, 25][stage as usize];
        assert_eq!(scary_potter_count_pots(&board), total);
    }
}

#[test]
fn start_shows_the_shovel_hint_only_in_adventure() {
    let mut board = potter_board();
    let effects = scary_potter_start(&mut board);
    assert_eq!(board.base.help_index, AdviceType::AdviceUseShovelOnPots);
    assert_eq!(
        effects,
        vec![pvz_core::gameplay::TutorialEffect::Advice {
            label: "[ADVICE_USE_SHOVEL_ON_POTS]",
            style: MessageStyle::MessageStyleHintStay,
        }]
    );
    let mut challenge = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeScaryPotter1,
    );
    challenge.base.level = 35;
    assert!(scary_potter_start(&mut challenge).is_empty());
}

#[test]
fn clicking_a_seed_pot_swings_then_opens_it_into_a_usable_seed_packet() {
    let mut board = populated_board();
    let (id, pot) = board
        .grid_items
        .iter()
        .find(|(_, item)| item.scary_pot_type == ScaryPotType::ScarypotSeed)
        .map(|(id, item)| (id, item.clone()))
        .expect("a seed pot");
    let x = board.grid_to_pixel_x(pot.grid_x) + 40;
    let y = board.grid_to_pixel_y(pot.grid_x, pot.grid_y) + 40;
    let (outcome, _) = board_mouse_down_with_tool(&mut board, x, y, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::MalletPot);
    assert_eq!(
        board.challenge.challenge_state,
        pvz_core::enums::ChallengeState::StatechallengeScaryPotterMalleting
    );
    assert_eq!(board.challenge.challenge_grid_x, pot.grid_x);
    assert_eq!(board.challenge.challenge_grid_y, pot.grid_y);
    assert!(board.pending_sounds.contains(&"FOLEY_SWING"));

    // the hammer is still swinging: nothing opens yet
    assert!(scary_potter_update(&mut board, 0).is_empty());
    assert!(!board.grid_items.get_at(id.index()).unwrap().dead);

    board.base.help_index = AdviceType::AdviceUseShovelOnPots;
    let effects = scary_potter_update(&mut board, 1);
    assert_eq!(
        board.challenge.challenge_state,
        pvz_core::enums::ChallengeState::StatechallengeNormal
    );
    assert!(board.grid_items.get_at(id.index()).unwrap().dead);
    assert!(board.pending_sounds.contains(&"SOUND_BONK"));
    assert!(board.pending_sounds.contains(&"FOLEY_VASE_BREAKING"));
    let coin = board
        .coins
        .iter()
        .find(|(_, coin)| !coin.dead)
        .map(|(_, coin)| coin.clone())
        .expect("a seed-packet coin");
    assert_eq!(coin.coin_type, CoinType::CoinUsableSeedPacket);
    assert_eq!(coin.coin_motion, CoinMotion::CoinMotionFromPlant);
    assert_eq!(coin.usable_seed_type, pot.seed_type.unwrap());
    assert_eq!(coin.pos_x, (board.grid_to_pixel_x(pot.grid_x) + 20) as f32);
    assert_eq!(coin.pos_y, board.grid_to_pixel_y(pot.grid_x, pot.grid_y) as f32);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        pvz_core::gameplay::TutorialEffect::Advice {
            label: "[ADVICE_DESTROY_POTS_TO_FINISH_LEVEL]",
            ..
        }
    )));
    assert_eq!(board.base.help_index, AdviceType::AdviceDestoryPotsToFinisihLevel);
}

#[test]
fn a_zombie_pot_spawns_its_zombie_in_the_row() {
    let mut board = populated_board();
    let (id, pot) = board
        .grid_items
        .iter()
        .find(|(_, item)| item.scary_pot_type == ScaryPotType::ScarypotZombie)
        .map(|(id, item)| (id, item.clone()))
        .expect("a zombie pot");
    scary_potter_open_pot(&mut board, id);
    let zombie = board
        .zombies
        .iter()
        .find(|(_, zombie)| !zombie.dead)
        .map(|(_, zombie)| zombie.clone())
        .expect("the zombie");
    assert_eq!(zombie.zombie_type, pot.zombie_type.unwrap());
    assert_eq!(zombie.row, pot.grid_y);
    assert_eq!(zombie.pos_x, board.grid_to_pixel_x(pot.grid_x) as f32);
    let expected = if zombie.zombie_type == ZombieType::ZombieJackInTheBox {
        10
    } else {
        0
    };
    assert_eq!(zombie.phase_counter, expected);
}

#[test]
fn a_sun_pot_spawns_its_suns_from_the_plant_motion() {
    let mut board = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeScaryPotterEndless,
    );
    board.base.level = 35;
    scary_potter_populate_board(&mut board);
    let (id, pot) = board
        .grid_items
        .iter()
        .find(|(_, item)| item.scary_pot_type == ScaryPotType::ScarypotSun)
        .map(|(id, item)| (id, item.clone()))
        .expect("a sun pot");
    assert!((1..=3).contains(&pot.sun_count));
    scary_potter_open_pot(&mut board, id);
    let suns: Vec<_> = board
        .coins
        .iter()
        .filter(|(_, coin)| !coin.dead)
        .map(|(_, coin)| coin.clone())
        .collect();
    assert_eq!(suns.len() as i32, pot.sun_count);
    for (i, sun) in suns.iter().enumerate() {
        assert_eq!(sun.coin_type, CoinType::CoinSun);
        assert_eq!(sun.coin_motion, CoinMotion::CoinMotionFromPlant);
        assert_eq!(
            sun.pos_x,
            (board.grid_to_pixel_x(pot.grid_x) + 15 * i as i32) as f32
        );
    }
}

#[test]
fn completion_needs_no_pots_and_no_enemy_zombies() {
    let mut board = populated_board();
    assert!(!scary_potter_is_completed_on_board(&board));
    let ids: Vec<_> = board
        .grid_items
        .iter()
        .filter(|(_, item)| !item.dead)
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        board.grid_items.get_at_mut(id.index()).unwrap().dead = true;
    }
    board.challenge.scary_potter_pots = 0;
    assert!(scary_potter_is_completed_on_board(&board));
    let index = pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNormal, 2, 0)
        .expect("zombie");
    board.zombies.get_at_mut(index as u32).unwrap().pos_x = 300.0;
    assert!(!scary_potter_is_completed_on_board(&board));
}

#[test]
fn the_last_pot_starts_the_stage_clear_timer_and_dave_dialogue() {
    let mut board = potter_board();
    scary_potter_populate_board(&mut board);
    let ids: Vec<_> = board
        .grid_items
        .iter()
        .filter(|(_, item)| !item.dead)
        .map(|(id, _)| id)
        .collect();
    // kill every pot except the last seed pot so opening it completes the stage
    let last = ids
        .iter()
        .copied()
        .find(|id| {
            let item = board.grid_items.get_at(id.index()).unwrap();
            item.scary_pot_type == ScaryPotType::ScarypotSeed
        })
        .unwrap();
    for id in &ids {
        if *id != last {
            board.grid_items.get_at_mut(id.index()).unwrap().dead = true;
        }
    }
    scary_potter_open_pot(&mut board, last);
    assert_eq!(board.base.next_survival_stage_counter, 500);
    assert_eq!(board.base.board_fade_out_counter, -1, "the stage clear does not fade");
    assert!(board
        .pending_level_end_events
        .contains(&LevelEndEvent::ClearAdvice));
    assert_eq!(board.challenge.survival_stage, 0);

    // 200 ticks bring the counter from 500 to 300: Dave enters, the stage clears
    let mut all_events = Vec::new();
    for _ in 0..200 {
        all_events.extend(level_end::update_level_end_sequence(&mut board, false, false));
    }
    assert_eq!(board.base.next_survival_stage_counter, 100);
    assert!(all_events.contains(&LevelEndEvent::ScaryPotterDaveTalk(2700)));
    assert_eq!(board.challenge.survival_stage, 1);
    assert!(board.pending_sounds.contains(&"SOUND_HUGE_WAVE"));
    assert_eq!(scary_potter_count_pots(&board), 0);

    // while Dave talks the counter is frozen
    for _ in 0..50 {
        let events = level_end::update_level_end_sequence(&mut board, false, true);
        assert!(events.is_empty());
    }
    assert_eq!(board.base.next_survival_stage_counter, 100);
    for _ in 0..100 {
        level_end::update_level_end_sequence(&mut board, false, false);
    }
    assert_eq!(board.base.next_survival_stage_counter, 0);
    assert!(!board.base.level_complete, "the adventure stage is still running");
}

#[test]
fn the_final_stage_drops_the_level_award_instead_of_a_new_stage() {
    let mut board = potter_board();
    board.challenge.survival_stage = 2;
    scary_potter_populate_board(&mut board);
    let ids: Vec<_> = board
        .grid_items
        .iter()
        .filter(|(_, item)| !item.dead)
        .map(|(id, _)| id)
        .collect();
    for id in &ids[1..] {
        board.grid_items.get_at_mut(id.index()).unwrap().dead = true;
    }
    scary_potter_open_pot(&mut board, ids[0]);
    assert!(board.base.level_award_spawned);
    assert_eq!(board.base.next_survival_stage_counter, 0);
    assert_eq!(board.base.board_fade_out_counter, -1);
    let coin = board
        .coins
        .iter()
        .find(|(_, coin)| coin.coin_type == CoinType::CoinFinalSeedPacket)
        .map(|(_, coin)| coin.clone())
        .expect("the first-clear final seed packet");
    assert_eq!(coin.coin_motion, CoinMotion::CoinMotionCoin);
}

#[test]
fn jack_explosion_opens_only_the_pots_in_the_three_by_three_block() {
    let mut board = populated_board();
    let pick = board
        .grid_items
        .iter()
        .find(|(_, item)| {
            let near = board
                .grid_items
                .iter()
                .filter(|(_, other)| {
                    (other.grid_x - item.grid_x).abs() <= 1
                        && (other.grid_y - item.grid_y).abs() <= 1
                })
                .count();
            let far = board
                .grid_items
                .iter()
                .filter(|(_, other)| {
                    (other.grid_x - item.grid_x).abs() > 1
                        || (other.grid_y - item.grid_y).abs() > 1
                })
                .count();
            near > 0 && far > 0
        })
        .map(|(_, item)| (item.grid_x, item.grid_y))
        .expect("a pot with neighbours");
    let x = board.grid_to_pixel_x(pick.0) + 40;
    let y = board.grid_to_pixel_y(pick.0, pick.1) + 40;
    pvz_core::challenge::scary_potter_jack_explode(&mut board, x, y);
    for (_, item) in board.grid_items.iter() {
        let in_range = (item.grid_x - pick.0).abs() <= 1 && (item.grid_y - pick.1).abs() <= 1;
        assert_eq!(item.dead, in_range, "pot at {:?}", (item.grid_x, item.grid_y));
    }
}

#[test]
fn a_usable_seed_packet_is_picked_up_and_planted_for_free() {
    let mut board = potter_board();
    let coin_id = board
        .add_coin_at(
            200,
            200,
            CoinType::CoinUsableSeedPacket,
            CoinMotion::CoinMotionFromPlant,
        )
        .expect("coin");
    board.coins.get_at_mut(coin_id.index()).unwrap().usable_seed_type = SeedType::SeedPeashooter;
    let (outcome, _) = board_mouse_down_with_tool(&mut board, 205, 205, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::PickedUpUsableSeed);
    assert_eq!(
        board.cursor_plant,
        Some(CursorPlant {
            seed_type: SeedType::SeedPeashooter,
            imitater_type: SeedType::SeedNone,
            seed_bank_index: -1,
        })
    );
    assert_eq!(board.cursor_usable_coin, Some(coin_id.index()));
    let sun_before = board.base.sun_money;
    let px = board.grid_to_pixel_x(2) + 40;
    let py = board.grid_to_pixel_y(2, 2) + 40;
    let (outcome, _) = board_mouse_down_with_tool(&mut board, px, py, ShovelButtonRect::default());
    assert!(matches!(outcome, ClickOutcome::Planted { .. }));
    assert!(board.coins.get_at(coin_id.index()).unwrap().dead);
    assert_eq!(board.base.sun_money, sun_before, "a usable seed packet is free");
    assert!(board.cursor_usable_coin.is_none());
    assert!(board
        .plants
        .iter()
        .any(|(_, plant)| !plant.dead && plant.seed_type == SeedType::SeedPeashooter));
}

#[test]
fn dropping_a_usable_seed_returns_the_packet_to_the_lawn() {
    let mut board = potter_board();
    let coin_id = board
        .add_coin_at(
            200,
            200,
            CoinType::CoinUsableSeedPacket,
            CoinMotion::CoinMotionFromPlant,
        )
        .expect("coin");
    board.coins.get_at_mut(coin_id.index()).unwrap().usable_seed_type = SeedType::SeedPeashooter;
    board_mouse_down_with_tool(&mut board, 205, 205, ShovelButtonRect::default());
    let (outcome, _) = cancel_cursor_with_effects(&mut board, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::Dropped);
    let coin = board.coins.get_at(coin_id.index()).unwrap();
    assert!(!coin.is_being_collected);
    assert_eq!(coin.times_dropped, 1);
    assert!(board.cursor_plant.is_none());
    assert!(board.cursor_usable_coin.is_none());
}

#[test]
fn clicking_a_pot_while_holding_a_seed_falls_through_to_the_planting_rules() {
    let mut board = populated_board();
    let (id, pot) = board
        .grid_items
        .iter()
        .find(|(_, item)| !item.dead)
        .map(|(id, item)| (id, item.clone()))
        .expect("a pot");
    board.cursor_plant = Some(CursorPlant {
        seed_type: SeedType::SeedPeashooter,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    let x = board.grid_to_pixel_x(pot.grid_x) + 40;
    let y = board.grid_to_pixel_y(pot.grid_x, pot.grid_y) + 40;
    let (outcome, _) = board_mouse_down_with_tool(&mut board, x, y, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::NotHere);
    assert!(!board.grid_items.get_at(id.index()).unwrap().dead);
    assert_eq!(
        board.challenge.challenge_state,
        pvz_core::enums::ChallengeState::StatechallengeNormal
    );
}

#[test]
fn puzzle_next_stage_clear_resets_the_board_and_advances_the_stage() {
    let mut board = populated_board();
    let id = board
        .grid_items
        .iter()
        .find(|(_, item)| !item.dead)
        .map(|(id, _)| id)
        .unwrap();
    board
        .grid_items
        .get_at_mut(id.index())
        .unwrap()
        .scary_pot_type = ScaryPotType::ScarypotSeed;
    let coin = board
        .add_coin_at(
            200,
            200,
            CoinType::CoinUsableSeedPacket,
            CoinMotion::CoinMotionFromPlant,
        )
        .unwrap();
    board.challenge.survival_stage = 0;
    let events = puzzle_next_stage_clear(&mut board);
    assert!(events.contains(&LevelEndEvent::ClearAdvice));
    assert_eq!(board.challenge.survival_stage, 1);
    assert_eq!(scary_potter_count_pots(&board), 0);
    assert!(board.coins.get_at(coin.index()).unwrap().dead);
    assert_eq!(board.base.next_survival_stage_counter, 0);
}

#[test]
fn a_jack_in_the_box_explosion_opens_the_nearby_pots_and_dies() {
    let mut board = populated_board();
    let pot = {
        let (_, item) = board
            .grid_items
            .iter()
            .find(|(_, item)| item.grid_x == 7 && item.grid_y == 2)
            .expect("a pot on (7,2)");
        (item.grid_x, item.grid_y)
    };
    // the pot layout puts one on every cell of columns 6..8, rows 0..5
    let pixel_x = board.grid_to_pixel_x(pot.0);
    let pixel_y = board.grid_to_pixel_y(pot.0, pot.1);
    let index = pvz_core::gameplay::add_zombie_in_row(
        &mut board,
        ZombieType::ZombieJackInTheBox,
        pot.1,
        0,
    )
    .expect("the jack spawns");
    let mut zombie = board.zombies.get_at(index as u32).unwrap().clone();
    // centre the explosion on the pot
    zombie.pos_x = (pixel_x + 40 - zombie.width / 2) as f32;
    zombie.pos_y = (pixel_y + 40 - zombie.height / 2) as f32;
    zombie.zombie_phase = ZombiePhase::PhaseJackInTheBoxPopping;
    zombie.phase_counter = 0;
    board.zombies.get_at_mut(index as u32).unwrap().pos_x = zombie.pos_x;
    board.zombies.get_at_mut(index as u32).unwrap().pos_y = zombie.pos_y;
    pvz_core::gameplay::update_zombie_jack_in_the_box(&mut board, index, &mut zombie);
    assert!(zombie.dead);
    assert!(board.pending_sounds.contains(&"FOLEY_EXPLOSION"));
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleJackexplode));
    for (_, item) in board.grid_items.iter() {
        let in_range = (item.grid_x - pot.0).abs() <= 1 && (item.grid_y - pot.1).abs() <= 1;
        assert_eq!(item.dead, in_range, "pot {:?}", (item.grid_x, item.grid_y));
    }
}

#[test]
fn a_stage_two_jack_pot_spawns_a_jack_that_pops_after_ten_ticks() {
    let mut board = potter_board();
    board.challenge.survival_stage = 2;
    scary_potter_populate_board(&mut board);
    let (id, _) = board
        .grid_items
        .iter()
        .find(|(_, item)| {
            item.scary_pot_type == ScaryPotType::ScarypotZombie
                && item.zombie_type == Some(ZombieType::ZombieJackInTheBox)
        })
        .map(|(id, item)| (id, item.clone()))
        .expect("the stage-two jack pot");
    scary_potter_open_pot(&mut board, id);
    let zombie = board
        .zombies
        .iter()
        .find(|(_, zombie)| zombie.zombie_type == ZombieType::ZombieJackInTheBox)
        .map(|(_, zombie)| zombie.clone())
        .expect("the jack zombie");
    assert_eq!(zombie.phase_counter, 10);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseJackInTheBoxRunning);
}
#[test]
fn killing_the_last_zombie_after_the_last_pot_also_clears_the_stage() {
    let mut board = populated_board();
    let (id, _) = board
        .grid_items
        .iter()
        .find(|(_, item)| item.scary_pot_type == ScaryPotType::ScarypotZombie)
        .map(|(id, item)| (id, item.clone()))
        .expect("a zombie pot");
    let ids: Vec<_> = board
        .grid_items
        .iter()
        .filter(|(_, item)| !item.dead)
        .map(|(id, _)| id)
        .collect();
    for other in ids {
        if other != id {
            board.grid_items.get_at_mut(other.index()).unwrap().dead = true;
        }
    }
    // opening the last pot puts a zombie on screen, so the stage is not done yet
    scary_potter_open_pot(&mut board, id);
    assert_eq!(board.base.next_survival_stage_counter, 0);
    let zombie_index = board
        .zombies
        .iter()
        .find(|(_, zombie)| !zombie.dead)
        .map(|(id, _)| id.index() as usize)
        .expect("the zombie");
    // killing it reaches Zombie::TrySpawnLevelAward, whose scary-potter branch
    // runs PuzzlePhaseComplete instead of dropping a coin (Zombie.cpp:7151-7184)
    pvz_core::level_end::die_no_loot(&mut board, zombie_index, false);
    assert_eq!(board.base.next_survival_stage_counter, 500);
    assert!(board.base.level_award_spawned);
    assert!(board
        .pending_level_end_events
        .contains(&LevelEndEvent::ClearAdvice));
}
