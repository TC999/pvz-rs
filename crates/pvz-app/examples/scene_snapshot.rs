//! Offscreen scene snapshot: rasterise a scene's render list to a PNG.
//!
//! This is the visual check for the render batch -- it runs without a GPU and
//! without a window, so CI and a headless shell can both produce the picture the
//! window would show:
//!
//!   cargo run -p pvz-app --example scene_snapshot -- main.pak target/scene_title.png title
//!
//! The rasteriser is deliberately dumb: every quad this port emits is an
//! axis-aligned rectangle, so a pixel-to-UV lerp is enough. It exists to prove
//! the list is right (sizes, cels, tints, order), not to be the renderer.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::BackgroundType;
use pvz_render::{Quad, RenderList};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let out = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "target/scene.png".into());
    let which = args.get(3).cloned().unwrap_or_else(|| "title".into());

    let mut store = AssetStore::open(Some(Path::new(&pak)));
    let mut session = AppSession::new(None, false, false);
    // particle definitions feed AddPvzpParticle (the whack POW, screen flash,
    // award arrow ...); the shell loads them at startup, so the snapshot
    // harness has to do the same
    {
        let source = pvz_asset::ResourceSource {
            pak: store.pak(),
            dir: None,
        };
        session.load_particle_definitions(&source);
    }
    apply_scene(&mut session, &mut store, &which);

    // let a scene's reanimation settle before the snapshot: the selector's
    // backdrop plays anim_open once and holds, so its last frame is the one the
    // player sees. The options dialog is a modal *over* the selector
    // (LawnApp.cpp:610-618), so it needs the same settled backdrop.
    if which.starts_with("selector") || which == "options" {
        // anim_open runs at rate 30 over 706 frames, then anim_sign slides the
        // wood signs in (ref: GameSelector.cpp:295 / 846). Driving the real
        // frame builder keeps that hand-off: a bare anim_open playback would
        // stop before the signs ever appear.
        let canvas = pvz_render::Canvas::new(WIDTH, HEIGHT);
        for _ in 0..2600 {
            let _ = pvz_app::render::build_frame(&mut session, &mut store, canvas);
            if let Some(reanim) = store.reanim_get_mut(pvz_app::render::SELECTOR_REANIM) {
                reanim.update();
            }
        }
    }
    // The store snapshot shows Dave and his bubble: wind his reanimation so
    // the bubble/track images resolve and the pose is settled.
    if which.starts_with("store") {
        let canvas = pvz_render::Canvas::new(WIDTH, HEIGHT);
        let dave_path = pvz_core::reanim_defs::reanim_file(
            pvz_core::reanim_defs::ReanimationType::ReanimCrazyDave,
        );
        for _ in 0..90 {
            let _ = pvz_app::render::build_frame(&mut session, &mut store, canvas);
            if let Some(path) = dave_path {
                if let Some(reanim) = store.reanim_get_mut(path) {
                    reanim.update();
                }
            }
        }
    }

    // the board entity animations advance with the render ticks (`anim_walk`
    // starts at frame 0), so the snapshot winds them forward like the game loop
    if which == "board_anim" {
        // SNAPSHOT_TICKS picks how far the animations are wound forward, so two
        // runs can be diffed to prove the layers actually move
        let ticks: usize = std::env::var("SNAPSHOT_TICKS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(36);
        let canvas = pvz_render::Canvas::new(WIDTH, HEIGHT);
        for _ in 0..ticks {
            let _ = pvz_app::render::build_frame(&mut session, &mut store, canvas);
            store.update_reanim_instances(false);
        }
    }

    // the HUD's art is resolved *during* the draw, and the render list's
    // sprite table is snapshotted before that, so its first frame has
    // zero-sized quads; wind one frame to get the decoded size in place.
    if which == "board_meter" || which == "board_continue" {
        let canvas = pvz_render::Canvas::new(WIDTH, HEIGHT);
        let _ = pvz_app::render::build_frame(&mut session, &mut store, canvas);
    }

    // board_pea_death is a static fixture: the scene injects a dying mid-fade
    // zombie and a pea in flight directly, so no gameplay ticks are needed.

    let canvas = pvz_render::Canvas::new(WIDTH, HEIGHT);
    let list = pvz_app::render::build_frame(&mut session, &mut store, canvas);

    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    // the same letterbox colour the window clears to
    let (chunks, _) = pixels.as_chunks_mut::<4>();
    for chunk in chunks.iter_mut() {
        chunk.copy_from_slice(&[0, 0, 0, 255]);
    }
    // SNAPSHOT_DEBUG=1 lists every quad the frame asked for, with the sprite
    // id and the pixel box it landed in -- the quickest way to find out *what*
    // is painting a region (a wrong cel, a missing sprite, a stray quad).
    if std::env::var_os("SNAPSHOT_DEBUG").is_some() {
        for batch in &list.batches {
            let name = batch
                .sprite
                .and_then(|s| list.sprites.get(s as usize))
                .map(|s| s.id.as_str())
                .unwrap_or("<solid>");
            for q in &batch.quads {
                println!(
                    "{name} {:?} alpha={} tint={:?}",
                    quad_pixel_bounds(&q.quad),
                    q.alpha,
                    q.tint
                );
            }
        }
    }
    let drawn = rasterise(&list, &store, &mut pixels);
    write_png(Path::new(&out), &pixels);
    println!(
        "{}: {} sprites, {} quads, {} batches -> {}",
        which,
        list.sprites.len(),
        list.quad_count(),
        list.batches.len(),
        out
    );
    println!("rasterised {drawn} quads");
}

/// A bare walking zombie for the animation snapshots.
fn snapshot_zombie(pos_x: f32, row: i32, pos_y: f32) -> pvz_core::zombie::Zombie {
    pvz_core::zombie::Zombie {
        zombie_type: pvz_core::enums::ZombieType::ZombieNormal,
        zombie_phase: pvz_core::enums::ZombiePhase::PhaseZombieNormal,
        zombie_height: pvz_core::enums::ZombieHeight::HeightZombieNormal,
        pos_x,
        pos_y,
        vel_x: 0.5,
        vel_z: 0.0,
        row,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: false,
        has_head: true,
        has_arm: true,
        has_object: false,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 200,
        body_max_health: 200,
        helm_type: pvz_core::enums::HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: pvz_core::enums::ShieldType::ShieldtypeNone,
        shield_health: 0,
        shield_max_health: 0,
        flying_health: 0,
        flying_max_health: 0,
        just_got_shot_counter: 0,
        shield_just_got_shot_counter: 0,
        shield_recoil_counter: 0,
        chilled_counter: 0,
        buttered_counter: 0,
        ice_trap_counter: 0,
        blowing_away: false,
        target_col: -1,
        related_zombie_id: 0,
        width: 40,
        height: 40,
        render_order: 0,
        zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
        zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
        from_wave: 1,
        zombie_age: 0,
        dropped_loot: false,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        zombie_fade: -1,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        groan_counter: 0,
        variant: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
    }
}

