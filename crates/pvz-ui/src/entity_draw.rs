//! The board's entity render list: what draws, and in what order.
//!
//! Clean-room rewrite of `Board::DrawGameObjects` (Board.cpp:6074-6520). The
//! C++ collects one `RenderItem` per drawable object (plus the UI pseudo-items),
//! sorts the whole list by `mZPos` and then dispatches on the object type. This
//! module is the collection + sort half; the app layer turns the finished list
//! into reanimation draw commands and quads.
//!
//! Why the port keeps the C++ shape: the z-order is *global*. A plant, a zombie,
//! a projectile and the coin bank all compare against each other, so a per-array
//! draw loop cannot reproduce it. Sorting one flat list is the only way the
//! results match.
//!
//! Two deliberate differences from the C++:
//!
//! * `RenderItemSortFunc` breaks z ties on the object *pointer*
//!   (Board.cpp:5926-5934). Addresses are not reproducible, so the port uses the
//!   (kind, array index) pair, which is stable and deterministic — the replay
//!   tests depend on that.
//! * the particle holder and the cursor preview are not modelled yet; their
//!   item kinds exist so the table stays complete. `Reanimation` is emitted
//!   today for the board's charred corpse animations (`Board::charred_reanims`).

use pvz_core::board::{Board, MAX_GRID_SIZE_Y};
use pvz_core::enums::{GameMode, RenderLayer};

/// ref: enum RenderObjectType (ConstEnums.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderItemKind {
    Coin,
    Projectile,
    Zombie,
    ZombieShadow,
    ZombieBungeeTarget,
    Plant,
    PlantOverlay,
    PlantMagnetItems,
    CursorPreview,
    Particle,
    Reanimation,
    Ice,
    TopUi,
    Fog,
    Storm,
    BottomUi,
    Backdrop,
    DoorMask,
    CoinBank,
    ProjectileShadow,
    Mower,
    ScreenFade,
    BossPart,
    GridItem,
    GridItemOverlay,
    /// A one-shot board-level splash reanimation (the squash drowning, the
    /// tangle kelp's final splash). The index is into board.splash_reanims.
    SplashReanim,
    /// A one-shot board-level effect reanimation the zombie logic added
    /// (the digger's rising dirt, the attached surprise mark). The index is
    /// into board.effect_reanims.
    EffectReanim,
}

/// One entry of the sorted draw list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderItem {
    /// ref: `mZPos` — `Board::MakeRenderOrder` output
    pub z: i32,
    /// the deterministic replacement for the C++ pointer tiebreak
    pub kind: RenderItemKind,
    /// the slot index inside the entity array the kind names, or the row for
    /// `Ice`; `0` for the UI pseudo-items
    pub index: u32,
    /// ref: `mBossPart` — which piece of the boss this item draws
    pub boss_part: i32,
}

impl RenderItem {
    fn new(z: i32, kind: RenderItemKind, index: u32) -> Self {
        Self {
            z,
            kind,
            index,
            boss_part: 0,
        }
    }

    /// The sort key. // ref: RenderItemSortFunc (Board.cpp:5926-5934)
    fn key(&self) -> (i32, RenderItemKind, u32, i32) {
        (self.z, self.kind, self.index, self.boss_part)
    }
}

/// What the draw list needs to know about the scene beyond the entity arrays.
#[derive(Debug, Clone, Copy, Default)]
pub struct RenderFacts {
    /// ref: `mApp->mGameScene == SCENE_PLAYING || SCENE_ZOMBIES_WON`
    pub playing: bool,
    /// ref: `mCutScene->IsAfterSeedChooser() || IsInShovelTutorial()`
    pub after_seed_chooser: bool,
    /// ref: `mHelpIndex == ADVICE_CLICK_TO_CONTINUE`
    pub click_to_continue: bool,
    /// ref: `mTimeStopCounter > 0`
    pub time_stopped: bool,
    /// ref: `StageHasFog()`
    pub has_fog: bool,
    /// ref: `mApp->IsStormyNightLevel() || GAMEMODE_CHALLENGE_RAINING_SEEDS`
    pub has_storm: bool,
    /// ref: `mApp->mGameScene == SCENE_ZOMBIES_WON`
    pub zombies_won: bool,
    /// ref: `StageHasRoof()` — moves the door mask
    pub has_roof: bool,
}

/// Collect every drawable of the board, sorted back to front.
/// // ref: Board::DrawGameObjects (6074-6285)
pub fn collect_render_items(board: &Board, facts: &RenderFacts) -> Vec<RenderItem> {
    let mut items: Vec<RenderItem> = Vec::new();

    // plants, in array order // ref: 6079-6107
    for (id, plant) in board.plants.iter() {
        if plant.dead {
            continue;
        }
        let index = id.index();
        items.push(RenderItem::new(
            board.plant_render_order(plant),
            RenderItemKind::Plant,
            index,
        ));
        // ref: 6088-6095 — the zen-garden overlay rides the particle layer
        // (only the plants linked to a potted-plant record)
        if board.game_mode == GameMode::GamemodeChallengeZenGarden
            && plant.potted_plant_index != -1
        {
            items.push(RenderItem::new(
                Board::make_render_order(RenderLayer::RenderLayerParticle, 0, 0),
                RenderItemKind::PlantOverlay,
                index,
            ));
        }
        // ref: 6097-6104 — magnet-shroom draws the items it holds on top
        if matches!(
            plant.seed_type,
            pvz_core::enums::SeedType::SeedMagnetshroom | pvz_core::enums::SeedType::SeedGoldMagnet
        ) {
            items.push(RenderItem::new(
                Board::make_render_order(RenderLayer::RenderLayerTop, 0, -1),
                RenderItemKind::PlantMagnetItems,
                index,
            ));
        }
    }

    // coins // ref: 6108-6115
    for (id, coin) in board.coins.iter() {
        if coin.dead {
            continue;
        }
        items.push(RenderItem::new(
            coin.render_order,
            RenderItemKind::Coin,
            id.index(),
        ));
    }

    // zombies // ref: 6116-6148
    for (id, zombie) in board.zombies.iter() {
        if zombie.dead {
            continue;
        }
        let index = id.index();
        items.push(RenderItem::new(
            zombie.render_order,
            RenderItemKind::Zombie,
            index,
        ));
        // ref: 6129-6136 — the ground shadow sits on the ground layer
        if zombie_has_shadow(zombie) {
            items.push(RenderItem::new(
                Board::make_render_order(RenderLayer::RenderLayerGround, zombie.row, 3),
                RenderItemKind::ZombieShadow,
                index,
            ));
        }
        // ref: 6138-6145 — the bungee's landing target marker
        if zombie.zombie_type == pvz_core::enums::ZombieType::ZombieBungee {
            items.push(RenderItem::new(
                Board::make_render_order(RenderLayer::RenderLayerProjectile, zombie.row, 1),
                RenderItemKind::ZombieBungeeTarget,
                index,
            ));
        }
    }

    // projectiles + their shadows // ref: 6149-6162
    // (the charred corpse animations join the list above the entities)
    // ref: 6191-6204 -- every live, non-attachment `Reanimation` in the effect
    // system ranks at its own `mRenderOrder` together with the entities.
    for (index, reanim) in board.charred_reanims.iter().enumerate() {
        items.push(RenderItem::new(
            reanim.corpse.render_order,
            RenderItemKind::Reanimation,
            index as u32,
        ));
    }
    // ref: 6191-6204 -- board-level splash reanimations rank at their own
    // render order with the entities too (the squash's pool landing, the
    // tangle kelp's big splash).
    for (index, reanim) in board.splash_reanims.iter().enumerate() {
        items.push(RenderItem::new(
            reanim.render_order,
            RenderItemKind::SplashReanim,
            index as u32,
        ));
    }
    // ref: Board::DrawGameObjects (6191-6204) -- the same ranking for the
    // generic AddReanimation one-shots (the digger's rising dirt, the attached
    // surprise mark).
    for (index, reanim) in board.effect_reanims.iter().enumerate() {
        items.push(RenderItem::new(
            reanim.render_order,
            RenderItemKind::EffectReanim,
            index as u32,
        ));
    }

    for (id, projectile) in board.projectiles.iter() {
        if projectile.dead {
            continue;
        }
        let index = id.index();
        items.push(RenderItem::new(
            projectile.render_order,
            RenderItemKind::Projectile,
            index,
        ));
        items.push(RenderItem::new(
            Board::make_render_order(RenderLayer::RenderLayerGround, projectile.row, 3),
            RenderItemKind::ProjectileShadow,
            index,
        ));
    }

    // mowers // ref: 6163-6174
    for (id, mower) in board.lawn_mowers.iter() {
        if mower.dead {
            continue;
        }
        items.push(RenderItem::new(
            mower.render_order,
            RenderItemKind::Mower,
            id.index(),
        ));
    }

    // grid items // ref: 6205-6225
    for (id, item) in board.grid_items.iter() {
        if item.dead {
            continue;
        }
        let index = id.index();
        items.push(RenderItem::new(
            item.render_order,
            RenderItemKind::GridItem,
            index,
        ));
        // ref: 6216-6223 — the zen-garden stinky's overlay
        if board.game_mode == GameMode::GamemodeChallengeZenGarden
            && item.grid_item_type == pvz_core::enums::GridItemType::GriditemStinky
        {
            items.push(RenderItem::new(
                Board::make_render_order(
                    RenderLayer::RenderLayerParticle,
                    0,
                    item.pos_y as i32 - 30,
                ),
                RenderItemKind::GridItemOverlay,
                index,
            ));
        }
    }

    // ice per row // ref: 6226-6236
    for row in 0..MAX_GRID_SIZE_Y as u32 {
        if board.base.ice_timer[row as usize] != 0 {
            items.push(RenderItem::new(
                ice_z_pos(board, row as i32),
                RenderItemKind::Ice,
                row,
            ));
        }
    }

    // the UI pseudo-items // ref: 6237-6261
    let ui_z = if facts.time_stopped {
        Board::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0)
    } else if facts.playing || facts.after_seed_chooser || facts.click_to_continue {
        Board::make_render_order(RenderLayer::RenderLayerUiBottom, 0, 1)
    } else {
        Board::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0)
    };
    items.push(RenderItem::new(
        Board::make_render_order(RenderLayer::RenderLayerUiBottom, 0, 0),
        RenderItemKind::Backdrop,
        0,
    ));
    items.push(RenderItem::new(ui_z, RenderItemKind::BottomUi, 0));
    items.push(RenderItem::new(
        Board::make_render_order(RenderLayer::RenderLayerCoinBank, 0, 0),
        RenderItemKind::CoinBank,
        0,
    ));
    items.push(RenderItem::new(
        Board::make_render_order(RenderLayer::RenderLayerUiTop, 0, 0),
        RenderItemKind::TopUi,
        0,
    ));
    items.push(RenderItem::new(
        Board::make_render_order(RenderLayer::RenderLayerScreenFade, 0, 0),
        RenderItemKind::ScreenFade,
        0,
    ));

    // the zombies-won door mask // ref: 6262-6274
    if facts.zombies_won {
        let z = if facts.has_roof {
            Board::make_render_order(RenderLayer::RenderLayerGraveStone, 0, 4)
        } else {
            Board::make_render_order(RenderLayer::RenderLayerGraveStone, 3, 2)
        };
        items.push(RenderItem::new(z, RenderItemKind::DoorMask, 0));
    }
    // ref: 6275-6282
    if facts.has_fog {
        items.push(RenderItem::new(
            Board::make_render_order(RenderLayer::RenderLayerFog, 0, 0),
            RenderItemKind::Fog,
            0,
        ));
    }
    if facts.has_storm {
        items.push(RenderItem::new(
            Board::make_render_order(RenderLayer::RenderLayerFog, 0, 3),
            RenderItemKind::Storm,
            0,
        ));
    }

    items.sort_by_key(|item| item.key());
    items
}

/// ref: `Zombie::HasShadow` — diggers, bungees and the balloon (when flying)
/// have no ground shadow.
fn zombie_has_shadow(zombie: &pvz_core::zombie::Zombie) -> bool {
    use pvz_core::enums::ZombieHeight;
    use pvz_core::enums::ZombiePhase::*;
    use pvz_core::enums::ZombieType::*;
    // ref: Zombie.cpp:9299-9331 -- rising out of a grave (or any of these
    // partial-body phases) casts no shadow until the body is on the lawn.
    if matches!(
        zombie.zombie_phase,
        PhaseZombieDying
            | PhaseDiggerRising
            | PhaseDiggerTunnelingPauseWithoutAxe
            | PhaseDiggerRiseWithoutAxe
            | PhaseDiggerTunneling
            | PhaseRisingFromGrave
            | PhaseDancerRising
            | PhaseBobsledBoarding
            | PhasePolevaulterInVault
            | PhaseDolphinIntoPool
            | PhaseSnorkelIntoPool
    ) {
        return false;
    }
    if matches!(
        zombie.zombie_height,
        ZombieHeight::HeightDraggedUnder
            | ZombieHeight::HeightInToChimney
            | ZombieHeight::HeightGettingBungeeDropped
    ) {
        return false;
    }
    // ref: Zombie.cpp:9330-9331 -- a body in the pool casts no ground shadow
    if zombie.in_pool {
        return false;
    }
    !matches!(
        zombie.zombie_type,
        ZombieDigger | ZombieBungee | ZombieBoss | ZombieCatapult
    ) && !(zombie.zombie_type == ZombieBalloon && zombie.altitude > 0.0)
}

/// ref: `Board::GetIceZPos` (Board.cpp) — the ice sheet for a row.
fn ice_z_pos(_board: &Board, row: i32) -> i32 {
    // ref: Board.cpp:5816-5819 -- MakeRenderOrder(RENDER_LAYER_GROUND, row, 2)
    Board::make_render_order(RenderLayer::RenderLayerGround, row, 2)
}
// =====================================================================
// Where an entity actually draws
// =====================================================================

/// ref: `PlantDrawHeightOffset` (Plant.cpp:3537-3670) — the per-seed vertical
/// nudge that puts a lily pad under the water line and a flower pot's occupant
/// on the rim. The floating bob and the spikeweed row special-case are kept;
/// the flower-pot occupant offset is folded in through `in_flower_pot`.
pub fn plant_draw_height_offset(
    board: &Board,
    seed: pvz_core::enums::SeedType,
    col: i32,
    row: i32,
    in_flower_pot: bool,
    main_counter: i32,
) -> f32 {
    use pvz_core::enums::SeedType::*;
    use std::f32::consts::PI;

    let mut offset = 0.0f32;

    // ref: 3543-3571 — aquatic plants on a pool square bob on a sine
    let floating = if crate::entity_draw::is_flying_seed(seed) {
        false
    } else {
        board.is_pool_square(col, row)
    };
    if floating {
        let pos = row as f32 * PI + col as f32 * 0.25 * PI;
        let time = (main_counter % 200) as f32 * (2.0 * PI / 200.0);
        offset += (pos + time).sin() * 2.0;
    }

    // ref: 3575-3580 — a plant riding a flower pot sits on its rim
    if in_flower_pot && seed != SeedFlowerpot {
        offset += plant_flower_pot_height_offset(seed, 1.0);
    }

    // ref: 3582-3667 — the per-seed table
    offset + plant_height_table_offset(Some(board), seed, col, row, in_flower_pot)
}

/// The per-seed height table of `PlantDrawHeightOffset` (3582-3667). The
/// board is optional for the icon callers that draw a potted plant without
/// an open board; the spikeweed placement then falls through to its final
/// +15, exactly as the C++ does with `theBoard == nullptr` and col/row -1.
fn plant_height_table_offset(
    board: Option<&Board>,
    seed: pvz_core::enums::SeedType,
    col: i32,
    row: i32,
    in_flower_pot: bool,
) -> f32 {
    use pvz_core::enums::SeedType::*;
    if seed == SeedFlowerpot {
        26.0
    } else if seed == SeedLilypad {
        25.0
    } else if seed == SeedStarfruit {
        10.0
    } else if seed == SeedTanglekelp {
        24.0
    } else if seed == SeedSeashroom {
        28.0
    } else if seed == SeedInstantCoffee {
        -20.0
    } else if seed == SeedCactus {
        0.0
    } else if seed == SeedPumpkinshell {
        15.0
    } else if seed == SeedPuffshroom {
        5.0
    } else if seed == SeedScaredyshroom {
        -14.0
    } else if seed == SeedGravebuster {
        -40.0
    } else if seed == SeedSpikeweed || seed == SeedSpikerock {
        // ref: 3630-3667 -- the spiky plants sit on the lawn's front edge
        let mut offset = if seed == SeedSpikerock { 6.0 } else { 0.0 };
        let has_6_rows = board.is_some_and(|b| b.stage.has_6_rows());
        let bottom_row = if has_6_rows { 5 } else { 4 };
        if in_flower_pot
            && board.is_some_and(|b| b.game_mode != GameMode::GamemodeChallengeZenGarden)
        {
            offset += 5.0;
        } else if board.is_some_and(|b| b.stage.has_roof()) {
            offset += 15.0;
        } else if board.is_some_and(|b| b.is_pool_square(col, row)) {
            // no adjustment
        } else if row == bottom_row && col >= 7 && has_6_rows {
            offset += 1.0;
        } else if row == bottom_row && col < 7 {
            offset += 12.0;
        } else {
            offset += 15.0;
        }
        offset
    } else {
        0.0
    }
}

