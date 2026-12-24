//! Almanac behaviour: reveal rules, grid hit tests, page switching and the
//! defeat tracking that gates descriptions.
//!
//! Each test pins a line range of AlmanacDialog.cpp against a headless fake
//! of the LawnApp/PlayerInfo reads.

use pvz_core::enums::{AlmanacPage, SeedType, ZombieType};
use pvz_ui::almanac::{
    seed_hit_test, seed_position, zombie_card_title, zombie_description_kind, zombie_hit_test,
    zombie_is_shown, zombie_position, zombie_windows, AlmanacContext, AlmanacDialog,
    AlmanacMouseDown, AlmanacMouseUp, AlmanacState, ZombieDescription, NUM_ALMANAC_SEEDS,
    NUM_ALMANAC_ZOMBIES,
};

/// The fake app: profile level + trial/finished/yeti knobs + defeats.
struct FakeApp {
    level: i32,
    finished_adventure: u32,
    trial_locked: bool,
    can_spawn_yetis: bool,
    defeats: AlmanacState,
    full_seeds: bool,
}

impl FakeApp {
    fn new() -> Self {
        Self {
            level: 50,
            finished_adventure: 0,
            trial_locked: false,
            can_spawn_yetis: false,
            defeats: AlmanacState::default(),
            full_seeds: true,
        }
    }
}

impl AlmanacContext for FakeApp {
    fn has_seed_type(&self, seed: SeedType) -> bool {
        if self.full_seeds {
            return true;
        }
        // partial ownership: seeds 0..5 (peashooter..snowpea)
        (seed as i32) < 5 && seed != SeedType::SeedNone
    }
    fn player_level(&self) -> i32 {
        self.level
    }
    fn finished_adventure_count(&self) -> u32 {
        self.finished_adventure
    }
    fn has_finished_adventure(&self) -> bool {
        self.finished_adventure > 0
    }
    fn is_trial_stage_locked(&self) -> bool {
        self.trial_locked
    }
    fn can_spawn_yetis(&self) -> bool {
        self.can_spawn_yetis
    }
    fn zombie_defeated(&self, zombie: ZombieType) -> bool {
        self.defeats.zombie_defeated[zombie as usize]
    }
}

// =====================================================================
// Grid layouts
// =====================================================================

#[test]
fn seed_grid_positions_match_the_cpp_table() {
    // ref: GetSeedPosition 522-531
    assert_eq!(seed_position(SeedType::SeedPeashooter), (26, 92));
    assert_eq!(seed_position(SeedType::SeedSunflower), (78, 92));
    assert_eq!(seed_position(SeedType::SeedSnowpea), (26 + 5 * 52, 92));
    // row 1 starts at seed 8
    assert_eq!(seed_position(SeedType::SeedPuffshroom), (26, 92 + 78));
    // the Imitater sits alone
    assert_eq!(seed_position(SeedType::SeedImitater), (20, 23));
}

#[test]
fn zombie_grid_positions_match_the_cpp_table() {
    // ref: GetZombiePosition 609-618
    assert_eq!(zombie_position(ZombieType::ZombieNormal), (22, 86));
    assert_eq!(zombie_position(ZombieType::ZombieFlag), (22 + 85, 86));
    assert_eq!(
        zombie_position(ZombieType::ZombieSnorkel),
        (22 + 85, 86 + 2 * 80)
    );
    // the boss window sits alone at the bottom
    assert_eq!(zombie_position(ZombieType::ZombieBoss), (192, 486));
}