/// The fog lawn (adventure 4-1) settled after the intro: the fog veil filled
/// in, the seed bank and its packet cost labels on screen.
fn enter_fog_board(session: &mut AppSession) {
    session.scene = Scene::Playing;
    session.level = 31;
    session.pre_new_game();
    session.scene = Scene::Playing;
    let Some(board) = session.board.as_mut() else {
        return;
    };
    board.offset_x = 0;
    board.base.fog_offset = 0.0;
    board.base.fog_blown_countdown = 0;
    board.seed_bank.x = pvz_core::constants::SEED_BANK_OFFSET_X_END;
    board.seed_bank.y = 0;
    board.seed_bank.cut_scene_darken = 0;
    board.base.show_shovel = true;
    // fill the packet strip so its cost labels are on screen
    let seeds = [
        pvz_core::enums::SeedType::SeedPeashooter,
        pvz_core::enums::SeedType::SeedSunflower,
        pvz_core::enums::SeedType::SeedWallnut,
        pvz_core::enums::SeedType::SeedPlantern,
        pvz_core::enums::SeedType::SeedBlover,
        pvz_core::enums::SeedType::SeedPuffshroom,
    ];
    board.seed_bank.num_packets = seeds.len() as i32;
    for (index, seed) in seeds.iter().enumerate() {
        let packet = &mut board.seed_packets[index];
        packet.set_packet_type(*seed, pvz_core::enums::SeedType::SeedNone, false, false);
        packet.x = pvz_core::seed_bank::SeedBank::packet_position_x(
            index as i32,
            seeds.len() as i32,
            false,
            false,
        );
        packet.y = 8;
    }
    // fill the grid like a level that has been running a few seconds
    for _ in 0..90 {
        board.update_fog();
    }
}