/// ref: `ZenGarden::PlantPottedDrawHeightOffset` (ZenGarden.cpp:1190-1267) --
/// the per-seed nudge and scale fix for a potted plant inside the zen
/// garden. `scale` is the current draw scale (after the age curve).
pub fn plant_potted_draw_height_offset(seed: pvz_core::enums::SeedType, scale: f32) -> f32 {
    use pvz_core::enums::SeedType::*;
    let mut height = 0.0f32;
    let mut scale_fix = 0.0f32;
    match seed {
        SeedGravebuster => {
            height += 50.0;
            scale_fix += 15.0;
        }
        SeedPuffshroom => {
            height += 10.0;
            scale_fix += 24.0;
        }
        SeedSunshroom => {
            height += 10.0;
            scale_fix += 17.0;
        }
        SeedScaredyshroom => {
            height += 5.0;
            scale_fix += 5.0;
        }
        SeedTanglekelp => {
            height -= 18.0;
            scale_fix += 20.0;
        }
        SeedSeashroom => {
            height -= 20.0;
            scale_fix += 15.0;
        }
        SeedLilypad => {
            height -= 10.0;
            scale_fix += 30.0;
        }
        SeedHypnoshroom | SeedMarigold | SeedPeashooter | SeedRepeater | SeedLeftpeater
        | SeedSnowpea | SeedThreepeater | SeedSunflower => {
            scale_fix += 10.0;
        }
        SeedStarfruit => {
            height += 10.0;
            scale_fix += 24.0;
        }
        SeedCabbagepult | SeedMelonpult => {
            scale_fix += 10.0;
            height += 3.0;
        }
        SeedPotatomine => {
            scale_fix += 5.0;
        }
        SeedTorchwood => {
            scale_fix += 3.0;
        }
        SeedSpikeweed => {
            scale_fix += 10.0;
            height -= 13.0;
        }
        SeedBlover => {
            scale_fix += 10.0;
        }
        SeedPumpkinshell => {
            scale_fix += 20.0;
        }
        SeedPlantern => {
            scale_fix -= 1.0;
        }
        _ => {}
    }
    height + (scale_fix * scale - scale_fix)
}

/// ref: `ZenGarden::ZenPlantOffsetX` (ZenGarden.cpp:1269-1277) -- a
/// left-facing potato mine sits 6 px further left in the garden.
pub fn zen_plant_offset_x(facing_left: bool, seed: pvz_core::enums::SeedType) -> f32 {
    if facing_left && seed == pvz_core::enums::SeedType::SeedPotatomine {
        -6.0
    } else {
        0.0
    }
}

/// ref: `ZenGarden::DrawPottedPlant` (ZenGarden.cpp:129-146) -- the draw
/// variation of a potted-plant icon: a non-marigold sprout has no flower, and
/// the aquarium's tangle kelp / sea-shroom use their aquarium frames.
pub fn potted_icon_variation(
    spec: &pvz_core::save::player::PottedPlant,
    plant_seed: pvz_core::enums::SeedType,
) -> pvz_core::enums::DrawVariation {
    use pvz_core::enums::DrawVariation;
    use pvz_core::enums::GardenType;
    use pvz_core::enums::PottedPlantAge;
    use pvz_core::enums::SeedType;
    if spec.plant_age == PottedPlantAge::PlantageSprout {
        if spec.seed_type != SeedType::SeedMarigold {
            DrawVariation::VariationSproutNoFlower
        } else {
            DrawVariation::VariationNormal
        }
    } else if (plant_seed == SeedType::SeedTanglekelp
        || plant_seed == SeedType::SeedSeashroom)
        && spec.which_zen_garden == GardenType::GardenAquarium
    {
        DrawVariation::VariationAquarium
    } else {
        spec.draw_variation
    }
}

/// ref: `ZenGarden::DrawPottedPlant` (ZenGarden.cpp:148-189) -- the draw
/// transform of the plant half of the potted-plant icon. The pot itself is
/// drawn at the base scale at `plant_draw_height_offset(FLOWERPOT) = 26`.
/// Returns `(scale_x, scale_y, offset_x, offset_y)`.
pub fn potted_icon_plant_transform(
    board: Option<&Board>,
    spec: &pvz_core::save::player::PottedPlant,
    plant_seed: pvz_core::enums::SeedType,
    base_scale: f32,
    draw_pot: bool,
) -> (f32, f32, f32, f32) {
    use pvz_core::enums::PottedPlantAge;
    use pvz_core::save::player::FacingDirection;
    // ref: DrawPottedPlant 149 -- PlantDrawHeightOffset with no plant and
    // col/row -1: only the per-seed table applies
    let plant_height = plant_height_table_offset(board, plant_seed, -1, -1, false);
    let mut offset_x = 0.0f32;
    let mut offset_y = plant_height;
    let mut scale_x = base_scale;
    let mut scale_y = base_scale;
    // ref: 164-168 -- facing left mirrors around +80*scale
    if spec.facing == FacingDirection::FacingLeft {
        offset_x += 80.0 * base_scale;
        scale_x = -base_scale;
    }
    // ref: 170-183 -- the age shrinks the plant and nudges it into the pot
    match spec.plant_age {
        PottedPlantAge::PlantageSmall => {
            offset_x += 20.0 * scale_x;
            offset_y += 40.0 * scale_y;
            scale_x *= 0.5;
            scale_y *= 0.5;
        }
        PottedPlantAge::PlantageMedium => {
            offset_x += 10.0 * scale_x;
            offset_y += 20.0 * scale_y;
            scale_x *= 0.75;
            scale_y *= 0.75;
        }
        _ => {}
    }
    // ref: 185-189 -- the pot rim nudge and the potted draw height
    if draw_pot {
        offset_y += plant_flower_pot_height_offset(plant_seed, base_scale);
    }
    offset_y += plant_potted_draw_height_offset(plant_seed, scale_y);
    (scale_x, scale_y, offset_x, offset_y)
}

/// ref: `PlantFlowerPotHeightOffset` (Plant.cpp:3485-3535) — the extra nudge a
/// plant gets when it sits in a flower pot. The scale fix matters whenever the
/// pot is drawn below its natural size (the store icon's 0.7 scale).
pub fn plant_flower_pot_height_offset(seed: pvz_core::enums::SeedType, pot_scale: f32) -> f32 {
    use pvz_core::enums::SeedType::*;
    let mut offset = -5.0 * pot_scale;
    let mut scale_fix = 0.0f32;
    match seed {
        SeedChomper | SeedPlantern => offset -= 5.0,
        SeedScaredyshroom => {
            offset += 5.0;
            scale_fix -= 8.0;
        }
        SeedSunshroom | SeedPuffshroom => scale_fix -= 4.0,
        SeedHypnoshroom | SeedMagnetshroom | SeedPeashooter | SeedRepeater | SeedLeftpeater
        | SeedSnowpea | SeedThreepeater | SeedSunflower | SeedMarigold | SeedCabbagepult
        | SeedMelonpult | SeedTanglekelp | SeedBlover | SeedSpikeweed => scale_fix -= 8.0,
        SeedSeashroom | SeedPotatomine => scale_fix -= 4.0,
        SeedLilypad => scale_fix -= 16.0,
        SeedInstantCoffee => scale_fix -= 20.0,
        _ => {}
    }
    offset + (pot_scale * scale_fix - scale_fix)
}

/// ref: `Plant::IsFlying` — the flyers ignore the pool bob.
fn is_flying_seed(seed: pvz_core::enums::SeedType) -> bool {
    pvz_core::plant_table::is_flying(seed)
}

/// How one coin draws this frame.
///
/// // ref: `Coin::Draw` (Coin.cpp:799-1004). A sun / silver / gold coin / diamond
/// is a reanimation; every *level award* (the seed packet, the trophy, the
/// shovel, the note, ...) is a static image cel centred on the coin's board
/// position, and the final seed packet is the ordinary `DrawSeedPacket` card.
/// The port used to treat every coin as a reanimation, so the reward packet --
/// the thing the player has to click to finish the level -- never drew at all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CoinVisual {
    /// a reanimation (sun / silver / gold / diamond)
    Reanim,
    /// a static image cel centred on the coin position
    Sprite {
        image: &'static str,
        cel: i32,
        /// the C++ multiplies `mScale` by this (0.5 / 0.6 on the big props)
        scale: f32,
        /// offset added to the coin position before centring
        dx: f32,
        dy: f32,
    },
    /// the seed-packet card (`DrawSeedPacket`)
    SeedPacket,
}

/// Which art a coin draws with. // ref: Coin::Draw (799-1004)
/// The reanimation's centre offset from the coin's logical position, per type.
/// // ref: Coin::CoinInitialize (Coin.cpp:76-125) -- the C++ positions a coin's
/// reanimation at `mPosX + aPosX, mPosY + aPosY` (the sun 30 px in, the
/// diamond 18 px left / 11 px up after its own position shift). The port used
/// to draw every reanimation at the logical corner, so a sun's art hung 30 px
/// up-left of its 60x60 click box and clicks on the visible sun missed.
pub fn coin_reanim_offset(coin_type: pvz_core::enums::CoinType) -> (f32, f32) {
    use pvz_core::enums::CoinType as C;
    match coin_type {
        C::CoinSun | C::CoinSmallsun | C::CoinLargesun => (30.0, 30.0),
        C::CoinDiamond => (-18.0, -11.0),
        _ => (0.0, 0.0),
    }
}
pub fn coin_visual(coin: &pvz_core::coin::Coin) -> CoinVisual {
    use pvz_core::enums::CoinType as C;
    let sprite = |image, scale, dx, dy| CoinVisual::Sprite {
        image,
        cel: 0,
        scale,
        dx,
        dy,
    };
    match coin.coin_type {
        // ref: 874-877 -- the suns are reanimations
        C::CoinSun | C::CoinSmallsun | C::CoinLargesun => CoinVisual::Reanim,
        // ref: 862-873 -- the silver / gold dollar bills are plain cels
        C::CoinSilver => sprite("IMAGE_REANIM_COIN_SILVER_DOLLAR", 1.0, 8.0, 10.0),
        C::CoinGold => sprite("IMAGE_REANIM_COIN_GOLD_DOLLAR", 1.0, 8.0, 10.0),
        // ref: 839-842 -- the diamond is a reanimation
        C::CoinDiamond => CoinVisual::Reanim,
        // ref: 878-885 / 974-995 -- the packet card
        C::CoinFinalSeedPacket | C::CoinUsableSeedPacket => CoinVisual::SeedPacket,
        // ref: 923-929 -- the trophy
        C::CoinTrophy => sprite("IMAGE_TROPHY_HI_RES", 0.5, 0.0, 0.0),
        // ref: 930-942 -- the sunflower trophies (cel 0 silver, cel 1 gold)
        C::CoinAwardSilverSunflower => CoinVisual::Sprite {
            image: "IMAGE_SUNFLOWER_TROPHY",
            cel: 0,
            scale: 0.6,
            dx: -5.0,
            dy: 0.0,
        },
        C::CoinAwardGoldSunflower => CoinVisual::Sprite {
            image: "IMAGE_SUNFLOWER_TROPHY",
            cel: 1,
            scale: 0.6,
            dx: -5.0,
            dy: 0.0,
        },
        // ref: 943-949
        C::CoinShovel => sprite("IMAGE_SHOVEL_HI_RES", 0.5, -20.0, -20.0),
        C::CoinCarkeys => sprite("IMAGE_CARKEYS", 1.0, 0.0, 0.0),
        C::CoinAlmanac => sprite("IMAGE_ALMANAC", 1.0, 0.0, 0.0),
        C::CoinTaco => sprite("IMAGE_TACO", 1.0, 0.0, 0.0),
        C::CoinVase => sprite("IMAGE_SCARY_POT", 1.0, 0.0, 0.0),
        C::CoinWateringCan => sprite("IMAGE_WATERINGCAN", 1.0, 0.0, 0.0),
        C::CoinNote => sprite("IMAGE_ZOMBIE_NOTE_SMALL", 1.0, 0.0, 0.0),
        // ref: 912-918 -- the money bag is a hi-res prop drawn at half scale
        C::CoinAwardMoneyBag | C::CoinAwardBagDiamond => {
            sprite("IMAGE_MONEYBAG_HI_RES", 0.5, 0.0, 0.0)
        }
        // ref: 919-922
        C::CoinChocolate | C::CoinAwardChocolate => sprite("IMAGE_CHOCOLATE", 1.0, 0.0, 0.0),
        // ref: 886-911 -- presents sit 20 px up
        C::CoinPresentPlant | C::CoinAwardPresent => sprite("IMAGE_PRESENT", 1.0, 0.0, -20.0),
        C::CoinPresentMinigames | C::CoinPresentPuzzleMode | C::CoinPresentSurvivalMode => {
            sprite("IMAGE_PRESENT", 1.0, 0.0, -20.0)
        }
        C::CoinNone => CoinVisual::Reanim,
    }
}

/// The body track one head layer is attached to.
///
/// // ref: `Plant::PlantInitialize` (Plant.cpp:233-283) -- the C++ calls
/// `aHeadReanim->AttachToAnotherReanimation(aBodyReanim, track)`, so every head
/// rides a transform of the body: swing the stem and the head swings with it.
/// `None` is the pea family's rule -- `anim_stem` when the body has that track,
/// `anim_idle` otherwise -- which can only be resolved against the live body
/// reanimation, so the caller does that half.
pub fn plant_head_attach_track(layer: &str) -> Option<&'static str> {
    match layer {
        // ref: 247-255 -- the split pea's two heads both ride the idle track
        "anim_splitpea_idle" => Some("anim_idle"),
        // ref: 268-283 -- the threepeater names one track per head
        "anim_head_idle1" => Some("anim_head1"),
        "anim_head_idle2" => Some("anim_head2"),
        "anim_head_idle3" => Some("anim_head3"),
        _ => None,
    }
}

/// The extra animation layers a plant's body needs on top of itself.
///
/// // ref: `Plant::PlantInitialize` (Plant.cpp:219-287) -- the pea family spawns
/// a second reanimation playing `anim_head_idle` and attaches it to the body's
/// `anim_stem` (or `anim_idle`); the split pea adds `anim_splitpea_idle`, the
/// threepeater three heads. The port draws each layer as its own pass over a
/// clone of the body reanimation, re-based on the body track named by
/// [`plant_head_attach_track`].
pub fn plant_head_layers(seed: pvz_core::enums::SeedType) -> &'static [&'static str] {
    use pvz_core::enums::SeedType::*;
    match seed {
        SeedPeashooter | SeedSnowpea | SeedRepeater | SeedLeftpeater | SeedGatlingpea => {
            &["anim_head_idle"]
        }
        SeedSplitpea => &["anim_head_idle", "anim_splitpea_idle"],
        SeedThreepeater => &["anim_head_idle1", "anim_head_idle3", "anim_head_idle2"],
        _ => &[],
    }
}

/// How one render item turns into pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityPlacement {
    /// the reanimation pak path, when the entity draws as a reanimation
    pub reanim: Option<&'static str>,
    /// the board-space position the entity draws at (before the board offset)
    pub x: f32,
    pub y: f32,
    /// ref: `mRenderOrder + 1` — the C++ offsets the body reanimation one past
    /// the object so attachments land in front of it
    pub reanim_z_offset: i32,
    /// ref: `Reanimation::OverrideScale` (Reanimator.cpp:1124-1128) -- the scale
    /// the C++ writes into the overlay matrix m00/m11. Almost every entity is
    /// 1.0; [`plant_reanim_scale`] supplies the per-seed shrink.
    pub scale_x: f32,
    pub scale_y: f32,
    /// Extra animation layers drawn on top of the body at the same position.
    ///
    /// // ref: `Plant::PlantInitialize` (Plant.cpp:219-287) -- a peashooter's
    /// head is a *second* reanimation playing `anim_head_idle`, attached to the
    /// body's `anim_stem`; the split pea and threepeater add more. The port has
    /// no attachment graph, so the layer name rides here and the renderer
    /// plays it on a clone of the body at the same transform.
    pub extra_layers: &'static [&'static str],
}

/// One gravestone's draw geometry, in board pixels.
///
/// // ref: `GridItem::DrawGraveStone` (GridItem.cpp:157-199) -- a gravestone is
/// two static image cels: the stone (`IMAGE_TOMBSTONES`) clipped to the
/// visible height, then the dirt mound (`IMAGE_TOMBSTONE_MOUNDS`) in front.
/// `cel_width`/`cel_height` are the image's cel size (`IMAGE_TOMBSTONES`),
/// which the logic layer cannot know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraveStoneDraw {
    /// ref: `x` of the DrawGraveStone anchor (before the board offset)
    pub x: i32,
    /// ref: `y` of the DrawGraveStone anchor: the stone's bottom edge
    pub y: i32,
    pub grave_col: i32,
    pub grave_row: i32,
    pub cel_width: i32,
    pub cel_height: i32,
    pub visible_height: i32,
    pub extra_top_clip: i32,
    pub extra_bottom_clip: i32,
    pub visible_height_dirt: i32,
}

impl GraveStoneDraw {
    /// Source rect of the stone in the `IMAGE_TOMBSTONES` sheet.
    /// // ref: 193 -- Rect(aCelWidth * aGraveCol, aCelHeight * aGraveRow + top,
    /// // aCelWidth, aVisibleHeight - bottom - top)
    pub fn stone_src(&self) -> [i32; 4] {
        [
            self.cel_width * self.grave_col,
            self.cel_height * self.grave_row + self.extra_top_clip,
            self.cel_width,
            self.visible_height - self.extra_bottom_clip - self.extra_top_clip,
        ]
    }

    /// Source rect of the mound in the `IMAGE_TOMBSTONE_MOUNDS` sheet.
    /// // ref: 194
    pub fn mound_src(&self) -> [i32; 4] {
        [
            self.cel_width * self.grave_col,
            self.cel_height * self.grave_row,
            self.cel_width,
            self.visible_height_dirt,
        ]
    }

    /// Top-left of the stone. // ref: 197 -- y - aVisibleHeight + aExtraTopClip
    pub fn stone_xy(&self) -> (i32, i32) {
        (self.x, self.y - self.visible_height + self.extra_top_clip)
    }

