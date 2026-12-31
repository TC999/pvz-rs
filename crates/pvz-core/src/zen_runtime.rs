// SPDX-License-Identifier: LGPL-3.0-or-later
//! Zen-garden runtime: glues the headless behaviour core in
//! [`crate::zen_garden`] onto a live [`Board`].
//!
//! The C++ `ZenGarden` object owns a pointer to the board and reaches into
//! `mBoard->mPlants` / `mBoard->mGridItems` / `mApp->mPlayerInfo` directly.
//! This port keeps the same split the rest of the core uses: the profile
//! half (potted plants, purchases, snail flags) is copied into
//! [`ZenRuntime`] when the garden opens and copied back when it closes, and
//! the placed entities live in the ordinary board arrays (`Board::plants`
//! for the potted plants, `ZenRuntime::grid_items` for the zen tools and
//! Stinky).
//!
//! ref: ZenGarden.cpp (the whole file) and the zen branches of Board.cpp.

use crate::board::Board;
use crate::enums::{
    BackgroundType, CoinType, GameMode, GardenType, GridItemState, GridItemType, RenderLayer,
    SeedType, StoreItem, TutorialState,
};
use crate::grid_item::GridItem;
use crate::plant::Plant;
use crate::save::player::{PlayerInfo, PottedPlant, PURCHASE_COUNT, PURCHASE_COUNT_OFFSET};
use crate::zen_garden::{
    self, StinkyCoin, StinkySpot, ZenClock, ZenEvent, ZenGrids, ZenPlaced, ZenSession, ZenTool,
};

/// The state `ZenGarden` keeps between ticks, plus the profile copy it reads
/// through `mApp->mPlayerInfo`.
#[derive(Debug, Clone)]
pub struct ZenRuntime {
    /// ref: ZenGarden::mGardenType (ZenGarden.cpp:108) -- the main garden is the
    /// greenhouse; the mushroom garden and the aquarium are store unlocks.
    pub garden_type: GardenType,
    /// the placed plant entities as the care logic sees them (the C++ Plant
    /// fields mPottedPlantIndex / mX / mY / mState / ... read through
    /// mBoard->mPlants)
    pub placed: Vec<ZenPlaced>,
    /// ref: mApp->mPlayerInfo->mPottedPlant[] copy
    pub plants: Vec<PottedPlant>,
    /// ref: mPlayerInfo->mPurchases[] copy
    pub purchases: [u32; PURCHASE_COUNT],
    /// ref: mPlayerInfo->mHasSeenStinky
    pub has_seen_stinky: bool,
    /// ref: mPlayerInfo->mHasWokenStinky
    pub has_woken_stinky: bool,
    /// ref: mPlayerInfo->mLastStinkyChocolateTime
    pub last_stinky_chocolate_time: u32,
    /// ref: mPlayerInfo->mStinkyPosX/Y (stored as float, rounded on save)
    pub stinky_pos_x: f32,
    pub stinky_pos_y: f32,
    /// the zen tool + Stinky GridItems (C++ keeps them in mBoard->mGridItems)
    pub grid_items: Vec<GridItem>,
    /// ref: mBoard->mCursorObject->mCursorType (the zen subset)
    pub cursor_tool: ZenTool,
    /// ref: the cached clock ZenGardenUpdate refreshes every tick
    pub clock: ZenClock,
    /// ref: mApp->mCrazyDaveMessageIndex mirror (the app owns the dialog)
    pub dave_message_index: i32,
    /// set by `advance_crazy_dave_text`: the shell advances its Dave dialog
    pub dave_advance_requested: bool,
    /// advice lines the logic raised (the shell turns them into messages)
    pub pending_advice: Vec<&'static str>,
    /// ref: mBoard->mHighlighted -- the plant the held tool targets
    pub highlighted_plant: Option<usize>,
    /// the board-local pointer the shell last reported (C++ mLastMouseX - mX)
    pub mouse_x: i32,
    pub mouse_y: i32,
    /// set by the shell while the store dialog is up (ZenGardenUpdate 1745)
    pub store_open: bool,
    /// the placed plant a glove / cursor is carrying (C++ mGlovePlantID)
    pub glove_plant: Option<usize>,
    /// the pending sale confirmation (C++ DIALOG_ZEN_SELL)
    pub pending_sale: Option<zen_garden::PendingSale>,
}

impl Default for ZenRuntime {
    fn default() -> Self {
        Self {
            garden_type: GardenType::GardenMain,
            placed: Vec::new(),
            plants: Vec::new(),
            purchases: [0; PURCHASE_COUNT],
            has_seen_stinky: false,
            has_woken_stinky: false,
            last_stinky_chocolate_time: 0,
            stinky_pos_x: 0.0,
            stinky_pos_y: 0.0,
            grid_items: Vec::new(),
            cursor_tool: ZenTool::Normal,
            clock: ZenClock::default(),
            dave_message_index: -1,
            dave_advance_requested: false,
            pending_advice: Vec::new(),
            highlighted_plant: None,
            mouse_x: 0,
            mouse_y: 0,
            store_open: false,
            glove_plant: None,
            pending_sale: None,
        }
    }
}

impl ZenRuntime {
    /// Copy the profile half in when the garden opens (C++ reads it live).
    pub fn load_from_player(&mut self, player: &PlayerInfo) {
        self.plants = player.potted_plants.clone();
        self.purchases = player.purchases;
        self.has_seen_stinky = player.has_seen_stinky != 0;
        self.has_woken_stinky = player.has_woken_stinky != 0;
        self.last_stinky_chocolate_time = player.last_stinky_chocolate_time;
        self.stinky_pos_x = player.stinky_pos_x as f32;
        self.stinky_pos_y = player.stinky_pos_y as f32;
    }

    /// Copy the profile half back when the garden closes.
    pub fn save_to_player(&self, player: &mut PlayerInfo) {
        player.potted_plants = self.plants.clone();
        player.purchases = self.purchases;
        player.has_seen_stinky = if self.has_seen_stinky { 1 } else { 0 };
        player.has_woken_stinky = if self.has_woken_stinky { 1 } else { 0 };
        player.last_stinky_chocolate_time = self.last_stinky_chocolate_time;
        player.stinky_pos_x = self.stinky_pos_x.round() as i32;
        player.stinky_pos_y = self.stinky_pos_y.round() as i32;
    }
}

