//! Adventure 1-5: the wall-nut bowling level.
//!
//! This is the level that screen was empty for. It is not an ordinary
//! adventure board: it is a conveyor-belt level (`IsWallnutBowlingLevel` is
//! true for adventure level 5, LawnApp.cpp:2076-2085), `Challenge::InitLevel`
//! plants three peashooters for the opening, Crazy Dave walks in with a
//! numbered pitch (2400-2406) that hands the player the shovel, and only when
//! the last peashooter is dug up does he come back with the wall-nut
//! (2410-2415). The assertions below pin that whole chain.
//!
//! The render half runs against the real `main.pak` and is skipped when it is
//! absent, like the other frame tests.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::scene::{
    apply_exit, selector_adventure_clicked, tick, AppSession, IntroClick, Scene, SceneEvent,
    SceneExit,
};
use pvz_core::enums::{SeedType, TutorialState};
use pvz_core::gameplay::ShovelButtonRect;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

/// A first-time profile sitting on adventure level 5.
fn first_time_session() -> AppSession {
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    player.level = 5;
    player.finished_adventure = 0;
    let mut session = AppSession::new(Some(player), false, false);
    session.level = 5;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    session
}

fn board_of(session: &AppSession) -> &pvz_core::board::Board {
    session.board.as_ref().expect("the board is up")
}

#[test]
fn level_5_is_a_bowling_level_with_a_conveyor_belt() {
    let session = first_time_session();
    let board = board_of(&session);
    assert_eq!(board.base.level, 5);
    assert!(board.is_wallnut_bowling_level());
    assert!(board.has_conveyor_belt_seed_bank());
    // ref: GetNumSeedsInBank (8562-8622) -- a conveyor bank holds ten packets
    assert_eq!(board.seed_bank.num_packets, 10);
}

#[test]
fn the_shovel_is_up_from_the_first_intro_frame() {
    // ref: CutScene::StartLevelIntro (690 / 772-784) -- the intro clears
    // mShowShovel and a bowling level puts it straight back, because the
    // opening is a shovel tutorial
    let session = first_time_session();
    assert!(board_of(&session).base.show_shovel);
}

#[test]
fn the_tutorial_peashooters_are_planted() {
    // ref: Challenge::InitLevel (168-173) -- (5,1), (7,2) and (6,3)
    let session = first_time_session();
    let board = board_of(&session);
    assert_eq!(board.count_plant_by_type(SeedType::SeedPeashooter), 3);
    // the exact cells the C++ plants them on
    let cells: Vec<(i32, i32)> = board
        .plants
        .iter()
        .filter(|(_, plant)| !plant.dead)
        .map(|(_, plant)| (plant.plant_col, plant.row))
        .collect();
    assert_eq!(cells, vec![(5, 1), (7, 2), (6, 3)]);
}

#[test]
fn dave_walks_in_and_opens_the_shovel_lesson() {
    // ref: CutScene::AnimateBoard (1106-1122) -- CrazyDaveEnter at
    // TimeEarlyDaveEnterStart (2000), then CrazyDaveTalkIndex(2400) at
    // TimeEarlyDaveEnterEnd (2750)
    let mut session = first_time_session();
    let mut events = Vec::new();
    let mut talked = false;
    for ticks in 0..600 {
        tick(&mut session, 1.0, &mut events);
        for event in events.drain(..) {
            if let SceneEvent::DaveTalk(2400) = event {
                talked = true;
            }
        }
        if talked {
            let cutscene = session.cutscene.as_ref().unwrap();
            assert!(
                (2750..3000).contains(&cutscene.cutscene_time),
                "the pitch starts at tick {ticks}"
            );
            assert!(
                matches!(
                    session.crazy_dave.state,
                    pvz_core::enums::CrazyDaveState::CrazyDaveTalking
                        | pvz_core::enums::CrazyDaveState::CrazyDaveIdling
                        | pvz_core::enums::CrazyDaveState::CrazyDaveEntering
                ),
                "Dave is on screen ({:?})",
                session.crazy_dave.state
            );
            return;
        }
    }
    panic!("Dave never started his 2400 pitch");
}