    /// Top-left of the mound. // ref: 198 -- y - aVisibleHeightDirt
    pub fn mound_xy(&self) -> (i32, i32) {
        (self.x, self.y - self.visible_height_dirt)
    }
}

/// ref: `GridItem::DrawGraveStone` (GridItem.cpp:157-199) -- the grave's
/// draw geometry, or `None` while it is still buried (`counter <= 0`).
pub fn grave_stone_draw(
    board: &Board,
    item: &pvz_core::grid_item::GridItem,
    cel_width: i32,
    cel_height: i32,
) -> Option<GraveStoneDraw> {
    use pvz_core::enums::{GridItemState, PvzpCurves};
    use pvz_core::plant::PlantState;
    // ref: 159-160 -- nothing shows until the counter climbs past zero
    if item.grid_item_counter <= 0 {
        return None;
    }
    let grid_x = item.grid_x;
    let grid_y = item.grid_y;
    if !(0..pvz_core::board::MAX_GRID_SIZE_X as i32).contains(&grid_x)
        || !(0..pvz_core::board::MAX_GRID_SIZE_Y as i32).contains(&grid_y)
    {
        return None;
    }
    // ref: 162 -- the rise height
    let height_position = pvz_core::curve::animate_curve(
        0,
        100,
        item.grid_item_counter,
        1000,
        0,
        PvzpCurves::CurveEaseInOut,
    );
    // ref: 163-181 -- the tile's look picks the cel; the top row always uses
    // row 1, a special stone row 0, everything else 2 + look % 2
    let look = board.base.grid_cel_look[grid_x as usize][grid_y as usize];
    let grave_col = look % 5;
    let grave_row = if grid_y == 0 {
        1
    } else if item.grid_item_state == GridItemState::GriditemStateGravestoneSpecial {
        0
    } else {
        2 + look % 2
    };
    // ref: 183-185 -- the visible clips
    let visible_height = pvz_core::curve::animate_curve(
        0,
        1000,
        height_position,
        cel_height,
        0,
        PvzpCurves::CurveEaseInOut,
    );
    let extra_bottom_clip =
        pvz_core::curve::animate_curve(0, 50, height_position, 0, 14, PvzpCurves::CurveEaseInOut);
    let visible_height_dirt = pvz_core::curve::animate_curve(
        500,
        1000,
        height_position,
        cel_height,
        0,
        PvzpCurves::CurveEaseInOut,
    );
    // ref: 186-191 -- a grave buster chewing on the square clips the stone's
    // top as its countdown runs out
    let mut extra_top_clip = 0;
    if let Some(index) = board.plants_on_lawn(grid_x, grid_y).normal_plant {
        if let Some(plant) = board.plants.get_at(index as u32) {
            if plant.state == PlantState::GravebusterEating {
                extra_top_clip = pvz_core::curve::animate_curve_f32(
                    400,
                    0,
                    plant.state_countdown,
                    10.0,
                    40.0,
                    PvzpCurves::CurveLinear,
                ) as i32;
            }
        }
    }
    // ref: 195-196 -- the anchor: the stone's bottom edge, 4 px left of the
    // grid cell and 9 px below the cell's baseline + cel height
    let offset_x = board.base.grid_cel_offset[grid_x as usize][grid_y as usize][0];
    let offset_y = board.base.grid_cel_offset[grid_x as usize][grid_y as usize][1];
    let x = board.grid_to_pixel_x(grid_x) + offset_x - 4;
    let y = board.grid_to_pixel_y(grid_x, grid_y) + cel_height + offset_y - 9;
    Some(GraveStoneDraw {
        x,
        y,
        grave_col,
        grave_row,
        cel_width,
        cel_height,
        visible_height,
        extra_top_clip,
        extra_bottom_clip,
        visible_height_dirt,
    })
}

/// ref: `Plant::UpdateReanim` (Plant.cpp:2747-2785) -- the per-seed scale and
/// nudge the C++ writes into the overlay matrix of the body reanimation.
///
/// The potato mine is the one that matters here: the C++ draws it at 0.8 with
/// a +12/+12 shift, so drawing it at 1.0 made the planted mine a quarter
/// larger than the original game. The other special cases (the left peater
/// mirror, big-time mode, the zen garden pot animation) belong to their own
/// callers.
///
/// Returns `(scale_x, scale_y, offset_x, offset_y)`.
pub fn plant_reanim_scale(seed: pvz_core::enums::SeedType) -> (f32, f32, f32, f32) {
    match seed {
        // ref: 2772-2778
        pvz_core::enums::SeedType::SeedPotatomine => (0.8, 0.8, 12.0, 12.0),
        _ => (1.0, 1.0, 0.0, 0.0),
    }
}

/// Resolve one render item into a draw placement.
///
/// Returns `None` for the items the port does not draw as a reanimation
/// (particles, cursor preview, UI pseudo-items). The two ground shadows are
/// static images, not reanimations, so they go through
/// [`zombie_shadow_placement`] / [`projectile_shadow_placement`] instead.
/// // ref: the `switch (aRenderItem.mRenderObjectType)` at Board.cpp:6290-6520
pub fn placement_for(
    board: &Board,
    item: &RenderItem,
    main_counter: i32,
) -> Option<EntityPlacement> {
    use pvz_core::reanim_defs as rd;
    match item.kind {
        RenderItemKind::Plant => {
            let plant = board.plants.get_at(item.index)?;
            let reanim = rd::plant_reanim(plant.seed_type);
            // ref: PlantDrawHeightOffset 3540 + 3573-3580 -- the flower pot on
            // the square lifts the plant sitting in it. The port passed `false`
            // here, so every potted roof plant sat 5 px low and the potted
            // chomper / plantern / scaredy-shroom lost their extra nudge.
            let in_flower_pot = {
                use pvz_core::plant::PlantBoard;
                PlantBoard::flower_pot_at(board, plant.plant_col, plant.row)
            };
            let mut offset = plant_draw_height_offset(
                board,
                plant.seed_type,
                plant.plant_col,
                plant.row,
                in_flower_pot,
                main_counter,
            );
            // ref: Plant.cpp:2779-2782 -- a chewing grave buster slowly sinks
            // 30 px into its gravestone as the 400-tick countdown runs out.
            // This is the visible eating motion: without it the plant stays
            // frozen at the landing pose for the whole 4 seconds.
            if plant.state == pvz_core::plant::PlantState::GravebusterEating {
                offset += pvz_core::curve::animate_curve_f32(
                    400,
                    0,
                    plant.state_countdown,
                    0.0,
                    30.0,
                    pvz_core::enums::PvzpCurves::CurveLinear,
                );
            }
            let (mut scale_x, mut scale_y, shift_x, shift_y) = plant_reanim_scale(plant.seed_type);
            let mut offset_x = plant.x as f32 + shift_x;
            let mut offset_y = plant.y as f32 + offset + shift_y;
            // ref: Plant::UpdateReanim (Plant.cpp:2798-2849) -- a potted plant
            // (mPottedPlantIndex != -1) mirrors on the record's facing, grows
            // through its age curve over mStateCountdown, then gets the zen
            // offset and PlantPottedDrawHeightOffset.
            if plant.potted_plant_index >= 0 {
                if let Some(potted) = board.zen.plants.get(plant.potted_plant_index as usize) {
                    use pvz_core::enums::PottedPlantAge;
                    let facing_left = potted.facing
                        == pvz_core::save::player::FacingDirection::FacingLeft;
                    if facing_left {
                        offset_x += 80.0 * scale_x;
                        scale_x *= -1.0;
                    }
                    let (x_start, x_end, y_start, y_end, s_start, s_end) = match potted.plant_age {
                        PottedPlantAge::PlantageSmall => (20.0, 20.0, 40.0, 40.0, 0.5, 0.5),
                        PottedPlantAge::PlantageMedium => (20.0, 10.0, 40.0, 20.0, 0.5, 0.75),
                        _ => (10.0, 0.0, 20.0, 0.0, 0.75, 1.0),
                    };
                    let curve = pvz_core::enums::PvzpCurves::CurveLinear;
                    let animated_x = pvz_core::curve::animate_curve_f32(
                        100,
                        0,
                        plant.state_countdown,
                        x_start,
                        x_end,
                        curve,
                    );
                    let animated_y = pvz_core::curve::animate_curve_f32(
                        100,
                        0,
                        plant.state_countdown,
                        y_start,
                        y_end,
                        curve,
                    );
                    let animated_scale = pvz_core::curve::animate_curve_f32(
                        100,
                        0,
                        plant.state_countdown,
                        s_start,
                        s_end,
                        curve,
                    );
                    offset_x += animated_x * scale_x;
                    offset_y += animated_y * scale_y;
                    scale_x *= animated_scale;
                    scale_y *= animated_scale;
                    // ref: 2847 -- ZenPlantOffsetX
                    offset_x += zen_plant_offset_x(facing_left, plant.seed_type);
                    // ref: 2848 -- PlantPottedDrawHeightOffset(mSeedType, aScaleY)
                    offset_y += plant_potted_draw_height_offset(plant.seed_type, scale_y);
                }
            }
            // ref: Plant::Draw (Plant.cpp:3941-3962) -- a squished plant draws
            // flattened to a quarter height near the ground (the C++ paints
            // the seed sprite at 60 + offsetY with scale(1, 0.25)).
            let (scale_y, squish_shift_y) = if plant.squished {
                (scale_y * 0.25, 50.0)
            } else {
                (scale_y, 0.0)
            };
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x: offset_x,
                y: offset_y + squish_shift_y,
                reanim_z_offset: 1,
                scale_x,
                scale_y,
                // ref: Plant.cpp:219-287 -- the pea family's head is a second
                // animation layer, and the split pea / threepeater add more
                extra_layers: plant_head_layers(plant.seed_type),
            })
        }
        RenderItemKind::Zombie => {
            let zombie = board.zombies.get_at(item.index)?;
            let reanim = rd::zombie_reanim(zombie.zombie_type);
            let draw = zombie_draw_pos(zombie);
            // ref: Zombie::UpdateReanim (5303-5362) -- the body reanim is
            // drawn at mScaleZombie (0.8 for the dancer and its backup
            // dancers), mirrored when it faces the other way, and shifted so
            // the scaled art stays on the same spot:
            //   SetPosition(anOffsetX + 30 - 30*s, anOffsetY + 120 - 120*s)
            // plus the 90*s shift for a flipped body.
            //
            // The port keeps the plain IsWalkingBackwards mirror for the
            // dancer too. The C++ 5331-5347 override (flip while moonwalking
            // in) assumes the reanimation's native facing, while the port's
            // dancer art already faces the walking direction; applying the
            // override flipped the sprite the wrong way.
            let scale = zombie_reanim_scale(zombie);
            let opposite = is_walking_backwards(zombie);
            let mut y = zombie.pos_y + zombie_body_y_offset(zombie) + 120.0 * (1.0 - scale);
            if zombie.zombie_type == pvz_core::enums::ZombieType::ZombieFootball && scale < 1.0 {
                // ref: 5321-5324 -- the football's body sits 20 px lower at
                // the reduced scale
                y += 20.0 - 20.0 * scale;
            }
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                // ref: UpdateReanim 5305-5358 -- anOffsetX starts at
                // mImageOffsetX + 15 and SetPosition adds 30 - 30*scale;
                // the C++ graphics frame translates by the integer mX, so the
                // absolute position is mX + mImageOffsetX + 15 + the scale /
                // mirror shifts. Leaving out the +15 (and GetDrawPos' type
                // x-nudges) drew every zombie 15 px left of the original.
                x: (zombie.pos_x as i32) as f32
                    + draw.image_offset_x
                    + 15.0
                    + 30.0 * (1.0 - scale)
                    + if opposite { 90.0 * scale } else { 0.0 },
                // ref: Zombie::UpdateReanim (5303-5358) -- the body reanimation
                // is *not* placed on the logical position: it rides the row
                // anchor, the per-type image nudge and the body lift. Drawing
                // it on pos_y put every zombie on the row below its own.
                y,
                reanim_z_offset: 0,
                scale_x: if opposite { -scale } else { scale },
                scale_y: scale,
                extra_layers: &[],
            })
        }
        RenderItemKind::Coin => {
            let coin = board.coins.get_at(item.index)?;
            let reanim = rd::coin_reanim(coin.coin_type);
            let (dx, dy) = coin_reanim_offset(coin.coin_type);
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                // ref: Coin::CoinInitialize -- the C++ positions a coin's
                // reanimation at `mPosX + aPosX` (the sun sits 30 px in from the
                // logical corner, the diamond 18/11 out). Without this the sun
                // visual hung 30 px up-left of its 60x60 click box, so clicks on
                // the visible sun often missed.
                x: coin.pos_x + dx,
                y: coin.pos_y + dy,
                reanim_z_offset: 0,
                scale_x: 1.0,
                scale_y: 1.0,
                extra_layers: &[],
            })
        }
        RenderItemKind::Mower => {
            let mower = board.lawn_mowers.get_at(item.index)?;
            let reanim = rd::mower_reanim(mower.mower_type);
            // ref: LawnMower::LawnMowerInitialize (LawnMower.cpp:63-79) -- the
            // body reanimation is created at (0, 18) and scaled 0.85 (0.8 for
            // the pool cleaner). LawnMower::Draw (321-352) translates it by
            // (mPosX + 6, mPosY - mAltitude) plus a per-type nudge: the pool
            // cleaner sits 7 px up / 10 px left when triggered and 33 px up
            // otherwise; the roof cleaner 4/10 triggered and 40 up otherwise.
            let mut x = mower.pos_x + 6.0;
            let mut y = mower.pos_y - mower.altitude + 18.0;
            let mut scale = 0.85f32;
            if mower.mower_type == pvz_core::enums::LawnMowerType::LawnmowerPool {
                scale = 0.8;
                if mower.mower_state == pvz_core::enums::LawnMowerState::MowerTriggered {
                    x -= 10.0;
                    y -= 7.0;
                } else {
                    y -= 33.0;
                }
            } else if mower.mower_type == pvz_core::enums::LawnMowerType::LawnmowerRoof {
                if mower.mower_state == pvz_core::enums::LawnMowerState::MowerTriggered {
                    x -= 10.0;
                    y -= 4.0;
                } else {
                    y -= 40.0;
                }
            }
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x,
                y,
                reanim_z_offset: 0,
                scale_x: scale,
                scale_y: scale,
                extra_layers: &[],
            })
        }
        RenderItemKind::Projectile => {
            let projectile = board.projectiles.get_at(item.index)?;
            let reanim = rd::projectile_reanim(projectile.projectile_type);
            // ref: ConvertToFireball (Projectile.cpp:1206-1218) -- the attached
            // REANIM_FIRE_PEA sits 25 px up-left of the projectile; a backwards
            // motion mirrors it and moves it 80 px right.
            let mut x = projectile.pos_x;
            // ref: Projectile::Draw (Projectile.cpp:1057-1058) -- the sprite
            // sits at mPosY + mPosZ, not mPosY. A lobbed projectile's height
            // is entirely in mPosZ (mVelY is 0), so drawing on mPosY alone
            // flattened every pult shot into a straight row-parallel line.
            let mut y = projectile.pos_y + projectile.pos_z;
            let mut scale_x = 1.0;
            if projectile.projectile_type
                == pvz_core::enums::ProjectileType::ProjectileFireball
            {
                let backwards = projectile.motion_type
                    == pvz_core::enums::ProjectileMotion::MotionBackwards;
                x += if backwards { 55.0 } else { -25.0 };
                y -= 25.0;
                if backwards {
                    scale_x = -1.0;
                }
            }
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x,
                y,
                reanim_z_offset: 0,
                scale_x,
                scale_y: 1.0,
                extra_layers: &[],
            })
        }
        RenderItemKind::GridItem => {
            let grid_item = board.grid_items.get_at(item.index)?;
            let reanim = rd::grid_item_reanim(grid_item.grid_item_type);
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x: grid_item.pos_x,
                y: grid_item.pos_y,
                reanim_z_offset: 0,
                scale_x: 1.0,
                scale_y: 1.0,
                extra_layers: &[],
            })
        }
        _ => None,
    }
}
// =====================================================================
// The ground shadows (Zombie::DrawShadow / Projectile::DrawShadow / LawnMower::Draw)
// =====================================================================

