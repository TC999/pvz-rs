//! The seed-choosing panel: its buttons, the card portraits and the tooltip.
//!
//! The panel used to paint labelled placeholder rectangles instead of the six
//! GameButton skins, and an empty card for every plant whose portrait is a
//! reanimation. These tests pin the real art:
//! * the disabled/enabled "Let's Rock" plate and its additive hover glow,
//! * the rounded Almanac/Shop plates and the stone menu plate,
//! * the plant portrait inside each card,
//! * the seed tooltip the panel pins over the hovering pointer.

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_render::Canvas;
use pvz_ui::seed_chooser::{ChooserContext, ChosenSeedState};

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

/// The chooser held open with the cutscene parked past preload.
/// // ref: CutScene.cpp:1142-1163 + LawnApp::ShowSeedChooser
fn open_chooser(session: &mut AppSession) {
    // level 12, set *before* the board is built: a level-1 board carries the
    // tutorial peashooter in its bank already
    session.level = 12;
    session.pre_new_game();
    if let Some(cutscene) = session.cutscene.as_mut() {
        cutscene.seed_choosing = true;
        cutscene.preloaded = true;
    }
    session.scene = Scene::SeedChoosing;
    session.chooser = Some(pvz_ui::seed_chooser::SeedChooserScreen::new(session));
    if let Some(chooser) = session.chooser.as_mut() {
        chooser.mouse_visible = true;
    }
    park_seed_bank(session);
}

/// Put the bank strip where the cutscene leaves it when the chooser opens.
/// // ref: CutScene.cpp:1180-1193 -- it slides down to y = 0 and darkens to 128
fn park_seed_bank(session: &mut AppSession) {
    if let Some(board) = session.board.as_mut() {
        board.seed_bank.x = pvz_core::constants::SEED_BANK_OFFSET_X;
        board.seed_bank.y = 0;
        board.seed_bank.cut_scene_darken = 128;
    }
}

/// The same panel, but for a profile that owns the Imitater.
fn open_chooser_with_imitater(session: &mut AppSession) {
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.level = 12;
    player.purchases[pvz_core::enums::StoreItem::StoreItemPlantImitater as usize] = 1;
    session.player = Some(player);
    session.level = 12;
    session.pre_new_game();
    if let Some(cutscene) = session.cutscene.as_mut() {
        cutscene.seed_choosing = true;
        cutscene.preloaded = true;
    }
    session.scene = Scene::SeedChoosing;
    session.chooser = Some(pvz_ui::seed_chooser::SeedChooserScreen::new(session));
    if let Some(chooser) = session.chooser.as_mut() {
        chooser.mouse_visible = true;
    }
    park_seed_bank(session);
}

fn drawn_ids(list: &pvz_render::RenderList) -> Vec<String> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect()
}

fn first_grid_slot(session: &AppSession) -> Option<(i32, i32)> {
    let chooser = session.chooser.as_ref()?;
    chooser
        .chosen_seeds
        .iter()
        .filter(|chosen| chosen.seed_state == ChosenSeedState::SeedInChooser)
        .find(|chosen| ChooserContext::has_seed_type(session, chosen.seed_type))
        .map(|chosen| (chosen.x + 25, chosen.y + 35))
}

fn fill_bank(session: &mut AppSession) {
    let packets = ChooserContext::num_packets(session);
    for _ in 0..packets {
        let Some((x, y)) = first_grid_slot(session) else {
            break;
        };
        session.chooser_mouse_move(x, y);
        let _ = session.chooser_mouse_down(x, y);
        // ref: ClickedSeedInChooser (837-838) -- the card flies for 25 ticks
        for _ in 0..30 {
            session.tick_chooser();
        }
    }
}

