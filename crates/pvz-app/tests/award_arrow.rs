//! The award coin's bounce arrow / glow: the C++ detaches the particle system
//! the moment the coin is collected (Coin.cpp:1225-1227), and the attachment
//! dies with the board, so neither the arrow nor its glow can outlive them.

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{CoinMotion, CoinType, ParticleEffect};
use pvz_particle::ParticleEffect as HolderEffect;

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

/// A playing adventure board with the particle definitions loaded.
fn session_with_defs(pak: &Path) -> AppSession {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    let source = pvz_asset::ResourceSource {
        pak: store.pak(),
        dir: None,
    };
    let loaded = session.load_particle_definitions(&source);
    assert!(loaded > 0, "the pak carries particle definitions");
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    session
}

/// Run the board forward, turning the queued spawns into live systems.
fn run(session: &mut AppSession, ticks: usize) {
    for _ in 0..ticks {
        if let Some(board) = session.board.as_mut() {
            board.update(true);
        }
        session.drain_particle_requests();
        session.update_particles();
    }
}

fn arrow_systems(session: &AppSession, effect: HolderEffect) -> usize {
    session
        .particles
        .systems()
        .iter()
        .filter(|system| system.effect == effect)
        .count()
}

#[test]
fn collecting_the_award_coin_kills_its_arrow_and_glow() {
    let Some(pak) = pak() else {
        return;
    };
    let mut session = session_with_defs(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.base.level = 9;
        assert!(board
            .add_coin_at(360, 260, CoinType::CoinTrophy, CoinMotion::CoinMotionCoin)
            .is_some());
    }
    // let the trophy fall, land and raise its arrow
    run(&mut session, 120);
    let arrow = arrow_systems(&session, HolderEffect::ParticleAwardPickupArrow);
    assert_eq!(arrow, 1, "the landed trophy shows its bounce arrow");
    assert!(
        session
            .particle_attachments
            .iter()
            .any(|(_, effect, _)| *effect == ParticleEffect::ParticleAwardPickupArrow),
        "the arrow is attached to the coin, so the collect can find it"
    );

    // click it the way the player does
    let click = {
        let board = session.board.as_ref().expect("the board is up");
        board
            .coins
            .iter()
            .find(|(_, coin)| !coin.dead)
            .map(|(_, coin)| {
                let rect = coin.hit_rect();
                (rect.x + rect.width / 2, rect.y + rect.height / 2)
            })
            .expect("the trophy is on the lawn")
    };
    {
        let board = session.board.as_mut().expect("the board is up");
        let outcome = pvz_core::gameplay::board_mouse_down(board, click.0, click.1);
        assert_eq!(
            outcome,
            pvz_core::gameplay::ClickOutcome::CollectedCoin,
            "the click lands on the trophy"
        );
    }
    // ref: Coin.cpp:1225-1227 -- the detach happens on the collect tick
    run(&mut session, 1);
    assert_eq!(
        arrow_systems(&session, HolderEffect::ParticleAwardPickupArrow),
        0,
        "the arrow dies with the detach, it does not play out its loop"
    );
    assert!(
        !session
            .particle_attachments
            .iter()
            .any(|(_, effect, _)| *effect == ParticleEffect::ParticleAwardPickupArrow),
        "the attachment row is gone too"
    );
}

#[test]
fn a_new_level_does_not_inherit_the_old_boards_arrow() {
    let Some(pak) = pak() else {
        return;
    };
    let mut session = session_with_defs(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.add_coin_at(360, 260, CoinType::CoinTrophy, CoinMotion::CoinMotionCoin);
    }
    run(&mut session, 120);
    assert_eq!(
        arrow_systems(&session, HolderEffect::ParticleAwardPickupArrow),
        1
    );

    // a fresh level tears the old board down without collecting the trophy
    session.pre_new_game();
    assert_eq!(
        arrow_systems(&session, HolderEffect::ParticleAwardPickupArrow),
        0,
        "the attachment dies with the board"
    );
}