/// ref: Plant::DrawShadow (Plant.cpp:3809-3935) -- the plant's ground shadow.
/// The C++ paints it from `Plant::Draw` (4004) with the plant's height
/// offset as the anchor; a squished plant draws the seed sprite and casts
/// none. Returns `None` for the plants the C++ list excludes.
pub fn plant_shadow_placement(
    board: &Board,
    plant: &pvz_core::plant::Plant,
) -> Option<ShadowPlacement> {
    use pvz_core::enums::{GameMode, GardenType, PlantPriority, SeedType::*};
    use pvz_core::plant::PlantState;
    // ref: 3811-3815 -- these never cast a shadow
    if matches!(
        plant.seed_type,
        SeedLilypad
            | SeedStarfruit
            | SeedTanglekelp
            | SeedSeashroom
            | SeedCobcannon
            | SeedSpikeweed
            | SeedSpikerock
            | SeedGravebuster
            | SeedCattail
    ) {
        return None;
    }
    // ref: 3817-3818 -- the main zen garden has no plant shadows
    if board.game_mode == GameMode::GamemodeChallengeZenGarden
        && board.zen.garden_type == GardenType::GardenMain
    {
        return None;
    }
    // ref: Plant::Draw 3949-3963 -- the squished branch paints the seed sprite
    // and never reaches DrawShadow
    if plant.squished {
        return None;
    }
    let mut shadow_type = 0;
    let mut offset_x = -3.0f32;
    let mut offset_y = 51.0f32;
    let mut scale = 1.0f32;
    if board.stage.is_night {
        shadow_type = 1;
    }
    match plant.seed_type {
        SeedSquash => {
            offset_y += board.grid_to_pixel_y(plant.plant_col, plant.row) as f32 - plant.y as f32;
            offset_y += 5.0;
        }
        SeedPuffshroom => {
            scale = 0.5;
            offset_y = 42.0;
        }
        SeedSunshroom => {
            offset_y = 42.0;
            if plant.state == PlantState::SunshroomSmall {
                scale = 0.5;
            } else if plant.state == PlantState::SunshroomGrowing {
                // ref: 3851-3852 -- mAnimTime of anim_grow; the logic layer
                // keeps no reanim time, so the end pose (1.0) is used
                scale = 1.0;
            }
        }
        SeedUmbrella => {
            scale = 0.5;
            offset_x = -7.0;
            offset_y = 52.0;
        }
        SeedFumeshroom | SeedGloomshroom => {
            scale = 1.3;
            offset_y = 47.0;
        }
        SeedCabbagepult | SeedMelonpult | SeedWintermelon => offset_y = 47.0,
        SeedKernelpult => {
            offset_x = 0.0;
            offset_y = 47.0;
        }
        SeedScaredyshroom => {
            offset_x = -9.0;
            offset_y = 55.0;
        }
        SeedChomper => {
            offset_x = -21.0;
            offset_y = 57.0;
        }
        SeedFlowerpot => {
            offset_x = -4.0;
            offset_y = 46.0;
        }
        SeedTallnut => {
            offset_y = 54.0;
            scale = 1.3;
        }
        SeedPumpkinshell => {
            offset_y = 46.0;
            scale = 1.4;
        }
        SeedCactus => {
            offset_x = -8.0;
            offset_y = 50.0;
        }
        SeedPlantern => offset_y = 57.0,
        SeedInstantCoffee => offset_y = 71.0,
        SeedGiantWallnut => {
            offset_x = -33.0;
            offset_y = 56.0;
            scale = 1.7;
        }
        _ => {}
    }
    // ref: 3920-3925 -- a flying plant floats 10 px higher and casts none when
    // a normal plant or a pumpkin already stands on the square
    if pvz_core::plant_table::is_flying(plant.seed_type) {
        offset_y += 10.0;
        if board
            .get_top_plant_at(plant.plant_col, plant.row, PlantPriority::TopplantOnlyNormalPosition)
            .is_some()
            || board
                .get_top_plant_at(plant.plant_col, plant.row, PlantPriority::TopplantOnlyPumpkin)
                .is_some()
        {
            return None;
        }
    }
    // ref: Plant::Draw 3940 -- the shadow anchors on the plant's height offset
    let in_flower_pot = {
        use pvz_core::plant::PlantBoard;
        PlantBoard::flower_pot_at(board, plant.plant_col, plant.row)
    };
    let height = plant_draw_height_offset(
        board,
        plant.seed_type,
        plant.plant_col,
        plant.row,
        in_flower_pot,
        board.base.main_counter as i32,
    );
    Some(ShadowPlacement {
        image: if shadow_type == 0 {
            IMAGE_PLANTSHADOW
        } else {
            IMAGE_PLANTSHADOW2
        },
        x: plant.x as f32 + offset_x,
        y: plant.y as f32 + height + offset_y,
        cel: 0,
        scale_x: scale,
        scale_y: scale,
        center: true,
        alpha: 1.0,
    })
}

/// ref: LawnMower::Draw (LawnMower.cpp:275-319) -- the mower's ground shadow,
/// drawn before the body. None while the pool cleaner is sinking / rising /
/// in the pool or when the mower is squished (those branches skip the shadow).
pub fn mower_shadow_placement(
    board: &Board,
    mower: &pvz_core::lawn_mower::LawnMower,
) -> Option<ShadowPlacement> {
    use pvz_core::enums::{LawnMowerState, LawnMowerType, MowerHeight};
    if !mower.visible {
        return None;
    }
    if mower.mower_height == MowerHeight::MowerHeightUpToLand
        || mower.mower_height == MowerHeight::MowerHeightDownToPool
        || mower.mower_height == MowerHeight::MowerHeightInPool
        || mower.mower_state == LawnMowerState::MowerSquished
    {
        return None;
    }
    let image = if board.stage.is_night {
        IMAGE_PLANTSHADOW2
    } else {
        IMAGE_PLANTSHADOW
    };
    // ref: 293-294 -- aShadowX = mPosX - 7, aShadowY = mPosY - mAltitude + 47
    let mut x = mower.pos_x - 7.0;
    let mut y = mower.pos_y - mower.altitude + 47.0;
    let scale_x = 1.0f32;
    let mut scale_y = 1.0f32;
    match mower.mower_type {
        LawnMowerType::LawnmowerPool => {
            // ref: 295-299
            x -= 17.0;
            y -= 8.0;
        }
        LawnMowerType::LawnmowerRoof => {
            // ref: 300-309
            x -= 9.0;
            y -= 36.0;
            scale_y = 1.2;
            if mower.mower_state == LawnMowerState::MowerTriggered {
                y += 36.0;
            }
        }
        _ => {}
    }
    Some(ShadowPlacement {
        image,
        x,
        y,
        cel: 0,
        scale_x,
        scale_y,
        center: true,
        alpha: 1.0,
    })
}

/// ref: LawnMower::Draw (LawnMower.cpp:336-339) -- the pool cleaner is clipped
/// while it descends into or rises out of the pool, hiding the part below the
/// water line. The C++ clip rect lives in the translated graphics frame:
/// `SetClipRect(-50, -50, 150, 132 + mAltitude)`. `None` leaves the draw
/// unclipped.
pub fn mower_clip_rect(
    mower: &pvz_core::lawn_mower::LawnMower,
    board_offset_x: i32,
) -> Option<pvz_core::rect::Rect> {
    use pvz_core::enums::{LawnMowerType, MowerHeight};
    if mower.mower_type != LawnMowerType::LawnmowerPool {
        return None;
    }
    if mower.mower_height != MowerHeight::MowerHeightUpToLand
        && mower.mower_height != MowerHeight::MowerHeightDownToPool
    {
        return None;
    }
    // same transform as the pool branch of placement_for: the C++ graphics
    // frame shifts by (mPosX + 6 + dx, mPosY - altitude + 18 + dy)
    let mut tx = mower.pos_x + 6.0;
    let mut ty = mower.pos_y - mower.altitude + 18.0;
    if mower.mower_state == pvz_core::enums::LawnMowerState::MowerTriggered {
        tx -= 10.0;
        ty -= 7.0;
    } else {
        ty -= 33.0;
    }
    let x = (tx - 50.0) as i32 + board_offset_x;
    let y = (ty - 50.0) as i32;
    let w = 150;
    let h = (132.0 + mower.altitude) as i32;
    // keep the rect inside the board canvas, like the zombie clip does
    let x1 = x.max(0);
    let y1 = y.max(0);
    let x2 = (x + w).min(pvz_core::constants::BOARD_WIDTH);
    let y2 = (y + h).min(pvz_core::constants::BOARD_HEIGHT);
    if x2 < x1 || y2 < y1 {
        return Some(pvz_core::rect::Rect::new(0, 0, 0, 0));
    }
    Some(pvz_core::rect::Rect::new(x1, y1, x2 - x1, y2 - y1))
}

pub const IMAGE_PLANTSHADOW: &str = "IMAGE_PLANTSHADOW";
pub const IMAGE_PLANTSHADOW2: &str = "IMAGE_PLANTSHADOW2";
pub const IMAGE_WHITEWATER_SHADOW: &str = "IMAGE_WHITEWATER_SHADOW";
pub const IMAGE_PEA_SHADOWS: &str = "IMAGE_PEA_SHADOWS";

/// ref: the shadow half of Zombie::GetDrawPos (Zombie.cpp:5895-6155).
///
/// The C++ ZombieDrawPosition also carries the head/arm offsets (used by the
/// hat/dancer drawing, not modelled yet); only the image offset and the body
/// offset matter here.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ZombieDrawPos {
    /// ref: mImageOffsetX -- mPosX - mX plus the per-type nudge
    pub image_offset_x: f32,
    /// ref: mImageOffsetY -- mPosY - mY plus the per-type nudge
    pub image_offset_y: f32,
    /// ref: mBodyY -- -mAltitude (see the special rising/pool cases)
    pub body_y: f32,
    /// ref: mClipHeight -- the rising-from-grave body is clipped to the
    /// ground line; CLIP_HEIGHT_OFF means no clip.
    pub clip_height: f32,
}

/// ref: CLIP_HEIGHT_LIMIT (Zombie.cpp:71)
pub const CLIP_HEIGHT_LIMIT: f32 = -100.0;
/// ref: CLIP_HEIGHT_OFF (Zombie.cpp:72)
pub const CLIP_HEIGHT_OFF: f32 = -200.0;
/// `anim_jumpinpool` of the dolphin: 45 frames at 16 fps = 281.25 ticks.
/// // ref: reanim/Zombie_dolphinrider.reanim (Zombie.cpp:1823)
const DOLPHIN_INTO_POOL_ANIM_TICKS: f32 = 281.25;
/// `anim_jumpinpool` of the snorkel: 19 frames at 16 fps = 118.75 ticks.
/// // ref: reanim/Zombie_snorkle.reanim (Zombie.cpp:1942)
const SNORKEL_INTO_POOL_ANIM_TICKS: f32 = 118.75;

/// ref: Zombie::GetDrawPos (Zombie.cpp:5895-6155).
///
/// mX/mY are static_cast<int>(mPosX/mPosY) (Zombie.cpp:4389), so the image
/// offset is the sub-pixel remainder plus the per-type nudge. The port has no
/// separate integer position field, so it reproduces the same value from pos_x
/// and pos_y directly.
pub fn zombie_draw_pos(zombie: &pvz_core::zombie::Zombie) -> ZombieDrawPos {
    use pvz_core::enums::ZombieType::*;
    // mPosX - mX == the fractional part (mX is (int)mPosX)
    let mut offset_x = zombie.pos_x - (zombie.pos_x as i32) as f32;
    let mut offset_y = zombie.pos_y - (zombie.pos_y as i32) as f32;

    // ref: 5962-6000 -- the per-type image nudge
    offset_y += zombie_image_y_nudge(zombie.zombie_type);
    match zombie.zombie_type {
        ZombieCatapult => offset_x -= 25.0,
        ZombiePolevaulter => offset_x -= 6.0,
        ZombieZamboni => offset_x += 68.0,
        _ => {}
    }

    // ref: 5999-6019 -- PHASE_RISING_FROM_GRAVE has its own body lift and
    // clip height; the body is clipped to the ground line until it has risen
    // out of the grave.
    let high = pvz_core::constants::HIGH_GROUND_HEIGHT as f32;
    if zombie.zombie_phase == pvz_core::enums::ZombiePhase::PhaseRisingFromGrave {
        let mut body_y = -zombie.altitude;
        let clip_height = if zombie.in_pool {
            body_y
        } else {
            body_y + zombie.phase_counter.min(40) as f32
        };
        if zombie.on_high_ground {
            body_y -= high;
        }
        return ZombieDrawPos {
            image_offset_x: offset_x,
            image_offset_y: offset_y,
            body_y,
            clip_height,
        };
    }

    // ref: 6010-6157 -- mBodyY, the altitude the body is lifted by
    let mut body_y = -zombie.altitude;
    let mut clip_height = CLIP_HEIGHT_OFF;
    if zombie.zombie_type == ZombieDolphinRider {
        // ref: 6021-6087 -- the rider's water clipping follows its phase
        use pvz_core::enums::ZombieHeight;
        use pvz_core::enums::ZombiePhase::*;
        match zombie.zombie_phase {
            PhaseDolphinIntoPool => {
                // ref: 6026-6038 -- jumping onto the dolphin
                let elapsed =
                    (pvz_core::gameplay::DOLPHIN_INTO_POOL_TICKS - zombie.phase_counter).max(0);
                let anim_time = elapsed as f32 / DOLPHIN_INTO_POOL_ANIM_TICKS;
                if (0.56..=0.65).contains(&anim_time) {
                    clip_height = 0.0;
                } else if anim_time >= 0.75 {
                    clip_height = -zombie.altitude - 10.0;
                }
            }
            PhaseDolphinRiding => {
                // ref: 6039-6051 -- mounted; compensate the 70 px pos shift
                offset_x += 70.0;
                clip_height = if zombie.zombie_height == ZombieHeight::HeightDraggedUnder {
                    -zombie.altitude - 15.0
                } else {
                    -zombie.altitude - 10.0
                };
            }
            PhaseDolphinInJump => {
                // ref: 6052-6065 -- mid-jump clip follows the jump animation
                offset_x += 70.0 + zombie.altitude;
                let elapsed =
                    (pvz_core::gameplay::DOLPHIN_JUMP_TICKS - zombie.phase_counter).max(0);
                let anim_time = elapsed as f32 / pvz_core::gameplay::DOLPHIN_JUMP_TICKS as f32;
                if anim_time <= 0.06 {
                    clip_height = -zombie.altitude - 10.0;
                } else if (0.5..=0.76).contains(&anim_time) {
                    clip_height = -13.0;
                }
            }
            PhaseDolphinWalkingInPool | PhaseZombieDying => {
                // ref: 6066-6078 -- the landing offset + death/kelp clip
                offset_y += 50.0;
                if zombie.zombie_phase == PhaseZombieDying {
                    clip_height = -zombie.altitude + 44.0;
                } else if zombie.zombie_height == ZombieHeight::HeightDraggedUnder {
                    clip_height = -zombie.altitude + 36.0;
                }
            }
            PhaseDolphinWalking | PhaseDolphinWalkingWithoutDolphin
                if zombie.zombie_height == ZombieHeight::HeightOutOfPool =>
            {
                // ref: 6079-6086 -- climbing out of the pool
                clip_height = -zombie.altitude;
            }
            _ => {}
        }
    } else if zombie.zombie_type == ZombieSnorkel {
        // ref: 6088-6106 -- the snorkel's dive / swim clip
        if zombie.zombie_phase == pvz_core::enums::ZombiePhase::PhaseSnorkelIntoPool {
            let elapsed =
                (pvz_core::gameplay::SNORKEL_INTO_POOL_TICKS - zombie.phase_counter).max(0);
            if elapsed as f32 / SNORKEL_INTO_POOL_ANIM_TICKS >= 0.8 {
                clip_height = -10.0;
            }
        } else if zombie.in_pool {
            clip_height = -zombie.altitude - 5.0 + 20.0 - 20.0 * zombie.scale_zombie;
        }
    } else if zombie.in_pool {
        // ref: 6107-6117 -- any other body in the water (ducky-tube walkers)
        clip_height = -zombie.altitude - 7.0 + 10.0 - 10.0 * zombie.scale_zombie;
        if zombie.is_eating {
            clip_height += 7.0;
        }
    } else if zombie.zombie_phase == pvz_core::enums::ZombiePhase::PhaseDancerRising {
        // ref: 6118-6127
        clip_height = body_y;
        if zombie.on_high_ground {
            body_y -= high;
        }
    } else if matches!(
        zombie.zombie_phase,
        pvz_core::enums::ZombiePhase::PhaseDiggerRising
            | pvz_core::enums::ZombiePhase::PhaseDiggerRiseWithoutAxe
    ) {
        // ref: 6128-6140 -- the digger only clips while it is still low
        if zombie.phase_counter > 20 {
            clip_height = -zombie.altitude;
        }
    } else if zombie.zombie_type == ZombieBungee {
        // ref: 6141-6152
        offset_x -= 18.0;
        if zombie.on_high_ground {
            body_y -= high;
        }
    }

    ZombieDrawPos {
        image_offset_x: offset_x,
        image_offset_y: offset_y,
        body_y,
        clip_height,
    }
}

/// ref: Zombie::DrawReanim (Zombie.cpp:5651-5666) -- the clip rectangle a
/// rising-from-grave zombie body draws under. `None` when the zombie has no
/// clip (all ordinary poses); `Some(Rect::new(0,0,0,0))` means fully clipped
/// while the body is still below the ground line.
pub fn zombie_clip_rect(
    zombie: &pvz_core::zombie::Zombie,
    board_offset_x: i32,
) -> Option<pvz_core::rect::Rect> {
    let draw = zombie_draw_pos(zombie);
    if draw.clip_height <= CLIP_HEIGHT_LIMIT {
        return None;
    }
    // mX/mY are the game object's integer board anchor; the C++ passes the
    // float image offset expression to SetClipRect(int, int, int, int), so
    // each conversion truncates toward zero independently.
    let m_x = zombie.pos_x as i32;
    let m_y = zombie.pos_y as i32 + zombie_row_y_offset(zombie) as i32;
    let clip_x = m_x + (draw.image_offset_x - 200.0) as i32 + board_offset_x;
    let clip_y = m_y + (draw.image_offset_y + draw.body_y - 78.0) as i32;
    let clip_w = 520;
    let clip_h = (120.0 - draw.clip_height + 71.0) as i32;
    let x1 = clip_x.max(0);
    let y1 = clip_y.max(0);
    let x2 = (clip_x + clip_w).min(pvz_core::constants::BOARD_WIDTH);
    let y2 = (clip_y + clip_h).min(pvz_core::constants::BOARD_HEIGHT);
    if x2 < x1 || y2 < y1 {
        return Some(pvz_core::rect::Rect::new(0, 0, 0, 0));
    }
    Some(pvz_core::rect::Rect::new(x1, y1, x2 - x1, y2 - y1))
}