impl ZenSession for Board {
    fn tutorial_state(&self) -> u32 {
        self.base.tutorial_state as u32
    }
    fn set_tutorial_state(&mut self, state: u32) {
        self.base.tutorial_state =
            TutorialState::try_from(state as i32).unwrap_or(TutorialState::TutorialOff);
    }
    fn placed(&self) -> &[ZenPlaced] {
        &self.zen.placed
    }
    fn placed_mut(&mut self) -> &mut Vec<ZenPlaced> {
        &mut self.zen.placed
    }
    fn purchase(&self, item: StoreItem) -> u32 {
        self.zen
            .purchases
            .get(item as usize)
            .copied()
            .unwrap_or(0)
    }
    fn set_purchase(&mut self, item: StoreItem, value: u32) {
        if let Some(slot) = self.zen.purchases.get_mut(item as usize) {
            *slot = value;
        }
    }
    fn plants(&self) -> &[PottedPlant] {
        &self.zen.plants
    }
    fn plants_mut(&mut self) -> &mut Vec<PottedPlant> {
        &mut self.zen.plants
    }
    fn rng(&mut self) -> &mut crate::rng::MTRand {
        &mut self.rand
    }
    fn last_stinky_chocolate_time(&self) -> u32 {
        self.zen.last_stinky_chocolate_time
    }
    fn set_last_stinky_chocolate_time(&mut self, value: u32) {
        self.zen.last_stinky_chocolate_time = value;
    }
    fn set_has_woken_stinky(&mut self) {
        self.zen.has_woken_stinky = true;
    }
    fn set_has_seen_stinky(&mut self) {
        self.zen.has_seen_stinky = true;
    }
    fn set_stinky_pos(&mut self, x: f32, y: f32) {
        self.zen.stinky_pos_x = x;
        self.zen.stinky_pos_y = y;
    }
    fn crazy_dave_message_index(&self) -> i32 {
        self.zen.dave_message_index
    }
    fn advance_crazy_dave_text(&mut self) -> bool {
        // ref: mApp->AdvanceCrazyDaveText() -- the app owns the dialog; flag
        // the request and let the shell advance and write the index back
        self.zen.dave_advance_requested = true;
        true
    }
    fn crazy_dave_leave(&mut self) {
        self.zen.dave_message_index = -1;
    }
    fn crazy_dave_talk(&mut self, message_index: i32) {
        self.zen.dave_message_index = message_index;
    }
    fn add_coins(&mut self, amount: i32) {
        // ref: mPlayerInfo->AddCoins -- drained into the profile by the shell
        self.pending_player_coins += amount;
    }
    fn garden_type(&self) -> GardenType {
        self.zen.garden_type
    }
    fn background(&self) -> BackgroundType {
        self.base.background
    }
    fn game_mode(&self) -> GameMode {
        self.game_mode
    }
    fn display_advice(&mut self, key: &str) {
        // C++ DisplayAdvice takes a "[KEY]" marker; the behaviour core passes
        // the bare name, so bracket it here for the view layer
        let key: &'static str = match key {
            "ADVICE_ZEN_GARDEN_CONTINUE_ADVENTURE" => "[ADVICE_ZEN_GARDEN_CONTINUE_ADVENTURE]",
            "ADVICE_ZEN_GARDEN_NEED_MORE_FERTILIZER" => "[ADVICE_ZEN_GARDEN_NEED_MORE_FERTILIZER]",
            "ADVICE_ZEN_GARDEN_VISIT_STORE" => "[ADVICE_ZEN_GARDEN_VISIT_STORE]",
            "ADVICE_ZEN_GARDEN_PICK_UP_WATER" => "[ADVICE_ZEN_GARDEN_PICK_UP_WATER]",
            _ => return,
        };
        self.zen.pending_advice.push(key);
    }
    fn stinky_pos(&self) -> (f32, f32) {
        (self.zen.stinky_pos_x, self.zen.stinky_pos_y)
    }
    fn has_seen_stinky(&self) -> bool {
        self.zen.has_seen_stinky
    }
    fn has_woken_stinky(&self) -> bool {
        self.zen.has_woken_stinky
    }
    fn crazy_dave_talking(&self) -> bool {
        self.zen.dave_message_index != -1
    }
    fn dropped_present_count(&self) -> Option<i32> {
        // ref: IsZenGardenFull (323-328) -- the dropped presents on the board
        let count = self
            .coins
            .iter()
            .filter(|(_, c)| {
                !c.dead
                    && matches!(
                        c.coin_type,
                        CoinType::CoinAwardPresent | CoinType::CoinPresentPlant
                    )
            })
            .count();
        Some(count as i32)
    }
    fn stage_is_night(&self) -> bool {
        // ref: StageIsNight (Board.cpp:8624-8632)
        self.stage.is_night
    }
    fn add_happy_effect(&mut self, placed_index: usize) {
        add_zen_happy_effect(self, placed_index);
    }
    fn remove_happy_effect(&mut self, placed_index: usize) {
        remove_zen_happy_effect(self, placed_index);
    }
}

impl ZenGrids for Board {
    fn challenge_state(&self) -> crate::enums::ChallengeState {
        self.challenge.challenge_state
    }
    fn set_challenge_state(&mut self, state: crate::enums::ChallengeState) {
        self.challenge.challenge_state = state;
    }
    fn challenge_state_counter(&self) -> i32 {
        self.challenge.challenge_state_counter
    }
    fn set_challenge_state_counter(&mut self, counter: i32) {
        self.challenge.challenge_state_counter = counter;
    }
    fn grid_items(&self) -> &[GridItem] {
        &self.zen.grid_items
    }
    fn grid_items_mut(&mut self) -> &mut Vec<GridItem> {
        &mut self.zen.grid_items
    }
    fn in_gold_can_range(&self, x: i32, y: i32, placed_index: usize) -> bool {
        // ref: Board::IsPlantInGoldWateringCanRange (3050-3059)
        let Some(placed) = self.zen.placed.get(placed_index) else {
            return false;
        };
        let cx = placed.pixel_x + 40;
        let cy = placed.pixel_y + 40;
        cx >= x - 70 && cx < x + 90 && cy >= y - 80 && cy < y + 80
    }
    fn tool_hit_test(&self, x: i32, y: i32) -> Option<usize> {
        // ref: Board::ToolHitTest -> MouseHitTestPlant -> GetPlantRect
        self.zen.placed.iter().enumerate().rev().find_map(|(i, p)| {
            let rect = crate::rect::Rect::new(p.pixel_x + 10, p.pixel_y, 60, 80);
            rect.contains(x, y).then_some(i)
        })
    }
    fn highlighted_plant(&self) -> Option<usize> {
        self.zen.highlighted_plant
    }
    fn play_foley(&mut self, foley: &str) {
        let id: &'static str = match foley {
            "WATERING" => "FOLEY_WATERING",
            "FERTILIZER" => "FOLEY_FERTILIZER",
            "BUGSPRAY" => "FOLEY_BUGSPRAY",
            "PHONOGRAPH" => "FOLEY_PHONOGRAPH",
            "WAKEUP" => "FOLEY_WAKEUP",
            "DROP" => "FOLEY_DROP",
            _ => return,
        };
        self.pending_sounds.push(id);
    }
    fn play_sample(&mut self, sample: &str) {
        let id: &'static str = match sample {
            "TAP" => "SOUND_TAP",
            "MINDCONTROLLED" => "SOUND_MINDCONTROLLED",
            _ => return,
        };
        self.pending_sounds.push(id);
    }
    fn clear_cursor(&mut self) {
        self.zen.cursor_tool = ZenTool::Normal;
        self.zen.highlighted_plant = None;
    }
    fn cursor_tool(&self) -> ZenTool {
        // ref: ZenGarden.cpp 960-970 -- the can is the same cursor; the tool
        // item it spawns upgrades to the gold can when that is owned
        match self.zen.cursor_tool {
            ZenTool::WateringCan
                if self.purchase(StoreItem::StoreItemGoldWateringcan) != 0 =>
            {
                ZenTool::GoldWateringCan
            }
            tool => tool,
        }
    }
    fn stinky_coins(&self) -> Vec<StinkyCoin> {
        // ref: StinkyUpdate 1608 -- the board's live coins in array order
        self.coins
            .iter()
            .filter(|(_, c)| !c.dead)
            .map(|(_, c)| StinkyCoin {
                pos_x: c.pos_x,
                pos_y: c.pos_y,
                ground_y: c.ground_y as f32,
                is_being_collected: c.is_being_collected,
                is_gold: c.coin_type == CoinType::CoinGold,
                is_diamond: c.coin_type == CoinType::CoinDiamond,
                disappear_counter: c.disappear_counter,
            })
            .collect()
    }
    fn stinky_spots(&self) -> Vec<StinkySpot> {
        // ref: StinkyPickGoal 1385 -- the special grid spots, weight 2000
        // when a plant sits there
        zen_garden::special_grid_placements(self.base.background)
            .iter()
            .map(|g| StinkySpot {
                pixel_x: g.pixel_x,
                pixel_y: g.pixel_y,
                has_plant: self
                    .zen
                    .placed
                    .iter()
                    .any(|p| p.grid_x == g.grid_x && p.grid_y == g.grid_y),
            })
            .collect()
    }
    fn collect_coin(&mut self, coin_index: usize) {
        // ref: StinkyUpdate 1614-1616 -> Coin::Collect
        let Some(slot_index) = self
            .coins
            .iter()
            .filter(|(_, c)| !c.dead)
            .nth(coin_index)
            .map(|(id, _)| id.index())
        else {
            return;
        };
        let mut is_money = false;
        if let Some(coin) = self.coins.get_at_mut(slot_index as u32) {
            if coin.dead || coin.is_being_collected {
                return;
            }
            coin.is_being_collected = true;
            coin.collect_x = coin.pos_x;
            coin.collect_y = coin.pos_y;
            coin.fade_count = 0;
            is_money = coin.is_money();
        }
        if is_money {
            self.show_coin_bank(1000);
        }
    }
}

