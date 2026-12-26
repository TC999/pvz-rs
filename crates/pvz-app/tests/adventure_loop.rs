//! The adventure loop driven through the scene machine.
//!
//! These are the app-level checks: the level the selector starts really has a
//! lawn, a sun meter and a wave plan, and the first zombie walks in on the
//! countdown the C++ uses.

use pvz_app::scene::{
    apply_exit, selector_adventure_clicked, tick, AppSession, Scene, SceneEvent, SceneExit,
};

/// A profile that has already beaten the adventure, so the levels above the
/// tutorial (and above the level-7 chooser gate) run straight into play.
fn veteran_profile(level: i32) -> pvz_core::save::player::PlayerInfo {
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    player.level = level;
    player.finished_adventure = 1;
    player
}

/// Point the running board at another level (the tests build level 1 and then
/// move the board, because the chooser gate is decided at `pre_new_game`).
fn retarget_level(s: &mut AppSession, level: i32) {
    s.level = level;
    if let Some(board) = s.board.as_mut() {
        board.base.level = level;
    }
}

fn into_playing(level: i32) -> AppSession {
    let mut s = AppSession::new(None, false, false);
    s.level = level;
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut s, &mut events));
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);
    let mut ticks = 0;
    while s.scene != Scene::Playing && ticks < 20000 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut s, SceneExit::IntroFinished, &mut events);
        }
    }
    assert_eq!(s.scene, Scene::Playing, "reached playing in {ticks} ticks");
    s
}

#[test]
fn the_playing_loop_increments_the_main_counter_once_per_tick() {
    // ref: Board::UpdateGame (Board.cpp:5654) -- mMainCounter++ happens once per
    // playing board tick. The timer-driven animations read this counter (the
    // fog wobble at Board.cpp:7326 among them), so a second increment in the
    // shell runs them at twice the original speed.
    let mut s = into_playing(6);
    let before = s.board.as_ref().unwrap().base.main_counter;
    tick(&mut s, 1.0, &mut Vec::new());
    let after = s.board.as_ref().unwrap().base.main_counter;
    assert_eq!(after, before + 1, "one playing tick, one main_counter increment");
}

#[test]
fn the_started_level_has_a_wave_plan() {
    // ref: Board::InitLevel (1338) -- InitZombieWaves fills mNumWaves
    let s = into_playing(1);
    let board = s.board.as_ref().unwrap();
    assert_eq!(board.base.num_waves, 4, "level 1 has 4 waves");
    assert_eq!(board.base.current_wave, 0);
    assert_eq!(
        board.base.sun_money, 150,
        "the first level opens with 150 sun"
    );
    assert_eq!(
        board.plant_row(2),
        pvz_core::enums::PlantRowType::PlantrowNormal
    );
}

#[test]
fn the_level_starts_with_its_seed_packets() {
    // ref: 1376-1385 -- the bank is laid out even before the chooser runs.
    // Level 6 stays under the level-7 chooser gate, so the intro runs straight
    // into play.
    let s = into_playing(6);
    let board = s.board.as_ref().unwrap();
    // ref: GetSeedsAvailable (2254-2264) -- level 6 has unlocked five seeds, so
    // GetNumSeedsInBank (8562-8622) caps the bank at five packets
    assert_eq!(board.seed_bank.num_packets, 5);
    assert_eq!(board.seed_packets[0].x, 85);
    assert_eq!(board.seed_packets[0].y, 8);
    assert_eq!(board.seed_packets[1].x, 85 + 59);
}

#[test]
fn the_first_zombie_arrives_on_the_countdown() {
    // ref: ZOMBIE_COUNTDOWN_FIRST_WAVE (1800) -- the wave timer runs at 100 Hz.
    // The first-time 1-1 tutorial holds the wave clock until its two
    // peashooters are planted; this test is about the clock itself, so start
    // from a board where the lesson is already over.
    let mut s = into_playing(1);
    s.board.as_mut().unwrap().base.tutorial_state = pvz_core::enums::TutorialState::TutorialOff;
    assert_eq!(s.board.as_ref().unwrap().zombies.size(), 0);
    let mut ticks = 0;
    while s.board.as_ref().unwrap().zombies.size() == 0 && ticks < 4000 {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
    }
    assert!(ticks < 4000, "a zombie spawned after {ticks} ticks");
    // the first wave's countdown is 1800 ticks of board time
    assert!(
        (1790..=1810).contains(&ticks),
        "the first zombie arrived at tick {ticks}, expected ~1800"
    );
}