/// The vertical part of the per-type image nudge. // ref: GetDrawPos 5962-5997
fn zombie_image_y_nudge(zombie_type: pvz_core::enums::ZombieType) -> f32 {
    use pvz_core::enums::ZombieType::*;
    match zombie_type {
        ZombieFootball => -16.0,
        ZombieYeti => -20.0,
        ZombieCatapult => -18.0,
        ZombiePogo => 16.0,
        ZombieBalloon => 17.0,
        ZombiePolevaulter => -11.0,
        ZombieZamboni => -23.0,
        ZombieGargantuar | ZombieRedeyeGargantuar => -8.0,
        ZombieBobsled => -12.0,
        _ => 0.0,
    }
}

/// How far a zombie's row anchor sits above `Zombie::pos_y`.
///
/// // ref: `Zombie::GetPosYBasedOnRow` (Zombie.cpp:7999-8024) -- the C++ spawns
/// a zombie at `Board::GetPosYBasedOnRow(mPosX + 40, row) - 30`, then 30 more
/// for the balloon and 16 for the pogo. The port stores the *board* row line in
/// `Zombie::pos_y` (the whole gameplay side is written against that, so it is
/// deliberately left alone here), which means every draw has to take the
/// difference back off. Without it the body reanimation draws 30 px low and the
/// zombie visibly stands on the row below its own.
pub fn zombie_row_y_offset(zombie: &pvz_core::zombie::Zombie) -> f32 {
    pvz_core::zombie::row_y_anchor(zombie.zombie_type)
}

/// Where a zombie's body reanimation origin draws, relative to `pos_y`.
///
/// // ref: `Zombie::UpdateReanim` (Zombie.cpp:5303-5358) -- the body reanimation
/// is positioned at `mImageOffsetY + mBodyY - 28 + 20 + 120 - 120 * scale`,
/// which at the adventure scale of 1 puts its origin 8 px above `mPosY`, on top
/// of the per-type image nudge and the body lift.
pub fn zombie_body_y_offset(zombie: &pvz_core::zombie::Zombie) -> f32 {
    let draw = zombie_draw_pos(zombie);
    // `draw.image_offset_y` is the C++ mImageOffsetY: the sub-pixel part of
    // pos_y, the per-type nudge and the phase offsets (the dolphin rider gets
    // +50 while walking in the pool -- Zombie.cpp:6068). The placement below
    // already uses the full pos_y, so drop only the sub-pixel part and keep
    // the nudge and the phase offsets; otherwise the dolphin rider walked in
    // the air 50 px above the water after its jump.
    let fractional_y = zombie.pos_y - (zombie.pos_y as i32) as f32;
    zombie_row_y_offset(zombie) + (draw.image_offset_y - fractional_y) + draw.body_y - 8.0
}

/// The scale a zombie's body reanimation draws at.
///
/// // ref: Zombie::ZombieInitialize (Zombie.cpp:648-666, 871-878) -- the
/// dancing zombie and its backup dancers set `mScaleZombie = 0.8`; Little
/// Trouble (adventure 3-5 and the challenge mode) overrides every zombie to
/// 0.5. `UpdateReanim` (5357) writes the stored field into the overlay
/// matrix, so the draw path reads it directly.
pub fn zombie_reanim_scale(zombie: &pvz_core::zombie::Zombie) -> f32 {
    zombie.scale_zombie
}

/// The offset the tangle kelp's attached grab reanimation sits at.
///
/// // ref: Plant::UpdateTanglekelp (Plant.cpp:1209-1220) -- the snorkel and
/// the dolphin rider grab higher up their bodies; everyone else uses the
/// default (-13, 15).
pub fn tangle_kelp_grab_offset(
    zombie: &pvz_core::zombie::Zombie,
) -> (f32, f32) {
    use pvz_core::enums::{ZombiePhase, ZombieType};
    if zombie.zombie_type == ZombieType::ZombieSnorkel {
        (-43.0, 55.0)
    } else if zombie.zombie_phase == ZombiePhase::PhaseDolphinRiding {
        (-20.0, 37.0)
    } else {
        (-13.0, 15.0)
    }
}

/// ref: Zombie::IsWalkingBackwards (Zombie.cpp:5074-5107).
pub fn is_walking_backwards(zombie: &pvz_core::zombie::Zombie) -> bool {
    use pvz_core::enums::{ZombieHeight, ZombiePhase, ZombieType::*};
    if zombie.mind_controlled {
        return true;
    }
    if zombie.zombie_height == ZombieHeight::HeightZombiquarium {
        return zombie.vel_z < 1.570_796_4 || zombie.vel_z > 4.712_389;
    }
    if zombie.zombie_type == ZombieDigger {
        if matches!(
            zombie.zombie_phase,
            ZombiePhase::PhaseDiggerRising
                | ZombiePhase::PhaseDiggerStunned
                | ZombiePhase::PhaseDiggerWalking
        ) {
            return true;
        }
        if matches!(
            zombie.zombie_phase,
            ZombiePhase::PhaseZombieDying
                | ZombiePhase::PhaseZombieBurned
                | ZombiePhase::PhaseZombieMowered
        ) {
            return zombie.has_object;
        }
        return false;
    }
    zombie.zombie_type == ZombieYeti && !zombie.has_object
}

/// One ground shadow: a static image cel at a board-space position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowPlacement {
    pub image: &'static str,
    /// board-space anchor (the C++ thePosX/thePosY); the app adds the board
    /// offset when it draws
    pub x: f32,
    pub y: f32,
    pub cel: i32,
    pub scale_x: f32,
    pub scale_y: f32,
    /// true = grow around the unscaled centre (PvzpDrawImageCenterScaledF);
    /// false = grow right/down from the top-left (PvzpDrawImageCelScaledF)
    pub center: bool,
    pub alpha: f32,
}

/// ref: Zombie::DrawShadow (Zombie.cpp:9365-9563).
///
/// Returns the ground-shadow image the zombie draws, or None when it has none
/// (the zombiquarium, and the phases HasShadow already filtered out at
/// collection time).
pub fn zombie_shadow_placement(
    board: &Board,
    zombie: &pvz_core::zombie::Zombie,
) -> Option<ShadowPlacement> {
    use pvz_core::enums::{GameMode, ZombieHeight, ZombiePhase, ZombieType::*};
    // ref: 9372-9373 -- shadows look really dumb in Zombiquarium
    if board.game_mode == GameMode::GamemodeChallengeZombiquarium {
        return None;
    }
    let draw = zombie_draw_pos(zombie);
    // ref: 9378 -- the shadow shrinks with the zombie (dancers draw at 0.8)
    let zombie_scale = zombie_reanim_scale(zombie);
    let mut x = draw.image_offset_x + zombie_scale * 20.0 - 20.0;
    let mut y = draw.image_offset_y + draw.body_y;
    let mut scale = zombie_scale;
    // ref: 9380-9383 -- night stages swap to the darker shadow
    let night = board.stage.is_night;
    let backwards = is_walking_backwards(zombie);

    // ref: 9385-9520 -- the per-type shadow anchor nudge
    match zombie.zombie_type {
        ZombieFootball => {
            if backwards {
                x -= 11.0 * zombie_scale;
            } else {
                x += 20.0 + 21.0 * zombie_scale;
            }
            y += 16.0;
        }
        ZombieNewspaper => {
            x += if backwards { 5.0 } else { 29.0 };
        }
        ZombiePolevaulter => {
            x += if backwards { -5.0 } else { 36.0 };
            y += 11.0;
        }
        ZombieBobsled => {
            x += if backwards { 13.0 } else { 20.0 };
            y += 13.0;
        }
        ZombieImp => {
            scale *= 0.6;
            y += 7.0;
            x += if backwards { 13.0 } else { 25.0 };
        }
        ZombieDigger => {
            y += 5.0;
            x += if backwards { 14.0 } else { 17.0 };
        }
        ZombieSnorkel => {
            y += 5.0;
            x += if backwards { -2.0 } else { 35.0 };
        }
        ZombieDolphinRider => {
            y += 11.0;
            x += if backwards { 15.0 } else { 19.0 };
        }
        ZombieYeti => {
            y += 20.0;
            x += if backwards { 20.0 } else { 3.0 };
        }
        ZombieGargantuar | ZombieRedeyeGargantuar => {
            scale *= 1.5;
            x += 27.0;
            y += 7.0;
        }
        // ref: 9499-9508 -- a zombie with a body reanimation (all of them here)
        _ => {
            x += if backwards { 11.0 } else { 23.0 };
        }
    }

    // ref: 9522-9534 -- the secondary vertical nudge
    match zombie.zombie_type {
        ZombieNewspaper => y += 4.0,
        ZombieBalloon => y += 13.0,
        ZombieBungee => {
            x -= 12.0;
            // ref: 9533 -- the bungee shadow grows as it descends
            scale = animate_curve_float(
                (pvz_core::gameplay::BUNGEE_ZOMBIE_HEIGHT - 1000) as f32,
                100.0,
                zombie.altitude,
                0.1,
                1.5,
            );
        }
        _ => {}
    }

    // ref: 9536-9546 -- a lifted/flying zombie's shadow stays on the ground
    let bouncing_pogo = zombie.zombie_type == ZombiePogo
        && zombie.zombie_phase as i32 >= ZombiePhase::PhasePogoBouncing as i32
        && zombie.zombie_phase as i32 <= ZombiePhase::PhasePogoForwardBounce7 as i32;
    let flying = matches!(
        zombie.zombie_phase,
        ZombiePhase::PhaseBalloonFlying | ZombiePhase::PhaseBalloonPopping
    );
    if zombie.zombie_height == ZombieHeight::HeightUpLadder
        || zombie.zombie_height == ZombieHeight::HeightFalling
        || zombie.zombie_phase == ZombiePhase::PhaseImpGettingThrown
        || zombie.zombie_type == ZombieBungee
        || bouncing_pogo
        || flying
    {
        y += zombie.altitude;
        if zombie.on_high_ground {
            y -= pvz_core::constants::HIGH_GROUND_HEIGHT as f32;
        }
    }

    // ref: Zombie::BeginDraw -- the offsets are relative to (mX, mY). The row
    // anchor correction has to come along, or the shadow drifts away from the
    // body once the body rides `zombie_body_y_offset`.
    let m_x = (zombie.pos_x as i32) as f32;
    let m_y = (zombie.pos_y as i32) as f32;
    let mut abs_y = m_y + zombie_row_y_offset(zombie) + y;
    let image = if zombie.in_pool {
        // ref: 9558-9560 -- a zombie in the pool casts the white-water ring
        abs_y += 67.0;
        IMAGE_WHITEWATER_SHADOW
    } else {
        abs_y += 92.0;
        if night {
            IMAGE_PLANTSHADOW2
        } else {
            IMAGE_PLANTSHADOW
        }
    };
    Some(ShadowPlacement {
        image,
        x: m_x + x,
        y: abs_y,
        cel: 0,
        scale_x: scale,
        scale_y: scale,
        center: true,
        alpha: 1.0,
    })
}

/// ref: Projectile::DrawShadow (Projectile.cpp:1073-1152).
pub fn projectile_shadow_placement(
    board: &Board,
    projectile: &pvz_core::projectile::Projectile,
) -> Option<ShadowPlacement> {
    use pvz_core::enums::{GridSquareType, ProjectileMotion, ProjectileType::*};
    // ref: 1117 -- a puff has no shadow
    if projectile.projectile_type == ProjectilePuff {
        return None;
    }
    let mut x = projectile.pos_x;
    let mut y = projectile.shadow_y;
    let mut scale = 1.0f32;
    let mut stretch = 1.0f32;

    // ref: 1084-1095 -- keep the shadow on the ground over high ground
    let grid_x = board.pixel_to_grid_x(projectile.pos_x as i32);
    let row = projectile.row;
    let is_high_ground = grid_x >= 0
        && row >= 0
        && (grid_x as usize) < board.grid_square_types().len()
        && (row as usize) < pvz_core::board::MAX_GRID_SIZE_Y
        && board.grid_square_types()[grid_x as usize][row as usize]
            == GridSquareType::GridsquareHighGround;
    if projectile.on_high_ground && !is_high_ground {
        y += pvz_core::constants::HIGH_GROUND_HEIGHT as f32;
    } else if !projectile.on_high_ground && is_high_ground {
        y -= pvz_core::constants::HIGH_GROUND_HEIGHT as f32;
    }

    // ref: 1097-1099 -- night uses the darker cel (column 1 of the strip)
    let cel = if board.stage.is_night { 1 } else { 0 };

    // ref: 1101-1144 -- the per-type cel stretch / nudge
    match projectile.projectile_type {
        ProjectilePea | ProjectileZombiePea => x += 3.0,
        ProjectileSnowpea => {
            x -= 1.0;
            scale = 1.3;
        }
        ProjectileStar => x += 7.0,
        ProjectileCabbage | ProjectileKernel | ProjectileButter | ProjectileMelon
        | ProjectileWintermelon => {
            x += 3.0;
            y += 10.0;
            scale = 1.6;
        }
        ProjectileCobbig => {
            scale = 1.0;
            stretch = 3.0;
            x += 57.0;
        }
        ProjectileFireball => scale = 1.4,
        _ => {}
    }

    // ref: 1146-1150 -- a lobbed projectile shrinks its shadow as it rises
    if projectile.motion_type == ProjectileMotion::MotionLobbed {
        let height = (-projectile.pos_z).clamp(0.0, 200.0);
        scale *= 200.0 / (height + 200.0);
    }

    Some(ShadowPlacement {
        image: IMAGE_PEA_SHADOWS,
        x,
        y,
        cel,
        scale_x: scale * stretch,
        scale_y: scale,
        center: false,
        alpha: 1.0,
    })
}