// =====================================================================
// Zen potted-plant view state (C++ mutates the Plant entity itself)
// =====================================================================

/// The live Plant entity a placed record stands for: the one whose
/// mPottedPlantIndex points back at the profile record.
fn placed_plant_slot(board: &Board, potted_index: usize) -> Option<u32> {
    board.plants.iter().find_map(|(id, p)| {
        (!p.dead && p.potted_plant_index == potted_index as i32).then_some(id.index())
    })
}

/// The flower pot under a placed record: ref GetTopPlantAt(col, row,
/// TOPPLANT_ONLY_UNDER_PLANT) -- the SeedFlowerpot entity in the same cell.
fn placed_pot_slot(board: &Board, placed: &zen_garden::ZenPlaced) -> Option<u32> {
    board.plants.iter().find_map(|(id, p)| {
        (!p.dead
            && p.seed_type == SeedType::SeedFlowerpot
            && p.potted_plant_index == -1
            && p.plant_col == placed.grid_x
            && p.row == placed.grid_y)
            .then_some(id.index())
    })
}

/// ref: ZenGarden::AddHappyEffect (739-754) -- the glow particle hangs off
/// the pot (the top plant under the potted plant), or the plant when it has
/// no pot. Potted aquatic plants use the water glow, everything else the
/// potted glow, and a bare plant the zen glow.
fn add_zen_happy_effect(board: &mut Board, placed_index: usize) {
    let Some(placed) = board.zen.placed.get(placed_index).cloned() else {
        return;
    };
    let Some(potted) = board.zen.plants.get(placed.potted_index) else {
        return;
    };
    let entity_seed = if potted.plant_age == crate::enums::PottedPlantAge::PlantageSprout {
        SeedType::SeedSprout
    } else {
        potted.seed_type
    };
    let aquatic = crate::plant_table::is_aquatic(entity_seed);
    if let Some(pot_slot) = placed_pot_slot(board, &placed) {
        let Some(pot) = board.plants.get_at(pot_slot).cloned() else {
            return;
        };
        let (offset_y, effect) = if aquatic {
            (
                61.0,
                crate::enums::ParticleEffect::ParticlePottedWaterPlantGlow,
            )
        } else {
            (63.0, crate::enums::ParticleEffect::ParticlePottedPlantGlow)
        };
        board.add_attached_particle(
            Board::plant_attachment_id(pot_slot as usize),
            effect,
            (pot.x + 40) as f32,
            pot.y as f32 + offset_y,
            pot.render_order - 1,
        );
    } else if let Some(slot) = placed_plant_slot(board, placed.potted_index) {
        let Some(plant) = board.plants.get_at(slot).cloned() else {
            return;
        };
        board.add_attached_particle(
            Board::plant_attachment_id(slot as usize),
            crate::enums::ParticleEffect::ParticlePottedZenGlow,
            (plant.x + 40) as f32,
            (plant.y + 60) as f32,
            plant.render_order - 1,
        );
    }
}

/// ref: ZenGarden::RemoveHappyEffect (756-772) -- ParticleTryToGet(owner's
/// mParticleID)->ParticleSystemDie(). The port knows the three glow effects
/// the garden may have attached to that owner and detaches all of them.
fn remove_zen_happy_effect(board: &mut Board, placed_index: usize) {
    let Some(placed) = board.zen.placed.get(placed_index).cloned() else {
        return;
    };
    let slot = placed_pot_slot(board, &placed)
        .or_else(|| placed_plant_slot(board, placed.potted_index));
    let Some(slot) = slot else {
        return;
    };
    let attachment = Board::plant_attachment_id(slot as usize);
    for effect in [
        crate::enums::ParticleEffect::ParticlePottedPlantGlow,
        crate::enums::ParticleEffect::ParticlePottedWaterPlantGlow,
        crate::enums::ParticleEffect::ParticlePottedZenGlow,
    ] {
        board.detach_particle_type(attachment, effect);
    }
}

/// Copy the care state the headless machine keeps on `ZenPlaced` onto the
/// live Plant entities the view reads. The C++ mutates the single Plant in
/// place, so mState / mStateCountdown / mLaunchCounter / mIsAsleep and the
/// animation rate have to reach the entity; without this every potted plant
/// stayed on its initial STATE_NOTREADY and the view never saw the zen
/// states, the happy glow or the chocolate rate.
pub fn sync_zen_plants(board: &mut Board) {
    let placed_list = board.zen.placed.clone();
    for placed in &placed_list {
        let potted_index = placed.potted_index;
        let plant_slots: Vec<u32> = board
            .plants
            .iter()
            .filter(|(_, p)| !p.dead && p.potted_plant_index == potted_index as i32)
            .map(|(id, _)| id.index())
            .collect();
        for slot in plant_slots {
            if let Some(plant) = board.plants.get_at_mut(slot) {
                plant.state = placed.state;
                plant.state_countdown = placed.state_countdown;
                plant.launch_counter = placed.launch_counter;
                plant.is_asleep = placed.is_asleep;
                plant.zen_anim_rate = placed.anim_rate;
            }
        }
        // ref: UpdatePlantEffectState 708-722 -- the pot's top stays dark
        // unless the plant is watered / needy / happy.
        let dark = matches!(
            placed.state,
            crate::plant::PlantState::ZenGardenWatered
                | crate::plant::PlantState::ZenGardenNeedy
                | crate::plant::PlantState::ZenGardenHappy
        );
        if let Some(pot_slot) = placed_pot_slot(board, placed) {
            if let Some(pot) = board.plants.get_at_mut(pot_slot) {
                pot.zen_pot_top_dark = dark;
            }
        }
    }
}