/// The backdrop, the plates at the foot of the panel and the stone menu plate
/// all paint, and the cards carry their plant portraits.
/// // ref: SeedChooserScreen::Draw (335-431)
#[test]
fn the_chooser_paints_its_buttons_and_card_portraits() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    open_chooser(&mut session);

    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids = drawn_ids(&list);
    for expected in [
        // ref: 344 -- the panel backdrop
        pvz_ui::seed_chooser_draw::IMAGE_SEEDCHOOSER_BACKGROUND,
        // ref: 421 + EnableStartButton(false) -- the start plate starts disabled
        pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_DISABLED,
        // ref: 423-425 -- the two rounded plates
        pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON2,
        // ref: 426-429 -- the stone menu plate
        pvz_ui::dialog::IMAGE_BUTTON_LEFT,
        // ref: 350 -- the header, in its dwarven font
        "FONTIMAGE:FONT_DWARVENTODCRAFT18YELLOW",
        // ref: SeedPacket.cpp:583 -- the card costs
        "FONTIMAGE:FONT_PICO129",
    ] {
        assert!(
            ids.iter().any(|id| id.contains(expected)),
            "the panel must paint {expected} (got {ids:?})"
        );
    }
    // ref: 352-374 -- an owned seed's card paints the plant's reanimation, not
    // an empty card; the layer art ids carry the REANIM_ prefix
    assert!(
        ids.iter().any(|id| id.contains("REANIM_")),
        "the card portraits must paint (got {ids:?})"
    );
}

/// A full bank arms the plate, and hovering it adds the additive glow.
/// // ref: EnableStartButton (793-798) + GameButton::Draw (191-196)
#[test]
fn a_full_bank_arms_the_start_plate_and_hovering_glows() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    open_chooser(&mut session);
    fill_bank(&mut session);
    let chooser = session.chooser.as_ref().expect("the chooser stays up");
    assert!(!chooser.start_button.disabled, "the plate is armed");

    let button = chooser.start_button;
    let pointer = (button.x + button.width / 2, button.y + button.height / 2);
    session.chooser_mouse_move(pointer.0, pointer.1);
    session.tick_chooser();
    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids = drawn_ids(&list);
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON),
        "the armed plate draws its normal art (got {ids:?})"
    );
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_GLOW),
        "the hovered plate draws its glow (got {ids:?})"
    );
}

/// The pointer over a card pins the tooltip, which paints with the tooltip
/// fonts and the plant's name.
/// // ref: ShowToolTip (853-938) + ToolTipWidget::Draw (178-249)
#[test]
fn hovering_a_card_pins_the_seed_tooltip() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    open_chooser(&mut session);
    let Some((x, y)) = first_grid_slot(&session) else {
        return;
    };
    session.chooser_mouse_move(x, y);
    session.tick_chooser();
    pvz_app::scene::tick_chooser_tooltip(&mut session, &store);

    let chooser = session.chooser.as_ref().expect("the chooser stays up");
    assert!(chooser.tool_tip.visible, "the tooltip is pinned");
    assert!(
        !chooser.tool_tip.title.is_empty(),
        "the tooltip names the seed"
    );

    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids = drawn_ids(&list);
    for expected in ["FONTIMAGE:FONT_TINYBOLD", "FONTIMAGE:FONT_PICO129"] {
        assert!(
            ids.iter().any(|id| id.contains(expected)),
            "the tooltip must paint {expected} (got {ids:?})"
        );
    }
}