/// Put the session into the requested scene.
fn apply_scene(session: &mut AppSession, store: &mut AssetStore, which: &str) {
    match which {
        "title" => {
            session.scene = Scene::Title;
            // run the real state machine until the loading screen is up and the
            // start button has dropped into place, then stop the bar part-way
            let title = &mut session.title;
            title.mark_drawn();
            title.loader_screen_loaded = true;
            for _ in 0..400 {
                title.update(0.5);
            }
            // the bar keeps filling; freeze it at 55% so the grass strip and the
            // rolling sod cap are both visible
            title.bar.width = title.bar.total_width * 0.55;
        }
        "title_full" => {
            session.scene = Scene::Title;
            let title = &mut session.title;
            title.mark_drawn();
            title.loader_screen_loaded = true;
            for _ in 0..400 {
                title.update(1.0);
            }
            title.finish_loading();
            for _ in 0..600 {
                title.update(1.0);
            }
        }
        // the full bar *through the scene machine*, so the five loading-bar
        // sprouts are actually spawned: they come from `scene::tick`, which is
        // what turns `TitleAction::Sprout` into reanimation instances.
        "title_sprouts" => {
            session.scene = Scene::Title;
            session.title.mark_drawn();
            session.title.loader_screen_loaded = true;
            let mut events = Vec::new();
            for _ in 0..3000 {
                pvz_app::scene::tick(session, 1.0, &mut events);
                if session.title.bar.is_full() {
                    break;
                }
            }
            // The sprouts play once and hold, so the settled picture is their
            // final frame: ~130 ticks at anim_rate 18 over a 22-frame
            // definition. The snapshot has no App shell, so it advances the
            // screen-space list itself -- the same call the shell's logic tick
            // makes.
            for _ in 0..140 {
                pvz_app::scene::tick(session, 1.0, &mut events);
                pvz_app::scene::advance_screen_reanims(session, store);
            }
        }
        "title_logo" => {
            session.scene = Scene::Title;
            session.title.mark_drawn();
            session.title.title_state = pvz_ui::title::TitleState::PopcapLogo;
            session.title.state_duration = 200;
            session.title.state_counter = 150;
        }
        "selector" => {
            session.scene = Scene::Selector;
        }
        // ref: GameSelector.cpp:932-933 -- the cursor is on the "change user"
        // wood sign, so that track swaps in its pressed art
        "selector_hover" => {
            session.scene = Scene::Selector;
            session.selector_hover = Some(pvz_ui::selector::SelectorButton::ChangeUser);
        }
        "selector_hover_zombatar" => {
            session.scene = Scene::Selector;
            session.selector_hover = Some(pvz_ui::selector::SelectorButton::Zombatar);
        }
        // ref: NewLawnButton::Draw 370 -- a hovered door swaps in its highlight
        "selector_hover_adventure" => {
            session.scene = Scene::Selector;
            session.selector_hover = Some(pvz_ui::selector::SelectorButton::Adventure);
        }
        "selector_hover_options" => {
            session.scene = Scene::Selector;
            session.selector_hover = Some(pvz_ui::selector::SelectorButton::Options);
        }
        // ref: SyncButtons 407-442 -- the three mode doors are grey when locked
        "selector_locked" => {
            session.scene = Scene::Selector;
        }
        "board" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
            }
        }
        // the day pool lawn: the backdrop's pool hole is painted by the
        // animated PoolEffect water (ref: Board.cpp:5907-5910)
        "board_pool" => {
            session.scene = Scene::Playing;
            session.level = 21;
            session.pre_new_game();
            session.scene = Scene::Playing;
            // the snapshot skips the intro's pan; a settled board sits at 0
            if let Some(board) = session.board.as_mut() {
                board.offset_x = 0;
            }
        }
        "board_pool_night" => {
            session.scene = Scene::Playing;
            session.level = 31;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.offset_x = 0;
            }
        }
        // the fog lawn (adventure 4-1): the fog veil has filled in, phase 0
        "board_fog" => enter_fog_board(session),
        // the same fog lawn while the Ready-Set-Plant banner is up: the text
        // must be painted above the fog (ref: CutScene.cpp:1308)
        "board_fog_ready" => {
            enter_fog_board(session);
            session.cutscene_reanims.push(pvz_app::scene::CutsceneReanim {
                path: "reanim/StartReadySetPlant.reanim",
                x: 400.0,
                y: 324.0,
                age: 0,
                scale_x: 1.0,
                scale_y: 1.0,
                anim_time: 0.6,
                anim_rate: 0.0,
                loop_once_and_hold: false,
                play_once: false,
                layer: None,
                track_color: None,
                shake_track: None,
                shake_override: 0.0,
            });
        }
        // coins, a diamond and level-award props sitting inside the fog must
        // stay visible above it (ref: Coin.cpp:127-260 -- every coin render
        // order is above RENDER_LAYER_FOG)
        "board_fog_coins" => {
            enter_fog_board(session);
            if let Some(board) = session.board.as_mut() {
                use pvz_core::enums::{CoinMotion, CoinType};
                board.add_coin_at(600, 220, CoinType::CoinGold, CoinMotion::CoinMotionCoin);
                board.add_coin_at(680, 180, CoinType::CoinDiamond, CoinMotion::CoinMotionCoin);
                board.add_coin_at(720, 300, CoinType::CoinTaco, CoinMotion::CoinMotionCoin);
                board.add_coin_at(630, 450, CoinType::CoinTrophy, CoinMotion::CoinMotionCoin);
                board.add_coin_at(730, 420, CoinType::CoinFinalSeedPacket, CoinMotion::CoinMotionCoin);
            }
        }
        // the same fog lawn with a plantern punching its four-cell hole
        "board_fog_plantern" => {
            enter_fog_board(session);
            if let Some(board) = session.board.as_mut() {
                let _ = pvz_core::gameplay::add_plant(
                    board,
                    7,
                    2,
                    pvz_core::enums::SeedType::SeedPlantern,
                    pvz_core::enums::SeedType::SeedNone,
                );
                for _ in 0..90 {
                    board.update_fog();
                }
            }
            // the plantern's lantern shine is a looping particle system: spawn
            // it and let the emitters fill before the frame is drawn
            session.drain_particle_requests();
            for _ in 0..20 {
                session.update_particles();
            }
        }
        // a resumed level: the board paints behind the saved-game box
        "board_continue" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.base.level = 6;
            }
            session.open_continue_dialog();
        }
        // a level board whose wave counter is part-way, so the snapshot shows
        // the progress meter filling inside its trough
        "board_meter" => {
            // a named profile, so the intro's "{PLAYER}'s House" advice has a
            // name to substitute (CutScene.cpp:922)
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.name = "Dave".into();
            player.level = 1;
            session.player = Some(player);
            session.level = 1;
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                // 20 waves / 10 per flag puts two flags on the meter; wave
                // 11 has raised the first one and left the second down
                board.first_time_adventure = true;
                board.base.level = 12;
                board.base.current_wave = 11;
                board.base.num_waves = 20;
                board.base.flag_raise_counter = 0;
                board.base.progress_meter_width = 96;
            }
        }
        // the level-8 board with a committed seed bank and a few plants, so
        // the snapshot shows the packet strip the chooser would have filled
        "board_seeded" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.seed_bank.num_packets = 6;
                board.seed_bank.width = 446;
                let seeds = [
                    pvz_core::enums::SeedType::SeedSunflower,
                    pvz_core::enums::SeedType::SeedPeashooter,
                    pvz_core::enums::SeedType::SeedWallnut,
                    pvz_core::enums::SeedType::SeedPotatomine,
                    pvz_core::enums::SeedType::SeedSnowpea,
                    pvz_core::enums::SeedType::SeedCherrybomb,
                ];
                for (index, seed) in seeds.iter().enumerate() {
                    let packet = &mut board.seed_packets[index];
                    packet.set_packet_type(
                        *seed,
                        pvz_core::enums::SeedType::SeedNone,
                        false,
                        false,
                    );
                    packet.x = pvz_core::seed_bank::SeedBank::packet_position_x(
                        index as i32,
                        6,
                        false,
                        false,
                    );
                    packet.y = 8;
                }
                board.base.sun_money = 150;
                pvz_core::gameplay::add_plant(
                    board,
                    0,
                    2,
                    pvz_core::enums::SeedType::SeedSunflower,
                    pvz_core::enums::SeedType::SeedNone,
                );
                pvz_core::gameplay::add_plant(
                    board,
                    1,
                    2,
                    pvz_core::enums::SeedType::SeedPeashooter,
                    pvz_core::enums::SeedType::SeedNone,
                );
            }
        }
        // a nighttime board whose awake ice-shroom was driven through the real
        // 100-tick fuse: the zombies are chilled and trapped (bluish, frozen at
        // their walk frame) and the board freeze counter has started.
        // ref: Plant::UpdateIceShroom (Plant.cpp:1603-1610) -> DoSpecial
        // (4362-4369) -> IceZombies (4203-4224) -> Zombie::HitIceTrap (8385-8422).
        "board_ice_shroom" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background2Night;
                board.stage.is_night = true;
                board.base.level = 11;
                pvz_core::gameplay::add_plant(
                    board,
                    3,
                    2,
                    pvz_core::enums::SeedType::SeedIceshroom,
                    pvz_core::enums::SeedType::SeedNone,
                )
                .expect("ice-shroom planted");

                let y1 = board.grid_to_pixel_y(3, 1) as f32;
                let y2 = board.grid_to_pixel_y(3, 2) as f32;
                let y3 = board.grid_to_pixel_y(3, 3) as f32;
                let normal = snapshot_zombie(380.0, 1, y1);
                let _ = board.zombies.alloc(normal);
                let mut pail = snapshot_zombie(410.0, 2, y2);
                pail.zombie_type = pvz_core::enums::ZombieType::ZombiePail;
                pail.helm_type = pvz_core::enums::HelmType::HelmtypePail;
                pail.helm_health = 1100;
                pail.helm_max_health = 1100;
                pail.body_health = 1100;
                pail.body_max_health = 1100;
                let _ = board.zombies.alloc(pail);
                let mut door = snapshot_zombie(300.0, 3, y3);
                door.zombie_type = pvz_core::enums::ZombieType::ZombieDoor;
                door.shield_type = pvz_core::enums::ShieldType::ShieldtypeDoor;
                door.shield_health = 1100;
                door.shield_max_health = 1100;
                let _ = board.zombies.alloc(door);

                // the real fuse: 100 board updates let UpdateIceShroom arm,
                // count down and detonate through the plant array
                for _ in 0..100 {
                    board.update(true);
                }
                // a second, freshly planted ice-shroom for the plant art
                pvz_core::gameplay::add_plant(
                    board,
                    0,
                    1,
                    pvz_core::enums::SeedType::SeedIceshroom,
                    pvz_core::enums::SeedType::SeedNone,
                );
            }
            // spawn the ICE_TRAP blast particle the DoSpecial queued and let
            // it advance a little so the frame shows the freeze wave
            session.drain_particle_requests();
            for _ in 0..8 {
                session.update_particles();
            }
        }
        // a live level-1 board with a peashooter and a zombie, so the snapshot
        // can show the pea the shooter fires and a dying zombie's death anim.
        "board_pea_death" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.base.level = 1;
                // a peashooter on row 0 and a weak zombie just ahead of it
                pvz_core::gameplay::add_plant(
                    board,
                    0,
                    1,
                    pvz_core::enums::SeedType::SeedPeashooter,
                    pvz_core::enums::SeedType::SeedNone,
                );
                let z = pvz_core::zombie::Zombie {
                    zombie_type: pvz_core::enums::ZombieType::ZombieNormal,
                    zombie_phase: pvz_core::enums::ZombiePhase::PhaseZombieDying,
                    zombie_height: pvz_core::enums::ZombieHeight::HeightZombieNormal,
                    pos_x: 300.0,
                    pos_y: 80.0,
                    vel_x: 0.0,
                    vel_z: 0.0,
                    row: 0,
                    altitude: 0.0,
                    scale_zombie: 1.0,
                    dead: false,
                    has_head: true,
                    has_arm: true,
                    has_object: false,
                    in_pool: false,
                    on_high_ground: false,
                    is_eating: false,
                    mind_controlled: false,
                    body_health: 20,
                    body_max_health: 20,
                    helm_type: pvz_core::enums::HelmType::HelmtypeNone,
                    helm_health: 0,
                    helm_max_health: 0,
                    shield_type: pvz_core::enums::ShieldType::ShieldtypeNone,
                    shield_health: 0,
                    shield_max_health: 0,
                    flying_health: 0,
                    flying_max_health: 0,
                    just_got_shot_counter: 0,
                    shield_just_got_shot_counter: 0,
                    shield_recoil_counter: 0,
                    chilled_counter: 0,
                    buttered_counter: 0,
                    ice_trap_counter: 0,
                    blowing_away: false,
                    target_col: -1,
                    related_zombie_id: 0,
                    width: 40,
                    height: 40,
                    render_order: 0,
                    zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
                    zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
                    from_wave: 1,
                    zombie_age: 0,
                    anim_ticks_per_frame: 12,
                    anim_counter: 0,
                    frame: 0,
                    dropped_loot: false,
                    // mid-fade so the alpha dims the corpse a little
                    zombie_fade: 5,
                    phase_counter: 0,
                    flat_tires: false,
                    zamboni_wheelie2: false,
                    groan_counter: 0,
                    variant: false,
                    summon_counter: 0,
                    follower_zombie_id: [0; 4],
                };
                let _ = board.zombies.alloc(z);
                // a pea in flight, so the snapshot shows the static sprite draw
                let mut pea = pvz_core::projectile::Projectile::new(
                    pvz_core::enums::ProjectileType::ProjectilePea,
                    pvz_core::enums::ProjectileMotion::MotionStraight,
                    0,
                    200.0,
                    80.0,
                );
                pea.damage_range_flags = 1;
                let _ = board.projectiles.alloc(pea);
            }
        }
        // the entity animations: a walking zombie (anim_walk), an eating one
        // (anim_eat) and a peashooter that has just fired (head anim_shooting)
        "board_anim" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.base.level = 1;
                pvz_core::gameplay::add_plant(
                    board,
                    0,
                    1,
                    pvz_core::enums::SeedType::SeedPeashooter,
                    pvz_core::enums::SeedType::SeedNone,
                );
                pvz_core::gameplay::add_plant(
                    board,
                    1,
                    5,
                    pvz_core::enums::SeedType::SeedSunflower,
                    pvz_core::enums::SeedType::SeedNone,
                );
                let mut walker = snapshot_zombie(250.0, 0, 80.0);
                walker.vel_x = 0.5;
                let _ = board.zombies.alloc(walker);
                let mut eater = snapshot_zombie(500.0, 1, 180.0);
                eater.is_eating = true;
                let _ = board.zombies.alloc(eater);
                // SNAPSHOT_FADE=<ticks> shows the end-of-level veil part-way
                if let Ok(fade) = std::env::var("SNAPSHOT_FADE") {
                    if let Ok(ticks) = fade.parse::<i32>() {
                        board.base.board_fade_out_counter = ticks;
                    }
                }
                // wind the peashooter's shot up so its head plays the shooting
                // layer when the snapshot is taken
                if let Some(plant) = board.plants.get_at_mut(0) {
                    plant.state = pvz_core::plant::PlantState::Ready;
                    plant.shooting_counter = 30;
                }
            }
        }
        // a pole vaulter mid-jump: the pole is gone and the jump pose plays
        // (ref: UpdateZombiePolevaulter 1725-1736, DropPole 3478-3486)
        "board_vault" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.base.level = 1;
                let mut vault = snapshot_zombie(300.0, 3, 380.0);
                vault.zombie_type = pvz_core::enums::ZombieType::ZombiePolevaulter;
                vault.zombie_phase = pvz_core::enums::ZombiePhase::PhasePolevaulterInVault;
                vault.has_object = false;
                vault.zombie_attack_rect = pvz_core::rect::Rect::new(50, 0, 20, 115);
                let _ = board.zombies.alloc(vault);
            }
        }
        // the two carried-object zombies: the flag zombie's flag reanimation
        // (ref: Zombie.cpp:581-597) and the pole vaulter's pole (a body track).
        "board_carried" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.base.level = 1;
                use pvz_core::enums::ZombieType;
                let mut flag = snapshot_zombie(180.0, 1, 180.0);
                flag.zombie_type = ZombieType::ZombieFlag;
                flag.has_object = true;
                let _ = board.zombies.alloc(flag);
                let mut vault = snapshot_zombie(300.0, 3, 380.0);
                vault.zombie_type = ZombieType::ZombiePolevaulter;
                vault.zombie_phase = pvz_core::enums::ZombiePhase::PhasePolevaulterPreVault;
                vault.has_object = true;
                vault.zombie_attack_rect = pvz_core::rect::Rect::new(-29, 0, 70, 115);
                let _ = board.zombies.alloc(vault);
            }
        }
        // the damage visuals: the three traffic-cone stages, a dropped cone, a
        // zombie that lost its arm and the wall-nut's two crack stages.
        // ref: TakeHelmDamage (Zombie.cpp:7738-7799), DropHelm (7666-7715),
        // SetupReanimForLostArm (3695-3818), Plant::AnimateNuts (3090-3145)
        "board_damage" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.base.level = 1;
                use pvz_core::enums::{HelmType, SeedType, ZombieType};
                let cone = |x: f32, row: i32, helm: i32| {
                    let mut z = snapshot_zombie(x, row, row as f32 * 100.0 + 80.0);
                    z.zombie_type = ZombieType::ZombieTrafficCone;
                    z.helm_type = if helm > 0 {
                        HelmType::HelmtypeTrafficCone
                    } else {
                        HelmType::HelmtypeNone
                    };
                    z.helm_health = helm;
                    z.helm_max_health = 370;
                    z
                };
                // the board draws 220 px right of the origin (BOARD_OFFSET), so
                // 520 is the rightmost column that still lands on the canvas
                let _ = board.zombies.alloc(cone(440.0, 0, 370));
                let _ = board.zombies.alloc(cone(440.0, 1, 200));
                let _ = board.zombies.alloc(cone(440.0, 2, 100));
                let _ = board.zombies.alloc(cone(440.0, 3, 0));
                // a zombie that lost its lower arm // ref: UpdateDamageStates
                let mut armless = snapshot_zombie(520.0, 4, 480.0);
                armless.has_arm = false;
                let _ = board.zombies.alloc(armless);
                // the wall-nut at full, cracked and badly cracked health
                for (col, health) in [(0, 4000), (1, 2665), (2, 1332)] {
                    let index = pvz_core::gameplay::add_plant(
                        board,
                        col,
                        4,
                        SeedType::SeedWallnut,
                        SeedType::SeedNone,
                    );
                    if let Some(plant) = index.and_then(|i| board.plants.get_at_mut(i as u32)) {
                        plant.plant_health = health;
                    }
                }
            }
        }
        // the level's reward packet lying on the lawn, waiting for the click
        // that ends the level (ref: Coin.cpp:799-1004)
        "board_award_coin" => {
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.scene = Scene::Playing;
            if let Some(board) = session.board.as_mut() {
                board.base.background = BackgroundType::Background1Day;
                board.base.level = 1;
                board.first_time_adventure = true;
                board.add_coin_at(
                    360,
                    260,
                    pvz_core::enums::CoinType::CoinFinalSeedPacket,
                    pvz_core::enums::CoinMotion::CoinMotionCoin,
                );
                // the milestone awards use the same code path
                board.add_coin_at(
                    520,
                    260,
                    pvz_core::enums::CoinType::CoinTrophy,
                    pvz_core::enums::CoinMotion::CoinMotionCoin,
                );
                board.add_coin_at(
                    640,
                    260,
                    pvz_core::enums::CoinType::CoinShovel,
                    pvz_core::enums::CoinMotion::CoinMotionCoin,
                );
            }
        }
        // adventure 4-5 (level 35) -- the vase-breaker: fifteen pots on the
        // night lawn. The pointer hovers the first pot so the additive
        // highlight and the use-the-shovel advice are both visible.
        "vase" | "vase_swing" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.name = "Dave".into();
            player.level = 35;
            player.finished_adventure = 0;
            session.player = Some(player);
            session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
            session.level = 35;
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.start_playing();
            let (x, y) = {
                let board = session.board.as_ref().expect("the level-35 board");
                let (_, pot) = board
                    .grid_items
                    .iter()
                    .find(|(_, item)| !item.dead)
                    .expect("a pot");
                (
                    board.grid_to_pixel_x(pot.grid_x) + 40,
                    board.grid_to_pixel_y(pot.grid_x, pot.grid_y) + 40,
                )
            };
            session.pointer = (x, y);
            if let Some(board) = session.board.as_mut() {
                pvz_core::gameplay::update_scary_pot_highlight(board, x, y);
            }
            if which == "vase_swing" {
                let _ = session.board_click(x, y);
                session.drain_particle_requests();
                for _ in 0..6 {
                    pvz_app::scene::advance_challenge_mallet(session, store);
                }
                session.update_particles();
            }
        }
        // adventure 2-5 (Whack-a-Zombie): the REANIM_HAMMER cursor over a
        // zombie. `whack` rests the hammer on its held last frame;
        // `whack_swing` has just clicked, so the cursor reanimation sits at
        // 0.2 and the bare zombie is gone (DieWithLoot).
        // `whack_settled` winds the shell's cursor reanimation forward so the
        // hammer is back on its held last frame.
        "whack" | "whack_swing" | "whack_settled" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.name = "Dave".into();
            player.level = 15;
            session.player = Some(player);
            session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
            session.level = 15;
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.start_playing();
            if let Some(board) = session.board.as_mut() {
                let index = pvz_core::gameplay::add_zombie_in_row(
                    board,
                    pvz_core::enums::ZombieType::ZombieNormal,
                    2,
                    0,
                )
                .expect("the zombie spawns");
                let zombie = board.zombies.get_at_mut(index as u32).unwrap();
                zombie.pos_x = 300.0;
                zombie.pos_y = 280.0;
                zombie.vel_x = 0.0;
            }
            // the pointer sits on the zombie body: the click circle is
            // centred 20 px above it (Challenge.cpp:958)
            session.pointer = (357, 330);
            if which == "whack_swing" {
                let _ = session.board_click(357, 330);
                // the click queued the POW particle; the shell normally
                // drains and advances the effect systems each tick
                session.drain_particle_requests();
                session.update_particles();
            }
            if which == "whack_settled" {
                let _ = session.board_click(357, 330);
                session.drain_particle_requests();
                for _ in 0..240 {
                    session.update_particles();
                    pvz_app::scene::advance_cursor_reanim(session, store);
                }
            }
        }
        // the zen garden board: a few potted plants, the toolbar and the shop
        "zen_board" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.name = "Dave".into();
            player.level = 10;
            player.finished_adventure = 1;
            player.coins = 500;
            let potted = |seed, age, x, y| {
                let mut p = pvz_core::save::player::PottedPlant::default();
                p.seed_type = seed;
                p.which_zen_garden = pvz_core::enums::GardenType::GardenMain;
                p.plant_age = age;
                p.x = x;
                p.y = y;
                p.feedings_per_grow = 3;
                p
            };
            player.potted_plants.push(potted(
                pvz_core::enums::SeedType::SeedMarigold,
                pvz_core::enums::PottedPlantAge::PlantageFull,
                1,
                1,
            ));
            player.potted_plants.push(potted(
                pvz_core::enums::SeedType::SeedSunflower,
                pvz_core::enums::PottedPlantAge::PlantageMedium,
                3,
                2,
            ));
            player.potted_plants.push(potted(
                pvz_core::enums::SeedType::SeedPeashooter,
                pvz_core::enums::PottedPlantAge::PlantageSmall,
                5,
                0,
            ));
            player.potted_plants.push(potted(
                pvz_core::enums::SeedType::SeedWallnut,
                pvz_core::enums::PottedPlantAge::PlantageSprout,
                6,
                3,
            ));
            let offset = pvz_core::save::player::PURCHASE_COUNT_OFFSET;
            player.purchases[pvz_core::enums::StoreItem::StoreItemFertilizer as usize] = offset + 2;
            player.purchases[pvz_core::enums::StoreItem::StoreItemBugSpray as usize] = offset + 1;
            player.purchases[pvz_core::enums::StoreItem::StoreItemPhonograph as usize] = 1;
            player.purchases[pvz_core::enums::StoreItem::StoreItemGardeningGlove as usize] = 1;
            player.purchases[pvz_core::enums::StoreItem::StoreItemWheelBarrow as usize] = 1;
            player.purchases[pvz_core::enums::StoreItem::StoreItemStinkyTheSnail as usize] = 2;
            session.player = Some(player);
            session.level = 10;
            session.game_mode = pvz_core::enums::GameMode::GamemodeChallengeZenGarden;
            session.scene = Scene::Playing;
            session.pre_new_game();
            session.start_playing();
            session.menu_button_visible = true;
            session.store_button_visible = true;
            if let Some(board) = session.board.as_mut() {
                let now = board.zen.clock.now;
                for plant in board.zen.plants.iter_mut() {
                    plant.last_watered_time = now;
                    plant.last_need_fulfilled_time = now;
                }
                // a thirsty full plant shows the need bubble
                if let Some(p) = board.zen.plants.get_mut(0) {
                    p.last_watered_time = now - 100;
                    p.last_need_fulfilled_time = 0;
                    p.plant_need = pvz_core::enums::PottedPlantNeed::PlantneedNone;
                }
                if let Some(stinky) = board
                    .zen
                    .grid_items
                    .iter_mut()
                    .find(|g| g.grid_item_type == pvz_core::enums::GridItemType::GriditemStinky)
                {
                    stinky.grid_item_state =
                        pvz_core::enums::GridItemState::GriditemStinkyWalkingLeft;
                }
            }
        }
        "store" | "store_zen" | "store_upgrades" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.level = 50;
            player.finished_adventure = 1;
            player.coins = 12_345;
            player.purchases[pvz_core::enums::StoreItem::StoreItemPacketUpgrade as usize] = 1;
            session.player = Some(player);
            session.level = 50;
            session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Store);
            let mut screen = pvz_ui::store::StoreScreen::new(
                session,
                pvz_ui::store::StoreIntro::None,
            );
            // settle the sign and hatch so the snapshot shows the real page
            screen.store_time = 160;
            screen.drawn_once = true;
            screen.hatch_open = true;
            screen.hatch_timer = 0;
            let dave_message = match which {
                "store_zen" => {
                    screen.page = pvz_core::enums::StorePages::StorePageZen1;
                    screen.mouse_over_item =
                        pvz_core::enums::StoreItem::StoreItemGoldWateringcan;
                    2019
                }
                "store_upgrades" => {
                    screen.page = pvz_core::enums::StorePages::StorePagePlantUpgrades;
                    screen.mouse_over_item =
                        pvz_core::enums::StoreItem::StoreItemPlantGatlingpea;
                    2000
                }
                _ => 3100,
            };
            session.store = Some(screen);
            session.start_dave_dialog(dave_message, store.strings());
        }
        // ref: LawnApp::DoNewOptions (610-618) -- the dialog is added *over*
        // the selector, so the snapshot has to settle the selector backdrop
        // first (the draw path drives `anim_open` itself, see `main`)
        "options" => {
            session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Options);
        }
        "zen" => {
            session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::ZenGarden);
        }
        "almanac" => {
            session.pre_new_game();
            session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Almanac {
                seed: pvz_core::enums::SeedType::SeedNone,
                zombie: -1,
            });
            // the plants page shows the grid
            if let Some(dialog) = session.almanac.as_mut() {
                dialog.show_plant(pvz_core::enums::SeedType::SeedPeashooter);
            }
        }
        "chooser" => open_chooser(session),
        // the panel reached the way the game reaches it: the real cutscene is
        // ticked until the chooser slides in, so the bank strip/positions are
        // the ones the player sees
        "chooser_real" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.level = 12;
            session.player = Some(player);
            session.level = 12;
            session.scene = Scene::Selector;
            let mut events = Vec::new();
            pvz_app::scene::route_starting_game(session, &mut events);
            session.scene = Scene::LevelIntro;
            let mut guard = 0;
            while session.scene != Scene::SeedChoosing && guard < 8000 {
                pvz_app::scene::tick(session, 1.0, &mut events);
                guard += 1;
            }
            if let Some(chooser) = session.chooser.as_mut() {
                chooser.mouse_visible = true;
            }
        }
        // the same panel after the player banked their seeds: the "Let's Rock"
        // plate is armed (white label) and the pointer hovers it (glow)
        "chooser_filled" => {
            open_chooser(session);
            fill_chooser_bank(session);
            if let Some(chooser) = session.chooser.as_ref() {
                let button = chooser.start_button;
                let pointer = (button.x + button.width / 2, button.y + button.height / 2);
                session.chooser_mouse_move(pointer.0, pointer.1);
                session.tick_chooser();
            }
        }
        // the Imitater packet button and its grid add-on (61-158)
        "chooser_imitater" => {
            // the profile that owns the Imitater (LawnApp::HasSeedType)
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.level = 12;
            player.purchases[pvz_core::enums::StoreItem::StoreItemPlantImitater as usize] = 1;
            session.player = Some(player);
            open_chooser(session);
        }
        // the chooser's menu plate: the options box over the pick screen (no
        // Restart / View Almanac rows, and Back To Game returns here)
        "chooser_options" => {
            open_chooser(session);
            let button = session
                .chooser
                .as_ref()
                .expect("the chooser was just built")
                .menu_button;
            let (x, y) = (button.x + 50, button.y + 20);
            session.chooser_mouse_move(x, y);
            session.tick_chooser();
            let _ = session.chooser_mouse_down(x, y);
            let _ = session.chooser_mouse_up(x, y);
        }
        // the Imitater's "choose a seed to copy" box over the panel
        "imitater_dialog" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.level = 12;
            player.purchases[pvz_core::enums::StoreItem::StoreItemPlantImitater as usize] = 1;
            session.player = Some(player);
            open_chooser(session);
            // ref: SeedChooserScreen.cpp:1010-1020 -- the Imitater packet button
            // opens the box on the press
            let button = session
                .chooser
                .as_ref()
                .expect("the chooser was just built")
                .imitater_button;
            let (x, y) = (button.x + 25, button.y + 35);
            session.chooser_mouse_move(x, y);
            session.tick_chooser();
            let _ = session.chooser_mouse_down(x, y);
            pvz_app::scene::settle_imitater_dialog(session, store);
            // hover the second card so the box's tooltip is up
            let hover = session
                .imitater_dialog
                .as_ref()
                .map(|dialog| dialog.seed_position(pvz_core::enums::SeedType::SeedSunflower));
            if let Some((x, y)) = hover {
                pvz_app::scene::imitater_mouse_move(session, x + 20, y + 30);
                pvz_app::scene::tick_imitater_tooltip(session, store);
            }
        }
        // the seed tooltip over a grid packet (ToolTipWidget::Draw)
        "chooser_tooltip" => {
            open_chooser(session);
            hover_first_packet(session);
            session.tick_chooser();
            pvz_app::scene::tick_chooser_tooltip(session, store);
        }
        "help" => {
            session.open_help_note();
            // the note opens behind a 180-tick black veil (AwardScreen.cpp:420);
            // run the fade out so the snapshot shows the settled picture
            for _ in 0..pvz_ui::award::FADE_IN_TICKS {
                if let Some(screen) = session.award.as_mut() {
                    screen.update((0, 0), false, false);
                }
            }
        }
        "achievements" => {
            session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Achievements);
            session.achievements = Some(pvz_ui::achievements::AchievementsList::default());
        }
        "zombatar" => {
            session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Zombatar);
            session.zombatar = Some(pvz_ui::zombatar_screen::ZombatarScreen::default());
        }
        // the note with the pointer over its [MAIN_MENU_BUTTON]: the hover
        // highlight and the additive glow (GameButton.cpp:183-196)
        "help_hover" => {
            session.open_help_note();
            let rect = session.award.as_ref().unwrap().start_button.rect;
            let pointer = (rect.x + rect.width / 2, rect.y + rect.height / 2);
            session.pointer = pointer;
            for _ in 0..pvz_ui::award::FADE_IN_TICKS {
                if let Some(screen) = session.award.as_mut() {
                    screen.update(pointer, false, false);
                }
            }
        }
        "award" => {
            session.open_help_note();
        }
        // a finished adventure level: the note hands out the level's plant
        // packet (AwardScreen.cpp:274-288 + DrawAwardSeed). The profile level
        // is already the *next* one when the note opens (the C++ reads
        // mPlayerInfo->GetLevel() at draw time), so level 4 shows the level-3
        // award.
        "award_level" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.name = "Dave".into();
            player.level = 4;
            session.player = Some(player);
            session.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
            for _ in 0..pvz_ui::award::FADE_IN_TICKS {
                if let Some(screen) = session.award.as_mut() {
                    screen.update((0, 0), false, false);
                }
            }
        }
        // the note page a milestone level shows instead of a seed packet: the
        // profile is already at the *next* level when the note opens, so a
        // level-10 note (ref: AwardScreen.cpp:350-356) needs player level 10,
        // i.e. the profile that just finished level 9
        "award_note" => {
            let mut player = pvz_core::save::player::PlayerInfo::new();
            player.name = "Dave".into();
            player.level = 10;
            session.player = Some(player);
            session.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
            for _ in 0..pvz_ui::award::FADE_IN_TICKS {
                if let Some(screen) = session.award.as_mut() {
                    screen.update((0, 0), false, false);
                }
            }
        }
        "challenge" => {
            session.open_challenge(pvz_core::enums::ChallengePage::ChallengePageChallenge);
        }
        "challenge_survival" => {
            session.open_challenge(pvz_core::enums::ChallengePage::ChallengePageSurvival);
        }
        "challenge_puzzle" => {
            session.open_challenge(pvz_core::enums::ChallengePage::ChallengePagePuzzle);
        }
        "quit" => {
            session.scene = Scene::Selector;
            session.open_quit_confirm();
        }
        // the in-game menu's two confirm boxes, drawn over the selector
        "leave_game" => {
            session.scene = Scene::Selector;
            session.open_back_to_main_confirm();
        }
        "restart_game" => {
            session.scene = Scene::Selector;
            session.open_restart_confirm();
        }
        "mode_locked" => {
            session.scene = Scene::Selector;
            session.open_mode_locked("[MINIGAME_LOCKED_MESSAGE]");
        }
        "user" => {
            session.scene = Scene::Selector;
            session.profiles = vec!["Dave".to_string(), "Penny".to_string()];
            session.open_user_dialog();
        }
        "user_saved" => {
            // boot from a real users.dat so the picker shows what was loaded
            let dir = std::env::temp_dir().join("pvz-rs-snapshot-profiles");
            let _ = std::fs::remove_dir_all(&dir);
            let mut store = pvz_app::profile_store::ProfileStore::new(&dir);
            let _ = store.load();
            let mut dave = store.add_profile("Dave").unwrap();
            dave.level = 12;
            let _ = store.save_player(&dave);
            let _ = store.add_profile("Penny");
            let _ = store.save();
            let store = pvz_app::profile_store::ProfileStore::new(&dir);
            *session = pvz_app::scene::AppSession::new(None, false, false).boot_with_store(store);
            session.scene = Scene::Selector;
            session.open_user_dialog();
        }
        "new_user" => {
            session.scene = Scene::Selector;
            session.open_create_user_dialog();
        }
        // the delete confirm over the picker: the box has to be visible, not
        // buried under "WHO ARE YOU?"
        "delete_confirm" => {
            session.scene = Scene::Selector;
            session.profiles = vec!["Dave".to_string(), "Penny".to_string()];
            session.player = Some(pvz_core::save::player::PlayerInfo::new());
            session.player.as_mut().unwrap().name = "Dave".to_string();
            session.open_user_dialog();
            session.open_delete_user_confirm("Dave");
        }
        // the name warning over the create box: same stacking rule
        "name_error" => {
            session.scene = Scene::Selector;
            session.open_create_user_dialog();
            session.open_name_error(false);
        }
        other => {
            eprintln!("unknown scene {other:?}; using title");
            apply_scene(session, store, "title");
        }
    }
}