#[test]
fn the_shovel_tutorial_state_is_what_opens_the_level() {
    // ref: Board::SetTutorialState (5599-5607) + CutScene::Update (1410) --
    // the intro clock stops while the tutorial runs, so the level cannot start
    // until the last peashooter is dug up
    let mut session = first_time_session();
    let shovel = ShovelButtonRect {
        x: 609,
        y: 0,
        width: 70,
        height: 72,
    };
    session.shovel_button = shovel;
    let effects = {
        let board = session.board.as_mut().unwrap();
        pvz_core::gameplay::set_tutorial_state(board, TutorialState::TutorialShovelPickup, shovel)
    };
    session.apply_tutorial_effects(&effects);
    assert_eq!(
        board_of(&session).base.tutorial_state,
        TutorialState::TutorialShovelPickup
    );
    let (outcome, effects) = {
        let board = session.board.as_mut().unwrap();
        pvz_core::gameplay::board_mouse_down_with_tool(
            board,
            shovel.x + shovel.width / 2,
            shovel.y + shovel.height / 2,
            shovel,
        )
    };
    session.apply_tutorial_effects(&effects);
    assert_eq!(outcome, pvz_core::gameplay::ClickOutcome::PickedUpTool);
    assert_eq!(
        board_of(&session).base.tutorial_state,
        TutorialState::TutorialShovelDig
    );
}

#[test]
fn the_bowling_art_is_on_the_lawn_and_the_hud() {
    // ref: Challenge::DrawBackdrop (2153-2156) + Board::DrawShovel (6855-6881)
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = first_time_session();
    // the strike line arrives with Challenge::StartLevel, which runs at
    // StartPlaying; the plate is up from the intro
    session.start_playing();

    let list =
        pvz_app::render::build_frame(&mut session, &mut store, pvz_render::Canvas::new(800, 600));
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect();
    assert!(
        ids.contains(&pvz_ui::board_hud::IMAGE_WALLNUT_BOWLINGSTRIPE),
        "the bowling foul line"
    );
    assert!(
        ids.contains(&pvz_ui::board_hud::IMAGE_SHOVELBANK),
        "the shovel plate"
    );
    assert!(
        ids.contains(&pvz_ui::board_hud::IMAGE_SHOVEL),
        "the shovel itself"
    );
    assert!(
        ids.contains(&pvz_ui::seed_bank_draw::IMAGE_CONVEYORBELT),
        "the conveyor belt"
    );
    assert!(
        ids.contains(&pvz_ui::draw_packet::IMAGE_SEEDS),
        "the wall-nut packet on the belt"
    );
}

#[test]
fn start_playing_gives_the_level_its_wallnut_and_its_countdown() {
    // ref: Challenge::StartLevel (218-225)
    let mut session = first_time_session();
    session.start_playing();
    let board = board_of(&session);
    assert_eq!(board.seed_packets[0].packet_type, SeedType::SeedWallnut);
    assert_eq!(board.base.zombie_countdown, 200);
    assert_eq!(board.base.zombie_countdown_start, 200);
    assert!(board.challenge.show_bowling_line);
    assert_eq!(session.scene, Scene::Playing);
}