#[test]
fn level_two_opens_with_the_sunflower_hint_and_swaps_after_its_pause() {
    // ref: 5682-5687 (start) + 5492-5500 (the 500 tick pause shows the second
    // line). This is the shell half: the core's timer effects reach the message.
    let mut s = into_playing(2);
    assert_eq!(
        s.message.label, "[ADVICE_PLANT_SUNFLOWER1]",
        "1-2 opens with the sunflower lesson"
    );
    let mut ticks = 0;
    while s.message.label != "[ADVICE_PLANT_SUNFLOWER2]" && ticks < 700 {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
    }
    assert_eq!(
        s.message.label, "[ADVICE_PLANT_SUNFLOWER2]",
        "the second line replaces the first"
    );
    assert!(
        (495..=505).contains(&ticks),
        "the swap follows the 500 tick tutorial timer, got {ticks}"
    );
}

#[test]
fn a_sky_sun_drops_during_play() {
    // ref: UpdateSunSpawning -- the first sky sun lands 425..700 ticks in
    let mut s = into_playing(6);
    let mut ticks = 0;
    while s.board.as_ref().unwrap().coins.size() == 0 && ticks < 1500 {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
    }
    assert!(ticks < 1500, "a sun dropped after {ticks} ticks");
    let coin = s.board.as_ref().unwrap().coins.iter().next().unwrap().1;
    assert!(coin.is_sun());
}

#[test]
fn the_wave_counter_climbs_to_the_level_total() {
    // ref: SpawnZombieWave (4949) -- one wave per countdown expiry.
    //
    // The lawn is undefended here, so every zombie that reaches the house
    // would end the level (Board::ZombiesWon 5049). The test is about the
    // wave counter, so the zombies are cleared as they arrive: that is the
    // same board the C++ would see with a working defence.
    let mut s = into_playing(1);
    // ref: 5249-5253 -- skip the 1-1 peashooter lesson that would freeze the
    // wave clock; this test is about the wave counter.
    s.board.as_mut().unwrap().base.tutorial_state = pvz_core::enums::TutorialState::TutorialOff;
    let total = s.board.as_ref().unwrap().base.num_waves;
    let mut ticks = 0;
    let mut seen = 0;
    while s
        .board
        .as_ref()
        .map(|b| b.base.current_wave)
        .unwrap_or(total)
        < total
        && ticks < 60000
    {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
        let Some(board) = s.board.as_mut() else { break };
        let count = board.zombies.max_used_count();
        for index in 0..count {
            let alive = board
                .zombies
                .get_at(index)
                .map(|z| !z.dead)
                .unwrap_or(false);
            if !alive {
                continue;
            }
            seen += 1;
            if let Some(slot) = board.zombies.get_at_mut(index) {
                slot.dead = true;
            }
        }
    }
    assert_eq!(
        s.board.as_ref().map(|b| b.base.current_wave),
        Some(total),
        "all {total} waves spawned within {ticks} ticks"
    );
    assert!(seen > 0, "the waves really spawned zombies");
}

// =====================================================================
// The level-intro staging (CutScene::AnimateBoard)
// =====================================================================
//
// Entering Adventure used to build the board and the cut scene but never run
// the staging, so the player saw a still picture of the day lawn for the whole
// opening. These pin the pieces that now move.

/// The board pans right off the house and holds there, then comes back.
#[test]
fn the_intro_pans_the_board_off_the_house() {
    let mut s = AppSession::new(None, false, false);
    s.level = 6;
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    selector_adventure_clicked(&mut s, &mut events);
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);

    let start_x = s.board.as_ref().unwrap().offset_x;
    assert_eq!(start_x, 220, "the board starts offset by the house");

    let mut seen_street = false;
    let mut ticks = 0;
    while s.scene == Scene::LevelIntro && ticks < 900 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
        let x = s.board.as_ref().map(|b| b.offset_x).unwrap_or(0);
        if x < -300 {
            seen_street = true;
        }
    }
    assert!(seen_street, "the board panned right to the street");
    assert_eq!(
        s.board.as_ref().map(|b| b.offset_x),
        Some(0),
        "and came back to rest before play"
    );
}