// =====================================================================
// Init / placement
// =====================================================================

/// ref: PlacePottedPlant (201-268) -- pair the profile record with a live
/// Plant entity (plus its flower pot where the garden needs one).
pub fn place_potted_plant(board: &mut Board, potted_index: usize) -> Option<usize> {
    let potted = *board.zen.plants.get(potted_index)?;
    let garden_type = board.zen.garden_type;
    let background = board.base.background;
    let mut seed = potted.seed_type;
    if potted.plant_age == crate::enums::PottedPlantAge::PlantageSprout {
        seed = SeedType::SeedSprout;
    }
    let aquatic = crate::plant_table::is_aquatic(seed);
    let need_pot = !(garden_type == GardenType::GardenMushroom && !aquatic
        || garden_type == GardenType::GardenAquarium);
    let pixel_x = zen_garden::grid_to_pixel_x(background, potted.x, potted.y);
    let pixel_y = zen_garden::grid_to_pixel_y(background, potted.x, potted.y);
    let clock = board.zen.clock;
    if need_pot {
        // ref: 222-235 -- the pot itself is a flowerpot Plant under the plant
        let mut pot = Plant::new(SeedType::SeedFlowerpot, potted.y, potted.x, pixel_x, pixel_y);
        pot.render_order = Board::make_render_order(RenderLayer::RenderLayerPlant, 0, pot.y);
        pot.state_countdown = 0;
        // ref: Plant::PlantInitialize (494-500) -- the potted plant placed on
        // top of the pot freezes the pot's body animation (mAnimRate = 0)
        pot.pot_anim_frozen = true;
        let _ = board.add_plant(pot);
    }
    let mut plant = Plant::new(seed, potted.y, potted.x, pixel_x, pixel_y);
    plant.potted_plant_index = potted_index as i32;
    plant.render_order = Board::make_render_order(RenderLayer::RenderLayerPlant, 0, plant.y + 1);
    plant.state_countdown = 0;
    let _ = board.add_plant(plant);
    let placed_index = board.zen.placed.len();
    board.zen.placed.push(ZenPlaced {
        potted_index,
        grid_x: potted.x,
        grid_y: potted.y,
        pixel_x,
        pixel_y,
        state: crate::plant::PlantState::Notready,
        state_countdown: 0,
        launch_counter: 0,
        // ref: PlantInitialize (Plant.cpp:186-187) -- a nocturnal plant starts
        // asleep on a daytime stage (the greenhouse); the garden's state
        // machine then reads the sleeping flag on its very first update.
        is_asleep: crate::plant_table::is_nocturnal(seed) && !board.stage.is_night,
        has_glow: false,
        anim_rate: 0.0,
    });
    zen_garden::place_launch_counter(board, placed_index, clock);
    zen_garden::update_plant_effect_state(board, placed_index, clock, garden_type);
    sync_zen_plants(board);
    Some(placed_index)
}

/// Drop the placed entity pair for `placed_index` (RemovePottedPlant 270-278
/// plus the bookkeeping the port keeps on the side).
pub fn remove_placed_plant(board: &mut Board, placed_index: usize) {
    if placed_index >= board.zen.placed.len() {
        return;
    }
    // ref: RemovePottedPlant (270-278) -- Die() kills the glow with the plant
    remove_zen_happy_effect(board, placed_index);
    let placed = board.zen.placed.remove(placed_index);
    let potted_index = placed.potted_index as i32;
    let doomed: Vec<crate::data_array::DataArrayId> = board
        .plants
        .iter()
        .filter(|(_, p)| {
            !p.dead
                && (p.potted_plant_index == potted_index
                    || (p.seed_type == SeedType::SeedFlowerpot
                        && p.plant_col == placed.grid_x
                        && p.row == placed.grid_y
                        && p.potted_plant_index == -1))
        })
        .map(|(id, _)| id)
        .collect();
    for id in doomed {
        if let Some(p) = board.plants.get_at_mut(id.index() as u32) {
            p.dead = true;
        }
    }
}

// =====================================================================
// Update
// =====================================================================

/// ref: ZenGardenUpdate (1743-1808) plus the event application on the board.
pub fn zen_board_update(board: &mut Board) {
    let clock = board.zen.clock;
    let garden_type = board.zen.garden_type;
    let store_open = board.zen.store_open;
    update_highlight(board);
    // ref: ZenToolUpdate 1725-1739 -- the C++ reads the tool reanim's loop
    // count; the port's item carries it in grid_item_counter, driven here
    // (one loop a second, the phonograph's two-loop check follows from it)
    if board.base.main_counter % 60 == 0 {
        for item in board.zen.grid_items.iter_mut() {
            if item.grid_item_type == GridItemType::GriditemZenTool {
                item.grid_item_counter += 1;
            }
        }
    }
    let mut events = Vec::new();
    zen_garden::zen_garden_update(board, clock, garden_type, store_open, &mut events);
    apply_zen_events(board, clock, events);
    sync_zen_plants(board);
}

/// ref: Board::UpdateCursor -> HighlightPlantsForMouse (3062-3095) and the
/// Stinky highlight (3136-3143).
pub fn update_highlight(board: &mut Board) {
    let tool = ZenGrids::cursor_tool(board);
    let (x, y) = (board.zen.mouse_x, board.zen.mouse_y);
    board.zen.highlighted_plant = if tool == ZenTool::GoldWateringCan {
        board
            .zen
            .placed
            .iter()
            .enumerate()
            .find_map(|(i, _)| ZenGrids::in_gold_can_range(board, x, y, i).then_some(i))
    } else if tool == ZenTool::WateringCan {
        // ref: MouseHitTestPlant 4071-4077 -- the can picks the first object
        // it can actually water
        board
            .tool_hit_test(x, y)
            .filter(|&i| plant_can_be_watered(board, i))
            .or_else(|| {
                board
                    .tool_hit_test(x - 30, y - 20)
                    .filter(|&i| plant_can_be_watered(board, i))
            })
    } else if matches!(
        tool,
        ZenTool::Fertilizer
            | ZenTool::BugSpray
            | ZenTool::Phonograph
            | ZenTool::Chocolate
            | ZenTool::MoneySign
            | ZenTool::Glove
            | ZenTool::WheelBarrow
    ) {
        board.tool_hit_test(x, y)
    } else {
        None
    };
    // ref: 3136-3143 -- the snail lights up only where the click would act on it
    let stinky_clickable = match tool {
        ZenTool::Chocolate => !zen_garden::should_stinky_be_awake(board, board.zen.clock),
        ZenTool::Normal => board.zen.grid_items.iter().any(|g| {
            g.grid_item_type == GridItemType::GriditemStinky
                && g.grid_item_state == GridItemState::GriditemStinkySleeping
        }),
        _ => false,
    };
    let over_stinky = stinky_clickable
        && board
            .zen
            .grid_items
            .iter()
            .find(|g| g.grid_item_type == GridItemType::GriditemStinky && !g.dead)
            .is_some_and(|g| {
                crate::rect::Rect::new(
                    (g.pos_x - 6.0) as i32,
                    (g.pos_y - 10.0) as i32,
                    84,
                    90,
                )
                .contains(x, y)
            });
    for g in board.zen.grid_items.iter_mut() {
        if g.grid_item_type == GridItemType::GriditemStinky {
            g.highlighted = over_stinky;
        }
    }
}

