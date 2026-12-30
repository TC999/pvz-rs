//! Headless checks for the night-fog veil in the real frame pipeline.
//!
//! build_frame only builds the render list (no window, no GPU), the same way
//! the other pvz-app integration tests do.

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::board::{MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use pvz_core::enums::{CoinMotion, CoinType};
use pvz_render::Canvas;

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn canvas() -> Canvas {
    Canvas::new(800, 600)
}

fn start_fog_level(pak: &Path) -> (AssetStore, AppSession) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.level = 31;
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    (store, session)
}

fn fog_batch_indices(list: &pvz_render::RenderList) -> Vec<usize> {
    list.batches
        .iter()
        .enumerate()
        .filter(|(_, batch)| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == "IMAGE_FOG")
        })
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn a_4_1_session_starts_with_the_cpp_fog_state() {
    let Some(pak) = pak() else {
        return;
    };
    let (_store, session) = start_fog_level(&pak);
    let board = session.board.as_ref().expect("the board is up");
    // ref: Board::InitLevel (Board.cpp:1519-1523) through the real session
    // pre_new_game path (PickBackground -> Background4Fog for 4-1).
    assert_eq!(board.base.level, 31);
    assert_eq!(board.base.background, pvz_core::enums::BackgroundType::Background4Fog);
    assert!(board.stage_has_fog());
    assert_eq!(board.left_fog_column(), 6);
    assert_eq!(board.base.fog_blown_countdown, 200);
    assert_eq!(board.base.fog_offset, 585.0);
}

#[test]
fn a_headless_frame_draws_the_fog_cels_with_the_animated_tint() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_fog_level(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        board.base.main_counter = 0;
        board.base.fog_offset = 0.0;
        board.base.grid_cel_fog = [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.grid_cel_fog[6][0] = 128;
        board.base.grid_cel_look = [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X];
    }

    // the first frame decodes the scene's images, the next one draws them
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());

    let sprite = list
        .sprites
        .iter()
        .find(|sprite| sprite.id == "IMAGE_FOG")
        .expect("IMAGE_FOG is in the sprite table");
    assert_eq!(sprite.cols, 8, "ref: IMAGE_FOG is an 8-cel sheet");

    let indices = fog_batch_indices(&list);
    assert!(!indices.is_empty(), "the fog veil is drawn");
    let quads: Vec<_> = indices
        .iter()
        .flat_map(|index| list.batches[*index].quads.iter())
        .collect();
    assert_eq!(quads.len(), 1, "one non-zero cell paints one quad");
    let quad = quads[0];

    assert!(
        (quad.alpha - 128.0 / 255.0).abs() < 1e-4,
        "alpha is mGridCelFog / 255 (got {})",
        quad.alpha
    );
    // ref: 7345-7346 at main_counter 0: a celLook of 0 and a motion of ~13 give
    // aColorVariant 235, aLightnessVariant 242.
    assert!((quad.tint[0] - 235.0 / 255.0).abs() < 0.02, "red tint {:?}", quad.tint);
    assert!((quad.tint[1] - 235.0 / 255.0).abs() < 0.02, "green tint {:?}", quad.tint);
    assert!((quad.tint[2] - 242.0 / 255.0).abs() < 0.02, "blue tint {:?}", quad.tint);

    let c = canvas();
    let (cel_w, cel_h) = sprite.cel_size();
    let pos_x = 6.0 * 80.0 - 15.0;
    let pos_y = 20.0;
    let bl = c.to_ndc(pos_x, pos_y + cel_h);
    let br = c.to_ndc(pos_x + cel_w, pos_y + cel_h);
    let tr = c.to_ndc(pos_x + cel_w, pos_y);
    let tl = c.to_ndc(pos_x, pos_y);
    for (got, want) in quad
        .quad
        .corners
        .iter()
        .zip([bl, br, tr, tl])
    {
        assert!(
            (got.0 - want[0]).abs() < 1e-4 && (got.1 - want[1]).abs() < 1e-4,
            "quad corner {got:?} != {want:?}"
        );
    }
    // ref: 7337-7338 -- celLook 0 picks cel column 0 of IMAGE_FOG.
    assert!((quad.quad.uv.u0 - 0.0).abs() < 1e-6);
    assert!((quad.quad.uv.u1 - 0.125).abs() < 1e-4);
    assert!((quad.quad.uv.v0 - 0.0).abs() < 1e-6);
    assert!((quad.quad.uv.v1 - 1.0).abs() < 1e-6);
}