/// The intro lines the wave's zombies up on the street, then sweeps them away.
#[test]
fn the_intro_previews_the_zombies_and_clears_them() {
    // ref: PlaceStreetZombies (501-601) + RemoveCutsceneZombies (1441)
    let mut s = AppSession::new(None, false, false);
    s.level = 6;
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    selector_adventure_clicked(&mut s, &mut events);
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);

    let mut ticks = 0;
    while ticks < 400 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
    }
    let board = s.board.as_ref().expect("the board is up");
    let previews: Vec<_> = board
        .zombies
        .iter()
        .filter(|(_, z)| z.from_wave == -2)
        .collect();
    assert!(
        !previews.is_empty(),
        "the intro placed the street preview zombies"
    );
    // ref: PlaceAZombie (141-142) -- they stand on the street, right of the
    // lawn, and they do not walk: an off-board zombie passes the do-update
    // check (4318, `!IsOnBoard()`), but `UpdatePlaying` -- and with it the
    // position update -- only runs for an *on-board* zombie (4354).
    let before: Vec<f32> = previews.iter().map(|(_, z)| z.pos_x).collect();
    for x in &before {
        assert!(*x > 800.0, "a preview zombie stands at x={x} on the street");
    }
    for _ in 0..100 {
        tick(&mut s, 1.0, &mut events);
    }
    let after: Vec<f32> = s
        .board
        .as_ref()
        .expect("the board is up")
        .zombies
        .iter()
        .filter(|(_, z)| z.from_wave == -2)
        .map(|(_, z)| z.pos_x)
        .collect();
    assert_eq!(after, before, "the street preview must not walk");

    // the intro finishes and the props leave with it
    let mut guard = 0;
    while s.scene == Scene::LevelIntro && guard < 2000 {
        tick(&mut s, 1.0, &mut events);
        guard += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut s, SceneExit::IntroFinished, &mut events);
        }
    }
    assert_eq!(s.scene, Scene::Playing);
    let left = s
        .board
        .as_ref()
        .map(|b| b.zombies.iter().filter(|(_, z)| z.from_wave == -2).count())
        .unwrap_or(0);
    assert_eq!(left, 0, "RemoveCutsceneZombies swept the preview");
}

/// The seed bank slides down during the intro instead of popping in.
#[test]
fn the_intro_slides_the_seed_bank_down() {
    // ref: AnimateBoard 1173-1193 -- level 6 has no chooser, so the bank's
    // window is 6000..6250 (aTimePrepareEnd = 2000 for the mower/sod chain)
    let mut s = AppSession::new(None, false, false);
    s.level = 6;
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    selector_adventure_clicked(&mut s, &mut events);
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);

    let start_y = s.board.as_ref().unwrap().seed_bank.y;
    assert_eq!(start_y, -87, "the bank starts one bank height up");

    let mut ticks = 0;
    while s.board.as_ref().map(|b| b.seed_bank.y < 0).unwrap_or(false) && ticks < 900 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
    }
    assert_eq!(
        s.board.as_ref().map(|b| b.seed_bank.y),
        Some(0),
        "the bank landed after {ticks} ticks"
    );
}

/// The first level rolls the sod: the lawn starts unsodded and fills in.
#[test]
fn the_first_level_rolls_its_sod() {
    // ref: AnimateBoard 1195-1230 + DrawBackdrop 5868-5874
    let mut s = AppSession::new(None, false, false);
    s.level = 1;
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    selector_adventure_clicked(&mut s, &mut events);
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);

    assert_eq!(
        s.board.as_ref().map(|b| b.base.sod_position),
        Some(0),
        "level 1 starts with bare dirt"
    );
    let mut ticks = 0;
    while s
        .board
        .as_ref()
        .map(|b| b.base.sod_position < 1000)
        .unwrap_or(false)
        && ticks < 1200
    {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
    }
    assert_eq!(
        s.board.as_ref().map(|b| b.base.sod_position),
        Some(1000),
        "the sod finished rolling in {ticks} ticks"
    );
}