#[test]
fn seed_hit_test_only_finds_owned_seeds_on_the_plants_page() {
    // ref: SeedHitTest 533-549
    let mut app = FakeApp::new();
    app.full_seeds = false; // partial ownership via the fake
    let dialog = AlmanacDialog::new();
    let page = dialog.open_page;

    let (px, py) = seed_position(SeedType::SeedPeashooter);
    assert_eq!(
        seed_hit_test(&app, AlmanacPage::AlmanacPagePlants, true, px + 5, py + 5),
        SeedType::SeedPeashooter
    );
    // unowned seed 40 (gatling pea) does not hit
    let (gx, gy) = seed_position(SeedType::SeedGatlingpea);
    assert_eq!(
        seed_hit_test(&app, AlmanacPage::AlmanacPagePlants, true, gx + 5, gy + 5),
        SeedType::SeedNone
    );
    // the index page never hits
    assert_eq!(
        seed_hit_test(&app, page, true, px + 5, py + 5),
        SeedType::SeedNone
    );
    // invisible mouse never hits
    assert_eq!(
        seed_hit_test(&app, AlmanacPage::AlmanacPagePlants, false, px + 5, py + 5),
        SeedType::SeedNone
    );
}

#[test]
fn zombie_hit_test_skips_unshown_windows() {
    // ref: ZombieHitTest 620-637
    let mut app = FakeApp::new();
    app.level = 10; // snorkel (23) not yet reached
    let (sx, sy) = zombie_position(ZombieType::ZombieSnorkel);
    assert_eq!(
        zombie_hit_test(&app, AlmanacPage::AlmanacPageZombies, true, sx + 5, sy + 5),
        ZombieType::ZombieInvalid
    );
    // the normal zombie (level 1) does hit
    let (nx, ny) = zombie_position(ZombieType::ZombieNormal);
    assert_eq!(
        zombie_hit_test(&app, AlmanacPage::AlmanacPageZombies, true, nx + 5, ny + 5),
        ZombieType::ZombieNormal
    );
}

// =====================================================================
// Reveal rules
// =====================================================================

#[test]
fn zombie_is_shown_follows_the_debut_level_rule() {
    // ref: ZombieIsShown 572-582
    let mut app = FakeApp::new();
    app.level = 10;
    assert!(
        zombie_is_shown(&app, ZombieType::ZombieNormal),
        "debut 1 <= 10"
    );
    assert!(
        zombie_is_shown(&app, ZombieType::ZombiePail),
        "debut 8 <= 10"
    );
    assert!(
        !zombie_is_shown(&app, ZombieType::ZombieNewspaper),
        "debut 11 > 10"
    );
    assert!(
        !zombie_is_shown(&app, ZombieType::ZombieBoss),
        "debut 50 > 10"
    );

    // spawn-only zombie at exactly its debut level: hidden until defeated
    app.level = 48;
    assert!(
        !zombie_is_shown(&app, ZombieType::ZombieImp),
        "imp is spawn-only"
    );
    app.defeats.player_defeated_zombie(ZombieType::ZombieImp);
    assert!(
        zombie_is_shown(&app, ZombieType::ZombieImp),
        "defeated once -> shown"
    );

    // non-spawn-only zombie at exactly its debut level shows immediately
    assert!(
        zombie_is_shown(&app, ZombieType::ZombieGargantuar),
        "debut 48 == 48"
    );
}

#[test]
fn finished_adventure_shows_everything_except_yeti_gates() {
    // ref: 575-576 + 567-569
    let mut app = FakeApp::new();
    app.finished_adventure = 1;
    for zombie in [
        ZombieType::ZombieNormal,
        ZombieType::ZombieBoss,
        ZombieType::ZombieBungee,
    ] {
        assert!(
            zombie_is_shown(&app, zombie),
            "{zombie:?} shown after finishing"
        );
    }
    // the yeti: finished once shows the silhouette (557-558: finished OR
    // level > 40), even though it cannot spawn yet
    app.level = 20;
    assert!(
        zombie_is_shown(&app, ZombieType::ZombieYeti),
        "silhouette after finishing"
    );
    assert_eq!(zombie_card_title(&app, ZombieType::ZombieYeti), "???");
    // unfinished and below the debut: truly hidden
    app.finished_adventure = 0;
    assert!(
        !zombie_is_shown(&app, ZombieType::ZombieYeti),
        "hidden before any reveal rule"
    );
}