#[test]
fn the_belt_is_refilled_while_the_level_runs() {
    // ref: Challenge::Update (1911-1914) -> UpdateConveyorBelt
    let mut session = first_time_session();
    session.start_playing();
    let before = board_of(&session).seed_packets[1].packet_type;
    assert_eq!(before, SeedType::SeedNone);
    let mut events = Vec::new();
    for _ in 0..500 {
        tick(&mut session, 1.0, &mut events);
        events.clear();
    }
    assert_eq!(
        board_of(&session).seed_packets[1].packet_type,
        SeedType::SeedWallnut,
        "the belt handed out a second wall-nut"
    );
}
/// The whole opening, driven with the real string table: Dave's 2400-2406
/// pitch, the shovel tutorial that gates the level, his 2410-2415 "we're going
/// bowling" return, and the belt the level then runs on.
#[test]
fn the_whole_opening_plays_through_to_the_bowling_level() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    store.ensure_resolved(pvz_ui::board_hud::IMAGE_SHOVELBANK);

    let mut session = first_time_session();
    let mut lines: Vec<i32> = Vec::new();
    let mut events = Vec::new();
    let mut ticks = 0;
    while ticks < 4000 && session.scene != Scene::Playing {
        // Dave's voice box owns the click while it is up
        if session.crazy_dave.message_index != -1 {
            lines.push(session.crazy_dave.message_index);
            session.advance_dave_dialog(store.strings());
            continue;
        }
        // the shovel tutorial owns it otherwise
        let in_tutorial = session
            .board
            .as_ref()
            .map(|board| {
                pvz_core::cutscene::Cutscene::is_in_shovel_tutorial(board.base.tutorial_state)
            })
            .unwrap_or(false);
        if in_tutorial {
            let shovel = session
                .board
                .as_ref()
                .and_then(|board| pvz_app::render::shovel_button_rect(&store, board))
                .map(|rect| ShovelButtonRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                })
                .unwrap_or_default();
            session.shovel_button = shovel;
            let target = session.board.as_ref().and_then(|board| {
                board
                    .plants
                    .iter()
                    .find(|(_, plant)| !plant.dead && plant.seed_type == SeedType::SeedPeashooter)
                    .map(|(_, plant)| {
                        (
                            board.grid_to_pixel_x(plant.plant_col) + 40,
                            board.grid_to_pixel_y(plant.plant_col, plant.row),
                        )
                    })
            });
            let (outcome, effects) = {
                let board = session.board.as_mut().expect("the board is up");
                let in_hand = board.cursor_tool.is_some();
                if !in_hand {
                    pvz_core::gameplay::board_mouse_down_with_tool(
                        board,
                        shovel.x + shovel.width / 2,
                        shovel.y + shovel.height / 2,
                        shovel,
                    )
                } else if let Some((x, y)) = target {
                    pvz_core::gameplay::board_mouse_down_with_tool(board, x, y, shovel)
                } else {
                    (pvz_core::gameplay::ClickOutcome::Nothing, Vec::new())
                }
            };
            if !effects.is_empty() {
                // picking the shovel up moves the state to DIG, a dig moves it
                // to KEEP_DIGGING or COMPLETED -- either way there is work
                assert_ne!(
                    outcome,
                    pvz_core::gameplay::ClickOutcome::Nothing,
                    "a tutorial click does something"
                );
                session.apply_tutorial_effects(&effects);
                continue;
            }
        }

        tick(&mut session, 1.0, &mut events);
        ticks += 1;
        let mut start_playing = false;
        for event in events.drain(..) {
            match event {
                SceneEvent::DaveTalk(index) => {
                    session.start_dave_dialog(index, store.strings());
                }
                SceneEvent::StartPlaying => start_playing = true,
                _ => {}
            }
        }
        if start_playing {
            apply_exit(&mut session, SceneExit::IntroFinished, &mut events);
        }
    }

    assert_eq!(
        session.scene,
        Scene::Playing,
        "the opening reached gameplay in {ticks} ticks"
    );
    // the tutorial pitch, then the bowling pitch, in C++ order
    assert_eq!(&lines[..7], &[2400, 2401, 2402, 2403, 2404, 2405, 2406]);
    assert!(lines.contains(&2410), "Dave came back with the wall-nut");
    assert!(lines.contains(&2415), "and finished the bowling pitch");
    assert_eq!(
        session
            .board
            .as_ref()
            .unwrap()
            .count_plant_by_type(SeedType::SeedPeashooter),
        0,
        "the lawn was cleared"
    );

    let board = session.board.as_ref().unwrap();
    assert!(board.base.show_shovel);
    assert!(board.challenge.show_bowling_line, "the foul line is up");
    assert_eq!(board.seed_packets[0].packet_type, SeedType::SeedWallnut);
}
/// The tutorial arrow is a particle the shell has to be able to take back.
///
/// // ref: TutorialArrowShow / TutorialArrowRemove (Board.cpp:3969-3980) -- the
/// C++ keeps mTutorialParticleID and kills exactly that system, because the
/// flashing arrow has to vanish the moment the player picks the shovel up.
#[test]
fn the_tutorial_arrow_is_killed_when_the_shovel_is_picked_up() {
    let Some(pak) = pak() else {
        return;
    };
    let store = AssetStore::open(Some(&pak));
    let mut session = first_time_session();
    // ref: PvzpParticleLoadDefinitions (PvzpParticle.cpp:203-222)
    let source = pvz_asset::ResourceSource {
        pak: store.pak(),
        dir: None,
    };
    assert!(
        session.load_particle_definitions(&source) > 0,
        "the pak carries the particle definitions"
    );

    let shovel = ShovelButtonRect {
        x: 609,
        y: 0,
        width: 70,
        height: 72,
    };
    session.shovel_button = shovel;

    // the tutorial starts: the arrow goes up over the plate
    let effects = {
        let board = session.board.as_mut().expect("the board is up");
        pvz_core::gameplay::set_tutorial_state(
            board,
            pvz_core::enums::TutorialState::TutorialShovelPickup,
            shovel,
        )
    };
    session.apply_tutorial_effects(&effects);
    let arrow = session.tutorial_arrow.expect("the arrow is up");
    assert!(!session.particles.is_empty());

    // picking the shovel up kills the arrow (RemoveArrow) and moves on
    let (_, effects) = {
        let board = session.board.as_mut().expect("the board is up");
        pvz_core::gameplay::board_mouse_down_with_tool(
            board,
            shovel.x + shovel.width / 2,
            shovel.y + shovel.height / 2,
            shovel,
        )
    };
    session.apply_tutorial_effects(&effects);

    assert_eq!(session.tutorial_arrow, None, "the handle is dropped");
    assert!(
        session.particles.system_id_at(0) != Some(arrow),
        "the arrow system is gone"
    );
}
/// The lesson the report pinned down: a click during the 1-5 intro must reach
/// the board once Dave has left, or the shovel can never be picked up.
///
/// // ref: CutScene::MouseDown (1652-1669) -> AdvanceCrazyDaveDialog's
/// "no line pending" guard -> Board::MouseDown (4401-4404)
#[test]
fn the_tutorial_click_reaches_the_board_once_dave_has_left() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    store.ensure_resolved(pvz_ui::board_hud::IMAGE_SHOVELBANK);
    let mut session = first_time_session();
    let shovel = ShovelButtonRect {
        x: 609,
        y: 0,
        width: 70,
        height: 72,
    };
    session.shovel_button = shovel;

    // walk the intro until the game waits for the shovel
    let mut events = Vec::new();
    for _ in 0..2000 {
        if session.crazy_dave.message_index != -1 {
            session.advance_dave_dialog(store.strings());
            continue;
        }
        let waiting = session
            .board
            .as_ref()
            .map(|board| {
                board.base.tutorial_state == pvz_core::enums::TutorialState::TutorialShovelPickup
            })
            .unwrap_or(false);
        if waiting {
            break;
        }
        tick(&mut session, 1.0, &mut events);
        for event in events.drain(..) {
            if let SceneEvent::DaveTalk(index) = event {
                session.start_dave_dialog(index, store.strings());
            }
        }
    }

    // Dave is still inside his cut scene window, but he has no line up: the
    // click belongs to the board
    assert!(session.cutscene.as_ref().unwrap().is_showing_crazy_dave());
    assert_eq!(session.crazy_dave.message_index, -1);
    assert_eq!(session.intro_click_target(), IntroClick::Board);

    let outcome = session.level_intro_click(
        shovel.x + shovel.width / 2,
        shovel.y + shovel.height / 2,
        store.strings(),
    );
    assert_eq!(
        outcome,
        Some(pvz_core::gameplay::ClickOutcome::PickedUpTool),
        "the plate answers"
    );
    assert_eq!(
        session.board.as_ref().unwrap().cursor_tool,
        Some(pvz_core::board::CursorTool::Shovel)
    );

    // and the click on a peashooter digs it up through the same path
    let target = session.board.as_ref().and_then(|board| {
        board.plants.iter().find(|(_, p)| !p.dead).map(|(_, p)| {
            (
                board.grid_to_pixel_x(p.plant_col) + 40,
                board.grid_to_pixel_y(p.plant_col, p.row),
            )
        })
    });
    let (x, y) = target.expect("a tutorial peashooter");
    let dug = session.level_intro_click(x, y, store.strings());
    assert!(
        matches!(dug, Some(pvz_core::gameplay::ClickOutcome::Dug { .. })),
        "the plant is gone ({dug:?})"
    );
}