/// Planting a peashooter recharges its packet in 750 ticks, not 12.5 minutes.
///
/// // ref: SeedPacket::WasPlanted + gPlantDefs' mRefreshTime -- the definition
/// value (750) and mRefreshCounter are the same unit (logic ticks). The port
/// multiplied by 100, which made the packet look permanently unusable.
#[test]
fn a_planted_packet_recharges_in_under_a_thousand_ticks() {
    let mut s = into_playing(1);
    let board = s.board.as_mut().expect("a board");
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].set_packet_type(
        pvz_core::enums::SeedType::SeedPeashooter,
        pvz_core::enums::SeedType::SeedNone,
        false,
        false,
    );
    board.seed_packets[0].active = false;
    pvz_core::gameplay::packet_was_planted(board, 0);
    assert_eq!(board.seed_packets[0].refresh_time, 750);

    let mut ticks = 0;
    while !s.board.as_ref().unwrap().seed_packets[0].active && ticks < 5000 {
        pvz_core::gameplay::update_seed_packets(s.board.as_mut().unwrap());
        ticks += 1;
    }
    assert_eq!(ticks, 750, "the packet recharged in {ticks} ticks");
    assert!(s.board.as_ref().unwrap().seed_packets[0].active);
}

/// The in-level menu returns to the board, not to the selector.
///
/// // ref: `LawnApp::DoNewOptions` (610-618) -- the options box is a modal over
/// whatever opened it. Back To Game always went to the selector, which threw
/// the player out of their level.
#[test]
fn the_in_game_menu_comes_back_to_the_board() {
    let mut s = into_playing(1);
    assert!(s.board.is_some());
    assert!(
        s.menu_button_visible,
        "the menu button shows once play starts"
    );

    // the menu button opens the box the way `board_release` does
    s.options_from_board = true;
    s.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Options);
    s.scene_age = 0;
    s.close_overlay();
    assert_eq!(s.scene, Scene::Playing, "Back To Game returns to the lawn");
    assert!(!s.options_from_board, "the flag clears with the box");

    // the selector's options door still returns to the selector
    s.board = None;
    s.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Options);
    s.close_overlay();
    assert_eq!(s.scene, Scene::Selector);
}

// =====================================================================
// The level end, through the scene machine (M7-45)
// =====================================================================

use pvz_app::scene::DialogIntent;

/// Clear the board's zombies the way a working defence would, and keep the
/// waves coming. Returns the tick count once the level really ended.
fn play_undefended_until_over(s: &mut AppSession, limit: i32) -> (i32, bool) {
    let mut ticks = 0;
    while ticks < limit {
        tick(s, 1.0, &mut Vec::new());
        ticks += 1;
        if s.scene != Scene::Playing {
            return (ticks, true);
        }
    }
    (ticks, false)
}

#[test]
fn a_lost_level_opens_the_game_over_box() {
    // ref: Board::ZombiesWon (5049-5115) + GameOverDialog -- a zombie that
    // reaches the house runs the lost cut scene, which ends on the box
    let mut s = into_playing(1);
    // ref: 5249-5253 -- an undefended 1-1 still has to get past the peashooter
    // lesson before its zombies arrive.
    s.board.as_mut().unwrap().base.tutorial_state = pvz_core::enums::TutorialState::TutorialOff;
    let (ticks, over) = play_undefended_until_over(&mut s, 20000);
    assert!(over, "the level ended within {ticks} ticks");
    assert_eq!(s.scene, Scene::ZombiesWon);
    assert_eq!(
        s.board_result,
        pvz_core::enums::BoardResult::BoardresultLost
    );

    // the cut scene runs ten ticks a frame to LOST_TIME_END (11000)
    let mut guard = 0;
    while s.dialog.is_none() && guard < 2000 {
        tick(&mut s, 1.0, &mut Vec::new());
        guard += 1;
    }
    let dialog = s.dialog.as_ref().expect("the game-over box is up");
    assert_eq!(dialog.dialog.header, "[GAME_OVER]");
    assert_eq!(dialog.on_yes, DialogIntent::TryAgain);
    assert_eq!(dialog.on_no, DialogIntent::GameOverToMenu);
}

#[test]
fn try_again_restarts_the_same_level() {
    // ref: GameOverDialog::ButtonDepress ID_FOOTER (LawnDialog.cpp:512-516) --
    // EndLevel builds a fresh board for the same level
    let mut s = into_playing(1);
    play_undefended_until_over(&mut s, 20000);
    s.open_game_over_dialog();
    s.resolve_dialog(pvz_ui::dialog::DialogResult::Yes);
    assert_eq!(s.scene, Scene::LevelIntro);
    let board = s.board.as_ref().expect("a fresh board");
    assert_eq!(board.base.level, 1);
    assert_eq!(board.base.main_counter, 0);
}