/// The seed-choosing panel, held open with the cutscene parked past preload.
/// Level 12 so ChooseSeedsOnCurrentLevel is true (first-time adventure up to
/// level 7 skips the chooser).
fn open_chooser(session: &mut AppSession) {
    // level 12 so ChooseSeedsOnCurrentLevel is true (first-time adventure up to
    // level 7 skips the chooser). The level has to be set *before* the board is
    // built: a level-1 board comes with the tutorial peashooter already in its
    // bank, which a later patch left sitting in slot 0.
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
    // the bank has slid down to its resting slot by the time the chooser is
    // up (CutScene.cpp:1180-1193); the snapshots skip the cutscene, so put it
    // there by hand or the chooser's bank cards land at y = -87
    if let Some(board) = session.board.as_mut() {
        board.seed_bank.x = pvz_core::constants::SEED_BANK_OFFSET_X;
        board.seed_bank.y = 0;
        board.seed_bank.cut_scene_darken = 128;
    }
}

/// The centre of every clickable card still sitting in the chooser grid.
fn chooser_grid_slots(session: &AppSession) -> Vec<(i32, i32)> {
    use pvz_ui::seed_chooser::{ChooserContext, ChosenSeedState};
    let Some(chooser) = session.chooser.as_ref() else {
        return Vec::new();
    };
    chooser
        .chosen_seeds
        .iter()
        .filter(|chosen| chosen.seed_state == ChosenSeedState::SeedInChooser)
        .filter(|chosen| ChooserContext::has_seed_type(session, chosen.seed_type))
        .map(|chosen| (chosen.x + 25, chosen.y + 35))
        .collect()
}