/// A normal level (the shovel shows from 1-5 on) has to work the same way once
/// the level is playing, not only during the tutorial.
#[test]
fn the_shovel_works_on_a_playing_level_too() {
    let mut session = AppSession::new(None, false, false);
    session.level = 6;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    session.start_playing();

    let shovel = ShovelButtonRect {
        x: 456,
        y: 0,
        width: 70,
        height: 72,
    };
    session.shovel_button = shovel;
    assert!(session.board.as_ref().unwrap().base.show_shovel);

    // put a peashooter down and dig it up
    let planted = {
        let board = session.board.as_mut().unwrap();
        pvz_core::gameplay::add_plant(board, 2, 2, SeedType::SeedPeashooter, SeedType::SeedNone)
            .expect("the plant lands")
    };
    assert_eq!(
        session.board_click(shovel.x + shovel.width / 2, shovel.y + shovel.height / 2),
        pvz_core::gameplay::ClickOutcome::PickedUpTool
    );
    let (x, y) = {
        let board = session.board.as_ref().unwrap();
        let plant = board.plants.get_at(planted as u32).unwrap();
        (
            board.grid_to_pixel_x(plant.plant_col) + 40,
            board.grid_to_pixel_y(plant.plant_col, plant.row),
        )
    };
    assert!(
        matches!(
            session.board_click(x, y),
            pvz_core::gameplay::ClickOutcome::Dug { .. }
        ),
        "the shovel digs"
    );
    assert!(session
        .board
        .as_ref()
        .unwrap()
        .plants
        .get_at(planted as u32)
        .map(|p| p.dead)
        .unwrap_or(true));
}
/// One quad's pixel box inside the 800x600 canvas.
fn quad_pixel_box(quad: &pvz_render::Quad) -> (i32, i32, i32, i32) {
    let to_px = |x: f32, y: f32| {
        (
            ((x + 1.0) * 0.5 * 800.0).clamp(0.0, 800.0),
            ((1.0 - y) * 0.5 * 600.0).clamp(0.0, 600.0),
        )
    };
    let (x0, y0) = to_px(quad.corners[0].0, quad.corners[0].1);
    let (x1, y1) = to_px(quad.corners[2].0, quad.corners[2].1);
    (
        x0.min(x1) as i32,
        y0.min(y1) as i32,
        x0.max(x1) as i32,
        y0.max(y1) as i32,
    )
}

