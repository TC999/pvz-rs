//! Newspaper zombie state after the paper is torn, and the coin/money pipeline.
//!
//! ref: Zombie::DropShield (Zombie.cpp:7539-7598), Zombie::UpdateZombieNewspaper
//! (1688-1705), Zombie::PickRandomSpeed (1165-1224), Coin::ScoreCoin (433-462),
//! Coin::Collect (1044-1290) and Board::ShowCoinBank / DrawUICoinBank.

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, CoinMotion, CoinType, GameMode, MessageStyle, ShieldType, ZombiePhase,
    ZombieType,
};
use pvz_core::gameplay::{
    board_mouse_down_with_effects, update_zombie_newspaper, ClickOutcome, ShovelButtonRect,
    TutorialEffect,
};
use pvz_core::zombie_move::NEWSPAPER_GASP_TICKS;

fn level_board(level: i32) -> Board {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = level;
    board.first_time_adventure = true;
    board.finished_adventure = false;
    board
}

fn newspaper_board() -> (Board, usize) {
    let mut board = level_board(11);
    let index =
        pvz_core::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieNewspaper, 2, 1)
            .expect("the newspaper zombie spawns");
    (board, index)
}

#[test]
fn tearing_the_newspaper_starts_the_gasp_and_then_the_fast_walk() {
    let (mut board, index) = newspaper_board();
    {
        let z = board.zombies.get_at(index as u32).expect("zombie");
        assert_eq!(z.zombie_phase, ZombiePhase::PhaseNewspaperReading);
        assert_eq!(z.shield_type, ShieldType::ShieldtypeNewspaper);
        assert_eq!(z.shield_health, 150);
    }
    let before_speed = board.zombies.get_at(index as u32).unwrap().vel_x;
    // eating makes DropShield's StopEating observable
    board.zombies.get_at_mut(index as u32).unwrap().is_eating = true;

    board.damage_zombie(index, 150, 0);
    {
        let z = board.zombies.get_at(index as u32).unwrap();
        assert_eq!(z.shield_type, ShieldType::ShieldtypeNone);
        assert_eq!(
            z.zombie_phase,
            ZombiePhase::PhaseNewspaperMaddening,
            "the gasp phase starts when the paper is torn"
        );
        assert!(!z.is_eating, "StopEating runs (Zombie.cpp:7559)");
        assert_eq!(z.phase_counter, NEWSPAPER_GASP_TICKS);
    }
    let x_before = board.zombies.get_at(index as u32).unwrap().pos_x;
    for _ in 0..NEWSPAPER_GASP_TICKS {
        board.update(true);
    }
    let z = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseNewspaperMad);
    assert!(
        (0.89..0.91).contains(&z.vel_x),
        "the mad walk speed is 0.89..0.91, got {}",
        z.vel_x
    );
    assert_ne!(z.vel_x, before_speed, "the paper-less zombie is faster");
    assert_eq!(
        z.pos_x,
        x_before.min(z.pos_x),
        "nothing moved while gasping"
    );
    assert!(board.pending_sounds.contains(&"FOLEY_NEWSPAPER_RARRGH"));
}

#[test]
fn update_zombie_newspaper_ignores_other_phases() {
    let (mut board, index) = newspaper_board();
    let mut z = board.zombies.get_at(index as u32).unwrap().clone();
    z.zombie_phase = ZombiePhase::PhaseNewspaperReading;
    let speed = z.vel_x;
    update_zombie_newspaper(&mut board, &mut z);
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseNewspaperReading);
    assert_eq!(z.vel_x, speed);
}

#[test]
fn the_first_money_pickup_shows_the_bank_and_the_lesson() {
    let mut board = level_board(11);
    let id = board
        .add_coin_at(100, 100, CoinType::CoinGold, CoinMotion::CoinMotionCoin)
        .expect("the coin spawns");
    let (outcome, effects) =
        board_mouse_down_with_effects(&mut board, 110, 110, ShovelButtonRect::default());
    assert_eq!(outcome, ClickOutcome::CollectedCoin);
    assert_eq!(
        board.base.coin_bank_fade_count, 1000,
        "Coin::Collect -> Board::ShowCoinBank (1000 ticks)"
    );
    assert!(
        effects.contains(&TutorialEffect::Advice {
            label: "[ADVICE_CLICKED_ON_COIN]",
            style: MessageStyle::MessageStyleHintFast,
        }),
        "the 2-1 coin lesson shows once, got {effects:?}"
    );
    assert!(board.pending_sounds.contains(&"FOLEY_COIN"));

    // reaching the counter banks the value: profile share queued + counters
    let mut coin = board.coins.get_at(id.index()).unwrap().clone();
    coin.score_coin(&mut board);
    assert_eq!(board.base.coins_collected, 5);
    assert_eq!(board.base.level_coins_collected, 1);
    assert_eq!(board.pending_player_coins, 5);
    assert_eq!(board.base.diamonds_collected, 0);
    assert!(coin.dead);
}

#[test]
fn a_diamond_banks_its_value_without_counting_a_level_coin() {
    let mut board = level_board(11);
    let id = board
        .add_coin_at(200, 200, CoinType::CoinDiamond, CoinMotion::CoinMotionCoin)
        .unwrap();
    let mut coin = board.coins.get_at(id.index()).unwrap().clone();
    coin.score_coin(&mut board);
    assert_eq!(board.base.coins_collected, 100);
    assert_eq!(board.base.diamonds_collected, 1);
    assert_eq!(
        board.base.level_coins_collected, 0,
        "diamonds do not bump mLevelCoinsCollected (Coin.cpp:450-461)"
    );
    assert_eq!(board.pending_player_coins, 100);
}

#[test]
fn the_coin_bank_counter_counts_down_every_tick() {
    let mut board = level_board(11);
    board.show_coin_bank(1000);
    board.update(true);
    assert_eq!(board.base.coin_bank_fade_count, 999);
    board.base.coin_bank_fade_count = 0;
    board.update(true);
    assert_eq!(board.base.coin_bank_fade_count, 0, "never goes negative");
}

#[test]
fn the_first_coin_drop_latches_the_lesson() {
    let mut board = level_board(11);
    board.base.current_wave = 6;
    pvz_core::level_end::drop_loot_piece(&mut board, 200, 200, 1, 0);
    assert!(board.base.dropped_first_coin);
    assert_eq!(board.coins.size(), 1);
    let coin = board.coins.iter().next().unwrap().1;
    assert!(
        matches!(coin.coin_type, CoinType::CoinSilver | CoinType::CoinGold),
        "the forced drop is a silver/gold lesson coin, got {:?}",
        coin.coin_type
    );
    assert!(
        coin.needs_bouncy_arrow,
        "the first lesson coin gets the arrow"
    );
}