/// The Imitater button opens the copy-a-seed box, a card fills the chooser's
/// Imitater slot, and the box closes back onto the pick screen.
/// // ref: SeedChooserScreen.cpp:1010-1020 + ImitaterDialog.cpp:164-186
#[test]
fn the_imitater_button_opens_the_box_and_a_card_fills_the_slot() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    open_chooser_with_imitater(&mut session);

    let button = session
        .chooser
        .as_ref()
        .expect("the chooser is up")
        .imitater_button;
    let (x, y) = (button.x + 25, button.y + 35);
    session.chooser_mouse_move(x, y);
    session.tick_chooser();
    let _ = session.chooser_mouse_down(x, y);
    assert_eq!(
        session.scene,
        Scene::Overlay(pvz_app::scene::OverlayKind::Imitater),
        "the packet button opens the box"
    );

    pvz_app::scene::settle_imitater_dialog(&mut session, &store);
    // the box paints over the panel
    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids = drawn_ids(&list);
    for expected in [
        pvz_ui::dialog::IMAGE_DIALOG_TOPLEFT,
        pvz_ui::dialog::IMAGE_DIALOG_CENTERMIDDLE,
        pvz_ui::draw_packet::IMAGE_SEEDS,
    ] {
        assert!(
            ids.iter().any(|id| id == expected),
            "the box must paint {expected} (got {ids:?})"
        );
    }

    // pick the first owned card the box lists
    let seed = pvz_ui::imitater_dialog::copyable_seed_types()
        .find(|seed| ChooserContext::has_seed_type(&session, *seed))
        .expect("the profile owns a copyable seed");
    let (cx, cy) = session
        .imitater_dialog
        .as_ref()
        .expect("the box is up")
        .seed_position(seed);
    assert!(
        session.imitater_press(cx + 10, cy + 10),
        "the card was picked"
    );
    assert_eq!(session.scene, Scene::SeedChoosing, "the box closes back");

    let imitater = session
        .chooser
        .as_ref()
        .expect("the chooser stayed")
        .chosen_seeds[pvz_core::enums::SeedType::SeedImitater as usize];
    assert_eq!(imitater.imitater_type, seed, "the mimic is installed");
    assert_ne!(
        imitater.seed_state,
        ChosenSeedState::SeedPacketHidden,
        "the Imitater left its button"
    );
}

/// The chooser is drawn *over* the level's seed bank strip, exactly like the
/// board shows it during the level.
/// // ref: Board::DrawUIBottom (7176-7182) -> SeedBank::Draw (929-993)
#[test]
fn the_chooser_sits_on_the_levels_seed_bank_strip() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));

    // before the cutscene preloads the strip is hidden (931-934)
    let mut session = AppSession::new(None, false, false);
    session.pre_new_game();
    session.scene = Scene::LevelIntro;
    if let Some(cutscene) = session.cutscene.as_mut() {
        cutscene.preloaded = false;
    }
    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    assert!(
        !drawn_ids(&list)
            .iter()
            .any(|id| id == pvz_ui::seed_bank_draw::IMAGE_SEEDBANK),
        "the strip must stay off screen before the preload"
    );

    // with the chooser up the strip is under the panel, with one empty-bank
    // silhouette per slot
    open_chooser(&mut session);
    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids = drawn_ids(&list);
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::seed_bank_draw::IMAGE_SEEDBANK),
        "the seed bank strip draws under the chooser (got {ids:?})"
    );
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::seed_chooser_draw::IMAGE_SEEDPACKETSILHOUETTE),
        "the empty bank slots keep their silhouettes"
    );
}

/// The chooser's menu plate opens its own variant of the options box: the pick
/// screen keeps painting underneath, Restart and View Almanac stay hidden, and
/// Back To Game returns to the chooser.
/// // ref: SeedChooserScreen.cpp:750-756 + NewOptionsDialog.cpp:80-111
#[test]
fn the_chooser_menu_opens_its_own_options_box() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    open_chooser(&mut session);

    let button = session
        .chooser
        .as_ref()
        .expect("the chooser is up")
        .menu_button;
    let (x, y) = (button.x + 50, button.y + 20);
    session.chooser_mouse_move(x, y);
    session.tick_chooser();
    let _ = session.chooser_mouse_down(x, y);
    let _ = session.chooser_mouse_up(x, y);
    assert_eq!(
        session.scene,
        Scene::Overlay(pvz_app::scene::OverlayKind::Options),
        "the menu plate opens the box"
    );
    assert!(session.options_from_chooser, "the opener is remembered");

    // the pick-screen variant: only the Main Menu row above Back To Game
    use pvz_ui::options_draw::{OptionsButton, OptionsLayout};
    let layout = session.options_layout();
    assert!(
        !layout.stone_button_visible(OptionsButton::RestartLevel),
        "no Restart Level on the pick screen"
    );
    assert!(
        !layout.stone_button_visible(OptionsButton::ViewAlmanac),
        "no View Almanac on the pick screen"
    );
    assert!(layout.stone_button_visible(OptionsButton::MainMenu));
    // and it is the plain (non-selector) variant, like the in-level menu
    assert_eq!(
        layout.from_game_selector,
        OptionsLayout::in_game().from_game_selector
    );

    // the chooser keeps painting behind the box
    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids = drawn_ids(&list);
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::seed_chooser_draw::IMAGE_SEEDCHOOSER_BACKGROUND),
        "the pick screen stays visible under the box (got {ids:?})"
    );

    // Back To Game comes back to the chooser, not out of the level
    session.close_overlay();
    assert_eq!(session.scene, Scene::SeedChoosing);
    assert!(!session.options_from_chooser, "the opener flag clears");
    assert!(session.chooser.is_some(), "the level was not abandoned");

    // the board's own pause menu still offers its three rows
    session.options_from_board = true;
    let in_game = session.options_layout();
    assert!(in_game.stone_button_visible(OptionsButton::RestartLevel));
    assert!(in_game.stone_button_visible(OptionsButton::ViewAlmanac));
}

