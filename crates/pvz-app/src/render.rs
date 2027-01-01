//! Scene rendering: what each scene actually paints, in draw order.
//!
//! This is the assembly half of the render batch. `pvz-ui` decides *what* a
//! screen draws (rects, images, text) and `pvz-render` decides *how* a quad
//! becomes triangles; this module puts the two together for a scene and returns
//! one [`RenderList`] the app can submit.
//!
//! The draw order follows the C++:
//!
//! * the title screen -- `TitleScreen::Draw` (TitleScreen.cpp:85-210),
//! * the selector -- `GameSelector::Draw`, whose backdrop is the
//!   `SelectorScreen` reanimation (GameSelector.cpp:900-933),
//! * the board -- `Board::DrawBackdrop` (Board.cpp:5850-5901), background first
//!   and the sod roll on the first-playthrough tutorial levels.
//!
//! Everything here is headless: no wgpu, no winit. The app uploads whatever
//! textures the finished list references.

use pvz_core::enums::BackgroundType;
use pvz_render::{Canvas, RenderCanvas, RenderList};
use pvz_ui::seed_chooser::ChooserContext;
use pvz_ui::selector::SelectorButton;

use crate::assets::AssetStore;
use crate::scene::{AppSession, CutsceneReanim, OverlayKind, Scene};

/// ref: GameConstants.h:31 -- the board sits 220 px right of the canvas origin.
pub const BOARD_OFFSET: i32 = 220;

/// ref: `DrawFog` (Board.cpp:7323) -- the GPU path's 8-cel fog sheet.
/// (`IMAGE_FOG_SOFTWARE` is the 3-cel software-renderer fallback and is not
/// used: the port always runs the GPU path.)
const IMAGE_FOG: &str = "IMAGE_FOG";

/// ref: CutScene.cpp:1308 -- REANIM_READYSETPLANT is added at
/// RENDER_LAYER_SCREEN_FADE (900000), above the night-fog veil.
const READY_SET_PLANT_PATH: &str = "reanim/StartReadySetPlant.reanim";

/// The reanimation that draws the selector backdrop.
/// // ref: GameSelector.cpp:80 mSelectorReanim
pub const SELECTOR_REANIM: &str = "reanim/SelectorScreen.reanim";

/// Every tracked position the selector's doors ride on, read from the live
/// backdrop in one pass.
///
/// // ref: TrackButton (GameSelector.cpp:919-931) -- every Update moves eleven
/// buttons onto a reanimation track's current transform, so the click rect and
/// the painted art always agree. The port reads the same transforms here and
/// both the hit test and the draw go through them.
#[derive(Debug, Clone, Copy)]
pub struct SelectorGeometry {
    pub tracks: pvz_ui::selector::ModeDoorTracks,
    pub signs: [(f32, f32); 2],
    pub right: (f32, f32),
    /// the transform the welcome text rides (`woodsign1`)
    pub sign_overlay: Option<pvz_reanim::Matrix3>,
}

impl SelectorGeometry {
    pub fn read(reanim: &pvz_reanim::Reanimation, show_start_button: bool) -> Self {
        let ft = reanim.frame_time();
        let translation = |name: &str| {
            reanim
                .find_track_index(name)
                .map(|idx| reanim.current_transform(idx, &ft))
                .map(|t| (t.trans_x, t.trans_y))
                .unwrap_or((0.0, 0.0))
        };
        let sign_overlay = reanim
            .find_track_index("woodsign1")
            .map(|idx| reanim.attachment_overlay_matrix(idx));
        Self {
            tracks: pvz_ui::selector::ModeDoorTracks::from_lookup(&translation, show_start_button),
            signs: [translation("woodsign2"), translation("woodsign3")],
            right: translation("SelectorScreen_BG_Right"),
            sign_overlay,
        }
    }
}

/// The tag every selector cloud instance is registered under, so the draw pass
/// can select exactly the six cloud instances. The leaf and the flowers share
/// the same store and must not be caught by this prefix.
/// // ref: GameSelector.cpp:305-320 anim_cloud1/2/4/5/6/7
pub const SELECTOR_CLOUD_TAG: &str = "anim_cloud";

/// The image a background type paints. // ref: Board.cpp:5853-5866
pub fn background_image(background: BackgroundType) -> Option<&'static str> {
    match background {
        BackgroundType::Background1Day => Some("IMAGE_BACKGROUND1"),
        BackgroundType::Background2Night => Some("IMAGE_BACKGROUND2"),
        BackgroundType::Background3Pool => Some("IMAGE_BACKGROUND3"),
        BackgroundType::Background4Fog => Some("IMAGE_BACKGROUND4"),
        BackgroundType::Background5Roof => Some("IMAGE_BACKGROUND5"),
        BackgroundType::BackgroundMushroomGarden => Some("IMAGE_BACKGROUND_MUSHROOMGARDEN"),
        BackgroundType::BackgroundGreenhouse => Some("IMAGE_BACKGROUND_GREENHOUSE"),
        BackgroundType::BackgroundZombiquarium => Some("IMAGE_AQUARIUM1"),
        _ => None,
    }
}

/// The open-door interior overlay painted over the backdrop while a zombie
/// walks into the house. Returns the image id and its board-space position.
/// // ref: Board::DrawHouseDoorBottom (Board.cpp:6606-6616)
pub fn house_door_bottom_image(background: BackgroundType) -> Option<(&'static str, i32, i32)> {
    match background {
        BackgroundType::Background1Day => {
            Some(("IMAGE_BACKGROUND1_GAMEOVER_INTERIOR_OVERLAY", -126, 225))
        }
        BackgroundType::Background2Night => {
            Some(("IMAGE_BACKGROUND2_GAMEOVER_INTERIOR_OVERLAY", -125, 196))
        }
        BackgroundType::Background3Pool => {
            Some(("IMAGE_BACKGROUND3_GAMEOVER_INTERIOR_OVERLAY", -171, 241))
        }
        BackgroundType::Background4Fog => {
            Some(("IMAGE_BACKGROUND4_GAMEOVER_INTERIOR_OVERLAY", -172, 246))
        }
        _ => None,
    }
}

/// The door mask painted above the entities (gravestone layer) while a zombie
/// walks into the house. Returns the image id and its board-space position.
/// // ref: Board::DrawHouseDoorTop (Board.cpp:6618-6634)
pub fn house_door_top_image(background: BackgroundType) -> Option<(&'static str, i32, i32)> {
    match background {
        BackgroundType::Background1Day => Some(("IMAGE_BACKGROUND1_GAMEOVER_MASK", -130, 202)),
        BackgroundType::Background2Night => Some(("IMAGE_BACKGROUND2_GAMEOVER_MASK", -128, 207)),
        BackgroundType::Background3Pool => Some(("IMAGE_BACKGROUND3_GAMEOVER_MASK", -172, 234)),
        BackgroundType::Background4Fog => Some(("IMAGE_BACKGROUND4_GAMEOVER_MASK", -173, 133)),
        BackgroundType::Background5Roof => Some(("IMAGE_BACKGROUND5_GAMEOVER_MASK", -220, 81)),
        BackgroundType::Background6Boss => Some(("IMAGE_BACKGROUND6_GAMEOVER_MASK", -220, 81)),
        _ => None,
    }
}

/// The images a scene needs decoded before it can be drawn.
///
/// The C++ loads a resource group when a screen is entered
/// (`PvzpLoadResources("LoaderBar")` and friends); the port decodes exactly the
/// ids the scene's draw path names.
pub fn scene_images(scene: Scene) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = vec!["IMAGE_BLANK"];
    match scene {
        Scene::Title => {
            ids.extend([
                pvz_ui::title::IMAGE_TITLESCREEN,
                pvz_ui::title::IMAGE_PVZ_LOGO,
                pvz_ui::title::IMAGE_POPCAP_LOGO,
                pvz_ui::title::IMAGE_PARTNER_LOGO,
                pvz_ui::title::IMAGE_LOADBAR_DIRT,
                pvz_ui::title::IMAGE_LOADBAR_GRASS,
                pvz_ui::title::IMAGE_REANIM_SODROLLCAP,
            ]);
        }
        Scene::Selector => ids.extend(selector_scene_images()),
        // the options dialog is a modal over whatever opened it
        // (LawnApp.cpp:610-618): the selector's options door, or the in-level
        // menu button. Both backdrops have to be decoded, or the panel paints
        // over a blank screen.
        Scene::Overlay(OverlayKind::Options) => {
            ids.extend(selector_scene_images());
            ids.extend(board_scene_images());
        }
        Scene::LevelIntro | Scene::Playing => ids.extend(board_scene_images()),
        Scene::SeedChoosing => {
            ids.extend([
                "IMAGE_BACKGROUND1",
                "IMAGE_BACKGROUND2",
                "IMAGE_BACKGROUND3",
                "IMAGE_BACKGROUND4",
                "IMAGE_BACKGROUND5",
                "IMAGE_BACKGROUND1UNSODDED",
                "IMAGE_SOD1ROW",
                "IMAGE_SOD3ROW",
                pvz_ui::seed_chooser_draw::IMAGE_SEEDCHOOSER_BACKGROUND,
                pvz_ui::seed_chooser_draw::IMAGE_SEEDCHOOSER_IMITATERADDON,
                pvz_ui::seed_chooser_draw::IMAGE_SEEDPACKETSILHOUETTE,
                pvz_ui::draw_packet::IMAGE_PACKET_PLANTS,
                pvz_ui::draw_packet::IMAGE_SEEDS,
                // ref: the six GameButton skins (SeedChooserScreen.cpp:61-147)
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON,
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_DISABLED,
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_GLOW,
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON2,
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON2_GLOW,
                pvz_ui::seed_chooser::IMAGE_IMITATERSEED,
                pvz_ui::seed_chooser::IMAGE_IMITATERSEEDDISABLED,
                // ref: DrawStoneButton (GameButton.cpp:41-75) -- the menu plate
                pvz_ui::dialog::IMAGE_BUTTON_LEFT,
                pvz_ui::dialog::IMAGE_BUTTON_MIDDLE,
                pvz_ui::dialog::IMAGE_BUTTON_RIGHT,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_LEFT,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_MIDDLE,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_RIGHT,
            ]);
        }
        Scene::Overlay(OverlayKind::Almanac { .. }) => {
            // ref: AlmanacDialog::Draw -- the three page backdrops + card art
            ids.extend([
                pvz_ui::almanac_draw::IMAGE_ALMANAC_INDEXBACK,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_PLANTBACK,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_ZOMBIEBACK,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_GROUNDDAY,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_GROUNDNIGHT,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_GROUNDROOF,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_GROUNDPOOL,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_GROUNDNIGHTPOOL,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_PLANTCARD,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_ZOMBIECARD,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_ZOMBIEBLANK,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_ZOMBIEWINDOW,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_ZOMBIEWINDOW2,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_GROUNDICE,
                pvz_ui::almanac_draw::IMAGE_ALMANAC_IMITATER,
                pvz_ui::almanac_draw::IMAGE_SEEDPACKETFLASH,
                pvz_ui::almanac::IMAGE_ALMANAC_CLOSEBUTTON,
                pvz_ui::almanac::IMAGE_ALMANAC_CLOSEBUTTONHIGHLIGHT,
                pvz_ui::almanac::IMAGE_ALMANAC_INDEXBUTTON,
                pvz_ui::almanac::IMAGE_ALMANAC_INDEXBUTTONHIGHLIGHT,
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON,
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_DISABLED,
                pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_GLOW,
                pvz_ui::draw_packet::IMAGE_SEEDS,
                pvz_ui::draw_packet::IMAGE_PACKET_PLANTS,
                // ref: DrawStoneButton -- the zombie button's tiled plate
                pvz_ui::dialog::IMAGE_BUTTON_LEFT,
                pvz_ui::dialog::IMAGE_BUTTON_MIDDLE,
                pvz_ui::dialog::IMAGE_BUTTON_RIGHT,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_LEFT,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_MIDDLE,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_RIGHT,
            ]);
        }
        // ref: 1010-1020 -- the Imitater box is a modal *over* the chooser, so
        // the pick screen's art has to be decoded as well
        Scene::Overlay(OverlayKind::Imitater) => {
            ids.extend(scene_images(Scene::SeedChoosing));
            ids.extend(pvz_ui::dialog::scene_images());
        }
        // ref: the lost-game cut scene keeps the board backdrop and draws the
        // open house door over it (Board::DrawBackdrop 5903-5906 +
        // DrawHouseDoorBottom/Top 6606-6634). The door art depends on the
        // stage's background, so build_frame resolves it per scene.
        Scene::ZombiesWon => {
            ids.extend([
                "IMAGE_BACKGROUND1",
                "IMAGE_BACKGROUND2",
                "IMAGE_BACKGROUND3",
                "IMAGE_BACKGROUND4",
                "IMAGE_BACKGROUND5",
                "IMAGE_BACKGROUND1UNSODDED",
                "IMAGE_SOD1ROW",
                "IMAGE_SOD3ROW",
            ]);
        }
        // ref: the award screen's delay-loaded group (AwardScreen.cpp:88-110).
        // The group depends on *which* note is up (the milestone levels load a
        // story page and its backdrop, the plain levels load the seed-packet
        // card), so the app adds it through `award_screen_images` -- a scene
        // enum alone cannot tell a level-10 note from a level-4 award.
        Scene::Award => {}
        Scene::Overlay(_) => {}
    }
    ids
}

/// The art the award screen draws with, chosen from the note that is up.
///
/// // ref: the `mLoadedResourceNames` table (AwardScreen.cpp:49-135) -- the
/// group is picked by the award type and, for a level award, by the profile
/// level: a milestone (10/20/30/40/50) loads a story page and its backdrop, an
/// ordinary level loads the seed-packet card and the plant portrait.
fn award_screen_images(session: &AppSession) -> Vec<&'static str> {
    let (award, level, paper) = match session.award.as_ref() {
        Some(screen) => (screen.award_type, screen.level, screen.is_paper()),
        // no screen state yet (a snapshot taken before the door opened)
        None => (
            pvz_core::enums::AwardType::AwardForlevel,
            session.player.as_ref().map(|p| p.level).unwrap_or(1),
            false,
        ),
    };
    let mut ids = pvz_ui::award::scene_images(award, level, paper);
    // ref: SeedPacket.cpp:315-318 -- the award's packet is drawn at 2x, and a
    // scaled packet paints `IMAGE_SEEDPACKET_LARGER` instead of `IMAGE_SEEDS`
    ids.push(pvz_ui::draw_packet::IMAGE_SEEDPACKET_LARGER);
    // ref: AwardScreen.cpp:52-53 -- the earned reel loads the challenge-screen
    // batch (its backdrop and the icon sheet)
    if session
        .award
        .as_ref()
        .map(|screen| screen.showing_achievements)
        .unwrap_or(false)
    {
        ids.push(pvz_ui::achievements::IMAGE_CHALLENGE_BACKGROUND);
        ids.push(pvz_ui::achievements::IMAGE_ACHEESEMENTS_ICONS);
    }
    ids
}

/// Register the plant reanimation the award's seed packet draws its portrait
/// from, before the sprite table is copied.
///
/// // ref: AwardScreen.cpp:274-288 -> `DrawSeedPacket` -> `Plant::DrawSeedType`
/// (Plant.cpp:4099-4180). `GetAwardSeedForLevel(level - 1)` decides the seed;
/// the packet paints the plant's reanimation at twice its size.
fn preload_award_seed_portrait(session: &AppSession, store: &mut AssetStore) {
    let Some(seed) = award_seed(session) else {
        return;
    };
    if pvz_ui::draw_packet::packet_plants_cel(seed).is_some()
        || !pvz_ui::draw_packet::draws_portrait(seed)
    {
        return;
    }
    let reanim_type = pvz_core::reanim_defs::plant_reanim(seed);
    if let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) {
        let _ = store.reanim_mut(path);
    }
}

/// The seed a level award hands out, when the note has one.
///
/// // ref: AwardScreen.cpp:410-413 -- every level except the five story-note
/// milestones and the finished-adventure trophy shows the new plant.
fn award_seed(session: &AppSession) -> Option<pvz_core::enums::SeedType> {
    use pvz_core::enums::AwardType;
    let screen = session.award.as_ref()?;
    if screen.award_type != AwardType::AwardForlevel {
        return None;
    }
    match screen.level {
        5 | 10 | 15 | 20 | 25 | 30 | 35 | 40 | 45 | 50 => None,
        1 if session.has_finished_adventure() => None,
        level => {
            let seed = pvz_ui::award::award_seed_for(level);
            pvz_core::enums::SeedType::try_from(seed).ok()
        }
    }
}

/// The art a board scene draws with.
///
/// // ref: `Board::DrawBackdrop` (Board.cpp:5850-5924) + `SeedBank::Draw`
/// (SeedPacket.cpp:929-993) -- the backdrops, the sod strips, and the seed
/// bank with its conveyor/sun-bank flavours. Split out because the in-level
/// options dialog is a modal *over* the board and keeps painting it.
fn board_scene_images() -> Vec<&'static str> {
    vec![
        "IMAGE_BACKGROUND1",
        "IMAGE_BACKGROUND2",
        "IMAGE_BACKGROUND3",
        "IMAGE_BACKGROUND4",
        "IMAGE_BACKGROUND5",
        "IMAGE_BACKGROUND1UNSODDED",
        "IMAGE_SOD1ROW",
        "IMAGE_SOD3ROW",
        pvz_ui::seed_bank_draw::IMAGE_SEEDBANK,
        pvz_ui::seed_bank_draw::IMAGE_SUNBANK,
        pvz_ui::seed_bank_draw::IMAGE_CONVEYORBELT,
        pvz_ui::seed_bank_draw::IMAGE_CONVEYORBELT_BACKDROP,
        // ref: Board::DrawUICoinBank (7197-7222) -- the balance plaque
        pvz_ui::board_hud::IMAGE_COINBANK,
        pvz_ui::draw_packet::IMAGE_SEEDS,
        pvz_ui::draw_packet::IMAGE_PACKET_PLANTS,
        // ref: Board::DrawShovel (6855-6881) -- the shovel plate and the shovel
        pvz_ui::board_hud::IMAGE_SHOVELBANK,
        pvz_ui::board_hud::IMAGE_SHOVEL,
        // ref: Board::DrawIce (5821-5848) -- the zamboni's ice trail is a
        // plain IMAGE_* sprite tiled from the ice front. The store loads
        // images lazily and size_of() reports nothing until a sprite is
        // decoded, so these two must be preloaded or the trail never appears.
        "IMAGE_ICE",
        "IMAGE_ICE_CAP",
        // ref: Challenge::DrawBackdrop (2153-2156) -- the wall-nut bowling line
        pvz_ui::board_hud::IMAGE_WALLNUT_BOWLINGSTRIPE,
        // ref: Coin::Draw (Coin.cpp:799-1004) -- the money drops and the level
        // awards are static image cels, not reanimations. A reward that never
        // registered its art would come up invisible, and an invisible reward
        // is one the player cannot click -- which is what kept a won level from
        // ever reaching its award note.
        "IMAGE_REANIM_COIN_SILVER_DOLLAR",
        "IMAGE_REANIM_COIN_GOLD_DOLLAR",
        "IMAGE_TROPHY_HI_RES",
        "IMAGE_SUNFLOWER_TROPHY",
        "IMAGE_SHOVEL_HI_RES",
        "IMAGE_CARKEYS",
        // ref: Coin.cpp:954-959 -- the 2-4 (level 14) reward drops the
        // Suburban Almanac. Without this tile decoded the coin's sprite has a
        // zero-sized cel and the book the player must click never appears.
        "IMAGE_ALMANAC",
        "IMAGE_TACO",
        "IMAGE_SCARY_POT",
        "IMAGE_WATERINGCAN",
        "IMAGE_ZOMBIE_NOTE_SMALL",
        "IMAGE_MONEYBAG_HI_RES",
        "IMAGE_CHOCOLATE",
        "IMAGE_PRESENT",
        // ref: the zen-garden backdrops, the glass overlay, the toolbar art
        // and the need bubble (Board::DrawBackdrop 5861-5863, DrawZenButtons
        // 6715-6852, ZenGarden::DrawPlantOverlay 2289-2325)
        "IMAGE_BACKGROUND_MUSHROOMGARDEN",
        "IMAGE_BACKGROUND_GREENHOUSE",
        "IMAGE_AQUARIUM1",
        "IMAGE_BACKGROUND_GREENHOUSE_OVERLAY",
        "IMAGE_ZENSHOPBUTTON",
        "IMAGE_ZENSHOPBUTTON_HIGHLIGHT",
        "IMAGE_ZEN_NEXTGARDEN",
        "IMAGE_WATERINGCAN",
        "IMAGE_WATERINGCANGOLD",
        "IMAGE_FERTILIZER",
        "IMAGE_BUG_SPRAY",
        "IMAGE_PHONOGRAPH",
        "IMAGE_CHOCOLATE",
        "IMAGE_ZEN_GARDENGLOVE",
        "IMAGE_ZEN_MONEYSIGN",
        "IMAGE_ZEN_WHEELBARROW",
        "IMAGE_PLANTSPEECHBUBBLE",
        "IMAGE_ZEN_NEED_ICONS",
        "IMAGE_WATERDROP",
        // ref: CutScene::DrawIntro (2292-2303) -- the logo and its presents
        // line are the only screen-space art the opening cinematic adds
        pvz_ui::title::IMAGE_PVZ_LOGO,
    ]
}

/// The images the selector draws with.
///
/// Split out because the options dialog is a modal *over* the selector: the
/// C++ adds it with `AddDialog` and the widget manager keeps painting the
/// selector underneath (LawnApp.cpp:610-618). The port draws that backdrop by
/// hand, so it needs the same ids.
/// // ref: GameSelector.cpp:563-577 / DrawOverlay 651-659
fn selector_scene_images() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = vec![
        // the static buttons and the level numbers overlay
        "IMAGE_SELECTORSCREEN_OPTIONS1",
        "IMAGE_SELECTORSCREEN_HELP1",
        "IMAGE_SELECTORSCREEN_QUIT1",
        "IMAGE_SELECTORSCREEN_LEVELNUMBERS",
        "IMAGE_SELECTORSCREEN_STORE",
        "IMAGE_SELECTORSCREEN_ALMANAC",
        "IMAGE_SELECTORSCREEN_ZENGARDEN",
        "IMAGE_SELECTORSCREEN_ACHIEVEMENTS_PEDESTAL",
    ];
    // ref: GameSelector.cpp:65-69 -- the constructor loads the
    // "DelayLoad_Selector" resource group before anything is drawn, which is what
    // gives the pressed wood-sign art a cel size. The backdrop reanimation only
    // names the plain art, so without these two the hover swap replaces the sign
    // with a zero-sized (invisible) quad.
    for sign in pvz_ui::selector::WoodSign::ALL {
        ids.push(sign.press_image());
    }
    ids
}

/// Build the draw list for one frame.
///
/// Textures the scene names are decoded on the spot (the store caches them), so
/// the first frame after a scene change may miss images and the next one is
/// complete -- the same lazy behaviour the C++ has.
pub fn build_frame(session: &mut AppSession, store: &mut AssetStore, canvas: Canvas) -> RenderList {
    // 1. decode whatever this scene draws. This has to happen before the sprite
    //    table is copied: a decoded image is what gives its sprite its pixel
    //    size, and a zero-sized sprite would emit a degenerate quad.
    let mut scene_ids = scene_images(session.scene);
    // the chooser's menu plate opens the options box *over* the pick screen, so
    // that screen's art has to be decoded as well or the box paints on nothing
    let chooser_behind_options =
        session.scene == Scene::Overlay(OverlayKind::Options) && session.options_from_chooser;
    if chooser_behind_options {
        scene_ids.extend(scene_images(Scene::SeedChoosing));
    }
    if session.scene == Scene::Award {
        scene_ids.extend(award_screen_images(session));
        // the note prints its title, the award name and the description
        // through three fonts, and its two plates through two more. A font
        // whose glyph atlas was never decoded emits no quads at all, so the
        // whole note used to come up blank.
        // ref: AwardScreen.cpp:268-272 + 146 / 174 / 184 / 205
        for font in [
            pvz_ui::award::FONT_DWARVENTODCRAFT24,
            pvz_ui::award::FONT_DWARVENTODCRAFT18YELLOW,
            pvz_ui::award::FONT_BRIANNETOD16,
            pvz_ui::award::FONT_DWARVENTODCRAFT15,
            pvz_ui::award::FONT_BRIANNETOD12,
            pvz_ui::award::FONT_HOUSEOFTERROR20,
        ] {
            store.ensure_font_decoded(font);
        }
        // ref: AwardScreen.cpp:285-287 -- the award's big seed packet paints the
        // plant's own reanimation, so it has to be loaded before the sprite
        // table is copied (a first load is what registers its art)
        preload_award_seed_portrait(session, store);
    }
    for id in scene_ids {
        store.ensure_resolved(id);
    }
    let background = session
        .board
        .as_ref()
        .map(|board| board.base.background)
        .unwrap_or(BackgroundType::Background1Day);
    if let Some(id) = background_image(background) {
        store.ensure_resolved(id);
    }
    if session.scene == Scene::ZombiesWon {
        // ref: Board::DrawHouseDoorBottom/Top 6606-6634 -- the open-door art
        // the lost cut scene paints over the backdrop and above the zombies
        for (id, _, _) in [
            house_door_bottom_image(background),
            house_door_top_image(background),
        ]
        .into_iter()
        .flatten()
        {
            store.ensure_resolved(id);
        }
    }

    // the almanac's text fonts decode with the scene
    if matches!(session.scene, Scene::Overlay(OverlayKind::Almanac { .. })) {
        for font in [
            pvz_ui::almanac_draw::FONT_HOUSEOFTERROR28,
            pvz_ui::almanac_draw::FONT_HOUSEOFTERROR20,
            pvz_ui::almanac_draw::FONT_DWARVENTODCRAFT24,
            pvz_ui::almanac_draw::FONT_DWARVENTODCRAFT18YELLOW,
            pvz_ui::almanac_draw::FONT_DWARVENTODCRAFT18GREENINSET,
            pvz_ui::almanac_draw::FONT_BRIANNETOD12,
            // ref: DrawStoneButton (GameButton.cpp:70-71) -- the zombie plate
            pvz_ui::dialog::FONT_BUTTON,
            pvz_ui::dialog::FONT_BUTTON_HILITE,
        ] {
            store.ensure_font_decoded(font);
        }
    }
    // the screens that draw text need their glyph atlas decoded too
    if session.board.is_some() && session.game_mode == pvz_core::enums::GameMode::GamemodeIntro {
        // ref: CutScene::DrawIntro (2274-2290) -- the presents line
        store.ensure_font_decoded(INTRO_PRESENTS_FONT);
    }
    if session.scene == Scene::Playing {
        // ref: Board::Draw (7433) -- the seed-bank tooltip paints with the
        // tooltip fonts, so their atlases have to be decoded before the sprite
        // table below is snapshotted
        store.ensure_font_decoded(pvz_ui::tooltip::FONT_TITLE);
        store.ensure_font_decoded(pvz_ui::tooltip::FONT_BODY);
    }
    if matches!(session.scene, Scene::SeedChoosing)
        || matches!(session.scene, Scene::Overlay(OverlayKind::Imitater))
        || chooser_behind_options
    {
        for font in [
            pvz_ui::seed_chooser_draw::FONT_DWARVENTODCRAFT18YELLOW,
            pvz_ui::seed_chooser::FONT_BRIANNETOD12,
            pvz_ui::seed_bank_draw::FONT_CONTINUUMBOLD14,
            // ref: DrawStoneButton (GameButton.cpp:70-71) -- the menu plate's
            // label and its hover variant
            pvz_ui::dialog::FONT_BUTTON,
            pvz_ui::dialog::FONT_BUTTON_HILITE,
            // ref: ToolTipWidget.cpp -- the seed tooltip's two fonts
            pvz_ui::tooltip::FONT_TITLE,
            pvz_ui::tooltip::FONT_BODY,
            // ref: LawnDialog.cpp:51-52 -- the box's header and body fonts
            pvz_ui::dialog::FONT_HEADER,
            pvz_ui::dialog::FONT_LINES,
            // ref: DrawStoneButton -- the hidden OK/CANCEL pair still measures
            pvz_ui::dialog::FONT_BUTTON,
        ] {
            store.ensure_font_decoded(font);
        }
        store.ensure_resolved("IMAGE_SEEDBANK");
        store.ensure_resolved(pvz_ui::draw_packet::IMAGE_SEEDS);
        store.ensure_resolved(pvz_ui::draw_packet::IMAGE_PACKET_PLANTS);
    }
    if matches!(session.scene, Scene::Title) {
        store.ensure_font_decoded(pvz_ui::title::FONT_START_BUTTON);
        // ref: TitleScreen.cpp:196 -- the C++ reads IMAGE_*->mWidth/mHeight
        // straight off the loaded images; the port hands the decoded sizes to
        // the screen once the loader bar art is in
        let size_of = |id: &str| {
            store
                .size_of(id)
                .map(|(w, h)| (w as i32, h as i32))
                .unwrap_or((0, 0))
        };
        session.title.set_image_sizes(
            size_of(pvz_ui::title::IMAGE_POPCAP_LOGO),
            size_of(pvz_ui::title::IMAGE_PARTNER_LOGO),
            size_of(pvz_ui::title::IMAGE_PVZ_LOGO),
            size_of(pvz_ui::title::IMAGE_LOADBAR_DIRT),
            size_of(pvz_ui::title::IMAGE_LOADBAR_GRASS),
            size_of(pvz_ui::title::IMAGE_REANIM_SODROLLCAP),
        );
    }

    // a scene that draws a reanimation must load it (and so register its image
    // ids) before the sprite table is copied below. The options dialog is a
    // modal *over* the selector, so it needs the backdrop loaded too.
    let options_over_selector =
        session.scene == Scene::Overlay(OverlayKind::Options) && session.board.is_none();
    if session.scene == Scene::Selector || options_over_selector {
        // ref: GameSelector.cpp:588 -- the welcome name is drawn with
        // FONT_BRIANNETOD16. The port resolves glyphs to a sprite through the
        // font's own image, so the atlas has to be decoded before the sprite
        // table is copied below or every glyph quad resolves to nothing and the
        // name silently disappears.
        store.ensure_font_decoded(pvz_ui::title::FONT_START_BUTTON);
        // ref: GameSelector.cpp:295 -- the backdrop plays its open animation once
        // and holds the last frame, so the doors are in place. A first load
        // starts `anim_open`; an already-loaded backdrop keeps playing.
        let mut just_loaded = false;
        if store.reanim_get_mut(SELECTOR_REANIM).is_none() {
            store.reanim_mut_with(
                SELECTOR_REANIM,
                pvz_ui::selector::SELECTOR_OPEN_ANIM,
                pvz_reanim::ReanimLoopType::PlayOnceAndHold,
                30.0,
            );
            just_loaded = true;
        }
        // ref: GameSelector.cpp:301-303 -- the C++ calls
        // `GetFramesForLayer("anim_sign", ...)` and then sets
        // `mFrameBasePose = aFrameStart + aFrameCount - 1`: the signs' base pose
        // is the *last* frame of `anim_sign`, i.e. the pose the columns hold once
        // they have slid into place. `GetAttachmentOverlayMatrix` measures a track
        // against that base pose (Reanimator.cpp:1029-1033), so leaving it at the
        // default -1 (the track's own first frame) makes `woodsign1`'s overlay
        // carry the entire slide -- roughly 173 px straight down -- and the
        // welcome name lands under the zombatar sign instead of inside the
        // "if this is not you" board.
        if let Some(reanim) = store.reanim_get_mut(SELECTOR_REANIM) {
            let (start, count) = reanim.frames_for_layer(pvz_ui::selector::SELECTOR_SIGN_ANIM);
            reanim.frame_base_pose = start + count - 1;
        }
        // ref: 296-298 -- the backdrop splits into two render groups: the big
        // "SelectorScreen_BG" sheet (sky, hills, lawn) goes to group 1 and is
        // painted *before* the clouds, everything else (the wooden signs, the
        // gravestone, the buttons) stays in the normal group on top. The leaf
        // and the flowers have their own instances, so their tracks are hidden
        // in the backdrop. Without this split every track lands in group 0 and
        // the clouds paint over the gravestone.
        if let Some(reanim) = store.reanim_get_mut(SELECTOR_REANIM) {
            reanim.assign_render_group_to_prefix("flower", pvz_reanim::RENDER_GROUP_HIDDEN);
            reanim.assign_render_group_to_prefix("leaf", pvz_reanim::RENDER_GROUP_HIDDEN);
            reanim.assign_render_group_to_track(
                "SelectorScreen_BG",
                pvz_ui::selector::SELECTOR_BG_GROUP,
            );
        }
        // ref: 806-816 -- once `anim_open` has landed the C++ hides the
        // backdrop's own door tracks and lets the buttons paint themselves. The
        // port draws the buttons from the same tracks, so leaving the tracks
        // visible would paint every door twice (and the locked grey tint would
        // sit on top of an untinted copy).
        //
        // `selector_landed` is the port's `mSelectorState != SELECTOR_OPEN`:
        // the C++ flips it once and never back, so it cannot be re-derived from
        // `loop_count` -- playing `anim_sign` resets that counter to 0.
        let landed = session.selector_landed;
        if landed {
            if let Some(reanim) = store.reanim_get_mut(SELECTOR_REANIM) {
                for track in pvz_ui::selector::MODE_DOOR_TRACKS {
                    reanim.assign_render_group_to_track(track, pvz_reanim::RENDER_GROUP_HIDDEN);
                }
            }
        }
        // ref: SyncButtons 451-466 -- only the door that matches the profile is
        // in play: a fresh profile shows "start adventure", a levelled one
        // shows "adventure". The other prefix stays hidden either way (the
        // landed branch above hides both; this re-hides the unused one only).
        if let Some(reanim) = store.reanim_get_mut(SELECTOR_REANIM) {
            let unused = if session.selector.show_start_button {
                "SelectorScreen_Adventure_"
            } else {
                "SelectorScreen_StartAdventure_"
            };
            reanim.assign_render_group_to_prefix(unused, pvz_reanim::RENDER_GROUP_HIDDEN);
        }
        // ref: 846 -- once the doors have landed the signs slide in with
        // `anim_sign`; without it woodsign1/2/3 never become visible
        // ref: 805-848 -- once `anim_open` has played through, the C++ hides the
        // backdrop's door tracks, clears every `mBtnNoDraw` and leaves
        // SELECTOR_OPEN. With a profile it then plays `anim_sign` and goes
        // SELECTOR_IDLE; with nobody playing it parks in SELECTOR_NEW_USER and
        // opens the create box instead, so the signs never slide in.
        if !just_loaded {
            let play_signs = store
                .reanim_get_mut(SELECTOR_REANIM)
                .map(|reanim| {
                    reanim.current_layer() == Some(pvz_ui::selector::SELECTOR_OPEN_ANIM)
                        && reanim.loop_count > 0
                })
                .unwrap_or(false);
            if play_signs {
                if !session.selector_new_user {
                    store.reanim_mut_with(
                        SELECTOR_REANIM,
                        pvz_ui::selector::SELECTOR_SIGN_ANIM,
                        pvz_reanim::ReanimLoopType::PlayOnceAndHold,
                        30.0,
                    );
                }
                // ref: 806-848 -- the same branch moves mSelectorState off
                // SELECTOR_OPEN, which is the flag the button draw hangs on
                session.selector_landed = true;
            }
        }
    }

    // the board's entities load their reanimations before the sprite table is
    // copied: loading a definition registers the image ids it draws with, and
    // an id registered after the copy would index past the list's sprite table
    if session.board.is_some() {
        preload_board_entities(session, store);
        // ref: Coin::Draw 878-885 -> DrawSeedPacket -- the level's reward packet
        // paints the plant portrait once it lands, so that reanimation has to be
        // registered before the sprite table is copied too
        preload_level_award_seed(session, store);
    }
    // the intro's screen-space reanimations (and the title bar's sprouts)
    // register their art the same way
    preload_cutscene_reanims(session, store);
    // Dave's reanimation is the one the draw path used to load too late
    preload_crazy_dave(session, store);
    // the seed packets' plant portraits are reanimations too: loading one
    // registers its art, so it has to happen before the copy below or the
    // packet draws an empty card
    preload_seed_portraits(session, store);
    // the chooser's cards paint the same portraits, and its grid can show
    // every plant the player owns, not just the banked ones
    preload_chooser_portraits(session, store);

    // the overlay screens register their art the same way: every id the draw
    // path names has to exist before the sprite table is copied
    preload_overlay(session, store);

    // the live particle systems' images: a particle draws a plain sprite id, so
    // the id has to be decoded before the sprite table is copied or the quad
    // resolves to nothing
    for snapshot in session.particles.snapshots() {
        for command in &snapshot.commands {
            if !command.image.is_empty() {
                store.ensure_resolved(command.image);
            }
        }
    }
    // the damage art (the cracked cone/bucket/helmet, the wall-nut cracks).
    // The render list's sprite table below is a *snapshot*, and a sprite that
    // is only registered during the draw has a zero size there -- an override
    // onto it would collapse to a one-pixel quad instead of denting the armour.
    preload_damage_art(store);

    // ref: Board::DrawBackdrop (5907-5910) + PoolEffect.cpp -- the pool water
    // mesh and its per-frame caustic texture. The caustic sprite is generated
    // here, before the sprite table snapshot, so the list can reference it.
    if let Some(board) = session.board.as_ref() {
        if board.stage.has_pool() {
            for id in [
                pvz_ui::pool_effect::IMAGE_POOL,
                pvz_ui::pool_effect::IMAGE_POOL_BASE,
                pvz_ui::pool_effect::IMAGE_POOL_BASE_NIGHT,
                pvz_ui::pool_effect::IMAGE_POOL_SHADING,
                pvz_ui::pool_effect::IMAGE_POOL_SHADING_NIGHT,
                pvz_ui::pool_effect::IMAGE_POOL_CAUSTIC_EFFECT,
            ] {
                store.ensure_resolved(id);
            }
            // ref: PoolEffectInitialize (55-66) -- pull the 256x256 grayscale
            // table out of the decoded source texture once
            if !session.pool_effect.caustic_source_ready() {
                if let Some(source) =
                    store.sprite_of(pvz_ui::pool_effect::IMAGE_POOL_CAUSTIC_EFFECT)
                {
                    if let Some(texture) = store.texture(source) {
                        let (width, height) = (texture.width, texture.height);
                        let rgba = texture.rgba.clone();
                        session
                            .pool_effect
                            .set_caustic_source(&rgba, width, height);
                    }
                }
            }
            // ref: PoolEffectDraw (274) -- UpdateWaterEffect runs on every draw
            session.pool_effect.update_water_effect();
            store.set_dynamic_texture(
                pvz_ui::pool_effect::IMAGE_POOL_CAUSTIC_DYNAMIC,
                pvz_ui::pool_effect::CAUSTIC_WIDTH as u32,
                pvz_ui::pool_effect::CAUSTIC_HEIGHT as u32,
                &session.pool_effect.caustic_rgba,
            );
        }
    }

    // 2. mirror the store's sprite table into the list, so an id resolves to the
    //    same index the texture cache uses
    let mut list = RenderList::new();
    for sprite in store.sprites() {
        list.add_sprite(sprite.clone());
    }
    // the GPU pass must target the 4:3 viewport the canvas projects into, so
    // sprites never paint into the letterbox border
    list.viewport = Some([
        canvas.viewport_x,
        canvas.viewport_y,
        canvas.viewport_width,
        canvas.viewport_height,
    ]);

    // 3. draw the scene
    match session.scene {
        Scene::Title => {
            // ref: TitleScreen::Draw (85-210) then the effect system (206-209)
            // then the child button widget's own Draw -- the sprouts sit over
            // the bar and under the label, so the three paint in that order.
            // ref: TitleScreen.cpp:299 / 351 -- the label is stored as its
            // `[KEY]` marker and reaches the screen translated, so `[LOADING]`
            // reads "读取中…" and `[CLICK_TO_START]` "点击开始！" with the shipped
            // table. `draw_label_localized` takes the lookup; the app owns the
            // `StringTable` (the scene machine is headless).
            // the label text is resolved before the mutable borrow of the store
            // the reanimation pass needs
            let label = store.strings().translate(&session.title.button_label);
            let sprite_of = |id: &str| store.sprite_of(id);
            let sizes = |id: &str| store.size_of(id);
            let fonts = |id: &str| store.font(id);
            {
                let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
                session.title.draw_with(&mut rc, (0, 0), false);
            }
            draw_title_reanims(session, store, &mut list, canvas);
            let sprite_of = |id: &str| store.sprite_of(id);
            let sizes = |id: &str| store.size_of(id);
            let fonts = |id: &str| store.font(id);
            let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
            session.title.draw_label_text(&mut rc, (0, 0), &label);
        }
        Scene::Selector => draw_selector(session, store, &mut list, canvas),
        Scene::LevelIntro | Scene::Playing => {
            // ref: `CutScene::UpdateIntro` (1422-1427) -- the cinematic runs its
            // own board (the pool lawn with the garden and the horde) with no
            // HUD at all
            if session.game_mode == pvz_core::enums::GameMode::GamemodeIntro {
                draw_board(session, store, &mut list, canvas, background);
                draw_intro_over(session, store, &mut list, canvas);
            } else {
                draw_board(session, store, &mut list, canvas, background);
                if session.scene == Scene::Playing {
                    draw_board_hud(session, store, &mut list, canvas);
                    // ref: Board.cpp:5220 -- the FINAL WAVE banner sits at
                    // RENDER_LAYER_ABOVE_UI, over the HUD and under the cursor
                    // widgets
                    if let Some(entry) = session.final_wave_reanim.as_ref() {
                        draw_reanim_entries(
                            std::slice::from_ref(entry),
                            store,
                            &mut list,
                            canvas,
                        );
                    }
                }
                // ref: Board::Draw (7427-7431) -- the cursor object is the last
                // thing the board paints, over its planting preview
                draw_cursor_preview(session, store, &mut list, canvas);
                draw_cursor(session, store, &mut list, canvas);
                // ref: Board::Draw (7433) -- mToolTip->Draw comes after the
                // cursor, so the box is never hidden by the seed in hand
                draw_board_tooltip(session, store, &mut list, canvas);
            }
        }
        Scene::SeedChoosing => {
            // ref: SeedChooserScreen::Draw -- the chooser band covers the top of
            // the board backdrop; the C++ draws the board behind it
            draw_board(session, store, &mut list, canvas, background);
            if let Some(chooser) = session.chooser.as_ref() {
                let draws = chooser.collect_draws(session);
                let has_imitater =
                    ChooserContext::has_seed_type(session, pvz_core::enums::SeedType::SeedImitater);
                draw_chooser_over(store, &mut list, canvas, chooser, &draws, has_imitater);
            }
        }
        // ref: 1010-1020 -- the copy-a-seed box sits over the pick screen (the
        // C++ adds it as a dialog widget, so the chooser keeps painting)
        Scene::Overlay(OverlayKind::Imitater) => {
            draw_board(session, store, &mut list, canvas, background);
            if let Some(chooser) = session.chooser.as_ref() {
                let draws = chooser.collect_draws(session);
                let has_imitater =
                    ChooserContext::has_seed_type(session, pvz_core::enums::SeedType::SeedImitater);
                draw_chooser_over(store, &mut list, canvas, chooser, &draws, has_imitater);
            }
            if let Some(dialog) = session.imitater_dialog.as_ref() {
                draw_imitater_over(store, &mut list, canvas, session, dialog);
            }
        }
        Scene::Overlay(OverlayKind::Almanac { .. }) => {
            // ref: AlmanacDialog::Draw -- the almanac paints fullscreen
            if let Some(dialog) = session.almanac.as_ref() {
                draw_almanac_over(store, &mut list, canvas, dialog, session);
            }
        }
        Scene::Overlay(OverlayKind::Store) => {
            // ref: StoreScreen::Draw -- the fullscreen store
            if session.store.is_some() {
                draw_store_over(session, store, &mut list, canvas);
            }
        }
        Scene::Overlay(OverlayKind::Options) => {
            // ref: LawnApp::DoNewOptions (610-618) -- the dialog is *added* to
            // the widget manager instead of replacing the screen, so whatever
            // opened it keeps painting underneath: the selector for the options
            // door, the board for the in-game menu. Only the dialog is modal.
            // Drawing the panel straight onto the letterbox colour left a
            // flat rectangle where the selector should be.
            let from_selector = session.board.is_none();
            if from_selector {
                draw_selector(session, store, &mut list, canvas);
            } else {
                draw_board(session, store, &mut list, canvas, background);
                // ref: SeedChooserScreen.cpp:750-756 -- the chooser's menu plate
                // opens the box over the pick screen, which keeps painting
                if session.options_from_chooser {
                    if let Some(chooser) = session.chooser.as_ref() {
                        let draws = chooser.collect_draws(session);
                        let has_imitater = ChooserContext::has_seed_type(
                            session,
                            pvz_core::enums::SeedType::SeedImitater,
                        );
                        draw_chooser_over(store, &mut list, canvas, chooser, &draws, has_imitater);
                    }
                }
            }
            // ref: NewOptionsDialog::Draw -- the dialog itself; the selector
            // opens the tall variant (DoNewOptions(true))
            let sprite_of = |id: &str| store.sprite_of(id);
            let sizes = |id: &str| store.size_of(id);
            let fonts = |id: &str| store.font(id);
            let translate = |key: &str| store.strings().translate(key);
            let mut rc =
                pvz_render::RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
            // the draw and the hit test must agree on which buttons exist, so
            // both go through the session's one layout rule
            // ref: NewOptionsDialog.cpp:80-111 + 167-170
            let layout = session.options_layout();
            // ref: 70-75 -- the sliders show `GetMusicVolume()` and
            // `GetSfxVolume() / 0.65`, both already 0..1; dividing them again
            // pinned both knobs to the left of the slot
            pvz_ui::options_draw::draw_options(
                &mut rc,
                &layout,
                session.settings.music_volume.clamp(0.0, 1.0),
                (session.settings.sfx_volume / 0.65).clamp(0.0, 1.0),
                // the port runs on wgpu, so 3D acceleration is always on
                true,
                session.settings.is_windowed,
                &translate,
            );
        }
        Scene::Overlay(OverlayKind::ZenGarden) => {
            // ref: Board::DrawBackdrop + DrawZenButtons -- the zen garden runs
            // as a board scene; the port paints the backdrop + toolbar
            draw_zen_garden(store, &mut list, canvas);
        }
        Scene::Overlay(OverlayKind::Help) => {
            // ref: AwardScreen AWARD_HELP_ZOMBIENOTE -- the note over the day lawn
            draw_award_over(session, store, &mut list, canvas);
        }
        Scene::Overlay(OverlayKind::Achievements) => {
            draw_achievements_over(session, store, &mut list, canvas);
        }
        Scene::Overlay(OverlayKind::Zombatar) => {
            draw_zombatar_over(session, store, &mut list, canvas);
        }
        Scene::Overlay(OverlayKind::Challenge) => {
            draw_challenge_over(session, store, &mut list, canvas);
        }
        // ref: SCENE_ZOMBIES_WON -- the board keeps painting while the brain
        // graphic plays over it (Board::Draw 6262-6274)
        Scene::ZombiesWon => {
            draw_board(session, store, &mut list, canvas, background);
            // ref: CutScene::UpdateZombiesWon 1478-1502 -- the brain graphic is
            // the app's own screen-fade reanimation, added at (-BOARD_OFFSET, 0)
            // and painted over the whole board (including the seed bank).
            //
            // Board::DrawGameObjects draws the app reanimations inside the
            // board widget's translated frame (mX = the pan offset): the
            // reanimation added at -BOARD_OFFSET only lands on the screen centre
            // once the pan has reached BOARD_OFFSET, so the board offset has to
            // be added here too. Dropping it left the graphic 220 px to the left.
            if let Some(entry) = session.zombies_won_reanim.as_ref() {
                let board_x = session
                    .board
                    .as_ref()
                    .map(|board| board.offset_x)
                    .unwrap_or(0) as f32;
                let placed = CutsceneReanim {
                    x: entry.x + board_x,
                    ..entry.clone()
                };
                draw_reanim_entries(std::slice::from_ref(&placed), store, &mut list, canvas);
            }
        }
        // ref: AwardScreen::Draw (290-423)
        Scene::Award => draw_award_over(session, store, &mut list, canvas),
    }
    // The dialog stack paints bottom-up, in the order the boxes were added.
    //
    // // ref: `LawnApp::DoUserDialog` (726-734) adds DIALOG_USERDIALOG, then
    // `DoCreateUserDialog`/`DoRenameUserDialog` (760-767 / 925-933) add the name
    // box *on top* of it, and a warning or the delete confirm
    // (`DoConfirmDeleteUserDialog` 869-880) goes on top of both. The C++ widget
    // list is back-to-front, so the last one added is the last one drawn.
    //
    // The port used to paint `dialog` first, which put every confirm and
    // warning box *under* the picker and the name box: the "Are You Sure?"
    // confirm for Delete, and the "Enter Your Name" warning, were both
    // completely hidden behind the window that raised them.
    if let Some(dialog) = session.user_dialog.as_ref() {
        draw_user_dialog(store, &mut list, canvas, dialog);
    }
    if let Some(dialog) = session.new_user_dialog.as_ref() {
        draw_new_user_dialog(store, &mut list, canvas, dialog);
    }
    // ref: LawnApp::DoContinueDialog (654-660) -- the saved-game box sits over
    // the lawn the save restored; a restart confirm added later paints on top
    if let Some(dialog) = session.continue_dialog.as_ref() {
        draw_continue_dialog(store, &mut list, canvas, dialog);
    }
    if let Some(modal) = session.dialog.as_ref() {
        draw_modal_dialog(store, &mut list, canvas, &modal.dialog);
    }
    list
}

/// The challenge screen through the render canvas bridge.
/// // ref: ChallengeScreen::Draw (566-589)
fn draw_challenge_over(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(screen) = session.challenge.as_ref() else {
        return;
    };
    for id in pvz_ui::challenge_screen::scene_images() {
        store.ensure_resolved(id);
    }
    for font in [
        pvz_ui::challenge_screen::FONT_TITLE,
        pvz_ui::challenge_screen::FONT_TROPHY_COUNT,
        pvz_ui::challenge_screen::FONT_TILE,
        pvz_ui::challenge_screen::FONT_RECORD,
        pvz_ui::challenge_screen::FONT_RECORD_OUTLINE,
    ] {
        store.ensure_font_decoded(font);
    }
    let facts = session.challenge_facts();
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    let lookup = |key: &str| store.strings().translate(key);
    let strings = pvz_ui::challenge_screen::ChallengeStrings { lookup: &lookup };
    pvz_ui::challenge_screen::draw_screen(&mut rc, screen, &facts, &strings);
}

/// The dialog stack in paint order (back to front).
///
/// // ref: the C++ widget list -- `AddWidget` appends, and `Draw` walks it
/// back-to-front, so the last box added is the last one painted. The port keeps
/// the boxes in separate `Option`s instead of one list, so this spells out the
/// order the C++ gets for free.
///
/// Used by the tests to pin the stacking: a confirm or warning box has to land
/// *above* the window that raised it.
pub fn dialog_paint_order(session: &AppSession) -> Vec<&'static str> {
    let mut order = Vec::new();
    if session.user_dialog.is_some() {
        order.push("user");
    }
    if session.new_user_dialog.is_some() {
        order.push("new_user");
    }
    if session.dialog.is_some() {
        order.push("dialog");
    }
    order
}

/// The dialog metrics backed by the decoded bitmap fonts.
/// // ref: `LawnDialog::CalcSize` reads `mHeaderFont`/`mLinesFont`
pub struct CanvasFontMetrics<'a> {
    store: &'a AssetStore,
}

impl<'a> CanvasFontMetrics<'a> {
    /// Borrow the decoded fonts of an asset store.
    pub fn new(store: &'a AssetStore) -> Self {
        Self { store }
    }
}

impl pvz_ui::dialog::DialogFonts for CanvasFontMetrics<'_> {
    fn header_width(&self, text: &str) -> i32 {
        self.store
            .font(pvz_ui::dialog::FONT_HEADER)
            .map(|f| f.string_width(text))
            .unwrap_or_else(|| text.chars().count() as i32 * 12)
    }
    fn header_ascent(&self) -> i32 {
        self.store
            .font(pvz_ui::dialog::FONT_HEADER)
            .and_then(|f| f.layers.first())
            .map(|l| l.ascent)
            .unwrap_or(20)
    }
    fn header_ascent_padding(&self) -> i32 {
        self.store
            .font(pvz_ui::dialog::FONT_HEADER)
            .and_then(|f| f.layers.first())
            .map(|l| l.ascent_padding)
            .unwrap_or(4)
    }
    fn header_height(&self) -> i32 {
        self.store
            .font(pvz_ui::dialog::FONT_HEADER)
            .and_then(|f| f.layers.first())
            .map(|l| l.default_height)
            .unwrap_or(26)
    }
    fn lines_line_spacing(&self) -> i32 {
        self.store
            .font(pvz_ui::dialog::FONT_LINES)
            .and_then(|f| f.layers.first())
            .map(|l| l.default_height)
            .unwrap_or(16)
    }
    fn wrapped_height(&self, text: &str, width: i32) -> i32 {
        let line_height = self.lines_line_spacing();
        let Some(font) = self.store.font(pvz_ui::dialog::FONT_LINES) else {
            let per_line = (width.max(1) / 8).max(1) as usize;
            let lines = text.chars().count().div_ceil(per_line).max(1) as i32;
            return lines * line_height;
        };
        // a greedy word wrap with the real advances
        let mut lines = 0i32;
        for paragraph in text.split('\n') {
            let mut current = String::new();
            for word in paragraph.split(' ') {
                let candidate = if current.is_empty() {
                    word.to_string()
                } else {
                    format!("{current} {word}")
                };
                if font.string_width(&candidate) <= width || current.is_empty() {
                    current = candidate;
                } else {
                    lines += 1;
                    current = word.to_string();
                }
            }
            lines += 1;
        }
        lines.max(1) * line_height
    }
}

/// Bring a modal box's stored text and geometry in line with what the renderer
/// draws: localized strings and the decoded font metrics.
///
/// The draw path always did this on a clone, so the picture was right while
/// the click rects stayed on the rough opening layout. Calling this before
/// hit-testing (and before the hover probe) makes the stored rects the visible
/// ones. // ref: LawnDialog::LawnDialog (47-48) + CalcSize (98-154)
pub fn sync_dialog_layout(dialog: &mut pvz_ui::dialog::LawnDialog, store: &AssetStore) {
    let translate = |text: &str| store.strings().translate(text);
    dialog.localized_relayout(&CanvasFontMetrics::new(store), &translate);
}

/// The modal message box. // ref: LawnDialog::Draw (304-387)
fn draw_modal_dialog(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    dialog: &pvz_ui::dialog::LawnDialog,
) {
    for id in pvz_ui::dialog::scene_images() {
        store.ensure_resolved(id);
    }
    for font in [
        pvz_ui::dialog::FONT_HEADER,
        pvz_ui::dialog::FONT_LINES,
        pvz_ui::dialog::FONT_BUTTON,
    ] {
        store.ensure_font_decoded(font);
    }
    // ref: LawnDialog::LawnDialog 47-48 -- the text is localized before layout
    let translate = |text: &str| store.strings().translate(text);
    let mut localized = dialog.clone();
    localized.translate_with(&translate);
    // ref: LawnDialog::CalcSize -- the C++ measures the real fonts, so the
    // box is laid out again once they are decoded (the store opened it with
    // the rough metrics)
    localized.relayout(&CanvasFontMetrics { store });
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    localized.draw(&mut rc);
}

/// The continue box. // ref: `ContinueDialog` (Lawn/Widget/ContinueDialog.cpp)
fn draw_continue_dialog(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    dialog: &pvz_ui::dialog::ContinueDialog,
) {
    for id in pvz_ui::dialog::scene_images() {
        store.ensure_resolved(id);
    }
    for font in [
        pvz_ui::dialog::FONT_HEADER,
        pvz_ui::dialog::FONT_LINES,
        pvz_ui::dialog::FONT_BUTTON,
    ] {
        store.ensure_font_decoded(font);
    }
    // ref: ContinueDialog.cpp:31-53 + LawnDialog 47-48 -- every label is a
    // `GetString` lookup, measured with the decoded fonts
    let translate = |text: &str| store.strings().translate(text);
    let mut localized = dialog.clone();
    localized.localized_relayout(&CanvasFontMetrics { store }, &translate);
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    localized.draw(&mut rc);
}

fn draw_user_dialog(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    dialog: &pvz_ui::user_dialog::UserDialog,
) {
    for id in pvz_ui::dialog::scene_images() {
        store.ensure_resolved(id);
    }
    for font in [
        pvz_ui::dialog::FONT_HEADER,
        pvz_ui::dialog::FONT_LINES,
        pvz_ui::dialog::FONT_BUTTON,
        pvz_ui::user_dialog::FONT_LIST,
    ] {
        store.ensure_font_decoded(font);
    }
    // ref: UserDialog.cpp:41-51 -- every label is a GetString lookup, and the
    // box is measured with the real fonts once they are decoded
    let translate = |text: &str| store.strings().translate(text);
    let mut localized = dialog.clone();
    localized.localize(&translate);
    localized.layout(&CanvasFontMetrics { store }, (400, 300));
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    localized.draw(&mut rc);
}

fn draw_new_user_dialog(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    dialog: &pvz_ui::user_dialog::NewUserDialog,
) {
    for id in pvz_ui::dialog::scene_images() {
        store.ensure_resolved(id);
    }
    for font in [
        pvz_ui::dialog::FONT_HEADER,
        pvz_ui::dialog::FONT_LINES,
        pvz_ui::dialog::FONT_BUTTON,
        pvz_ui::user_dialog::FONT_LIST,
    ] {
        store.ensure_font_decoded(font);
    }
    // ref: NewUserDialog.cpp:28-36 -- the header and the prompt are lookups
    let translate = |text: &str| store.strings().translate(text);
    let mut localized = dialog.clone();
    localized.localize(&translate);
    localized.layout(&CanvasFontMetrics { store }, (400, 300));
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    localized.draw(&mut rc);
}

/// The selector backdrop reanimation. // ref: GameSelector::Draw (544-595) +
/// DrawOverlay (597-700)
///
/// The C++ draws two render groups: group 1 is the "SelectorScreen_BG" layer
/// (the sky, the hills and the lawn) and is painted first, then the normal group
/// (the wooden signs, the buttons and the shadows) on top. On top of that:
///
/// * the three static buttons (options/help/quit) ride the
///   "SelectorScreen_BG_Right" track with fixed pixel offsets (524, 434) /
///   (576, 458) / (644, 469), plus each button's own offset and the track's
///   fractional slide (563-577);
/// * the adventure level numbers overlay the adventure sign
///   (DrawOverlay 626-661);
/// * the welcome text attaches to "woodsign1" (580-594).
fn draw_selector(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    // the track transforms the static buttons and the welcome text ride on.
    // Collected up front so the reanimation borrow is released before the
    // store is read again. // ref: 558-562 / 585
    let geometry = {
        let Some(reanim) = store.reanim_get_mut(SELECTOR_REANIM) else {
            return;
        };
        SelectorGeometry::read(reanim, session.selector.show_start_button)
    };
    let right = Some(geometry.right);
    let sign_overlay = geometry.sign_overlay;
    // ref: 932-933 -- the wood-sign hover swaps in the pressed art through a
    // track image override, so it has to be set before the draw commands are
    // collected.
    //
    // The override is only applied once the pressed art has a cel size. A
    // freshly registered but not yet decoded image measures 0x0, and building a
    // quad from it yields a degenerate (invisible) one -- the sign would vanish
    // under the cursor instead of showing its pressed pose. The C++ never hits
    // this: its pressed art is loaded up front with the "DelayLoad_Selector"
    // resource group (GameSelector.cpp:65-69). The port keeps the sign's own art
    // until the pressed art is really there.
    let sign_overrides = {
        let mut out = [(pvz_ui::selector::WoodSign::ChangeUser, None); 2];
        for (slot, sign) in pvz_ui::selector::WoodSign::ALL.into_iter().enumerate() {
            let image = session.wood_sign_override(sign).filter(|id| {
                store
                    .size_of(id)
                    .is_some_and(|(width, height)| width > 0 && height > 0)
            });
            out[slot] = (sign, image);
        }
        out
    };
    if let Some(reanim) = store.reanim_get_mut(SELECTOR_REANIM) {
        for (sign, image) in sign_overrides {
            if let Some(index) = reanim.find_track_index(sign.track()) {
                if let Some(instance) = reanim.track_instances.get_mut(index) {
                    instance.image_override = image.map(str::to_string);
                }
            }
        }
    }

    // ref: 551 -- DrawRenderGroup(g, 1) before the normal group
    let (background, foreground) = {
        let Some(reanim) = store.reanim_get_mut(SELECTOR_REANIM) else {
            return;
        };
        (
            reanim.draw_commands(1),
            reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL),
        )
    };
    // the six clouds play their own instances between the two groups
    // // ref: 552-553 -- mCloudReanimID[i]->Draw()
    let cloud_commands: Vec<pvz_reanim::DrawCommand> = {
        let clouds = [
            "anim_cloud1",
            "anim_cloud2",
            "anim_cloud4",
            "anim_cloud5",
            "anim_cloud6",
            "anim_cloud7",
        ];
        for anim in clouds {
            // ref: 305-320 -- PLAY_ONCE_AND_HOLD at 0.5, the instance loops with
            // a random rest; the port keeps them looping continuously
            store.reanim_instance(
                SELECTOR_REANIM,
                anim,
                anim,
                pvz_reanim::ReanimLoopType::PlayOnceAndHold,
                0.5,
            );
        }
        // clouds live in screen space: AddReanimation(0.5, 0.5) puts them at
        // the origin, so the overlay stays identity. Only the clouds go here --
        // the leaf and the flowers belong to the normal group below, and an
        // unfiltered call would also redraw the clouds on top of the gravestone.
        // ref: 552-553 draws exactly mCloudReanimID[0..6]
        store.instance_draw_commands(
            SELECTOR_REANIM,
            &|tag| tag.starts_with(SELECTOR_CLOUD_TAG),
            &|_| pvz_reanim::Matrix3::identity(),
        )
    };
    let sprite_of = |id: &str| store.sprite_of(id);
    pvz_render::build_reanim_list(
        list,
        &background,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
    pvz_render::build_reanim_list(
        list,
        &cloud_commands,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
    pvz_render::build_reanim_list(
        list,
        &foreground,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );

    // the leaves on the tree crown and the three flowers attach to the
    // BG_Right track // ref: DrawOverlay 677-679 + 900-911 + 322-331
    {
        store.reanim_instance(
            SELECTOR_REANIM,
            "leaf",
            "anim_grass",
            pvz_reanim::ReanimLoopType::Loop,
            6.0,
        );
        store.reanim_instance(
            SELECTOR_REANIM,
            "flower1",
            "anim_flower1",
            pvz_reanim::ReanimLoopType::PlayOnceAndHold,
            0.0,
        );
        store.reanim_instance(
            SELECTOR_REANIM,
            "flower2",
            "anim_flower2",
            pvz_reanim::ReanimLoopType::PlayOnceAndHold,
            0.0,
        );
        store.reanim_instance(
            SELECTOR_REANIM,
            "flower3",
            "anim_flower3",
            pvz_reanim::ReanimLoopType::PlayOnceAndHold,
            0.0,
        );
        // the leaf rides the BG_Right track minus (71, 41); the flowers attach
        // to the same track with no offset // ref: 905 / 328
        let leaf_overlay = right
            .map(|(tx, ty)| pvz_reanim::Matrix3::translation(tx - 71.0, ty - 41.0))
            .unwrap_or(pvz_reanim::Matrix3::identity());
        let flower_overlay = right
            .map(|(tx, ty)| pvz_reanim::Matrix3::translation(tx, ty))
            .unwrap_or(pvz_reanim::Matrix3::identity());
        let cmds = store.instance_draw_commands(
            SELECTOR_REANIM,
            // every remaining instance (the leaf, the three flowers)
            &|tag| !tag.starts_with(SELECTOR_CLOUD_TAG),
            &|tag| {
                if tag == "leaf" {
                    leaf_overlay
                } else {
                    flower_overlay
                }
            },
        );
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &cmds,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }

    // The doors themselves. Once the open animation has landed the C++ hides
    // the backdrop's own door tracks and lets the buttons paint themselves, so
    // a hovered door can swap in its highlight art.
    // // ref: GameSelector::Update 806-816 + TrackButton 919-931
    draw_selector_doors(session, store, list, &canvas, &geometry);

    // ref: DrawOverlay 626-661 -- the stage and sub numbers on the adventure
    // sign, tinted with the adventure button colour
    let (rx, ry) = right.unwrap_or((0.0, 0.0));
    let level = session.selector.level;
    let stage = ((level - 1) / 10 + 1).clamp(1, 6);
    let sub = level - (stage - 1) * 10;
    draw_level_number(store, list, &canvas, rx + 486.0, ry + 47.0, stage);
    if sub < 10 {
        draw_level_number(store, list, &canvas, rx + 509.0, ry + 50.0, sub);
    } else if sub == 10 {
        draw_level_number(store, list, &canvas, rx + 509.0, ry + 50.0, 1);
        draw_level_number(store, list, &canvas, rx + 518.0, ry + 51.0, 0);
    }

    // ref: 580-594 -- the welcome name rides the woodsign1 attachment matrix
    if let (Some(player), Some(overlay)) = (session.player.as_ref(), sign_overlay) {
        let name = format!("{}!", player.name);
        let width = store
            .font(pvz_ui::title::FONT_START_BUTTON)
            .map(|f| f.string_width(&name))
            .unwrap_or(name.chars().count() as i32 * 8);
        // ref: 591 -- 170.5 - width/2 + mX, 102.5 + mY (mX/mY are 0 here)
        let local = pvz_reanim::Matrix3::translation(170.5 - width as f32 * 0.5, 102.5);
        let matrix = pvz_reanim::Matrix3::multiply(&overlay, &local);
        draw_string_matrix(list, &canvas, store, &matrix, &name, [0.96, 0.96, 0.78]);
    }

    // ref: DrawOverlay 670-674 -- the zombie hand rises from the bottom-left
    // while the starting-game countdown runs. It is drawn *last* so nothing
    // (the doors, the level numbers, the welcome name) paints over it: the C++
    // draws it in the overlay pass on top of the normal group. It lives in
    // screen space at (-70, 10); the instance only exists once a mode door is
    // pressed (spawn_zombie_hand).
    if session.starting_game {
        let hand_cmds = store.instance_draw_commands(
            "reanim/Zombie_hand.reanim",
            &|tag| tag == "zombie_hand",
            &|_| pvz_reanim::Matrix3::identity(),
        );
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &hand_cmds,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }
}

/// Paint every selector door the way its widget would.
///
/// Once `anim_open` has landed, the C++ hides the backdrop's own door tracks
/// and lets thirteen buttons draw themselves (GameSelector::Update 806-816);
/// each button swaps to its highlight art when the cursor is over it
/// (NewLawnButton::Draw 370-373). The port used to paint the normal art
/// unconditionally, so no door ever answered the mouse.
///
/// // ref: GameSelector.cpp:77-281 (art) + 919-933 (tracked positions)
fn draw_selector_doors(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: &Canvas,
    geometry: &SelectorGeometry,
) {
    let hover = session.selector_hover;
    let show_start = session.selector.show_start_button;

    // ref: 556-578 -- while the backdrop is still opening, GameSelector::Draw
    // paints the three static doors by hand on top of the sliding BG_Right
    // track, and only Store/Almanac are ordinary widgets; every other door has
    // mBtnNoDraw set until the animation lands (89/108/127/146/165/179).
    if !session.selector_landed {
        let (rx, ry) = geometry.right;
        // the track's fractional slide is added so the doors move with it
        let fx = rx - rx.trunc();
        let fy = ry - ry.trunc();
        // Store/Almanac/the pedestal are ordinary widgets and draw from the
        // first frame (their ctor never sets mBtnNoDraw); Options/Help/Quit are
        // painted by hand until the landing clears their mBtnNoDraw.
        for (button, x, y) in [
            (SelectorButton::Store, rx + 334.0, ry + 441.0),
            (SelectorButton::Almanac, rx + 256.0, ry + 387.0),
            (SelectorButton::Options, rx + 494.0, ry + 434.0 + 15.0),
            (SelectorButton::Help, rx + 576.0, ry + 458.0 + 30.0),
            (SelectorButton::Quit, rx + 644.0 + 5.0, ry + 469.0 + 5.0),
            (
                SelectorButton::Achievements,
                20.0,
                (pvz_ui::selector::BOARD_HEIGHT - pvz_ui::selector::PEDESTAL_SIZE.1 - 35) as f32,
            ),
        ] {
            let door = session.selector.door(button);
            if !door.visible {
                continue;
            }
            let Some((normal, _)) = pvz_ui::selector::button_art(button, show_start) else {
                continue;
            };
            store.ensure_resolved(normal);
            draw_button_at_tinted(store, list, canvas, normal, x + fx, y + fy, [1.0, 1.0, 1.0]);
        }
        return;
    }

    for button in SelectorButton::ALL {
        // the two wood-sign doors are painted by the reanimation tracks
        let Some((normal, highlight)) = pvz_ui::selector::button_art(button, show_start) else {
            continue;
        };
        let door = session.selector.door(button);
        if !door.visible {
            continue;
        }
        // the art position: TrackButton's translation plus mButtonOffsetX/Y
        // (GameButton.cpp:113-121). The four mode doors have no offset, the
        // static doors each carry their own.
        let Some((x, y)) = geometry.tracks.origin(button).or_else(|| {
            pvz_ui::selector::static_button_geoms(geometry.right.0, geometry.right.1)
                .iter()
                .find(|g| g.button == button)
                .map(|g| {
                    (
                        g.rect.x as f32 + g.art_offset.0,
                        g.rect.y as f32 + g.art_offset.1,
                    )
                })
        }) else {
            continue;
        };
        // ref: IsPointVisible / Update 249-252 -- a hover only counts while no
        // box is up, so the door does not light up behind a message box
        let is_over = hover == Some(button)
            && session.dialog.is_none()
            && session.new_user_dialog.is_none()
            && session.user_dialog.is_none();
        let image = if is_over { highlight } else { normal };
        // ref: SyncButtons 407-442 -- a locked mode door is tinted grey; the
        // same colour rides onto its reanimation track
        let mut tint = if door.dimmed {
            pvz_ui::selector::LOCKED_TINT
        } else {
            [1.0, 1.0, 1.0]
        };
        // ref: 794 -- the starting-game countdown flickers the adventure door
        // between dark grey and white.
        if session.starting_game && button == SelectorButton::Adventure {
            tint = pvz_ui::selector::starting_game_flicker_tint(session.starting_game_counter);
        }
        store.ensure_resolved(image);
        draw_button_at_tinted(store, list, canvas, image, x, y, tint);
    }
}

/// The text one advice line shows.
///
/// // ref: MessageWidget::Draw (363-521) + CutScene.cpp:922 -- the label is a
/// localization key while the widget is up, so it is translated at draw time;
/// the house-name styles then substitute the profile name into `{PLAYER}`,
/// exactly like `PvzpReplaceString(aHouseMessage, "{PLAYER}", mName)`.
pub fn advice_text(
    label: &str,
    style: pvz_core::enums::MessageStyle,
    player_name: &str,
    translate: &dyn Fn(&str) -> String,
) -> String {
    let text = translate(label);
    if style == pvz_core::enums::MessageStyle::MessageStyleHouseName {
        return text.replace("{PLAYER}", player_name);
    }
    text
}
/// The board HUD: the wave progress meter and the level label.
/// // ref: Board::DrawProgressMeter + DrawLevel (Board.cpp:6527-6678)
fn draw_board_hud(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    store.ensure_resolved(pvz_ui::board_hud::IMAGE_FLAGMETER);
    store.ensure_resolved(pvz_ui::board_hud::IMAGE_FLAGMETERLEVELPROGRESS);
    store.ensure_resolved(pvz_ui::board_hud::IMAGE_FLAGMETERPARTS);
    store.ensure_font_decoded(pvz_ui::board_hud::FONT_HOUSEOFTERROR16);
    // ref: 6546 -- the meter's mode score line
    store.ensure_font_decoded(pvz_ui::board_hud::FONT_DWARVENTODCRAFT12);
    // ref: Board.cpp:195-216 + GameButton.cpp:41-75 -- the menu button is a
    // stone plate, so its three slices and its label font must be decoded
    store.ensure_resolved(pvz_ui::dialog::IMAGE_BUTTON_LEFT);
    store.ensure_resolved(pvz_ui::dialog::IMAGE_BUTTON_MIDDLE);
    store.ensure_resolved(pvz_ui::dialog::IMAGE_BUTTON_RIGHT);
    store.ensure_resolved(pvz_ui::dialog::IMAGE_BUTTON_DOWN_LEFT);
    store.ensure_resolved(pvz_ui::dialog::IMAGE_BUTTON_DOWN_MIDDLE);
    store.ensure_resolved(pvz_ui::dialog::IMAGE_BUTTON_DOWN_RIGHT);
    store.ensure_font_decoded(pvz_ui::board_hud::FONT_MENU_BUTTON);
    store.ensure_font_decoded(pvz_ui::dialog::FONT_BUTTON_HILITE);
    store.ensure_font_decoded(pvz_ui::message::FONT_CONTINUUMBOLD14);
    // ref: MessageWidget::GetFont (330-355) -- the advice line's real faces
    store.ensure_font_decoded(pvz_ui::message::FONT_HOUSEOFTERROR28);
    store.ensure_font_decoded(pvz_ui::message::FONT_HOUSEOFTERROR16);
    // ref: Board::DrawZenButtons (6715-6853) + DrawTopRightUI (7111-7145) --
    // the zen toolbar and its shop plate (outside the RenderCanvas borrow)
    if session.game_mode == pvz_core::enums::GameMode::GamemodeChallengeZenGarden {
        draw_zen_toolbar_and_shop(session, store, list, canvas);
    }
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    let game_mode = session.game_mode;
    // ref: HasProgressMeter (6488-6508) -- the decision rides the board's
    // own progress-meter width. It stays 0 until the first wave starts, so
    // the meter is hidden before any zombie appears, and fills to 150 as the
    // waves advance (UpdateProgressMeter, gameplay.rs).
    let progress = session
        .board
        .as_ref()
        .map(|b| b.base.progress_meter_width)
        .unwrap_or(0);
    let has_meter = pvz_ui::board_hud::has_progress_meter(game_mode, progress);
    if has_meter {
        // ref: DrawProgressMeter (6527-6604) -- the flags and the mode score
        // text read the wave counters, which only the board carries.
        if let Some(board) = session.board.as_ref() {
            let meter = pvz_ui::board_hud::ProgressMeterView {
                game_mode,
                width: board.base.progress_meter_width,
                challenge_score: board.challenge.challenge_score,
                sun_money: board.base.sun_money,
                num_waves: board.base.num_waves,
                current_wave: board.base.current_wave,
                flag_raise_counter: board.base.flag_raise_counter,
                waves_per_flag: pvz_core::level_init::num_waves_per_flag(
                    board.first_time_adventure,
                    board.base.num_waves,
                )
                .max(1),
                has_flags: pvz_core::gameplay::progress_meter_has_flags(board),
            };
            let translate = |key: &str| store.strings().translate(key);
            pvz_ui::board_hud::draw_progress_meter(&mut rc, &meter, &translate);
        }
    }
    // ref: MessageWidget::Draw (363-521) -- the advice line at the bottom.
    if session.message.is_being_displayed() {
        let translate = |key: &str| store.strings().translate(key);
        let name = session
            .player
            .as_ref()
            .map(|p| p.name.as_str())
            .unwrap_or("");
        let text = advice_text(
            session.message.label,
            session.message.style,
            name,
            &translate,
        );
        pvz_ui::message::draw_message(
            &mut rc,
            &text,
            session.message.style,
            session.message.duration,
        );
    }
    let level = session.board.as_ref().map(|b| b.base.level).unwrap_or(1);
    let translate_level = |key: &str| store.strings().translate(key);
    let label = pvz_ui::board_hud::level_label_text(level, game_mode, &translate_level);
    pvz_ui::board_hud::draw_level_label(&mut rc, &label, has_meter);

    // ref: Board.cpp:6732 / 7132 -- the menu button draws with the HUD layer
    // whenever it is not flagged no-draw (the cut scene clears that flag when
    // the intro ends, CutScene.cpp:1444-1445).
    if session.menu_button_visible {
        let main_menu = matches!(
            session.game_mode,
            pvz_core::enums::GameMode::GamemodeChallengeZenGarden
                | pvz_core::enums::GameMode::GamemodeTreeOfWisdom
        );
        // ref: GameButton::SetLabel (GameButton.cpp:286-296) -- the C++
        // translates the `[KEY]` marker when the label is set, so the plate
        // draws the localised text, not the raw key.
        // ref: ZenGarden::SetupForZenTutorial (2400) / DoFeedingTool (1075-1076)
        // -- the zen tutorial turns the menu plate into [CONTINUE_BUTTON]
        let zen_continue = game_mode == pvz_core::enums::GameMode::GamemodeChallengeZenGarden
            && session.board.as_ref().is_some_and(|b| {
                b.base.tutorial_state
                    == pvz_core::enums::TutorialState::TutorialZenGardenCompleted
            });
        let label = store.strings().translate(if zen_continue {
            "[CONTINUE_BUTTON]"
        } else if main_menu {
            "[MAIN_MENU_BUTTON]"
        } else {
            "[MENU_BUTTON]"
        });
        let is_over = session.menu_button_over && !session.menu_button_disabled;
        let is_down = session.menu_button_down && is_over;
        pvz_ui::board_hud::draw_menu_button(
            &mut rc,
            &label,
            is_over,
            is_down,
            main_menu,
            pvz_ui::dialog::DialogArt::SHIPPED,
        );
    }
}

/// The zen garden's backdrop + toolbar.
fn draw_zen_garden(store: &mut AssetStore, list: &mut RenderList, canvas: Canvas) {
    for id in [
        pvz_ui::zen_draw::IMAGE_BACKGROUND_MUSHROOMGARDEN,
        pvz_ui::zen_draw::IMAGE_BACKGROUND_GREENHOUSE,
        pvz_ui::zen_draw::IMAGE_AQUARIUM1,
    ] {
        store.ensure_resolved(id);
    }
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    pvz_ui::zen_draw::draw_zen_backdrop(&mut rc, pvz_ui::zen_draw::ZenScene::MushroomGarden);
    pvz_ui::zen_draw::draw_zen_toolbar(&mut rc);
}

/// The store drawn through the render canvas bridge. Stage order follows
/// StoreScreen::Draw + the widget manager's children: backdrop/car/sign, Dave,
/// items, HUD, buttons, then the overlay coins.
fn draw_store_over(
    session: &mut AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    use pvz_ui::store::StoreContext;
    use pvz_ui::store_draw as sd;
    let Some(mut screen) = session.store.take() else {
        return;
    };
    let night = StoreContext::is_night(session);
    // Precompute every translated label: the store stages borrow the asset
    // store mutably for reanimations, so the draw closures cannot hold a
    // borrow of the string table.
    let (coming_soon, sold_out, upgrade_slots, page_template, back_label) = {
        let strings = store.strings();
        (
            strings.translate("[COMING_SOON]"),
            strings.translate("[SOLD_OUT]"),
            strings.translate("[STORE_UPGRADE_SLOTS]"),
            strings.translate("[STORE_PAGE]"),
            strings.translate(&format!("[{}]", screen.back_button.label)),
        )
    };
    let translate = |key: &str| -> String {
        match key {
            "[COMING_SOON]" => coming_soon.clone(),
            "[SOLD_OUT]" => sold_out.clone(),
            "[STORE_UPGRADE_SLOTS]" => upgrade_slots.clone(),
            "[STORE_PAGE]" => page_template.clone(),
            _ => {
                if key == format!("[{}]", screen.back_button.label) {
                    back_label.clone()
                } else {
                    key.to_string()
                }
            }
        }
    };

    // 1. backdrop, car/hatch, sign
    {
        let sprite_of = |id: &str| store.sprite_of(id);
        let sizes = |id: &str| store.size_of(id);
        let fonts = |id: &str| store.font(id);
        let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
        sd::draw_store_background(&mut rc, &screen, night);
    }
    // 2. Dave + the speech bubble, under the item layer
    draw_store_dave(session, store, list, canvas);
    // 3. the current page's eight slots (ref: 495-505 -- only while the hatch
    // is open and not mid-animation)
    for slot in 0..pvz_ui::store::MAX_PAGE_SPOTS {
        if screen.hatch_timer != 0 || !screen.hatch_open {
            break;
        }
        let item = screen.get_store_item_type(session, slot);
        if item == pvz_core::enums::StoreItem::StoreItemInvalid
            || screen.is_item_unavailable(session, item)
        {
            continue;
        }
        if pvz_ui::store::StoreScreen::is_potted_plant(item) {
            draw_store_potted_icon(
                store,
                list,
                canvas,
                &screen.potted_plant_specs,
                slot,
                session.board.as_ref(),
            );
            let sprite_of = |id: &str| store.sprite_of(id);
            let sizes = |id: &str| store.size_of(id);
            let fonts = |id: &str| store.font(id);
            let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
            sd::draw_store_item_overlay(&mut rc, &screen, session, slot, item, &translate);
        } else {
            // Seed packets draw their plant portrait through the canvas hook.
            let portraits = store_store_plant_portraits(store, session, &screen, &translate);
            let sprite_of = |id: &str| store.sprite_of(id);
            let sizes = |id: &str| store.size_of(id);
            let fonts = |id: &str| store.font(id);
            let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
            let portrait = |seed: pvz_core::enums::SeedType,
                            x: f32,
                            y: f32,
                            scale: f32|
             -> Option<Vec<pvz_reanim::DrawCommand>> {
                let (_, commands) = portraits.iter().find(|(s, _)| *s == seed)?;
                Some(placed_commands(commands, x, y, scale))
            };
            rc.portrait = Some(&portrait);
            sd::draw_store_item_with(&mut rc, &screen, session, slot, item, &translate);
        }
    }
    // 4. coin bank + page counter
    let page_label = if screen.prev_button.disabled {
        String::new()
    } else {
        sd::store_page_label(&screen, session, &translate)
    };
    {
        let sprite_of = |id: &str| store.sprite_of(id);
        let sizes = |id: &str| store.size_of(id);
        let fonts = |id: &str| store.font(id);
        let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
        sd::draw_store_hud(&mut rc, &screen, StoreContext::coins(session), &page_label);
    }
    // 5. the three plates
    {
        let sprite_of = |id: &str| store.sprite_of(id);
        let sizes = |id: &str| store.size_of(id);
        let fonts = |id: &str| store.font(id);
        let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
        sd::draw_store_buttons(&mut rc, &screen, &translate);
    }
    // 6. StoreScreenOverlay's coins
    draw_store_coins(&screen.coins, store, list, canvas);

    // ref: 458 -- mDrawnOnce = true; the update's preload gate waits for one draw
    screen.drawn_once = true;
    session.store = Some(screen);
}

/// The seeds the store draws as packets / potted icons.
fn store_plant_seeds() -> Vec<pvz_core::enums::SeedType> {
    use pvz_core::enums::{SeedType, StoreItem};
    let mut seeds = Vec::new();
    for item in StoreItem::ALL {
        let raw = item as i32;
        if (0..=8).contains(&raw) {
            if let Ok(seed) = SeedType::try_from(raw + 40) {
                if !seeds.contains(&seed) {
                    seeds.push(seed);
                }
            }
        }
    }
    seeds.push(SeedType::SeedSprout);
    seeds.push(SeedType::SeedFlowerpot);
    seeds
}

/// Build the plant portraits the store's seed packets ask for.
fn store_store_plant_portraits(
    store: &mut AssetStore,
    session: &AppSession,
    screen: &pvz_ui::store::StoreScreen,
    _translate: &dyn Fn(&str) -> String,
) -> Vec<(pvz_core::enums::SeedType, Vec<pvz_reanim::DrawCommand>)> {
    let mut seeds: Vec<pvz_core::enums::SeedType> = Vec::new();
    for slot in 0..pvz_ui::store::MAX_PAGE_SPOTS {
        let item = screen.get_store_item_type(session, slot);
        if item == pvz_core::enums::StoreItem::StoreItemInvalid
            || screen.is_item_unavailable(session, item)
            || pvz_ui::store::StoreScreen::is_potted_plant(item)
        {
            continue;
        }
        if pvz_ui::store_draw::item_icon(item).is_some()
            || item == pvz_core::enums::StoreItem::StoreItemPacketUpgrade
        {
            continue;
        }
        if let Ok(seed) = pvz_core::enums::SeedType::try_from(item as i32 + 40) {
            if pvz_ui::draw_packet::draws_portrait(seed) && !seeds.contains(&seed) {
                seeds.push(seed);
            }
        }
    }
    let mut out = Vec::new();
    for seed in seeds {
        if let Some(commands) = plant_portrait_commands(store, seed) {
            out.push((seed, commands));
        }
    }
    out
}

/// Draw Dave and his bubble inside the store: the C++ shifts the whole
/// DrawCrazyDave call by (-42, +68) and uses the store bubble layout.
fn draw_store_dave(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    if !session.crazy_dave.is_on_screen() {
        return;
    }
    let caption = store
        .strings()
        .get_string("CLICK_TO_CONTINUE", "click to continue");
    // ref: LawnApp::DrawCrazyDave (2885-2938) -- the bubble is painted first
    // and the reanimation after it, so Dave stands in front of his bubble.
    {
        let sprite_of = |id: &str| store.sprite_of(id);
        let sizes = |id: &str| store.size_of(id);
        let fonts = |id: &str| store.font(id);
        let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
        let mut jitter = |bound: i32| (session.scene_age % bound.max(1)).min(1);
        let strings = |key: &str, default: &str| {
            if key == "CLICK_TO_CONTINUE" {
                caption.clone()
            } else {
                default.to_string()
            }
        };
        pvz_ui::crazy_dave::draw_crazy_dave_at(
            &mut rc,
            &session.crazy_dave,
            pvz_ui::crazy_dave::DaveContext::Store,
            (-42, 68),
            &mut jitter,
            &strings,
        );
    }
    let dave_path =
        pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimCrazyDave);
    if let Some(path) = dave_path {
        let anim = session.crazy_dave.anim;
        let loop_type = match anim.loop_type {
            pvz_ui::crazy_dave::DaveLoop::Loop => pvz_reanim::ReanimLoopType::Loop,
            pvz_ui::crazy_dave::DaveLoop::PlayOnceAndHold => {
                pvz_reanim::ReanimLoopType::PlayOnceAndHold
            }
        };
        let mouth = session.crazy_dave.mouth_override;
        let color = session.crazy_dave.color_override;
        let commands = {
            let Some(reanim) = store.reanim_mut_with(path, anim.name, loop_type, anim.rate) else {
                return;
            };
            if let Some(index) = reanim.find_track_index(pvz_ui::crazy_dave::TRACK_DAVE_MOUTHS) {
                if let Some(instance) = reanim.track_instances.get_mut(index) {
                    instance.image_override = mouth.map(str::to_string);
                }
            }
            if let Some(rgba) = color {
                reanim.color_override = rgba;
            }
            reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
        };
        // ref: StoreScreen.cpp:490-493 -- gCrazyDave translate (-42, +68)
        let placed = placed_commands(&commands, -42.0, 68.0, 1.0);
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &placed,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }
}

/// ref: ZenGarden::DrawPottedPlant (ZenGarden.cpp:123-192) -- the shared
/// potted-plant drawing the store icon, the wheelbarrow button and the held
/// cursor use. `draw_pot` selects whether the pot itself is painted and the
/// occupant rim offset applied.
#[allow(clippy::too_many_arguments)]
fn draw_potted_plant_at(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    spec: &pvz_core::save::player::PottedPlant,
    x: f32,
    y: f32,
    base_scale: f32,
    draw_pot: bool,
    board: Option<&pvz_core::board::Board>,
) {
    use pvz_core::enums::{DrawVariation, PottedPlantAge, SeedType};
    let plant_seed = if spec.plant_age == PottedPlantAge::PlantageSprout {
        SeedType::SeedSprout
    } else {
        spec.seed_type
    };
    // ref: DrawPottedPlant 129-146 + 164-189 -- variation, facing, age and
    // the height tables
    let variation = pvz_ui::entity_draw::potted_icon_variation(spec, plant_seed);
    let (scale_x, scale_y, offset_x, offset_y) = pvz_ui::entity_draw::potted_icon_plant_transform(
        board, spec, plant_seed, base_scale, draw_pot,
    );
    // ref: DrawPottedPlant 152-161 -- the pot's own height is
    // PlantDrawHeightOffset(null, FLOWERPOT, -1, -1) = 26 at the base scale
    let pot_offset_y = match board {
        Some(board) => pvz_ui::entity_draw::plant_draw_height_offset(
            board,
            SeedType::SeedFlowerpot,
            -1,
            -1,
            false,
            0,
        ),
        None => 26.0,
    };
    // ref: 150-162 -- the pot draws with VARIATION_ZEN_GARDEN, i.e. the
    // "anim_zengarden" layer.
    let pot = if !draw_pot {
        None
    } else {
        let reanim_type = pvz_core::reanim_defs::plant_reanim(SeedType::SeedFlowerpot);
        pvz_core::reanim_defs::reanim_file(reanim_type).and_then(|path| {
            let layer = {
                let reanim = store.reanim_mut_with(
                    path,
                    "anim_zengarden",
                    pvz_reanim::ReanimLoopType::Loop,
                    12.0,
                )?;
                if reanim.track_exists("anim_zengarden") {
                    "anim_zengarden"
                } else {
                    "anim_idle"
                }
            };
            let reanim = store.reanim_mut_with(
                path,
                layer,
                pvz_reanim::ReanimLoopType::Loop,
                12.0,
            )?;
            Some(reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL))
        })
    };
    // ref: MakeCachedPlantFrame (ReanimationLawn.cpp:236-255) + the variation
    // layer switch / marigold petal colour of UpdateReanimationForVariation
    let plant = {
        let reanim_type = pvz_core::reanim_defs::plant_reanim(plant_seed);
        pvz_core::reanim_defs::reanim_file(reanim_type).and_then(|path| {
            let layer_override = match variation {
                DrawVariation::VariationZenGarden => Some("anim_zengarden"),
                DrawVariation::VariationZenGardenWater => Some("anim_waterplants"),
                DrawVariation::VariationSproutNoFlower => Some("anim_idle_noflower"),
                DrawVariation::VariationAquarium => Some("anim_idle_aquarium"),
                _ => None,
            };
            let color = pvz_ui::entity_anim::marigold_variation_color(variation);
            let mut commands = Vec::new();
            for base in plant_portrait_layers(plant_seed) {
                let layer = match layer_override {
                    Some(over) if *base == "anim_idle" => over,
                    _ => base,
                };
                let Some(reanim) =
                    store.reanim_mut_with(path, layer, pvz_reanim::ReanimLoopType::Loop, 12.0)
                else {
                    continue;
                };
                if let Some(color) = color {
                    if let Some(index) = reanim.find_track_index("Marigold_petals") {
                        if let Some(instance) = reanim.track_instances.get_mut(index) {
                            instance.track_color = color;
                        }
                    }
                }
                commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL));
            }
            if commands.is_empty() {
                None
            } else {
                Some(commands)
            }
        })
    };
    for (commands, tx, ty, sx, sy) in [
        (
            pot,
            x,
            y + pot_offset_y * base_scale,
            base_scale,
            base_scale,
        ),
        (plant, x + offset_x, y + offset_y, scale_x, scale_y),
    ] {
        let Some(commands) = commands else {
            continue;
        };
        let mut transform = pvz_reanim::Matrix3::identity();
        transform.m00 = sx;
        transform.m11 = sy;
        transform.m02 = tx;
        transform.m12 = ty;
        let placed: Vec<pvz_reanim::DrawCommand> = commands
            .iter()
            .map(|command| {
                let mut out = command.clone();
                out.matrix = pvz_reanim::Matrix3::multiply(&transform, &command.matrix);
                out
            })
            .collect();
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &placed,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }
}

/// ref: ZenGarden::DrawPottedPlantIcon (ZenGarden.cpp:118-121) -- the store
/// slot icon is DrawPottedPlant at 0.7 with the pot.
fn draw_store_potted_icon(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    spec: &pvz_core::save::player::PottedPlant,
    slot: i32,
    board: Option<&pvz_core::board::Board>,
) {
    let (x, y) = pvz_ui::store::StoreScreen::store_position(slot);
    draw_potted_plant_at(
        store, list, canvas, spec, x as f32, y as f32, 0.7, true, board,
    );
}

/// StoreScreenOverlay::Draw -- the magic-taco diamond and friends.
fn draw_store_coins(
    coins: &[pvz_core::coin::Coin],
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    use pvz_ui::entity_draw::CoinVisual;
    for coin in coins {
        if coin.dead || pvz_ui::entity_draw::coin_visual(coin) != CoinVisual::Reanim {
            continue;
        }
        let reanim_type = pvz_core::reanim_defs::coin_reanim(coin.coin_type);
        let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) else {
            continue;
        };
        let (dx, dy) = pvz_ui::entity_draw::coin_reanim_offset(coin.coin_type);
        let commands = {
            let Some(reanim) = store.reanim_whole(path) else {
                continue;
            };
            let mut overlay = pvz_reanim::Matrix3::translation(coin.pos_x + dx, coin.pos_y + dy);
            overlay.m00 = coin.scale;
            overlay.m11 = coin.scale;
            reanim.overlay_matrix = overlay;
            reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
        };
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &commands,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }
}

/// The almanac drawn through the render canvas bridge.
///
/// // ref: AlmanacDialog::DrawIndex/DrawPlants/DrawZombies -- the C++ keeps a
/// live Plant / Zombie per page and draws them; the port builds the showcase
/// pose up front as command lists and hands them to the canvas hooks.
fn draw_almanac_over(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    dialog: &pvz_ui::almanac::AlmanacDialog,
    session: &AppSession,
) {
    use pvz_core::enums::{SeedType, ZombieType};
    use pvz_ui::almanac::{AlmanacContext, AlmanacPage};
    let ctx: &dyn AlmanacContext = session;

    // plants: the index page's sunflower, or the plants page's owned seeds
    // (the packets' portraits) plus the selected showcase seed
    let mut plant_seeds: Vec<SeedType> = Vec::new();
    match dialog.open_page {
        AlmanacPage::AlmanacPageIndex => plant_seeds.push(SeedType::SeedSunflower),
        AlmanacPage::AlmanacPagePlants => {
            for value in 0..pvz_ui::almanac::NUM_ALMANAC_SEEDS {
                let seed = SeedType::try_from(value).unwrap_or(SeedType::SeedNone);
                if seed != SeedType::SeedNone && ctx.has_seed_type(seed) {
                    plant_seeds.push(seed);
                }
            }
            plant_seeds.push(dialog.selected_seed);
            plant_seeds.sort_by_key(|seed| *seed as i32);
            plant_seeds.dedup();
        }
        _ => {}
    }
    let mut plant_commands: Vec<(SeedType, Vec<pvz_reanim::DrawCommand>)> = Vec::new();
    for seed in plant_seeds {
        if let Some(commands) = almanac_plant_commands(store, seed) {
            plant_commands.push((seed, commands));
        }
    }

    // zombies: each revealed window's cached thumbnail pose (a still frame)
    // and the selected showcase zombie (a live, animated idle) use separate
    // instances -- the C++ cache is one still image while the showcase is a
    // live Zombie
    let mut thumb_types: Vec<ZombieType> = Vec::new();
    if dialog.open_page == AlmanacPage::AlmanacPageZombies {
        for (zombie, shown) in pvz_ui::almanac::zombie_windows(ctx) {
            if !shown {
                continue;
            }
            let (draw_type, _) = pvz_ui::almanac::zombie_thumbnail_draw(zombie);
            if !thumb_types.contains(&draw_type) {
                thumb_types.push(draw_type);
            }
        }
    }
    let mut thumb_commands: Vec<(ZombieType, Vec<pvz_reanim::DrawCommand>)> = Vec::new();
    for zombie_type in thumb_types {
        if let Some(commands) = almanac_zombie_commands(store, zombie_type, "almanac_thumb", true) {
            thumb_commands.push((zombie_type, commands));
        }
    }
    let showcase_type = if dialog.open_page == AlmanacPage::AlmanacPageIndex {
        Some(ZombieType::ZombieNormal)
    } else if dialog.open_page == AlmanacPage::AlmanacPageZombies {
        Some(dialog.selected_zombie)
    } else {
        None
    };
    let mut showcase_commands: Vec<(ZombieType, Vec<pvz_reanim::DrawCommand>)> = Vec::new();
    if let Some(zombie_type) = showcase_type {
        if let Some(commands) = almanac_zombie_commands(store, zombie_type, "almanac_zombie", false)
        {
            showcase_commands.push((zombie_type, commands));
        }
    }

    let assets: &AssetStore = store;
    let sprite_of = |id: &str| assets.sprite_of(id);
    let sizes = |id: &str| assets.size_of(id);
    let fonts = |id: &str| assets.font(id);
    // ref: PvzpStringTranslate -- the C++ translates every label it draws
    let translate = |key: &str| assets.strings().translate(key);

    let plant_showcase = |seed: SeedType, x: f32, y: f32| -> Option<Vec<pvz_reanim::DrawCommand>> {
        let (_, commands) = plant_commands.iter().find(|(s, _)| *s == seed)?;
        Some(placed_commands(commands, x, y, 1.0))
    };
    let portrait =
        |seed: SeedType, x: f32, y: f32, scale: f32| -> Option<Vec<pvz_reanim::DrawCommand>> {
            let (_, commands) = plant_commands.iter().find(|(s, _)| *s == seed)?;
            Some(placed_commands(commands, x, y, scale))
        };
    let zombie_showcase = |zombie: ZombieType,
                           x: f32,
                           y: f32,
                           offset: (f32, f32),
                           _shadow: bool|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        let (_, commands) = showcase_commands.iter().find(|(z, _)| *z == zombie)?;
        Some(placed_commands(commands, x + offset.0, y + offset.1, 1.0))
    };
    let zombie_thumbnail = |zombie: ZombieType,
                            x: i32,
                            y: i32,
                            _tint: [f32; 3],
                            _alpha: f32|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        let (draw_type, _) = pvz_ui::almanac::zombie_thumbnail_draw(zombie);
        let (_, commands) = thumb_commands.iter().find(|(z, _)| *z == draw_type)?;
        Some(almanac_thumbnail_commands(commands, zombie, x, y))
    };

    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    rc.portrait = Some(&portrait);
    rc.plant_showcase = Some(&plant_showcase);
    rc.zombie_showcase = Some(&zombie_showcase);
    rc.zombie_thumbnail = Some(&zombie_thumbnail);
    pvz_ui::almanac_draw::draw_almanac(&mut rc, dialog, ctx, &translate);
}

/// One plant's idle showcase pose as draw commands.
///
/// // ref: ReanimationLawn.cpp:236-255 (MakeCachedPlantFrame) -- the body is
/// anim_idle and the pea family adds its head layer(s). The port keeps one
/// named reanimation instance per layer so the showcase animates.
fn almanac_plant_commands(
    store: &mut AssetStore,
    seed: pvz_core::enums::SeedType,
) -> Option<Vec<pvz_reanim::DrawCommand>> {
    let reanim_type = pvz_core::reanim_defs::plant_reanim(seed);
    let path = pvz_core::reanim_defs::reanim_file(reanim_type)?;
    let mut commands = Vec::new();
    for (i, layer) in plant_portrait_layers(seed).iter().enumerate() {
        let tag = format!("almanac_plant:{i}");
        let Some(reanim) =
            store.reanim_instance(path, &tag, layer, pvz_reanim::ReanimLoopType::Loop, 12.0)
        else {
            continue;
        };
        commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL));
    }
    if commands.is_empty() {
        None
    } else {
        Some(commands)
    }
}

/// One zombie's still showcase pose (the cached-frame equivalent).
///
/// // ref: MakeCachedZombieFrame (ReanimationLawn.cpp:261-333) -- the zombie is
/// initialized with the type's gear, the idle layer plays, and the frame is
/// frozen (the C++ rasterizes frame 0 into a cached image).
fn almanac_zombie_commands(
    store: &mut AssetStore,
    zombie_type: pvz_core::enums::ZombieType,
    tag_prefix: &str,
    freeze: bool,
) -> Option<Vec<pvz_reanim::DrawCommand>> {
    use pvz_core::enums::ZombieType;
    let reanim_type = pvz_core::reanim_defs::zombie_reanim(zombie_type);
    let path = pvz_core::reanim_defs::reanim_file(reanim_type)?;
    let zombie = almanac_showcase_zombie(zombie_type);
    // ref: 312-328 -- the layer the cached frame plays
    let layer = if zombie_type == ZombieType::ZombiePogo {
        "anim_pogo"
    } else {
        "anim_idle"
    };
    // ref: ZombieInitialize (Zombie.cpp:606-607) -- the live almanac showcase
    // is a real Zombie, so its pogo plays anim_pogo at 40 fps, one shot, and
    // UpdateZombiePogo rewinds it at phase counter 7. The cached thumbnail
    // stays a still frame (the C++ cache draws one frame of the same track).
    let live_pogo = zombie_type == ZombieType::ZombiePogo && !freeze;
    let (loop_type, rate) = if live_pogo {
        (pvz_reanim::ReanimLoopType::PlayOnceAndHold, 40.0)
    } else {
        (pvz_reanim::ReanimLoopType::Loop, 12.0)
    };
    if live_pogo {
        store.ensure_almanac_pogo_showcase();
    }
    let tag = format!("{tag_prefix}:{}", zombie_type as i32);
    let mut commands = {
        let reanim = store.reanim_instance(path, &tag, layer, loop_type, rate)?;
        apply_zombie_layers(reanim, &zombie, &[], false);
        if freeze {
            // the C++ cache is one still frame; the live showcase keeps animating
            reanim.anim_time = 0.0;
        }
        let mut commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
        // ref: Zombie::DrawReanim (5748-5787) -- a zombie holding a shield
        // draws its shield group after the body, and a newspaper / door /
        // ladder also draws the over-shield arms group last. Without these
        // passes the newspaper's paper, the screen door and the holding arms
        // stayed in render groups 1 and 3 and never reached the almanac.
        use pvz_core::enums::ShieldType;
        if zombie.shield_type != ShieldType::ShieldtypeNone {
            commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_SHIELD));
            if matches!(
                zombie.shield_type,
                ShieldType::ShieldtypeNewspaper
                    | ShieldType::ShieldtypeDoor
                    | ShieldType::ShieldtypeLadder
            ) {
                commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_OVER_SHIELD));
            }
        }
        commands
    };
    // ref: Zombie.cpp:587-591 + MakeCachedZombieFrame 285-291 -- the flag
    // zombie's flag is a separate REANIM_FLAG instance playing Zombie_flag,
    // attached to the body's Zombie_flaghand track. Showing only the hand
    // track leaves the zombie holding nothing.
    if zombie_type == ZombieType::ZombieFlag {
        if let Some(flag_path) =
            pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimFlag)
        {
            let attach = {
                let body = store.reanim_instance(path, &tag, layer, loop_type, rate)?;
                let index = body.find_track_index("Zombie_flaghand")?;
                body.attachment_overlay_matrix(index)
            };
            let flag_tag = format!("{tag_prefix}:{}:flag", zombie_type as i32);
            if let Some(flag) = store.reanim_instance(
                flag_path,
                &flag_tag,
                "Zombie_flag",
                pvz_reanim::ReanimLoopType::Loop,
                15.0,
            ) {
                if freeze {
                    flag.anim_time = 0.0;
                }
                let mut flag_commands = flag.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
                for command in &mut flag_commands {
                    command.matrix = pvz_reanim::Matrix3::multiply(&attach, &command.matrix);
                }
                // ref: MakeCachedZombieFrame 285-292 -- the cached frame paints
                // the flag before the body so the hand/arm sits over the pole
                flag_commands.extend(commands);
                commands = flag_commands;
            }
        }
    }
    if live_pogo {
        // ref: Zombie::GetDrawPos (Zombie.cpp:6010-6157) -- mBodyY = -mAltitude.
        // The almanac's live pogo hops on its UpdateZombiePogo curve; the
        // showcase is drawn from the reanim instance, so shift its commands
        // by the same altitude the logic zombie would carry.
        let altitude = store.almanac_pogo_altitude();
        for command in &mut commands {
            command.matrix.m12 -= altitude;
        }
    }
    if commands.is_empty() {
        None
    } else {
        Some(commands)
    }
}

/// A board-free zombie with just the gear the almanac's cached frame shows.
///
/// // ref: Zombie::ZombieInitialize's type switch (Zombie.cpp:248-857) -- the
/// fields the draw layers read (helm/shield/held object/phase). The almanac
/// uses mBoard = nullptr, so the random position/speed parts drop out; the
/// showcase zombie never moves.
fn almanac_showcase_zombie(zombie_type: pvz_core::enums::ZombieType) -> pvz_core::zombie::Zombie {
    use pvz_core::enums::{HelmType, ShieldType, ZombiePhase, ZombieType as Z};
    let use_type = if zombie_type == Z::ZombieCachedPolevaulterWithPole {
        Z::ZombiePolevaulter
    } else {
        zombie_type
    };
    let mut zombie = pvz_core::zombie::Zombie {
        zombie_type: use_type,
        ..Default::default()
    };
    match use_type {
        Z::ZombieTrafficCone => {
            zombie.helm_type = HelmType::HelmtypeTrafficCone;
            zombie.helm_health = 370;
        }
        Z::ZombiePail => {
            zombie.helm_type = HelmType::HelmtypePail;
            zombie.helm_health = 1100;
        }
        Z::ZombieDoor => {
            zombie.shield_type = ShieldType::ShieldtypeDoor;
            zombie.shield_health = 1100;
        }
        Z::ZombieYeti => {
            zombie.body_health = 1350;
            zombie.has_object = true;
        }
        Z::ZombieLadder => {
            zombie.body_health = 500;
            zombie.shield_health = 500;
            zombie.shield_type = ShieldType::ShieldtypeLadder;
            zombie.zombie_phase = ZombiePhase::PhaseLadderCarrying;
        }
        Z::ZombieFootball => {
            zombie.helm_type = HelmType::HelmtypeFootball;
            zombie.helm_health = 1400;
            zombie.anim_ticks_per_frame = 6;
        }
        Z::ZombieDigger => {
            zombie.helm_type = HelmType::HelmtypeDigger;
            zombie.helm_health = 100;
            zombie.has_object = true;
            zombie.zombie_phase = ZombiePhase::PhaseDiggerTunneling;
        }
        Z::ZombiePolevaulter => {
            zombie.body_health = 500;
            zombie.anim_ticks_per_frame = 6;
            zombie.zombie_phase = ZombiePhase::PhasePolevaulterPreVault;
            zombie.has_object = true;
        }
        Z::ZombieDolphinRider => {
            zombie.body_health = 500;
            zombie.anim_ticks_per_frame = 6;
            zombie.zombie_phase = ZombiePhase::PhaseDolphinWalking;
        }
        Z::ZombieGargantuar | Z::ZombieRedeyeGargantuar => {
            zombie.width = 180;
            zombie.height = 180;
            zombie.body_health = if use_type == Z::ZombieRedeyeGargantuar {
                6000
            } else {
                3000
            };
            zombie.anim_ticks_per_frame = 8;
            zombie.has_object = true;
        }
        Z::ZombieZamboni => {
            zombie.body_health = 1350;
            zombie.anim_ticks_per_frame = 8;
        }
        Z::ZombieCatapult => zombie.body_health = 850,
        Z::ZombieSnorkel => zombie.zombie_phase = ZombiePhase::PhaseSnorkelWalking,
        Z::ZombieJackInTheBox => {
            zombie.body_health = 500;
            zombie.anim_ticks_per_frame = 6;
            zombie.zombie_phase = ZombiePhase::PhaseJackInTheBoxRunning;
        }
        Z::ZombieBobsled => {
            zombie.helm_type = HelmType::HelmtypeBobsled;
            zombie.helm_health = 300;
            zombie.zombie_phase = ZombiePhase::PhaseBobsledSliding;
        }
        Z::ZombieFlag => zombie.has_object = true,
        Z::ZombiePogo => {
            zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
            zombie.has_object = true;
            zombie.body_health = 500;
        }
        Z::ZombieNewspaper => {
            zombie.zombie_phase = ZombiePhase::PhaseNewspaperReading;
            zombie.shield_type = ShieldType::ShieldtypeNewspaper;
            zombie.shield_health = 150;
        }
        Z::ZombieBalloon => {
            zombie.zombie_phase = ZombiePhase::PhaseBalloonFlying;
            zombie.flying_health = 20;
        }
        Z::ZombieDancer => {
            zombie.zombie_phase = ZombiePhase::PhaseDancerDancingIn;
            zombie.body_health = 500;
        }
        Z::ZombieBackupDancer => {
            zombie.zombie_phase = ZombiePhase::PhaseDancerDancingLeft;
        }
        Z::ZombieBoss => {
            zombie.zombie_phase = ZombiePhase::PhaseBossEnter;
        }
        Z::ZombieWallnutHead => {
            zombie.helm_type = HelmType::HelmtypeWallnut;
            zombie.helm_health = 1100;
        }
        Z::ZombieTallnutHead => {
            zombie.helm_type = HelmType::HelmtypeTallnut;
            zombie.helm_health = 2200;
        }
        Z::ZombieJalapenoHead => zombie.body_health = 500,
        _ => {}
    }
    // ref: 886-897 -- the max values latch the current health
    zombie.body_max_health = zombie.body_health;
    zombie.helm_max_health = zombie.helm_health;
    zombie.shield_max_health = zombie.shield_health;
    zombie.flying_max_health = zombie.flying_health;
    zombie
}

/// Position one cached-zombie frame inside its almanac window.
///
/// // ref: DrawZombies 385-420 -- Translate(posX+1, posY-6), scale 0.5, then the
/// per-type nudge; the cached image is 200x210 with the reanimation origin at
/// (40,40). The port draws the live reanimation directly at the origin the
/// cached frame would have put it.
fn almanac_thumbnail_commands(
    commands: &[pvz_reanim::DrawCommand],
    zombie: pvz_core::enums::ZombieType,
    x: i32,
    y: i32,
) -> Vec<pvz_reanim::DrawCommand> {
    use pvz_core::enums::ZombieType;
    let (draw_type, (dx, dy)) = pvz_ui::almanac::zombie_thumbnail_draw(zombie);
    let mut ox = x as f32 + 1.0 + dx;
    let mut oy = y as f32 - 6.0 + dy;
    // ref: MakeCachedZombieFrame 275-328 -- where the reanimation sits in the
    // 200x210 cache buffer (40,40); the gargantuar sits 20 px lower, the boss
    // uses its own off-screen offset
    let (cache_x, cache_y) = match draw_type {
        ZombieType::ZombieBoss => (-524.0, -88.0),
        ZombieType::ZombieGargantuar => (40.0, 60.0),
        _ => (40.0, 40.0),
    };
    ox += cache_x * 0.5;
    oy += cache_y * 0.5;
    placed_commands(commands, ox, oy, 0.5)
}

/// The chooser screen drawn through the render canvas bridge.
fn draw_chooser_over(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    chooser: &pvz_ui::seed_chooser::SeedChooserScreen,
    draws: &[pvz_ui::seed_chooser::SeedDraw],
    has_imitater: bool,
) {
    // ref: SeedPacket.cpp:277-283 -> Plant::DrawSeedType (4099-4180) -- every
    // card that is not one of the oversized seeds paints the plant's own
    // reanimation, so those portraits are resolved up front into plain
    // command lists (a first load registers the art the sprite table needs)
    let mut portraits: Vec<(pvz_core::enums::SeedType, Vec<pvz_reanim::DrawCommand>)> = Vec::new();
    for draw in draws {
        let pvz_ui::seed_chooser::SeedDraw::Packet {
            seed_type,
            imitater_type,
            ..
        } = *draw
        else {
            continue;
        };
        let seed = if seed_type == pvz_core::enums::SeedType::SeedImitater
            && imitater_type != pvz_core::enums::SeedType::SeedNone
        {
            imitater_type
        } else {
            seed_type
        };
        if seed == pvz_core::enums::SeedType::SeedNone
            || pvz_ui::draw_packet::packet_plants_cel(seed).is_some()
            || !pvz_ui::draw_packet::draws_portrait(seed)
            || portraits.iter().any(|(s, _)| *s == seed)
        {
            continue;
        }
        if let Some(commands) = plant_portrait_commands(store, seed) {
            portraits.push((seed, commands));
        }
    }
    let assets: &AssetStore = store;
    let sprite_of = |id: &str| assets.sprite_of(id);
    let sizes = |id: &str| assets.size_of(id);
    let fonts = |id: &str| assets.font(id);
    // ref: PvzpStringTranslate -- the C++ translates every label it draws and
    // every string the tooltip sets
    let translate = |key: &str| assets.strings().translate(key);
    let metrics = assets;
    let portrait = |seed: pvz_core::enums::SeedType,
                    x: f32,
                    y: f32,
                    scale: f32|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        let (_, commands) = portraits.iter().find(|(s, _)| *s == seed)?;
        Some(placed_commands(commands, x, y, scale))
    };
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    rc.portrait = Some(&portrait);
    pvz_ui::seed_chooser_draw::draw_seed_chooser(
        &mut rc,
        chooser,
        draws,
        has_imitater,
        &translate,
        metrics,
    );
}

/// The Imitater box drawn through the render canvas bridge.
/// // ref: ImitaterDialog::Draw (93-108)
fn draw_imitater_over(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    session: &AppSession,
    dialog: &pvz_ui::imitater_dialog::ImitaterDialog,
) {
    // ref: 104 -- every card is an Imitater packet carrying the copied plant's
    // portrait, so those reanimations resolve first (a first load registers art)
    let mut portraits: Vec<(pvz_core::enums::SeedType, Vec<pvz_reanim::DrawCommand>)> = Vec::new();
    for seed in pvz_ui::imitater_dialog::copyable_seed_types() {
        if !ChooserContext::has_seed_type(session, seed)
            || pvz_ui::draw_packet::packet_plants_cel(seed).is_some()
            || !pvz_ui::draw_packet::draws_portrait(seed)
            || portraits.iter().any(|(s, _)| *s == seed)
        {
            continue;
        }
        if let Some(commands) = plant_portrait_commands(store, seed) {
            portraits.push((seed, commands));
        }
    }
    let assets: &AssetStore = store;
    let sprite_of = |id: &str| assets.sprite_of(id);
    let sizes = |id: &str| assets.size_of(id);
    let fonts = |id: &str| assets.font(id);
    let metrics = assets;
    let portrait = |seed: pvz_core::enums::SeedType,
                    x: f32,
                    y: f32,
                    scale: f32|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        let (_, commands) = portraits.iter().find(|(s, _)| *s == seed)?;
        Some(placed_commands(commands, x, y, scale))
    };
    // ref: 103 -- the gray flag combines "not allowed here" and "not
    // recommended", both of which live on the chooser
    let facts = pvz_ui::imitater_dialog::ImitaterFacts {
        has_seed: Box::new(|seed| ChooserContext::has_seed_type(session, seed)),
        not_allowed: Box::new(|seed| {
            session
                .chooser
                .as_ref()
                .map(|chooser| chooser.seed_not_allowed_to_pick(session, seed))
                .unwrap_or(false)
        }),
        not_recommended: Box::new(|seed| {
            session
                .chooser
                .as_ref()
                .map(|chooser| chooser.seed_not_recommended_to_pick(session, seed))
                .unwrap_or(0)
        }),
    };
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    rc.portrait = Some(&portrait);
    dialog.draw(&mut rc, &facts, metrics);
}

/// The tooltip metrics backed by the decoded bitmap fonts.
/// // ref: ToolTipWidget.cpp:130-154 -- FONT_TINYBOLD for the title,
/// // FONT_PICO129 for the warning and the body lines
impl pvz_ui::tooltip::FontMetrics for AssetStore {
    fn body_char_width(&self, c: char) -> i32 {
        self.font(pvz_ui::tooltip::FONT_BODY)
            .and_then(|font| font.layers.first())
            .and_then(|layer| layer.chars.get(&c).map(|data| data.width))
            .filter(|width| *width > 0)
            .unwrap_or(8)
    }

    fn title_string_width(&self, s: &str) -> i32 {
        self.font(pvz_ui::tooltip::FONT_TITLE)
            .map(|font| font.string_width(s))
            .unwrap_or_else(|| s.chars().count() as i32 * 10)
    }

    fn body_string_width(&self, s: &str) -> i32 {
        self.font(pvz_ui::tooltip::FONT_BODY)
            .map(|font| font.string_width(s))
            .unwrap_or_else(|| s.chars().count() as i32 * 8)
    }

    fn title_ascent(&self) -> i32 {
        self.font(pvz_ui::tooltip::FONT_TITLE)
            .and_then(|font| font.layers.first())
            .map(|layer| layer.ascent)
            .unwrap_or(12)
    }

    fn body_ascent(&self) -> i32 {
        self.font(pvz_ui::tooltip::FONT_BODY)
            .and_then(|font| font.layers.first())
            .map(|layer| layer.ascent)
            .unwrap_or(10)
    }
}

/// One whole-image button at a floating position, with the button colour
/// multiplied in. // ref: g->DrawImageF (563) + SetColorizeImages (359-373)
fn draw_button_at_tinted(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: &pvz_render::Canvas,
    id: &str,
    x: f32,
    y: f32,
    tint: [f32; 3],
) {
    let Some(sprite) = store.sprite_of(id) else {
        return;
    };
    pvz_render::push_image(list, sprite, canvas, x, y, tint, 1.0);
}

/// One cel of IMAGE_SELECTORSCREEN_LEVELNUMBERS. // ref: PvzpDrawImageCelF (651)
fn draw_level_number(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: &pvz_render::Canvas,
    x: f32,
    y: f32,
    cel: i32,
) {
    let Some(sprite) = store.sprite_of("IMAGE_SELECTORSCREEN_LEVELNUMBERS") else {
        return;
    };
    pvz_render::push_image_cel(list, sprite, canvas, x, y, cel, [1.0, 1.0, 1.0], 1.0);
}

/// ref: PvzpDrawStringMatrix (PvzpCommon.cpp:427) -- draw text through a
/// matrix, one glyph per quad, with the glyph origin on the baseline.
fn draw_string_matrix(
    list: &mut RenderList,
    canvas: &pvz_render::Canvas,
    store: &AssetStore,
    matrix: &pvz_reanim::Matrix3,
    text: &str,
    tint: [f32; 3],
) {
    let Some(font) = store.font(pvz_ui::title::FONT_START_BUTTON) else {
        return;
    };
    let Some(layer) = font.layers.first() else {
        return;
    };
    let Some(sprite) = store.sprite_of(&layer.image) else {
        return;
    };
    let mut pen = 0.0f32;
    for ch in text.chars() {
        let Some(data) = layer.chars.get(&ch) else {
            pen += data_width(font, ch);
            continue;
        };
        if let Some(rect) = data.image_rect {
            // ref: ImageFont.cpp:1500-1502 -- the glyph sits on the baseline
            let glyph = pvz_reanim::Matrix3::multiply(
                matrix,
                &pvz_reanim::Matrix3::translation(
                    pen + data.offset[0] as f32,
                    -layer.ascent as f32 + data.offset[1] as f32,
                ),
            );
            let src = [
                (rect[0] as f32, rect[1] as f32),
                ((rect[0] + rect[2]) as f32, (rect[1] + rect[3]) as f32),
            ];
            let quad =
                pvz_render::quad_from_rects([(0.0, 0.0), (rect[2] as f32, rect[3] as f32)], src, {
                    let s = &list.sprites[sprite as usize];
                    (s.width, s.height)
                });
            let quad = pvz_render::Quad {
                corners: quad.corners.map(|(cx, cy)| {
                    let (tx, ty) = glyph.apply(cx, cy);
                    let ndc = canvas.to_ndc(tx, ty);
                    (ndc[0], ndc[1])
                }),
                uv: quad.uv,
            };
            list.push_tinted(sprite, quad, 1.0, tint, pvz_render::DrawMode::Normal);
        }
        pen += data.width as f32;
    }
}

/// The advance of a character the font does not ship (best effort).
fn data_width(font: &pvz_asset::font::ImageFontDef, ch: char) -> f32 {
    font.layers
        .first()
        .and_then(|l| l.chars.get(&ch))
        .map(|d| d.width as f32)
        .unwrap_or(8.0)
}

/// The board backdrop plus the sod roll. // ref: Board.cpp:5850-5901
///
/// The whole board is translated by its `mX` (the intro pans it right off the
/// house, CutScene.cpp:1130-1170), which is why every coordinate below carries
/// `-board.offset_x`. Without it the pan moved the entities but not the art,
/// and the intro looked like a still frame.
fn draw_board(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    background: BackgroundType,
) {
    let board_x = session
        .board
        .as_ref()
        .map(|board| board.offset_x)
        .unwrap_or(0);
    let level = session
        .board
        .as_ref()
        .map(|board| board.base.level)
        .unwrap_or(0);
    // ref: Board::DrawBackdrop (5868-5890) -- the tutorial levels paint the
    // unsodded lawn and roll the sod over it; levels 2/3 and 4 use the other
    // two art combinations. The condition is `IsFirstTimeAdventureMode()`,
    // i.e. *adventure mode* plus an unfinished profile: GAMEMODE_INTRO is not
    // an adventure mode, so the opening cinematic must paint its own pool
    // backdrop instead of the 1-1 dirt strip.
    let first_time = session
        .board
        .as_ref()
        .map(|board| board.is_first_time_adventure_mode(board.finished_adventure))
        .unwrap_or(false);
    let sod_position = session
        .board
        .as_ref()
        .map(|board| board.base.sod_position)
        .unwrap_or(1000);

    // ref: GameObject::BeginDraw (43) -- `g->Translate(mX, mY)`, so the board
    // offset is *added* to every board-space coordinate. The C++ then paints
    // the backdrop at `-BOARD_OFFSET` inside that frame (Board.cpp:5870), which
    // is why the sign below is `-BOARD_OFFSET + mX`.
    // ref: Board::DrawBackdrop (5868-5901) -- a single if/else-if chain, so the
    // tutorial branches *replace* the plain backdrop instead of stacking on top
    // of it. Drawing the full lawn over the unsodded one would hide the sod
    // rolling across it, which is exactly what the player used to see.
    if first_time && level == 1 {
        // ref: 5868-5874 -- the unsodded lawn, then the sod rolling over it
        push_image_at(
            store,
            list,
            canvas,
            "IMAGE_BACKGROUND1UNSODDED",
            -BOARD_OFFSET + board_x,
            0,
        );
        let width = animate_sod(sod_position, 773);
        if width > 0 {
            if let Some(height) = store.size_of("IMAGE_SOD1ROW").map(|(_, h)| h) {
                push_image_rect_at(
                    store,
                    list,
                    canvas,
                    "IMAGE_SOD1ROW",
                    239 - BOARD_OFFSET + board_x,
                    265,
                    [0, 0, width, height as i32],
                );
            }
        }
    } else if first_time && (level == 2 || level == 3) {
        // ref: 5875-5882 -- the unsodded lawn, the already-sodded first row,
        // then the 3-row strip rolling over it
        push_image_at(
            store,
            list,
            canvas,
            "IMAGE_BACKGROUND1UNSODDED",
            -BOARD_OFFSET + board_x,
            0,
        );
        push_image_at(
            store,
            list,
            canvas,
            "IMAGE_SOD1ROW",
            239 - BOARD_OFFSET + board_x,
            265,
        );
        let width = animate_sod(sod_position, 900);
        if width > 0 {
            if let Some(height) = store.size_of("IMAGE_SOD3ROW").map(|(_, h)| h) {
                push_image_rect_at(
                    store,
                    list,
                    canvas,
                    "IMAGE_SOD3ROW",
                    235 - BOARD_OFFSET + board_x,
                    149,
                    [0, 0, width, height as i32],
                );
            }
        }
    } else if first_time && level == 4 {
        // ref: 5883-5890 -- the 3-row strip is in place and the day art rolls
        // in from the left
        push_image_at(
            store,
            list,
            canvas,
            "IMAGE_BACKGROUND1UNSODDED",
            -BOARD_OFFSET + board_x,
            0,
        );
        push_image_at(
            store,
            list,
            canvas,
            "IMAGE_SOD3ROW",
            235 - BOARD_OFFSET + board_x,
            149,
        );
        let width = animate_sod(sod_position, 773);
        if width > 0 {
            let height = store
                .size_of("IMAGE_BACKGROUND1")
                .map(|(_, h)| h as i32)
                .unwrap_or(600);
            push_image_rect_at(
                store,
                list,
                canvas,
                "IMAGE_BACKGROUND1",
                232 - BOARD_OFFSET + board_x,
                0,
                [232, 0, width, height],
            );
        }
    } else if let Some(id) = background_image(background) {
        // ref: 5891-5901 -- every other level paints the plain backdrop
        // ref: 5893-5896 -- the three zen-garden backdrops paint at the origin
        // (no BOARD_OFFSET shift)
        let zen_backdrop = matches!(
            background,
            BackgroundType::BackgroundMushroomGarden
                | BackgroundType::BackgroundGreenhouse
                | BackgroundType::BackgroundZombiquarium
        );
        let x = if zen_backdrop { 0 } else { -BOARD_OFFSET + board_x };
        push_image_at(store, list, canvas, id, x, 0);
    }

    // ref: Board::DrawBackdrop (5903-5906) + DrawHouseDoorBottom (6606-6616) --
    // while a zombie walks into the house the interior overlay opens the door
    // over the closed-door backdrop
    if session.scene == Scene::ZombiesWon {
        if let Some((id, x, y)) = house_door_bottom_image(background) {
            push_image_at(store, list, canvas, id, x + board_x, y);
        }
    }

    // ref: Board::DrawBackdrop (5907-5910) -- StageHasPool paints the animated
    // water over the blank pool hole in the backdrop, before the challenge
    // backdrop and the entities
    if session
        .board
        .as_ref()
        .map(|board| board.stage.has_pool())
        .unwrap_or(false)
    {
        draw_pool_effect(session, store, list, canvas);
    }

    // ref: Board::DrawBackdrop (5919) -> Challenge::DrawBackdrop (2137-2156) --
    // the wall-nut bowling foul line is painted over the lawn, under the
    // entities. Adventure 1-5 is a bowling level, so the original shows this
    // stripe from the moment the board is on screen.
    if session
        .board
        .as_ref()
        .map(|board| board.challenge.show_bowling_line)
        .unwrap_or(false)
    {
        push_image_at(
            store,
            list,
            canvas,
            pvz_ui::board_hud::IMAGE_WALLNUT_BOWLINGSTRIPE,
            pvz_ui::board_hud::BOWLING_STRIPE_X + board_x,
            pvz_ui::board_hud::BOWLING_STRIPE_Y,
        );
    }

    // ref: Board::Draw -- DrawGameObjects paints the entities over the
    // backdrop, under the HUD. Coins deferred from the fog stage are returned
    // so the z-sorted screen-layer pass can paint them above the fog.
    let lifted_coins = draw_board_entities(session, store, list, canvas);
    // ref: Board::DrawUIBottom 7165-7174 -- the greenhouse / aquarium glass
    // light overlay is drawn additively over the entities
    if matches!(
        background,
        BackgroundType::BackgroundGreenhouse | BackgroundType::BackgroundZombiquarium
    ) {
        push_image_additive_at(
            store,
            list,
            canvas,
            "IMAGE_BACKGROUND_GREENHOUSE_OVERLAY",
            0,
            0,
        );
    }

    // ref: CutScene::AnimateBoard (1202-1224 / 1306-1314) -- the sod-roll and
    // Ready-Set-Plant reanimations the intro spawns. They are screen-space
    // overlays, so they take no board offset.
    draw_cutscene_reanims(session, store, list, canvas);

    // The screen layers paint in z order, not in a fixed sequence. This now
    // includes the fog veil (500000) and the end-of-level fade (900000), which
    // used to be painted inside the entity pass and so always sat under the
    // seed bank / particles even when their z said otherwise.
    //
    // // ref: `Board::DrawGameObjects` (6237-6261) -- the seed bank rides
    // `RENDER_ITEM_BOTTOM_UI`, whose z is *live*: `RENDER_LAYER_ABOVE_UI`
    // (800000) during the intro, but `RENDER_LAYER_UI_BOTTOM + 1` (100001) once
    // the level is playing (or the seed chooser is behind us, or the shovel
    // tutorial is running, or `ADVICE_CLICK_TO_CONTINUE` is up). Dave's speech
    // bubble rides `RENDER_ITEM_TOP_UI` = `RENDER_LAYER_UI_TOP` (700000). Most
    // particle systems sit at `RENDER_LAYER_PARTICLE` (307000), but each one
    // actually carries its own `mRenderOrder` -- the plantern's lantern shine
    // is spawned at `RENDER_LAYER_FOG + 1` (500001) so it lights the night
    // fog (Plant.cpp:418). Group the live systems by that order and sort each
    // group with the screen layers, the way the C++ sorts the whole item list
    // (Board.cpp:6285).
    //
    // Painting the bank last unconditionally is what put the strip *over*
    // Dave's bubble: in the bowling level's 2410 "we're going bowling" pitch
    // the level is already playing, so the bank's z drops to 100001 and the
    // original draws Dave on top. The port drew the bank over his line.
    let mut bank_z = session
        .board
        .as_ref()
        .map(|board| bottom_ui_z(session, board))
        .unwrap_or_else(|| {
            pvz_core::board::Board::make_render_order(
                pvz_core::enums::RenderLayer::RenderLayerAboveUi,
                0,
                0,
            )
        });
    // The fog must never paint over the seed bank's cost labels / sun counter.
    // The C++ sort leaves RENDER_ITEM_BOTTOM_UI (100001 while playing) under
    // RENDER_LAYER_FOG (500000); with a wide seed tray the fog's top row then
    // covered the rightmost packets' numbers. On a fog stage keep the bottom UI
    // just above the fog (and still under the coin bank / UI top / screen fade).
    if session
        .board
        .as_ref()
        .is_some_and(|board| board.stage_has_fog())
    {
        bank_z = bank_z.max(pvz_core::enums::RenderLayer::RenderLayerFog as i32 + 1);
    }
    let particle_snapshots = session.particles.snapshots();
    let mut particle_orders: Vec<i32> = particle_snapshots
        .iter()
        .map(|snapshot| snapshot.render_order)
        .collect();
    particle_orders.sort_unstable();
    particle_orders.dedup();
    let mut layers: Vec<(i32, BoardScreenLayer)> = particle_orders
        .into_iter()
        .map(|order| (order, BoardScreenLayer::Particles(order)))
        .collect();
    layers.push((bank_z, BoardScreenLayer::SeedBank));
    layers.push((
        pvz_core::enums::RenderLayer::RenderLayerCoinBank as i32,
        BoardScreenLayer::CoinBank,
    ));
    if session.challenge_mallet.is_some() {
        layers.push((
            pvz_core::enums::RenderLayer::RenderLayerTop as i32,
            BoardScreenLayer::ChallengeMallet,
        ));
    }
    layers.push((
        pvz_core::enums::RenderLayer::RenderLayerUiTop as i32,
        BoardScreenLayer::CrazyDave,
    ));
    // ref: Board.cpp:6275-6278 -- RENDER_ITEM_FOG sits on RENDER_LAYER_FOG
    layers.push((
        pvz_core::enums::RenderLayer::RenderLayerFog as i32,
        BoardScreenLayer::Fog,
    ));
    // ref: Board.cpp:6279-6281 -- RENDER_ITEM_STORM rides RENDER_LAYER_FOG + 3
    // on stormy nights and the Raining Seeds challenge.
    if session.board.as_ref().is_some_and(|board| {
        board.is_stormy_night_level()
            || board.game_mode == pvz_core::enums::GameMode::GamemodeChallengeRainingSeeds
    }) {
        layers.push((
            pvz_core::board::Board::make_render_order(
                pvz_core::enums::RenderLayer::RenderLayerFog,
                0,
                3,
            ),
            BoardScreenLayer::Storm,
        ));
    }
    // Coins (suns, silver/gold, diamonds), falling / usable seed packets and
    // every level-award prop carry a render order above RENDER_LAYER_FOG
    // (CoinBank 600001, FOG+2 500002, ABOVE_UI 800000). On a fog stage they
    // were deferred from the entity pass; replay each at its own z so the fog
    // never hides a collectible the player has to see or click.
    for coin in &lifted_coins {
        layers.push((coin.z, BoardScreenLayer::Coin(*coin)));
    }
    // ref: CutScene.cpp:1308 -- the Ready-Set-Plant banner is added at
    // RENDER_LAYER_SCREEN_FADE (900000), so the fog must not paint over its
    // letters.
    layers.push((
        pvz_core::enums::RenderLayer::RenderLayerScreenFade as i32,
        BoardScreenLayer::ReadySetPlant,
    ));
    // ref: Board.cpp:6261 -- RENDER_ITEM_SCREEN_FADE tops the sorted list
    layers.push((
        pvz_core::enums::RenderLayer::RenderLayerScreenFade as i32,
        BoardScreenLayer::ScreenFade,
    ));
    // stable sort: a particle group at the same z as a UI layer keeps the
    // original order (particles first), like the C++ list insertion.
    layers.sort_by_key(|(z, _)| *z);
    for (_, layer) in layers {
        match layer {
            // ref: Board::DrawGameObjects (6176-6204) -- each particle system
            // sits in the sorted render list at its own mRenderOrder
            BoardScreenLayer::Particles(order) => draw_particles(
                &particle_snapshots,
                order,
                store,
                list,
                canvas,
                board_x,
            ),
            BoardScreenLayer::SeedBank => draw_seed_bank_ui(session, store, list, canvas),
            // ref: Board::DrawGameObjects (6258) -- RENDER_ITEM_COIN_BANK sits
            // on RENDER_LAYER_COIN_BANK, above the seed bank, below Dave
            BoardScreenLayer::CoinBank => draw_coin_bank_ui(session, store, list, canvas),
            BoardScreenLayer::ChallengeMallet => {
                if let Some(entry) = session.challenge_mallet.as_ref() {
                    draw_reanim_entries(std::slice::from_ref(entry), store, list, canvas);
                }
            }
            // ref: Board.cpp:7411-7423 -- mApp->DrawCrazyDave runs from
            // DrawUITop, i.e. RENDER_LAYER_UI_TOP
            BoardScreenLayer::CrazyDave => draw_crazy_dave_over(session, store, list, canvas),
            // ref: Board::DrawFog (7320-7366) via RENDER_ITEM_FOG
            BoardScreenLayer::Fog => {
                if let Some(board) = session.board.as_ref() {
                    draw_fog(board, store, list, canvas);
                }
            }
            // ref: Board.cpp:6472-6473 -- RENDER_ITEM_STORM -> DrawWeather
            BoardScreenLayer::Storm => {
                if let Some(board) = session.board.as_ref() {
                    draw_weather(session, board, store, list, canvas);
                    // ref: Challenge::DrawStormNight (2861-2862) -- the flash
                    // covers the whole screen, so the C++ repaints the bottom
                    // UI (seed bank / shovel) after it. The top-right menu plate
                    // is painted later by draw_board_hud. The lost screen hides
                    // the seed bank (DrawUIBottom 7176-7188).
                    if board.is_stormy_night_level() && session.scene != Scene::ZombiesWon {
                        draw_seed_bank_ui(session, store, list, canvas);
                    }
                }
            }
            // A collectible replayed above the fog at its own Coin render order
            BoardScreenLayer::Coin(item) => {
                if let Some(board) = session.board.as_ref() {
                    draw_entity_items(board, &[item], store, list, canvas, false);
                }
            }
            // ref: CutScene.cpp:1306-1314 -- the Ready-Set-Plant banner
            BoardScreenLayer::ReadySetPlant => {
                draw_ready_set_plant_banner(session, store, list, canvas);
            }
            // ref: Board::DrawFadeOut (7094-7109) via RENDER_ITEM_SCREEN_FADE
            BoardScreenLayer::ScreenFade => {
                if let Some(board) = session.board.as_ref() {
                    draw_screen_fade(board, list, canvas);
                }
            }
        }
    }
}

/// The board-space screen layers whose order follows their z (ref: the global
/// render-list sort at Board.cpp:6285).
#[derive(Clone, Copy, PartialEq, Eq)]
enum BoardScreenLayer {
    /// One group of live particle systems sharing this render order.
    Particles(i32),
    SeedBank,
    CoinBank,
    CrazyDave,
    Fog,
    /// ref: Board.cpp:6279-6281 -- the weather layer at RENDER_LAYER_FOG + 3
    Storm,
    /// One Coin item deferred from the entity pass on a fog stage, painted at
    /// its own render order (always above RENDER_LAYER_FOG).
    Coin(pvz_ui::entity_draw::RenderItem),
    /// ref: CutScene.cpp:1308 -- the Ready-Set-Plant banner at
    /// RENDER_LAYER_SCREEN_FADE
    ReadySetPlant,
    ScreenFade,
    /// ref: Challenge::mReanimChallenge -- the vase-breaker hammer at
    /// RENDER_LAYER_TOP
    ChallengeMallet,
}

/// The live z of `RENDER_ITEM_BOTTOM_UI` -- the seed bank's layer.
///
/// // ref: `Board::DrawGameObjects` (6237-6256) -- `aZPos` is recomputed every
/// frame: a time stop lifts the bottom UI above everything, a playing level
/// (and the post-chooser / shovel-tutorial / click-to-continue states) keeps it
/// at `RENDER_LAYER_UI_BOTTOM + 1`, and the intro otherwise floats it up to
/// `RENDER_LAYER_ABOVE_UI`.
fn bottom_ui_z(session: &AppSession, board: &pvz_core::board::Board) -> i32 {
    use pvz_core::enums::{AdviceType, RenderLayer};
    let playing = matches!(session.scene, Scene::Playing | Scene::ZombiesWon);
    let after_seed_chooser = session
        .cutscene
        .as_ref()
        .map(|cutscene| cutscene.is_after_seed_chooser())
        .unwrap_or(false);
    let in_shovel_tutorial =
        pvz_core::cutscene::Cutscene::is_in_shovel_tutorial(board.base.tutorial_state);
    let click_to_continue = board.base.help_index == AdviceType::AdviceClickToContinue;
    if board.base.time_stop_counter > 0 {
        pvz_core::board::Board::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0)
    } else if playing || after_seed_chooser || in_shovel_tutorial || click_to_continue {
        pvz_core::board::Board::make_render_order(RenderLayer::RenderLayerUiBottom, 0, 1)
    } else {
        pvz_core::board::Board::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0)
    }
}

/// ref: CutScene.cpp:2283 -- the string the intro prints over the logo
const INTRO_PRESENTS: &str = "[INTRO_PRESENTS]";
/// The original's wording, used when the language pack does not carry the key.
const INTRO_PRESENTS_DEFAULT: &str = "PopCap Games presents";
/// ref: CutScene.cpp:2286 -- `FONT_BRIANNETOD32`
const INTRO_PRESENTS_FONT: &str = "FONT_BRIANNETOD32";

/// The opening cinematic's screen-space layer.
/// // ref: `CutScene::DrawIntro` (CutScene.cpp:2265-2310)
///
/// The board under it is the intro's own pool lawn; this adds the black screen
/// the film opens and closes on, the "PopCap Games presents" line, the logo's
/// five-times freeze frame that zooms down to size, and the fade to black
/// before the level starts.
fn draw_intro_over(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(cutscene) = session.cutscene.as_ref() else {
        return;
    };
    let draw = pvz_core::cutscene::IntroDraw::at(cutscene.cutscene_time);
    // ref: 2267 / 2284 / 2297 -- the board is *widget-translated* by its
    // mX/mY (WidgetManager draws every widget inside `Translate(mX, mY)`), so
    // `DrawIntro` subtracting `mBoard->mX` puts the film back in screen
    // space: the black screen, the presents line, the logo and the fade are
    // pinned to the screen and do NOT pan with the lawn.
    // ref: 2244-2252 -- the flash is `PARTICLE_SCREEN_FLASH`, so it is drawn by
    // the particle pass (`draw_particles`) from `particles/ScreenFlash.xml`;
    // nothing is painted here. The old stand-in full-screen wash is gone: it
    // outlived the real system by construction.
    // ref: 2267-2271 -- `SetColor(Black); FillRect(-mX, -mY, BOARD_WIDTH, BOARD_HEIGHT)`
    if draw.black_screen {
        // ref: 2267-2271 -- `FillRect(-mX, -mY, ...)` inside the translated
        // frame means the screen-space rect starts at (0, 0)
        push_solid_screen(list, canvas, 0.0, 0.0, 0.0, 1.0);
    }
    // ref: 2274-2290 -- the presents line, centred at (400, 310) in
    // FONT_BRIANNETOD32
    if draw.presents_alpha > 0 {
        // ref: `PvzpStringTranslate` -- a `[KEY]` marker is looked up and a key
        // the language pack does not carry would otherwise print
        // `<Missing INTRO_PRESENTS>` right across the logo, so the shipped text
        // stands in for it
        let text = pvz_ui::user_dialog::localized(
            &|key: &str| store.strings().translate(key),
            INTRO_PRESENTS,
            INTRO_PRESENTS_DEFAULT,
        );
        let alpha = draw.presents_alpha as f32 / 255.0;
        draw_centered_text(
            store,
            list,
            &canvas,
            INTRO_PRESENTS_FONT,
            &text,
            // ref: 2284 -- `BOARD_WIDTH / 2 - mBoard->mX`, `310 - mBoard->mY`;
            // cancelling the widget translate leaves a fixed screen position
            pvz_core::constants::BOARD_WIDTH as f32 * 0.5,
            310.0,
            [1.0, 1.0, 1.0],
            alpha,
        );
    }
    // ref: 2292-2303 -- the logo: a dark half-transparent plate behind it and
    // IMAGE_PVZ_LOGO scaled around the screen centre
    if draw.show_logo {
        let [scale_x, scale_y] = draw.logo_scale;
        if let Some(sprite) = store.sprite_of(pvz_ui::title::IMAGE_PVZ_LOGO) {
            // ref: 2296-2298 -- `aOffsetX = BOARD_WIDTH / 2 - mBoard->mX`,
            // `aOffsetY = BOARD_HEIGHT / 2 - mBoard->mY`, and the dark plate is
            // `Rect(aOffsetX - BOARD_WIDTH*aCenter, aOffsetY - 75*aScale,
            // BOARD_WIDTH*aScale, 150*aScale)` with `aCenter = aScale * 0.5`:
            // the plate is one board wide, *not* one logo-image wide.
            // cancelling the widget translate leaves the logo at screen centre
            let center_x = pvz_core::constants::BOARD_WIDTH as f32 * 0.5;
            let center_y = pvz_core::constants::BOARD_HEIGHT as f32 * 0.5;
            let half_w = pvz_core::constants::BOARD_WIDTH as f32 * scale_x * 0.5;
            let half_h = 75.0 * scale_y;
            push_solid_quad(
                list,
                &canvas,
                [
                    (center_x - half_w, center_y - half_h),
                    (center_x + half_w, center_y - half_h),
                    (center_x + half_w, center_y + half_h),
                    (center_x - half_w, center_y + half_h),
                ],
                0.0,
                0.0,
                0.0,
                128.0 / 255.0,
            );
            // ref: 2302 -- PvzpDrawImageScaledF(g, IMAGE_PVZ_LOGO,
            // aOffsetX - w*aCenter, aOffsetY - h*aCenter, aScale, aScale): the
            // image is drawn from that top-left corner, so it ends up centred
            // on (aOffsetX, aOffsetY). push_image_cel_center_scaled anchors on
            // the *unscaled* centre, which put the logo a half image down and
            // to the right of the screen centre.
            let (w, h) = {
                let s = &list.sprites[sprite as usize];
                (s.width as f32, s.height as f32)
            };
            pvz_render::push_image_cel_scaled(
                list,
                sprite,
                &canvas,
                center_x - w * scale_x * 0.5,
                center_y - h * scale_y * 0.5,
                0,
                scale_x,
                scale_y,
                [1.0, 1.0, 1.0],
                1.0,
            );
        }
    }
    // ref: 2305-2309
    if draw.fade_alpha > 0 {
        // ref: 2305-2309 -- `FillRect(-mX, -mY, BOARD_WIDTH, BOARD_HEIGHT)`
        push_solid_screen(list, canvas, 0.0, 0.0, 0.0, draw.fade_alpha as f32 / 255.0);
    }
}

/// A full-screen colour fill.
///
/// ref: `g->SetColor + FillRect(-mBoard->mX, -mBoard->mY, BOARD_WIDTH,
/// BOARD_HEIGHT)` -- the board's widget frame is already translated by
/// (mX, mY) and DrawIntro subtracts it back out, so the screen-space rect
/// starts at (0, 0) and covers the whole 800x600 board.
fn push_solid_screen(list: &mut RenderList, canvas: Canvas, r: f32, g: f32, b: f32, alpha: f32) {
    let w = pvz_core::constants::BOARD_WIDTH as f32;
    let h = pvz_core::constants::BOARD_HEIGHT as f32;
    push_solid_quad(
        list,
        &canvas,
        [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
        r,
        g,
        b,
        alpha,
    );
}

/// A flat fill from four canvas-space corners (clockwise from top-left).
fn push_solid_quad(
    list: &mut RenderList,
    canvas: &Canvas,
    corners: [(f32, f32); 4],
    r: f32,
    g: f32,
    b: f32,
    alpha: f32,
) {
    let ndc = |(x, y): (f32, f32)| {
        let c = canvas.to_ndc(x, y);
        (c[0], c[1])
    };
    let quad = pvz_render::Quad {
        corners: [
            ndc(corners[0]),
            ndc(corners[1]),
            ndc(corners[2]),
            ndc(corners[3]),
        ],
        uv: pvz_render::CelUv {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
        },
    };
    list.push_solid(quad, alpha, [r, g, b]);
}

/// Text centred on a canvas x, with `baseline_y` as its *baseline*.
///
/// ref: `PvzpDrawString(..., DS_ALIGN_CENTER)` -- the justification only
/// shifts x by half the string width (`PvzpCommon.cpp:402-405`); the y passed
/// through to `ImageFont::DrawString` is the baseline, since the glyph image
/// lands at `theY - (ascent - offsets)` (`ImageFont.cpp:1497`). The port used
/// to treat the y as a text centre, which lifted the "PopCap Games presents"
/// line half a line-height off the original.
#[allow(clippy::too_many_arguments)]
fn draw_centered_text(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: &Canvas,
    font_id: &str,
    text: &str,
    center_x: f32,
    baseline_y: f32,
    tint: [f32; 3],
    alpha: f32,
) {
    let Some(font) = store.font(font_id) else {
        return;
    };
    let Some(layer) = font.layers.first() else {
        return;
    };
    let Some(sprite) = store.sprite_of(&layer.image) else {
        return;
    };
    let width: f32 = text.chars().map(|ch| data_width(font, ch)).sum();
    let mut pen = center_x - width * 0.5;
    let baseline = baseline_y;
    for ch in text.chars() {
        let Some(data) = layer.chars.get(&ch) else {
            pen += data_width(font, ch);
            continue;
        };
        if let Some(rect) = data.image_rect {
            let x = pen + data.offset[0] as f32;
            let y = baseline - layer.ascent as f32 + data.offset[1] as f32;
            let src = [
                (rect[0] as f32, rect[1] as f32),
                ((rect[0] + rect[2]) as f32, (rect[1] + rect[3]) as f32),
            ];
            let quad = pvz_render::quad_from_rects(
                [(x, y), (x + rect[2] as f32, y + rect[3] as f32)],
                src,
                {
                    let s = &list.sprites[sprite as usize];
                    (s.width, s.height)
                },
            );
            let quad = pvz_render::Quad {
                corners: quad.corners.map(|(cx, cy)| {
                    let ndc = canvas.to_ndc(cx, cy);
                    (ndc[0], ndc[1])
                }),
                uv: quad.uv,
            };
            list.push_tinted(sprite, quad, alpha, tint, pvz_render::DrawMode::Normal);
        }
        pen += data.width as f32;
    }
}

/// Resolve one screen string the way the C++ does: a `[KEY]` marker goes
/// through `PvzpStringTranslate` (and a miss falls back to `default` when one
/// is given), anything else is a `GetString` lookup with the caller's default
/// as the fallback.
///
/// // ref: PvzpStringTranslate (PvzpStringFile.cpp:177-185) +
/// // `SexyAppBase::GetString` (SexyAppBase.cpp:3123-3131)
pub fn screen_string(table: &pvz_asset::StringTable, key: &str, default: &str) -> String {
    if key.starts_with('[') {
        let text = table.translate(key);
        if text.starts_with('<') && !default.is_empty() {
            default.to_string()
        } else {
            text
        }
    } else {
        table.get_string(key, default)
    }
}

/// The award/help screen drawn through the render canvas bridge.
/// // ref: AwardScreen::Draw (AwardScreen.cpp:290-423)
fn draw_award_over(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    // ref: AwardScreen.cpp:274-288 -- the award's big seed packet draws the
    // plant portrait through `Plant::DrawSeedType`; the packet path needs the
    // portrait hook, or the card comes up empty. The commands are resolved
    // before the sprite table is borrowed, exactly like the seed bank does it.
    let mut portraits: Vec<(pvz_core::enums::SeedType, Vec<pvz_reanim::DrawCommand>)> = Vec::new();
    if let Some(seed) = award_seed(session) {
        if let Some(path) =
            pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(seed))
        {
            let mut commands = Vec::new();
            for layer in plant_portrait_layers(seed) {
                let Some(reanim) =
                    store.reanim_mut_with(path, layer, pvz_reanim::ReanimLoopType::Loop, 12.0)
                else {
                    continue;
                };
                commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL));
            }
            if !commands.is_empty() {
                portraits.push((seed, commands));
            }
        }
    }
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let portrait = |seed: pvz_core::enums::SeedType,
                    x: f32,
                    y: f32,
                    scale: f32|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        let (_, commands) = portraits.iter().find(|(s, _)| *s == seed)?;
        // ref: Plant.cpp:280-281 -- the packet scales the portrait by the
        // graphics scale (2x for the award) and offsets it inside the card
        let mut transform = pvz_reanim::Matrix3::identity();
        transform.m00 = scale;
        transform.m11 = scale;
        transform.m02 = x;
        transform.m12 = y;
        Some(
            commands
                .iter()
                .map(|command| {
                    let mut out = command.clone();
                    out.matrix = pvz_reanim::Matrix3::multiply(&transform, &command.matrix);
                    out
                })
                .collect(),
        )
    };
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    rc.portrait = Some(&portrait);
    // ref: PvzpStringTranslate -- the note text and the button labels are
    // localized before they draw (GameButton::SetLabel 284-287)
    let strings = |key: &str, default: &str| screen_string(store.strings(), key, default);
    match session.award.as_ref() {
        Some(screen) => pvz_ui::award::draw_screen(&mut rc, screen, &strings),
        // no screen state yet (a snapshot taken before the door opened): draw
        // the fresh note so the picture is never empty
        None => {
            let level = session.player.as_ref().map(|p| p.level).unwrap_or(1);
            pvz_ui::award::draw_award(
                &mut rc,
                pvz_core::enums::AwardType::AwardHelpZombienote,
                level,
                0,
                &strings,
            )
        }
    }
}

/// The achievement list through the render canvas bridge.
/// // ref: AchievementsWidget::Draw (AchievementsScreen.cpp:108-174)
fn draw_achievements_over(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(screen) = session.achievements.as_ref() else {
        return;
    };
    let earned = session
        .player
        .as_ref()
        .map(|p| p.earned_achievements)
        .unwrap_or([false; pvz_ui::achievements::MAX_ACHIEVEMENTS]);
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    // ref: AchievementsScreen.cpp:152/161 -- `GetString(name, name)` is a raw
    // property lookup, so the bare achievement keys must not go through the
    // `[KEY]` marker parser.
    let strings = |key: &str| store.strings().get_string(key, key);
    pvz_ui::achievements::draw_list(&mut rc, screen, &earned, (0, 0), &strings);
}

/// The zombatar editor through the render canvas bridge.
/// // ref: ZombatarWidget::Draw (ZombatarWidget.cpp:974-994)
fn draw_zombatar_over(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(screen) = session.zombatar.as_ref() else {
        return;
    };
    let heads = session
        .player
        .as_ref()
        .map(|p| p.zombatar_data.clone())
        .unwrap_or_default();
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    // ref: ZombatarWidget.cpp:974-994 -- every label goes through
    // PvzpStringTranslate
    let strings = |key: &str, default: &str| {
        let text = store.strings().translate(key);
        if text == key && !default.is_empty() {
            default.to_string()
        } else {
            text
        }
    };
    pvz_ui::zombatar_screen::draw_zombatar(&mut rc, screen, &heads, &strings);
}

/// Hide every optional zombie part, then re-enable the ones this type uses.
///
/// // ref: `Zombie::SetupReanimLayers` (Zombie.cpp:927-966) + `SetupDoorArms`
/// (908-925). The zombie reanimation ships every accessory as its own track
/// group, so the C++ starts by hiding all of them and turns on exactly what
/// the type wears. Without this a plain zombie draws the cone, the bucket,
/// the screen door and the flag hand all at once.
/// ref: Plant.cpp:454 (the initial hide), 802-804 (a butter shot) and
/// 3290-3294 (the next fire restores the kernel) -- the kernel-pult's
/// butter/kernel render-group swap follows its `STATE_KERNELPULT_BUTTER`.
///
/// Re-applied every frame like the zombie accessory groups: a per-entity
/// reanimation instance survives across frames and states, so the groups have
/// to be written from the current state rather than only on the transition.
pub fn apply_plant_layers(
    reanim: &mut pvz_reanim::Reanimation,
    plant: &pvz_core::plant::Plant,
    available_art: &[&'static str],
) {
    use pvz_reanim::{RENDER_GROUP_HIDDEN, RENDER_GROUP_NORMAL};
    if let Some((hide, show)) = pvz_ui::entity_anim::plant_group_swap(plant) {
        reanim.assign_render_group_to_prefix(hide, RENDER_GROUP_HIDDEN);
        reanim.assign_render_group_to_prefix(show, RENDER_GROUP_NORMAL);
    }
    // ref: Plant::AnimateNuts (3090-3145) -- the nut walls swap in their
    // cracked art below 2/3 and 1/3 of their health. The C++ sets the override
    // once, on the frame the threshold is crossed; the port writes the current
    // stage every frame so a per-entity instance that already carries a
    // previous game's crack cannot stay cracked.
    //
    // An override whose art the pak does not carry would replace the track's
    // own image with a missing sprite and make the wall invisible, so it is
    // only written when the asset store really decoded it.
    if let Some(track) = pvz_ui::entity_anim::plant_damage_track(plant.seed_type) {
        let cracked = pvz_ui::entity_anim::plant_damage_visuals(plant)
            .filter(|(_, image)| available_art.iter().any(|art| art == image))
            .map(|(_, image)| image);
        reanim.set_image_override(track, cracked);
    }
    // ref: ZenGarden::UpdatePlantEffectState (708-722) -- the flower pot's
    // top is overridden with IMAGE_REANIM_POT_TOP_DARK unless the plant is
    // watered, needy or happy.
    if plant.seed_type == pvz_core::enums::SeedType::SeedFlowerpot {
        let dark = plant.zen_pot_top_dark
            && available_art
                .iter()
                .any(|art| *art == "IMAGE_REANIM_POT_TOP_DARK");
        reanim.set_image_override("Pot_top", dark.then_some("IMAGE_REANIM_POT_TOP_DARK"));
    }
}

/// // ref: ReanimatorCache::UpdateReanimationForVariation (ReanimationLawn.cpp:31-80)
/// -- the zen garden's marigold petal colour comes from the potted record's
/// mDrawVariation. The layer variants are handled by
/// `zen_garden_plant_animation`; only the colour is written here.
fn apply_zen_plant_variation(
    reanim: &mut pvz_reanim::Reanimation,
    board: &pvz_core::board::Board,
    plant: &pvz_core::plant::Plant,
) {
    if plant.potted_plant_index < 0 {
        return;
    }
    let Some(potted) = board
        .zen
        .plants
        .get(plant.potted_plant_index as usize)
        .map(|p| p.draw_variation)
    else {
        return;
    };
    let Some(color) = pvz_ui::entity_anim::marigold_variation_color(potted) else {
        return;
    };
    if let Some(index) = reanim.find_track_index("Marigold_petals") {
        if let Some(instance) = reanim.track_instances.get_mut(index) {
            instance.track_color = color;
        }
    }
}

/// Hide every optional zombie part, then re-enable the ones this zombie uses.
///
/// // ref: `Zombie::SetupReanimLayers` (Zombie.cpp:927-966) + `SetupDoorArms`
/// (908-925). The zombie reanimation ships every accessory as its own track
/// group, so the C++ starts by hiding all of them and turns on exactly what
/// the type wears. Without this a plain zombie draws the cone, the bucket,
/// the screen door and the flag hand all at once.
///
/// The damage state rides on the same call: a dropped cone, a dented bucket, a
/// lost head and a lost arm are all render-group / image-override edits in the
/// C++ (DropHelm 7666-7715, TakeHelmDamage 7738-7799, SetupReanimForLostArm
/// 3695-3818, SetupReanimForLostHead 3502-3507), so they are recomputed here
/// from the logic fields every frame.
///
/// `available_art` lists the damage-art ids the asset store really decoded: an
/// override onto a missing sprite would blank the part instead of denting it.
pub fn apply_zombie_layers(
    reanim: &mut pvz_reanim::Reanimation,
    zombie: &pvz_core::zombie::Zombie,
    available_art: &[&'static str],
    on_pool_row: bool,
) {
    use pvz_core::enums::ShieldType;
    use pvz_core::enums::ZombieType as Z;
    use pvz_reanim::{
        RENDER_GROUP_HIDDEN, RENDER_GROUP_NORMAL, RENDER_GROUP_OVER_SHIELD, RENDER_GROUP_SHIELD,
    };

    // The port reuses one reanimation instance per zombie slot (`zombie:{index}`)
    // and keeps it alive across zombies and levels, while the C++ builds a fresh
    // Reanimation for every zombie so every track starts in the normal group with
    // no image override. Everything the previous occupant wrote on the shared
    // instance -- a hidden head from SetupReanimForLostHead (3502-3507), a hidden
    // hair or accessory, a damaged-art override -- has to be cleared before this
    // frame's layer pass. Without it a slot that once held a headless zombie draws
    // the next zombie with no head at all.
    for instance in &mut reanim.track_instances {
        instance.render_group = RENDER_GROUP_NORMAL;
        instance.image_override = None;
    }

    // ref: 929-936 -- the blanket hide
    for prefix in [
        "anim_cone",
        "anim_bucket",
        "anim_screendoor",
        "Zombie_flaghand",
        "Zombie_duckytube",
        "anim_tongue",
        "Zombie_mustache",
    ] {
        reanim.assign_render_group_to_prefix(prefix, RENDER_GROUP_HIDDEN);
    }
    setup_door_arms(reanim, false);

    // ref: Zombie::SetupWaterTrack (Zombie.cpp:10699-10706) -- the white-water
    // tracks ignore the colour overrides (chill / white flash) and the clip
    // rect; the dolphin rider and the snorkel set them up in ZombieInitialize
    // (409-410 / 490-491), the plain pool walker in LoadPlainZombieReanim (1029-1030).
    for (index, track) in reanim.definition.tracks.iter().enumerate() {
        let name = track.name.to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "zombie_whitewater"
                | "zombie_whitewater2"
                | "zombie_snorkle_whitewater"
                | "zombie_snorkle_whitewater2"
                | "zombie_dolphinrider_whitewater"
                | "zombie_dolphinrider_dolphininwater"
        ) {
            if let Some(instance) = reanim.track_instances.get_mut(index) {
                instance.ignore_extra_additive_color = true;
                instance.ignore_color_override = true;
                instance.ignore_clip_rect = true;
            }
        }
    }

    // ref: 938-947 -- the cone and the pail cover the hair. A dropped cone is
    // handled by the damage visuals below (DropHelm hides the accessory and
    // shows the hair again).
    match zombie.zombie_type {
        Z::ZombieTrafficCone => {
            reanim.assign_render_group_to_prefix("anim_cone", RENDER_GROUP_NORMAL);
            reanim.assign_render_group_to_prefix("anim_hair", RENDER_GROUP_HIDDEN);
        }
        Z::ZombiePail => {
            reanim.assign_render_group_to_prefix("anim_bucket", RENDER_GROUP_NORMAL);
            reanim.assign_render_group_to_prefix("anim_hair", RENDER_GROUP_HIDDEN);
        }
        Z::ZombieDoor => {
            let holding = zombie.shield_type == ShieldType::ShieldtypeDoor;
            // ref: DropShield + DetachShield (8844-8847) -- the door zombie
            // drops back to its ordinary arms once the door is gone
            setup_door_arms(reanim, holding);
            if holding {
                // ref: AttachShield (8815-8836) -- the door itself rides the
                // shield group and its carrying arm the over-shield group
                reanim.assign_render_group_to_prefix(
                    "Zombie_outerarm_screendoor",
                    RENDER_GROUP_OVER_SHIELD,
                );
                reanim.assign_render_group_to_track("anim_screendoor", RENDER_GROUP_SHIELD);
            }
        }
        Z::ZombieNewspaper => {
            if zombie.shield_type == ShieldType::ShieldtypeNewspaper {
                // ref: AttachShield (8821-8836) -- the paper sheet and the hands
                // holding it ride the shield groups; the page is drawn over the
                // body instead of being hidden.
                reanim
                    .assign_render_group_to_prefix("Zombie_paper_hands", RENDER_GROUP_OVER_SHIELD);
                reanim.assign_render_group_to_track("Zombie_paper_paper", RENDER_GROUP_SHIELD);
            } else {
                // ref: DetachShield (8848-8851) + ZombieInitialize (952-955) --
                // paper gone: the hands go back to the body's group and the
                // torn sheet stays hidden.
                reanim.assign_render_group_to_prefix("Zombie_paper_hands", RENDER_GROUP_NORMAL);
                reanim.assign_render_group_to_prefix("Zombie_paper_paper", RENDER_GROUP_HIDDEN);
            }
        }
        Z::ZombieLadder => {
            if zombie.shield_type == ShieldType::ShieldtypeLadder {
                // ref: AttachShield (8826-8836) -- the carried ladder is the
                // shield; the carrying outer arm draws over it.
                reanim.assign_render_group_to_prefix("Zombie_outerarm", RENDER_GROUP_OVER_SHIELD);
                reanim.assign_render_group_to_track("Zombie_ladder_1", RENDER_GROUP_SHIELD);
            } else {
                // ref: DetachShield (8852-8870) -- the placed ladder is no
                // longer attached; the arm returns to the normal group.
                reanim.assign_render_group_to_prefix("Zombie_outerarm", RENDER_GROUP_NORMAL);
                reanim.assign_render_group_to_prefix("Zombie_ladder_1", RENDER_GROUP_HIDDEN);
            }
        }
        Z::ZombieFlag => {
            reanim.assign_render_group_to_prefix("anim_innerarm", RENDER_GROUP_HIDDEN);
            reanim.assign_render_group_to_track("Zombie_flaghand", RENDER_GROUP_NORMAL);
            reanim.assign_render_group_to_track("Zombie_innerarm_screendoor", RENDER_GROUP_NORMAL);
        }
        Z::ZombieDuckyTube => {}
        Z::ZombiePolevaulter => {
            // ref: DropPole (Zombie.cpp:3478-3486) -- once the pole is used the
            // inner arm, the hand and the pole itself disappear (the C++ hides
            // them when the vault starts, 1736 sets mHasObject = false)
            if !zombie.has_object {
                for prefix in [
                    "Zombie_polevaulter_innerarm",
                    "Zombie_polevaulter_innerhand",
                    "Zombie_polevaulter_pole",
                ] {
                    reanim.assign_render_group_to_prefix(prefix, RENDER_GROUP_HIDDEN);
                }
            }
        }
        _ => {}
    }

    // ref: Zombie::LoadPlainZombieReanim (Zombie.cpp:1023-1030) -- every plain
    // zombie standing on a pool row wears the ducky tube (mPlantRow == POOL,
    // except the cut-scene prop wave), not just the dedicated DUCKY_TUBE type
    // (which is mostly a preview type). Without this the ordinary pool-row
    // walker kept the blanket-hidden tube group and walked on water bare.
    let plain_zombie = matches!(
        zombie.zombie_type,
        Z::ZombieNormal
            | Z::ZombieFlag
            | Z::ZombieTrafficCone
            | Z::ZombiePail
            | Z::ZombieDoor
            | Z::ZombieDuckyTube
            | Z::ZombiePeaHead
            | Z::ZombieWallnutHead
            | Z::ZombieJalapenoHead
            | Z::ZombieGatlingHead
            | Z::ZombieSquashHead
            | Z::ZombieTallnutHead
    );
    if zombie.zombie_type == Z::ZombieDuckyTube || (on_pool_row && plain_zombie) {
        reanim.assign_render_group_to_prefix("Zombie_duckytube", RENDER_GROUP_NORMAL);
    }

    // the damage art: the cracked accessory, the lost head and the lost arm
    let visuals = pvz_ui::entity_anim::zombie_damage_visuals(zombie);
    // the "show" list first: a headless zombie both shows its hair again (the
    // cone dropped) and hides it (there is no head to wear it), and the hide
    // has to win.
    for prefix in &visuals.shown {
        reanim.assign_render_group_to_prefix(prefix, RENDER_GROUP_NORMAL);
    }
    for prefix in &visuals.hidden {
        reanim.assign_render_group_to_prefix(prefix, RENDER_GROUP_HIDDEN);
    }
    for (track, image) in &visuals.overrides {
        let art = if available_art.iter().any(|a| a == image) {
            Some(*image)
        } else {
            None
        };
        reanim.set_image_override(track, art);
    }
    // ref: ZombieInitialize (881-884) -- `if (mVariant)
    // ReanimShowPrefix("anim_tongue", RENDER_GROUP_NORMAL)`. The blanket hide
    // above keeps the tongue off every other zombie; a headless body has no
    // tongue to show (SetupReanimForLostHead 3506 hides it as well).
    if zombie.variant && zombie.has_head {
        reanim.assign_render_group_to_prefix("anim_tongue", RENDER_GROUP_NORMAL);
    }
}

/// ref: `Zombie::SetupDoorArms` (Zombie.cpp:908-925) -- the screen-door zombie
/// swaps its normal arms for the ones holding the door.
fn setup_door_arms(reanim: &mut pvz_reanim::Reanimation, show_door: bool) {
    use pvz_reanim::{RENDER_GROUP_HIDDEN, RENDER_GROUP_NORMAL};
    let (arm_group, door_group) = if show_door {
        (RENDER_GROUP_HIDDEN, RENDER_GROUP_NORMAL)
    } else {
        (RENDER_GROUP_NORMAL, RENDER_GROUP_HIDDEN)
    };
    for prefix in [
        "Zombie_outerarm_hand",
        "Zombie_outerarm_lower",
        "Zombie_outerarm_upper",
        "anim_innerarm",
    ] {
        reanim.assign_render_group_to_prefix(prefix, arm_group);
    }
    for prefix in [
        "Zombie_outerarm_screendoor",
        "Zombie_innerarm_screendoor",
        "Zombie_innerarm_screendoor_hand",
    ] {
        reanim.assign_render_group_to_prefix(prefix, door_group);
    }
}

/// The board's entities, in the C++ z-order.
///
/// `pvz-ui::entity_draw` collects and sorts the render items (the clean-room
/// `Board::DrawGameObjects`); this function resolves each item to a reanimation
/// path + position and appends the quads. Entities draw in board space, so the
/// board offset is subtracted here exactly as the backdrop does it.
/// ref: Projectile::Draw (Projectile.cpp:975-1071) -- most projectiles are
/// drawn as a **static sprite cel**, not a reanimation; only the cobbig
/// (and the fireball, which is a particle) has no static image. `placement_for`
/// resolves the cobbig to a reanimation; everything else that returns a static
/// id is painted directly here.
fn projectile_static_image(t: pvz_core::enums::ProjectileType) -> Option<&'static str> {
    use pvz_core::enums::ProjectileType::*;
    match t {
        ProjectilePea | ProjectileZombiePea => Some("IMAGE_PROJECTILEPEA"),
        ProjectileSnowpea => Some("IMAGE_PROJECTILESNOWPEA"),
        ProjectileSpike => Some("IMAGE_PROJECTILECACTUS"),
        ProjectileStar => Some("IMAGE_PROJECTILE_STAR"),
        ProjectilePuff => Some("IMAGE_PUFFSHROOM_PUFF1"),
        ProjectileBasketball => Some("IMAGE_REANIM_ZOMBIE_CATAPULT_BASKETBALL"),
        ProjectileCabbage => Some("IMAGE_REANIM_CABBAGEPULT_CABBAGE"),
        ProjectileKernel => Some("IMAGE_REANIM_CORNPULT_KERNAL"),
        ProjectileButter => Some("IMAGE_REANIM_CORNPULT_BUTTER"),
        ProjectileMelon => Some("IMAGE_REANIM_MELONPULT_MELON"),
        ProjectileWintermelon => Some("IMAGE_REANIM_WINTERMELON_PROJECTILE"),
        ProjectileFireball | ProjectileCobbig => None,
    }
}
/// Draw one level-award coin. // ref: Coin::Draw (Coin.cpp:799-1004)
///
/// The award is the clickable object that ends a won level, so it has to be
/// visible: the port used to skip it entirely because it is not a reanimation.
/// ref: `GridItem::DrawCrater` (GridItem.cpp:240-312) -- the doom shroom's
/// crater: a static image cel 8 px left / 40 px below the grid origin. The
/// image and cel column depend on pool/night/roof and the fade
/// (`counter < 9000`); a counter under 25 fades the alpha out linearly.
fn draw_crater(
    board: &pvz_core::board::Board,
    item: &pvz_core::grid_item::GridItem,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    use pvz_core::enums::PvzpCurves;
    let mut x = board.grid_to_pixel_x(item.grid_x) as f32 - 8.0;
    let mut y = board.grid_to_pixel_y(item.grid_x, item.grid_y) as f32 + 40.0;
    let mut alpha = 1.0f32;
    if item.grid_item_counter < 25 {
        let a = pvz_core::curve::animate_curve(
            25,
            0,
            item.grid_item_counter,
            255,
            0,
            PvzpCurves::CurveLinear,
        );
        alpha = a as f32 / 255.0;
    }
    let fading = item.grid_item_counter < 9000;
    let mut image = "IMAGE_CRATER";
    let mut cel_col = 0;
    if board.is_pool_square(item.grid_x, item.grid_y) {
        image = if board.stage.is_night {
            "IMAGE_CRATER_WATER_NIGHT"
        } else {
            "IMAGE_CRATER_WATER_DAY"
        };
        if fading {
            cel_col = 1;
        }
        // ref: 272-275 -- the water crater sways, period 200 frames
        const CRATER_ANIM_PERIOD: i32 = 200;
        let a_pos = item.grid_y as f32 * std::f32::consts::PI
            + item.grid_x as f32 * std::f32::consts::PI * 0.25;
        let a_time = (board.base.main_counter as i32).rem_euclid(CRATER_ANIM_PERIOD) as f32
            * (std::f32::consts::PI * 2.0 / CRATER_ANIM_PERIOD as f32);
        y += (a_pos + a_time).sin() * 2.0;
    } else if board.stage.has_roof {
        if item.grid_x < 5 {
            image = "IMAGE_CRATER_ROOF_LEFT";
            x += 16.0;
            y -= 16.0;
        } else {
            image = "IMAGE_CRATER_ROOF_CENTER";
            x += 18.0;
            y -= 9.0;
        }
        if fading {
            cel_col = 1;
        }
    } else if board.stage.is_night {
        cel_col = 1;
        if fading {
            image = "IMAGE_CRATER_FADING";
        }
    } else if fading {
        image = "IMAGE_CRATER_FADING";
    }
    let Some(sprite) = store.ensure_resolved(image) else {
        return;
    };
    pvz_render::push_image_cel(
        list,
        sprite,
        &canvas,
        x + board.offset_x as f32,
        y,
        cel_col,
        [1.0, 1.0, 1.0],
        alpha,
    );
}

/// ref: GridItem::DrawScaryPot (GridItem.cpp:314-400) -- the vase-breaker
/// pot: shadow, optional see-through body + payload, the pot cel for the
/// question/leaf/zombie hint, and the additive highlight when hovered.
fn draw_scary_pot(
    board: &pvz_core::board::Board,
    item: &pvz_core::grid_item::GridItem,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    use pvz_core::enums::{GridItemState, PvzpCurves};
    let image_col = match item.grid_item_state {
        GridItemState::GriditemStateScaryPotLeaf => 1,
        GridItemState::GriditemStateScaryPotZombie => 2,
        _ => 0,
    };
    let x = board.grid_to_pixel_x(item.grid_x) as f32 - 5.0 + board.offset_x as f32;
    let y = board.grid_to_pixel_y(item.grid_x, item.grid_y) as f32 - 15.0;
    if let Some(shadow) = store.ensure_resolved("IMAGE_PLANTSHADOW2") {
        pvz_render::push_image_cel_center_scaled(
            list,
            shadow,
            &canvas,
            x - 5.0,
            y + 72.0,
            0,
            1.3,
            1.3,
            [1.0, 1.0, 1.0],
            1.0,
        );
    }
    let Some(pot) = store.ensure_resolved("IMAGE_SCARY_POT") else {
        return;
    };
    let cols = list
        .sprites
        .get(pot as usize)
        .map(|sprite| sprite.cols as i32)
        .unwrap_or(1);
    let alpha = if item.transparent_counter > 0 {
        let a = pvz_core::curve::animate_curve(
            0,
            50,
            item.transparent_counter,
            255,
            58,
            PvzpCurves::CurveLinear,
        );
        a as f32 / 255.0
    } else {
        1.0
    };
    if item.transparent_counter > 0 {
        // the open back half of the pot is drawn first, behind the contents
        pvz_render::push_image_cel(
            list,
            pot,
            &canvas,
            x,
            y,
            image_col,
            [1.0, 1.0, 1.0],
            1.0,
        );
    }
    pvz_render::push_image_cel(
        list,
        pot,
        &canvas,
        x,
        y,
        cols + image_col,
        [1.0, 1.0, 1.0],
        alpha,
    );
    if item.highlighted {
        let highlight_alpha = if item.transparent_counter > 0 {
            alpha
        } else {
            196.0 / 255.0
        };
        push_image_cel_additive(
            list,
            pot,
            &canvas,
            x,
            y,
            cols + image_col,
            [1.0, 1.0, 1.0],
            highlight_alpha,
        );
    }
}

fn push_image_cel_additive(
    list: &mut RenderList,
    sprite: u32,
    canvas: &Canvas,
    x: f32,
    y: f32,
    cel: i32,
    tint: [f32; 3],
    alpha: f32,
) {
    let (dest, src, texture) = {
        let s = &list.sprites[sprite as usize];
        let Some(uv) = s.cel_uv(cel) else {
            return;
        };
        let (cw, ch) = s.cel_size();
        (
            [(x, y), (x + cw, y + ch)],
            [
                (uv.u0 * s.width as f32, uv.v0 * s.height as f32),
                (uv.u1 * s.width as f32, uv.v1 * s.height as f32),
            ],
            (s.width, s.height),
        )
    };
    let quad = pvz_render::quad_from_rects(dest, src, texture);
    let quad = pvz_render::Quad {
        corners: quad.corners.map(|(px, py)| {
            let ndc = canvas.to_ndc(px, py);
            (ndc[0], ndc[1])
        }),
        uv: quad.uv,
    };
    list.push_tinted(sprite, quad, alpha, tint, pvz_render::DrawMode::Additive);
}

/// ref: GridItem::DrawGraveStone (GridItem.cpp:157-199) -- draws a
/// gravestone from the two tombstone image sheets: the stone cel clipped to
/// its current rise height, then the dirt mound in front.
fn draw_grave_stone(
    board: &pvz_core::board::Board,
    item: &pvz_core::grid_item::GridItem,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(sprite) = store.ensure_resolved("IMAGE_TOMBSTONES") else {
        return;
    };
    let Some(mound_sprite) = store.ensure_resolved("IMAGE_TOMBSTONE_MOUNDS") else {
        return;
    };
    let (cel_width, cel_height) = {
        let Some(s) = list.sprites.get(sprite as usize) else {
            return;
        };
        let (w, h) = s.cel_size();
        (w as i32, h as i32)
    };
    let Some(draw) = pvz_ui::entity_draw::grave_stone_draw(board, item, cel_width, cel_height)
    else {
        return;
    };
    let ox = board.offset_x as f32;
    let tint = [1.0, 1.0, 1.0];
    let (sx, sy) = draw.stone_xy();
    pvz_render::push_image_rect(
        list,
        sprite,
        &canvas,
        sx as f32 + ox,
        sy as f32,
        draw.stone_src(),
        tint,
        1.0,
    );
    let (mx, my) = draw.mound_xy();
    pvz_render::push_image_rect(
        list,
        mound_sprite,
        &canvas,
        mx as f32 + ox,
        my as f32,
        draw.mound_src(),
        tint,
        1.0,
    );
}
fn draw_coin_award(
    board: &pvz_core::board::Board,
    coin: &pvz_core::coin::Coin,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    use pvz_ui::entity_draw::CoinVisual;

    // ref: 844-848 -- every uncollected level award flashes
    let grayness = if coin.is_being_collected {
        255
    } else if coin.coin_type == pvz_core::enums::CoinType::CoinUsableSeedPacket {
        // ref: Coin.cpp:983-988 -- a usable packet near its disappear time
        // blinks between 255 and 192
        let time = if board.is_scary_potter_level() || board.is_slot_machine_level() {
            1500
        } else {
            750
        };
        if coin.disappear_counter > time - 300 && coin.disappear_counter % 60 < 30 {
            192
        } else {
            255
        }
    } else {
        flashing_grayness(coin.coin_age as u32, 75)
    };
    let base_x = coin.pos_x + board.offset_x as f32;
    let base_y = coin.pos_y;

    match pvz_ui::entity_draw::coin_visual(coin) {
        CoinVisual::Reanim => {}
        CoinVisual::Sprite {
            image,
            cel,
            scale,
            dx,
            dy,
        } => {
            let Some(sprite) = store.sprite_of(image) else {
                return;
            };
            let (uv, cel_w, cel_h, tex_w, tex_h) = {
                let Some(s) = list.sprites.get(sprite as usize) else {
                    return;
                };
                let Some(uv) = s.cel_uv(cel) else {
                    return;
                };
                let (cel_w, cel_h) = s.cel_size();
                (uv, cel_w, cel_h, s.width as f32, s.height as f32)
            };
            // ref: PvzpDrawImageCelCenterScaledF -- centred on the coin
            let draw_scale = scale * coin.scale;
            let dw = cel_w * draw_scale;
            let dh = cel_h * draw_scale;
            let cx = base_x + dx;
            let cy = base_y + dy;
            let dest = [
                (cx - dw * 0.5, cy - dh * 0.5),
                (cx + dw * 0.5, cy + dh * 0.5),
            ];
            let src = [
                (uv.u0 * tex_w, uv.v0 * tex_h),
                (uv.u1 * tex_w, uv.v1 * tex_h),
            ];
            let quad = pvz_render::quad_from_rects(dest, src, (tex_w as u32, tex_h as u32));
            let quad = pvz_render::Quad {
                corners: quad.corners.map(|(px, py)| {
                    let ndc = canvas.to_ndc(px, py);
                    (ndc[0], ndc[1])
                }),
                uv: quad.uv,
            };
            let tint = [
                grayness as f32 / 255.0,
                grayness as f32 / 255.0,
                grayness as f32 / 255.0,
            ];
            list.push_tinted(sprite, quad, 1.0, tint, pvz_render::DrawMode::Normal);
        }
        CoinVisual::SeedPacket => {
            // ref: 878-885 -- the packet is drawn by DrawSeedPacket itself
            let seed = if coin.coin_type == pvz_core::enums::CoinType::CoinUsableSeedPacket
                && coin.usable_seed_type != pvz_core::enums::SeedType::SeedNone
            {
                coin.usable_seed_type
            } else {
                let Some(seed) = level_award_seed(board) else {
                    return;
                };
                seed
            };
            if seed == pvz_core::enums::SeedType::SeedNone {
                return;
            }
            let mut portraits: Vec<(pvz_core::enums::SeedType, Vec<pvz_reanim::DrawCommand>)> =
                Vec::new();
            if let Some(path) =
                pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(seed))
            {
                let mut commands = Vec::new();
                for layer in plant_portrait_layers(seed) {
                    let Some(reanim) =
                        store.reanim_mut_with(path, layer, pvz_reanim::ReanimLoopType::Loop, 12.0)
                    else {
                        continue;
                    };
                    commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL));
                }
                if !commands.is_empty() {
                    portraits.push((seed, commands));
                }
            }
            let sprite_of = |id: &str| store.sprite_of(id);
            let sizes = |id: &str| store.size_of(id);
            let fonts = |id: &str| store.font(id);
            let portrait = |seed: pvz_core::enums::SeedType,
                            x: f32,
                            y: f32,
                            scale: f32|
             -> Option<Vec<pvz_reanim::DrawCommand>> {
                let (_, commands) = portraits.iter().find(|(s, _)| *s == seed)?;
                let mut transform = pvz_reanim::Matrix3::identity();
                transform.m00 = scale;
                transform.m11 = scale;
                transform.m02 = x;
                transform.m12 = y;
                Some(
                    commands
                        .iter()
                        .map(|command| {
                            let mut out = command.clone();
                            out.matrix = pvz_reanim::Matrix3::multiply(&transform, &command.matrix);
                            out
                        })
                        .collect(),
                )
            };
            let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
            rc.portrait = Some(&portrait);
            pvz_ui::draw_packet::draw_seed_packet(
                &mut rc,
                base_x,
                base_y,
                seed,
                pvz_core::enums::SeedType::SeedNone,
                0.0,
                grayness,
                coin.coin_type != pvz_core::enums::CoinType::CoinUsableSeedPacket,
                1.0,
            );
        }
    }
}

/// Load the plant reanimation the level's reward packet draws.
///
/// // ref: `Coin::GetFinalSeedPacketType` (789-797) -- a first-time adventure
/// level's award packet is `GetAwardSeedForLevel(mLevel)`. The packet is the
/// thing the player must click to end the level, so its portrait has to be
/// registered before the sprite table is copied.
fn preload_level_award_seed(session: &AppSession, store: &mut AssetStore) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    let Some(seed) = level_award_seed(board) else {
        return;
    };
    if !pvz_ui::draw_packet::draws_portrait(seed) {
        return;
    }
    if let Some(path) =
        pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(seed))
    {
        let _ = store.reanim_mut(path);
    }
}

/// The seed a first-time adventure level's reward packet shows.
/// // ref: Coin::GetFinalSeedPacketType (789-797)
fn level_award_seed(board: &pvz_core::board::Board) -> Option<pvz_core::enums::SeedType> {
    if !board.first_time_adventure || board.base.level > 50 {
        return None;
    }
    let index = pvz_core::board::Board::award_seed_for_level(board.base.level);
    pvz_core::enums::SeedType::try_from(index).ok()
}

/// The flashing grey tint an uncollected award draws with.
/// // ref: GetFlashingColor (PvzpCommon.cpp:969-977)
fn flashing_grayness(counter: u32, flash_time: u32) -> i32 {
    let flash_time = flash_time.max(2);
    let age = (counter % flash_time) as i32;
    let half = (flash_time / 2) as i32;
    (200 * (half - age).abs() / half + 55).clamp(0, 255)
}

/// The fallback animation: a plain idle loop.
fn idle_body_animation() -> pvz_ui::entity_anim::BodyAnimation {
    pvz_ui::entity_anim::BodyAnimation {
        layer: "anim_idle",
        loop_type: pvz_ui::entity_anim::BodyLoop::Loop,
        rate: Some(12.0),
    }
}

/// The playback rate that makes a walk layer cover the ground it travels.
///
/// // ref: `Zombie::UpdateAnimSpeed` (Zombie.cpp:6683-6693): the C++ measures
/// the `_ground` track's total X displacement across the layer's frame span
/// and converts the zombie's speed into frames per tick:
///
///   rate = speed * frameCount / groundDistance * 47
///
/// The 47 is the conversion constant the C++ uses (it is the same for every
/// walking zombie). Returns `None` when the layer has no ground track, so the
/// caller keeps its default rate.
fn ground_track_rate(reanim: &pvz_reanim::Reanimation, layer: &str, speed: f32) -> Option<f32> {
    if speed <= 0.0 {
        return None;
    }
    let (start, count) = reanim.frames_for_layer(layer);
    if count <= 1 || start < 0 {
        return None;
    }
    let index = reanim.find_track_index("_ground")?;
    let track = reanim.definition.tracks.get(index)?;
    let first = track.transforms.get(start as usize)?.trans_x;
    let last = track.transforms.get((start + count - 1) as usize)?.trans_x;
    let distance = last - first;
    if distance.abs() < 1e-6 {
        return None;
    }
    Some(speed * count as f32 / distance.abs() * 47.0)
}

/// The matrix a particle cel is painted under: the particle position, its
/// spin/scale and the half-cel shift that puts the rotation pivot at the
/// cel's centre.
///
/// // ref: `PvzpScaleRotateTransformMatrix` (PvzpCommon.cpp:617-628) +
/// `AddTriangle` (EffectSystem.cpp:415-442).
fn particle_cel_matrix(
    command: &pvz_particle::DrawCommand,
    cel: (f32, f32),
    x: f32,
    y: f32,
) -> pvz_reanim::Matrix3 {
    // `sin_cos` yields (sin, cos); taking it the other way round built
    // [[sin, cos], [-cos, sin]] instead of the C++'s
    // [[cos, sin], [-sin, cos]], so every particle with a zero spin was
    // painted a quarter turn off -- the potato mine's `Mashed` cel and the
    // `SPUDOW` text of its blast both lay on their side.
    let (sin, cos) = command.rotation.sin_cos();
    let transform = pvz_reanim::Matrix3 {
        m00: cos * command.scale_x,
        m10: -sin * command.scale_x,
        m20: 0.0,
        m01: sin * command.scale_y,
        m11: cos * command.scale_y,
        m21: 0.0,
        m02: x,
        m12: y,
        m22: 1.0,
    };
    let centre = pvz_reanim::Matrix3::translation(-cel.0 / 2.0, -cel.1 / 2.0);
    pvz_reanim::Matrix3::multiply(&transform, &centre)
}

/// The end-of-level veil. // ref: Board::DrawFadeOut (7094-7109)
///
/// The board's fade counter runs down from 600 (500 on a flag level); the last
/// 200 ticks ramp the veil from transparent to opaque. A flag level fades to
/// black, every other level to white -- that is the flash the player sees
/// before the award note opens.
/// The live particle systems, painted in render order.
///
/// // ref: `Board::DrawGameObjects` (Board.cpp:6176-6204) -- particles ride the
/// `RENDER_ITEM_PARTICLE` list item, sorted by their `mRenderOrder`, and
/// `PvzpParticleSystem::Draw` (PvzpParticle.cpp:1069-1073) walks the emitters.
/// The commands are already screen-space: the C++ adds `g->mTransX/mTransY`
/// inside `DrawParticle` (1055-1057), and the board offset is the same value.
fn draw_particles(
    snapshots: &[pvz_particle::ParticleSnapshot],
    render_order: i32,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    board_offset_x: i32,
) {
    for snapshot in snapshots
        .iter()
        .filter(|snapshot| snapshot.render_order == render_order)
    {
        for command in &snapshot.commands {
            match command.kind {
                // ref: 1012-1021 -- the full-screen flash is a flat fill
                pvz_particle::DrawKind::FullScreen => {
                    let (w, h) = (canvas.width, canvas.height);
                    push_solid_quad(
                        list,
                        &canvas,
                        [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
                        command.tint[0],
                        command.tint[1],
                        command.tint[2],
                        command.alpha,
                    );
                }
                // ref: 1022-1033 -- the cel under a scale/rotate matrix
                pvz_particle::DrawKind::ImageCel => {
                    let Some(sprite) = store.sprite_of(command.image) else {
                        continue;
                    };
                    let x = command.x + board_offset_x as f32;
                    let y = command.y;
                    let sprite_ref = &list.sprites[sprite as usize];
                    let Some(uv) = sprite_ref.cel_uv(command.cel) else {
                        continue;
                    };
                    let (cel_w, cel_h) = sprite_ref.cel_size();
                    // ref: RenderParticle (PvzpParticle.cpp:960-1037) +
                    // PvzpScaleRotateTransformMatrix (PvzpCommon.cpp:617-628) +
                    // AddTriangle (EffectSystem.cpp:415-442): the quad's local
                    // corners start at (-celW/2, -celH/2), so the particle
                    // position is the **centre** of the cel and the rotation /
                    // scale pivot there. Anchoring the cel at its top-left and
                    // dropping the rotation shifted every particle half a cel
                    // right/down and kept the plantern's lantern shine from
                    // orbiting the lamp.
                    let matrix = particle_cel_matrix(command, (cel_w, cel_h), x, y);
                    let quad = pvz_render::quad_from_matrix(&matrix, (cel_w, cel_h), uv);
                    let quad = pvz_render::Quad {
                        corners: quad.corners.map(|(cx, cy)| {
                            let ndc = canvas.to_ndc(cx, cy);
                            (ndc[0], ndc[1])
                        }),
                        uv: quad.uv,
                    };
                    let draw_mode = if command.additive {
                        pvz_render::DrawMode::Additive
                    } else {
                        pvz_render::DrawMode::Normal
                    };
                    list.push_tinted(sprite, quad, command.alpha, command.tint, draw_mode);
                }
            }
        }
    }
}

/// ref: Board::DrawFog (Board.cpp:7320-7366) -- the night-fog veil.
///
/// Every grid cell with a nonzero fog alpha paints its fog cel. The cel comes
/// from `mGridCelLook` (the same per-cell random shape the gravestones use),
/// the tint and alpha from the 900/500-frame wobble of `mMainCounter`. The
/// port runs the GPU path: IMAGE_FOG (8 cels) with the eased motion tint, not
/// the 3-cel IMAGE_FOG_SOFTWARE fallback. The board's pan offset applies
/// because the C++ widget manager translates the whole board by mX/mY.
fn draw_fog(
    board: &pvz_core::board::Board,
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    // ref: Board.cpp:6275-6278 -- RENDER_ITEM_FOG is only emitted when
    // StageHasFog(); the port's sorted screen-layer pass has to check the same
    // gate.
    if !board.stage_has_fog() {
        return;
    }
    let Some(sprite) = store.sprite_of(IMAGE_FOG) else {
        return;
    };
    // ref: 7324-7326 -- mod by the lcm (4500) of the 900/500 frame periods; the
    // C++ PI is a double, so the product is computed in double then stored in a
    // float (matching aTime's rounding).
    const FOG_ANIM_PERIOD: u32 = 4500;
    let time = ((board.base.main_counter % FOG_ANIM_PERIOD) as f64
        * std::f64::consts::PI
        * 2.0) as f32;
    // ref: 7327 -- SetColorizeImages(true): the tint multiplies the cel color.
    for x in 0..pvz_core::board::MAX_GRID_SIZE_X {
        for y in 0..=pvz_core::board::MAX_GRID_SIZE_Y {
            let fade_amount = board.base.grid_cel_fog[x][y];
            if fade_amount == 0 {
                continue;
            }
            // ref: 7337-7338 -- the extra fog row 6 reuses row 0's shape.
            let cel_look = board.base.grid_cel_look[x][y % pvz_core::board::MAX_GRID_SIZE_Y];
            let cel_col = cel_look % 8;
            let pos_x = x as f32 * 80.0 + board.base.fog_offset - 15.0
                + board.offset_x as f32;
            let pos_y = y as f32 * 85.0 + 20.0;
            // ref: 7341-7343 -- the two sine wobbles (phases in 6*PI steps).
            let phase_x = (6.0 * std::f64::consts::PI * x as f64
                / pvz_core::board::MAX_GRID_SIZE_X as f64) as f32;
            let phase_y = (6.0 * std::f64::consts::PI * y as f64
                / (pvz_core::board::MAX_GRID_SIZE_Y + 1) as f64) as f32;
            let motion = 13.0
                + 4.0 * (time / 900.0 + phase_y).sin()
                + 8.0 * (time / 500.0 + phase_x).sin();
            // ref: 7345-7346 -- the per-cell tint: the shape index cools the red
            // and green, the motion cools the green a little more.
            let color_variant =
                (255.0 - cel_look as f64 * 1.5 - motion as f64 * 1.5) as i32;
            let lightness_variant = (255.0f32 - cel_look as f32 - motion) as i32;
            let red_green = color_variant as f32 / 255.0;
            let blue = lightness_variant as f32 / 255.0;
            let tint = [red_green, red_green, blue];
            let alpha = fade_amount as f32 / 255.0;
            pvz_render::push_image_cel(
                list, sprite, &canvas, pos_x, pos_y, cel_col, tint, alpha,
            );
            // ref: 7359-7362 -- the rightmost column paints its cel twice, one
            // cel width to the right, so the fog covers the board edge.
            if x == pvz_core::board::MAX_GRID_SIZE_X - 1 {
                pvz_render::push_image_cel(
                    list,
                    sprite,
                    &canvas,
                    pos_x + 80.0,
                    pos_y,
                    cel_col,
                    tint,
                    alpha,
                );
            }
        }
    }
}

/// ref: Challenge::DrawWeather (Challenge.cpp:2775-2782) -- the weather pass
/// behind the STORM render item.
fn draw_weather(
    session: &AppSession,
    board: &pvz_core::board::Board,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let stormy = board.is_stormy_night_level();
    let raining_seeds =
        board.game_mode == pvz_core::enums::GameMode::GamemodeChallengeRainingSeeds;
    if stormy || raining_seeds {
        draw_rain(session, board, store, list, canvas);
    }
    if stormy {
        draw_storm_night(board, list, canvas);
    }
}

/// ref: Challenge::DrawRain (Challenge.cpp:2784-2832) -- the two rain grids.
///
/// The C++ draws inside the board widget's translated frame, so the board's
/// pan offset is added to every coordinate here (like draw_fog). The far grid
/// scrolls on the 100-tick x / 20-tick y phases in whole pixels; the near
/// grid draws the same image at 1.5x with the 161-tick x / 33-tick y phases.
fn draw_rain(
    session: &AppSession,
    board: &pvz_core::board::Board,
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    // ref: 2786-2787 -- nothing is painted before the cut scene preloads
    let before_preloading = matches!(session.scene, Scene::LevelIntro | Scene::SeedChoosing)
        && session
            .cutscene
            .as_ref()
            .is_some_and(|cutscene| cutscene.is_before_preloading());
    if before_preloading {
        return;
    }
    let Some(sprite) = store.sprite_of("IMAGE_RAIN") else {
        return;
    };
    let curves = pvz_core::enums::PvzpCurves::CurveLinear;
    // ref: 2802 -- the C++ compensates the widget pan in 100-px steps
    let board_offset_x = board.offset_x / 100 * -100;
    let time = board.base.effect_counter;
    // ref: 2805-2806
    let offset_x_est = pvz_core::curve::animate_curve(0, 100, (time % 100) as i32, 0, -100, curves);
    let offset_y_est = pvz_core::curve::animate_curve(0, 20, (time % 20) as i32, -100, 0, curves);
    // ref: 2809-2817 -- the distant rain; the horizontal loop descends 9..1
    for hor in (1..=9).rev() {
        for ver in (1..=7).rev() {
            let x = offset_x_est + 100 * hor + board_offset_x;
            let y = offset_y_est + 100 * ver;
            pvz_render::push_image(
                list,
                sprite,
                &canvas,
                (x + board.offset_x) as f32,
                y as f32,
                [1.0, 1.0, 1.0],
                1.0,
            );
        }
    }
    // ref: 2819-2820
    let offset_x_cls =
        pvz_core::curve::animate_curve(0, 161, (time % 161) as i32, 0, -100, curves) as f32;
    let offset_y_cls =
        pvz_core::curve::animate_curve(0, 33, (time % 33) as i32, -100, 0, curves) as f32;
    // ref: 2822-2831 -- the near rain
    let scale = 1.5_f32;
    for hor in 0..9 {
        for ver in 0..7 {
            let x = (hor as f32 * 100.0 + offset_x_cls) * scale + board_offset_x as f32;
            let y = (ver as f32 * 100.0 + offset_y_cls) * scale;
            pvz_render::push_image_cel_scaled(
                list,
                sprite,
                &canvas,
                x + board.offset_x as f32,
                y,
                0,
                scale,
                scale,
                [1.0, 1.0, 1.0],
                1.0,
            );
        }
    }
}

/// ref: Challenge::DrawStormNight (Challenge.cpp:2834-2859) -- the flash or
/// the opaque black night. The C++ repaints the bottom/top-right UI after the
/// fill; the Storm screen-layer arm does the bottom UI for the shell.
fn draw_storm_night(board: &pvz_core::board::Board, list: &mut RenderList, canvas: Canvas) {
    let state = board.challenge.challenge_state;
    let counter = board.challenge.challenge_state_counter;
    if state == pvz_core::enums::ChallengeState::StatechallengeStormFlash1 && counter < 300 {
        if counter > pvz_core::challenge::STORM_FLASH_TIME {
            draw_storm_flash(
                board,
                counter - pvz_core::challenge::STORM_FLASH_TIME,
                255,
                list,
                canvas,
            );
        } else {
            draw_storm_flash(board, counter, 92, list, canvas);
        }
    } else if state == pvz_core::enums::ChallengeState::StatechallengeStormFlash2 && counter < 300 {
        draw_storm_flash(board, counter / 2, 255, list, canvas);
    } else if state == pvz_core::enums::ChallengeState::StatechallengeStormFlash3 && counter < 150 {
        draw_storm_flash(board, counter, 255, list, canvas);
    } else {
        // ref: 2857-2858 -- Color::Black (0, 0, 0, 255)
        push_solid_screen(list, canvas, 0.0, 0.0, 0.0, 1.0);
    }
}

/// ref: Challenge::DrawStormFlash (Challenge.cpp:2764-2773) -- the black and
/// white full-screen fills: the black alpha comes from the 150-tick curve plus
/// a +-32 jitter seeded by `mMainCounter / 6`, the white from the max amount.
fn draw_storm_flash(
    board: &pvz_core::board::Board,
    time: i32,
    max_amount: i32,
    list: &mut RenderList,
    canvas: Canvas,
) {
    // ref: 2766 -- MTRand(mMainCounter / 6); NextNoAssert(64) is Next(64)
    let mut rand = pvz_core::rng::MTRand::with_seed(board.base.main_counter / 6);
    let curves = pvz_core::enums::PvzpCurves::CurveLinear;
    let darkness = pvz_core::curve::animate_curve(150, 0, time, 255 - max_amount, 255, curves)
        + rand.next_bounded(64) as i32
        - 32;
    push_solid_screen(
        list,
        canvas,
        0.0,
        0.0,
        0.0,
        darkness.clamp(0, 255) as f32 / 255.0,
    );
    // ref: 2771-2772
    let white = pvz_core::curve::animate_curve(150, 75, time, max_amount, 0, curves);
    push_solid_screen(
        list,
        canvas,
        1.0,
        1.0,
        1.0,
        white.clamp(0, 255) as f32 / 255.0,
    );
}

fn draw_screen_fade(board: &pvz_core::board::Board, list: &mut RenderList, canvas: Canvas) {
    let counter = board.base.board_fade_out_counter;
    if counter < 0 {
        return;
    }
    // ref: 7099 -- PvzpAnimateCurve(200, 0, counter, 0, 255, CURVE_LINEAR)
    let alpha = pvz_core::curve::animate_curve(
        200,
        0,
        counter,
        0,
        255,
        pvz_core::enums::PvzpCurves::CurveLinear,
    );
    if alpha <= 0 {
        return;
    }
    // ref: 7100-7107 -- the flag levels go to black, the rest to white
    let tint = if matches!(board.base.level, 9 | 19 | 29 | 39 | 49) {
        [0.0, 0.0, 0.0]
    } else {
        [1.0, 1.0, 1.0]
    };
    let (bl, br, tr, tl) = (
        canvas.to_ndc(0.0, canvas.height),
        canvas.to_ndc(canvas.width, canvas.height),
        canvas.to_ndc(canvas.width, 0.0),
        canvas.to_ndc(0.0, 0.0),
    );
    let quad = pvz_render::Quad {
        corners: [
            (bl[0], bl[1]),
            (br[0], br[1]),
            (tr[0], tr[1]),
            (tl[0], tl[1]),
        ],
        uv: pvz_render::CelUv {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
        },
    };
    list.push_solid(quad, alpha as f32 / 255.0, tint);
}

/// Register every image the damage path can name, before the render list takes
/// its sprite-table snapshot.
fn preload_damage_art(store: &mut AssetStore) {
    for id in pvz_ui::entity_anim::ZOMBIE_DAMAGE_IMAGES
        .iter()
        .chain(pvz_ui::entity_anim::PLANT_DAMAGE_IMAGES.iter())
    {
        store.ensure_resolved(id);
    }
}

/// Paint one static ground shadow cel with the board pan applied.
///
/// // ref: Zombie::DrawShadow / Projectile::DrawShadow / LawnMower::Draw
/// (LawnMower.cpp:275-319) -- the shadow is a centered, optionally scaled
/// image cel; the app adds the board's scroll offset.
fn draw_ground_shadow(
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    offset_x: i32,
    shadow: &pvz_ui::entity_draw::ShadowPlacement,
) {
    let Some(sprite) = store.sprite_of(shadow.image) else {
        return;
    };
    let x = shadow.x + offset_x as f32;
    let tint = [1.0, 1.0, 1.0];
    if shadow.center {
        pvz_render::push_image_cel_center_scaled(
            list,
            sprite,
            &canvas,
            x,
            shadow.y,
            shadow.cel,
            shadow.scale_x,
            shadow.scale_y,
            tint,
            shadow.alpha,
        );
    } else {
        pvz_render::push_image_cel_scaled(
            list,
            sprite,
            &canvas,
            x,
            shadow.y,
            shadow.cel,
            shadow.scale_x,
            shadow.scale_y,
            tint,
            shadow.alpha,
        );
    }
}

/// Draw the board's sorted render items.
///
/// ref: Board::DrawGameObjects (6074-6285) -- the C++ sorts one global render
/// list. The port draws the entities in a first pass and the screen
/// pseudo-layers in a second, so on a fog stage every Coin item is deferred:
/// suns / money / diamonds ride the coin-bank layer (600001), falling and
/// usable seed packets ride FOG+2 (500002), and the level-award props ride
/// ABOVE_UI (800000) -- all above RENDER_LAYER_FOG (500000), so painting them
/// in the entity pass would let the fog veil hide something the player has to
/// see or click. `draw_board` replays the returned items at their own z.
fn draw_board_entities(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) -> Vec<pvz_ui::entity_draw::RenderItem> {
    let Some(board) = session.board.as_ref() else {
        return Vec::new();
    };
    let facts = pvz_ui::entity_draw::RenderFacts {
        // ref: `mGameScene == SCENE_PLAYING || SCENE_ZOMBIES_WON`
        playing: matches!(session.scene, Scene::Playing | Scene::ZombiesWon),
        after_seed_chooser: session.chooser.is_some(),
        click_to_continue: false,
        time_stopped: false,
        has_fog: board.stage_has_fog(),
        has_storm: board.is_stormy_night_level()
            || board.game_mode == pvz_core::enums::GameMode::GamemodeChallengeRainingSeeds,
        // ref: 6262-6274 -- the door mask only paints while a zombie is
        // walking into the house
        zombies_won: session.scene == Scene::ZombiesWon,
        has_roof: board.stage.has_roof(),
    };
    let items = pvz_ui::entity_draw::collect_render_items(board, &facts);
    if items.is_empty() {
        return Vec::new();
    }
    // ref: Board::DrawGameObjects (6279-6281) -- RENDER_ITEM_STORM sits on
    // RENDER_LAYER_FOG + 3; on a stormy night the coins are lifted to
    // ABOVE_UI (Coin.cpp:127-130) so they must replay after the weather layer
    // too. On Raining Seeds the fog already defers them.
    if board.stage_has_fog() || board.is_stormy_night_level() {
        let (coins, entities): (Vec<_>, Vec<_>) = items
            .into_iter()
            .partition(|item| item.kind == pvz_ui::entity_draw::RenderItemKind::Coin);
        draw_entity_items(board, &entities, store, list, canvas, true);
        coins
    } else {
        draw_entity_items(board, &items, store, list, canvas, true);
        Vec::new()
    }
}

/// One pass of the entity list. `board_level_extras` guards the board-level
/// additions (the zen garden tools) so the deferred coin pass does not replay
/// them a second time.
fn draw_entity_items(
    board: &pvz_core::board::Board,
    items: &[pvz_ui::entity_draw::RenderItem],
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    board_level_extras: bool,
) {
    // The damage art the pak actually carries; only an id that decoded gets
    // written as an override, because an override onto a missing sprite draws
    // nothing at all (the part would vanish instead of denting).
    let decoded = |ids: &[&'static str], store: &AssetStore| -> Vec<&'static str> {
        ids.iter()
            .copied()
            .filter(|id| store.size_of(id).is_some_and(|(w, h)| w > 0 && h > 0))
            .collect()
    };
    let zombie_art = decoded(&pvz_ui::entity_anim::ZOMBIE_DAMAGE_IMAGES, store);
    let plant_art = decoded(&pvz_ui::entity_anim::PLANT_DAMAGE_IMAGES, store);

    for item in items {
        // The fog veil (RENDER_LAYER_FOG) and the end-of-level fade
        // (RENDER_LAYER_SCREEN_FADE) compare their z against the UI pseudo
        // layers. draw_board paints them in its z-sorted screen-layer pass so
        // that particles / the seed bank sit under the fog while the coin bank,
        // Dave and the fade sit above it -- exactly the global render-order sort
        // the C++ does (Board.cpp:6285).
        if matches!(
            item.kind,
            pvz_ui::entity_draw::RenderItemKind::Fog
                | pvz_ui::entity_draw::RenderItemKind::ScreenFade
                | pvz_ui::entity_draw::RenderItemKind::Storm
        ) {
            continue;
        }
        // ref: ZenGarden::DrawPlantOverlay (2289-2325) -- the need bubble over
        // a potted plant that wants something
        if item.kind == pvz_ui::entity_draw::RenderItemKind::PlantOverlay {
            if let Some(plant) = board.plants.get_at(item.index) {
                if plant.potted_plant_index >= 0 {
                    let placed = board
                        .zen
                        .placed
                        .iter()
                        .find(|p| p.potted_index == plant.potted_plant_index as usize);
                    if let Some(placed) = placed {
                        if let Some(potted) = board.zen.plants.get(placed.potted_index) {
                            use pvz_core::enums::PottedPlantNeed;
                            let need = pvz_core::zen_garden::get_plants_need(
                                &pvz_core::zen_garden::NeedQuery {
                                    clock: board.zen.clock,
                                    garden_type: board.zen.garden_type,
                                    plants: &board.zen.plants,
                                },
                                potted,
                            );
                            if need != PottedPlantNeed::PlantneedNone {
                                push_image_at(
                                    store,
                                    list,
                                    canvas,
                                    "IMAGE_PLANTSPEECHBUBBLE",
                                    plant.x + 50,
                                    plant.y,
                                );
                                match need {
                                    PottedPlantNeed::PlantneedWater => push_image_at(
                                        store,
                                        list,
                                        canvas,
                                        "IMAGE_WATERDROP",
                                        plant.x + 67,
                                        plant.y + 9,
                                    ),
                                    PottedPlantNeed::PlantneedFertilizer
                                    | PottedPlantNeed::PlantneedBugspray
                                    | PottedPlantNeed::PlantneedPhonograph => {
                                        let cel = match need {
                                            PottedPlantNeed::PlantneedFertilizer => 0,
                                            PottedPlantNeed::PlantneedBugspray => 1,
                                            _ => 2,
                                        };
                                        if let Some(sprite) = store.sprite_of("IMAGE_ZEN_NEED_ICONS") {
                                            pvz_render::push_image_cel(
                                                list,
                                                sprite,
                                                &canvas,
                                                (plant.x + 61) as f32,
                                                (plant.y + 7) as f32,
                                                cel,
                                                [1.0, 1.0, 1.0],
                                                1.0,
                                            );
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }
        // ref: Board::DrawGameObjects (6262-6274) -> DrawHouseDoorTop
        // (6618-6634) -- the door mask sits at the gravestone layer above the
        // entities, leaving the open doorway visible so the winner walks in
        if item.kind == pvz_ui::entity_draw::RenderItemKind::DoorMask {
            if let Some((id, x, y)) = house_door_top_image(board.base.background) {
                push_image_at(store, list, canvas, id, x + board.offset_x, y);
            }
            continue;
        }
        // ref: GridItem::DrawGraveStone (GridItem.cpp:157-199) -- a gravestone
        // is two static image cels (the stone and its dirt mound), not a
        // reanimation, so it paints here instead of the placement path below.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::GridItem {
            if let Some(grid_item) = board.grid_items.get_at(item.index) {
                if grid_item.grid_item_type == pvz_core::enums::GridItemType::GriditemGravestone {
                    draw_grave_stone(board, grid_item, store, list, canvas);
                    continue;
                }
                // ref: GridItem::DrawScaryPot (GridItem.cpp:314-400)
                if grid_item.grid_item_type
                    == pvz_core::enums::GridItemType::GriditemScaryPot
                {
                    draw_scary_pot(board, grid_item, store, list, canvas);
                    continue;
                }
                // ref: GridItem::DrawCrater (GridItem.cpp:240-312) -- the blaze
                // crater is a static image cel, not a reanimation.
                if grid_item.grid_item_type == pvz_core::enums::GridItemType::GriditemCrater {
                    draw_crater(board, grid_item, store, list, canvas);
                    continue;
                }
            }
        }
        // ref: Coin::Draw (799-1004) -- a level award is a static cel (or the
        // seed-packet card), not a reanimation. Everything else (the suns, the
        // money, the diamond) keeps the reanimation path below.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Coin {
            if let Some(coin) = board.coins.get_at(item.index) {
                if pvz_ui::entity_draw::coin_visual(coin) != pvz_ui::entity_draw::CoinVisual::Reanim
                {
                    draw_coin_award(board, coin, store, list, canvas);
                    continue;
                }
            }
        }
        // ref: Zombie::DrawShadow / Projectile::DrawShadow -- the ground
        // shadows are static images, not reanimations, so they are painted
        // here before the reanimation placement lookup.
        if matches!(
            item.kind,
            pvz_ui::entity_draw::RenderItemKind::ZombieShadow
                | pvz_ui::entity_draw::RenderItemKind::ProjectileShadow
        ) {
            use pvz_ui::entity_draw::RenderItemKind;
            let shadow = if item.kind == RenderItemKind::ZombieShadow {
                board
                    .zombies
                    .get_at(item.index)
                    .and_then(|z| pvz_ui::entity_draw::zombie_shadow_placement(board, z))
            } else {
                board
                    .projectiles
                    .get_at(item.index)
                    .and_then(|p| pvz_ui::entity_draw::projectile_shadow_placement(board, p))
            };
            if let Some(shadow) = shadow {
                draw_ground_shadow(store, list, canvas, board.offset_x, &shadow);
            }
            continue;
        }
        // ref: Plant::Draw (Plant.cpp:4004) -> Plant::DrawShadow -- the plant's
        // ground shadow rides its own render item and is painted before the body.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Plant {
            if let Some(plant) = board.plants.get_at(item.index) {
                if let Some(shadow) = pvz_ui::entity_draw::plant_shadow_placement(board, plant) {
                    draw_ground_shadow(store, list, canvas, board.offset_x, &shadow);
                }
            }
        }
        // ref: LawnMower::Draw (LawnMower.cpp:275-319) -- the mower's shadow is
        // part of its own render item and is painted before the body.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Mower {
            let Some(mower) = board.lawn_mowers.get_at(item.index) else {
                continue;
            };
            // ref: 275-278 -- an invisible mower draws nothing at all (the
            // intro parks it off-screen until its row's roll-in)
            if !mower.visible {
                continue;
            }
            if let Some(shadow) = pvz_ui::entity_draw::mower_shadow_placement(board, mower) {
                draw_ground_shadow(store, list, canvas, board.offset_x, &shadow);
            }
        }
        // ref: Board::DrawGameObjects (6441-6446) -- RENDER_ITEM_REANIMATION:
        // a board-level one-shot reanimation (the charred corpse) draws itself
        // through its own instance instead of the entity placement path.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Reanimation {
            draw_charred_reanim(board, item.index, store, list, canvas);
            continue;
        }
        // ref: Board::DrawGameObjects (6441-6446) -- the other board-level
        // one-shot reanimations (REANIM_SPLASH) draw the same way.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::SplashReanim {
            draw_splash_reanim(board, item.index, store, list, canvas);
            continue;
        }
        // ref: Board::DrawGameObjects (6191-6204) -- generic AddReanimation
        // one-shots (digger dirt / surprise mark) draw the same way.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::EffectReanim {
            draw_effect_reanim(board, item.index, store, list, canvas);
            continue;
        }
        // ref: Board::DrawGameObjects (6065-6073) -> DrawIce (5821-5848) -- the
        // zamboni's ice sheet: the ground strip is tiled from the ice front to
        // the right edge and capped at the front, both fading with the melt
        // timer (alpha = clamp(255 * timer / 10, 0, 255)).
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Ice {
            draw_ice(board, item.index as i32, store, list, canvas);
            continue;
        }
        // ref: Plant::DrawMagnetItems (Plant.cpp:3692-3801) -- the items a
        // magnet shroom / gold magnet holds are static image cels drawn on
        // top, each at its own board position plus the plant's draw-height
        // offset; the pogo stick uses a three-cel sheet.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::PlantMagnetItems {
            if let Some(plant) = board.plants.get_at(item.index) {
                let offset_y = pvz_ui::entity_draw::plant_draw_height_offset(
                    board,
                    plant.seed_type,
                    plant.plant_col,
                    plant.row,
                    false,
                    board.base.main_counter as i32,
                );
                for magnet_item in plant.magnet_items.iter() {
                    let Some((image, cel, scale)) = magnet_item_image(magnet_item.item_type) else {
                        continue;
                    };
                    let Some(sprite) = store.sprite_of(image) else {
                        continue;
                    };
                    let x = magnet_item.pos_x + board.offset_x as f32;
                    let y = magnet_item.pos_y + offset_y;
                    if scale == 1.0 {
                        pvz_render::push_image_cel(
                            list,
                            sprite,
                            &canvas,
                            x,
                            y,
                            cel,
                            [1.0, 1.0, 1.0],
                            1.0,
                        );
                    } else {
                        pvz_render::push_image_cel_scaled(
                            list,
                            sprite,
                            &canvas,
                            x,
                            y,
                            cel,
                            scale,
                            scale,
                            [1.0, 1.0, 1.0],
                            1.0,
                        );
                    }
                }
            }
            continue;
        }
        let Some(place) =
            pvz_ui::entity_draw::placement_for(board, item, board.base.main_counter as i32)
        else {
            continue;
        };
        // ref: ConvertToFireball (Projectile.cpp:1206-1219) -- a fireball has
        // no static cel: the C++ draws it solely through the attached
        // REANIM_FIRE_PEA. It is a bare reanimation looping the whole
        // definition; the C++ rate is RandRangeFloat(50, 80) (the board still
        // consumes that RNG draw), the view uses the mid rate. The placement
        // already carries the -25/-25 offset and the backwards mirror.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Projectile
            && board.projectiles.get_at(item.index).is_some_and(|p| {
                p.projectile_type == pvz_core::enums::ProjectileType::ProjectileFireball
            })
        {
            if let Some(path) = place.reanim {
                let tag = format!("projectile:{}:fire", item.index);
                let mut overlay =
                    pvz_reanim::Matrix3::translation(place.x + board.offset_x as f32, place.y);
                overlay.m00 = place.scale_x;
                overlay.m11 = place.scale_y;
                let commands = match store.whole_reanim_instance(path, &tag, 60.0) {
                    Some(reanim) => {
                        reanim.overlay_matrix = overlay;
                        reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
                    }
                    None => Vec::new(),
                };
                let sprite_of = |id: &str| store.sprite_of(id);
                pvz_render::build_reanim_list(
                    list,
                    &commands,
                    &sprite_of,
                    &canvas,
                    pvz_render::DrawMode::Normal,
                );
            }
            continue;
        }
        // ref: Projectile::Draw -- a projectile that is a static sprite (a pea
        // is IMAGE_PROJECTILEPEA, not a reanimation) is painted directly. The
        // cobbig has a reanimation, so it falls through to the path below.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Projectile && place.reanim.is_none() {
            if let Some(projectile) = board.projectiles.get_at(item.index) {
                if let Some(img) = projectile_static_image(projectile.projectile_type) {
                    if let Some(sprite) = store.sprite_of(img) {
                        // ref: DrawImageMirror draws the cel at the translated
                        // board position; the pea cel is small and centred in
                        // its sheet, so the top-left lands on the projectile.
                        pvz_render::push_image_cel(
                            list,
                            sprite,
                            &canvas,
                            place.x + board.offset_x as f32,
                            place.y,
                            0,
                            [1.0, 1.0, 1.0],
                            1.0,
                        );
                    }
                }
            }
            continue;
        }
        let Some(path) = place.reanim else {
            continue;
        };
        // Every entity gets its own reanimation instance (`reanim_instance`),
        // keyed by its entity id. The C++ spawns a fresh `Reanimation` per
        // plant and per zombie (AddReanimation in the constructors), so two
        // peashooters are two independent animations. The port used to share
        // one reanimation per definition path, which is why the head-layer
        // switch below corrupted the *next* plant's body: the shared
        // animation's current layer was left on `anim_head_idle`, so the
        // following peashooter drew only its head and lost its base.
        // The C++ splits a plant into a body reanimation (`mBodyReanimID`)
        // and one reanimation per head (`mHeadReanimID`, Plant.cpp:227-284);
        // a zombie is a single body. The port mirrors that with one named
        // instance per entity per animation: `plant:{id}` for the body and
        // `plant:{id}:head:{layer}` for each head layer. Sharing one
        // reanimation across every plant of a type left the previous plant's
        // animation layer stuck on `anim_head_idle`, so the next peashooter
        // drew only its head and lost its base.
        let body_tag = match item.kind {
            pvz_ui::entity_draw::RenderItemKind::Plant => format!("plant:{}", item.index),
            pvz_ui::entity_draw::RenderItemKind::Zombie => format!("zombie:{}", item.index),
            pvz_ui::entity_draw::RenderItemKind::Mower => format!("mower:{}", item.index),
            _ => format!("body:{}", item.index),
        };
        // The placement every entity's reanimation draws at. A head layer is
        // the exception: it is attached to a body track and draws under that
        // track's matrix instead of the entity's own placement.
        // ref: `Reanimation::SetPosition` + `OverrideScale`
        // (Reanimator.cpp:1118-1128) -- the C++ writes the position into
        // m02/m12 and the scale into m00/m11, so an entity that shrinks does
        // so about its own origin. Without the scale the planted potato mine
        // drew a quarter larger than the original game.
        let mut placement_overlay =
            pvz_reanim::Matrix3::translation(place.x + board.offset_x as f32, place.y);
        placement_overlay.m00 = place.scale_x;
        placement_overlay.m11 = place.scale_y;
        let draw = |store: &mut AssetStore,
                    tag: &str,
                    anim: pvz_ui::entity_anim::BodyAnimation,
                    speed: f32,
                    overlay: pvz_reanim::Matrix3| {
            let loop_type = match anim.loop_type {
                pvz_ui::entity_anim::BodyLoop::Loop => pvz_reanim::ReanimLoopType::Loop,
                pvz_ui::entity_anim::BodyLoop::PlayOnceAndHold => {
                    pvz_reanim::ReanimLoopType::PlayOnceAndHold
                }
            };
            let initial_rate = anim.rate.unwrap_or(12.0);
            let reanim = store.reanim_instance(path, tag, anim.layer, loop_type, initial_rate)?;
            // a reanimation that carries no such track (the water death, a
            // swim layer) has to keep drawing something: the C++ checks
            // `TrackExists` before it plays, the port falls back to the idle
            // pose instead of drawing a one-frame layer at the wrong offset.
            let layer = if reanim.track_exists(anim.layer) {
                anim.layer
            } else if anim.layer == "anim_waterdeath" && reanim.track_exists("anim_death") {
                // ref: PlayDeathAnim (Zombie.cpp:9012-9016) -- only the swimming
                // reanimations carry anim_waterdeath; the dolphin rider and the
                // snorkel fall back to the ordinary death track
                "anim_death"
            } else {
                "anim_idle"
            };
            // ref: Zombie::UpdateAnimSpeed (6683-6693) -- the walk rate is
            // derived from the `_ground` track so the feet match the distance
            // actually travelled; `None` asks for exactly that.
            let rate = match anim.rate {
                Some(rate) => rate,
                None => ground_track_rate(reanim, layer, speed).unwrap_or(12.0),
            };
            // `reanim_instance` only starts `anim` on the *first* creation; a
            // shared per-entity instance that already plays another animation
            // (a dying zombie switching from idle to death) has to be switched
            // here. Re-playing the already-running animation would reset its
            // progress every frame, so the current layer is checked first.
            // A rate flip on the same layer (the snorkel's anim_uptoeat is
            // replayed backwards at -24 when diving back, Zombie.cpp:2003) has
            // to restart the take like the C++ PlayReanim does.
            let direction_flip = reanim.current_layer() == Some(layer)
                && rate != 0.0
                && reanim.anim_rate != 0.0
                && (rate < 0.0) != (reanim.anim_rate < 0.0);
            if reanim.current_layer() != Some(layer) || direction_flip {
                reanim.play_reanim(layer, loop_type, 0, rate);
            }
            // the rate can change while the layer stays: a chilled walker
            // halves it, an ice-trapped one stops. `play_reanim` ignores a zero
            // rate, so the field is written directly.
            reanim.anim_rate = rate;
            if matches!(item.kind, pvz_ui::entity_draw::RenderItemKind::Zombie) {
                // ref: Zombie::SetupReanimLayers (Zombie.cpp:927-966) -- the
                // accessory groups are re-applied every frame because the layer
                // switches (walk/eat/death) rebuild the render groups
                if let Some(zombie) = board.zombies.get_at(item.index) {
                    // ref: UpdateZombiePogo (Zombie.cpp:1451-1456) -- the
                    // C++ rewinds the bounce take to frame 0 at phase counter
                    // 7 (and sets PLAY_ONCE_AND_HOLD). The view runs after the
                    // logic tick, so rewind the bounce reanim here while the
                    // counter still reads 7 (a frozen zombie pauses the
                    // counter and must not rewind every frame).
                    if zombie.zombie_type == pvz_core::enums::ZombieType::ZombiePogo
                        && zombie.is_bouncing_pogo()
                        && zombie.phase_counter == 7
                        && !zombie.is_immobilized()
                    {
                        reanim.anim_time = 0.0;
                    }
                    // ref: ZombieInitialize (Zombie.cpp:358-359) -- the digger
                    // body calls SetTruncateDisappearingFrames(nullptr, false)
                    if zombie.zombie_type == pvz_core::enums::ZombieType::ZombieDigger {
                        for track in reanim.track_instances.iter_mut() {
                            track.truncate_disappearing_frames = false;
                        }
                    }
                    // ref: Zombie::LoadPlainZombieReanim 1023 -- pool-row
                    // zombies wear the ducky tube unless they are cut-scene props
                    let on_pool_row = zombie.from_wave
                        != pvz_core::level_end::ZOMBIE_WAVE_CUTSCENE
                        && board.plant_row(zombie.row)
                            == pvz_core::enums::PlantRowType::PlantrowPool;
                    apply_zombie_layers(reanim, zombie, &zombie_art, on_pool_row);
                    // ref: StartEating (6740-6743) -- an eating screen-door
                    // zombie lets go of the door arm so the mouth is free
                    if zombie.zombie_type == pvz_core::enums::ZombieType::ZombieDoor
                        && zombie.is_eating
                    {
                        setup_door_arms(reanim, false);
                    }
                }
            } else if matches!(item.kind, pvz_ui::entity_draw::RenderItemKind::Plant) {
                // ref: Plant.cpp:454 / 802-804 / 3290-3294 -- the kernel-pult's
                // butter/kernel render-group swap follows its state
                if let Some(plant) = board.plants.get_at(item.index) {
                    apply_plant_layers(reanim, plant, &plant_art);
                    apply_zen_plant_variation(reanim, board, plant);
                }
            } else if matches!(item.kind, pvz_ui::entity_draw::RenderItemKind::Mower) {
                // ref: LawnMower::LawnMowerInitialize (LawnMower.cpp:74-79) --
                // the pool cleaner calls SetTruncateDisappearingFrames(nullptr,
                // false) so its tracks fade out instead of snapping to blank
                if let Some(mower) = board.lawn_mowers.get_at(item.index) {
                    if mower.mower_type
                        == pvz_core::enums::LawnMowerType::LawnmowerPool
                    {
                        for track in reanim.track_instances.iter_mut() {
                            track.truncate_disappearing_frames = false;
                        }
                    }
                }
            }
            // ref: the C++ sets the position through the overlay matrix
            reanim.overlay_matrix = overlay;
            // ref: DrawZombieBody (Zombie.cpp:5132-5138) -- a fading zombie
            // is drawn with a colour alpha of clamp(255 * fade / 10); the port
            // multiplies the whole reanimation by that alpha. Only the final
            // 10 ticks actually dim the body. The override is *always* written
            // (a live zombie resets it to 1.0): a per-entity reanimation
            // instance survives across levels under its `zombie:{index}` tag,
            // and a previous death's fade would otherwise leave the next
            // board's zombie permanently translucent.
            // ref: Zombie::DrawReanim (5668-5727) / Plant::UpdateReanimColor
            // (2640-2722) -- the death fade, the chill blue, the shot flash and
            // the bitten-plant flash all ride on the reanimation's colour
            // override. The override is *always* written: a per-entity instance
            // survives across levels under its tag, so a previous death's fade
            // would otherwise leave the next board's entity translucent.
            let color = match item.kind {
                pvz_ui::entity_draw::RenderItemKind::Zombie => board
                    .zombies
                    .get_at(item.index)
                    .map(pvz_ui::entity_anim::zombie_color)
                    .unwrap_or(pvz_ui::entity_anim::EntityColor::WHITE),
                pvz_ui::entity_draw::RenderItemKind::Plant => board
                    .plants
                    .get_at(item.index)
                    .map(pvz_ui::entity_anim::plant_color)
                    .unwrap_or(pvz_ui::entity_anim::EntityColor::WHITE),
                _ => pvz_ui::entity_anim::EntityColor::WHITE,
            };
            reanim.color_override = color.color;
            reanim.extra_additive_color = color.extra_additive;
            reanim.enable_extra_additive_draw = color.enable_extra_additive;
            let mut commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
            // ref: Zombie::DrawReanim (5748-5787) -- a zombie holding a shield
            // draws its shield group after the body, and a newspaper / door /
            // ladder also draws the over-shield arms group last. Without these
            // passes the newspaper zombie's paper stayed invisible (it lives in
            // group 1 and the hands in group 3).
            if matches!(item.kind, pvz_ui::entity_draw::RenderItemKind::Zombie) {
                if let Some(zombie) = board.zombies.get_at(item.index) {
                    use pvz_core::enums::ShieldType;
                    if zombie.shield_type != ShieldType::ShieldtypeNone {
                        commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_SHIELD));
                        if matches!(
                            zombie.shield_type,
                            ShieldType::ShieldtypeNewspaper
                                | ShieldType::ShieldtypeDoor
                                | ShieldType::ShieldtypeLadder
                        ) {
                            commands
                                .extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_OVER_SHIELD));
                        }
                    }
                }
            }
            Some(commands)
        };
        // The body animation is a pure function of the entity's logic state
        // (`pvz_ui::entity_anim`): a walking zombie plays `anim_walk`, an eating
        // one `anim_eat`, a dying one its death track; a plant plays whatever
        // its ability is doing. `speed` feeds the walk's ground-track rate, so
        // the legs keep pace with the board distance.
        let (body, speed) = match item.kind {
            pvz_ui::entity_draw::RenderItemKind::Zombie => {
                let zombie = board.zombies.get_at(item.index);
                let anim = zombie
                    .map(pvz_ui::entity_anim::zombie_body_animation)
                    .unwrap_or_else(idle_body_animation);
                let speed = zombie
                    .map(|z| {
                        // ref: UpdateAnimSpeed (Zombie.cpp:6690) -- the walk
                        // rate divides by the body scale, so a shrunken zombie
                        // takes smaller steps faster
                        z.vel_x.abs() * pvz_ui::entity_anim::zombie_anim_rate_factor(z)
                            / z.scale_zombie
                    })
                    .unwrap_or(0.0);
                (anim, speed)
            }
            pvz_ui::entity_draw::RenderItemKind::Plant => {
                // ref: Plant.cpp:172-179 -- on a bowling board the wall-nut
                // family plays its `_ground` roll track from the moment it
                // lands, so the roll is picked by the board flag rather than by
                // the plant state (which stays NOTREADY until a first hit).
                let bowling = board.is_wallnut_bowling_level();
                let anim = board
                    .plants
                    .get_at(item.index)
                    .and_then(|p| {
                        if bowling {
                            pvz_ui::entity_anim::bowling_ground_animation(p)
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        board
                            .plants
                            .get_at(item.index)
                            .map(pvz_ui::entity_anim::plant_body_animation)
                    })
                    .unwrap_or_else(idle_body_animation);
                // ref: ZenGarden::PlacePottedPlant 220-263 -- the pot / potted
                // plant frames and the zen animation rate
                let anim = board
                    .plants
                    .get_at(item.index)
                    .map(|plant| {
                        let mut anim =
                            pvz_ui::entity_anim::zen_garden_plant_animation(board, plant, anim);
                        // ref: PlantInitialize (Plant.cpp:494-500) / Plant::Die
                        // (4954-4963) -- the pot's body animation stops while a
                        // plant stands on it and resumes at the die-rolled rate
                        if let Some(rate) = pvz_ui::entity_anim::pot_animation_override(plant) {
                            anim.rate = Some(rate);
                        }
                        anim
                    })
                    .unwrap_or(anim);
                (anim, 0.0)
            }
            // ref: LawnMower.cpp:63-79 / 390-399 / 110-124 / 155-167 -- the
            // pool cleaner's layer follows its pool height and vacuum state,
            // the wheeled mower rolls anim_normal once triggered.
            pvz_ui::entity_draw::RenderItemKind::Mower => {
                let anim = board
                    .lawn_mowers
                    .get_at(item.index)
                    .map(pvz_ui::entity_anim::mower_body_animation)
                    .unwrap_or_else(idle_body_animation);
                (anim, 0.0)
            }
            _ => (idle_body_animation(), 0.0),
        };
        let mut commands = match draw(store, &body_tag, body, speed, placement_overlay) {
            Some(commands) => commands,
            None => continue,
        };
        // ref: Reanimation::DrawRenderGroup (Reanimator.cpp:937-949) -- an
        // attached reanimation draws when its parent track is reached, so the
        // flag zombie's flag belongs in the body's track order at
        // `Zombie_flaghand` (under the body tracks that follow), not painted
        // over the whole body afterwards.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Zombie
            && board.zombies.get_at(item.index).is_some_and(|z| {
                z.zombie_type == pvz_core::enums::ZombieType::ZombieFlag
            })
        {
            if let Some(flag_path) = pvz_core::reanim_defs::reanim_file(
                pvz_core::reanim_defs::ReanimationType::ReanimFlag,
            ) {
                let flag_tag = format!("zombie:{}:flag", item.index);
                let overlay = track_attach_overlay(store, path, &body_tag, "Zombie_flaghand")
                    .unwrap_or(placement_overlay);
                let body_track = store
                    .reanim_instance_by_key(&format!("{}#{}", path, body_tag))
                    .and_then(|reanim| reanim.find_track_index("Zombie_flaghand"));
                let flag_commands = if let Some(flag) = store.reanim_instance(
                    flag_path,
                    &flag_tag,
                    "Zombie_flag",
                    pvz_reanim::ReanimLoopType::Loop,
                    15.0,
                ) {
                    // ref: AttachReanim (Zombie.cpp:591) -- the flag rides the hand track
                    flag.overlay_matrix = overlay;
                    // ref: AttachmentPropogateColor -- the flag takes the body's colour,
                    // so a dying flag zombie fades with it
                    let color = board
                        .zombies
                        .get_at(item.index)
                        .map(pvz_ui::entity_anim::zombie_color)
                        .unwrap_or(pvz_ui::entity_anim::EntityColor::WHITE);
                    flag.color_override = color.color;
                    flag.extra_additive_color = color.extra_additive;
                    flag.enable_extra_additive_draw = color.enable_extra_additive;
                    flag.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
                } else {
                    Vec::new()
                };
                if !flag_commands.is_empty() {
                    let insert_at = body_track
                        .and_then(|index| {
                            commands.iter().position(|command| {
                                command.render_group == pvz_reanim::RENDER_GROUP_NORMAL
                                    && command.track_index > index
                            })
                        })
                        .or_else(|| {
                            commands
                                .iter()
                                .rposition(|command| {
                                    command.render_group == pvz_reanim::RENDER_GROUP_NORMAL
                                })
                                .map(|index| index + 1)
                        })
                        .unwrap_or(0);
                    commands.splice(insert_at..insert_at, flag_commands);
                }
            }
        }
        // ref: ZombieInitialize (Zombie.cpp:636-639) -- the balloon zombie's
        // propeller is a second Reanimation of the same Zombie_balloon.reanim,
        // playing its `Propeller` layer and attached to the body's `hat` track.
        // BalloonPropellerHatSpin (8468-8484) runs it at the definition's fps
        // while the body is free and stops it for ice / butter (8411-8414,
        // 8541-8544, 8376-8379, 8488-8491).
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Zombie {
            let balloon_propeller = board.zombies.get_at(item.index).filter(|z| {
                z.zombie_type == pvz_core::enums::ZombieType::ZombieBalloon
            });
            if let Some(zombie) = balloon_propeller {
                let hat_track = store
                    .reanim_instance_by_key(&format!("{}#{}", path, body_tag))
                    .and_then(|body| {
                        let index = body.find_track_index("hat")?;
                        Some((index, body.track_render_group(index)))
                    });
                // the C++ draws an attachment only while its parent track is
                // in the current render group (Reanimator.cpp:937-948);
                // DropHead hides `hat` with the head (Zombie.cpp:3566-3571)
                if let Some((hat_index, hat_group)) = hat_track {
                    if hat_group == pvz_reanim::RENDER_GROUP_NORMAL {
                        if let Some(propeller_path) = pvz_core::reanim_defs::reanim_file(
                            pvz_core::reanim_defs::zombie_reanim(zombie.zombie_type),
                        ) {
                            let propeller_tag = format!("zombie:{}:propeller", item.index);
                            let spin_rate = if zombie.is_immobilized() { 0.0 } else { 12.0 };
                            let overlay = track_attach_overlay(store, path, &body_tag, "hat")
                                .unwrap_or(placement_overlay);
                            if let Some(propeller) = store.reanim_instance(
                                propeller_path,
                                &propeller_tag,
                                "propeller",
                                pvz_reanim::ReanimLoopType::LoopFullLastFrame,
                                spin_rate,
                            ) {
                                // ref: AttachReanim -- the propeller rides `hat`
                                propeller.overlay_matrix = overlay;
                                // ref: BalloonPropellerHatSpin (8468-8484) --
                                // the frozen / buttered body stops the spin
                                propeller.anim_rate = spin_rate;
                                // ref: AttachmentPropogateColor -- the rotor
                                // takes the body's colour (chill / flash / fade)
                                let color = pvz_ui::entity_anim::zombie_color(zombie);
                                propeller.color_override = color.color;
                                propeller.extra_additive_color = color.extra_additive;
                                propeller.enable_extra_additive_draw = color.enable_extra_additive;
                                let propeller_commands =
                                    propeller.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
                                // draw it in the body's track order right after
                                // `hat`, like the C++ attachment draw
                                let insert_at = commands
                                    .iter()
                                    .position(|command| {
                                        command.render_group == pvz_reanim::RENDER_GROUP_NORMAL
                                            && command.track_index > hat_index
                                    })
                                    .or_else(|| {
                                        commands
                                            .iter()
                                            .rposition(|command| {
                                                command.render_group
                                                    == pvz_reanim::RENDER_GROUP_NORMAL
                                            })
                                            .map(|index| index + 1)
                                    })
                                    .unwrap_or(0);
                                commands.splice(insert_at..insert_at, propeller_commands);
                            }
                        }
                    }
                }
            }
        }
        // ref: Plant::UpdateTanglekelp (Plant.cpp:1209-1227) -- the grab
        // reanimation is attached to the zombie's attachment id, which the
        // zombie moves to its own position every update (Zombie.cpp:4392).
        // It draws after the body inside the zombie's render item, plays
        // anim_grab once-and-hold at 24 fps, and is removed with the zombie.
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Zombie {
            if let Some(zombie) = board.zombies.get_at(item.index) {
                let held_by_kelp = board.plants.iter().any(|(_, plant)| {
                    !plant.dead
                        && plant.seed_type == pvz_core::enums::SeedType::SeedTanglekelp
                        && plant.target_zombie_index == Some(item.index as usize)
                });
                if held_by_kelp {
                    if let Some(grab_path) = pvz_core::reanim_defs::reanim_file(
                        pvz_core::reanim_defs::ReanimationType::ReanimTanglekelp,
                    ) {
                        let (offset_x, offset_y) =
                            pvz_ui::entity_draw::tangle_kelp_grab_offset(zombie);
                        let grab_tag = format!("zombie:{}:tanglekelp", item.index);
                        let body_y =
                            pvz_ui::entity_draw::zombie_draw_pos(zombie).body_y;
                        if let Some(grab) = store.reanim_instance(
                            grab_path,
                            &grab_tag,
                            "anim_grab",
                            pvz_reanim::ReanimLoopType::PlayOnceAndHold,
                            24.0,
                        ) {
                            let overlay = pvz_reanim::Matrix3::translation(
                                zombie.pos_x
                                    + offset_x
                                    + board.offset_x as f32,
                                zombie.pos_y
                                    + pvz_core::zombie::row_y_anchor(zombie.zombie_type)
                                    + offset_y
                                    + body_y,
                            );
                            grab.overlay_matrix = overlay;
                            commands.extend(
                                grab.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL),
                            );
                        }
                    }
                }
            }
        }
        // ref: Zombie::DrawReanim (Zombie.cpp:5662-5666) -- the body of a
        // zombie rising out of a grave is clipped to the ground line until
        // it has climbed into view. `None` leaves the normal unclipped path.
        let entity_clip = match item.kind {
            pvz_ui::entity_draw::RenderItemKind::Zombie => board
                .zombies
                .get_at(item.index)
                .and_then(|z| pvz_ui::entity_draw::zombie_clip_rect(z, board.offset_x)),
            // ref: LawnMower.cpp:336-339 -- the pool cleaner is clipped while
            // it sinks into or rises out of the water
            pvz_ui::entity_draw::RenderItemKind::Mower => board
                .lawn_mowers
                .get_at(item.index)
                .and_then(|m| pvz_ui::entity_draw::mower_clip_rect(m, board.offset_x)),
            _ => None,
        };
        let previous_clip = list.clip;
        if let Some(clip) = entity_clip {
            list.clip = Some(clip);
        }
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &commands,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );

        // ref: Plant.cpp:219-287 -- the pea family's head (and the split /
        // three heads) are separate animations layered over the body, each a
        // reanimation of its own. The port gives each head layer its own
        // instance (`plant:{id}:head:{layer}`) so it never disturbs the body
        // instance -- the shared-reanimation bug made the *next* plant lose
        // its base.
        //
        // The C++ then calls `AttachToAnotherReanimation(body, track)`, which
        // re-parents the head to a *body track*: the head has to ride the
        // stem's current transform, not sit at the entity's placement. Drawing
        // the head at the same transform as the body is why the pea shooter's
        // stem swung while its head hung motionless in the air.
        if entity_clip.is_some() {
            list.clip = previous_clip;
        }

        for layer in place.extra_layers {
            let head_tag = format!("plant:{}:head:{}", item.index, layer);
            // ref: Plant.cpp:742-851 -- a shooting pea swaps its head layer to
            // the shooting track and back to `anim_head_idle` when the counter
            // runs out; the threepeater and split pea name their own tracks.
            let head = board
                .plants
                .get_at(item.index)
                .map(|plant| {
                    let anim = pvz_ui::entity_anim::plant_head_animation(plant, layer);
                    pvz_ui::entity_anim::zen_garden_head_animation(plant, anim)
                })
                .unwrap_or_else(idle_body_animation);
            // ref: Plant.cpp:233-283 + Reanimator.cpp:1021-1034 -- the head's
            // overlay is the attach track's attachment matrix, which already
            // carries the plant's placement (the body's own overlay goes into
            // it). Without a resolvable track the head falls back to the
            // entity placement, which is what it drew with before.
            let attach_overlay =
                head_attach_overlay(store, path, &body_tag, layer).unwrap_or(placement_overlay);
            let Some(extra) = draw(store, &head_tag, head, 0.0, attach_overlay) else {
                continue;
            };
            let sprite_of = |id: &str| store.sprite_of(id);
            pvz_render::build_reanim_list(
                list,
                &extra,
                &sprite_of,
                &canvas,
                pvz_render::DrawMode::Normal,
            );
        }
    }
    // ref: Board::DrawGameObjects 6216 -- the zen tools and Stinky
    if board_level_extras && board.game_mode == pvz_core::enums::GameMode::GamemodeChallengeZenGarden {
        draw_zen_grid_items(board, store, list, canvas);
    }
}

/// ref: Board::DrawGameObjects (6216) -- the zen tools and Stinky ride the
/// board's grid-item array; the port keeps them in the zen runtime.
fn draw_zen_grid_items(
    board: &pvz_core::board::Board,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    use pvz_core::enums::{GridItemState, GridItemType};
    use pvz_core::reanim_defs::ReanimationType;
    for (index, item) in board.zen.grid_items.iter().enumerate() {
        if item.dead {
            continue;
        }
        let reanim_type = match item.grid_item_type {
            GridItemType::GriditemStinky => ReanimationType::ReanimStinky,
            GridItemType::GriditemZenTool => match item.grid_item_state {
                GridItemState::GriditemStateZenToolWateringCan
                | GridItemState::GriditemStateZenToolGoldWateringCan => {
                    ReanimationType::ReanimZengardenWateringcan
                }
                GridItemState::GriditemStateZenToolFertilizer => {
                    ReanimationType::ReanimZengardenFertilizer
                }
                GridItemState::GriditemStateZenToolBugSpray => {
                    ReanimationType::ReanimZengardenBugspray
                }
                GridItemState::GriditemStateZenToolPhonograph => {
                    ReanimationType::ReanimZengardenPhonograph
                }
                _ => continue,
            },
            _ => continue,
        };
        let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) else {
            continue;
        };
        let tag = format!("zen_item:{}", index);
        let Some(reanim) = store.whole_reanim_instance(path, &tag, 12.0) else {
            continue;
        };
        reanim.overlay_matrix = pvz_reanim::Matrix3::translation(
            item.pos_x + board.offset_x as f32,
            item.pos_y,
        );
        let commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &commands,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }
}

/// The matrix a plant's head layer rides on.
///
/// // ref: `Plant::PlantInitialize` (Plant.cpp:233-283) --
/// `aHeadReanim->AttachToAnotherReanimation(aBodyReanim, track)` binds the head
/// to one body track, and `Reanimation::GetAttachmentOverlayMatrix`
/// (Reanimator.cpp:1021-1034) turns that track's current pose into the matrix
/// the attachment draws with. `None` when the body instance or its track is
/// missing, so the caller can keep the head at the entity placement.
fn head_attach_overlay(
    store: &mut AssetStore,
    path: &str,
    body_tag: &str,
    layer: &str,
) -> Option<pvz_reanim::Matrix3> {
    if let Some(track) = pvz_ui::entity_draw::plant_head_attach_track(layer) {
        if let Some(overlay) = track_attach_overlay(store, path, body_tag, track) {
            return Some(overlay);
        }
    }
    track_attach_overlay(store, path, body_tag, "anim_stem")
        .or_else(|| track_attach_overlay(store, path, body_tag, "anim_idle"))
}

/// The matrix one body track hands to an attachment.
///
/// // ref: `AttachToAnotherReanimation` + `GetAttachmentOverlayMatrix`
/// (Reanimator.cpp:1021-1034) -- an attached reanimation draws under the
/// track's current pose instead of the entity's own placement.
fn track_attach_overlay(
    store: &mut AssetStore,
    path: &str,
    body_tag: &str,
    track: &str,
) -> Option<pvz_reanim::Matrix3> {
    let body = store.reanim_instance_by_key(&format!("{}#{}", path, body_tag))?;
    let index = body.find_track_index(track)?;
    Some(body.attachment_overlay_matrix(index))
}

/// Decode everything the current overlay screen draws with.
///
/// The sprite table is copied into the render list before the scene draws, so
/// an image registered later would resolve to an index the list does not have.
/// // ref: PvzpLoadResources -- the C++ loads a screen's group on entry
fn preload_overlay(session: &AppSession, store: &mut AssetStore) {
    match session.scene {
        Scene::Overlay(OverlayKind::Options) => {
            // ref: NewOptionsDialog.cpp:69-78 -- the slider/checkbox/button art
            // has to be decoded before the sprite table is copied, or the quads
            // resolve to an out-of-range index and the whole panel stays blank
            for id in [
                pvz_ui::options_draw::IMAGE_OPTIONS_MENUBACK,
                pvz_ui::options_draw::IMAGE_OPTIONS_SLIDERSLOT,
                pvz_ui::options_draw::IMAGE_OPTIONS_SLIDERKNOB2,
                pvz_ui::options_draw::IMAGE_OPTIONS_CHECKBOX0,
                pvz_ui::options_draw::IMAGE_OPTIONS_CHECKBOX1,
                pvz_ui::options_draw::IMAGE_OPTIONS_BACKTOGAMEBUTTON0,
                pvz_ui::options_draw::IMAGE_OPTIONS_BACKTOGAMEBUTTON2,
                // ref: NewOptionsDialog.cpp:45-47 -- the three stone plates
                // (View Almanac / Restart Level / Main Menu) are plain
                // `MakeButton`s, so they draw with the dialog's stone slices
                pvz_ui::dialog::IMAGE_BUTTON_LEFT,
                pvz_ui::dialog::IMAGE_BUTTON_MIDDLE,
                pvz_ui::dialog::IMAGE_BUTTON_RIGHT,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_LEFT,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_MIDDLE,
                pvz_ui::dialog::IMAGE_BUTTON_DOWN_RIGHT,
            ] {
                store.ensure_resolved(id);
            }
            for font in [
                pvz_ui::options_draw::FONT_DWARVENTODCRAFT18,
                // ref: GameButton.cpp:70 -- the stone plates' own label font
                pvz_ui::dialog::FONT_BUTTON,
                pvz_ui::dialog::FONT_BUTTON_HILITE,
                // ref: NewOptionsDialog.cpp:64 -- the OK button's own font
                pvz_ui::options_draw::FONT_DWARVENTODCRAFT36GREENINSET,
                pvz_ui::options_draw::FONT_DWARVENTODCRAFT36BRIGHTGREENINSET,
            ] {
                store.ensure_font_decoded(font);
            }
        }
        Scene::Overlay(OverlayKind::Store) => {
            // ref: StoreScreen::StoreScreen (82-161) -- the store's art group
            // loads when the dialog opens, before anything draws. The ids have
            // to be registered before the sprite table is copied below.
            for id in [
                pvz_ui::store_draw::IMAGE_STORE_BACKGROUND,
                pvz_ui::store_draw::IMAGE_STORE_BACKGROUNDNIGHT,
                pvz_ui::store_draw::IMAGE_STORE_CAR,
                pvz_ui::store_draw::IMAGE_STORE_CAR_NIGHT,
                pvz_ui::store_draw::IMAGE_STORE_CARCLOSED,
                pvz_ui::store_draw::IMAGE_STORE_CARCLOSED_NIGHT,
                pvz_ui::store_draw::IMAGE_STORE_HATCHBACKOPEN,
                pvz_ui::store_draw::IMAGE_STORE_SIGN,
                pvz_ui::store_draw::IMAGE_STORE_PRICETAG,
                pvz_ui::store_draw::IMAGE_COINBANK,
                pvz_ui::store_draw::IMAGE_SEEDPACKETFLASH,
                pvz_ui::store_draw::IMAGE_STORE_MAINMENUBUTTON,
                pvz_ui::store_draw::IMAGE_STORE_MAINMENUBUTTONHIGHLIGHT,
                pvz_ui::store_draw::IMAGE_STORE_MAINMENUBUTTONDOWN,
                pvz_ui::store_draw::IMAGE_STORE_PREVBUTTON,
                pvz_ui::store_draw::IMAGE_STORE_PREVBUTTONHIGHLIGHT,
                pvz_ui::store_draw::IMAGE_STORE_PREVBUTTONDISABLED,
                pvz_ui::store_draw::IMAGE_STORE_NEXTBUTTON,
                pvz_ui::store_draw::IMAGE_STORE_NEXTBUTTONHIGHLIGHT,
                pvz_ui::store_draw::IMAGE_STORE_NEXTBUTTONDISABLED,
                pvz_ui::draw_packet::IMAGE_SEEDS,
                pvz_ui::draw_packet::IMAGE_PACKET_PLANTS,
            ] {
                store.ensure_resolved(id);
            }
            for font in [
                pvz_ui::store_draw::FONT_BRIANNETOD12,
                pvz_ui::store_draw::FONT_CONTINUUMBOLD14,
                pvz_ui::store_draw::FONT_HOUSEOFTERROR16,
                pvz_ui::store_draw::FONT_HOUSEOFTERROR20,
            ] {
                store.ensure_font_decoded(font);
            }
            for item in pvz_core::enums::StoreItem::ALL {
                if let Some((image, _, _)) = pvz_ui::store_draw::item_icon(item) {
                    store.ensure_resolved(image);
                }
            }
            // Seed packets and the potted-plant icon draw plant reanimations.
            for seed in store_plant_seeds() {
                if let Some(path) =
                    pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(seed))
                {
                    store.reanim_mut(path);
                }
            }
            if let Some(path) = pvz_core::reanim_defs::reanim_file(
                pvz_core::reanim_defs::coin_reanim(pvz_core::enums::CoinType::CoinDiamond),
            ) {
                store.reanim_whole(path);
            }
        }
        Scene::Overlay(OverlayKind::Help) => {
            let level = session.player.as_ref().map(|p| p.level).unwrap_or(1);
            let award = pvz_core::enums::AwardType::AwardHelpZombienote;
            let paper = pvz_ui::award::is_paper_note(award, level);
            for id in pvz_ui::award::scene_images(award, level, paper) {
                store.ensure_resolved(id);
            }
            for font in [
                pvz_ui::award::FONT_DWARVENTODCRAFT24,
                pvz_ui::award::FONT_DWARVENTODCRAFT18YELLOW,
                pvz_ui::award::FONT_DWARVENTODCRAFT15,
                pvz_ui::award::FONT_BRIANNETOD16,
                pvz_ui::award::FONT_BRIANNETOD12,
                pvz_ui::award::FONT_HOUSEOFTERROR20,
            ] {
                store.ensure_font_decoded(font);
            }
        }
        Scene::Overlay(OverlayKind::Achievements) => {
            for id in [
                pvz_ui::achievements::IMAGE_SELECTORSCREEN_ACHIEVEMENTS_BG,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_HOLE_TILE,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_ICONS,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_MORE_ROCK,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_MORE_BUTTON,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_MORE_BUTTON_HIGHLIGHT,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_TOP_BUTTON,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_TOP_BUTTON_HIGHLIGHT,
                pvz_ui::achievements::IMAGE_ACHEESEMENTS_BACK_HIGHLIGHT,
            ] {
                store.ensure_resolved(id);
            }
            for (image, _) in pvz_ui::achievements::SCROLL_LOGOS {
                store.ensure_resolved(image);
            }
            for font in [
                pvz_ui::achievements::FONT_DWARVENTODCRAFT15,
                pvz_ui::achievements::FONT_DWARVENTODCRAFT12,
            ] {
                store.ensure_font_decoded(font);
            }
        }
        Scene::Overlay(OverlayKind::Zombatar) => {
            for id in pvz_ui::zombatar_screen::scene_images() {
                store.ensure_resolved(id);
            }
            for page in pvz_core::zombatar::ZombatarPage::ALL {
                for image in pvz_ui::zombatar_screen::page_part_images(page) {
                    store.ensure_resolved(&image);
                }
            }
            for font in [
                pvz_ui::zombatar_screen::FONT_BRIANNETOD12,
                pvz_ui::zombatar_screen::FONT_DWARVENTODCRAFT12,
                pvz_ui::zombatar_screen::FONT_DWARVENTODCRAFT15,
                pvz_ui::zombatar_screen::FONT_HOUSEOFTERROR28,
                pvz_ui::zombatar_screen::FONT_CONTINUUMBOLD14,
            ] {
                store.ensure_font_decoded(font);
            }
        }
        Scene::Overlay(OverlayKind::Challenge) => {
            // ref: ChallengeScreen::ChallengeScreen 128-131 -- DelayLoad_ChallengeScreen
            for id in pvz_ui::challenge_screen::scene_images() {
                store.ensure_resolved(id);
            }
            for font in [
                pvz_ui::challenge_screen::FONT_TITLE,
                pvz_ui::challenge_screen::FONT_TROPHY_COUNT,
                pvz_ui::challenge_screen::FONT_TILE,
                pvz_ui::challenge_screen::FONT_RECORD,
                pvz_ui::challenge_screen::FONT_RECORD_OUTLINE,
            ] {
                store.ensure_font_decoded(font);
            }
        }
        // ref: AlmanacDialog::AlmanacDialog (41-104) -- the delay-loaded
        // almanac group brings the showcase reanimations' images in before the
        // screen draws
        Scene::Overlay(OverlayKind::Almanac { .. }) => preload_almanac_reanims(session, store),
        _ => {}
    }

    // a modal box can sit over any scene, so its art registers whatever the
    // scene is (the sprite table is copied after this function returns)
    if session.dialog.is_some()
        || session.user_dialog.is_some()
        || session.new_user_dialog.is_some()
    {
        for id in pvz_ui::dialog::scene_images() {
            store.ensure_resolved(id);
        }
        for font in [
            pvz_ui::dialog::FONT_HEADER,
            pvz_ui::dialog::FONT_LINES,
            pvz_ui::dialog::FONT_BUTTON,
            pvz_ui::user_dialog::FONT_LIST,
        ] {
            store.ensure_font_decoded(font);
        }
    }
}

/// Register the almanac's showcase and grid reanimations before the sprite
/// table is copied into the render list.
///
/// // ref: AlmanacDialog::AlmanacDialog (41-104) -- the dialog delay-loads its
/// art group; the showcase Plant/Zombie and the packet portraits are
/// reanimations whose image ids must exist before the draw.
fn preload_almanac_reanims(session: &AppSession, store: &mut AssetStore) {
    use pvz_ui::almanac::AlmanacContext;
    let Some(dialog) = session.almanac.as_ref() else {
        return;
    };
    let mut seeds: Vec<pvz_core::enums::SeedType> = (0..pvz_ui::almanac::NUM_ALMANAC_SEEDS)
        .filter_map(|value| pvz_core::enums::SeedType::try_from(value).ok())
        .filter(|seed| {
            *seed != pvz_core::enums::SeedType::SeedNone
                && AlmanacContext::has_seed_type(session, *seed)
        })
        .collect();
    seeds.push(pvz_core::enums::SeedType::SeedSunflower);
    seeds.push(dialog.selected_seed);
    seeds.sort_by_key(|seed| *seed as i32);
    seeds.dedup();
    for seed in seeds {
        let reanim_type = pvz_core::reanim_defs::plant_reanim(seed);
        let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) else {
            continue;
        };
        for (i, layer) in plant_portrait_layers(seed).iter().enumerate() {
            let tag = format!("almanac_plant:{i}");
            let _ =
                store.reanim_instance(path, &tag, layer, pvz_reanim::ReanimLoopType::Loop, 12.0);
        }
    }
    use pvz_core::enums::ZombieType;
    let register = |store: &mut AssetStore, zombie_type: ZombieType, tag_prefix: &str| {
        let reanim_type = pvz_core::reanim_defs::zombie_reanim(zombie_type);
        let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) else {
            return;
        };
        let layer = if zombie_type == ZombieType::ZombiePogo {
            "anim_pogo"
        } else {
            "anim_idle"
        };
        let tag = format!("{tag_prefix}:{}", zombie_type as i32);
        let _ = store.reanim_instance(path, &tag, layer, pvz_reanim::ReanimLoopType::Loop, 12.0);
        // ref: Zombie.cpp:587-591 -- the flag itself is a separate REANIM_FLAG
        // instance; its art has to be registered before the sprite snapshot too
        if zombie_type == ZombieType::ZombieFlag {
            if let Some(flag_path) = pvz_core::reanim_defs::reanim_file(
                pvz_core::reanim_defs::ReanimationType::ReanimFlag,
            ) {
                let flag_tag = format!("{tag_prefix}:{}:flag", zombie_type as i32);
                let _ = store.reanim_instance(
                    flag_path,
                    &flag_tag,
                    "Zombie_flag",
                    pvz_reanim::ReanimLoopType::Loop,
                    15.0,
                );
            }
        }
    };
    match dialog.open_page {
        pvz_ui::almanac::AlmanacPage::AlmanacPageIndex => {
            register(store, ZombieType::ZombieNormal, "almanac_zombie");
        }
        pvz_ui::almanac::AlmanacPage::AlmanacPageZombies => {
            let mut seen: Vec<ZombieType> = Vec::new();
            for (zombie, shown) in pvz_ui::almanac::zombie_windows(session) {
                if !shown {
                    continue;
                }
                let (draw_type, _) = pvz_ui::almanac::zombie_thumbnail_draw(zombie);
                if seen.contains(&draw_type) {
                    continue;
                }
                seen.push(draw_type);
                register(store, draw_type, "almanac_thumb");
            }
            register(store, dialog.selected_zombie, "almanac_zombie");
        }
        _ => {}
    }
}

/// The animation layers a seed's cached portrait frame is composed of.
///
/// // ref: ReanimationLawn.cpp:236-255 (`MakeCachedPlantFrame`) -- the body is
/// always `anim_idle`; the pea family adds `anim_head_idle`, the split pea a
/// second head layer, and the threepeater its three heads.
fn plant_portrait_layers(seed: pvz_core::enums::SeedType) -> &'static [&'static str] {
    use pvz_core::enums::SeedType::*;
    match seed {
        SeedPeashooter | SeedSnowpea | SeedRepeater | SeedLeftpeater | SeedGatlingpea => {
            &["anim_idle", "anim_head_idle"]
        }
        SeedSplitpea => &["anim_idle", "anim_head_idle", "anim_splitpea_idle"],
        SeedThreepeater => &[
            "anim_idle",
            "anim_head_idle1",
            "anim_head_idle3",
            "anim_head_idle2",
        ],
        _ => &["anim_idle"],
    }
}

/// Load the plant reanimations the seed packets draw as their portraits.
///
/// // ref: SeedPacket.cpp:277-283 -> `Plant::DrawSeedType` -- a packet's portrait
/// is the plant's reanimation. A first load registers the image ids it draws
/// with, so this must run before the sprite table is copied into the list;
/// otherwise the packet paints its card and nothing else.
/// One seed's plant layers as plain draw commands (no transform applied).
///
/// // ref: ReanimationLawn.cpp:236-255 (MakeCachedPlantFrame) -- the cached
/// plant frame is *several* animation layers composed in order: the body
/// (anim_idle), then the head for the pea family, the split head pair, or the
/// three heads. Drawing only anim_idle gives a headless plant.
fn plant_portrait_commands(
    store: &mut AssetStore,
    seed: pvz_core::enums::SeedType,
) -> Option<Vec<pvz_reanim::DrawCommand>> {
    let reanim_type = pvz_core::reanim_defs::plant_reanim(seed);
    let path = pvz_core::reanim_defs::reanim_file(reanim_type)?;
    let mut commands = Vec::new();
    for layer in plant_portrait_layers(seed) {
        let Some(reanim) =
            store.reanim_mut_with(path, layer, pvz_reanim::ReanimLoopType::Loop, 12.0)
        else {
            continue;
        };
        commands.extend(reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL));
    }
    // ref: ReanimationLawn.cpp:230-235 -- the packet caches the explode-o-nut
    // portrait colorized red (SetColorizeImages + SetColor(255, 64, 64) feed a
    // colour override that multiplies every track). Without it the card paints
    // a plain wall-nut, indistinguishable from its normal cousin.
    if seed == pvz_core::enums::SeedType::SeedExplodeONut {
        for command in &mut commands {
            command.tint = [
                command.tint[0],
                command.tint[1] * (64.0 / 255.0),
                command.tint[2] * (64.0 / 255.0),
            ];
        }
    }
    if commands.is_empty() {
        None
    } else {
        Some(commands)
    }
}

/// Translate and scale one command list.
/// // ref: Plant.cpp:280-281 -- the caller places the plant with a Graphics
/// translate/scale; this is the port's equivalent matrix.
fn placed_commands(
    commands: &[pvz_reanim::DrawCommand],
    x: f32,
    y: f32,
    scale: f32,
) -> Vec<pvz_reanim::DrawCommand> {
    let mut transform = pvz_reanim::Matrix3::identity();
    transform.m00 = scale;
    transform.m11 = scale;
    transform.m02 = x;
    transform.m12 = y;
    commands
        .iter()
        .map(|command| {
            let mut out = command.clone();
            out.matrix = pvz_reanim::Matrix3::multiply(&transform, &command.matrix);
            out
        })
        .collect()
}

fn preload_seed_portraits(session: &AppSession, store: &mut AssetStore) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    for packet in board
        .seed_packets
        .iter()
        .take(board.seed_bank.num_packets.max(0) as usize)
    {
        let seed = if packet.packet_type == pvz_core::enums::SeedType::SeedImitater
            && packet.imitater_type != pvz_core::enums::SeedType::SeedNone
        {
            packet.imitater_type
        } else {
            packet.packet_type
        };
        if seed == pvz_core::enums::SeedType::SeedNone
            || pvz_ui::draw_packet::packet_plants_cel(seed).is_some()
            || !pvz_ui::draw_packet::draws_portrait(seed)
        {
            continue;
        }
        let reanim_type = pvz_core::reanim_defs::plant_reanim(seed);
        if let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) {
            let _ = store.reanim_mut(path);
        }
    }
    // the seed in hand draws the same reanimation (CursorObject::Draw 186-205),
    // and it has to be registered before the sprite table is copied or the
    // plant the player is carrying would come up empty
    if let Some(seed) = cursor_seed(board) {
        let reanim_type = pvz_core::reanim_defs::plant_reanim(seed);
        if let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) {
            let _ = store.reanim_mut(path);
        }
    }
}

/// Load every plant reanimation the chooser's seed cards paint.
///
/// The chooser draws a card per *owned* seed (SeedChooserScreen.cpp:352-408),
/// so the set is the chooser's own slots rather than the board's seed bank.
/// Loading here (before the sprite table is copied) is what stops the grid from
/// coming up as empty cards.
fn preload_chooser_portraits(session: &AppSession, store: &mut AssetStore) {
    let Some(chooser) = session.chooser.as_ref() else {
        return;
    };
    let mut wanted: Vec<pvz_core::enums::SeedType> = Vec::new();
    for chosen in &chooser.chosen_seeds {
        if !ChooserContext::has_seed_type(session, chosen.seed_type) {
            continue;
        }
        let seed = if chosen.seed_type == pvz_core::enums::SeedType::SeedImitater
            && chosen.imitater_type != pvz_core::enums::SeedType::SeedNone
        {
            chosen.imitater_type
        } else {
            chosen.seed_type
        };
        if seed == pvz_core::enums::SeedType::SeedNone
            || pvz_ui::draw_packet::packet_plants_cel(seed).is_some()
            || !pvz_ui::draw_packet::draws_portrait(seed)
            || wanted.contains(&seed)
        {
            continue;
        }
        let reanim_type = pvz_core::reanim_defs::plant_reanim(seed);
        if let Some(path) = pvz_core::reanim_defs::reanim_file(reanim_type) {
            let _ = store.reanim_mut(path);
        }
        wanted.push(seed);
    }
}

/// The plant type the cursor is carrying, with the imitater resolved.
fn cursor_seed(board: &pvz_core::board::Board) -> Option<pvz_core::enums::SeedType> {
    let cursor = board.cursor_plant?;
    let seed = if cursor.seed_type == pvz_core::enums::SeedType::SeedImitater
        && cursor.imitater_type != pvz_core::enums::SeedType::SeedNone
    {
        cursor.imitater_type
    } else {
        cursor.seed_type
    };
    (seed != pvz_core::enums::SeedType::SeedNone).then_some(seed)
}

/// Load Crazy Dave, his bubble art and his two fonts before the
/// sprite table is copied.
/// // ref: `LawnApp::DrawCrazyDave` (2885-2938)
///
/// The draw path used to touch all three lazily *during* the frame, but the
/// render list's sprite table is a snapshot taken before the scene draws:
/// the reanimation registered its image ids after the copy, so every track
/// resolved to nothing and Dave came up invisible apart from the few mouth
/// cels `crazy_dave::scene_images` happened to resolve up front.
fn preload_crazy_dave(session: &AppSession, store: &mut AssetStore) {
    if !session.crazy_dave.is_on_screen() {
        return;
    }
    for id in pvz_ui::crazy_dave::scene_images() {
        store.ensure_resolved(id);
    }
    // ref: 2909-2933 -- the bubble text and the "click to continue" caption
    for font in [
        pvz_ui::crazy_dave::FONT_BRIANNETOD16,
        pvz_ui::crazy_dave::FONT_PICO129,
    ] {
        store.ensure_font_decoded(font);
    }
    let Some(path) =
        pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimCrazyDave)
    else {
        return;
    };
    let anim = session.crazy_dave.anim;
    let loop_type = match anim.loop_type {
        pvz_ui::crazy_dave::DaveLoop::Loop => pvz_reanim::ReanimLoopType::Loop,
        pvz_ui::crazy_dave::DaveLoop::PlayOnceAndHold => {
            pvz_reanim::ReanimLoopType::PlayOnceAndHold
        }
    };
    let _ = store.reanim_mut_with(path, anim.name, loop_type, anim.rate);
}

/// Load the intro's screen-space reanimations before the sprite table is
/// copied, so the ids they name have an index inside the list.
/// // ref: CutScene.cpp:1202-1224 / 1306-1314
fn preload_cutscene_reanims(session: &AppSession, store: &mut AssetStore) {
    for entry in session
        .cutscene_reanims
        .iter()
        .chain(session.title_reanims.iter())
        .chain(session.zombies_won_reanim.iter())
        .chain(session.final_wave_reanim.iter())
    {
        if store.reanim_get_mut(entry.path).is_none() {
            // // ref: ReanimationInitialize (Reanimator.cpp:397-420) -- the cut
            // scene adds these with a bare `AddReanimation`, so they play their
            // whole definition (the sod roll has no named animation layer: its
            // travel is the frame animation).
            let _ = store.reanim_whole(entry.path);
        }
    }
}

/// Draw one list of screen-space reanimation instances.
///
/// Each entry carries its own playback phase and scale because the asset store
/// keeps a single `Reanimation` per pak path: the loading bar's five sprouts
/// share `LoadBar_sprout.reanim` but are born many ticks apart, so the store's
/// instance is re-aimed at the entry's phase right before it emits commands.
///
/// // ref: `Reanimation::OverrideScale` -- the C++ writes the scale straight
/// into the overlay matrix (m00/m11) and leaves the translation (m02/m12), which
/// is what the port's `Matrix3::translation` + m00/m11 fields reproduce.
fn draw_reanim_entries(
    entries: &[CutsceneReanim],
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    for entry in entries {
        // the borrow of the reanimation ends before the sprite table is read
        let commands = {
            // // ref: ReanimationInitialize (Reanimator.cpp:397-420) -- a bare
            // AddReanimation plays the whole definition, so every track runs
            // over the definition's full frame span.
            let Some(reanim) = store.reanim_whole(entry.path) else {
                continue;
            };
            // the entry's layer / colour / loop / rate (the shake offsets the
            // update tick already rolled are left alone here)
            crate::scene::configure_screen_reanim(reanim, entry, false);
            let mut overlay = pvz_reanim::Matrix3::translation(entry.x, entry.y);
            overlay.m00 = entry.scale_x;
            overlay.m11 = entry.scale_y;
            reanim.overlay_matrix = overlay;
            reanim.anim_time = entry.anim_time;
            reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
        };
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &commands,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }
}

/// The intro's screen-space reanimations below the fog (the sod roll, added at
/// RENDER_LAYER_TOP = 400000). // ref: CutScene.cpp:1202-1224
///
/// The Ready-Set-Plant banner is added at RENDER_LAYER_SCREEN_FADE
/// (CutScene.cpp:1308, 900000, above the fog), so it is deferred to the
/// z-sorted screen-layer pass (`draw_ready_set_plant_banner`).
fn draw_cutscene_reanims(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    for entry in &session.cutscene_reanims {
        if entry.path == READY_SET_PLANT_PATH {
            continue;
        }
        draw_reanim_entries(std::slice::from_ref(entry), store, list, canvas);
    }
}

/// ref: CutScene.cpp:1306-1314 -- the Ready-Set-Plant banner, drawn on the
/// screen-fade layer above the night-fog veil.
fn draw_ready_set_plant_banner(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    for entry in &session.cutscene_reanims {
        if entry.path != READY_SET_PLANT_PATH {
            continue;
        }
        draw_reanim_entries(std::slice::from_ref(entry), store, list, canvas);
    }
}

/// The title screen's loading-bar sprouts and zombie head.
/// // ref: TitleScreen.cpp:206-209 -- `mEffectSystem` draws its reanimation
/// list over the dirt/grass bar and under the start label.
fn draw_title_reanims(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    draw_reanim_entries(&session.title_reanims, store, list, canvas);
}

/// Crazy Dave and his speech bubble.
/// // ref: LawnApp::DrawCrazyDave (LawnApp.cpp:2885-2938)
fn draw_crazy_dave_over(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    if !session.crazy_dave.is_on_screen() {
        return;
    }
    for id in pvz_ui::crazy_dave::scene_images() {
        store.ensure_resolved(id);
    }
    for font in [
        pvz_ui::crazy_dave::FONT_BRIANNETOD16,
        pvz_ui::crazy_dave::FONT_PICO129,
    ] {
        store.ensure_font_decoded(font);
    }

    // ref: 2937 -- Dave himself, drawn under the bubble
    let dave_path =
        pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimCrazyDave);
    if let Some(path) = dave_path {
        let anim = session.crazy_dave.anim;
        let loop_type = match anim.loop_type {
            pvz_ui::crazy_dave::DaveLoop::Loop => pvz_reanim::ReanimLoopType::Loop,
            pvz_ui::crazy_dave::DaveLoop::PlayOnceAndHold => {
                pvz_reanim::ReanimLoopType::PlayOnceAndHold
            }
        };
        let mouth = session.crazy_dave.mouth_override;
        let color = session.crazy_dave.color_override;
        let commands = {
            let Some(reanim) = store.reanim_mut_with(path, anim.name, loop_type, anim.rate) else {
                return;
            };
            // ref: 2578 / 2840 -- the mouth override swaps one track's art
            if let Some(index) = reanim.find_track_index(pvz_ui::crazy_dave::TRACK_DAVE_MOUTHS) {
                if let Some(instance) = reanim.track_instances.get_mut(index) {
                    instance.image_override = mouth.map(str::to_string);
                }
            }
            // ref: 2468-2471 -- the storm colour override
            if let Some(rgba) = color {
                reanim.color_override = rgba;
            }
            reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
        };
        let sprite_of = |id: &str| store.sprite_of(id);
        pvz_render::build_reanim_list(
            list,
            &commands,
            &sprite_of,
            &canvas,
            pvz_render::DrawMode::Normal,
        );
    }

    // ref: 2891-2934 -- the bubble and its text over Dave
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    let mut jitter = |bound: i32| (session.scene_age % bound.max(1)).min(1);
    let strings = |key: &str, default: &str| {
        if key == "CLICK_TO_CONTINUE" {
            default.to_string()
        } else {
            key.to_string()
        }
    };
    pvz_ui::crazy_dave::draw_crazy_dave(
        &mut rc,
        &session.crazy_dave,
        pvz_ui::crazy_dave::DaveContext::Board,
        &mut jitter,
        &strings,
    );
}

/// Draw one frame of a board-level charred-corpse reanimation.
///
/// // ref: Zombie::ApplyBurn (Zombie.cpp:8724-8802) creates the reanimation
/// through `mApp->AddReanimation`; Board::DrawGameObjects (6441-6446) paints
/// every live non-attachment reanimation at its `mRenderOrder`. The instance
/// plays its whole definition once (`REANIM_PLAY_ONCE`) at the definition
/// FPS scaled by the burn's `RandRangeFloat(0.9, 1.1)` and is no longer drawn
/// once it marks itself dead.
fn draw_charred_reanim(
    board: &pvz_core::board::Board,
    index: u32,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(entry) = board.charred_reanims.get(index as usize) else {
        return;
    };
    let Some(path) = pvz_core::reanim_defs::reanim_file(entry.corpse.reanim_type) else {
        return;
    };
    let tag = format!("charred:{}", entry.id);
    let Some(reanim) = store.spawn_effect_reanim(
        path,
        &tag,
        entry.corpse.anim_rate_factor,
        entry.corpse.layer,
        entry.corpse.blank_tracks,
    ) else {
        return;
    };
    if reanim.dead {
        return;
    }
    // ref: SetPosition + OverrideScale (Reanimator.cpp:1118-1128) -- the
    // overlay carries the charred position and the burned body's scale/mirror.
    let mut overlay = pvz_reanim::Matrix3::translation(
        entry.corpse.pos_x + board.offset_x as f32,
        entry.corpse.pos_y,
    );
    overlay.m00 = entry.corpse.scale_x;
    overlay.m11 = entry.corpse.scale_y;
    reanim.overlay_matrix = overlay;
    let commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    let sprite_of = |id: &str| store.sprite_of(id);
    pvz_render::build_reanim_list(
        list,
        &commands,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
}

/// Draw one frame of a board-level `REANIM_SPLASH` reanimation.
///
/// // ref: the `mApp->AddReanimation(..., REANIM_SPLASH)` calls in
/// Plant::UpdateSquash (Plant.cpp:1555) and Plant::UpdateTanglekelp (1247),
/// drawn at their own `mRenderOrder` by Board::DrawGameObjects (6441-6446).
fn draw_splash_reanim(
    board: &pvz_core::board::Board,
    index: u32,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(entry) = board.splash_reanims.get(index as usize) else {
        return;
    };
    let Some(path) = pvz_core::reanim_defs::reanim_file(
        pvz_core::reanim_defs::ReanimationType::ReanimSplash,
    ) else {
        return;
    };
    let tag = format!("splash:{}", entry.id);
    let Some(reanim) = store.spawn_effect_reanim(path, &tag, 1.0, None, &[]) else {
        return;
    };
    if reanim.dead {
        return;
    }
    // ref: SetPosition + OverrideScale (Reanimator.cpp:1118-1128)
    let mut overlay = pvz_reanim::Matrix3::translation(
        entry.x + board.offset_x as f32,
        entry.y,
    );
    overlay.m00 = entry.scale_x;
    overlay.m11 = entry.scale_y;
    reanim.overlay_matrix = overlay;
    let commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    let sprite_of = |id: &str| store.sprite_of(id);
    pvz_render::build_reanim_list(
        list,
        &commands,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
}

/// Draw one frame of a board-level effect reanimation queued by the logic
/// (`Board::effect_reanims`).
///
/// // ref: `Zombie::UpdateZombieDigger` (Zombie.cpp:2729-2730, 2772-2773)
/// `AddReanimation(x, y, order, REANIM_DIGGER_DIRT)` with `mAnimRate = 24`,
/// and `AddAttachedReanim(23, 93, REANIM_ZOMBIE_SURPRISE)` (2760). The C++
/// starts a bare reanimation that plays its whole definition once and is
/// drawn at its `mRenderOrder` by Board::DrawGameObjects (6191-6204).
fn draw_effect_reanim(
    board: &pvz_core::board::Board,
    index: u32,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(entry) = board.effect_reanims.get(index as usize) else {
        return;
    };
    let Some(path) = pvz_core::reanim_defs::reanim_file(entry.reanim_type) else {
        return;
    };
    let tag = format!("effect:{}", entry.id);
    let Some(reanim) = store.spawn_effect_reanim(
        path,
        &tag,
        entry.anim_rate_factor,
        None,
        &[],
    ) else {
        return;
    };
    if reanim.dead {
        return;
    }
    // ref: SetPosition -- the C++ bakes (x, y) into the overlay matrix
    // ref: SetPosition (Reanimator.cpp:1118-1122) + OverrideScale (1124-1128)
    // -- the C++ bakes x/y into m02/m12 and the per-entry scale into m00/m11.
    let mut overlay =
        pvz_reanim::Matrix3::translation(entry.x + board.offset_x as f32, entry.y);
    overlay.m00 = entry.scale_x;
    overlay.m11 = entry.scale_y;
    reanim.overlay_matrix = overlay;
    // ref: mColorOverride (Reanimator.cpp:321, 658) -- the rain splash alpha.
    reanim.color_override = entry.color_override;
    let commands = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    let sprite_of = |id: &str| store.sprite_of(id);
    pvz_render::build_reanim_list(
        list,
        &commands,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
}

/// Load every reanimation the board's entities draw with.
///
/// Called before the sprite table is copied into the render list: a reanimation
/// definition registers its image ids when it loads, and a sprite registered
/// after the copy has no index inside the list.
fn preload_board_entities(session: &AppSession, store: &mut AssetStore) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    let facts = pvz_ui::entity_draw::RenderFacts {
        // ref: `mGameScene == SCENE_PLAYING || SCENE_ZOMBIES_WON`
        playing: matches!(session.scene, Scene::Playing | Scene::ZombiesWon),
        after_seed_chooser: session.chooser.is_some(),
        click_to_continue: false,
        time_stopped: false,
        has_fog: board.stage_has_fog(),
        has_storm: board.is_stormy_night_level()
            || board.game_mode == pvz_core::enums::GameMode::GamemodeChallengeRainingSeeds,
        // ref: 6262-6274 -- the door mask only paints while a zombie is
        // walking into the house
        zombies_won: session.scene == Scene::ZombiesWon,
        has_roof: board.stage.has_roof(),
    };
    let items = pvz_ui::entity_draw::collect_render_items(board, &facts);
    // ref: Board::DrawFog (Board.cpp:7320-7366) -- the fog sheet has to be
    // decoded before the sprite table is copied or every fog cel is zero-sized.
    if facts.has_fog {
        let _ = store.ensure_resolved(IMAGE_FOG);
    }
    if facts.has_storm {
        // ref: CutScene::PreloadResources (422-426) + Challenge::DrawRain
        // (2784-2831) -- the rain sheet and the two splash definitions have to
        // be resolved before the sprite table is copied.
        let _ = store.ensure_resolved("IMAGE_RAIN");
        for reanim in [
            pvz_core::reanim_defs::ReanimationType::ReanimRainCircle,
            pvz_core::reanim_defs::ReanimationType::ReanimRainSplash,
        ] {
            if let Some(path) = pvz_core::reanim_defs::reanim_file(reanim) {
                let _ = store.reanim_whole(path);
            }
        }
    }
    let mut wanted: Vec<&'static str> = Vec::new();
    for item in &items {
        if let Some(place) =
            pvz_ui::entity_draw::placement_for(board, item, board.base.main_counter as i32)
        {
            if let Some(path) = place.reanim {
                wanted.push(path);
            }
        }
    }
    wanted.sort_unstable();
    wanted.dedup();
    for path in wanted {
        // Only a first load picks the idle: an entity whose state machine has
        // already switched the animation must keep it. Going through
        // `reanim_mut_with` unconditionally would snap every walking zombie
        // back to `anim_idle` each frame.
        // ref: Plant.cpp:165-167 / Zombie.cpp:905
        if store.reanim_get_mut(path).is_none() {
            store.reanim_mut_with(path, "anim_idle", pvz_reanim::ReanimLoopType::Loop, 12.0);
        }
    }
    // ref: Board::DrawGameObjects (Board.cpp:6191-6204) -- the charred corpse
    // reanimations are ordinary board reanimations; their definition (and
    // every image it names) must be in the store before the sprite table is
    // copied below, or the crumble draws nothing.
    for item in &items {
        if item.kind == pvz_ui::entity_draw::RenderItemKind::Reanimation {
            if let Some(entry) = board.charred_reanims.get(item.index as usize) {
                if let Some(path) = pvz_core::reanim_defs::reanim_file(entry.corpse.reanim_type) {
                    let _ = store.reanim_whole(path);
                    let _ = store.ensure_resolved("IMAGE_BLANK");
                }
            }
        }
    }
    // ref: Board::DrawGameObjects (6191-6204) -- splash reanimations name
    // the same art group; resolve it before the sprite table is copied.
    if !board.splash_reanims.is_empty() {
        if let Some(path) = pvz_core::reanim_defs::reanim_file(
            pvz_core::reanim_defs::ReanimationType::ReanimSplash,
        ) {
            let _ = store.reanim_whole(path);
        }
    }
    // ref: Board::DrawGameObjects (6191-6204) -- effect reanimations name the
    // same art groups; resolve them before the sprite table is copied.
    for entry in &board.effect_reanims {
        if let Some(path) = pvz_core::reanim_defs::reanim_file(entry.reanim_type) {
            let _ = store.reanim_whole(path);
        }
    }
    // ref: Zombie.cpp:587-591 -- a flag zombie's flag is a separate
    // reanimation; its definition has to be loaded before the sprite table is
    // copied or the first frames draw a hand holding nothing
    let has_flag = board
        .zombies
        .iter()
        .any(|(_, zombie)| zombie.zombie_type == pvz_core::enums::ZombieType::ZombieFlag);
    if has_flag {
        if let Some(path) =
            pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimFlag)
        {
            if store.reanim_get_mut(path).is_none() {
                store.reanim_mut_with(path, "Zombie_flag", pvz_reanim::ReanimLoopType::Loop, 15.0);
            }
        }
    }
    // ref: Plant::UpdateTanglekelp (Plant.cpp:1221) -- the grab reanimation
    // is REANIM_TANGLEKELP; resolve its art before the sprite table copy.
    let has_kelp_grab = board.plants.iter().any(|(_, plant)| {
        !plant.dead
            && plant.seed_type == pvz_core::enums::SeedType::SeedTanglekelp
            && plant
                .target_zombie_index
                .and_then(|index| board.zombies.get_at(index as u32))
                .is_some_and(|zombie| !zombie.dead)
    });
    if has_kelp_grab {
        if let Some(path) = pvz_core::reanim_defs::reanim_file(
            pvz_core::reanim_defs::ReanimationType::ReanimTanglekelp,
        ) {
            let _ = store.reanim_whole(path);
        }
    }
    // ref: Zombie::DrawShadow / Projectile::DrawShadow -- the ground shadows
    // are static images; decode their art before the sprite table is copied or
    // the draw emits a zero-sized quad.
    for item in &items {
        match item.kind {
            pvz_ui::entity_draw::RenderItemKind::ZombieShadow => {
                let _ = store.ensure_resolved(pvz_ui::entity_draw::IMAGE_PLANTSHADOW);
                let _ = store.ensure_resolved(pvz_ui::entity_draw::IMAGE_PLANTSHADOW2);
                let _ = store.ensure_resolved(pvz_ui::entity_draw::IMAGE_WHITEWATER_SHADOW);
            }
            pvz_ui::entity_draw::RenderItemKind::ProjectileShadow => {
                let _ = store.ensure_resolved(pvz_ui::entity_draw::IMAGE_PEA_SHADOWS);
            }
            _ => {}
        }
    }
    // ref: GridItem::DrawGraveStone (GridItem.cpp:157-199) -- the tombstone
    // and its mound are static image cels drawn by the app, not reanimations:
    // their sheets must be in the sprite-table snapshot or the draw resolves
    // to nothing.
    let has_gravestone = items.iter().any(|item| {
        item.kind == pvz_ui::entity_draw::RenderItemKind::GridItem
            && board
                .grid_items
                .get_at(item.index)
                .map(|g| g.grid_item_type == pvz_core::enums::GridItemType::GriditemGravestone)
                .unwrap_or(false)
    });
    if has_gravestone {
        let _ = store.ensure_resolved("IMAGE_TOMBSTONES");
        let _ = store.ensure_resolved("IMAGE_TOMBSTONE_MOUNDS");
    }
    // ref: GridItem::DrawCrater (GridItem.cpp:240-312) -- the crater art must
    // be in the sprite table before the copy; which of the six images draws
    // depends on the stage / pool and the fade state, so resolve them all.
    let has_crater = board.grid_items.iter().any(|(_, item)| {
        !item.dead && item.grid_item_type == pvz_core::enums::GridItemType::GriditemCrater
    });
    if has_crater {
        for id in [
            "IMAGE_CRATER",
            "IMAGE_CRATER_FADING",
            "IMAGE_CRATER_ROOF_LEFT",
            "IMAGE_CRATER_ROOF_CENTER",
            "IMAGE_CRATER_WATER_DAY",
            "IMAGE_CRATER_WATER_NIGHT",
        ] {
            let _ = store.ensure_resolved(id);
        }
    }
    // ref: Projectile::Draw -- a projectile drawn as a static sprite (the pea
    // family) has no reanimation, so its image has to be registered here or the
    // sprite table never contains it and the draw emits no quad.
    for index in 0..board.projectiles.max_used_count() {
        let Some(projectile) = board.projectiles.get_at(index) else {
            continue;
        };
        if projectile.dead {
            continue;
        }
        if let Some(img) = projectile_static_image(projectile.projectile_type) {
            let _ = store.ensure_resolved(img);
        }
    }
    // ref: CursorObject::Draw (207-209) -- the whack-a-zombie hammer cursor is
    // loaded lazily during the draw, after the sprite table has been copied.
    // Load it here so its images are in this frame's table (otherwise the
    // hammer is invisible for its first frame).
    if board.cursor_tool == Some(pvz_core::board::CursorTool::Hammer) {
        if let Some(path) =
            pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimHammer)
        {
            let _ = store.reanim_whole(path);
        }
    }
}

/// The seed bank strip rides the top-left of the board; the C++ slides it in
/// during the intro (CutScene.cpp:1017), the port paints it at rest. It draws
/// on every playing scene, the tutorial included.
/// // ref: SeedBank::Draw (SeedPacket.cpp:929-993)
fn draw_seed_bank_ui(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    // ref: SeedBank::Draw (931-934) -- the strip is hidden only while the intro
    // is still before its preload (CutScene.cpp:954-957: SCENE_LEVEL_INTRO &&
    // !mPreloaded). It slides down from above at the preload, and it is part of
    // the screen throughout the seed choosing.
    let intro_before_preload = session.scene == Scene::LevelIntro
        && session
            .cutscene
            .as_ref()
            .map(|cutscene| cutscene.is_before_preloading())
            .unwrap_or(false);
    if intro_before_preload {
        return;
    }
    // ref: SeedPacket.cpp:583 -- the packet's cost label is drawn with
    // FONT_PICO129, while the bank's sun counter uses FONT_CONTINUUMBOLD14
    // (985). Decoding only the latter left every cost label and the sun total
    // invisible: a font whose glyph atlas was never decoded emits no quads.
    store.ensure_font_decoded(pvz_ui::seed_bank_draw::FONT_CONTINUUMBOLD14);
    store.ensure_font_decoded(pvz_ui::draw_packet::FONT_PICO129);
    // ref: SeedBank::Draw reads mSeedBank and mSeedPackets live; the port keeps
    // both on the board, so the draw path just forwards them.
    let packets = board.seed_packets;
    // ref: SeedPacket.cpp:277-283 -> Plant::DrawSeedType (4099-4180) -- the
    // packet portrait is the plant's own reanimation, drawn at the packet's
    // scale and offset. The reanimation has to be touched through the asset
    // store, which the draw path already borrows immutably for its sprite
    // table, so the portraits are resolved *up front* into plain command
    // lists; the canvas hook then only replays them.
    let mut portraits: Vec<(pvz_core::enums::SeedType, Vec<pvz_reanim::DrawCommand>)> = Vec::new();
    for packet in packets
        .iter()
        .take(board.seed_bank.num_packets.max(0) as usize)
    {
        let seed = if packet.packet_type == pvz_core::enums::SeedType::SeedImitater
            && packet.imitater_type != pvz_core::enums::SeedType::SeedNone
        {
            packet.imitater_type
        } else {
            packet.packet_type
        };
        // ref: 621-630 -- a rolling slot-machine packet also paints the seed
        // rolling in underneath, so its portrait has to be resolved too.
        let next_seed = packet.slot_machining_next_seed;
        for seed in [seed, next_seed] {
            if seed == pvz_core::enums::SeedType::SeedNone
                || pvz_ui::draw_packet::packet_plants_cel(seed).is_some()
                || !pvz_ui::draw_packet::draws_portrait(seed)
                || portraits.iter().any(|(s, _)| *s == seed)
            {
                continue;
            }
            if let Some(commands) = plant_portrait_commands(store, seed) {
                portraits.push((seed, commands));
            }
        }
    }
    // the draw path's lookups are installed after the portraits resolved: a
    // first reanimation load registers its art, so it has to run before these
    // borrow the store immutably
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let portrait = |seed: pvz_core::enums::SeedType,
                    x: f32,
                    y: f32,
                    scale: f32|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        let (_, commands) = portraits.iter().find(|(s, _)| *s == seed)?;
        // ref: Plant.cpp:280-281 -- the packet scales the plant's reanimation
        // (aSeedG.mScaleX/Y = theScale * g->mScaleX) and offsets it
        Some(placed_commands(commands, x, y, scale))
    };
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    rc.portrait = Some(&portrait);
    // ref: SeedBank::Draw (SeedPacket.cpp:929-993) + SeedPacket::Draw
    // (606-684) read the board (and the app scene) live; handing the board
    // itself keeps the packet greyness / shade / cost ladder identical.
    // `scene_is_playing` mirrors mApp->mGameScene == SCENE_PLAYING: outside a
    // playing scene the packets take the bank's cut-scene darken and drop
    // their recharge shade.
    let scene_is_playing = session.scene == Scene::Playing;
    pvz_ui::seed_bank_draw::draw_seed_bank(&mut rc, board, scene_is_playing);

    // ref: Board::Draw (7190) -- DrawShovel runs right after the seed bank, on
    // the same bottom-UI layer. The plate is pinned to the bank's resting
    // position, so it is drawn in screen space like the bank itself.
    // ref: 6857-6874 -- DrawShovel skips the zen garden / tree of wisdom
    // (their own tool row draws instead). The plate itself always draws while
    // mShowShovel; only the shovel art inside it is hidden while the shovel
    // is in the cursor.
    if board.base.show_shovel
        && board.game_mode != pvz_core::enums::GameMode::GamemodeChallengeZenGarden
        && board.game_mode != pvz_core::enums::GameMode::GamemodeTreeOfWisdom
    {
        if let Some(rect) = shovel_button_rect(store, board) {
            pvz_ui::board_hud::draw_shovel_bank(&mut rc, rect);
            if board.cursor_tool != Some(pvz_core::board::CursorTool::Shovel) {
                pvz_ui::board_hud::draw_shovel_icon(&mut rc, rect);
            }
        }
    }
}

/// The coin-bank plaque with the player's money balance.
/// // ref: Board::DrawUICoinBank (Board.cpp:7197-7222)
fn draw_coin_bank_ui(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    if board.base.coin_bank_fade_count <= 0 {
        return;
    }
    // ref: 7199-7200 -- only while playing, unless Crazy Dave is up
    let dave_active = session.crazy_dave.state != pvz_core::enums::CrazyDaveState::CrazyDaveOff;
    if session.scene != Scene::Playing && !dave_active {
        return;
    }
    // ref: 7207-7210 -- the zen garden and Dave's talk move the plaque
    let relocated =
        session.game_mode == pvz_core::enums::GameMode::GamemodeChallengeZenGarden || dave_active;
    let coins = session.player.as_ref().map(|p| p.coins).unwrap_or(0);
    store.ensure_resolved(pvz_ui::board_hud::IMAGE_COINBANK);
    store.ensure_font_decoded(pvz_ui::board_hud::COIN_BANK_FONT);
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    pvz_ui::board_hud::draw_coin_bank(
        &mut rc,
        board.base.coin_bank_fade_count,
        coins,
        relocated,
        board.offset_x,
    );
}

/// The hover tooltip over the in-level seed bank.
/// // ref: `Board::Draw` (Board.cpp:7433) -- `mToolTip->Draw(g)` is the last
/// thing the board paints, after the cursor object
fn draw_board_tooltip(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    if !session.board_tooltip.visible || session.board_tooltip.label.is_empty() {
        return;
    }
    // the box is measured with these two fonts; an undecoded one emits no
    // glyph quads, which is how the box would come out empty
    store.ensure_font_decoded(pvz_ui::tooltip::FONT_TITLE);
    store.ensure_font_decoded(pvz_ui::tooltip::FONT_BODY);
    let assets: &AssetStore = store;
    let sprite_of = |id: &str| assets.sprite_of(id);
    let sizes = |id: &str| assets.size_of(id);
    let fonts = |id: &str| assets.font(id);
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    session.board_tooltip.draw(&mut rc, assets);
}

/// The planting preview under the pointer.
/// // ref: `CursorPreview::Update` (CursorObject.cpp:238-276) + `Draw` (278-342)
///
/// While a seed is in hand the original ghosts the plant onto the square under
/// the pointer, at 100/255 alpha. That ghost is the only feedback telling the
/// player where the seed will land, so the port has to paint it too.
fn draw_cursor_preview(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    let Some(seed) = cursor_seed(board) else {
        return;
    };
    // ref: 240-244 -- the preview only lives in play (or during the shovel
    // tutorial, which also runs the board)
    let interactive = session.scene == Scene::Playing
        || pvz_core::cutscene::Cutscene::is_in_shovel_tutorial(board.base.tutorial_state);
    if !interactive {
        return;
    }
    let (mouse_x, mouse_y) = session.pointer;
    let grid_x = board.pixel_to_grid_x(mouse_x);
    let grid_y = board.pixel_to_grid_y(mouse_x, mouse_y);
    if grid_x < 0
        || grid_x >= pvz_core::board::MAX_GRID_SIZE_X as i32
        || grid_y < 0
        || grid_y >= pvz_core::board::MAX_GRID_SIZE_Y as i32
    {
        return;
    }
    // ref: 253-257 -- only a legal square shows the ghost
    if board.can_plant_at(grid_x, grid_y, seed) != pvz_core::enums::PlantingReason::PlantingOk {
        return;
    }
    let Some(commands) = plant_portrait_commands(store, seed) else {
        return;
    };
    // ref: 322-324 -- the ghost sits on the square with the seed's own height
    // nudge, and is drawn at 100/255 alpha (284-285)
    let x = board.grid_to_pixel_x(grid_x) as f32;
    let y = board.grid_to_pixel_y(grid_x, grid_y) as f32
        + pvz_ui::entity_draw::plant_draw_height_offset(
            board,
            seed,
            grid_x,
            grid_y,
            false,
            board.base.main_counter as i32,
        );
    let ghost_alpha = 100.0 / 255.0;
    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let portrait = |wanted: pvz_core::enums::SeedType,
                    px: f32,
                    py: f32,
                    scale: f32|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        if wanted != seed {
            return None;
        }
        let mut commands = placed_commands(&commands, px, py, scale);
        for command in commands.iter_mut() {
            command.alpha *= ghost_alpha;
        }
        Some(commands)
    };
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    rc.portrait = Some(&portrait);
    pvz_ui::widget::Canvas::draw_seed_portrait(&mut rc, seed, x, y, 1.0, [1.0, 1.0, 1.0]);
}
/// The tool in hand, following the pointer.
/// // ref: `CursorObject::Draw` (CursorObject.cpp:80-86) + `Update` (69-71)
///
/// The cursor object is the pointer minus (25, 35) and the shovel art sits at
/// (10, -30) inside it, so the blade trails the pointer by (-15, -65). Without
/// this the player had no way to see that the shovel had been picked up at
/// all -- the plate just went back to its idle art.
fn draw_cursor(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    // ref: CursorObject::Draw (211-220) -- the cob cannon target crosshair
    // draws at the cursor object (-11, 7), i.e. pointer + (-36, -28), only
    // while the pointer is over the lawn (y >= 80)
    if board.cursor_cobcannon.is_some() && session.pointer.1 >= 80 {
        push_image_at(
            store,
            list,
            canvas,
            "IMAGE_COBCANNON_TARGET",
            session.pointer.0 - 36,
            session.pointer.1 - 28,
        );
        return;
    }
    // ref: CursorObject::Draw (80-86) -- the tool in hand
    if let Some(tool) = board.cursor_tool {
        // ref: CursorObject::Draw (207-209) -- the whack-a-zombie hammer is
        // a REANIM_HAMMER playing `anim_whack_zombie`
        if tool == pvz_core::board::CursorTool::Hammer {
            let anim_time = board.cursor_hammer_anim_time;
            draw_hammer_cursor(session.pointer, anim_time, store, list, canvas);
            return;
        }
        let (offset_x, offset_y) = match tool {
            pvz_core::board::CursorTool::Shovel => (10, -30),
            pvz_core::board::CursorTool::Hammer => (0, 0),
        };
        let x = session.pointer.0 - 25 + offset_x;
        let y = session.pointer.1 - 35 + offset_y;
        push_image_at(store, list, canvas, pvz_ui::board_hud::IMAGE_SHOVEL, x, y);
        return;
    }

    // ref: CursorObject::Draw (186-205) -- a seed in hand is the *plant*, not
    // the card: Plant::DrawSeedType paints its reanimation at (-10,
    // PlantDrawHeightOffset - 25), and flying plants / the grave buster ride
    // 30 px higher.
    let Some(seed) = cursor_seed(board) else {
        return;
    };
    let Some(commands) = plant_portrait_commands(store, seed) else {
        return;
    };
    // ref: 190-196 -- the placement inside the cursor object
    let mut offset_y = pvz_ui::entity_draw::plant_draw_height_offset(
        board,
        seed,
        -1,
        -1,
        false,
        board.base.main_counter as i32,
    ) - 10.0;
    if pvz_core::plant_table::is_flying(seed) || seed == pvz_core::enums::SeedType::SeedGravebuster
    {
        offset_y += 30.0;
    }
    offset_y -= 15.0;
    // the cursor object is the pointer minus (25, 35)
    let x = session.pointer.0 as f32 - 25.0 - 10.0;
    let y = session.pointer.1 as f32 - 35.0 + offset_y;

    let sprite_of = |id: &str| store.sprite_of(id);
    let sizes = |id: &str| store.size_of(id);
    let fonts = |id: &str| store.font(id);
    let portrait = |wanted: pvz_core::enums::SeedType,
                    px: f32,
                    py: f32,
                    scale: f32|
     -> Option<Vec<pvz_reanim::DrawCommand>> {
        if wanted != seed {
            return None;
        }
        Some(placed_commands(&commands, px, py, scale))
    };
    let mut rc = pvz_render::RenderCanvas::new(list, canvas, &sprite_of, &sizes, &fonts);
    rc.portrait = Some(&portrait);
    pvz_ui::widget::Canvas::draw_seed_portrait(&mut rc, seed, x, y, 1.0, [1.0, 1.0, 1.0]);
}

/// The whack-a-zombie hammer cursor.
///
/// // ref: CursorObject::Draw (CursorObject.cpp:207-209) -- draws the cursor
/// // reanimation at (-25, 16) inside the cursor object, which sits at
/// // pointer - (25, 35). Challenge::StartLevel (195-199) adds it as
/// // REANIM_HAMMER playing `anim_whack_zombie`, PLAY_ONCE_AND_HOLD at 24 fps.
fn draw_hammer_cursor(
    pointer: (i32, i32),
    anim_time: f32,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(path) =
        pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimHammer)
    else {
        return;
    };
    // cursor object origin = pointer - (25, 35); the reanimation was added
    // at (-25, 16) in that frame
    let x = pointer.0 as f32 - 25.0 - 25.0;
    let y = pointer.1 as f32 - 35.0 + 16.0;
    let commands = {
        let Some(reanim) = store.reanim_whole(path) else {
            return;
        };
        if reanim.current_layer() != Some("anim_whack_zombie") {
            reanim.play_reanim(
                "anim_whack_zombie",
                pvz_reanim::ReanimLoopType::PlayOnceAndHold,
                0,
                24.0,
            );
        }
        reanim.loop_type = pvz_reanim::ReanimLoopType::PlayOnceAndHold;
        reanim.anim_rate = 24.0;
        reanim.overlay_matrix = pvz_reanim::Matrix3::translation(x, y);
        reanim.anim_time = anim_time;
        reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
    };
    let sprite_of = |id: &str| store.sprite_of(id);
    pvz_render::build_reanim_list(
        list,
        &commands,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
}

/// The shovel plate's screen rect.
/// // ref: `Board::GetShovelButtonRect` (Board.cpp:1278-1286)
///
/// Both the draw path and the click/tutorial path need it, and its size is
/// `IMAGE_SHOVELBANK`'s, so the rule lives here next to the art it reads.
pub fn shovel_button_rect(
    store: &AssetStore,
    board: &pvz_core::board::Board,
) -> Option<pvz_core::rect::Rect> {
    let (bank_w, bank_h) = store
        .size_of(pvz_ui::board_hud::IMAGE_SHOVELBANK)
        .map(|(w, h)| (w as i32, h as i32))?;
    Some(pvz_ui::board_hud::shovel_button_rect(
        pvz_core::seed_bank::SeedBank::extra_width(board.seed_bank.num_packets),
        bank_w,
        bank_h,
        board.is_slot_machine_level(),
        board.is_squirrel_level(),
    ))
}

/// ref: PvzpAnimateCurve(0, 1000, sodPosition, 0, maxWidth, CURVE_LINEAR)
fn animate_sod(sod_position: i32, max_width: i32) -> i32 {
    if sod_position <= 0 {
        return 0;
    }
    if sod_position >= 1000 {
        return max_width;
    }
    max_width * sod_position / 1000
}

/// ref: Board::DrawIce (Board.cpp:5821-5848) -- the zamboni's ice sheet.
///
/// The strip starts 13 px right of the ice front and is tiled to the right
/// edge; the first tile is clipped to the remainder so the strip always ends
/// exactly at the board edge, and IMAGE_ICE_CAP sits on the front itself.
/// Both use alpha = clamp(255 * mIceTimer / 10, 0, 255).
fn draw_ice(
    board: &pvz_core::board::Board,
    row: i32,
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    if row < 0 || row as usize >= board.base.ice_timer.len() {
        return;
    }
    let row_index = row as usize;
    let Some(sprite) = store.sprite_of("IMAGE_ICE") else {
        return;
    };
    let Some((texture_w, texture_h)) = store.size_of("IMAGE_ICE") else {
        return;
    };
    let (width, height) = (texture_w as i32, texture_h as i32);
    if width <= 0 || height <= 0 {
        return;
    }
    let timer = board.base.ice_timer[row_index];
    let alpha = ((255i64 * timer as i64 / 10).clamp(0, 255)) as f32 / 255.0;
    let y = (board.grid_to_pixel_y(8, row) + 20) as f32;
    let board_offset = board.offset_x as f32;
    let board_width = pvz_core::constants::BOARD_WIDTH;
    let beginning = board.base.ice_min_x[row_index] + 13;

    let mut pos_x = beginning;
    while pos_x < board_width {
        let delta_x = if pos_x == beginning {
            let remainder = (board_width - beginning) % width;
            if remainder == 0 { width } else { remainder }
        } else {
            width
        };
        let src = [width - delta_x, 0, delta_x, height];
        pvz_render::push_image_rect(
            list,
            sprite,
            &canvas,
            pos_x as f32 + board_offset,
            y,
            src,
            [1.0, 1.0, 1.0],
            alpha,
        );
        pos_x += delta_x;
    }
    if let Some(cap) = store.sprite_of("IMAGE_ICE_CAP") {
        pvz_render::push_image(
            list,
            cap,
            &canvas,
            board.base.ice_min_x[row_index] as f32 + board_offset,
            y,
            [1.0, 1.0, 1.0],
            alpha,
        );
    }
}

/// ref: Board::DrawZenButtons (6715-6853) + DrawZenWheelBarrowButton (6680-6713)
/// + DrawTopRightUI (7111-7145) -- the zen toolbar and the shop plate.
fn draw_zen_toolbar_and_shop(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    use pvz_core::enums::{ChallengeState, PvzpCurves, StoreItem};
    use pvz_core::zen_runtime::{zen_button_rect, zen_button_usable, ZenButton};
    let Some(board) = session.board.as_ref() else {
        return;
    };
    if board.game_mode != pvz_core::enums::GameMode::GamemodeChallengeZenGarden {
        return;
    }
    let Some(shovel) = shovel_button_rect(store, board) else {
        return;
    };
    // ref: 6717-6721 -- the fading plates slide down 72 px
    let offset_y = if board.challenge.challenge_state == ChallengeState::StatechallengeZenFading {
        pvz_core::curve::animate_curve(
            50,
            0,
            board.challenge.challenge_state_counter,
            0,
            -72,
            PvzpCurves::CurveEaseInOut,
        )
    } else {
        0
    };
    let charges = |item: StoreItem| -> i32 {
        let p = board
            .zen
            .purchases
            .get(item as usize)
            .copied()
            .unwrap_or(0);
        if p > pvz_core::save::player::PURCHASE_COUNT_OFFSET {
            (p - pvz_core::save::player::PURCHASE_COUNT_OFFSET) as i32
        } else {
            0
        }
    };
    for button in ZenButton::IN_ORDER {
        if !zen_button_usable(board, button) {
            continue;
        }
        let rect = zen_button_rect(board, button, shovel);
        let top = rect.y + offset_y;
        if button == ZenButton::NextGarden {
            // ref: 6729-6736 -- the next-garden arrow; hidden with the menu plate
            if session.menu_button_visible {
                push_image_at(store, list, canvas, "IMAGE_ZEN_NEXTGARDEN", rect.x + 2, top);
            }
            continue;
        }
        push_image_at(
            store,
            list,
            canvas,
            pvz_ui::board_hud::IMAGE_SHOVELBANK,
            rect.x,
            top,
        );
        match button {
            ZenButton::WateringCan => {
                let gold = board
                    .zen
                    .purchases
                    .get(StoreItem::StoreItemGoldWateringcan as usize)
                    .copied()
                    .unwrap_or(0)
                    != 0;
                push_image_at(
                    store,
                    list,
                    canvas,
                    if gold { "IMAGE_WATERINGCANGOLD" } else { "IMAGE_WATERINGCAN" },
                    rect.x - 2,
                    top - 6,
                );
            }
            ZenButton::Fertilizer => {
                let _ = charges(StoreItem::StoreItemFertilizer);
                push_image_at(store, list, canvas, "IMAGE_FERTILIZER", rect.x - 6, top - 7);
            }
            ZenButton::BugSpray => {
                let _ = charges(StoreItem::StoreItemBugSpray);
                push_image_at(store, list, canvas, "IMAGE_BUG_SPRAY", rect.x, top - 1);
            }
            ZenButton::Phonograph => {
                push_image_at(store, list, canvas, "IMAGE_PHONOGRAPH", rect.x + 2, top + 2);
            }
            ZenButton::Chocolate => {
                let _ = charges(StoreItem::StoreItemChocolate);
                push_image_at(store, list, canvas, "IMAGE_CHOCOLATE", rect.x + 6, top + 4);
            }
            ZenButton::Glove => {
                push_image_at(store, list, canvas, "IMAGE_ZEN_GARDENGLOVE", rect.x - 6, top - 4);
            }
            ZenButton::MoneySign => {
                push_image_at(store, list, canvas, "IMAGE_ZEN_MONEYSIGN", rect.x - 5, top - 4);
            }
            ZenButton::Wheelbarrow => {
                push_image_at(
                    store,
                    list,
                    canvas,
                    "IMAGE_ZEN_WHEELBARROW",
                    rect.x - 7,
                    top - 3,
                );
                // ref: DrawZenWheelBarrowButton 6685-6708 -- the held plant rides
                // the button, smaller for a smaller age, unless the cursor is
                // carrying it
                if board.zen.cursor_tool != pvz_core::zen_garden::ZenTool::WheelBarrow {
                    if let Some(index) =
                        pvz_core::zen_garden::get_potted_plant_in_wheelbarrow(board)
                    {
                        if let Some(spec) = board.zen.plants.get(index) {
                            let (x, y, scale) = match spec.plant_age {
                                pvz_core::enums::PottedPlantAge::PlantageSmall => {
                                    (rect.x + 23, top - 8, 0.6)
                                }
                                pvz_core::enums::PottedPlantAge::PlantageMedium => {
                                    (rect.x + 28, top + 2, 0.5)
                                }
                                _ => (rect.x + 34, top + 12, 0.4),
                            };
                            draw_potted_plant_at(
                                store,
                                list,
                                canvas,
                                spec,
                                x as f32,
                                y as f32,
                                scale,
                                true,
                                Some(board),
                            );
                        }
                    }
                }
            }
            ZenButton::NextGarden => {}
        }
    }
    // ref: DrawTopRightUI 7135-7144 -- the shop plate (flashing while the
    // tutorial waits on the visit-store lesson)
    if session.store_button_visible && !session.store_button_disabled {
        let id = if session.store_button_over {
            "IMAGE_ZENSHOPBUTTON_HIGHLIGHT"
        } else {
            "IMAGE_ZENSHOPBUTTON"
        };
        push_image_at(store, list, canvas, id, 678, 33);
    }
}
fn push_image_at(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    id: &str,
    x: i32,
    y: i32,
) {
    let Some(sprite) = store.sprite_of(id) else {
        return;
    };
    pvz_render::push_image(
        list,
        sprite,
        &canvas,
        x as f32,
        y as f32,
        [1.0, 1.0, 1.0],
        1.0,
    );
}

fn push_image_rect_at(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    id: &str,
    x: i32,
    y: i32,
    src: [i32; 4],
) {
    let Some(sprite) = store.sprite_of(id) else {
        return;
    };
    pvz_render::push_image_rect(
        list,
        sprite,
        &canvas,
        x as f32,
        y as f32,
        src,
        [1.0, 1.0, 1.0],
        1.0,
    );
}

/// Append one image with the additive blend mode at a canvas position.
/// // ref: Board::DrawUIBottom 7165-7174 -- the greenhouse glass overlay
fn push_image_additive_at(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    id: &str,
    x: i32,
    y: i32,
) {
    let Some(sprite) = store.sprite_of(id) else {
        return;
    };
    let Some(s) = list.sprites.get(sprite as usize) else {
        return;
    };
    let (w, h) = (s.width as f32, s.height as f32);
    let dest = [(x as f32, y as f32), (x as f32 + w, y as f32 + h)];
    let quad = pvz_render::quad_from_rects(dest, [(0.0, 0.0), (w, h)], (w as u32, h as u32));
    let quad = pvz_render::Quad {
        corners: quad.corners.map(|(px, py)| {
            let ndc = canvas.to_ndc(px, py);
            (ndc[0], ndc[1])
        }),
        uv: quad.uv,
    };
    list.push_tinted(sprite, quad, 1.0, [1.0, 1.0, 1.0], pvz_render::DrawMode::Additive);
}

/// The animated pool water. // ref: Board::DrawBackdrop (5907-5910)
fn draw_pool_effect(
    session: &AppSession,
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
) {
    let Some(board) = session.board.as_ref() else {
        return;
    };
    let Some((pool_width, pool_height)) = store.size_of(pvz_ui::pool_effect::IMAGE_POOL) else {
        return;
    };
    let night = board.stage.is_night;
    let frame = session
        .pool_effect
        .frame(pool_width as f32, pool_height as f32, night);
    let offset_x = board.offset_x as f32;
    let (base_id, shading_id) = if night {
        (
            pvz_ui::pool_effect::IMAGE_POOL_BASE_NIGHT,
            pvz_ui::pool_effect::IMAGE_POOL_SHADING_NIGHT,
        )
    } else {
        (
            pvz_ui::pool_effect::IMAGE_POOL_BASE,
            pvz_ui::pool_effect::IMAGE_POOL_SHADING,
        )
    };
    push_pool_layer(store, list, canvas, base_id, &frame.base, offset_x);
    push_pool_layer(store, list, canvas, shading_id, &frame.shading, offset_x);
    let caustic_id = pvz_ui::pool_effect::IMAGE_POOL_CAUSTIC_DYNAMIC;
    let before = list.quad_count();
    push_pool_layer(store, list, canvas, caustic_id, &frame.caustic, offset_x);
    if list.quad_count() != before {
        if let Some(sprite) = store.sprite_of(caustic_id) {
            // the caustic texture changes every drawn frame, so the shell must
            // re-upload it instead of trusting the cached GPU copy
            list.refresh_sprite(sprite);
        }
    }
}

/// Append one pool layer's cells as per-corner quads.
///
/// // ref: Graphics::DrawTrianglesTex (PoolEffect.cpp:262-279) -- each cell is
/// TL,BL,BR + TL,BR,TR (`POOL_TRIANGLES`), which is the TL-BR diagonal.
fn push_pool_layer(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    image: &str,
    quads: &[pvz_ui::pool_effect::PoolQuad],
    offset_x: f32,
) {
    let Some(sprite) = store.sprite_of(image) else {
        return;
    };
    if list.sprites.get(sprite as usize).is_none() {
        return;
    }
    for cell in quads {
        let corners = cell.corners.map(|(x, y)| {
            let ndc = canvas.to_ndc(x + offset_x, y);
            (ndc[0], ndc[1])
        });
        let quad = pvz_render::Quad {
            corners,
            uv: pvz_render::CelUv {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
            },
        };
        let corners = pvz_render::CornerData {
            uv: cell.uv,
            alpha: cell.alpha,
            triangles: pvz_ui::pool_effect::POOL_TRIANGLES,
        };
        list.push_corners(
            sprite,
            quad,
            corners,
            [1.0, 1.0, 1.0],
            pvz_render::DrawMode::Normal,
        );
    }
}

/// The static image, cel and scale a magnet item draws with.
/// // ref: Plant::DrawMagnetItems (Plant.cpp:3692-3801)
fn magnet_item_image(
    item: pvz_core::enums::MagnetItemType,
) -> Option<(&'static str, i32, f32)> {
    use pvz_core::enums::MagnetItemType as M;
    // 0.8 for the metal objects, 1.0 for the coins/diamond (3773-3784).
    Some(match item {
        M::MagnetItemPail1 => ("IMAGE_REANIM_ZOMBIE_BUCKET1", 0, 0.8),
        M::MagnetItemPail2 => ("IMAGE_REANIM_ZOMBIE_BUCKET2", 0, 0.8),
        M::MagnetItemPail3 => ("IMAGE_REANIM_ZOMBIE_BUCKET3", 0, 0.8),
        M::MagnetItemFootballHelmet1 => ("IMAGE_REANIM_ZOMBIE_FOOTBALL_HELMET", 0, 0.8),
        M::MagnetItemFootballHelmet2 => ("IMAGE_REANIM_ZOMBIE_FOOTBALL_HELMET2", 0, 0.8),
        M::MagnetItemFootballHelmet3 => ("IMAGE_REANIM_ZOMBIE_FOOTBALL_HELMET3", 0, 0.8),
        M::MagnetItemDoor1 => ("IMAGE_REANIM_ZOMBIE_SCREENDOOR1", 0, 0.8),
        M::MagnetItemDoor2 => ("IMAGE_REANIM_ZOMBIE_SCREENDOOR2", 0, 0.8),
        M::MagnetItemDoor3 => ("IMAGE_REANIM_ZOMBIE_SCREENDOOR3", 0, 0.8),
        M::MagnetItemPogo1 => ("IMAGE_ZOMBIEPOGO", 0, 0.8),
        M::MagnetItemPogo2 => ("IMAGE_ZOMBIEPOGO", 1, 0.8),
        M::MagnetItemPogo3 => ("IMAGE_ZOMBIEPOGO", 2, 0.8),
        M::MagnetItemLadder1 => ("IMAGE_REANIM_ZOMBIE_LADDER_1", 0, 0.8),
        M::MagnetItemLadder2 => ("IMAGE_REANIM_ZOMBIE_LADDER_1_DAMAGE1", 0, 0.8),
        M::MagnetItemLadder3 => ("IMAGE_REANIM_ZOMBIE_LADDER_1_DAMAGE2", 0, 0.8),
        M::MagnetItemLadderPlaced => ("IMAGE_REANIM_ZOMBIE_LADDER_5", 0, 0.8),
        M::MagnetItemJackInTheBox => ("IMAGE_REANIM_ZOMBIE_JACKBOX_BOX", 0, 0.8),
        M::MagnetItemPickAxe => ("IMAGE_REANIM_ZOMBIE_DIGGER_PICKAXE", 0, 0.8),
        M::MagnetItemSilverCoin => ("IMAGE_REANIM_COIN_SILVER_DOLLAR", 0, 1.0),
        M::MagnetItemGoldCoin => ("IMAGE_REANIM_COIN_GOLD_DOLLAR", 0, 1.0),
        M::MagnetItemDiamond => ("IMAGE_REANIM_DIAMOND", 0, 1.0),
        M::MagnetItemNone => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::screen_string;
    use pvz_asset::StringTable;

    /// A particle cel with no spin must sit upright: the cel's top-left corner
    /// stays at the top-left of its rectangle. `sin_cos` returns (sin, cos), and
    /// taking it in the other order turned every unspun particle -- the potato
    /// mine's leftover `Mashed` blob and the blast's `SPUDOW` text included --
    /// a quarter turn to the side.
    #[test]
    fn an_unspun_particle_cel_is_not_turned() {
        let command = pvz_particle::DrawCommand {
            image: "IMAGE_REANIM_POTATOMINE_MASHED",
            ..Default::default()
        };
        let (w, h) = (132.0f32, 93.0f32);
        let matrix = super::particle_cel_matrix(&command, (w, h), 0.0, 0.0);
        let top_left = matrix.apply(0.0, 0.0);
        let bottom_right = matrix.apply(w, h);
        assert!((top_left.0 + w / 2.0).abs() < 1e-4, "{top_left:?}");
        assert!((top_left.1 + h / 2.0).abs() < 1e-4, "{top_left:?}");
        assert!((bottom_right.0 - w / 2.0).abs() < 1e-4, "{bottom_right:?}");
        assert!((bottom_right.1 - h / 2.0).abs() < 1e-4, "{bottom_right:?}");
    }

    /// A positive spin turns counter-clockwise on this y-down canvas, matching
    /// `PvzpScaleRotateTransformMatrix`: +90 degrees sends the cel's top-left
    /// corner to the bottom-left (screen y grows downwards).
    #[test]
    fn a_positive_spin_turns_counter_clockwise() {
        let command = pvz_particle::DrawCommand {
            rotation: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        };
        let (w, h) = (100.0f32, 40.0f32);
        let matrix = super::particle_cel_matrix(&command, (w, h), 0.0, 0.0);
        let top_left = matrix.apply(0.0, 0.0);
        let top_right = matrix.apply(w, 0.0);
        // top-left -> bottom-left; top-right -> top-left
        assert!((top_left.0 + h / 2.0).abs() < 1e-4, "{top_left:?}");
        assert!((top_left.1 - w / 2.0).abs() < 1e-4, "{top_left:?}");
        assert!((top_right.0 + h / 2.0).abs() < 1e-4, "{top_right:?}");
        assert!((top_right.1 + w / 2.0).abs() < 1e-4, "{top_right:?}");
    }

    #[test]
    fn the_board_decodes_the_almanac_reward_art() {
        // ref: Coin.cpp:954-959 -- the 2-4 reward is the Suburban Almanac.
        // Its sprite must be decoded before the frame's sprite table is copied
        // or the coin draws a zero-sized quad and the player cannot click it.
        assert!(super::board_scene_images().contains(&"IMAGE_ALMANAC"));
    }

    #[test]
    fn the_board_decodes_the_zamboni_ice_art() {
        // ref: Board::DrawIce (5821-5848) -- the ice front and cap are plain
        // images. If they are not decoded before draw_ice reads their size the
        // strip is skipped and the zamboni leaves an invisible trail.
        let images = super::board_scene_images();
        assert!(images.contains(&"IMAGE_ICE"));
        assert!(images.contains(&"IMAGE_ICE_CAP"));
    }

    #[test]
    fn bare_keys_fall_back_to_the_default_not_the_key_name() {
        // The shipped LawnStrings has no `[ACHIEVEMENTS_TITLE]` entry, so the
        // C++ `GetString("ACHIEVEMENTS_TITLE", "ACHIEVEMENTS")` draws the
        // fallback. The reel must never paint the raw key name.
        let table = StringTable::new();
        assert_eq!(
            screen_string(&table, "ACHIEVEMENTS_TITLE", "ACHIEVEMENTS"),
            "ACHIEVEMENTS"
        );
    }

    #[test]
    fn bare_keys_use_the_property_value_when_present() {
        let mut table = StringTable::new();
        table.insert("ACHIEVEMENTS_TITLE", "Achievements");
        assert_eq!(
            screen_string(&table, "ACHIEVEMENTS_TITLE", "ACHIEVEMENTS"),
            "Achievements"
        );
    }

    #[test]
    fn bracketed_markers_still_go_through_translate() {
        let mut table = StringTable::new();
        table.insert("CONTINUE_BUTTON", "继续");
        assert_eq!(screen_string(&table, "[CONTINUE_BUTTON]", "x"), "继续");
        assert_eq!(screen_string(&table, "[NOPE]", "fallback"), "fallback");
    }
}