fn plant_can_be_watered(board: &Board, placed_index: usize) -> bool {
    let Some(placed) = board.zen.placed.get(placed_index) else {
        return false;
    };
    let Some(p) = board.zen.plants.get(placed.potted_index) else {
        return false;
    };
    zen_garden::get_plants_need(
        &zen_garden::NeedQuery {
            clock: board.zen.clock,
            garden_type: board.zen.garden_type,
            plants: &board.zen.plants,
        },
        p,
    ) == crate::enums::PottedPlantNeed::PlantneedWater
}

/// Apply a batch of [`ZenEvent`]s to the board (the shell's half of the split).
pub fn apply_zen_events(board: &mut Board, clock: ZenClock, events: Vec<ZenEvent>) {
    for event in events {
        match event {
            ZenEvent::FoleySpawnSun => board.pending_sounds.push("FOLEY_SPAWN_SUN"),
            ZenEvent::FoleyGrow => board.pending_sounds.push("FOLEY_PLANTGROW"),
            ZenEvent::FoleyPrize => board.pending_sounds.push("FOLEY_PRIZE"),
            ZenEvent::FoleyPlant => board.pending_sounds.push("FOLEY_PLANT"),
            ZenEvent::FoleyUseShovel => board.pending_sounds.push("FOLEY_USE_SHOVEL"),
            ZenEvent::GrowSound => board.pending_sounds.push("SOUND_LOADINGBAR_FLOWER"),
            ZenEvent::AddCoin {
                offset_x,
                coin,
                y,
            } => {
                // ref: mBoard->AddCoin(x, y, coin, COIN_MOTION_COIN)
                board.add_coin_at(offset_x, y, coin, crate::enums::CoinMotion::CoinMotionCoin);
            }
            ZenEvent::PlantingEffects { grid_x, grid_y } => {
                // ref: 402 DoPlantingEffects
                let seed = board
                    .zen
                    .placed
                    .iter()
                    .find(|p| p.grid_x == grid_x && p.grid_y == grid_y)
                    .and_then(|p| board.zen.plants.get(p.potted_index))
                    .map(|p| p.seed_type)
                    .unwrap_or(SeedType::SeedNone);
                crate::gameplay::do_planting_effects(board, grid_x, grid_y, seed);
            }
            ZenEvent::RespawnPlant { placed_index } => {
                // ref: 537-548 -- the SMALL growth re-pots: drop the old entity
                // pair and place the record again with the new age
                if placed_index < board.zen.placed.len() {
                    let potted_index = board.zen.placed[placed_index].potted_index;
                    remove_placed_plant(board, placed_index);
                    place_potted_plant(board, potted_index);
                }
            }
            ZenEvent::StinkyFirstSeen => {}
            ZenEvent::AdviceStinkySleeping => board
                .zen
                .pending_advice
                .push("[ADVICE_STINKY_SLEEPING]"),
        }
    }
    let _ = clock;
}

/// ref: ZenGarden::LeaveGarden (2426-2460) -- apply pending tools, stash
/// Stinky, score the collected coins. Called right before the board is torn
/// down and on Next Garden.
pub fn zen_leave_garden(board: &mut Board) {
    let clock = board.zen.clock;
    let mut events = Vec::new();
    zen_garden::leave_garden(board, clock, &mut events);
    apply_zen_events(board, clock, events);
    // ref: 2447-2459 -- the coins: every one being collected is scored, the
    // rest die
    let coin_ids: Vec<crate::data_array::DataArrayId> =
        board.coins.iter().map(|(id, _)| id).collect();
    for id in coin_ids {
        let slot = id.index();
        let mut score_now = false;
        let mut kill = false;
        if let Some(coin) = board.coins.get_at_mut(slot as u32) {
            if !coin.dead {
                if coin.is_being_collected {
                    score_now = true;
                } else {
                    kill = true;
                }
            }
        }
        if score_now {
            // ref: Coin::ScoreCoin -- bank it straight away (the board is going
            // away, so there is no flight to play)
            if let Some(mut coin) = board.coins.get_at_mut(slot as u32).map(|c| c.clone()) {
                coin.score_coin(board);
                if let Some(out) = board.coins.get_at_mut(slot as u32) {
                    *out = coin;
                }
            }
        } else if kill {
            if let Some(coin) = board.coins.get_at_mut(slot as u32) {
                coin.dead = true;
            }
        }
    }
    board.zen.highlighted_plant = None;
    board.zen.glove_plant = None;
}

// =====================================================================
// Mouse / cursor input (the zen branches of Board.cpp + ZenGarden.cpp)
// =====================================================================

/// The zen toolbar buttons in the C++ GameObjectType order
/// (OBJECT_TYPE_WATERING_CAN .. OBJECT_TYPE_NEXT_GARDEN, with the tree-food
/// slot unused in zen mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenButton {
    WateringCan,
    Fertilizer,
    BugSpray,
    Phonograph,
    Chocolate,
    Glove,
    MoneySign,
    Wheelbarrow,
    NextGarden,
}

impl ZenButton {
    pub const IN_ORDER: [ZenButton; 9] = [
        ZenButton::WateringCan,
        ZenButton::Fertilizer,
        ZenButton::BugSpray,
        ZenButton::Phonograph,
        ZenButton::Chocolate,
        ZenButton::Glove,
        ZenButton::MoneySign,
        ZenButton::Wheelbarrow,
        ZenButton::NextGarden,
    ];
}

/// ref: Board::CanUseGameObject (9386-9426)
pub fn zen_button_usable(board: &Board, button: ZenButton) -> bool {
    match button {
        ZenButton::WateringCan => true,
        ZenButton::NextGarden => {
            board.purchase(StoreItem::StoreItemMushroomGarden) != 0
                || board.purchase(StoreItem::StoreItemAquariumGarden) != 0
                || board.purchase(StoreItem::StoreItemTreeOfWisdom) != 0
        }
        ZenButton::Fertilizer => board.purchase(StoreItem::StoreItemFertilizer) > 0,
        ZenButton::BugSpray => board.purchase(StoreItem::StoreItemBugSpray) > 0,
        ZenButton::Phonograph => board.purchase(StoreItem::StoreItemPhonograph) > 0,
        ZenButton::Chocolate => board.purchase(StoreItem::StoreItemChocolate) > 0,
        ZenButton::Wheelbarrow => board.purchase(StoreItem::StoreItemWheelBarrow) > 0,
        ZenButton::Glove => board.purchase(StoreItem::StoreItemGardeningGlove) > 0,
        ZenButton::MoneySign => board.finished_adventure,
    }
}

/// ref: Board::GetZenButtonRect (1288-1321) -- `shovel` is the rect of
/// Board::GetShovelButtonRect (the IMAGE_SHOVELBANK plate: x/y/w/h).
pub fn zen_button_rect(
    board: &Board,
    button: ZenButton,
    shovel: crate::rect::Rect,
) -> crate::rect::Rect {
    if button == ZenButton::NextGarden {
        return crate::rect::Rect::new(564, shovel.y, shovel.width, shovel.height);
    }
    let mut x = 30;
    let tool_buttons = &ZenButton::IN_ORDER[..8];
    if tool_buttons.iter().all(|b| zen_button_usable(board, *b)) {
        x = 0;
    }
    for b in tool_buttons {
        if *b == button {
            break;
        }
        if zen_button_usable(board, *b) {
            x += shovel.width;
        }
    }
    crate::rect::Rect::new(x, shovel.y, shovel.width, shovel.height)
}