#[test]
fn yeti_silhouette_and_spawn_rules() {
    // ref: ZombieHasSilhouette 551-559 + CanSpawnYetis 2414-2418
    let mut app = FakeApp::new();
    app.level = 41; // past the yeti's debut 40, first playthrough
    assert!(
        zombie_is_shown(&app, ZombieType::ZombieYeti),
        "shown as a silhouette"
    );
    assert_eq!(
        zombie_card_title(&app, ZombieType::ZombieYeti),
        "???",
        "silhouette hides the name"
    );

    // second playthrough spawns yetis: full reveal
    app.finished_adventure = 2;
    app.can_spawn_yetis = true;
    assert!(zombie_is_shown(&app, ZombieType::ZombieYeti));
    assert_ne!(zombie_card_title(&app, ZombieType::ZombieYeti), "???");
}

#[test]
fn trial_hides_everything_past_the_snorkel() {
    // ref: 563-565
    let mut app = FakeApp::new();
    app.trial_locked = true;
    assert!(
        zombie_is_shown(&app, ZombieType::ZombieSnorkel),
        "debut 23 <= 50 and <= snorkel cap"
    );
    assert!(
        !zombie_is_shown(&app, ZombieType::ZombieZamboni),
        "debut 26 past the trial cap"
    );
}

#[test]
fn zombie_description_gating() {
    // ref: ZombieHasDescription 587-607
    let mut app = FakeApp::new();
    app.level = 10;
    assert_eq!(
        zombie_description_kind(&app, ZombieType::ZombiePail),
        ZombieDescription::Body,
        "pail debut 8 < 10: description shows"
    );
    assert_eq!(
        zombie_description_kind(&app, ZombieType::ZombieNewspaper),
        ZombieDescription::NotEncounteredYet,
        "debut 11 > 10"
    );
    // at exactly the debut level, non-yeti needs a defeat
    app.level = 13; // door zombie debut
    assert_eq!(
        zombie_description_kind(&app, ZombieType::ZombieDoor),
        ZombieDescription::NotEncounteredYet
    );
    app.defeats.player_defeated_zombie(ZombieType::ZombieDoor);
    assert_eq!(
        zombie_description_kind(&app, ZombieType::ZombieDoor),
        ZombieDescription::Body
    );

    // finishing shows every description
    app.finished_adventure = 1;
    assert_eq!(
        zombie_description_kind(&app, ZombieType::ZombieNewspaper),
        ZombieDescription::Body
    );

    // yeti: no description until it can spawn, then always from run 3
    app.finished_adventure = 0;
    app.can_spawn_yetis = false;
    assert_eq!(
        zombie_description_kind(&app, ZombieType::ZombieYeti),
        ZombieDescription::NotEncounteredYet
    );
    app.can_spawn_yetis = true;
    app.finished_adventure = 2;
    assert_eq!(
        zombie_description_kind(&app, ZombieType::ZombieYeti),
        ZombieDescription::Body
    );
}

// =====================================================================
// Page switching & input
// =====================================================================

#[test]
fn page_switching_toggles_button_visibility() {
    // ref: SetPage 170-206
    let mut d = AlmanacDialog::new();
    assert_eq!(d.open_page, AlmanacPage::AlmanacPageIndex);
    assert!(d.index_button.no_draw, "index button hidden on the index");
    assert!(!d.plant_button.no_draw);
    assert!(!d.zombie_button.no_draw);

    d.set_page(AlmanacPage::AlmanacPagePlants);
    assert!(!d.index_button.no_draw);
    assert!(d.plant_button.no_draw, "plants page hides its own button");
    assert!(d.zombie_button.no_draw);

    d.set_page(AlmanacPage::AlmanacPageZombies);
    assert!(d.plant_button.no_draw);
    assert!(d.zombie_button.no_draw);

    d.set_page(AlmanacPage::AlmanacPageIndex);
    assert!(d.index_button.no_draw);
    assert!(!d.plant_button.no_draw);
}