/// Click the grid until the bank holds every packet it can.
fn fill_chooser_bank(session: &mut AppSession) {
    use pvz_ui::seed_chooser::ChooserContext;
    let packets = ChooserContext::num_packets(session);
    for _ in 0..packets {
        let Some(&(x, y)) = chooser_grid_slots(session).first() else {
            break;
        };
        session.chooser_mouse_move(x, y);
        let _ = session.chooser_mouse_down(x, y);
        // the packet flies for 25 ticks (ClickedSeedInChooser, 838)
        for _ in 0..30 {
            session.tick_chooser();
        }
    }
}

/// Park the pointer on the first grid card so its tooltip shows.
fn hover_first_packet(session: &mut AppSession) {
    if let Some(&(x, y)) = chooser_grid_slots(session).first() {
        session.chooser_mouse_move(x, y);
    }
}

/// Blend every quad into the RGBA buffer.
fn rasterise(list: &RenderList, store: &AssetStore, pixels: &mut [u8]) -> usize {
    let mut drawn = 0;
    for batch in &list.batches {
        match batch.sprite {
            Some(sprite) => {
                let Some(texture) = store.texture(sprite) else {
                    continue;
                };
                let repeat = list
                    .sprites
                    .get(sprite as usize)
                    .map(|sprite| sprite.repeat)
                    .unwrap_or(false);
                for quad in &batch.quads {
                    blend_quad(quad, texture, pixels, repeat);
                    drawn += 1;
                }
            }
            // ref: Graphics::FillRect -- a flat fill with no texture at all
            None => {
                for quad in &batch.quads {
                    blend_solid(quad, pixels);
                    drawn += 1;
                }
            }
        }
    }
    drawn
}