/// Picking the shovel up has to be visible: the original swaps the mouse for
/// the shovel art while it is in hand.
///
/// // ref: CursorObject::Draw (CursorObject.cpp:80-86) + Update (69-71) -- the
/// cursor object sits at (mouse - 25, mouse - 35) and the shovel at (10, -30),
/// i.e. (mouse - 15, mouse - 65) on screen.
#[test]
fn the_shovel_follows_the_pointer() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = first_time_session();
    session.start_playing();
    session.pointer = (400, 300);
    if let Some(board) = session.board.as_mut() {
        board.cursor_tool = Some(pvz_core::board::CursorTool::Shovel);
    }

    let list =
        pvz_app::render::build_frame(&mut session, &mut store, pvz_render::Canvas::new(800, 600));
    let mut boxes = Vec::new();
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if sprite.id != pvz_ui::board_hud::IMAGE_SHOVEL {
            continue;
        }
        for quad in &batch.quads {
            boxes.push(quad_pixel_box(&quad.quad));
        }
    }
    // pointer (400, 300) -> shovel (400 - 15, 300 - 65)
    assert!(
        boxes
            .iter()
            .any(|(x, y, _, _)| (*x - 385).abs() <= 2 && (*y - 235).abs() <= 2),
        "the shovel trails the pointer at (385, 235), got {boxes:?}"
    );
    // ref: Board::DrawShovel (6857-6874) -- the stone plate keeps drawing
    // while the shovel is in the cursor, even though the shovel art inside it
    // is hidden
    let plate_quads = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| (s.id.as_str(), batch.quads.len())))
        .filter(|(id, _)| *id == pvz_ui::board_hud::IMAGE_SHOVELBANK)
        .map(|(_, n)| n)
        .sum::<usize>();
    assert!(plate_quads > 0, "the shovel plate stays on screen");
    assert_eq!(
        boxes.len(),
        1,
        "only the cursor shovel draws, not the idle one in the plate: {boxes:?}"
    );

    // Putting the shovel down brings the plate shovel back (6864-6872).
    session.board.as_mut().unwrap().cursor_tool = None;
    let list =
        pvz_app::render::build_frame(&mut session, &mut store, pvz_render::Canvas::new(800, 600));
    let plate_rect = {
        let board = session.board.as_ref().unwrap();
        pvz_app::render::shovel_button_rect(&store, board).expect("the plate rect")
    };
    let mut idle = Vec::new();
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if sprite.id != pvz_ui::board_hud::IMAGE_SHOVEL {
            continue;
        }
        for quad in &batch.quads {
            idle.push(quad_pixel_box(&quad.quad));
        }
    }
    // ref: 6871 -- the idle shovel sits 7 px left and 3 px up inside the plate
    assert!(
        idle.iter()
            .any(|(x, y, _, _)| (*x - (plate_rect.x - 7)).abs() <= 2 && *y <= 3),
        "the idle shovel is back in the plate at ({}, -3), got {idle:?}",
        plate_rect.x - 7
    );
}
/// The seed in hand is the plant itself (not the card), and it has to follow
/// the pointer.
///
/// // ref: CursorObject::Draw (186-205) -- Plant::DrawSeedType at (-10,
/// PlantDrawHeightOffset - 25) inside a cursor object that sits at
/// (mouse - 25, mouse - 35).
#[test]
fn the_seed_in_hand_follows_the_pointer() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = first_time_session();
    session.start_playing();
    session.pointer = (400, 300);

    // count the peashooter art without a seed in hand
    let count_peashooter = |list: &pvz_render::RenderList| {
        let mut n = 0;
        for batch in &list.batches {
            let Some(sprite) = list.batch_sprite(batch) else {
                continue;
            };
            if sprite.id.starts_with("IMAGE_REANIM_PEASHOOTER") {
                n += batch.quads.len();
            }
        }
        n
    };
    let before = {
        let list = pvz_app::render::build_frame(
            &mut session,
            &mut store,
            pvz_render::Canvas::new(800, 600),
        );
        count_peashooter(&list)
    };

    if let Some(board) = session.board.as_mut() {
        board.cursor_plant = Some(pvz_core::board::CursorPlant {
            seed_type: SeedType::SeedPeashooter,
            imitater_type: SeedType::SeedNone,
            seed_bank_index: 0,
        });
    }
    let list =
        pvz_app::render::build_frame(&mut session, &mut store, pvz_render::Canvas::new(800, 600));
    let after = count_peashooter(&list);
    assert!(
        after > before,
        "the carried plant draws ({before} -> {after} quads)"
    );

    // and it sits around the pointer, not on the lawn
    let mut boxes = Vec::new();
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if !sprite.id.starts_with("IMAGE_REANIM_PEASHOOTER") {
            continue;
        }
        for quad in &batch.quads {
            boxes.push(quad_pixel_box(&quad.quad));
        }
    }
    assert!(
        boxes
            .iter()
            .any(|(x, y, _, _)| (250..=500).contains(x) && (150..=400).contains(y)),
        "the carried peashooter is drawn near the pointer (400, 300), got {boxes:?}"
    );
}
/// A carried seed also ghosts onto the square the pointer is over, so the
/// player can see where it will land.
///
/// // ref: CursorPreview::Update (CursorObject.cpp:238-276) + Draw (278-342)
#[test]
fn the_carried_seed_ghosts_onto_the_square() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = first_time_session();
    session.start_playing();
    // row 2, column 1 -- a bowling board only accepts the three left columns
    // (Challenge::CanPlantAt 2196-2201), so the ghost can only land there
    let (col, row) = (1, 2);
    let (x, y) = {
        let board = session.board.as_ref().unwrap();
        (
            board.grid_to_pixel_x(col) + 40,
            board.grid_to_pixel_y(col, row) + 40,
        )
    };
    session.pointer = (x, y);
    if let Some(board) = session.board.as_mut() {
        board.cursor_plant = Some(pvz_core::board::CursorPlant {
            seed_type: SeedType::SeedPeashooter,
            imitater_type: SeedType::SeedNone,
            seed_bank_index: 0,
        });
    }

    let list =
        pvz_app::render::build_frame(&mut session, &mut store, pvz_render::Canvas::new(800, 600));
    let mut boxes = Vec::new();
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if !sprite.id.starts_with("IMAGE_REANIM_PEASHOOTER") {
            continue;
        }
        for quad in &batch.quads {
            boxes.push((quad_pixel_box(&quad.quad), quad.alpha));
        }
    }
    // the ghost lands on the square, not under the pointer's own pixel
    let square_x = {
        let board = session.board.as_ref().unwrap();
        board.grid_to_pixel_x(col)
    };
    let ghost = boxes
        .iter()
        .find(|((bx, _, _, _), alpha)| (*bx - square_x).abs() <= 90 && *alpha < 0.9);
    assert!(
        ghost.is_some(),
        "a translucent peashooter sits on column {col}, got {boxes:?}"
    );
}
/// The right button puts the tool back through the session, not just the core.
/// // ref: Board::MouseDownWithTool (3984-3988)
#[test]
fn a_right_click_returns_the_shovel() {
    let mut session = AppSession::new(None, false, false);
    session.level = 6;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    session.start_playing();

    let shovel = ShovelButtonRect {
        x: 456,
        y: 0,
        width: 70,
        height: 72,
    };
    session.shovel_button = shovel;
    assert_eq!(
        session.board_click(shovel.x + shovel.width / 2, shovel.y + shovel.height / 2),
        pvz_core::gameplay::ClickOutcome::PickedUpTool
    );
    assert!(session.board.as_ref().unwrap().cursor_tool.is_some());

    assert_eq!(
        session.cancel_cursor(),
        pvz_core::gameplay::ClickOutcome::Dropped
    );
    assert_eq!(session.board.as_ref().unwrap().cursor_tool, None);
    assert!(session
        .board
        .as_ref()
        .unwrap()
        .pending_sounds
        .contains(&"FOLEY_DROP"));
}