#[test]
fn mouse_down_selects_a_plant_thumbnail() {
    // ref: MouseDown 654-660
    let app = FakeApp::new();
    let mut d = AlmanacDialog::new();
    d.set_page(AlmanacPage::AlmanacPagePlants);
    d.selected_seed = SeedType::SeedSunflower; // a different seed so the click registers

    let (px, py) = seed_position(SeedType::SeedPeashooter);
    let result = d.mouse_down(&app, px + 5, py + 5);
    assert_eq!(
        result,
        AlmanacMouseDown::PlantSelected(SeedType::SeedPeashooter)
    );
    assert_eq!(d.selected_seed, SeedType::SeedPeashooter);
}

#[test]
fn mouse_down_on_the_same_seed_is_a_no_op() {
    // ref: 655 -- aSeedType != mSelectedSeed
    let app = FakeApp::new();
    let mut d = AlmanacDialog::new();
    d.set_page(AlmanacPage::AlmanacPagePlants);
    d.selected_seed = SeedType::SeedPeashooter;

    let (px, py) = seed_position(SeedType::SeedPeashooter);
    let result = d.mouse_down(&app, px + 5, py + 5);
    assert_eq!(
        result,
        AlmanacMouseDown::Ignored,
        "same seed: only the generic click"
    );
}

#[test]
fn mouse_up_switches_pages_and_close_reports() {
    // ref: MouseUp 639-645
    let _app = FakeApp::new();
    let mut d = AlmanacDialog::new();

    // index page: plant button visible at (130,345)
    let r1 = d.mouse_up(d.plant_button.x + 5, d.plant_button.y + 5);
    assert_eq!(r1, AlmanacMouseUp::None);
    assert_eq!(d.open_page, AlmanacPage::AlmanacPagePlants);

    // zombie button is hidden there; go back to index first
    d.set_page(AlmanacPage::AlmanacPageIndex);
    let r2 = d.mouse_up(d.zombie_button.x + 5, d.zombie_button.y + 5);
    assert_eq!(r2, AlmanacMouseUp::None);
    assert_eq!(d.open_page, AlmanacPage::AlmanacPageZombies);

    // close button
    d.set_page(AlmanacPage::AlmanacPageIndex);
    let r3 = d.mouse_up(d.close_button.x + 5, d.close_button.y + 5);
    assert_eq!(r3, AlmanacMouseUp::Close, "close reports KillAlmanacDialog");

    // index button returns from a sub-page
    d.set_page(AlmanacPage::AlmanacPageZombies);
    let r4 = d.mouse_up(d.index_button.x + 5, d.index_button.y + 5);
    assert_eq!(r4, AlmanacMouseUp::None);
    assert_eq!(d.open_page, AlmanacPage::AlmanacPageIndex);
}

#[test]
fn escape_goes_back_on_sub_pages_and_closes_from_the_index() {
    // ref: KeyDown 670-682
    let mut d = AlmanacDialog::new();
    d.set_page(AlmanacPage::AlmanacPagePlants);
    assert_eq!(d.key_down(0x1B), AlmanacMouseUp::None);
    assert_eq!(
        d.open_page,
        AlmanacPage::AlmanacPageIndex,
        "ESC returns to the index"
    );
    assert_eq!(
        d.key_down(0x1B),
        AlmanacMouseUp::Close,
        "ESC on the index closes"
    );
}

#[test]
fn zombie_windows_list_blank_state() {
    // ref: DrawZombies 362-434 (the list the renderer walks)
    let mut app = FakeApp::new();
    app.level = 10;
    let windows = zombie_windows(&app);
    assert_eq!(windows.len(), NUM_ALMANAC_ZOMBIES as usize);
    let normal = windows
        .iter()
        .find(|(z, _)| *z == ZombieType::ZombieNormal)
        .unwrap();
    assert!(normal.1);
    let snorkel = windows
        .iter()
        .find(|(z, _)| *z == ZombieType::ZombieSnorkel)
        .unwrap();
    assert!(
        !snorkel.1,
        "level 10 has not reached the snorkel's debut 23"
    );
}

#[test]
fn constants_match_the_cpp() {
    assert_eq!(NUM_ALMANAC_SEEDS, 49);
    assert_eq!(NUM_ALMANAC_ZOMBIES, 26);
}