#[test]
fn the_main_menu_plate_leaves_the_board() {
    // ref: the game-over box's plate (491-511) -- KillBoard + ShowGameSelector
    let mut s = into_playing(1);
    play_undefended_until_over(&mut s, 20000);
    s.open_game_over_dialog();
    s.resolve_dialog(pvz_ui::dialog::DialogResult::No);
    assert_eq!(s.scene, Scene::Selector);
    assert!(s.board.is_none(), "the board is gone");
}

/// Kill every zombie the moment it spawns, so the waves run to the end
/// without a defence. This is the C++ board after the last wave is cleared.
fn kill_zombies(s: &mut AppSession) {
    let Some(board) = s.board.as_mut() else {
        return;
    };
    let count = board.zombies.max_used_count();
    for index in 0..count {
        let alive = board
            .zombies
            .get_at(index)
            .map(|z| !z.dead)
            .unwrap_or(false);
        if !alive {
            continue;
        }
        if let Some(slot) = board.zombies.get_at_mut(index) {
            slot.body_health = 1;
        }
    }
}

#[test]
fn winning_a_level_advances_the_profile_and_shows_the_award() {
    // ref: CheckForGameEnd (1396-1435) -- an ordinary adventure level shows
    // AWARD_FORLEVEL and the profile's level moves on
    let mut s = into_playing(1);
    // ref: 5249-5253 -- finish the 1-1 peashooter lesson so its waves can run
    s.board.as_mut().unwrap().base.tutorial_state = pvz_core::enums::TutorialState::TutorialOff;
    // a first-time level: CheckForGameEnd shows AWARD_FORLEVEL (1408-1411)
    let mut fresh = pvz_core::save::player::PlayerInfo::new();
    fresh.name = "Dave".into();
    fresh.level = 1;
    s.player = Some(fresh);
    let mut ticks = 0;
    // the last wave has to spawn first; kill everything as it arrives
    while ticks < 40000 && s.scene == Scene::Playing {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
        kill_zombies(&mut s);
        let Some(board) = s.board.as_mut() else {
            break;
        };
        // the board is ready to be won once the last wave is out
        if board.base.current_wave >= board.base.num_waves
            && board.base.zombie_countdown > 0
            && !board.base.level_award_spawned
        {
            // finish the last zombie the way a pea would
            let count = board.zombies.max_used_count();
            for index in 0..count {
                let alive = board
                    .zombies
                    .get_at(index)
                    .map(|z| !z.dead)
                    .unwrap_or(false);
                if alive {
                    board.on_zombie_died(index as usize, 0);
                }
            }
        }
        if board.base.level_award_spawned && board.base.board_fade_out_counter < 0 {
            // the award dropped: the board fades, then completes
            pvz_core::level_end::fade_out_level(board, false);
        }
    }
    assert_eq!(
        s.scene,
        Scene::Award,
        "the award screen is up (ticks={ticks})"
    );
    let award = s.award.as_ref().expect("an award screen");
    assert_eq!(award.award_type, pvz_core::enums::AwardType::AwardForlevel);
    // ref: UpdatePlayerProfileForFinishingLevel (1311-1313) -- level + 1
    assert_eq!(s.player.as_ref().map(|p| p.level), Some(2));
}

#[test]
fn the_award_screen_starts_the_next_level() {
    // ref: AwardScreen::StartButtonPressed (569-570) -- KillAwardScreen +
    // PreNewGame(GAMEMODE_ADVENTURE)
    let mut s = into_playing(1);
    s.player = Some(veteran_profile(2));
    s.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
    assert_eq!(s.scene, Scene::Award);
    s.leave_award_screen(&mut Vec::new());
    assert_eq!(s.scene, Scene::LevelIntro);
    assert_eq!(s.board.as_ref().map(|b| b.base.level), Some(2));
}