/// Blend a solid-colour quad: the tint *is* the colour.
fn blend_solid(quad: &pvz_render::BatchedQuad, pixels: &mut [u8]) {
    let (left, top, right, bottom) = quad_pixel_bounds(&quad.quad);
    for py in top.max(0)..bottom.min(HEIGHT as i32) {
        for px in left.max(0)..right.min(WIDTH as i32) {
            let di = ((py as u32 * WIDTH + px as u32) * 4) as usize;
            let alpha = quad.alpha;
            for c in 0..3 {
                let src = quad.tint[c] * 255.0;
                let dst = pixels[di + c] as f32;
                pixels[di + c] = (src * alpha + dst * (1.0 - alpha)).clamp(0.0, 255.0) as u8;
            }
            pixels[di + 3] = 255;
        }
    }
}

/// NDC -> pixels, y down.
fn to_px(x: f32, y: f32) -> (f32, f32) {
    (
        ((x + 1.0) * 0.5 * WIDTH as f32).clamp(0.0, WIDTH as f32),
        ((1.0 - y) * 0.5 * HEIGHT as f32).clamp(0.0, HEIGHT as f32),
    )
}

/// The pixel bounds a canvas-space quad covers.
fn quad_pixel_bounds(quad: &Quad) -> (i32, i32, i32, i32) {
    let (x0, y0) = to_px(quad.corners[0].0, quad.corners[0].1);
    let (x1, y1) = to_px(quad.corners[2].0, quad.corners[2].1);
    (
        x0.min(x1).floor() as i32,
        y0.min(y1).floor() as i32,
        x0.max(x1).ceil() as i32,
        y0.max(y1).ceil() as i32,
    )
}