/// What the idle cursor is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenHit {
    Coin(usize),
    Tool(ZenButton),
    Plant(usize),
    Stinky,
    None,
}

/// ref: Board::MouseHitTest (4110-4255) -- the zen branches: coins (idle
/// cursor), the snail, the toolbar, then the plants.
pub fn zen_hit_test(board: &Board, x: i32, y: i32, shovel: crate::rect::Rect) -> ZenHit {
    if board.zen.cursor_tool == ZenTool::Normal {
        for (id, coin) in board.coins.iter() {
            if coin.dead || coin.is_being_collected || coin.fade_count != 0 {
                continue;
            }
            if coin.hit_rect().contains(x, y) {
                return ZenHit::Coin(id.index() as usize);
            }
        }
    }
    let tool = ZenGrids::cursor_tool(board);
    let can_click_stinky = (tool == ZenTool::Chocolate
        && !zen_garden::should_stinky_be_awake(board, board.zen.clock))
        || (tool == ZenTool::Normal
            && board.zen.grid_items.iter().any(|g| {
                g.grid_item_type == GridItemType::GriditemStinky
                    && g.grid_item_state == GridItemState::GriditemStinkySleeping
            }));
    if can_click_stinky {
        if let Some(g) = board
            .zen
            .grid_items
            .iter()
            .find(|g| g.grid_item_type == GridItemType::GriditemStinky && !g.dead)
        {
            let r = crate::rect::Rect::new(
                (g.pos_x - 6.0) as i32,
                (g.pos_y - 10.0) as i32,
                84,
                90,
            );
            if r.contains(x, y) {
                return ZenHit::Stinky;
            }
        }
    }
    if board.zen.cursor_tool == ZenTool::Normal {
        for b in ZenButton::IN_ORDER {
            if zen_button_usable(board, b) && zen_button_rect(board, b, shovel).contains(x, y) {
                return ZenHit::Tool(b);
            }
        }
    }
    if let Some(i) = ZenGrids::tool_hit_test(board, x, y) {
        return ZenHit::Plant(i);
    }
    ZenHit::None
}

/// What a zen mouse-down did (the app maps this onto sounds/cursors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenClickOutcome {
    Nothing,
    Coin,
    NextGarden,
    ToolPickedUp(ZenButton),
    ToolApplied,
    SellPrompt(zen_garden::PendingSale),
    PickedUpPlant(usize),
}

/// Keep the board-local pointer and the highlights in step (Board::UpdateMousePosition).
pub fn zen_mouse_move(board: &mut Board, x: i32, y: i32) {
    board.zen.mouse_x = x;
    board.zen.mouse_y = y;
    update_highlight(board);
}

/// ref: Board::MouseDown (4363-4495) for GAMEMODE_CHALLENGE_ZEN_GARDEN --
/// `shovel` is the shovel-plate rect (`Board::GetShovelButtonRect`). The
/// menu/store buttons are the app's (Board::MouseDown checks them first).
pub fn zen_mouse_down(
    board: &mut Board,
    x: i32,
    y: i32,
    click_count: i32,
    shovel: crate::rect::Rect,
) -> ZenClickOutcome {
    board.zen.mouse_x = x;
    board.zen.mouse_y = y;
    update_highlight(board);
    let clock = board.zen.clock;
    let cursor = ZenGrids::cursor_tool(board);
    if click_count < 0 {
        // ref: MouseDownWithTool 3984-3989 -- the right button drops the tool
        ZenGrids::clear_cursor(board);
        board.zen.glove_plant = None;
        board.pending_sounds.push("FOLEY_DROP");
        return ZenClickOutcome::Nothing;
    }
    if cursor != ZenTool::Normal {
        // ref: MouseDown 4449-4452 -> IsPlantInCursor -> MouseDownWithPlant
        if cursor == ZenTool::Glove && board.zen.glove_plant.is_some() {
            return try_move_glove_plant(board, x, y);
        }
        if cursor == ZenTool::WheelBarrow
            && zen_garden::get_potted_plant_in_wheelbarrow(board).is_some()
        {
            return drop_wheelbarrow_plant(board, x, y);
        }
        let mut events = Vec::new();
        let outcome = zen_garden::mouse_down_with_tool(board, x, y, cursor, clock, &mut events);
        apply_zen_events(board, clock, events);
        return match outcome {
            zen_garden::ToolOutcome::SellPrompt(sale) => {
                board.zen.pending_sale = Some(sale);
                ZenClickOutcome::SellPrompt(sale)
            }
            zen_garden::ToolOutcome::PickedUp(placed_index) => {
                // ref: 1123-1131 -- the glove picks the plant up; the cursor
                // now carries it (CURSOR_TYPE_PLANT_FROM_GLOVE)
                board.zen.glove_plant = Some(placed_index);
                ZenClickOutcome::PickedUpPlant(placed_index)
            }
            zen_garden::ToolOutcome::WheelbarrowPicked(placed_index) => {
                board.zen.glove_plant = None;
                let _ = placed_index;
                ZenClickOutcome::ToolApplied
            }
            zen_garden::ToolOutcome::Handled => ZenClickOutcome::ToolApplied,
            zen_garden::ToolOutcome::Missed => ZenClickOutcome::Nothing,
        };
    }
    match zen_hit_test(board, x, y, shovel) {
        ZenHit::Coin(slot) => {
            collect_coin_by_slot(board, slot);
            ZenClickOutcome::Coin
        }
        ZenHit::Tool(button) => {
            if button == ZenButton::NextGarden {
                zen_next_garden(board);
                // ref: Board::MouseDown 4472 -- the plate click taps
                board.pending_sounds.push("SOUND_TAP");
                ZenClickOutcome::NextGarden
            } else {
                zen_pick_up_tool(board, button);
                ZenClickOutcome::ToolPickedUp(button)
            }
        }
        // ref: 4486-4488 / default -- a plain click on a plant or the snail
        // with the idle cursor does nothing
        ZenHit::Plant(_) | ZenHit::Stinky | ZenHit::None => ZenClickOutcome::Nothing,
    }
}