#[test]
fn finishing_the_adventure_rolls_the_profile_over() {
    // ref: UpdatePlayerProfileForFinishingLevel (1300-1309) -- the final level
    // resets to 1, bumps mFinishedAdventure and arms the selector note
    let mut s = into_playing(1);
    let mut player = veteran_profile(50);
    player.finished_adventure = 0;
    s.player = Some(player);

    s.update_profile_for_finishing_level(50);
    let player = s.player.as_ref().unwrap();
    assert_eq!(player.level, 1);
    assert_eq!(player.finished_adventure, 1);
    assert_eq!(player.needs_message_on_game_selector, 1);
    // ref: 1308 -- ReportAchievement(HomeSecurity)
    assert!(player.earned_achievements[pvz_ui::achievements::achievement_id::HOME_SECURITY]);
}

#[test]
fn level_34_arms_the_magic_taco() {
    // ref: 1315-1318
    let mut s = into_playing(1);
    let mut player = veteran_profile(34);
    player.finished_adventure = 0;
    s.player = Some(player);
    s.update_profile_for_finishing_level(34);
    let player = s.player.as_ref().unwrap();
    assert_eq!(player.level, 35);
    assert_eq!(player.needs_magic_taco_reward, 1);
}

#[test]
fn the_flag_levels_show_their_note() {
    // ref: 1423-1426 -- 9/19/29/39/49 always raise AWARD_FORLEVEL, even on a
    // replay (where the plain levels skip straight to the next board)
    let mut s = into_playing(1);
    s.player = Some(veteran_profile(9));
    retarget_level(&mut s, 9);
    let mut events = Vec::new();
    s.finish_level(&mut events);
    assert_eq!(s.scene, Scene::Award);
    assert_eq!(
        s.award.as_ref().map(|a| a.award_type),
        Some(pvz_core::enums::AwardType::AwardForlevel)
    );
}

#[test]
fn a_replayed_ordinary_level_skips_straight_to_the_next_board() {
    // ref: 1431-1434 -- no award on a replay, PreNewGame instead
    let mut s = into_playing(1);
    s.player = Some(veteran_profile(12));
    retarget_level(&mut s, 12);
    let mut events = Vec::new();
    s.finish_level(&mut events);
    assert_eq!(s.scene, Scene::LevelIntro);
    assert_eq!(s.board.as_ref().map(|b| b.base.level), Some(13));
}

// =====================================================================
// The board's click routing (M7-45)
// =====================================================================

#[test]
fn a_seed_packet_is_picked_up_at_its_canvas_position() {
    // The seed bank draws at its own board coordinates (SeedPacket.cpp:929-993
    // draws mSeedBank/mSeedPackets with no board offset), so a click at the
    // packet's canvas rect must pick it up. The shell used to shift the
    // pointer by +BOARD_OFFSET, which put every click 220 px to the right of
    // what the player saw.
    let mut s = into_playing(1);
    let board = s.board.as_mut().unwrap();
    let packet = board.seed_packets[0].clone();
    let x = packet.x + board.seed_bank.x + packet.offset_x + 20;
    let y = packet.y + board.seed_bank.y + 30;
    let outcome = pvz_core::gameplay::board_mouse_down(board, x, y);
    assert_eq!(
        outcome,
        pvz_core::gameplay::ClickOutcome::PickedUp { packet: 0 },
        "the packet under the pointer is picked up"
    );
    assert!(board.cursor_plant.is_some());
}

#[test]
fn a_picked_up_packet_plants_on_the_square_under_the_pointer() {
    // ref: Board::MouseDownWithPlant (3585-3864) -- the second click pays for
    // the seed and puts the plant down
    let mut s = into_playing(1);
    let board = s.board.as_mut().unwrap();
    let packet = board.seed_packets[0].clone();
    let sun_before = board.base.sun_money;
    let cost = board.current_plant_cost(packet.packet_type, packet.imitater_type);
    pvz_core::gameplay::board_mouse_down(
        board,
        packet.x + board.seed_bank.x + 20,
        packet.y + board.seed_bank.y + 30,
    );
    let x = board.grid_to_pixel_x(0) + 40;
    let y = board.grid_to_pixel_y(0, 2) + 40;
    let outcome = pvz_core::gameplay::board_mouse_down(board, x, y);
    assert_eq!(
        outcome,
        pvz_core::gameplay::ClickOutcome::Planted { col: 0, row: 2 }
    );
    assert_eq!(board.plants.size(), 1);
    assert_eq!(board.base.sun_money, sun_before - cost);
    assert!(board.cursor_plant.is_none(), "the cursor is empty again");
}