fn blend_quad(
    quad: &pvz_render::BatchedQuad,
    texture: &pvz_app::assets::Texture,
    pixels: &mut [u8],
    repeat: bool,
) {
    // A per-corner quad (the pool water mesh): rasterise its two triangles
    // with interpolated UVs and per-corner alpha. Everything else keeps the
    // cheap axis-aligned path below.
    if let Some(corners) = quad.corners {
        let px = quad.quad.corners.map(|(x, y)| to_px(x, y));
        for triangle in corners.triangles {
            let index = [
                triangle[0] as usize,
                triangle[1] as usize,
                triangle[2] as usize,
            ];
            blend_triangle(
                px[index[0]],
                px[index[1]],
                px[index[2]],
                corners.uv[index[0]],
                corners.uv[index[1]],
                corners.uv[index[2]],
                corners.alpha[index[0]] * quad.alpha,
                corners.alpha[index[1]] * quad.alpha,
                corners.alpha[index[2]] * quad.alpha,
                quad.tint,
                texture,
                pixels,
                repeat,
            );
        }
        return;
    }
    let Quad { uv, .. } = quad.quad;
    let (left, top, right, bottom) = quad_pixel_bounds(&quad.quad);
    let width = (right - left).max(1) as f32;
    let height = (bottom - top).max(1) as f32;

    for py in top.max(0)..bottom.min(HEIGHT as i32) {
        for px in left.max(0)..right.min(WIDTH as i32) {
            let fx = (px as f32 + 0.5 - left as f32) / width;
            let fy = (py as f32 + 0.5 - top as f32) / height;
            let u = uv.u0 + (uv.u1 - uv.u0) * fx;
            let v = uv.v0 + (uv.v1 - uv.v0) * fy;
            let (u, v) = if repeat {
                (u.rem_euclid(1.0), v.rem_euclid(1.0))
            } else {
                (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
            };
            let tx = ((u * texture.width as f32) as i32).clamp(0, texture.width as i32 - 1);
            let ty = ((v * texture.height as f32) as i32).clamp(0, texture.height as i32 - 1);
            let si = ((ty * texture.width as i32 + tx) * 4) as usize;
            let Some(sample) = texture.rgba.get(si..si + 4) else {
                continue;
            };
            let src_a = (sample[3] as f32 / 255.0) * quad.alpha;
            if src_a <= 0.0 {
                continue;
            }
            let di = ((py as u32 * WIDTH + px as u32) * 4) as usize;
            for c in 0..3 {
                let src = sample[c] as f32 * quad.tint[c];
                let dst = pixels[di + c] as f32;
                pixels[di + c] = (src * src_a + dst * (1.0 - src_a)).clamp(0.0, 255.0) as u8;
            }
            pixels[di + 3] = 255;
        }
    }
}

/// Rasterise one triangle with barycentric-interpolated UVs and alpha.
#[allow(clippy::too_many_arguments)]
fn blend_triangle(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    uv0: [f32; 2],
    uv1: [f32; 2],
    uv2: [f32; 2],
    a0: f32,
    a1: f32,
    a2: f32,
    tint: [f32; 3],
    texture: &pvz_app::assets::Texture,
    pixels: &mut [u8],
    repeat: bool,
) {
    let edge = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| -> f32 {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let area = edge(p0, p1, p2);
    if area.abs() < 1e-6 {
        return;
    }
    let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as i32;
    let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as i32;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil().min(WIDTH as f32) as i32;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil().min(HEIGHT as f32) as i32;
    for py in min_y..max_y {
        for px in min_x..max_x {
            let c = (px as f32 + 0.5, py as f32 + 0.5);
            let w0 = edge(p1, p2, c) / area;
            let w1 = edge(p2, p0, c) / area;
            let w2 = edge(p0, p1, c) / area;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let u = w0 * uv0[0] + w1 * uv1[0] + w2 * uv2[0];
            let v = w0 * uv0[1] + w1 * uv1[1] + w2 * uv2[1];
            let alpha = w0 * a0 + w1 * a1 + w2 * a2;
            if alpha <= 0.0 {
                continue;
            }
            let (su, sv) = if repeat {
                (u.rem_euclid(1.0), v.rem_euclid(1.0))
            } else {
                (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
            };
            let tx = ((su * texture.width as f32) as i32).clamp(0, texture.width as i32 - 1);
            let ty = ((sv * texture.height as f32) as i32).clamp(0, texture.height as i32 - 1);
            let si = ((ty * texture.width as i32 + tx) * 4) as usize;
            let Some(sample) = texture.rgba.get(si..si + 4) else {
                continue;
            };
            let src_a = (sample[3] as f32 / 255.0) * alpha;
            if src_a <= 0.0 {
                continue;
            }
            let di = ((py as u32 * WIDTH + px as u32) * 4) as usize;
            for ch in 0..3 {
                let src = sample[ch] as f32 * tint[ch];
                let dst = pixels[di + ch] as f32;
                pixels[di + ch] = (src * src_a + dst * (1.0 - src_a)).clamp(0.0, 255.0) as u8;
            }
            pixels[di + 3] = 255;
        }
    }
}

/// Write an RGBA8 buffer as a PNG.
fn write_png(path: &Path, pixels: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let img = image::RgbaImage::from_raw(WIDTH, HEIGHT, pixels.to_vec()).expect("buffer size");
    img.save(path).expect("write png");
}