/// ref: Board::PickUpTool (4257-4361) -- the toolbar button takes the tool.
pub fn zen_pick_up_tool(board: &mut Board, button: ZenButton) {
    match button {
        ZenButton::WateringCan => {
            if board.base.tutorial_state == TutorialState::TutorialZenGardenPickupWater {
                // ref: 4274-4279
                board.base.tutorial_state = TutorialState::TutorialZenGardenWaterPlant;
                board
                    .zen
                    .pending_advice
                    .push("[ADVICE_ZEN_GARDEN_WATER_PLANT]");
            }
            board.zen.cursor_tool = ZenTool::WateringCan;
            board.pending_sounds.push("FOLEY_DROP");
        }
        ZenButton::Fertilizer => {
            if board.purchase(StoreItem::StoreItemFertilizer) > PURCHASE_COUNT_OFFSET {
                board.zen.cursor_tool = ZenTool::Fertilizer;
                board.pending_sounds.push("FOLEY_DROP");
            } else {
                board.pending_sounds.push("SOUND_BUZZER");
            }
        }
        ZenButton::BugSpray => {
            if board.purchase(StoreItem::StoreItemBugSpray) > PURCHASE_COUNT_OFFSET {
                board.zen.cursor_tool = ZenTool::BugSpray;
                board.pending_sounds.push("FOLEY_DROP");
            } else {
                board.pending_sounds.push("SOUND_BUZZER");
            }
        }
        ZenButton::Phonograph => {
            board.zen.cursor_tool = ZenTool::Phonograph;
            board.pending_sounds.push("FOLEY_DROP");
        }
        ZenButton::Chocolate => {
            if board.purchase(StoreItem::StoreItemChocolate) > PURCHASE_COUNT_OFFSET {
                board.zen.cursor_tool = ZenTool::Chocolate;
                board.pending_sounds.push("FOLEY_DROP");
            } else {
                board.pending_sounds.push("SOUND_BUZZER");
            }
        }
        ZenButton::Glove => {
            board.zen.cursor_tool = ZenTool::Glove;
            board.pending_sounds.push("FOLEY_DROP");
        }
        ZenButton::MoneySign => {
            board.zen.cursor_tool = ZenTool::MoneySign;
            board.pending_sounds.push("FOLEY_DROP");
        }
        ZenButton::Wheelbarrow => {
            board.zen.cursor_tool = ZenTool::WheelBarrow;
            board.pending_sounds.push("FOLEY_DROP");
        }
        ZenButton::NextGarden => {}
    }
    board.zen.highlighted_plant = None;
}

/// ref: ZenGarden::MovePlant (1134-1188) -- the glove's drop.
pub fn zen_move_plant(board: &mut Board, placed_index: usize, grid_x: i32, grid_y: i32) {
    let background = board.base.background;
    let pos_x = zen_garden::grid_to_pixel_x(background, grid_x, grid_y);
    let pos_y = zen_garden::grid_to_pixel_y(background, grid_x, grid_y);
    let Some(placed) = board.zen.placed.get(placed_index).cloned() else {
        return;
    };
    let potted_index = placed.potted_index;
    let seed = board
        .zen
        .plants
        .get(potted_index)
        .map(|p| p.seed_type)
        .unwrap_or(SeedType::SeedNone);
    let (old_x, old_y) = (placed.grid_x, placed.grid_y);
    for (_, p) in board.plants.iter_mut() {
        if p.dead {
            continue;
        }
        if p.potted_plant_index == potted_index as i32 {
            p.x = pos_x;
            p.y = pos_y;
            p.plant_col = grid_x;
            p.row = grid_y;
            p.render_order = Board::make_render_order(RenderLayer::RenderLayerPlant, 0, pos_y + 1);
        } else if p.seed_type == SeedType::SeedFlowerpot
            && p.potted_plant_index == -1
            && p.plant_col == old_x
            && p.row == old_y
        {
            p.x = pos_x;
            p.y = pos_y;
            p.plant_col = grid_x;
            p.row = grid_y;
            p.render_order = Board::make_render_order(RenderLayer::RenderLayerPlant, 0, pos_y);
        }
    }
    if let Some(p) = board.zen.plants.get_mut(potted_index) {
        p.x = grid_x;
        p.y = grid_y;
    }
    if let Some(p) = board.zen.placed.get_mut(placed_index) {
        p.grid_x = grid_x;
        p.grid_y = grid_y;
        p.pixel_x = pos_x;
        p.pixel_y = pos_y;
        // ref: MovePlant 1146 -- SetSleeping(false)
        p.is_asleep = false;
    }
    // ref: MovePlant 1174-1178 -- a happy plant takes its glow along
    if board.zen.placed.get(placed_index).is_some_and(|p| {
        p.state == crate::plant::PlantState::ZenGardenHappy
    }) {
        remove_zen_happy_effect(board, placed_index);
        add_zen_happy_effect(board, placed_index);
    }
    sync_zen_plants(board);
    crate::gameplay::do_planting_effects(board, grid_x, grid_y, seed);
}

fn try_move_glove_plant(board: &mut Board, x: i32, y: i32) -> ZenClickOutcome {
    let Some(placed_index) = board.zen.glove_plant else {
        return ZenClickOutcome::Nothing;
    };
    if placed_index >= board.zen.placed.len() {
        board.zen.glove_plant = None;
        return ZenClickOutcome::Nothing;
    }
    let background = board.base.background;
    let grid_x = zen_garden::pixel_to_grid_x(background, x, y);
    let grid_y = zen_garden::pixel_to_grid_y(background, x, y);
    if grid_x == -1 || grid_y == -1 {
        // ref: MouseDownWithPlant 3604-3609 -- off the grid drops the cursor
        // (RefreshSeedPacketFromCursor -> ClearCursor)
        ZenGrids::clear_cursor(board);
        board.zen.glove_plant = None;
        return ZenClickOutcome::Nothing;
    }
    let occupied = board
        .zen
        .placed
        .iter()
        .enumerate()
        .any(|(i, p)| i != placed_index && p.grid_x == grid_x && p.grid_y == grid_y);
    if occupied {
        return ZenClickOutcome::Nothing;
    }
    zen_move_plant(board, placed_index, grid_x, grid_y);
    ZenGrids::clear_cursor(board);
    board.zen.glove_plant = None;
    ZenClickOutcome::ToolApplied
}

fn drop_wheelbarrow_plant(board: &mut Board, x: i32, y: i32) -> ZenClickOutcome {
    // ref: MouseDownWithFullWheelBarrow (1923-1948)
    let Some(potted_index) = zen_garden::get_potted_plant_in_wheelbarrow(board) else {
        return ZenClickOutcome::Nothing;
    };
    let background = board.base.background;
    let grid_x = zen_garden::pixel_to_grid_x(background, x, y);
    let grid_y = zen_garden::pixel_to_grid_y(background, x, y);
    if grid_x == -1 || grid_y == -1 {
        return ZenClickOutcome::Nothing;
    }
    let seed = board.zen.plants[potted_index].seed_type;
    if board.zen.garden_type == GardenType::GardenAquarium && !crate::plant_table::is_aquatic(seed)
    {
        board
            .zen
            .pending_advice
            .push("[ZEN_ONLY_AQUATIC_PLANTS]");
        return ZenClickOutcome::Nothing;
    }
    let occupied = board
        .zen
        .placed
        .iter()
        .any(|p| p.grid_x == grid_x && p.grid_y == grid_y);
    if occupied {
        return ZenClickOutcome::Nothing;
    }
    let clock = board.zen.clock;
    let mut events = Vec::new();
    if !zen_garden::mouse_down_with_full_wheelbarrow(board, x, y, |_, _, _| true, &mut events) {
        return ZenClickOutcome::Nothing;
    }
    if let Some(index) = board.zen.plants.iter().position(|p| {
        p.which_zen_garden == board.zen.garden_type && p.x == grid_x && p.y == grid_y
    }) {
        place_potted_plant(board, index);
    }
    apply_zen_events(board, clock, events);
    ZenGrids::clear_cursor(board);
    ZenClickOutcome::ToolApplied
}