#[test]
fn a_collected_sun_is_banked() {
    // ref: Coin::UpdateCollected + ScoreCoin (Coin.cpp:720-723, 433-441) --
    // a sun that reaches the counter raises the meter. Without this nothing
    // could ever be planted.
    let mut s = into_playing(6);
    // drop a sun right above the counter and collect it
    let board = s.board.as_mut().unwrap();
    let id = board
        .add_coin_at(
            300,
            100,
            pvz_core::enums::CoinType::CoinSun,
            pvz_core::enums::CoinMotion::CoinMotionCoin,
        )
        .expect("a sun");
    let sun_before = board.base.sun_money;
    board
        .coins
        .get_at_mut(id.index())
        .unwrap()
        .is_being_collected = true;
    let mut ticks = 0;
    while board.base.sun_money == sun_before && ticks < 600 {
        board.update(true);
        ticks += 1;
    }
    assert!(
        board.base.sun_money > sun_before,
        "the sun banked after {ticks} ticks"
    );
}

#[test]
fn finishing_a_clean_level_end_grants_the_stage_achievements() {
    // ref: UpdatePlayerProfileForFinishingLevel (1378-1389) -- a day level
    // cleared with only mushrooms and coffee beans earns GoodMorning; the other
    // stage conditions (pool, roof, night) stay silent on a plain level-1 lawn.
    let mut s = into_playing(1);
    s.player = Some(veteran_profile(1));
    let board = s.board.as_mut().expect("a playing board");
    // ref: mBoard->mMushroomAndCoffeeBeansOnly
    board.base.mushroom_and_coffee_beans_only = true;
    let mut events = Vec::new();
    s.finish_level(&mut events);
    let player = s.player.as_ref().expect("the profile");
    use pvz_ui::achievements::achievement_id;
    assert!(
        player.earned_achievements[achievement_id::GOOD_MORNING],
        "a mushroom-only day clear earns Good Morning"
    );
    assert!(
        !player.earned_achievements[achievement_id::DONT_PEA],
        "level 1 is not a pool level"
    );
    assert!(
        !player.earned_achievements[achievement_id::GROUNDED],
        "level 1 is not a roof level"
    );
    assert!(
        !player.earned_achievements[achievement_id::NO_FUNGUS_AMONG_US],
        "level 1 is not a night level"
    );
}

#[test]
fn crossing_8000_sun_earns_sunny_days() {
    // ref: Board::AddSunMoney (Board.cpp:8433-8439) -- the moment the sun meter
    // passes 8000 the achievement is earned. The playing tick checks it and the
    // level-end reel plays the card (it stays unshown until then).
    let mut s = into_playing(1);
    s.player = Some(veteran_profile(1));
    s.board.as_mut().unwrap().base.sun_money = 8000;
    let mut events = Vec::new();
    tick(&mut s, 1.0, &mut events);
    assert!(
        s.player
            .as_ref()
            .unwrap()
            .earned_achievements[pvz_ui::achievements::achievement_id::SUNNY_DAYS]
    );
}

#[test]
fn collected_money_reaches_the_profile() {
    // ref: Coin::ScoreCoin (Coin.cpp:445) -> mPlayerInfo->AddCoins. The core
    // queues the delta on the board; the app drains it into the profile after
    // the board tick.
    let mut s = into_playing(1);
    let mut player = veteran_profile(1);
    player.coins = 100;
    s.player = Some(player);

    {
        let board = s.board.as_mut().expect("a board");
        let id = board
            .add_coin_at(
                100,
                100,
                pvz_core::enums::CoinType::CoinGold,
                pvz_core::enums::CoinMotion::CoinMotionCoin,
            )
            .expect("the coin spawns");
        let mut coin = board.coins.get_at(id.index()).unwrap().clone();
        coin.score_coin(board);
        assert_eq!(board.pending_player_coins, 5);
        assert_eq!(board.base.coins_collected, 5);
        assert_eq!(board.base.level_coins_collected, 1);
    }

    let mut events = Vec::new();
    tick(&mut s, 1.0, &mut events);
    assert_eq!(
        s.player.as_ref().unwrap().coins,
        105,
        "the collected gold coin is added to the persisted profile"
    );
    assert_eq!(s.board.as_ref().unwrap().pending_player_coins, 0);
}

