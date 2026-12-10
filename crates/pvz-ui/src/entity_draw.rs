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
//! * the particle/reanimation holders and the cursor preview are not modelled
//!   yet; their item kinds exist so the table stays complete, but nothing emits
//!   them today.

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
        if board.game_mode == GameMode::GamemodeChallengeZenGarden {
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
    use pvz_core::enums::ZombieType::*;
    !matches!(
        zombie.zombie_type,
        ZombieDigger | ZombieBungee | ZombieBoss | ZombieCatapult
    ) && !(zombie.zombie_type == ZombieBalloon && zombie.altitude > 0.0)
}

/// ref: `Board::GetIceZPos` (Board.cpp) — the ice sheet for a row.
fn ice_z_pos(board: &Board, row: i32) -> i32 {
    if board.stage.has_roof() && row == 2 {
        return Board::make_render_order(RenderLayer::RenderLayerTop, row, -100);
    }
    Board::make_render_order(RenderLayer::RenderLayerLawn, row, 2)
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
    if seed == SeedFlowerpot {
        offset += 26.0;
    } else if seed == SeedLilypad {
        offset += 25.0;
    } else if seed == SeedStarfruit {
        offset += 10.0;
    } else if seed == SeedTanglekelp {
        offset += 24.0;
    } else if seed == SeedSeashroom {
        offset += 28.0;
    } else if seed == SeedInstantCoffee {
        offset -= 20.0;
    } else if seed == SeedCactus {
        return offset;
    } else if seed == SeedPumpkinshell {
        offset += 15.0;
    } else if seed == SeedPuffshroom {
        offset += 5.0;
    } else if seed == SeedScaredyshroom {
        offset -= 14.0;
    } else if seed == SeedGravebuster {
        offset -= 40.0;
    } else if seed == SeedSpikeweed || seed == SeedSpikerock {
        // ref: 3630-3667 -- the spiky plants sit on the lawn's front edge
        let bottom_row = if board.stage.has_6_rows() { 5 } else { 4 };
        if seed == SeedSpikerock {
            offset += 6.0;
        }
        if in_flower_pot && board.game_mode != GameMode::GamemodeChallengeZenGarden {
            offset += 5.0;
        } else if board.stage.has_roof() {
            offset += 15.0;
        } else if board.is_pool_square(col, row) {
            // no adjustment
        } else if row == bottom_row && col >= 7 && board.stage.has_6_rows() {
            offset += 1.0;
        } else if row == bottom_row && col < 7 {
            offset += 12.0;
        } else {
            offset += 15.0;
        }
    }

    offset
}

/// ref: `PlantFlowerPotHeightOffset` (Plant.cpp:3485-3535) — the extra nudge a
/// plant gets when it sits in a flower pot. Only the seed-specific deltas the
/// C++ applies before its early `return` are reproduced.
fn plant_flower_pot_height_offset(seed: pvz_core::enums::SeedType, pot_scale: f32) -> f32 {
    use pvz_core::enums::SeedType::*;
    let mut offset = -5.0 * pot_scale;
    match seed {
        SeedChomper | SeedPlantern => offset -= 5.0,
        SeedScaredyshroom => offset += 5.0,
        _ => {}
    }
    offset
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

/// The extra animation layers a plant's body needs on top of itself.
///
/// // ref: `Plant::PlantInitialize` (Plant.cpp:219-287) -- the pea family spawns
/// a second reanimation playing `anim_head_idle` and attaches it to the body's
/// `anim_stem` (or `anim_idle`); the split pea adds `anim_splitpea_idle`, the
/// threepeater three heads. The port draws each layer as its own pass over a
/// clone of the body reanimation, which is what `AttachToAnotherReanimation`
/// amounts to when there is no attachment graph.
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
    /// Extra animation layers drawn on top of the body at the same position.
    ///
    /// // ref: `Plant::PlantInitialize` (Plant.cpp:219-287) -- a peashooter's
    /// head is a *second* reanimation playing `anim_head_idle`, attached to the
    /// body's `anim_stem`; the split pea and threepeater add more. The port has
    /// no attachment graph, so the layer name rides here and the renderer
    /// plays it on a clone of the body at the same transform.
    pub extra_layers: &'static [&'static str],
}

/// Resolve one render item into a draw placement.
///
/// Returns `None` for the items the port does not draw yet (particles,
/// cursor preview, UI pseudo-items) so the caller can skip them cleanly.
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
            let offset = plant_draw_height_offset(
                board,
                plant.seed_type,
                plant.plant_col,
                plant.row,
                false,
                main_counter,
            );
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x: plant.x as f32,
                y: plant.y as f32 + offset,
                reanim_z_offset: 1,
                // ref: Plant.cpp:219-287 -- the pea family's head is a second
                // animation layer, and the split pea / threepeater add more
                extra_layers: plant_head_layers(plant.seed_type),
            })
        }
        RenderItemKind::Zombie => {
            let zombie = board.zombies.get_at(item.index)?;
            let reanim = rd::zombie_reanim(zombie.zombie_type);
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x: zombie.pos_x,
                y: zombie.pos_y,
                reanim_z_offset: 0,
                extra_layers: &[],
            })
        }
        RenderItemKind::Coin => {
            let coin = board.coins.get_at(item.index)?;
            let reanim = rd::coin_reanim(coin.coin_type);
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x: coin.pos_x,
                y: coin.pos_y,
                reanim_z_offset: 0,
                extra_layers: &[],
            })
        }
        RenderItemKind::Mower => {
            let mower = board.lawn_mowers.get_at(item.index)?;
            let reanim = rd::mower_reanim(mower.mower_type);
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                // ref: LawnMower.cpp:63 -- the body reanim sits 18 px down
                x: mower.pos_x,
                y: mower.pos_y + 18.0,
                reanim_z_offset: 0,
                extra_layers: &[],
            })
        }
        RenderItemKind::Projectile => {
            let projectile = board.projectiles.get_at(item.index)?;
            let reanim = rd::projectile_reanim(projectile.projectile_type);
            Some(EntityPlacement {
                reanim: rd::reanim_file(reanim),
                x: projectile.pos_x,
                y: projectile.pos_y,
                reanim_z_offset: 0,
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
                extra_layers: &[],
            })
        }
        _ => None,
    }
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
            render_order: Board::zombie_render_order(row, 4),
            width: 40,
            height: 80,
            zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
            zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
            from_wave: 0,
            zombie_age: 0,
            anim_ticks_per_frame: 12,
            dropped_loot: false,
            zombie_fade: -1,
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
        // ref: LawnMower.cpp:63 -- the body reanim sits 18 px down
        assert_eq!(place.y, 121.0);
    }
}