#[test]
fn showcase_positions_follow_the_cpp_nudges() {
    use pvz_ui::almanac::{
        plant_showcase_position, zombie_showcase_draws_shadow, zombie_showcase_offset,
        zombie_thumbnail_draw, ALMANAC_PLANT_POSITION,
    };
    // ref: SetupPlant 143-149
    assert_eq!(
        plant_showcase_position(SeedType::SeedPeashooter),
        ALMANAC_PLANT_POSITION
    );
    assert_eq!(
        plant_showcase_position(SeedType::SeedTallnut),
        (578.0, 158.0)
    );
    assert_eq!(
        plant_showcase_position(SeedType::SeedCobcannon),
        (538.0, 140.0)
    );
    assert_eq!(
        plant_showcase_position(SeedType::SeedFlowerpot),
        (578.0, 120.0)
    );
    assert_eq!(
        plant_showcase_position(SeedType::SeedInstantCoffee),
        (578.0, 160.0)
    );
    assert_eq!(
        plant_showcase_position(SeedType::SeedGravebuster),
        (578.0, 195.0)
    );
    // ref: DrawZombies 390-413 -- the pole vaulter thumbnail swaps to its
    // with-pole cut and every entry has its own nudge
    assert_eq!(
        zombie_thumbnail_draw(ZombieType::ZombiePolevaulter),
        (ZombieType::ZombieCachedPolevaulterWithPole, (2.0, -3.0))
    );
    assert_eq!(
        zombie_thumbnail_draw(ZombieType::ZombieCatapult).1,
        (-24.0, -1.0)
    );
    assert_eq!(
        zombie_thumbnail_draw(ZombieType::ZombieNormal).1,
        (0.0, 0.0)
    );
    // ref: DrawZombies 445-456
    assert_eq!(
        zombie_showcase_offset(ZombieType::ZombieBoss),
        (-540.0, -175.0)
    );
    assert_eq!(
        zombie_showcase_offset(ZombieType::ZombieGargantuar),
        (0.0, 40.0)
    );
    assert!(!zombie_showcase_draws_shadow(ZombieType::ZombieBoss));
    assert!(!zombie_showcase_draws_shadow(ZombieType::ZombieBungee));
    assert!(zombie_showcase_draws_shadow(ZombieType::ZombieNormal));
}

#[test]
fn button_art_matches_the_cpp_ctor() {
    let d = AlmanacDialog::new();
    // ref: 54-79 -- the close/index plates use their own art and the dark blue
    // label colour; the text offsets are (-8,1) and (8,1)
    assert_eq!(
        d.close_button.normal_image,
        Some(pvz_ui::almanac::IMAGE_ALMANAC_CLOSEBUTTON)
    );
    assert_eq!(
        d.close_button.over_image,
        Some(pvz_ui::almanac::IMAGE_ALMANAC_CLOSEBUTTONHIGHLIGHT)
    );
    assert_eq!(d.close_button.text_offset, (-8, 1));
    assert_eq!(d.index_button.text_offset, (8, 1));
    assert_eq!(
        d.index_button.normal_image,
        Some(pvz_ui::almanac::IMAGE_ALMANAC_INDEXBUTTON)
    );
    // ref: 81-99 -- plant is the seed-chooser plate + glow, zombie a stone plate
    assert_eq!(
        d.plant_button.normal_image,
        Some(pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON)
    );
    assert_eq!(
        d.plant_button.over_overlay_image,
        Some(pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_GLOW)
    );
    assert_eq!(d.plant_button.text_offset, (0, -1));
    assert!(d.zombie_button.draw_stone_button);
}

#[test]
fn hover_state_refreshes_from_the_pointer() {
    // ref: Update 236-246 -- the hand cursor over a live button
    let mut d = AlmanacDialog::new();
    let app = FakeApp::new();
    let mut hand = false;
    d.update(
        &app,
        (d.close_button.x + 5, d.close_button.y + 5),
        &mut |v| hand = v,
    );
    assert!(hand);
    assert!(d.close_button.is_over);
    assert!(!d.wants_hand_cursor(&app, 2, 2));
}