#[test]
fn the_rightmost_fog_column_paints_a_second_quad_for_the_board_edge() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_fog_level(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        board.base.main_counter = 0;
        board.base.fog_offset = 0.0;
        board.base.grid_cel_fog = [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.grid_cel_fog[MAX_GRID_SIZE_X - 1][3] = 255;
        board.base.grid_cel_look = [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X];
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());

    let indices = fog_batch_indices(&list);
    let quads: Vec<_> = indices
        .iter()
        .flat_map(|index| list.batches[*index].quads.iter())
        .collect();
    assert_eq!(quads.len(), 2, "ref: 7359-7362 draws the last column twice");
    let left_x = quads[0].quad.corners[0].0;
    let right_x = quads[1].quad.corners[0].0;
    let canvas = canvas();
    let step = canvas.to_ndc(80.0, 0.0)[0] - canvas.to_ndc(0.0, 0.0)[0];
    assert!(
        ((right_x - left_x) - step).abs() < 1e-4,
        "the second quad sits 80 px right ({left_x} -> {right_x}, step {step})"
    );
    assert!((quads[0].alpha - 1.0).abs() < 1e-6);
}

#[test]
fn the_fog_paints_under_the_seed_bank_ui_and_under_the_screen_fade() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_fog_level(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        board.base.main_counter = 0;
        board.base.fog_offset = 0.0;
        board.base.grid_cel_fog = [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.grid_cel_fog[6][0] = 255;
        board.base.grid_cel_look = [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X];
        // ref: Board::DrawFadeOut (7094-7109) -- the end-of-level veil
        board.base.board_fade_out_counter = 100;
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());

    let fog = fog_batch_indices(&list);
    assert!(!fog.is_empty(), "the fog veil is drawn");
    let fog_index = fog[0];
    // On a fog stage the bottom UI is lifted just above the fog (500001) so the
    // seed packets' cost labels / sun counter are never painted over; the coin
    // bank (600000) and the fade (900000) stay above it.
    let seed_bank_index = list
        .batches
        .iter()
        .position(|batch| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == "IMAGE_SEEDBANK")
        })
        .expect("the seed bank is drawn");
    let fade_index = list
        .batches
        .iter()
        .position(|batch| batch.sprite.is_none())
        .expect("the faded screen veil is drawn");
    assert!(
        fog_index < seed_bank_index,
        "the seed bank's text must sit above the fog (fog {fog_index}, bank {seed_bank_index})"
    );
    assert!(
        seed_bank_index < fade_index,
        "the seed bank stays under the screen fade (bank {seed_bank_index}, fade {fade_index})"
    );
}

#[test]
fn the_ready_set_plant_banner_paints_above_the_fog() {
    // ref: CutScene.cpp:1306-1314 -- REANIM_READYSETPLANT is added at
    // RENDER_LAYER_SCREEN_FADE (900000), above RENDER_LAYER_FOG (500000). The
    // banner is text: the fog must not paint over it.
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_fog_level(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        board.base.main_counter = 0;
        board.base.fog_offset = 0.0;
        board.base.grid_cel_fog = [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.grid_cel_fog[6][0] = 255;
        board.base.grid_cel_look = [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X];
    }
    // The same entry the intro pushes when the Ready-Set-Plant time arrives,
    // posed on its "PLANT" frame.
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
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());

    let fog_index = *fog_batch_indices(&list).first().expect("the fog veil is drawn");
    let banner_index = list
        .batches
        .iter()
        .position(|batch| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == "IMAGE_REANIM_STARTPLANT")
        })
        .expect("the Ready-Set-Plant text is drawn");
    assert!(
        banner_index > fog_index,
        "the Ready-Set-Plant banner must be painted above the fog \
         (banner batch {banner_index}, fog batch {fog_index})"
    );
}