/// ref: PvzpAnimateCurveFloat -- linear interpolation of one segment.
fn animate_curve_float(start: f32, end: f32, time: f32, from: f32, to: f32) -> f32 {
    if end == start {
        return to;
    }
    let t = ((time - start) / (end - start)).clamp(0.0, 1.0);
    from + (to - from) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_core::board::Board;
    use pvz_core::coin::Coin;
    use pvz_core::enums::{
        BackgroundType, CoinType, GameMode, LawnMowerType, SeedType, ZombieType,
    };
    use pvz_core::plant::Plant;
    use pvz_core::zombie::Zombie;

    fn lawn_board() -> Board {
        Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
    }

    fn plant(seed: SeedType, row: i32, col: i32) -> Plant {
        let mut p = Plant::new(seed, row, col, col * 80 + 40, row * 100 + 80);
        p.render_order = 0;
        p
    }

    fn zombie(row: i32, x: f32) -> Zombie {
        Zombie {
            zombie_type: ZombieType::ZombieNormal,
            zombie_phase: pvz_core::enums::ZombiePhase::PhaseZombieNormal,
            zombie_height: pvz_core::enums::ZombieHeight::HeightZombieNormal,
            pos_x: x,
            pos_y: 80.0,
            vel_x: 0.0,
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
            render_order: Board::zombie_render_order(row, 4),
            width: 40,
            height: 80,
            zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
            zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
            from_wave: 0,
            zombie_age: 0,
            anim_ticks_per_frame: 12,
            anim_counter: 0,
            frame: 0,
            dropped_loot: false,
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

    #[test]
    fn the_ui_pseudo_items_are_always_present() {
        // ref: 6237-6261 -- backdrop / bottom ui / coin bank / top ui / fade
        let board = lawn_board();
        let items = collect_render_items(&board, &RenderFacts::default());
        let kinds: Vec<RenderItemKind> = items.iter().map(|i| i.kind).collect();
        for expected in [
            RenderItemKind::Backdrop,
            RenderItemKind::BottomUi,
            RenderItemKind::CoinBank,
            RenderItemKind::TopUi,
            RenderItemKind::ScreenFade,
        ] {
            assert!(kinds.contains(&expected), "missing {expected:?}");
        }
        // the backdrop is the first thing painted
        assert_eq!(items[0].kind, RenderItemKind::Backdrop);
    }

    #[test]
    fn items_sort_back_to_front_by_z() {
        // ref: 6285 std::sort by mZPos
        let mut board = lawn_board();
        board.add_zombie(zombie(2, 700.0)).expect("zombie slot");
        board
            .add_plant(plant(SeedType::SeedPeashooter, 0, 1))
            .expect("plant slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let zs: Vec<i32> = items.iter().map(|i| i.z).collect();
        let mut sorted = zs.clone();
        sorted.sort_unstable();
        assert_eq!(zs, sorted, "the list must already be sorted");
    }

    #[test]
    fn a_plant_in_a_lower_row_draws_behind_a_zombie_in_a_higher_one() {
        // ref: MakeRenderOrder -- the row offset dominates the layer
        let mut board = lawn_board();
        board
            .add_plant(plant(SeedType::SeedPeashooter, 0, 1))
            .expect("plant slot");
        board.add_zombie(zombie(3, 700.0)).expect("zombie slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let plant_at = items
            .iter()
            .position(|i| i.kind == RenderItemKind::Plant)
            .unwrap();
        let zombie_at = items
            .iter()
            .position(|i| i.kind == RenderItemKind::Zombie)
            .unwrap();
        assert!(plant_at < zombie_at, "row 0 paints before row 3");
    }

    #[test]
    fn a_dead_entity_is_skipped() {
        let mut board = lawn_board();
        let mut z = zombie(0, 700.0);
        z.dead = true;
        board.add_zombie(z).expect("zombie slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        assert!(!items.iter().any(|i| i.kind == RenderItemKind::Zombie));
    }

    #[test]
    fn zombies_get_a_shadow_but_the_boss_and_digger_do_not() {
        let mut board = lawn_board();
        board.add_zombie(zombie(0, 700.0)).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        assert!(items.iter().any(|i| i.kind == RenderItemKind::ZombieShadow));

        let mut boss = zombie(0, 700.0);
        boss.zombie_type = ZombieType::ZombieBoss;
        let mut board = lawn_board();
        board.add_zombie(boss).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        assert!(!items.iter().any(|i| i.kind == RenderItemKind::ZombieShadow));
    }

    #[test]
    fn a_bungee_zombie_gets_its_target_marker() {
        // ref: 6138-6145
        let mut board = lawn_board();
        let mut z = zombie(1, 700.0);
        z.zombie_type = ZombieType::ZombieBungee;
        board.add_zombie(z).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        assert!(items
            .iter()
            .any(|i| i.kind == RenderItemKind::ZombieBungeeTarget));
    }

    #[test]
    fn every_projectile_gets_a_shadow() {
        // ref: 6149-6162
        let mut board = lawn_board();
        let mut p = pvz_core::projectile::Projectile::new(
            pvz_core::enums::ProjectileType::ProjectilePea,
            pvz_core::enums::ProjectileMotion::MotionStraight,
            2,
            200.0,
            280.0,
        );
        p.render_order = Board::projectile_render_order(2);
        board.add_projectile(p).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        assert!(items
            .iter()
            .any(|i| i.kind == RenderItemKind::ProjectileShadow));
    }

    #[test]
    fn a_sun_coin_rides_the_coin_bank_layer() {
        // ref: Coin.cpp:65 + 127-190 -- a plain sun keeps the bank order, so it
        // paints just after the bank strip
        let mut board = lawn_board();
        let mut coin = Coin::default();
        coin.coin_type = CoinType::CoinSun;
        coin.render_order = Board::coin_render_order(CoinType::CoinSun);
        board.add_coin(coin).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let coin_at = items
            .iter()
            .position(|i| i.kind == RenderItemKind::Coin)
            .unwrap();
        let bank_at = items
            .iter()
            .position(|i| i.kind == RenderItemKind::CoinBank)
            .unwrap();
        assert!(bank_at < coin_at, "the sun draws over the bank strip");
    }

    #[test]
    fn an_award_coin_draws_above_every_ui_layer() {
        // ref: Coin.cpp:132-191 -- the award pickups move to ABOVE_UI
        let mut board = lawn_board();
        let mut coin = Coin::default();
        coin.coin_type = CoinType::CoinTrophy;
        coin.render_order = Board::coin_render_order(CoinType::CoinTrophy);
        board.add_coin(coin).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let coin_at = items
            .iter()
            .position(|i| i.kind == RenderItemKind::Coin)
            .unwrap();
        let top_at = items
            .iter()
            .position(|i| i.kind == RenderItemKind::TopUi)
            .unwrap();
        assert!(coin_at > top_at, "the trophy draws over the top UI");
    }

    #[test]
    fn fog_and_storm_are_optional_items() {
        let board = lawn_board();
        let plain = collect_render_items(&board, &RenderFacts::default());
        assert!(!plain.iter().any(|i| i.kind == RenderItemKind::Fog));

        let facts = RenderFacts {
            has_fog: true,
            has_storm: true,
            ..Default::default()
        };
        let foggy = collect_render_items(&board, &facts);
        assert!(foggy.iter().any(|i| i.kind == RenderItemKind::Fog));
        assert!(foggy.iter().any(|i| i.kind == RenderItemKind::Storm));
    }

    #[test]
    fn the_time_stop_moves_the_bottom_ui_above_everything() {
        // ref: 6239-6254
        let board = lawn_board();
        let normal = collect_render_items(
            &board,
            &RenderFacts {
                playing: true,
                ..Default::default()
            },
        );
        let stopped = collect_render_items(
            &board,
            &RenderFacts {
                playing: true,
                time_stopped: true,
                ..Default::default()
            },
        );
        let z_of = |items: &[RenderItem], kind| items.iter().find(|i| i.kind == kind).unwrap().z;
        assert!(z_of(&stopped, RenderItemKind::BottomUi) > z_of(&normal, RenderItemKind::BottomUi));
    }

    #[test]
    fn placement_resolves_a_plant_to_its_reanimation() {
        let mut board = lawn_board();
        board
            .add_plant(plant(SeedType::SeedSunflower, 1, 2))
            .expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Plant)
            .unwrap();
        let place = placement_for(&board, item, 0).expect("placement");
        assert_eq!(place.reanim, Some("reanim/SunFlower.reanim"));
        assert_eq!(place.x, 200.0);
        // ref: 3582-3667 -- a sunflower has no seed-specific offset
        assert_eq!(place.y, 180.0);
    }

    #[test]
    fn placement_skips_the_pseudo_items() {
        let board = lawn_board();
        let items = collect_render_items(&board, &RenderFacts::default());
        let backdrop = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Backdrop)
            .unwrap();
        assert!(placement_for(&board, backdrop, 0).is_none());
    }

    #[test]
    fn a_lily_pad_draws_lower_than_its_cell() {
        // ref: 3586-3589 -- +25 px
        let mut board = lawn_board();
        board
            .add_plant(plant(SeedType::SeedLilypad, 2, 3))
            .expect("slot");
        let offset = plant_draw_height_offset(&board, SeedType::SeedLilypad, 3, 2, false, 0);
        assert_eq!(offset, 25.0);
    }

    #[test]
    fn a_potted_plant_sits_on_the_rim() {
        // ref: 3575-3580 + 3485
        let board = lawn_board();
        let plain = plant_draw_height_offset(&board, SeedType::SeedPeashooter, 1, 1, false, 0);
        let potted = plant_draw_height_offset(&board, SeedType::SeedPeashooter, 1, 1, true, 0);
        assert_eq!(plain, 0.0);
        assert_eq!(potted, -5.0);
    }
    #[test]
    fn placement_lifts_a_plant_that_sits_in_a_flower_pot() {
        // ref: PlantDrawHeightOffset 3540 + 3573-3580 -- the port used to pass
        // `in_flower_pot = false`, so a potted plant drew 5 px low
        let mut board =
            Board::new(BackgroundType::Background5Roof, GameMode::GamemodeAdventure);
        board
            .add_plant(plant(SeedType::SeedFlowerpot, 1, 1))
            .expect("pot");
        let shooter = plant(SeedType::SeedPeashooter, 1, 1);
        let shooter_y = shooter.y as f32;
        board.add_plant(shooter).expect("shooter");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| {
                i.kind == RenderItemKind::Plant
                    && board
                        .plants
                        .get_at(i.index)
                        .is_some_and(|p| p.seed_type == SeedType::SeedPeashooter)
            })
            .expect("the shooter item");
        let place = placement_for(&board, item, 0).expect("placement");
        assert_eq!(place.y, shooter_y + plant_flower_pot_height_offset(SeedType::SeedPeashooter, 1.0));
    }

    #[test]
    fn a_potted_zen_plant_uses_its_age_curve_and_offsets() {
        // ref: Plant::UpdateReanim 2798-2849
        use pvz_core::enums::{GardenType, PottedPlantAge};
        use pvz_core::save::player::{FacingDirection, PottedPlant};
        let mut board = Board::new(
            BackgroundType::BackgroundGreenhouse,
            GameMode::GamemodeChallengeZenGarden,
        );
        let mut record = PottedPlant::default();
        record.seed_type = SeedType::SeedPeashooter;
        record.plant_age = PottedPlantAge::PlantageMedium;
        record.which_zen_garden = GardenType::GardenMain;
        board.zen.plants.push(record.clone());
        let mut entity = plant(SeedType::SeedPeashooter, 1, 1);
        entity.potted_plant_index = 0;
        entity.state_countdown = 100; // the old age: start values
        let (ex, ey) = (entity.x as f32, entity.y as f32);
        board.add_plant(entity).expect("plant");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Plant)
            .unwrap();
        let place = placement_for(&board, item, 0).expect("placement");
        // medium start: offset (20, 40), scale 0.5; the x/y offsets are
        // multiplied by the *current* scale before the age scale lands, and the
        // peashooter's potted height fix at 0.5 is 10 * 0.5 - 10 = -5
        assert_eq!(place.x, ex + 20.0);
        assert_eq!(place.scale_x, 0.5);
        assert_eq!(place.y, ey + 40.0 - 5.0);

        // a left-facing record mirrors around 80 px and the age offset
        board.zen.plants[0].facing = FacingDirection::FacingLeft;
        let place = placement_for(&board, item, 0).expect("placement");
        assert_eq!(place.x, ex + 80.0 - 20.0);
        assert_eq!(place.scale_x, -0.5);
    }

    #[test]
    fn the_potted_height_table_matches_the_cpp() {
        // ref: PlantPottedDrawHeightOffset (ZenGarden.cpp:1190-1267)
        assert_eq!(plant_potted_draw_height_offset(SeedType::SeedGravebuster, 1.0), 50.0);
        assert_eq!(plant_potted_draw_height_offset(SeedType::SeedPuffshroom, 0.5), -2.0);
        assert_eq!(plant_potted_draw_height_offset(SeedType::SeedPeashooter, 0.5), -5.0);
        assert_eq!(plant_potted_draw_height_offset(SeedType::SeedPeashooter, 1.0), 0.0);
        assert_eq!(plant_potted_draw_height_offset(SeedType::SeedLilypad, 0.5), -25.0);
        assert_eq!(zen_plant_offset_x(true, SeedType::SeedPotatomine), -6.0);
        assert_eq!(zen_plant_offset_x(false, SeedType::SeedPotatomine), 0.0);
        assert_eq!(zen_plant_offset_x(true, SeedType::SeedPeashooter), 0.0);
    }
    #[test]
    fn the_flower_pot_casts_its_own_shadow() {
        // ref: Plant::DrawShadow (Plant.cpp:3809-3935): a pot's shadow sits
        // at (mX - 4, mY + PlantDrawHeightOffset(26) + 46), on the day sheet
        let mut board = lawn_board();
        let pot = plant(SeedType::SeedFlowerpot, 1, 1);
        let (px, py) = (pot.x as f32, pot.y as f32);
        board.add_plant(pot.clone()).expect("pot");
        let shadow = plant_shadow_placement(&board, &pot).expect("pot shadow");
        assert_eq!(shadow.image, IMAGE_PLANTSHADOW);
        assert_eq!(shadow.x, px - 4.0);
        assert_eq!(shadow.y, py + 26.0 + 46.0);
        assert_eq!((shadow.scale_x, shadow.scale_y), (1.0, 1.0));
        assert!(shadow.center);
    }

    #[test]
    fn a_planted_pot_occupant_shadow_uses_the_pot_rim_offset() {
        // ref: PlantDrawHeightOffset 3575-3580 -- a plant riding a pot sits at
        // -5, and the shadow anchor follows the same height offset
        let mut board = lawn_board();
        let pot = plant(SeedType::SeedFlowerpot, 1, 1);
        board.add_plant(pot).expect("pot");
        let shooter = plant(SeedType::SeedPeashooter, 1, 1);
        let (sx, sy) = (shooter.x as f32, shooter.y as f32);
        board.add_plant(shooter.clone()).expect("shooter");
        let shadow = plant_shadow_placement(&board, &shooter).expect("shooter shadow");
        assert_eq!(shadow.x, sx - 3.0);
        assert_eq!(shadow.y, sy - 5.0 + 51.0);
    }

    #[test]
    fn night_uses_the_dark_shadow_sheet_and_excluded_plants_cast_none() {
        // ref: 3811-3818, 3824-3827, 3949-3963
        let mut night = Board::new(BackgroundType::Background2Night, GameMode::GamemodeAdventure);
        let pot = plant(SeedType::SeedFlowerpot, 1, 1);
        night.add_plant(pot.clone()).expect("pot");
        assert_eq!(
            plant_shadow_placement(&night, &pot).unwrap().image,
            IMAGE_PLANTSHADOW2
        );

        let mut board = lawn_board();
        let lily = plant(SeedType::SeedLilypad, 1, 1);
        assert!(plant_shadow_placement(&board, &lily).is_none());
        let mut squished = plant(SeedType::SeedFlowerpot, 1, 1);
        squished.squished = true;
        assert!(plant_shadow_placement(&board, &squished).is_none());

        // the main zen garden never draws plant shadows (3817-3818)
        let zen = Board::new(
            BackgroundType::BackgroundGreenhouse,
            GameMode::GamemodeChallengeZenGarden,
        );
        assert!(plant_shadow_placement(&zen, &pot).is_none());
        let _ = board.add_plant(plant(SeedType::SeedFlowerpot, 2, 2));
    }

    #[test]
    fn a_flying_plant_casts_no_shadow_over_a_normal_plant() {
        // ref: 3920-3925
        let mut board = lawn_board();
        let coffee = plant(SeedType::SeedInstantCoffee, 1, 1);
        let shadow = plant_shadow_placement(&board, &coffee).expect("coffee shadow");
        // ref: 3910-3911 + 3922 -- the coffee shadow offset is 71, flying +10;
        // PlantDrawHeightOffset lifts the anchor by -20 for the coffee bean
        assert_eq!(shadow.y, coffee.y as f32 - 20.0 + 71.0 + 10.0);
        board.add_plant(plant(SeedType::SeedPeashooter, 1, 1)).expect("plant");
        assert!(plant_shadow_placement(&board, &coffee).is_none());
    }
    #[test]
    fn the_store_potted_icon_matches_draw_potted_plant() {
        // ref: ZenGarden::DrawPottedPlant (ZenGarden.cpp:123-192)
        use pvz_core::enums::{DrawVariation, GardenType, PottedPlantAge};
        use pvz_core::save::player::{FacingDirection, PottedPlant};
        let mut spec = PottedPlant::default();
        spec.seed_type = SeedType::SeedSunflower;
        spec.plant_age = PottedPlantAge::PlantageMedium;
        spec.facing = FacingDirection::FacingRight;
        let (sx, sy, ox, oy) =
            potted_icon_plant_transform(None, &spec, SeedType::SeedSunflower, 0.7, true);
        assert!((sx - 0.525).abs() < 1e-5);
        assert!((sy - 0.525).abs() < 1e-5);
        // medium: +10 * scale_x = 7; height +20*0.7, the pot-rim offset at
        // 0.7 (-5*0.7 + (0.7*-8 + 8) = -1.1) and the sunflower potted fix at
        // 0.525: 10 * 0.525 - 10 = -4.75
        assert!((ox - 7.0).abs() < 1e-4);
        assert!((oy - (14.0 - 1.1 - 4.75)).abs() < 1e-4);

        spec.facing = FacingDirection::FacingLeft;
        let (sx, sy, ox, oy) =
            potted_icon_plant_transform(None, &spec, SeedType::SeedSunflower, 0.7, true);
        assert!((sx + 0.525).abs() < 1e-5);
        assert!((sy - 0.525).abs() < 1e-5);
        assert!((ox - (80.0 * 0.7 - 7.0)).abs() < 1e-4);
        assert!((oy - (14.0 - 1.1 - 4.75)).abs() < 1e-4);

        // a sprout without a marigold flower draws without the flower layer
        let mut sprout = PottedPlant::default();
        sprout.seed_type = SeedType::SeedSunflower;
        sprout.plant_age = PottedPlantAge::PlantageSprout;
        assert_eq!(
            potted_icon_variation(&sprout, SeedType::SeedSprout),
            DrawVariation::VariationSproutNoFlower
        );
        sprout.seed_type = SeedType::SeedMarigold;
        assert_eq!(
            potted_icon_variation(&sprout, SeedType::SeedSprout),
            DrawVariation::VariationNormal
        );
        // the aquarium's sea-shroom uses the aquarium frames
        let mut sea = PottedPlant::default();
        sea.seed_type = SeedType::SeedSeashroom;
        sea.plant_age = PottedPlantAge::PlantageFull;
        sea.which_zen_garden = GardenType::GardenAquarium;
        assert_eq!(
            potted_icon_variation(&sea, SeedType::SeedSeashroom),
            DrawVariation::VariationAquarium
        );
        sea.which_zen_garden = GardenType::GardenMain;
        sea.draw_variation = DrawVariation::VariationMarigoldRed;
        assert_eq!(
            potted_icon_variation(&sea, SeedType::SeedSeashroom),
            DrawVariation::VariationMarigoldRed
        );
    }

    #[test]
    fn the_mower_reanimation_follows_its_type() {
        let board = lawn_board();
        let mut mower = pvz_core::lawn_mower::LawnMower::default();
        mower.mower_type = LawnMowerType::LawnmowerRoof;
        mower.pos_x = -160.0;
        mower.pos_y = 103.0;
        let mut board2 = board;
        let _ = board2.add_lawn_mower(mower).expect("slot");
        let items = collect_render_items(&board2, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Mower)
            .unwrap();
        let place = placement_for(&board2, item, 0).expect("placement");
        assert_eq!(place.reanim, Some("reanim/RoofCleaner.reanim"));
        // ref: LawnMower.cpp:63 (body reanim 18 px down, scale 0.85) and
        // 341-351 (an untriggered roof cleaner sits 40 px up)
        assert_eq!(place.x, -154.0);
        assert_eq!(place.y, 81.0);
        assert_eq!(place.scale_x, 0.85);
        assert_eq!(place.scale_y, 0.85);
    }

    #[test]
    fn the_pool_cleaner_draws_at_its_pool_offsets_and_scale() {
        // ref: LawnMower.cpp:63-79 (scale 0.8, body reanim at 18) and
        // 321-339 (the graphics transform adds mPosX + 6 / mPosY - mAltitude
        // and the pool cleaner's triggered -10/-7 or resting -33)
        use pvz_core::enums::{LawnMowerState, MowerHeight};
        let board = lawn_board();
        let mut mower = pvz_core::lawn_mower::LawnMower::default();
        mower.mower_type = LawnMowerType::LawnmowerPool;
        mower.pos_x = 100.0;
        mower.pos_y = 200.0;
        mower.mower_state = LawnMowerState::MowerTriggered;
        mower.mower_height = MowerHeight::MowerHeightDownToPool;
        mower.altitude = -10.0;
        let mut board2 = board;
        let _ = board2.add_lawn_mower(mower.clone()).expect("slot");
        let items = collect_render_items(&board2, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Mower)
            .unwrap();
        let place = placement_for(&board2, item, 0).expect("placement");
        assert_eq!(place.reanim, Some("reanim/PoolCleaner.reanim"));
        assert_eq!(place.x, 100.0 + 6.0 - 10.0);
        assert_eq!(place.y, 200.0 - (-10.0) + 18.0 - 7.0);
        assert_eq!(place.scale_x, 0.8);
        assert_eq!(place.scale_y, 0.8);

        // ref: LawnMower.cpp:336-339 -- clipped while sinking / rising; the
        // translated frame is (96, 221), so Rect(46, 171, 150, 132 - 10)
        assert_eq!(
            mower_clip_rect(board2.lawn_mowers.get_at(0).unwrap(), 0),
            Some(pvz_core::rect::Rect::new(46, 171, 150, 122))
        );

        // resting (not triggered): 33 px up instead of 7
        mower.mower_state = LawnMowerState::MowerReady;
        mower.mower_height = MowerHeight::MowerHeightLand;
        mower.altitude = 0.0;
        let mut board3 = lawn_board();
        let _ = board3.add_lawn_mower(mower).expect("slot");
        let items = collect_render_items(&board3, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Mower)
            .unwrap();
        let place = placement_for(&board3, item, 0).expect("placement");
        assert_eq!(place.x, 106.0);
        assert_eq!(place.y, 200.0 + 18.0 - 33.0);
    }

    #[test]
    fn the_pool_cleaner_shadow_is_hidden_underwater() {
        // ref: LawnMower.cpp:280-299 -- the pool cleaner shadow is 17 px left
        // and 8 px up of the ordinary one; no shadow while in the pool
        use pvz_core::enums::{LawnMowerState, MowerHeight};
        let board = lawn_board();
        let mut mower = pvz_core::lawn_mower::LawnMower::default();
        mower.mower_type = LawnMowerType::LawnmowerPool;
        mower.pos_x = 100.0;
        mower.pos_y = 200.0;
        mower.visible = true;
        mower.mower_state = LawnMowerState::MowerReady;
        mower.mower_height = MowerHeight::MowerHeightLand;
        let shadow = mower_shadow_placement(&board, &mower).expect("shadow");
        assert_eq!(shadow.image, IMAGE_PLANTSHADOW);
        assert_eq!(shadow.x, 100.0 - 7.0 - 17.0);
        assert_eq!(shadow.y, 200.0 + 47.0 - 8.0);
        assert!(shadow.center);

        for hidden in [
            MowerHeight::MowerHeightInPool,
            MowerHeight::MowerHeightDownToPool,
            MowerHeight::MowerHeightUpToLand,
        ] {
            mower.mower_height = hidden;
            assert!(
                mower_shadow_placement(&board, &mower).is_none(),
                "no shadow at {hidden:?}"
            );
        }
        // a squished mower loses its shadow too
        mower.mower_height = MowerHeight::MowerHeightLand;
        mower.mower_state = LawnMowerState::MowerSquished;
        assert!(mower_shadow_placement(&board, &mower).is_none());
    }

    // ------------------------------------------------------------------
    // The ground shadows
    // ------------------------------------------------------------------

    #[test]
    fn a_walking_zombie_casts_its_shadow_right_and_down() {
        // ref: Zombie.cpp:9499-9508 (the body-reanim branch adds +23) and
        // 9552 (the +92 puts it near the feet). The row anchor correction is
        // `Zombie::GetPosYBasedOnRow -30` (7999-8024): the port's pos_y is the
        // board row line, so the shadow centre is 80 - 30 + 92 = 142.
        let board = lawn_board();
        let z = zombie(0, 700.0);
        let shadow = zombie_shadow_placement(&board, &z).expect("shadow");
        assert_eq!(shadow.image, IMAGE_PLANTSHADOW);
        assert!((shadow.x - 723.0).abs() < 0.01, "x {}", shadow.x);
        assert!((shadow.y - 142.0).abs() < 0.01, "y {}", shadow.y);
        assert_eq!(shadow.scale_x, 1.0);
        assert_eq!(shadow.scale_y, 1.0);
        assert_eq!(shadow.cel, 0);
        assert!(shadow.center);
    }

    #[test]
    fn night_uses_the_darker_shadow() {
        // ref: Zombie.cpp:9380-9383 -- StageIsNight swaps the image
        let board = Board::new(
            pvz_core::enums::BackgroundType::Background2Night,
            GameMode::GamemodeAdventure,
        );
        let z = zombie(0, 700.0);
        let shadow = zombie_shadow_placement(&board, &z).expect("shadow");
        assert_eq!(shadow.image, IMAGE_PLANTSHADOW2);
    }

    #[test]
    fn a_pool_zombie_casts_the_water_shadow() {
        // ref: Zombie.cpp:9558-9560
        let board = Board::new(
            pvz_core::enums::BackgroundType::Background3Pool,
            GameMode::GamemodeAdventure,
        );
        let mut z = zombie(2, 700.0);
        z.in_pool = true;
        let shadow = zombie_shadow_placement(&board, &z).expect("shadow");
        assert_eq!(shadow.image, IMAGE_WHITEWATER_SHADOW);
        // the pool shadow sits at +67, not +92 (still on the -30 row anchor)
        let expected = 80.0 - 30.0 + 67.0;
        assert!((shadow.y - expected).abs() < 0.01, "y {}", shadow.y);
    }

    #[test]
    fn the_zombiquarium_hides_the_shadow() {
        // ref: Zombie.cpp:9372-9373
        let board = Board::new(
            pvz_core::enums::BackgroundType::Background1Day,
            GameMode::GamemodeChallengeZombiquarium,
        );
        let z = zombie(0, 700.0);
        assert!(zombie_shadow_placement(&board, &z).is_none());
    }

    #[test]
    fn zombie_draw_pos_applies_the_type_nudge() {
        // ref: Zombie.cpp:5965 -- the football zombie's image sits 16 px up
        let mut z = zombie(0, 700.0);
        z.zombie_type = ZombieType::ZombieFootball;
        let pos = zombie_draw_pos(&z);
        assert!((pos.image_offset_y + 16.0).abs() < 0.01, "{:?}", pos);
        // a floating zombie lifts its body by the altitude
        let mut z = zombie(0, 700.0);
        z.altitude = 30.0;
        assert!((zombie_draw_pos(&z).body_y + 30.0).abs() < 0.01);
    }

    #[test]
    fn tangle_kelp_grab_offsets_follow_the_special_zombies() {
        // ref: Plant::UpdateTanglekelp (Plant.cpp:1209-1220)
        let mut z = pvz_core::zombie::Zombie::default();
        assert_eq!(tangle_kelp_grab_offset(&z), (-13.0, 15.0));
        z.zombie_type = pvz_core::enums::ZombieType::ZombieSnorkel;
        assert_eq!(tangle_kelp_grab_offset(&z), (-43.0, 55.0));
        z.zombie_type = pvz_core::enums::ZombieType::ZombieDolphinRider;
        z.zombie_phase = pvz_core::enums::ZombiePhase::PhaseDolphinRiding;
        assert_eq!(tangle_kelp_grab_offset(&z), (-20.0, 37.0));
    }

    #[test]
    fn rising_zombie_is_clipped_until_it_emerges_from_the_grave() {
        use pvz_core::enums::ZombiePhase;
        // ref: Zombie::GetDrawPos 5999-6019 and Zombie::DrawReanim 5662-5666
        let mut z = zombie(1, 415.0);
        z.pos_y = 180.0;
        z.zombie_phase = ZombiePhase::PhaseRisingFromGrave;
        z.phase_counter = 150;
        z.altitude = -200.0;
        let pos = zombie_draw_pos(&z);
        assert_eq!(pos.body_y, 200.0);
        assert_eq!(pos.clip_height, 240.0);
        assert_eq!(
            zombie_clip_rect(&z, 0),
            Some(pvz_core::rect::Rect::new(0, 0, 0, 0)),
            "the zombie is still fully below the ground line"
        );

        // phase_counter 36: altitude -144, body lift 144, min(36, 40)=36 ->
        // aDrawHeight = 191 - (144+36) = 11. mY = 180 - 30 = 150; clip top =
        // 150 + (144 - 78) = 216; x = 415 - 200 = 215.
        z.phase_counter = 36;
        z.altitude = -144.0;
        let pos = zombie_draw_pos(&z);
        assert_eq!(pos.clip_height, 180.0);
        assert_eq!(
            zombie_clip_rect(&z, 0),
            Some(pvz_core::rect::Rect::new(215, 216, 520, 11))
        );

        // high ground shifts bodyY after clipHeight is computed, so the clip
        // top moves up 30 px while the height stays 11.
        z.on_high_ground = true;
        assert_eq!(
            zombie_clip_rect(&z, 0),
            Some(pvz_core::rect::Rect::new(215, 186, 520, 11))
        );

        z.zombie_phase = ZombiePhase::PhaseZombieNormal;
        z.altitude = 0.0;
        z.on_high_ground = false;
        assert_eq!(zombie_clip_rect(&z, 0), None);
    }

    #[test]
    fn rising_zombie_has_no_shadow_and_clip_uses_pool_height() {
        use pvz_core::enums::ZombiePhase;
        let mut z = zombie(0, 700.0);
        assert!(zombie_has_shadow(&z));
        z.zombie_phase = ZombiePhase::PhaseRisingFromGrave;
        assert!(!zombie_has_shadow(&z), "HasShadow 9304");

        let mut pool = z.clone();
        pool.zombie_phase = ZombiePhase::PhaseRisingFromGrave;
        pool.in_pool = true;
        pool.altitude = -150.0;
        pool.phase_counter = 50;
        let pos = zombie_draw_pos(&pool);
        assert_eq!(pos.body_y, 150.0);
        assert_eq!(pos.clip_height, 150.0, "pool branch adds no phaseCounter");
        let clip = zombie_clip_rect(&pool, 0).expect("still clipped");
        // x=700 -> 700-200=500, clipped at the 800 canvas edge -> width 300;
        // mY=80-30=50; top=50+(150-78)=122; aDrawHeight=120-150+71=41.
        assert_eq!(clip, pvz_core::rect::Rect::new(500, 122, 300, 41));
    }

    #[test]
    fn a_rising_zombie_draws_at_the_cpp_body_origin() {
        use pvz_core::enums::ZombiePhase;
        // ref: Zombie::RiseFromGrave 8188 puts mPosX at
        // GridToPixelX(col) - 25; Zombie::UpdateReanim 5305-5358 then draws
        // the body at mPosX + 15 (plus 30*(1-scale)). At column 2 row 2,
        // GridToPixelX = 200, so the visible body origin is 190, not 175.
        let mut board = lawn_board();
        let mut z = zombie(2, 175.0);
        z.pos_y = 280.0;
        z.zombie_phase = ZombiePhase::PhaseRisingFromGrave;
        z.altitude = -200.0;
        z.phase_counter = 150;
        let id = board.zombies.alloc(z).expect("zombie slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Zombie && i.index == id.index())
            .expect("zombie item");
        let place = placement_for(&board, item, 0).expect("placement");
        assert!((place.x - 190.0).abs() < 0.01, "x {}", place.x);
    }

    #[test]
    fn a_zombie_body_draws_above_its_board_row() {
        // ref: Zombie::GetPosYBasedOnRow (7999-8024) spawns a zombie 30 px
        // above the board's row line, and Zombie::UpdateReanim (5303-5358)
        // puts the body reanimation another 8 px up. The port's pos_y is the
        // board row line, so the draw offset is -38 for an ordinary walker.
        let z = zombie(0, 700.0);
        let offset = zombie_body_y_offset(&z);
        assert!((offset + 38.0).abs() < 0.01, "offset {}", offset);

        // the balloon's row anchor is 30 px higher still, its image nudge +17
        let mut balloon = zombie(0, 700.0);
        balloon.zombie_type = ZombieType::ZombieBalloon;
        let offset = zombie_body_y_offset(&balloon);
        assert!((offset + 51.0).abs() < 0.01, "offset {}", offset);

        // the pogo's row anchor is -16, its image nudge +16: they cancel
        let mut pogo = zombie(0, 700.0);
        pogo.zombie_type = ZombieType::ZombiePogo;
        assert!((zombie_body_y_offset(&pogo) + 38.0).abs() < 0.01);
    }

    #[test]
    fn the_zombie_placement_rides_the_row_anchor() {
        // the draw list used to place the body straight on pos_y, which put
        // the feet in the next row down (the body art is ~130 px tall)
        let mut board = lawn_board();
        board.zombies.alloc(zombie(0, 700.0)).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Zombie)
            .expect("zombie item");
        let place = placement_for(&board, item, 0).expect("placement");
        assert!((place.y - (80.0 - 38.0)).abs() < 0.01, "y {}", place.y);
    }

    #[test]
    fn a_hypnotised_zombie_is_placed_mirrored() {
        // ref: Zombie::UpdateReanim (5326-5362) -- the 90 px shift and the
        // negative horizontal scale a backwards walker's body gets.
        let mut board = lawn_board();
        let mut z = zombie(0, 700.0);
        z.mind_controlled = true;
        board.zombies.alloc(z).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Zombie)
            .expect("zombie item");
        let place = placement_for(&board, item, 0).expect("placement");
        assert_eq!(place.scale_x, -1.0);
        assert!((place.x - 805.0).abs() < 0.01, "x {}", place.x);
    }

    fn zombie_placement(
        zombie_type: ZombieType,
        phase: pvz_core::enums::ZombiePhase,
        eating: bool,
        controlled: bool,
    ) -> EntityPlacement {
        let mut board = lawn_board();
        let mut z = zombie(0, 700.0);
        z.zombie_type = zombie_type;
        // mimic ZombieInitialize's per-type scale (0.8 for the dancer pair)
        z.scale_zombie = pvz_core::zombie::zombie_type_scale(zombie_type);
        z.zombie_phase = phase;
        z.is_eating = eating;
        z.mind_controlled = controlled;
        let id = board.zombies.alloc(z).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Zombie && i.index == id.index())
            .expect("zombie item");
        placement_for(&board, item, 0).expect("placement")
    }

    #[test]
    fn dancers_draw_at_the_original_scale() {
        use pvz_core::enums::ZombiePhase;
        // ref: Zombie.cpp:648-666 -- mScaleZombie = 0.8 for the dancer and
        // its backup dancers; UpdateReanim 5358 shifts the origin by
        // 30 - 30*s / 120 - 120*s so the shrunken body lands in place.
        let place = zombie_placement(
            ZombieType::ZombieDancer,
            ZombiePhase::PhaseZombieNormal,
            false,
            false,
        );
        assert_eq!(place.scale_x, 0.8);
        assert_eq!(place.scale_y, 0.8);
        assert!((place.x - 721.0).abs() < 0.01, "x {}", place.x);
        assert!((place.y - 66.0).abs() < 0.01, "y {}", place.y);

        let backup = zombie_placement(
            ZombieType::ZombieBackupDancer,
            ZombiePhase::PhaseDancerDancingLeft,
            false,
            false,
        );
        assert_eq!(backup.scale_x, 0.8);
        assert_eq!(backup.scale_y, 0.8);
        assert!((backup.x - 721.0).abs() < 0.01, "x {}", backup.x);
        assert!((backup.y - 66.0).abs() < 0.01, "y {}", backup.y);
    }

    #[test]
    fn a_dancer_keeps_the_walking_direction_flip() {
        use pvz_core::enums::ZombiePhase;
        // The port's dancer art faces the walking direction, so it keeps the
        // plain IsWalkingBackwards mirror: moonwalking in does not flip it
        // (the C++ 5331-5347 dancer override flipped the sprite the wrong way
        // here); a mind-controlled dancer still mirrors.
        let dancing_in = zombie_placement(
            ZombieType::ZombieDancer,
            ZombiePhase::PhaseDancerDancingIn,
            false,
            false,
        );
        assert_eq!(dancing_in.scale_x, 0.8);
        assert_eq!(dancing_in.scale_y, 0.8);
        assert!((dancing_in.x - 721.0).abs() < 0.01, "x {}", dancing_in.x);

        let eating = zombie_placement(
            ZombieType::ZombieDancer,
            ZombiePhase::PhaseDancerDancingIn,
            true,
            false,
        );
        assert_eq!(eating.scale_x, 0.8);
        assert!((eating.x - 721.0).abs() < 0.01, "x {}", eating.x);

        let controlled = zombie_placement(
            ZombieType::ZombieDancer,
            ZombiePhase::PhaseDancerDancingIn,
            false,
            true,
        );
        assert_eq!(controlled.scale_x, -0.8);
        assert!((controlled.x - 793.0).abs() < 0.01, "x {}", controlled.x);

        let controlled_normal = zombie_placement(
            ZombieType::ZombieDancer,
            ZombiePhase::PhaseZombieNormal,
            false,
            true,
        );
        assert_eq!(controlled_normal.scale_x, -0.8);
        assert!(
            (controlled_normal.x - 793.0).abs() < 0.01,
            "x {}",
            controlled_normal.x
        );
    }

    #[test]
    fn an_ordinary_zombie_is_unchanged_by_the_dancer_scale() {
        let place = zombie_placement(
            ZombieType::ZombieNormal,
            pvz_core::enums::ZombiePhase::PhaseZombieNormal,
            false,
            false,
        );
        assert_eq!(place.scale_x, 1.0);
        assert_eq!(place.scale_y, 1.0);
        assert!((place.x - 715.0).abs() < 0.01, "x {}", place.x);
        assert!((place.y - 42.0).abs() < 0.01, "y {}", place.y);
    }

    #[test]
    fn a_little_trouble_zombie_draws_at_half_scale() {
        // ref: Zombie.cpp:871-878 + UpdateReanim 5358 -- a 0.5 body draws at
        // half size, shifted by 30 - 30*0.5 (x) and 120 - 120*0.5 (y).
        let mut board = lawn_board();
        let mut z = zombie(0, 700.0);
        z.scale_zombie = 0.5;
        board.zombies.alloc(z).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Zombie)
            .expect("zombie item");
        let place = placement_for(&board, item, 0).expect("placement");
        assert_eq!(place.scale_x, 0.5);
        assert_eq!(place.scale_y, 0.5);
        assert!((place.x - 730.0).abs() < 0.01, "x {}", place.x);
        assert!((place.y - 102.0).abs() < 0.01, "y {}", place.y);
    }

    #[test]
    fn the_dancer_shadow_shrinks_with_the_body() {
        // ref: Zombie::DrawShadow 9378 -- aScale starts at mScaleZombie.
        let board = lawn_board();
        let mut z = zombie(0, 700.0);
        z.zombie_type = ZombieType::ZombieDancer;
        z.scale_zombie = 0.8;
        let shadow = zombie_shadow_placement(&board, &z).expect("shadow");
        assert!((shadow.scale_x - 0.8).abs() < 0.01, "{}", shadow.scale_x);
        assert!((shadow.scale_y - 0.8).abs() < 0.01, "{}", shadow.scale_y);
    }

    #[test]
    fn a_pea_shadow_sits_on_its_shadow_y() {
        // ref: Projectile.cpp:1103-1105 -- the pea nudges x by +3 and the
        // shadow's own y is mShadowY
        let board = lawn_board();
        let p = pvz_core::projectile::Projectile::new(
            pvz_core::enums::ProjectileType::ProjectilePea,
            pvz_core::enums::ProjectileMotion::MotionStraight,
            2,
            200.0,
            280.0,
        );
        let shadow = projectile_shadow_placement(&board, &p).expect("shadow");
        assert_eq!(shadow.image, IMAGE_PEA_SHADOWS);
        assert!((shadow.x - 203.0).abs() < 0.01, "x {}", shadow.x);
        assert!((shadow.y - 280.0).abs() < 0.01, "y {}", shadow.y);
        assert_eq!(shadow.cel, 0);
        assert!(!shadow.center);
    }

    #[test]
    fn a_lobbing_projectile_shrinks_its_shadow() {
        // ref: Projectile.cpp:1146-1150 -- scale *= 200/(height+200)
        let board = lawn_board();
        let mut p = pvz_core::projectile::Projectile::new(
            pvz_core::enums::ProjectileType::ProjectileMelon,
            pvz_core::enums::ProjectileMotion::MotionLobbed,
            2,
            200.0,
            280.0,
        );
        p.pos_z = -100.0;
        let shadow = projectile_shadow_placement(&board, &p).expect("shadow");
        // melon base scale 1.6 * 200/300; the melon is not stretched
        assert!((shadow.scale_y - 1.6 * 200.0 / 300.0).abs() < 0.01);
        assert!((shadow.scale_x - shadow.scale_y).abs() < 0.01);
    }

    #[test]
    fn a_puff_has_no_shadow() {
        // ref: Projectile.cpp:1117
        let board = lawn_board();
        let p = pvz_core::projectile::Projectile::new(
            pvz_core::enums::ProjectileType::ProjectilePuff,
            pvz_core::enums::ProjectileMotion::MotionStraight,
            2,
            200.0,
            280.0,
        );
        assert!(projectile_shadow_placement(&board, &p).is_none());
    }

    #[test]
    fn a_lobbed_projectile_draws_at_pos_y_plus_pos_z() {
        // ref: Projectile::Draw (Projectile.cpp:1057-1058) -- the sprite sits
        // at mPosY + mPosZ. A lobbed shot keeps vel_y at 0 and carries its
        // whole arc in pos_z, so drawing it on pos_y alone flattened every
        // pult shot into a row-parallel straight line.
        let mut board = lawn_board();
        let mut p = pvz_core::projectile::Projectile::new(
            pvz_core::enums::ProjectileType::ProjectileCabbage,
            pvz_core::enums::ProjectileMotion::MotionLobbed,
            2,
            200.0,
            280.0,
        );
        p.pos_z = -100.0;
        p.render_order = Board::projectile_render_order(2);
        board.add_projectile(p).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Projectile)
            .expect("projectile item");
        let place = placement_for(&board, item, 0).expect("placement");
        assert!((place.y - 180.0).abs() < 0.01, "y {}", place.y);
        assert!((place.x - 200.0).abs() < 0.01, "x {}", place.x);
    }

    #[test]
    fn sun_and_diamond_reanimations_are_centred_on_their_click_box() {
        // ref: Coin::CoinInitialize (Coin.cpp:76-125) -- the sun reanimation is
        // positioned 30 px in from the coin's logical corner, so the visible sun
        // lines up with the 60x60 click box instead of hanging 30 px up-left.
        use pvz_core::enums::CoinType::*;
        assert_eq!(coin_reanim_offset(CoinSun), (30.0, 30.0));
        assert_eq!(coin_reanim_offset(CoinSmallsun), (30.0, 30.0));
        assert_eq!(coin_reanim_offset(CoinLargesun), (30.0, 30.0));
        assert_eq!(coin_reanim_offset(CoinDiamond), (-18.0, -11.0));
        assert_eq!(coin_reanim_offset(CoinSilver), (0.0, 0.0));
    }

    fn grave_item(
        state: pvz_core::enums::GridItemState,
        col: i32,
        row: i32,
        counter: i32,
    ) -> pvz_core::grid_item::GridItem {
        pvz_core::grid_item::GridItem {
            grid_item_type: pvz_core::enums::GridItemType::GriditemGravestone,
            grid_item_state: state,
            grid_x: col,
            grid_y: row,
            grid_item_counter: counter,
            ..Default::default()
        }
    }

    #[test]
    fn a_buried_gravestone_draws_nothing() {
        // ref: GridItem.cpp:159-160 -- counter <= 0: DrawGraveStone returns
        let board = Board::new(
            BackgroundType::Background2Night,
            GameMode::GamemodeAdventure,
        );
        let buried = grave_item(pvz_core::enums::GridItemState::GriditemStateNormal, 4, 1, 0);
        assert!(grave_stone_draw(&board, &buried, 80, 100).is_none());
    }

    #[test]
    fn a_grown_gravestone_picks_the_look_cel_and_visible_clip() {
        // ref: GridItem.cpp:162-199
        use pvz_core::enums::{GridItemState, PvzpCurves};
        let mut board = Board::new(
            BackgroundType::Background2Night,
            GameMode::GamemodeAdventure,
        );
        // look 7 -> column 2, row 2 + 1 = 3; offsets come from the same tile
        board.base.grid_cel_look[4][1] = 7;
        board.base.grid_cel_offset[4][1] = [-3, 4];
        let grown = grave_item(GridItemState::GriditemStateNormal, 4, 1, 100);
        let draw = grave_stone_draw(&board, &grown, 80, 100).expect("a grown grave draws");

        // fully up: height position = 0, so the whole cel is visible
        assert_eq!(draw.grave_col, 2);
        assert_eq!(draw.grave_row, 3);
        assert_eq!(draw.visible_height, 100);
        assert_eq!(draw.extra_bottom_clip, 0);
        assert_eq!(draw.extra_top_clip, 0);
        assert_eq!(draw.visible_height_dirt, 100);
        assert_eq!(draw.stone_src(), [160, 300, 80, 100]);
        assert_eq!(draw.mound_src(), [160, 300, 80, 100]);
        assert_eq!(draw.x, board.grid_to_pixel_x(4) - 3 - 4);
        assert_eq!(draw.y, board.grid_to_pixel_y(4, 1) + 100 + 4 - 9);
        assert_eq!(draw.stone_xy(), (draw.x, draw.y - 100));
        assert_eq!(draw.mound_xy(), (draw.x, draw.y - 100));

        // halfway up: half the cel, bottom clipped by the curve
        let half = grave_item(GridItemState::GriditemStateNormal, 4, 1, 50);
        let draw = grave_stone_draw(&board, &half, 80, 100).expect("half grown");
        let height_position =
            pvz_core::curve::animate_curve(0, 100, 50, 1000, 0, PvzpCurves::CurveEaseInOut);
        assert_eq!(height_position, 500);
        assert_eq!(draw.visible_height, 50);
        assert_eq!(draw.extra_bottom_clip, 14);
        assert_eq!(draw.visible_height_dirt, 100);

        // the top row always uses cel row 1; the special state uses row 0
        let top = grave_item(GridItemState::GriditemStateGravestoneSpecial, 4, 0, 100);
        assert_eq!(
            grave_stone_draw(&board, &top, 80, 100).unwrap().grave_row,
            1
        );
        let special = grave_item(GridItemState::GriditemStateGravestoneSpecial, 4, 2, 100);
        assert_eq!(
            grave_stone_draw(&board, &special, 80, 100)
                .unwrap()
                .grave_row,
            0
        );
    }

    #[test]
    fn a_chewing_grave_buster_clips_the_stones_top() {
        // ref: GridItem.cpp:186-191 -- AnimateCurveFloat(400, 0, stateCountdown, 10, 40)
        let mut board = Board::new(
            BackgroundType::Background2Night,
            GameMode::GamemodeAdventure,
        );
        board.base.grid_cel_look[4][1] = 0; // col 0, row 2 + 0 = 2
        let mut buster = plant(SeedType::SeedGravebuster, 1, 4);
        buster.state = pvz_core::plant::PlantState::GravebusterEating;
        buster.state_countdown = 400;
        board.add_plant(buster).expect("plant slot");
        let grave = grave_item(
            pvz_core::enums::GridItemState::GriditemStateNormal,
            4,
            1,
            100,
        );
        let draw = grave_stone_draw(&board, &grave, 80, 100).unwrap();
        assert_eq!(draw.extra_top_clip, 10, "full countdown -> 10 px clip");
        assert_eq!(draw.stone_src(), [0, 200 + 10, 80, 100 - 10]);

        board.plants.get_at_mut(0).unwrap().state_countdown = 0;
        let draw = grave_stone_draw(&board, &grave, 80, 100).unwrap();
        assert_eq!(draw.extra_top_clip, 40, "countdown 0 -> 40 px clip");
    }

    #[test]
    fn a_chewing_grave_buster_sinks_into_its_grave() {
        // ref: Plant.cpp:2779-2782 -- UpdateReanim adds AnimateCurveFloat(
        // 400, 0, mStateCountdown, 0, 30) to the body's Y offset while the
        // buster is eating. That descent is the visible eating motion.
        let mut board = lawn_board();
        let mut buster = plant(SeedType::SeedGravebuster, 1, 4);
        buster.state = pvz_core::plant::PlantState::GravebusterEating;
        buster.state_countdown = 400;
        board.add_plant(buster).expect("slot");
        let items = collect_render_items(&board, &RenderFacts::default());
        let item = items
            .iter()
            .find(|i| i.kind == RenderItemKind::Plant)
            .unwrap();
        let start = placement_for(&board, item, 0).expect("placement");
        board.plants.get_at_mut(0).unwrap().state_countdown = 200;
        let middle = placement_for(&board, item, 0).expect("placement");
        board.plants.get_at_mut(0).unwrap().state_countdown = 0;
        let end = placement_for(&board, item, 0).expect("placement");
        assert_eq!(middle.y - start.y, 15.0, "halfway down the 30 px sink");
        assert_eq!(end.y - start.y, 30.0, "fully sunk when the countdown ends");

        // a landing buster has not started the descent yet
        board.plants.get_at_mut(0).unwrap().state = pvz_core::plant::PlantState::GravebusterLanding;
        let landing = placement_for(&board, item, 0).expect("placement");
        assert_eq!(landing.y, start.y, "only GravebusterEating sinks");
    }

    #[test]
    fn a_dolphin_rider_clips_to_its_pool_phase() {
        use pvz_core::enums::ZombieHeight;
        use pvz_core::enums::ZombiePhase::*;
        let mut z = zombie(2, 400.0);
        z.zombie_type = ZombieType::ZombieDolphinRider;
        z.in_pool = true;
        z.zombie_phase = PhaseDolphinRiding;
        let pos = zombie_draw_pos(&z);
        assert_eq!(pos.image_offset_x, 70.0, "mount offset compensates mPosX -= 70");
        assert_eq!(pos.clip_height, -10.0);

        z.zombie_height = ZombieHeight::HeightDraggedUnder;
        assert_eq!(zombie_draw_pos(&z).clip_height, -15.0);

        // ref: 6026-6038 -- into the pool: the clip follows the jump-in time
        z = zombie(2, 400.0);
        z.zombie_type = ZombieType::ZombieDolphinRider;
        z.zombie_phase = PhaseDolphinIntoPool;
        z.phase_counter = pvz_core::gameplay::DOLPHIN_INTO_POOL_TICKS - 158;
        assert_eq!(zombie_draw_pos(&z).clip_height, 0.0);
        z.phase_counter = pvz_core::gameplay::DOLPHIN_INTO_POOL_TICKS - 211;
        assert_eq!(zombie_draw_pos(&z).clip_height, -10.0);

        // ref: 6052-6065 -- in the jump the image slides with the altitude
        z = zombie(2, 400.0);
        z.zombie_type = ZombieType::ZombieDolphinRider;
        z.in_pool = true;
        z.zombie_phase = PhaseDolphinInJump;
        z.altitude = 4.0;
        z.phase_counter = pvz_core::gameplay::DOLPHIN_JUMP_TICKS;
        let pos = zombie_draw_pos(&z);
        assert_eq!(pos.image_offset_x, 74.0);
        assert_eq!(pos.clip_height, -14.0);
        z.phase_counter = pvz_core::gameplay::DOLPHIN_JUMP_TICKS - 115;
        assert_eq!(zombie_draw_pos(&z).clip_height, -13.0, "mid-jump clears the water");

        // ref: 6066-6078 -- walking in the pool after the landing
        z.zombie_phase = PhaseDolphinWalkingInPool;
        z.altitude = 0.0;
        let pos = zombie_draw_pos(&z);
        assert_eq!(pos.image_offset_y, 50.0);
        z.zombie_height = ZombieHeight::HeightDraggedUnder;
        assert_eq!(zombie_draw_pos(&z).clip_height, 36.0);
        z.zombie_phase = PhaseZombieDying;
        assert_eq!(zombie_draw_pos(&z).clip_height, 44.0);

        // ref: 6079-6086 -- climbing out at either end
        z.in_pool = true;
        z.altitude = -40.0;
        z.zombie_height = ZombieHeight::HeightOutOfPool;
        z.zombie_phase = PhaseDolphinWalkingWithoutDolphin;
        assert_eq!(zombie_draw_pos(&z).clip_height, 40.0);
        z.zombie_phase = PhaseDolphinWalking;
        assert_eq!(zombie_draw_pos(&z).clip_height, 40.0);
    }

    #[test]
    fn the_dolphin_rider_body_drops_50_px_while_walking_in_the_pool() {
        // ref: GetDrawPos (Zombie.cpp:6066-6078) -- the +50 image y after the
        // vault jump has to reach UpdateReanim's anOffsetY (5306 / 5358), or
        // the rider keeps walking 50 px above the water in mid-air.
        use pvz_core::enums::ZombiePhase::*;
        let mut z = zombie(2, 400.0);
        z.zombie_type = ZombieType::ZombieDolphinRider;
        z.in_pool = true;
        z.zombie_phase = PhaseDolphinWalking;
        let before_jump = zombie_body_y_offset(&z);
        z.zombie_phase = PhaseDolphinWalkingInPool;
        assert_eq!(zombie_body_y_offset(&z) - before_jump, 50.0);
        // the dying rider in the pool keeps the same offset
        z.zombie_phase = PhaseZombieDying;
        assert_eq!(zombie_body_y_offset(&z) - before_jump, 50.0);
    }

    #[test]
    fn a_snorkel_clips_to_the_water_line() {
        use pvz_core::enums::ZombiePhase::*;
        let mut z = zombie(2, 400.0);
        z.zombie_type = ZombieType::ZombieSnorkel;
        z.zombie_phase = PhaseSnorkelIntoPool;
        z.phase_counter = pvz_core::gameplay::SNORKEL_INTO_POOL_TICKS - 94;
        assert_eq!(zombie_draw_pos(&z).clip_height, CLIP_HEIGHT_OFF);
        z.phase_counter = pvz_core::gameplay::SNORKEL_INTO_POOL_TICKS - 95;
        assert_eq!(zombie_draw_pos(&z).clip_height, -10.0);

        // ref: 6101-6105 -- in the pool the clip scales with the body
        z = zombie(2, 400.0);
        z.zombie_type = ZombieType::ZombieSnorkel;
        z.in_pool = true;
        z.altitude = -40.0;
        z.scale_zombie = 1.0;
        assert_eq!(zombie_draw_pos(&z).clip_height, 35.0);
        z.scale_zombie = 0.5;
        assert_eq!(zombie_draw_pos(&z).clip_height, 45.0);

        // ref: 6107-6117 -- the ordinary ducky-tube body in the water
        let mut z = zombie(2, 400.0);
        z.in_pool = true;
        z.altitude = -40.0;
        assert_eq!(zombie_draw_pos(&z).clip_height, 33.0);
        z.is_eating = true;
        assert_eq!(zombie_draw_pos(&z).clip_height, 40.0);
    }

    #[test]
    fn a_pool_zombie_casts_no_ground_shadow() {
        // ref: HasShadow 9330-9331
        let mut z = zombie(2, 400.0);
        z.in_pool = true;
        assert!(!zombie_has_shadow(&z));
    }
}