/// Extra seed slots bought in the store raise the bank past the default six.
/// // ref: Board::GetNumSeedsInBank (Board.cpp:8619) -- 6 +
/// // mPurchases[STORE_ITEM_PACKET_UPGRADE], and the chooser reads
/// // mSeedBank->mNumPackets.
#[test]
fn purchased_slots_raise_the_bank_past_six() {
    let mut session = AppSession::new(None, false, false);
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.level = 12;
    player.purchases[pvz_core::enums::StoreItem::StoreItemPacketUpgrade as usize] = 2;
    session.player = Some(player);
    session.level = 12;
    session.pre_new_game();
    let (num_packets, cached_upgrades, bank_x) = {
        let board = session.board.as_ref().expect("the board is built");
        (
            board.seed_bank.num_packets,
            board.packet_upgrades,
            board.seed_bank.x,
        )
    };
    assert_eq!(num_packets, 8, "six + two bought slots");
    assert_eq!(cached_upgrades, 2, "the cached count is live");
    assert_eq!(ChooserContext::num_packets(&session), 8);

    // the chooser's bank layout follows the wider count: slot 7 is placed by
    // the 8-packet spacing table, not the 6-packet one
    let chooser = pvz_ui::seed_chooser::SeedChooserScreen::new(&mut session);
    let x7 = chooser.seed_position_in_bank(&session, 7).0;
    let expect_x = bank_x - ChooserContext::screen_origin(&session).0
        + pvz_core::seed_bank::SeedBank::packet_position_x(7, 8, false, false);
    assert_eq!(x7, expect_x);

    // A second purchase (8 -> 10 slots) goes through the store's two hooks:
    // UpdateWidth re-measures the bank, then UpdateAfterPurchase re-lays the
    // existing banked cards out for the new spacing table.
    session
        .player
        .as_mut()
        .unwrap()
        .purchases[pvz_core::enums::StoreItem::StoreItemPacketUpgrade as usize] = 4;
    let mut chooser = pvz_ui::seed_chooser::SeedChooserScreen::new(&mut session);
    let peashooter = pvz_core::enums::SeedType::SeedPeashooter;
    {
        let cs = &mut chooser.chosen_seeds[peashooter as usize];
        cs.seed_state = ChosenSeedState::SeedInBank;
        cs.seed_index_in_bank = 1;
    }
    session.chooser = Some(chooser);
    session.update_chooser_after_purchase();
    let x = session.chooser.as_ref().unwrap().chosen_seeds[peashooter as usize].x;
    assert_eq!(x, bank_x + 135, "8-slot pitch: 1 * 54 + 81");
    session.update_seed_bank_width();
    assert_eq!(ChooserContext::num_packets(&session), 10);
    session.update_chooser_after_purchase();
    let x = session.chooser.as_ref().unwrap().chosen_seeds[peashooter as usize].x;
    assert_eq!(x, bank_x + 130, "10-slot pitch: 1 * 51 + 79");
}