#[test]
fn a_day_level_never_draws_the_fog_veil() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.level = 1;
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        // force the cell grid: even a non-zero fog grid must stay invisible on
        // a stage without fog (ref: the StageHasFog gate at Board.cpp:6275).
        board.base.grid_cel_fog = [[1; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    assert!(
        fog_batch_indices(&list).is_empty(),
        "no IMAGE_FOG quad on a non-fog stage"
    );
}

#[test]
fn a_planted_plantern_paints_its_lantern_shine_over_the_fog() {
    // ref: Plant.cpp:418 -- AddAttachedParticle(mX + 40, mY + 40,
    // RENDER_LAYER_FOG + 1, PARTICLE_LANTERN_SHINE). The shine (Renderer item
    // z 500001) must sort after the fog veil (500000), which is the whole
    // point of the glow in a night-fog level.
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_fog_level(&pak);
    {
        let source = pvz_asset::ResourceSource {
            pak: store.pak(),
            dir: None,
        };
        assert!(
            session.load_particle_definitions(&source) > 0,
            "the pak carries the particle definitions"
        );
    }
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        board.base.main_counter = 0;
        board.base.fog_offset = 0.0;
        board.base.grid_cel_fog = [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.grid_cel_fog[6][0] = 255;
        board.base.grid_cel_look = [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X];
        pvz_core::gameplay::add_plant(
            board,
            7,
            2,
            pvz_core::enums::SeedType::SeedPlantern,
            pvz_core::enums::SeedType::SeedNone,
        )
        .expect("the plantern plants");
    }
    session.drain_particle_requests();
    assert!(
        session
            .particles
            .systems()
            .iter()
            .any(|system| system.effect == pvz_particle::ParticleEffect::ParticleLanternShine),
        "the plantern spawned its lantern-shine system"
    );
    for _ in 0..20 {
        session.update_particles();
    }
    assert!(
        session.particles.particle_count() > 0,
        "the lantern-shine emitter has live particles"
    );

    // the first frame resolves the particle image, the next one draws it
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());

    assert!(
        list.sprites
            .iter()
            .any(|sprite| sprite.id == "IMAGE_LANTERNSHINE"),
        "IMAGE_LANTERNSHINE is in the sprite table"
    );
    let shine_indices: Vec<usize> = list
        .batches
        .iter()
        .enumerate()
        .filter(|(_, batch)| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == "IMAGE_LANTERNSHINE")
        })
        .map(|(index, _)| index)
        .collect();
    assert!(!shine_indices.is_empty(), "the lantern shine is drawn");
    let shine_quads: usize = shine_indices
        .iter()
        .map(|index| list.batches[*index].quads.len())
        .sum();
    assert!(shine_quads > 0, "the lantern shine emits quads");

    let fog_index = fog_batch_indices(&list)[0];
    assert!(
        fog_index < shine_indices[0],
        "the lantern shine (z 500001) must paint over the fog (z 500000); fog at {fog_index}, shine at {:?}",
        shine_indices[0]
    );

    // ref: RenderParticle (PvzpParticle.cpp:960-1037) + AddTriangle
    // (EffectSystem.cpp:415-442) -- the particle position is the cel centre and
    // the spin pivots there. The old draw path anchored at the top-left and
    // ignored the rotation, shifting the shine right/down and keeping it from
    // orbiting the lamp.
    let c = canvas();
    let board = session.board.as_ref().expect("the board is up");
    let centre = (
        board.grid_to_pixel_x(7) as f32 + 40.0,
        board.grid_to_pixel_y(7, 2) as f32 + 40.0,
    );
    let want = c.to_ndc(centre.0, centre.1);
    let mut rotated = false;
    for index in &shine_indices {
        for batched in &list.batches[*index].quads {
            let corners = batched.quad.corners;
            let cx = corners.iter().map(|(x, _)| *x).sum::<f32>() / 4.0;
            let cy = corners.iter().map(|(_, y)| *y).sum::<f32>() / 4.0;
            assert!(
                (cx - want[0]).abs() < 1e-3 && (cy - want[1]).abs() < 1e-3,
                "the shine quad is centred on the plantern (got {cx},{cy}; want {want:?})"
            );
            // the top edge of a spun quad is not horizontal
            if (corners[2].1 - corners[3].1).abs() > 1e-4 {
                rotated = true;
            }
        }
    }
    assert!(rotated, "the lantern shine particles spin around the plantern");
}

#[test]
fn a_zombie_eating_the_plantern_takes_its_lantern_shine_away() {
    // ref: Zombie::EatPlant (Zombie.cpp:7109-7114) -- the bite that empties a
    // plant calls Die(), whose RemoveEffects kills the plantern's lantern
    // shine. Marking the slot dead directly left the glow hanging in the fog.
    let Some(pak) = pak() else {
        return;
    };
    let (store, mut session) = start_fog_level(&pak);
    {
        let source = pvz_asset::ResourceSource {
            pak: store.pak(),
            dir: None,
        };
        assert!(
            session.load_particle_definitions(&source) > 0,
            "the pak carries the particle definitions"
        );
    }
    let (plant_index, zombie_id) = {
        let board = session.board.as_mut().expect("the board is up");
        // row 0 is a lawn row; rows 2/3 are the 4-1 pool
        let plant_index = pvz_core::gameplay::add_plant(
            board,
            4,
            0,
            pvz_core::enums::SeedType::SeedPlantern,
            pvz_core::enums::SeedType::SeedNone,
        )
        .expect("the plantern plants");
        let plant_x = {
            let plant = board
                .plants
                .get_at_mut(plant_index as u32)
                .expect("the plantern");
            plant.plant_health = 1; // one bite empties it
            plant.x
        };
        let mut zombie = pvz_core::gameplay::initialize_zombie(
            board,
            pvz_core::enums::ZombieType::ZombieNormal,
            0,
            0,
            false,
        );
        zombie.pos_x = plant_x as f32 - 40.0;
        zombie.pos_y = board.grid_to_pixel_y(4, 0) as f32;
        zombie.zombie_age = 0;
        let zombie_id = board.add_zombie(zombie).expect("the zombie spawns");
        (plant_index, zombie_id)
    };
    session.drain_particle_requests();
    let has_shine = |session: &AppSession| {
        session.particles.systems().iter().any(|system| {
            system.effect == pvz_particle::ParticleEffect::ParticleLanternShine
        })
    };
    assert!(has_shine(&session), "the plantern's lantern shine is live");

    {
        let board = session.board.as_mut().expect("the board is up");
        let mut events = Vec::new();
        let mut eaten = false;
        for age in 0..8 {
            if let Some(slot) = board.zombies.get_at_mut(zombie_id.index()) {
                slot.zombie_age = age;
            }
            pvz_core::gameplay::zombie_eating(board, zombie_id.index() as usize, &mut events);
            if board
                .plants
                .get_at(plant_index as u32)
                .map(|plant| plant.dead)
                .unwrap_or(false)
            {
                eaten = true;
                break;
            }
        }
        assert!(eaten, "the zombie ate the plantern");
    }
    session.drain_particle_requests();
    assert!(
        !has_shine(&session),
        "the lantern shine died with the plantern"
    );
}