/// The lost cut scene: pan right, two chomps, the black brain graphic with its
/// scream, the shake window, and the game-over box at LOST_TIME_END.
///
/// // ref: Board::ZombiesWon (5049-5115) -> CutScene::StartZombiesWon (1455-1463)
/// + CutScene::UpdateZombiesWon (1465-1522)
#[test]
fn the_lost_cutscene_pans_chomps_and_plays_the_brain_graphic() {
    use pvz_core::cutscene::{
        LOST_TIME_BRAIN_GRAPHIC_CANCEL_SHAKE, LOST_TIME_BRAIN_GRAPHIC_END,
        LOST_TIME_BRAIN_GRAPHIC_SHAKE, LOST_TIME_BRAIN_GRAPHIC_START, LOST_TIME_END,
    };

    let mut s = into_playing(1);
    s.board.as_mut().unwrap().base.tutorial_state = pvz_core::enums::TutorialState::TutorialOff;

    let mut events = Vec::new();
    let mut reached = false;
    for _ in 0..20000 {
        events.clear();
        tick(&mut s, 1.0, &mut events);
        if s.scene == Scene::ZombiesWon {
            reached = true;
            break;
        }
    }
    assert!(reached, "a zombie reached the house");
    // ref: CutScene.cpp:1455-1463 -- the lose sample replaces the music and the
    // menu button / shovel are hidden
    assert!(events.contains(&SceneEvent::MusicChange("STOP_MUSIC")));
    assert!(events.contains(&SceneEvent::Sound("SOUND_LOSEMUSIC")));
    assert!(!s.menu_button_visible);
    assert!(!s.board.as_ref().unwrap().base.show_shovel);

    let mut chomps = 0;
    let mut screams = 0;
    let mut ticks = 0;
    while s.dialog.is_none() && ticks < 2000 {
        events.clear();
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
        let time = s.zombies_won_time;
        chomps += events
            .iter()
            .filter(|e| **e == SceneEvent::Sound("FOLEY_CHOMP"))
            .count();
        screams += events
            .iter()
            .filter(|e| **e == SceneEvent::Sound("FOLEY_SCREAM"))
            .count();

        // ref: 1467-1470 -- pan right by BOARD_OFFSET over 1500..=3500
        if time == 3500 {
            assert_eq!(s.board.as_ref().unwrap().offset_x, 220);
        }
        // ref: 1478-1489 -- the brain graphic is born at (-BOARD_OFFSET, 0) with
        // anim rate 12, the black fullscreen fade and the ZombiesWon layer
        if time == LOST_TIME_BRAIN_GRAPHIC_START {
            let entry = s.zombies_won_reanim.as_ref().expect("the brain graphic");
            assert_eq!(entry.x, -220.0);
            assert_eq!(entry.y, 0.0);
            assert_eq!(entry.layer, Some("ZombiesWon"));
            assert!(entry.loop_once_and_hold);
            assert_eq!(entry.anim_rate, 12.0);
            assert_eq!(
                entry.track_color,
                Some(("fullscreen", [0.0, 0.0, 0.0, 1.0]))
            );
        }
        // ref: 1491-1498 -- shake 7000..8000
        if time == LOST_TIME_BRAIN_GRAPHIC_SHAKE {
            assert_eq!(s.zombies_won_reanim.as_ref().unwrap().shake_override, 1.0);
        }
        if time == LOST_TIME_BRAIN_GRAPHIC_CANCEL_SHAKE {
            assert_eq!(s.zombies_won_reanim.as_ref().unwrap().shake_override, 0.0);
        }
        // ref: 1499-1502 -- swap to anim_screen when the graphic ends
        if time == LOST_TIME_BRAIN_GRAPHIC_END {
            let entry = s.zombies_won_reanim.as_ref().unwrap();
            assert_eq!(entry.layer, Some("anim_screen"));
        }
    }
    assert!(s.dialog.is_some(), "the game-over box is up");
    assert_eq!(s.zombies_won_time, LOST_TIME_END);
    assert_eq!(chomps, 2, "FOLEY_CHOMP fires at 5100 and 5600");
    assert_eq!(
        screams, 1,
        "FOLEY_SCREAM fires when the brain graphic starts"
    );
}
