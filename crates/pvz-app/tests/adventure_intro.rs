//! Starting Adventure on a *second* (or freshly created) profile.
//!
//! Repro: two profiles exist and the second one is brand new (level 1).
//! Clicking Adventure on it showed a scrambled 1-1: six lawn mowers, a pool
//! lawn, a seed bank with no packets in it and no advice line.
//!
//! Two separate defects produced that picture:
//! 1. the selector routed a first-time level 1 to `GAMEMODE_INTRO`, which is
//!    the *opening cinematic* and not a level at all; its board is
//!    `BACKGROUND_3_POOL` (Board.cpp:941), so the "1-1" was a pool lawn whose
//!    six plantable rows each got a mower, and `IsAdventureMode()` answered
//!    false for it, which also skipped the fixed seed bank;
//! 2. the seed chooser screen was never ticked, so even the levels that do
//!    have one left the bank empty and Lets Rock could never be pressed.

use pvz_app::profile_store::ProfileStore;
use pvz_app::scene::{
    apply_exit, route_starting_game, start_selector_countdown, tick, AppSession, Scene, SceneEvent,
    SceneExit,
};
use pvz_core::enums::{BackgroundType, GameMode, PlantRowType, SeedType};
use pvz_ui::seed_chooser::{ChosenSeedState, ChooserContext, SeedChooserScreen};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pvz-rs-intro-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn board_details(session: &AppSession) -> (i32, i32, Vec<SeedType>, Vec<i32>) {
    let board = session.board.as_ref().expect("the board is up");
    let mowers = (0..board.lawn_mowers.max_used_count())
        .filter(|index| board.lawn_mowers.get_at(*index).is_some())
        .count() as i32;
    let rows = (0..6).map(|row| board.plant_row(row) as i32).collect();
    let packets = board
        .seed_packets
        .iter()
        .take(board.seed_bank.num_packets.max(0) as usize)
        .map(|packet| packet.packet_type)
        .collect();
    (board.seed_bank.num_packets, mowers, packets, rows)
}

