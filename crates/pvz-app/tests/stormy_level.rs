//! Adventure 4-10 (level 40): the Stormy Night session wiring.
//!
//! ref: LawnApp::IsStormyNightLevel (2116-2125), Challenge::InitLevel
//! (125-130), Challenge::StartLevel (200-204, 230-235), Challenge::Update
//! (1888-1906), CutScene::AnimateBoard (1281-1286).

use pvz_app::scene::{apply_exit, selector_adventure_clicked, tick, AppSession, Scene, SceneEvent, SceneExit};
use pvz_core::board::Board;
use pvz_core::enums::{BackgroundType, ChallengeState};
use pvz_core::enums::ZombieType;
use std::path::Path;

fn stormy_session() -> AppSession {
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    player.level = 40;
    player.finished_adventure = 0;
    let mut session = AppSession::new(Some(player), false, false);
    session.level = 40;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    session
}

fn board_of(session: &AppSession) -> &Board {
    session.board.as_ref().expect("the board is up")
}

#[test]
fn level_40_opens_as_the_stormy_night_with_its_rain_and_first_flash() {
    let session = stormy_session();
    let board = board_of(&session);
    assert_eq!(board.base.level, 40);
    assert!(board.is_stormy_night_level());
    assert_eq!(board.base.background, BackgroundType::Background4Fog);
    assert!(!board.stage_has_fog(), "4-10 clears the fog");
    assert!(board.has_conveyor_belt_seed_bank());
    // ref: Challenge::InitLevel (125-130)
    assert_eq!(
        board.challenge.challenge_state,
        ChallengeState::StatechallengeStormFlash2
    );
    assert_eq!(board.challenge.challenge_state_counter, 100);
    assert_eq!(session.scene, Scene::LevelIntro);
    // ref: PlayFoley(FOLEY_RAIN) at InitLevel -- the shell effect is queued
    assert!(session.pending_sounds.contains(&"FOLEY_RAIN"));
}

#[test]
fn start_playing_begins_the_first_flash_with_the_wave_and_belt_countdowns() {
    let mut session = stormy_session();
    session.start_playing();
    let board = board_of(&session);
    // ref: Challenge::StartLevel (200-204, 230-235)
    assert_eq!(
        board.challenge.challenge_state,
        ChallengeState::StatechallengeStormFlash1
    );
    assert_eq!(board.challenge.challenge_state_counter, 400);
    assert_eq!(board.base.zombie_countdown, 200);
    assert_eq!(board.challenge.conveyor_belt_counter, 200);
}

#[test]
fn a_playing_tick_ticks_the_storm_and_drops_thunder_and_rain() {
    let mut session = stormy_session();
    session.start_playing();
    {
        let board = session.board.as_mut().expect("the board is up");
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash1;
        board.challenge.challenge_state_counter = 301;
        board.challenge.rain_counter = 0;
    }
    let mut events = Vec::new();
    tick(&mut session, 0.0, &mut events);
    let board = session.board.as_ref().expect("the board is up");
    // ref: Challenge::UpdateStormyNight (1724-1729)
    assert_eq!(board.challenge.challenge_state_counter, 300);
    assert_eq!(
        board.challenge.challenge_state,
        ChallengeState::StatechallengeStormFlash1
    );
    assert!(events
        .iter()
        .any(|event| matches!(event, SceneEvent::Sound("FOLEY_THUNDER"))));
    // ref: Challenge::UpdateRain (4825-4853)
    assert_eq!(board.effect_reanims.len(), 3);
    assert!((10..=20).contains(&board.challenge.rain_counter));
}

#[test]
fn the_intro_lightning_cue_sets_the_second_flash_and_ticks_it() {
    let mut session = stormy_session();
    let dave = session
        .cutscene
        .as_ref()
        .expect("the cut scene is up")
        .durations
        .crazy_dave_time;
    let cue = pvz_core::cutscene::TIME_PAN_RIGHT_END + dave - 1000;
    {
        let board = session.board.as_mut().expect("the board is up");
        board.board_update_counter = 1;
    }
    session
        .cutscene
        .as_mut()
        .expect("the cut scene is up")
        .cutscene_time = cue - 10;
    let mut events = Vec::new();
    tick(&mut session, 0.0, &mut events);
    let board = session.board.as_ref().expect("the board is up");
    // ref: CutScene::AnimateBoard (1281-1286) sets FLASH_2 / 310; the same
    // tick's Challenge::UpdateStormyNight decrements it once.
    assert_eq!(
        board.challenge.challenge_state,
        ChallengeState::StatechallengeStormFlash2
    );
    assert_eq!(board.challenge.challenge_state_counter, 309);
    // the cut scene preloaded this tick, so UpdateRain spawns the splashes
    assert_eq!(board.effect_reanims.len(), 3);
}

#[test]
fn continue_restarts_the_rain_loop() {
    let mut session = stormy_session();
    session.start_playing();
    session.pending_sounds.clear();
    session.continue_dialog = Some(pvz_ui::dialog::ContinueDialog::new(pvz_ui::dialog::ContinuePrompt::Adventure));
    session.resolve_continue(pvz_ui::dialog::ContinueAnswer::Continue);
    assert!(session.pending_sounds.contains(&"FOLEY_RAIN"));
}

#[test]
fn a_replay_of_level_40_introduces_the_yeti() {
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    player.level = 40;
    player.finished_adventure = 1;
    let mut session = AppSession::new(Some(player), false, false);
    session.level = 40;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    let board = board_of(&session);
    // ref: LawnApp::CanSpawnYetis (2414-2418) + GetIntroducedZombieType
    // (Board.cpp:2353-2369): level 40's starting zombie is the Yeti.
    assert!(board.base.zombie_allowed[ZombieType::ZombieYeti as usize]);
    let yeti_wave = (0..board.base.num_waves).any(|wave| {
        board.base.zombies_in_wave[wave as usize].contains(&(ZombieType::ZombieYeti as u32))
    });
    assert!(yeti_wave, "the introduced Yeti is placed in its wave");
}

#[test]
fn a_stormy_frame_draws_rain_and_repaints_the_seed_bank_above_the_night() {
    let Some(pak) = ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
    else {
        return;
    };
    let mut store = pvz_app::assets::AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.level = 40;
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    {
        let board = session.board.as_mut().expect("the board is up");
        // ref: Challenge::DrawWeather (2775-2782) -- the stormy night draws the
        // rain sheet; DrawStormNight (2861-2862) repaints the bottom UI after
        // the black/flash fill so the seed bank stays visible.
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash1;
        board.challenge.challenge_state_counter = 200;
        board.base.effect_counter = 0;
        board.offset_x = 0;
    }
    let list = pvz_app::render::build_frame(
        &mut session,
        &mut store,
        pvz_render::Canvas::new(800, 600),
    );
    let index_of = |id: &str| {
        list.batches.iter().rposition(|batch| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == id)
        })
    };
    let rain = index_of("IMAGE_RAIN").expect("the rain sheet is drawn");
    // 4-10's bank is the conveyor belt strip (SeedBank::Draw 942-958)
    let bank = index_of("IMAGE_CONVEYORBELT_BACKDROP").expect("the belt bank is drawn");
    assert!(
        bank > rain,
        "the seed bank must be repainted above the storm (bank {bank}, rain {rain})"
    );
}