#[test]
fn coins_diamonds_and_awards_paint_above_the_fog() {
    // ref: Coin.cpp:127-260 -- suns / money / diamonds ride the coin-bank or
    // dropped order (600001 / 800000), the level-award props ride ABOVE_UI
    // (800000): every coin renders above RENDER_LAYER_FOG (500000), so the fog
    // must never cover them.
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_fog_level(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        board.base.main_counter = 0;
        board.base.fog_offset = 0.0;
        board.base.grid_cel_fog = [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.grid_cel_fog[6][2] = 255;
        board.base.grid_cel_look = [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X];
        board.add_coin_at(620, 300, CoinType::CoinGold, CoinMotion::CoinMotionCoin);
        board.add_coin_at(660, 340, CoinType::CoinDiamond, CoinMotion::CoinMotionCoin);
        board.add_coin_at(700, 380, CoinType::CoinTaco, CoinMotion::CoinMotionCoin);
        board.add_coin_at(700, 430, CoinType::CoinTrophy, CoinMotion::CoinMotionCoin);
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());

    let fog_index = *fog_batch_indices(&list).first().expect("the fog veil is drawn");
    let index_of = |id: &str| -> usize {
        list.batches
            .iter()
            .position(|batch| {
                list.batch_sprite(batch)
                    .is_some_and(|sprite| sprite.id == id)
            })
            .unwrap_or_else(|| panic!("{id} is not drawn"))
    };
    for id in [
        "IMAGE_REANIM_COIN_GOLD_DOLLAR",
        "IMAGE_REANIM_DIAMOND",
        "IMAGE_TACO",
        "IMAGE_TROPHY_HI_RES",
    ] {
        let coin_index = index_of(id);
        assert!(
            coin_index > fog_index,
            "{id} must paint above the fog (coin batch {coin_index}, fog batch {fog_index})"
        );
    }
}

#[test]
fn the_falling_and_usable_seed_packets_paint_above_the_fog() {
    // ref: Board::coin_render_order (Board.cpp / Coin.cpp:127-260) -- the usable
    // seed packet sits at RENDER_LAYER_FOG + 2 (500002) and the final seed
    // packet at RENDER_LAYER_ABOVE_UI (800000): both above the fog.
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_fog_level(&pak);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.offset_x = 0;
        board.base.main_counter = 0;
        board.base.fog_offset = 0.0;
        board.base.grid_cel_fog = [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X];
        board.base.grid_cel_fog[6][2] = 255;
        board.base.grid_cel_look = [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X];
        board.add_coin_at(
            620,
            260,
            CoinType::CoinUsableSeedPacket,
            CoinMotion::CoinMotionCoin,
        );
        board.add_coin_at(
            700,
            360,
            CoinType::CoinFinalSeedPacket,
            CoinMotion::CoinMotionCoin,
        );
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());

    let fog_index = *fog_batch_indices(&list).first().expect("the fog veil is drawn");
    let seed_packet_indices: Vec<usize> = list
        .batches
        .iter()
        .enumerate()
        .filter(|(_, batch)| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == "IMAGE_SEEDS")
        })
        .map(|(index, _)| index)
        .collect();
    assert!(
        !seed_packet_indices.is_empty(),
        "the two seed packets draw their cards"
    );
    for index in seed_packet_indices {
        assert!(
            index > fog_index,
            "a seed packet card must paint above the fog (batch {index}, fog batch {fog_index})"
        );
    }
}