/// ref: ZenGarden::MouseDownWithMoneySign (455-527) -- the yes/no result.
pub fn zen_confirm_sale(board: &mut Board, accepted: bool) {
    let Some(sale) = board.zen.pending_sale.take() else {
        return;
    };
    if !accepted || sale.placed_index >= board.zen.placed.len() {
        return;
    }
    let placed = board.zen.placed[sale.placed_index].clone();
    let doomed: Vec<crate::data_array::DataArrayId> = board
        .plants
        .iter()
        .filter(|(_, p)| {
            !p.dead
                && (p.potted_plant_index == placed.potted_index as i32
                    || (p.seed_type == SeedType::SeedFlowerpot
                        && p.potted_plant_index == -1
                        && p.plant_col == placed.grid_x
                        && p.row == placed.grid_y))
        })
        .map(|(id, _)| id)
        .collect();
    for id in doomed {
        // ref: RemovePottedPlant -> Plant::Die -> RemoveEffects: the potted
        // glow dies with the plant it was attached to
        let attachment = Board::plant_attachment_id(id.index() as usize);
        for effect in [
            crate::enums::ParticleEffect::ParticlePottedPlantGlow,
            crate::enums::ParticleEffect::ParticlePottedWaterPlantGlow,
            crate::enums::ParticleEffect::ParticlePottedZenGlow,
        ] {
            board.detach_particle_type(attachment, effect);
        }
        if let Some(p) = board.plants.get_at_mut(id.index() as u32) {
            p.dead = true;
        }
    }
    let mut events = Vec::new();
    zen_garden::confirm_sale(board, sale, true, &mut events);
    let clock = board.zen.clock;
    apply_zen_events(board, clock, events);
}

/// ref: AdvanceCrazyDaveDialog (2069-2100) -- Enter/Space in zen mode.
pub fn zen_advance_crazy_dave_dialog(board: &mut Board) -> bool {
    let clock = board.zen.clock;
    let store_open = board.zen.store_open;
    let sell_dialog_open = board.zen.pending_sale.is_some();
    let adv = zen_garden::advance_crazy_dave_dialog(board, clock, store_open, sell_dialog_open);
    // ref: 2087-2099 -- the tutorial gift plants two marigolds; the C++
    // AddPottedPlant places them right away in zen mode
    let garden = board.zen.garden_type;
    let mut index = 0;
    while index < board.zen.plants.len() {
        let should_place = board.zen.plants[index].which_zen_garden == garden
            && !board
                .zen
                .placed
                .iter()
                .any(|p| p.potted_index == index);
        if should_place {
            place_potted_plant(board, index);
        }
        index += 1;
    }
    adv
}

/// ref: ZenGardenInitLevel (286-304) for the main garden.
pub fn zen_init_level(board: &mut Board) {
    zen_init_garden(board, GardenType::GardenMain);
}

/// ref: ZenGardenInitLevel -- place `garden`'s plants, arm the fade counter
/// and put Stinky down. The background is the caller's (GotoNextGarden).
pub fn zen_init_garden(board: &mut Board, garden: GardenType) {
    board.zen.garden_type = garden;
    let count = board.zen.plants.len();
    for index in 0..count {
        if board.zen.plants[index].which_zen_garden == garden {
            place_potted_plant(board, index);
        }
    }
    board.challenge.challenge_state_counter = 3000;
    let clock = board.zen.clock;
    zen_garden::add_stinky(board, clock);
}

/// ref: ZenGarden::GotoNextGarden (1824-1921). Returns true when the tree of
/// wisdom would take over -- the port has no Tree of Wisdom board yet, so it
/// falls back to the main garden in that case.
pub fn zen_next_garden(board: &mut Board) -> bool {
    zen_leave_garden(board);
    // ref: 1827-1831 -- Dave leaves, every plant and coin is freed
    board.zen.dave_message_index = -1;
    let ids: Vec<crate::data_array::DataArrayId> = board.plants.iter().map(|(id, _)| id).collect();
    for id in ids {
        if let Some(p) = board.plants.get_at_mut(id.index() as u32) {
            p.dead = true;
        }
    }
    board.zen.placed.clear();
    board.zen.grid_items.clear();
    let (next, to_tree) = zen_garden::next_garden(
        board.zen.garden_type,
        board.purchase(StoreItem::StoreItemMushroomGarden) != 0,
        board.purchase(StoreItem::StoreItemAquariumGarden) != 0,
        board.purchase(StoreItem::StoreItemTreeOfWisdom) != 0,
    );
    let next = if to_tree {
        GardenType::GardenMain
    } else {
        next
    };
    board.base.background = match next {
        GardenType::GardenMushroom => BackgroundType::BackgroundMushroomGarden,
        GardenType::GardenAquarium => BackgroundType::BackgroundZombiquarium,
        _ => BackgroundType::BackgroundGreenhouse,
    };
    board.stage = crate::board::StageFlags::from_background(board.base.background);
    if matches!(next, GardenType::GardenMushroom | GardenType::GardenAquarium)
        && board.purchase(StoreItem::StoreItemWheelBarrow) == 0
    {
        // ref: 1912-1918
        board
            .zen
            .pending_advice
            .push("[ADVICE_NEED_WHEELBARROW]");
    }
    zen_init_garden(board, next);
    to_tree
}

/// ref: Coin::Collect for a left-clicked coin (the Board::MouseDown coin path).
fn collect_coin_by_slot(board: &mut Board, slot: usize) {
    let mut kind = None;
    if let Some(coin) = board.coins.get_at_mut(slot as u32) {
        if !coin.dead && !coin.is_being_collected && coin.fade_count == 0 {
            coin.is_being_collected = true;
            coin.collect_x = coin.pos_x;
            coin.collect_y = coin.pos_y;
            coin.fade_count = 0;
            kind = Some(coin.coin_type);
        }
    }
    if let Some(t) = kind {
        if t == CoinType::CoinSilver || t == CoinType::CoinGold {
            board.show_coin_bank(1000);
            board.pending_sounds.push("FOLEY_COIN");
        } else if t == CoinType::CoinDiamond {
            board.show_coin_bank(1000);
            board.pending_sounds.push("SOUND_DIAMOND");
        }
    }
}

/// ref: ShowTutorialArrowOnWateringCan (2060-2067) -- the tutorial state and
/// advice; the caller places the arrow particle on the watering-can button.
pub fn zen_show_tutorial_arrow_on_watering_can(board: &mut Board) {
    board.base.tutorial_state = TutorialState::TutorialZenGardenPickupWater;
    board
        .zen
        .pending_advice
        .push("[ADVICE_ZEN_GARDEN_PICK_UP_WATER]");
}

/// ref: AdvanceCrazyDaveDialog 2087-2099 -- at message 2102 with an empty
/// profile the tutorial hands out two marigolds (variation 2..=12, three
/// feeds per grow), placed at once.
pub fn zen_tutorial_gift_if_due(board: &mut Board) {
    if board.zen.dave_message_index != 2102 || !board.zen.plants.is_empty() {
        return;
    }
    let garden = board.zen.garden_type;
    for _ in 0..2 {
        let mut rng = board.rand.clone();
        let mut spec = PottedPlant::default();
        spec.initialize_potted_plant(SeedType::SeedMarigold, &mut rng);
        spec.draw_variation = crate::enums::DrawVariation::try_from(
            crate::level_init::rand_range_int(&mut rng, 2, 12),
        )
        .unwrap_or(crate::enums::DrawVariation::VariationNormal);
        spec.feedings_per_grow = 3;
        board.rand = rng;
        board.zen.plants.push(spec);
        let index = board.zen.plants.len() - 1;
        if board.zen.plants[index].which_zen_garden == garden {
            place_potted_plant(board, index);
        }
    }
}