/// The seed bank must not paint over Dave's speech bubble.
///
/// // ref: `Board::DrawGameObjects` (6237-6261) -- `RENDER_ITEM_BOTTOM_UI` (the
/// bank) gets `RENDER_LAYER_UI_BOTTOM + 1` while the level plays, and Dave's
/// bubble rides `RENDER_ITEM_TOP_UI` = `RENDER_LAYER_UI_TOP`, so the original
/// always paints the bubble on top. The port painted the bank last
/// unconditionally, which put the strip across Dave's line during the bowling
/// level's 2410 "we're going bowling" pitch.
///
/// The intro is the other way round: before the level starts the bank's z is
/// `RENDER_LAYER_ABOVE_UI`, which outranks `RENDER_LAYER_UI_TOP`.
#[test]
fn the_seed_bank_never_covers_daves_speech_bubble() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    // the shovel plate's art has to be decoded before `shovel_button_rect` can
    // answer, exactly like the whole-opening test above
    store.ensure_resolved(pvz_ui::board_hud::IMAGE_SHOVELBANK);
    let mut session = first_time_session();
    // run the opening until the level plays, clicking through Dave and the
    // shovel tutorial exactly like the whole-opening test
    let mut events = Vec::new();
    let mut ticks = 0;
    while ticks < 4000 && session.scene != Scene::Playing {
        if session.crazy_dave.message_index != -1 {
            session.advance_dave_dialog(store.strings());
            continue;
        }
        let in_tutorial = session
            .board
            .as_ref()
            .map(|board| {
                pvz_core::cutscene::Cutscene::is_in_shovel_tutorial(board.base.tutorial_state)
            })
            .unwrap_or(false);
        if in_tutorial {
            let shovel = session
                .board
                .as_ref()
                .and_then(|board| pvz_app::render::shovel_button_rect(&store, board))
                .map(|rect| ShovelButtonRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                })
                .unwrap_or_default();
            session.shovel_button = shovel;
            let target = session.board.as_ref().and_then(|board| {
                board
                    .plants
                    .iter()
                    .find(|(_, plant)| !plant.dead && plant.seed_type == SeedType::SeedPeashooter)
                    .map(|(_, plant)| {
                        (
                            board.grid_to_pixel_x(plant.plant_col) + 40,
                            board.grid_to_pixel_y(plant.plant_col, plant.row),
                        )
                    })
            });
            let (_, effects) = {
                let board = session.board.as_mut().expect("the board is up");
                if board.cursor_tool.is_none() {
                    pvz_core::gameplay::board_mouse_down_with_tool(
                        board,
                        shovel.x + shovel.width / 2,
                        shovel.y + shovel.height / 2,
                        shovel,
                    )
                } else if let Some((x, y)) = target {
                    pvz_core::gameplay::board_mouse_down_with_tool(board, x, y, shovel)
                } else {
                    (pvz_core::gameplay::ClickOutcome::Nothing, Vec::new())
                }
            };
            if !effects.is_empty() {
                session.apply_tutorial_effects(&effects);
                continue;
            }
        }
        tick(&mut session, 1.0, &mut events);
        ticks += 1;
        let start_playing = events
            .iter()
            .any(|event| matches!(event, SceneEvent::StartPlaying));
        for event in events.drain(..) {
            if let SceneEvent::DaveTalk(index) = event {
                session.start_dave_dialog(index, store.strings());
            }
        }
        if start_playing {
            apply_exit(&mut session, SceneExit::IntroFinished, &mut events);
            events.clear();
        }
    }
    assert_eq!(
        session.scene,
        Scene::Playing,
        "the opening reached gameplay"
    );

    // Dave comes back with his bowling pitch while the level already plays,
    // which is exactly the frame the bank used to cover.
    session
        .crazy_dave
        .enter(false, &mut |min, max| min + (max - min) / 2);
    session.crazy_dave.talk_index(2410, "we're going bowling");

    let list =
        pvz_app::render::build_frame(&mut session, &mut store, pvz_render::Canvas::new(800, 600));
    let first_batch = |needle: &str| {
        list.batches.iter().position(|batch| {
            batch
                .sprite
                .and_then(|index| list.sprites.get(index as usize))
                .map(|sprite| sprite.id == needle)
                .unwrap_or(false)
        })
    };
    let bank = first_batch(pvz_ui::seed_bank_draw::IMAGE_CONVEYORBELT_BACKDROP)
        .expect("the bowling belt is on screen");
    let bubble = list
        .batches
        .iter()
        .position(|batch| {
            batch
                .sprite
                .and_then(|index| list.sprites.get(index as usize))
                .map(|sprite| sprite.id.starts_with("IMAGE_STORE_SPEECHBUBBLE"))
                .unwrap_or(false)
        })
        .expect("Dave's bubble is up");
    assert!(
        bubble > bank,
        "the bubble paints over the belt (bank batch {bank}, bubble batch {bubble})"
    );
}