#[test]
fn a_second_profile_starts_a_normal_level_1_1() {
    let dir = temp_dir("second-profile");
    {
        let mut store = ProfileStore::new(&dir);
        store.load().unwrap();
        let mut dave = store.add_profile("Dave").unwrap();
        dave.level = 6;
        store.save_details(&dave).unwrap();
        store.add_profile("Penny");
    }

    // boot remembers nobody; Penny is switched to from the selector
    let mut session = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    assert!(session.switch_user("Penny"), "Penny exists");
    session.scene = Scene::Selector;
    assert_eq!(
        session.player.as_ref().unwrap().level,
        1,
        "she is brand new"
    );

    // GameSelector::ClickedAdventure -> the 450 tick countdown -> the route
    start_selector_countdown(&mut session, &mut Vec::new());
    session.starting_game_counter = 451;
    tick(&mut session, 1.0, &mut Vec::new());
    // ref: CutScene::UpdateIntro (2236-2239) -- the cinematic loads its own
    // board on its first film tick (mCutsceneTime == 10), not at StartLevelIntro
    tick(&mut session, 1.0, &mut Vec::new());

    // ref: GameSelector.cpp:771-774 -- the first run opens with the cinematic,
    // and the cinematic is a board of its own: the pool lawn (Board.cpp:941)
    // with a full garden planted over it (LoadIntroBoard 1795-1838)
    let board = session.board.as_ref().expect("the intro board is up");
    assert_eq!(
        board.game_mode,
        GameMode::GamemodeIntro,
        "a brand-new profile opens with the intro cinematic"
    );
    assert_eq!(
        board.base.background,
        pvz_core::enums::BackgroundType::Background3Pool,
        "the cinematic's own lawn is the pool"
    );
    assert_eq!(session.scene, Scene::LevelIntro);
    assert!(
        board.plants.max_used_count() > 20,
        "the cinematic lawn is fully planted (got {})",
        board.plants.max_used_count()
    );
    // The horde survives the tick: the cinematic plants its own lawn, so the
    // level's stock street preview lined up on top of it changes nothing.
    {
        let board = session.board.as_ref().unwrap();
        assert_eq!(
            board.zombies.max_used_count(),
            16,
            "the cinematic horde is on the lawn"
        );
    }
    // the cinematic never opens a seed chooser
    assert!(session.chooser.is_none());

    // ref: CutScene::UpdateIntro (2232-2263) -- the film runs to
    // TimeIntro_End and then starts the real adventure
    let mut events = Vec::new();
    let mut guard = 0;
    while session.game_mode == GameMode::GamemodeIntro && guard < 2000 {
        tick(&mut session, 1.0, &mut events);
        guard += 1;
    }
    assert_eq!(
        session.game_mode,
        GameMode::GamemodeAdventure,
        "the cinematic hands over to the adventure"
    );
    assert!(
        events.contains(&pvz_app::scene::SceneEvent::Sound("SOUND_SIREN")),
        "the siren plays during the film"
    );
    assert!(
        events.contains(&pvz_app::scene::SceneEvent::Sound("SOUND_HUGE_WAVE")),
        "the logo flash plays"
    );

    // now the real 1-1: the day lawn, one mower, and the tutorial's packet
    let (num_packets, mowers, packets, rows) = board_details(&session);
    assert_eq!(
        session.board.as_ref().unwrap().base.background,
        pvz_core::enums::BackgroundType::Background1Day,
        "1-1 is the day lawn"
    );
    // ref: InitLevel (996-1004) -- rows 0/1/3/4 are still dirt
    assert_eq!(rows[0], PlantRowType::PlantrowDirt as i32);
    assert_eq!(rows[1], PlantRowType::PlantrowDirt as i32);
    assert_eq!(rows[2], PlantRowType::PlantrowNormal as i32);
    assert_eq!(rows[3], PlantRowType::PlantrowDirt as i32);
    assert_eq!(rows[4], PlantRowType::PlantrowDirt as i32);
    // ref: InitLawnMowers (1588-1609) -- only the sodded row is mown
    assert_eq!(mowers, 1, "one mower on the only sodded row");
    // ref: GetSeedsAvailable(level 1) == GetAwardSeedForLevel(1) == 1
    assert_eq!(num_packets, 1);
    assert_eq!(
        packets,
        vec![SeedType::SeedPeashooter],
        "1-1's bank is the tutorial's single Peashooter packet"
    );
    // ref: InitLevel 1348-1355 -- a first-time level 1 opens at 150 sun
    assert_eq!(
        session.board.as_ref().unwrap().base.sun_money,
        150,
        "the first level's opening sun"
    );

    // and the tutorial's advice line once play starts
    let mut guard = 0;
    while session.scene != Scene::Playing && guard < 4000 {
        tick(&mut session, 1.0, &mut events);
        if events.contains(&pvz_app::scene::SceneEvent::StartPlaying) {
            apply_exit(&mut session, SceneExit::IntroFinished, &mut events);
        }
        guard += 1;
    }
    assert_eq!(session.scene, Scene::Playing, "the intro finished");
    assert_eq!(
        session.message.label, "[ADVICE_CLICK_SEED_PACKET]",
        "the tutorial asks the player to click the packet"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_level_with_a_chooser_fills_the_bank_and_starts() {
    // Level 8 of a first playthrough is the first one with a seed chooser
    // (ChooseSeedsOnCurrentLevel is false up to level 7), and the chooser is
    // the only thing that fills the bank there.
    let dir = temp_dir("chooser");
    {
        let mut store = ProfileStore::new(&dir);
        store.load().unwrap();
        let mut penny = store.add_profile("Penny").unwrap();
        penny.level = 8;
        store.save_details(&penny).unwrap();
    }

    let mut session = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    route_starting_game(&mut session, &mut events);
    assert!(
        session
            .board
            .as_ref()
            .map(|b| b.choose_seeds_on_current_level(false))
            .unwrap_or(false),
        "level 8 asks the player to choose"
    );

    // run the intro until the chooser slides in
    let mut guard = 0;
    while session.scene != Scene::SeedChoosing && guard < 4000 {
        tick(&mut session, 1.0, &mut events);
        guard += 1;
    }
    assert_eq!(session.scene, Scene::SeedChoosing, "the chooser is up");
    let num_packets = session.board.as_ref().unwrap().seed_bank.num_packets;
    assert!(num_packets > 0);

    // the player picks enough seeds to fill every slot
    let picks = [
        SeedType::SeedPeashooter,
        SeedType::SeedSunflower,
        SeedType::SeedCherrybomb,
        SeedType::SeedWallnut,
        SeedType::SeedPotatomine,
        SeedType::SeedSnowpea,
        SeedType::SeedChomper,
        SeedType::SeedRepeater,
    ];
    for seed in picks.iter().take(num_packets as usize) {
        let (x, y) = {
            let chooser = session.chooser.as_ref().expect("the chooser exists");
            chooser.seed_position_in_chooser(&session, *seed as i32)
        };
        session.chooser_mouse_down(x + 10, y + 10);
        // clicking again lands a flying packet immediately (980-986)
        session.chooser_mouse_down(x + 10, y + 10);
    }
    let chooser = session.chooser.as_ref().unwrap();
    assert_eq!(chooser.seeds_in_bank, num_packets, "every slot was taken");
    assert!(!chooser.start_button.disabled, "Lets Rock is armed");

    let (sx, sy) = {
        let chooser = session.chooser.as_ref().unwrap();
        (chooser.start_button.x + 10, chooser.start_button.y + 10)
    };
    assert!(session.chooser_mouse_up(sx, sy), "the bank committed");
    apply_exit(&mut session, SceneExit::SeedsChosen, &mut events);
    assert!(session.chooser.is_none(), "KillSeedChooserScreen ran");

    let board = session.board.as_ref().unwrap();
    for (index, seed) in picks.iter().take(num_packets as usize).enumerate() {
        assert_eq!(
            board.seed_packets[index].packet_type, *seed,
            "slot {index} holds the pick"
        );
    }

    // the level plays
    let mut guard = 0;
    while session.scene != Scene::Playing && guard < 4000 {
        tick(&mut session, 1.0, &mut events);
        if events.contains(&pvz_app::scene::SceneEvent::StartPlaying) {
            apply_exit(&mut session, SceneExit::IntroFinished, &mut events);
        }
        guard += 1;
    }
    assert_eq!(session.scene, Scene::Playing, "the level started");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restarting_a_level_never_replays_the_chooser_of_the_previous_one() {
    // ref: LawnApp::StartPlaying (366-371) -- KillSeedChooserScreen. The chooser
    // used to outlive the level, so the next SeedChoosing frame drew the old
    // selection instead of a fresh grid.
    let dir = temp_dir("stale-chooser");
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::SeedChoosing;
    session.chooser = Some(SeedChooserScreen::new(&mut session));
    assert!(session.chooser.is_some());

    session.restart_level_confirmed();
    assert!(session.chooser.is_none(), "the restart dropped the chooser");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_roof_level_intro_places_its_free_flower_pots() {
    // ref: CutScene::PlaceLawnItems (603-621) + AddFlowerPots (1055-1089) --
    // a roof level opens with pots on the leftmost columns of the board; the
    // port only computed the column count and never placed them.
    let dir = temp_dir("roof-pots");
    {
        let mut store = ProfileStore::new(&dir);
        store.load().unwrap();
        let mut dave = store.add_profile("Dave").unwrap();
        dave.level = 41;
        store.save_details(&dave).unwrap();
    }
    let mut session =
        AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    route_starting_game(&mut session, &mut events);
    let mut guard = 0;
    while session.scene != Scene::SeedChoosing && guard < 4000 {
        tick(&mut session, 1.0, &mut events);
        guard += 1;
    }
    assert_eq!(session.scene, Scene::SeedChoosing, "the chooser opens at 4-1");
    let num_packets = session.board.as_ref().unwrap().seed_bank.num_packets;
    for _ in 0..num_packets {
        let pos = {
            let chooser = session.chooser.as_ref().expect("the chooser exists");
            chooser
                .chosen_seeds
                .iter()
                .filter(|c| c.seed_state == ChosenSeedState::SeedInChooser)
                .find(|c| ChooserContext::has_seed_type(&session, c.seed_type))
                .map(|c| (c.x + 25, c.y + 35))
        };
        let Some((x, y)) = pos else { break };
        session.chooser_mouse_move(x, y);
        let _ = session.chooser_mouse_down(x, y);
        for _ in 0..30 {
            session.tick_chooser();
        }
    }
    let (sx, sy) = {
        let chooser = session.chooser.as_ref().unwrap();
        (chooser.start_button.x + 10, chooser.start_button.y + 10)
    };
    assert!(session.chooser_mouse_up(sx, sy), "the bank committed");
    apply_exit(&mut session, SceneExit::SeedsChosen, &mut events);
    let mut guard = 0;
    while session.scene != Scene::Playing && guard < 4000 {
        tick(&mut session, 1.0, &mut events);
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut session, SceneExit::IntroFinished, &mut events);
        }
        guard += 1;
    }
    assert_eq!(session.scene, Scene::Playing, "the roof level started");
    assert!(
        events.contains(&SceneEvent::PlaceLawnItems),
        "PlaceLawnItems fired at the pan-left start"
    );
    let board = session.board.as_ref().unwrap();
    assert_eq!(board.base.background, BackgroundType::Background5Roof);
    let pots: Vec<(i32, i32)> = board
        .plants
        .iter()
        .filter(|(_, p)| !p.dead && p.seed_type == SeedType::SeedFlowerpot)
        .map(|(_, p)| (p.plant_col, p.row))
        .collect();
    assert_eq!(pots.len(), 5 * 5, "5 pot columns on level 41: {pots:?}");
    for x in 0..5 {
        for y in 0..5 {
            assert!(pots.contains(&(x, y)), "pot at ({x},{y})");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_non_scrolling_intro_without_dave_cancels_itself() {
    // ref: CutScene::StartLevelIntro (878-882) -> CancelIntro (959-1040). With
    // a seed chooser the early CancelIntro only jumps the clock to just before
    // the chooser slides in; the normal intro continues from there.
    let mut session = AppSession::new(None, false, false);
    session.game_mode = GameMode::GamemodeChallengeWhackAZombie;
    session.level = 15;
    session.pre_new_game();
    let cutscene = session.cutscene.as_ref().expect("the cutscene exists");
    assert!(cutscene.preloaded, "CancelIntro preloads at once");
    assert!(cutscene.placed_zombies, "and places the street preview");
    assert!(session.cutscene_placed_zombies);
    // the whack-a-zombie level has no seed chooser, so the same call runs the
    // late branch too (1001-1039) and finishes the whole opening
    assert!(cutscene.cutscene_time > pvz_core::cutscene::TIME_PAN_LEFT_START);
    assert!(session.cutscene_placed_lawn_items);
    assert_eq!(
        session.message.style,
        pvz_core::enums::MessageStyle::MessageStyleOff,
        "the house-name advice is cleared"
    );
    assert!(session.menu_button_visible);
    assert!(session.pending_stop_digger_foley);
}

#[test]
fn cancelling_a_no_chooser_intro_finishes_the_opening_at_once() {
    // ref: CutScene::StartLevelIntro (878-882) + CancelIntro (1001-1039): a
    // non-scrolling, no-chooser level (the Zombiquarium) jumps straight to the
    // end, places its lawn items, shows the menu and stops the digger foley
    let mut session = AppSession::new(None, false, false);
    session.game_mode = GameMode::GamemodeChallengeZombiquarium;
    session.level = 15;
    session.pre_new_game();
    let cutscene = session.cutscene.as_ref().expect("the cutscene exists");
    assert!(cutscene.preloaded);
    assert!(cutscene.cutscene_time > pvz_core::cutscene::TIME_PAN_LEFT_START);
    assert!(session.cutscene_placed_lawn_items);
    assert!(session.menu_button_visible);
    assert!(session.pending_stop_digger_foley);
}

#[test]
fn cancelling_a_roof_intro_late_places_the_free_pots() {
    // ref: CutScene::CancelIntro (1001-1039) -> PlaceLawnItems: a roof level's
    // free pots show up once the early pan is over
    let mut session = AppSession::new(None, false, false);
    session.game_mode = GameMode::GamemodeAdventure;
    session.level = 42;
    session.pre_new_game();
    if let Some(cutscene) = session.cutscene.as_mut() {
        cutscene.cutscene_time = pvz_core::cutscene::TIME_PAN_LEFT_START + 100;
    }
    session.cancel_intro(None);
    let cutscene = session.cutscene.as_ref().expect("the cutscene exists");
    assert!(cutscene.cutscene_time > pvz_core::cutscene::TIME_PAN_LEFT_START);
    let board = session.board.as_ref().expect("the board is up");
    let pots = board
        .plants
        .iter()
        .filter(|(_, p)| !p.dead && p.seed_type == SeedType::SeedFlowerpot)
        .count();
    assert_eq!(pots, 4 * 5, "level 42 gets 4 pot columns");
    assert!(session.menu_button_visible);
    assert!(board.base.show_shovel, "ShowShovel on a first-time level above 4");
    assert!(session.pending_stop_digger_foley, "StopFoley(FOLEY_DIGGER)");
}
