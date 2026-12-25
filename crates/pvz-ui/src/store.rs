//! The Crazy Dave store: pages of items, the hatch-back car, ambient Dave
//! chatter and the purchase pipeline.
//!
//! Clean-room translation of src/Lawn/Widget/StoreScreen.{h,cpp} (1186
//! lines). The C++ class is a Dialog that runs modal sub-dialogs inline with
//! WaitForResult; this port keeps every decision as an explicit state step so
//! the flow is resumable and headless-testable:
//!
//! - purchase confirmations come back through
//!   SeedScreen::confirm_purchase, not nested event loops,
//! - Crazy Dave's talk index/advance protocol travels over
//!   StoreContext reads and StoreResponses side effects,
//! - the zen-garden touchpoints (IsZenGardenFull, AddPottedPlant) are trait
//!   calls -- the M5 zen module plugs in behind them.
//!
//! Every method cites its C++ line range.

use pvz_core::coin::Coin;
use pvz_core::enums::{CrazyDaveState, DrawVariation, GameMode, SeedType, StoreItem, StorePages};
use pvz_core::save::player::{PottedPlant, PURCHASE_COUNT_OFFSET};

/// ref: MAX_PAGE_SPOTS (StoreScreen.h:33)
pub const MAX_PAGE_SPOTS: i32 = 8;
/// ref: MAX_PURCHASES (StoreScreen.h:34)
pub const MAX_PURCHASES: i32 = 80;

/// ref: STORESCREEN_ITEMOFFSET_1_X / _1_Y (StoreScreen.cpp:48-49)
const ITEM_OFFSET_1_X: i32 = 422;
const ITEM_OFFSET_1_Y: i32 = 206;
/// ref: STORESCREEN_ITEMOFFSET_2_X / _2_Y (50-51)
const ITEM_OFFSET_2_X: i32 = 372;
const ITEM_OFFSET_2_Y: i32 = 310;
/// ref: STORESCREEN_ITEMSIZE (52)
const ITEM_SIZE: i32 = 74;
/// ref: STORESCREEN_COINBANK_X / _Y (53-54)
pub const COINBANK_X: i32 = 650;
pub const COINBANK_Y: i32 = 559;
/// ref: STORESCREEN_PAGESTRING_X / _Y (55-56) -- the renderer's page label
pub const PAGESTRING_X: i32 = 470;
pub const PAGESTRING_Y: i32 = 500;

/// The page contents. // ref: gStoreItemSpots (StoreScreen.cpp:58-68)
const STORE_ITEM_SPOTS: [[StoreItem; MAX_PAGE_SPOTS as usize]; 4] = [
    [
        StoreItem::StoreItemPacketUpgrade,
        StoreItem::StoreItemPoolCleaner,
        StoreItem::StoreItemRake,
        StoreItem::StoreItemRoofCleaner,
        StoreItem::StoreItemPlantGatlingpea,
        StoreItem::StoreItemPlantTwinsunflower,
        StoreItem::StoreItemPlantGloomshroom,
        StoreItem::StoreItemPlantCattail,
    ],
    [
        StoreItem::StoreItemPlantSpikerock,
        StoreItem::StoreItemPlantGoldMagnet,
        StoreItem::StoreItemPlantWintermelon,
        StoreItem::StoreItemPlantCobcannon,
        StoreItem::StoreItemPlantImitater,
        StoreItem::StoreItemFirstaid,
        StoreItem::StoreItemInvalid,
        StoreItem::StoreItemInvalid,
    ],
    [
        StoreItem::StoreItemPottedMarigold1,
        StoreItem::StoreItemPottedMarigold2,
        StoreItem::StoreItemPottedMarigold3,
        StoreItem::StoreItemGoldWateringcan,
        StoreItem::StoreItemFertilizer,
        StoreItem::StoreItemBugSpray,
        StoreItem::StoreItemPhonograph,
        StoreItem::StoreItemGardeningGlove,
    ],
    [
        StoreItem::StoreItemMushroomGarden,
        StoreItem::StoreItemAquariumGarden,
        StoreItem::StoreItemWheelBarrow,
        StoreItem::StoreItemStinkyTheSnail,
        StoreItem::StoreItemTreeOfWisdom,
        StoreItem::StoreItemTreeFood,
        StoreItem::StoreItemInvalid,
        StoreItem::StoreItemInvalid,
    ],
];

/// Dave's hover blurb per item.
/// // ref: the aMessageIndex switch (StoreScreen.cpp:564-599)
fn hover_message(item: StoreItem, packet_upgrades: u32) -> i32 {
    match item {
        StoreItem::StoreItemPlantGatlingpea => 2000,
        StoreItem::StoreItemPlantTwinsunflower => 2001,
        StoreItem::StoreItemPlantGloomshroom => 2002,
        StoreItem::StoreItemPlantCattail => 2003,
        StoreItem::StoreItemPlantWintermelon => 2004,
        StoreItem::StoreItemPlantGoldMagnet => 2005,
        StoreItem::StoreItemPlantSpikerock => 2006,
        StoreItem::StoreItemPlantCobcannon => 2007,
        StoreItem::StoreItemPlantImitater => 2008,
        StoreItem::StoreItemBonusLawnMower => 2009,
        StoreItem::StoreItemPottedMarigold1
        | StoreItem::StoreItemPottedMarigold2
        | StoreItem::StoreItemPottedMarigold3 => 2010,
        StoreItem::StoreItemGoldWateringcan => 2019,
        StoreItem::StoreItemFertilizer => 2020,
        StoreItem::StoreItemPhonograph => 2021,
        StoreItem::StoreItemBugSpray => 2022,
        StoreItem::StoreItemGardeningGlove => 2023,
        StoreItem::StoreItemWheelBarrow => 2024,
        StoreItem::StoreItemStinkyTheSnail => 2025,
        // purchases 0..=3 map to messages 2011..=2014, clamped
        StoreItem::StoreItemPacketUpgrade => (packet_upgrades as i32 + 2011).clamp(2011, 2014),
        StoreItem::StoreItemPoolCleaner => 2026,
        StoreItem::StoreItemRoofCleaner => 2027,
        StoreItem::StoreItemRake => 2028,
        StoreItem::StoreItemAquariumGarden => 2029,
        StoreItem::StoreItemChocolate => -1, // ref: 594 -- no message
        StoreItem::StoreItemTreeOfWisdom => 2030,
        StoreItem::StoreItemTreeFood => 2031,
        StoreItem::StoreItemMushroomGarden => 2032,
        StoreItem::StoreItemFirstaid => 2033,
        StoreItem::StoreItemPvz => 2034,
        _ => -1,
    }
}

/// What the shell asked the store to present when it opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreIntro {
    /// plain store entry (no intro dialog)
    #[default]
    None,
    /// SetupForIntro(index) -- "I've got new things to sell!" etc.
    /// // ref: SetupForIntro (1179-1185)
    Dialog(i32),
}

/// Why the store closed. // ref: mResult assignments (784, 835, 1035)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreResult {
    /// still open
    #[default]
    None,
    /// ref: ButtonDepress(Back) -> mResult = 1000
    BackToMenu,
    /// ref: the trial-unlock check (781-785) -> mResult = ID_OK
    PurchasedFullVersion,
    /// ref: the tree-of-wisdom "visit now?" path (1032-1036)
    GoToTreeNow,
}

/// A modal dialog the store needs answered before it continues.
///
/// The C++ calls LawnMessageBox/WaitForResult inline; this enum is the
/// pending step the shell resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingStoreDialog {
    /// ref: DIALOG_NOT_ENOUGH_MONEY (936-943) -- OK only
    NotEnoughMoney,
    /// ref: DIALOG_STORE_PURCHASE (947-960) -- Yes/No
    PurchaseConfirm { item: StoreItem },
    /// ref: DIALOG_UPGRADED (971-975) -- OK only
    Upgraded { new_slots: i32 },
    /// ref: VISIT_TREE_* (1017-1036) -- Yes/No
    VisitTree,
    /// ref: the FULL_VERSION_TO_BUY box (1146-1151) -- OK only
    FullVersionOnly,
    /// ref: the BUY_PVZ_* box (1152-1158) -- Yes/No
    BuyPvz,
}

/// What purchase_item decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurchaseDecision {
    /// a confirmation dialog is pending
    AskConfirm { item: StoreItem },
    /// the "not enough money" dialog is pending
    CannotAfford,
    /// the item is not purchasable right now; nothing happened
    Blocked,
}

// =====================================================================
// StoreContext / StoreResponses
// =====================================================================

/// Reads the store needs from LawnApp/PlayerInfo/ZenGarden/CutScene.
///
/// The C++ touches a dozen mApp-> members; this trait names each one so the
/// store logic stays testable without the app shell.
pub trait StoreContext {
    /// ref: mApp->IsTrialStageLocked() (LawnApp.cpp:3106-3110)
    fn is_trial_stage_locked(&self) -> bool;
    /// ref: mApp->HasFinishedAdventure()
    fn has_finished_adventure(&self) -> bool;
    /// ref: mApp->mPlayerInfo->mLevel (0 = no profile)
    fn player_level(&self) -> i32;
    /// ref: mPlayerInfo->mCoins
    fn coins(&self) -> i32;
    /// ref: mPlayerInfo->mPurchases[item]
    fn purchase(&self, item: StoreItem) -> u32;
    /// ref: mPlayerInfo->mPurchasedFullVersion -- the C++ reads the
    /// purchases array; this is the same array.
    /// ref: mPlayerInfo->mNeedsMagicTacoReward (1116)
    fn needs_magic_taco_reward(&self) -> bool;
    /// ref: mApp->IsNight() -- the background swap (461-468)
    fn is_night(&self) -> bool;
    /// ref: mApp->mCheatKeys -- the easy-buying cheat
    fn cheat_keys(&self) -> bool;
    /// ref: mApp->IsInDemoMode() (SexyAppBase.h:408)
    fn is_in_demo_mode(&self) -> bool;
    /// ref: mApp->mUpdateCount - mAddedAtUpdateCount (659)
    fn updates_since_open(&self) -> u32;
    /// ref: mPlayerInfo->mPottedPlants -- the C++ iterates
    /// mPottedPlant[0..mNumPottedPlants]; the Rust profile owns the vec.
    fn potted_plants(&self) -> &[PottedPlant];
    /// ref: ZenGarden::IsZenGardenFull(true) (ZenGarden.cpp:321-340) --
    /// garden-main plant count + dropped presents vs 8*4 slots.
    fn zen_garden_full(&self) -> bool;
    /// ref: ZenGarden::AddPottedPlant (ZenGarden.cpp:385-404) -- the purchase
    /// hands over the spec; the garden assigns the spot.
    fn add_potted_plant(&mut self, plant: PottedPlant);
    /// ref: mApp->HasSeedType (LawnApp.cpp:2266-2304) -- the
    /// Morticulturalist achievement loop (1062-1068).
    fn has_seed_type(&self, seed: SeedType) -> bool;
    /// ref: the app RNG behind Sexy::Rand (Common.cpp:97-114) -- ambient
    /// speech weights, marigold variation, hatch shake. Demo/replay paths
    /// seed it deterministically (SexyAppBase.cpp:3438).
    fn rand(&mut self, bound: i32) -> i32;
    /// ref: RandRangeInt(min,max) = Rand(max-min+1)+min
    fn rand_range_int(&mut self, min: i32, max: i32) -> i32 {
        self.rand(max - min + 1) + min
    }
    /// ref: GetItemCost of the packet upgrade, for Dave's {UPGRADE_COST}
    /// template; returns coins.
    fn packet_upgrade_cost(&self) -> i32 {
        item_cost_static(self.purchase(StoreItem::StoreItemPacketUpgrade))
    }
    /// ref: the current days-since-2000 stamp (SaveGame clock contract);
    /// backends derive it from GetNowTime -> localtime (LawnCommon.cpp:175).
    fn days_since_2000(&self) -> i32;
    /// ref: mApp->GetNowTime() (SexyAppBase.h:411-416) -- Unix seconds.
    /// Stinky the Snail stamps this, not the day count.
    fn now_time(&self) -> i64 {
        self.days_since_2000() as i64 * 86_400
    }
    /// ref: mApp->mCrazyDaveState
    fn crazy_dave_state(&self) -> CrazyDaveState;
    /// ref: mCrazyDaveMessageIndex (-1 when idle)
    fn crazy_dave_message_index(&self) -> i32;
    /// ref: the IsFoleyPlaying(FOLEY_CRAZY_DAVE_*) triple (734-736)
    fn dave_voice_playing(&self) -> bool;
    /// ref: mWidgetManager->mLastMouseX/Y minus the dialog origin (551)
    fn last_mouse_local(&self) -> (i32, i32);
    /// Profile write-through: mPlayerInfo->mPurchases[item] = value
    fn set_purchase(&mut self, item: StoreItem, value: u32);
    /// Profile write-through: mChallengeRecords[index] = value
    fn set_challenge_record(&mut self, index: usize, value: u32);
}

/// Sounds, dialogs and Dave lines the store requests.
pub trait StoreResponses {
    /// ref: PlaySample(SOUND_BUTTONCLICK / HATCHBACK_CLOSE / HATCHBACK_OPEN /
    /// SOUND_DIAMOND)
    fn play_sound(&mut self, sound: StoreSound);
    /// ref: mApp->CrazyDaveTalkIndex(index) (LawnApp.cpp:2512-2517) --
    /// shows the bubble with CRAZY_DAVE_{index}; the caller resolves the
    /// localized text (GetCrazyDaveText also substitutes {PLAYER_NAME},
    /// {MONEY} and {UPGRADE_COST}).
    fn crazy_dave_talk(&mut self, message_index: i32);
    /// ref: mApp->AdvanceCrazyDaveText() (LawnApp.cpp:2359-2368) --
    /// true when CRAZY_DAVE_{index+1} exists.
    fn advance_crazy_dave_text(&mut self) -> bool;
    /// ref: mApp->CrazyDaveStopTalking()
    fn crazy_dave_stop(&mut self);
    /// ref: mApp->SetCursor(HAND/POINTER)
    fn set_cursor(&mut self, hand: bool);
    /// ref: mApp->mBoard->mSeedBank->UpdateWidth() (977-980)
    fn seed_bank_update_width(&mut self);
    /// ref: mApp->mSeedChooserScreen->UpdateAfterPurchase() (1056-1059) --
    /// after a purchase the open seed chooser re-lays its bank cards out and
    /// re-derives the start button.
    fn seed_chooser_update_after_purchase(&mut self);
    /// ref: mApp->WriteCurrentUserConfig() (1075) -- persist the profile
    fn write_user_config(&mut self);
    /// ref: ReportAchievement::GiveAchievement(Morticulturalist) (1071)
    fn give_achievement_morticulturalist(&mut self);
    /// ref: mPlayerInfo->AddCoins (PlayerInfo.cpp:301-305)
    fn add_coins(&mut self, amount: i32);
    /// ref: StorePreload -> mApp->CrazyDaveEnter() (618)
    fn crazy_dave_enter(&mut self);
    /// ref: 1116 -- mPlayerInfo->mNeedsMagicTacoReward = false
    fn set_needs_magic_taco_reward(&mut self, value: bool);
}

/// One object that provides both the store's reads and its side effects.
///
/// The app shell implements this directly: a response such as
/// `advance_crazy_dave_text` mutates the same state `crazy_dave_message_index`
/// reads back on the next step, matching the C++ where both live on LawnApp.
pub trait StoreHost: StoreContext + StoreResponses {}

impl<T: StoreContext + StoreResponses + ?Sized> StoreHost for T {}

/// The split adapter behind the historical `(ctx, responses)` entry points.
struct SplitHost<'a> {
    ctx: &'a mut dyn StoreContext,
    responses: &'a mut dyn StoreResponses,
}

impl StoreContext for SplitHost<'_> {
    fn is_trial_stage_locked(&self) -> bool {
        self.ctx.is_trial_stage_locked()
    }
    fn has_finished_adventure(&self) -> bool {
        self.ctx.has_finished_adventure()
    }
    fn player_level(&self) -> i32 {
        self.ctx.player_level()
    }
    fn coins(&self) -> i32 {
        self.ctx.coins()
    }
    fn purchase(&self, item: StoreItem) -> u32 {
        self.ctx.purchase(item)
    }
    fn needs_magic_taco_reward(&self) -> bool {
        self.ctx.needs_magic_taco_reward()
    }
    fn is_night(&self) -> bool {
        self.ctx.is_night()
    }
    fn cheat_keys(&self) -> bool {
        self.ctx.cheat_keys()
    }
    fn is_in_demo_mode(&self) -> bool {
        self.ctx.is_in_demo_mode()
    }
    fn updates_since_open(&self) -> u32 {
        self.ctx.updates_since_open()
    }
    fn potted_plants(&self) -> &[PottedPlant] {
        self.ctx.potted_plants()
    }
    fn zen_garden_full(&self) -> bool {
        self.ctx.zen_garden_full()
    }
    fn add_potted_plant(&mut self, plant: PottedPlant) {
        self.ctx.add_potted_plant(plant)
    }
    fn has_seed_type(&self, seed: SeedType) -> bool {
        self.ctx.has_seed_type(seed)
    }
    fn rand(&mut self, bound: i32) -> i32 {
        self.ctx.rand(bound)
    }
    fn days_since_2000(&self) -> i32 {
        self.ctx.days_since_2000()
    }
    fn now_time(&self) -> i64 {
        self.ctx.now_time()
    }
    fn crazy_dave_state(&self) -> CrazyDaveState {
        self.ctx.crazy_dave_state()
    }
    fn crazy_dave_message_index(&self) -> i32 {
        self.ctx.crazy_dave_message_index()
    }
    fn dave_voice_playing(&self) -> bool {
        self.ctx.dave_voice_playing()
    }
    fn last_mouse_local(&self) -> (i32, i32) {
        self.ctx.last_mouse_local()
    }
    fn set_purchase(&mut self, item: StoreItem, value: u32) {
        self.ctx.set_purchase(item, value)
    }
    fn set_challenge_record(&mut self, index: usize, value: u32) {
        self.ctx.set_challenge_record(index, value)
    }
}

impl StoreResponses for SplitHost<'_> {
    fn play_sound(&mut self, sound: StoreSound) {
        self.responses.play_sound(sound)
    }
    fn crazy_dave_talk(&mut self, message_index: i32) {
        self.responses.crazy_dave_talk(message_index)
    }
    fn advance_crazy_dave_text(&mut self) -> bool {
        self.responses.advance_crazy_dave_text()
    }
    fn crazy_dave_stop(&mut self) {
        self.responses.crazy_dave_stop()
    }
    fn set_cursor(&mut self, hand: bool) {
        self.responses.set_cursor(hand)
    }
    fn seed_bank_update_width(&mut self) {
        self.responses.seed_bank_update_width()
    }
    fn seed_chooser_update_after_purchase(&mut self) {
        self.responses.seed_chooser_update_after_purchase()
    }
    fn write_user_config(&mut self) {
        self.responses.write_user_config()
    }
    fn give_achievement_morticulturalist(&mut self) {
        self.responses.give_achievement_morticulturalist()
    }
    fn add_coins(&mut self, amount: i32) {
        self.responses.add_coins(amount)
    }
    fn crazy_dave_enter(&mut self) {
        self.responses.crazy_dave_enter()
    }
    fn set_needs_magic_taco_reward(&mut self, value: bool) {
        self.responses.set_needs_magic_taco_reward(value)
    }
}

/// Build the split adapter for one call.
fn split_host<'a>(
    ctx: &'a mut dyn StoreContext,
    responses: &'a mut dyn StoreResponses,
) -> SplitHost<'a> {
    SplitHost { ctx, responses }
}

/// ref: the Sexy::SOUND_* ids the store plays
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreSound {
    ButtonClick,
    HatchbackClose,
    HatchbackOpen,
    Diamond,
}

/// ref: StoreScreen::GetItemCost (StoreScreen.cpp:882-921)
///
/// Static half: everything except the two purchase-dependent prices.
pub fn item_cost_static(packet_upgrades: u32) -> i32 {
    match packet_upgrades {
        0 => 75,
        1 => 500,
        2 => 2000,
        _ => 8000,
    }
}

/// The full price table.
/// // ref: GetItemCost (882-921)
pub fn item_cost(item: StoreItem, bonus_mowers: u32, packet_upgrades: u32) -> i32 {
    match item {
        // ref: 884 -- first mower 200, replacements 500
        StoreItem::StoreItemBonusLawnMower => {
            if bonus_mowers != 0 {
                500
            } else {
                200
            }
        }
        StoreItem::StoreItemPlantGatlingpea => 500,
        StoreItem::StoreItemPlantTwinsunflower => 500,
        StoreItem::StoreItemPlantGloomshroom => 750,
        StoreItem::StoreItemPlantCattail => 1000,
        StoreItem::StoreItemPlantWintermelon => 1000,
        StoreItem::StoreItemPlantGoldMagnet => 300,
        StoreItem::StoreItemPlantSpikerock => 750,
        StoreItem::StoreItemPlantCobcannon => 2000,
        StoreItem::StoreItemPlantImitater => 3000,
        StoreItem::StoreItemPottedMarigold1 => 250,
        StoreItem::StoreItemPottedMarigold2 => 250,
        StoreItem::StoreItemPottedMarigold3 => 250,
        StoreItem::StoreItemGoldWateringcan => 1000,
        StoreItem::StoreItemFertilizer => 75,
        StoreItem::StoreItemBugSpray => 100,
        StoreItem::StoreItemPhonograph => 1500,
        StoreItem::StoreItemGardeningGlove => 100,
        StoreItem::StoreItemMushroomGarden => 3000,
        StoreItem::StoreItemWheelBarrow => 20,
        StoreItem::StoreItemStinkyTheSnail => 300,
        StoreItem::StoreItemPacketUpgrade => item_cost_static(packet_upgrades),
        StoreItem::StoreItemPoolCleaner => 100,
        StoreItem::StoreItemRoofCleaner => 300,
        StoreItem::StoreItemRake => 20,
        StoreItem::StoreItemAquariumGarden => 3000,
        StoreItem::StoreItemTreeOfWisdom => 1000,
        StoreItem::StoreItemTreeFood => 250,
        StoreItem::StoreItemFirstaid => 200,
        _ => 0, // ref: 919 PVZP_ASSERT -- default 0 keeps shells safe
    }
}

// =====================================================================
// The screen
// =====================================================================

/// One store button's interactive state.
/// // ref: the NewLawnButton members the logic reads
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreButton {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub disabled: bool,
    pub mouse_visible: bool,
    pub is_over: bool,
    /// ref: ButtonWidget::mIsDown -- held until the release
    pub is_down: bool,
    pub label: &'static str,
}

impl StoreButton {
    fn new(x: i32, y: i32, width: i32, height: i32, label: &'static str) -> Self {
        Self {
            x,
            y,
            width,
            height,
            disabled: false,
            mouse_visible: true,
            is_over: false,
            is_down: false,
            label,
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// The store state machine.
/// // ref: class StoreScreen (StoreScreen.h:40-112)
pub struct StoreScreen {
    /// ref: mPage
    pub page: StorePages,
    /// ref: mStoreTime -- ticks since Dave finished entering
    pub store_time: i32,
    /// ref: mBubbleCountDown / mBubbleClickToContinue
    pub bubble_count_down: i32,
    pub bubble_click_to_continue: bool,
    /// ref: mAmbientSpeechCountDown (init 200, ctor line 89)
    pub ambient_speech_count_down: i32,
    /// ref: mPreviousAmbientSpeechIndex (init -1)
    pub previous_ambient_speech_index: i32,
    /// ref: mMouseOverItem
    pub mouse_over_item: StoreItem,
    /// ref: mHatchTimer / mHatchOpen
    pub hatch_timer: i32,
    pub hatch_open: bool,
    /// ref: mShakeX / mShakeY (the car rumble)
    pub shake_x: i32,
    pub shake_y: i32,
    /// ref: mStartDialog -- SetupForIntro's pending index
    pub start_dialog: i32,
    /// ref: mEasyBuyingCheat
    pub easy_buying_cheat: bool,
    /// ref: mWaitForDialog -- a modal owns the flow
    pub wait_for_dialog: bool,
    /// ref: mPendingDialog -- which modal is up
    pub pending_dialog: Option<PendingStoreDialog>,
    /// ref: mPottedPlantSpecs -- the next marigold to hand over
    pub potted_plant_specs: PottedPlant,
    /// ref: mCoins -- the diamond drop and its siblings
    pub coins: Vec<Coin>,
    /// ref: mDrawnOnce -- first paint happened (preload gate)
    pub drawn_once: bool,
    /// ref: mGoToTreeNow
    pub go_to_tree_now: bool,
    /// ref: mPurchasedFullVersion
    pub purchased_full_version: bool,
    /// ref: mTrialLockedWhenStoreOpened
    pub trial_locked_when_store_opened: bool,
    /// ref: mResult
    pub result: StoreResult,
    /// ref: mBackButton (366,512) IMAGE_STORE_MAINMENUBUTTON 117x46
    pub back_button: StoreButton,
    /// ref: mPrevButton (252,402)
    pub prev_button: StoreButton,
    /// ref: mNextButton (596,402)
    pub next_button: StoreButton,
}

impl StoreScreen {
    /// ref: StoreScreen::StoreScreen (82-161)
    pub fn new(ctx: &mut dyn StoreContext, intro: StoreIntro) -> Self {
        let mut screen = Self {
            page: StorePages::StorePageSlotUpgrades,
            store_time: 0,
            bubble_count_down: 0,
            bubble_click_to_continue: false,
            ambient_speech_count_down: 200,
            previous_ambient_speech_index: -1,
            mouse_over_item: StoreItem::StoreItemInvalid,
            hatch_timer: 0,
            hatch_open: true,
            shake_x: 0,
            shake_y: 0,
            start_dialog: -1,
            easy_buying_cheat: false,
            wait_for_dialog: false,
            pending_dialog: None,
            potted_plant_specs: PottedPlant::default(),
            coins: Vec::new(),
            drawn_once: false,
            go_to_tree_now: false,
            purchased_full_version: false,
            trial_locked_when_store_opened: ctx.is_trial_stage_locked(),
            result: StoreResult::None,
            // ref: 118 -- button sizes are IMAGE_STORE_MAINMENUBULLET dims
            back_button: StoreButton::new(366, 512, 117, 46, "STORE_MAIN_MENU_BUTTON"),
            // ref: 133/144 -- the arrow images
            prev_button: StoreButton::new(252, 402, 44, 44, ""),
            next_button: StoreButton::new(596, 402, 44, 44, ""),
        };
        screen.easy_buying_cheat = ctx.cheat_keys();

        // ref: 149-155 -- no plant-upgrade page: arrows come up disabled
        if !screen.is_page_shown(ctx, StorePages::StorePagePlantUpgrades) {
            screen.prev_button.disabled = true;
            screen.next_button.disabled = true;
        }

        // ref: 105-106 -- the next marigold gets a random variation
        screen.roll_marigold_spec(ctx);

        // ref: 1179-1185 -- SetupForIntro
        if let StoreIntro::Dialog(index) = intro {
            screen.setup_for_intro(index);
        }
        screen
    }

    /// ref: 105-106 -- InitializePottedPlant + a random marigold variation
    fn roll_marigold_spec(&mut self, ctx: &mut dyn StoreContext) {
        // ref: PlayerInfo.cpp:314-329 -- InitializePottedPlant draws facing and
        // feedings from the same Sexy::Rand stream as the variation below.
        // Seeding a fresh MTRand from one ctx.rand call consumed the stream
        // differently from the original.
        self.potted_plant_specs = PottedPlant::default();
        self.potted_plant_specs.seed_type = SeedType::SeedMarigold;
        self.potted_plant_specs.draw_variation = DrawVariation::VariationNormal;
        self.potted_plant_specs.facing = if ctx.rand_range_int(0, 1) == 0 {
            pvz_core::save::player::FacingDirection::FacingRight
        } else {
            pvz_core::save::player::FacingDirection::FacingLeft
        };
        self.potted_plant_specs.plant_age = pvz_core::enums::PottedPlantAge::PlantageSprout;
        self.potted_plant_specs.times_fed = 0;
        self.potted_plant_specs.which_zen_garden = pvz_core::enums::GardenType::GardenMain;
        self.potted_plant_specs.feedings_per_grow = ctx.rand_range_int(3, 5);
        // ref: RandRangeInt(VARIATION_MARIGOLD_WHITE, VARIATION_MARIGOLD_LIGHT_GREEN)
        self.potted_plant_specs.draw_variation = DrawVariation::try_from(ctx.rand_range_int(2, 12))
            .unwrap_or(DrawVariation::VariationMarigoldWhite);
    }

    /// ref: GetStoreItemType (165-178) -- the trial swaps spot 6 for the
    /// "buy the real game" card.
    pub fn get_store_item_type(&self, ctx: &dyn StoreContext, spot_index: i32) -> StoreItem {
        if (self.page as i32) < StorePages::NUM_STORE_PAGES && spot_index < MAX_PAGE_SPOTS {
            if self.page == StorePages::StorePageSlotUpgrades
                && spot_index == 6
                && ctx.is_trial_stage_locked()
            {
                return StoreItem::StoreItemPvz;
            }
            return STORE_ITEM_SPOTS[self.page as usize][spot_index as usize];
        }
        StoreItem::StoreItemInvalid
    }

    /// ref: IsFullVersionOnly (180-189)
    pub fn is_full_version_only(&self, ctx: &dyn StoreContext, item: StoreItem) -> bool {
        if !ctx.is_trial_stage_locked() {
            return false;
        }
        if item == StoreItem::StoreItemPacketUpgrade
            && ctx.purchase(StoreItem::StoreItemPacketUpgrade) >= 2
        {
            return true;
        }
        item == StoreItem::StoreItemPlantTwinsunflower
    }

    /// ref: IsPottedPlant (191-194)
    pub fn is_potted_plant(item: StoreItem) -> bool {
        matches!(
            item,
            StoreItem::StoreItemPottedMarigold1
                | StoreItem::StoreItemPottedMarigold2
                | StoreItem::StoreItemPottedMarigold3
        )
    }

    /// ref: IsComingSoon (196-207)
    pub fn is_coming_soon(&self, ctx: &dyn StoreContext, item: StoreItem) -> bool {
        if self.is_full_version_only(ctx, item) {
            return true;
        }
        if item == StoreItem::StoreItemWheelBarrow {
            return ctx.purchase(StoreItem::StoreItemMushroomGarden) == 0
                && ctx.purchase(StoreItem::StoreItemAquariumGarden) == 0;
        }
        if Self::is_potted_plant(item) {
            return !ctx.has_finished_adventure();
        }
        if item == StoreItem::StoreItemTreeFood {
            return ctx.purchase(StoreItem::StoreItemTreeOfWisdom) == 0
                || ctx.purchase(StoreItem::StoreItemTreeFood) < PURCHASE_COUNT_OFFSET;
        }
        false
    }

    /// ref: IsItemSoldOut (209-227) -- the potted-plant branch compares the
    /// purchase stamp against today's days-since-2000.
    pub fn is_item_sold_out(&self, ctx: &dyn StoreContext, item: StoreItem) -> bool {
        if item == StoreItem::StoreItemInvalid {
            return false;
        }
        if item == StoreItem::StoreItemPacketUpgrade {
            return ctx.purchase(StoreItem::StoreItemPacketUpgrade) >= 4;
        }
        if item == StoreItem::StoreItemFertilizer || item == StoreItem::StoreItemBugSpray {
            return ctx.purchase(item) > PURCHASE_COUNT_OFFSET + 15;
        }
        if item == StoreItem::StoreItemTreeFood {
            return ctx.purchase(StoreItem::StoreItemTreeFood) >= PURCHASE_COUNT_OFFSET + 10;
        }
        if item == StoreItem::StoreItemBonusLawnMower {
            return ctx.purchase(StoreItem::StoreItemBonusLawnMower) >= 2;
        }
        if Self::is_potted_plant(item) {
            return ctx.zen_garden_full() || ctx.purchase(item) == ctx.days_since_2000() as u32;
        }
        ctx.purchase(item) != 0
    }

    /// ref: IsItemUnavailable (229-286) -- the level gates on the plant page.
    pub fn is_item_unavailable(&self, ctx: &dyn StoreContext, item: StoreItem) -> bool {
        if self.easy_buying_cheat {
            return false;
        }
        let level = ctx.player_level();
        if item == StoreItem::StoreItemRoofCleaner {
            return ctx.is_trial_stage_locked() || (!ctx.has_finished_adventure() && level < 42);
        }
        if item == StoreItem::StoreItemPlantGloomshroom || item == StoreItem::StoreItemPlantCattail
        {
            return ctx.is_trial_stage_locked() || (!ctx.has_finished_adventure() && level < 35);
        }
        if item == StoreItem::StoreItemPlantSpikerock || item == StoreItem::StoreItemPlantGoldMagnet
        {
            return !ctx.has_finished_adventure() && level < 41;
        }
        if matches!(
            item,
            StoreItem::StoreItemPlantWintermelon
                | StoreItem::StoreItemPlantCobcannon
                | StoreItem::StoreItemPlantImitater
                | StoreItem::StoreItemFirstaid
        ) {
            return !ctx.has_finished_adventure();
        }
        false
    }

    /// ref: GetStorePosition (288-300)
    pub fn store_position(spot_index: i32) -> (i32, i32) {
        if spot_index <= 3 {
            (ITEM_OFFSET_1_X + ITEM_SIZE * spot_index, ITEM_OFFSET_1_Y)
        } else {
            (
                ITEM_OFFSET_2_X + ITEM_SIZE * (spot_index - 4),
                ITEM_OFFSET_2_Y,
            )
        }
    }

    /// ref: IsPageShown (818-830)
    pub fn is_page_shown(&self, ctx: &dyn StoreContext, page: StorePages) -> bool {
        if ctx.is_trial_stage_locked() {
            return page == StorePages::StorePageSlotUpgrades;
        }
        if ctx.has_finished_adventure() {
            return true;
        }
        if page == StorePages::StorePagePlantUpgrades {
            return ctx.player_level() >= 42;
        }
        if page == StorePages::StorePageZen1 {
            return ctx.player_level() >= 45;
        }
        page != StorePages::StorePageZen2
    }

    /// ref: CanInteractWithButtons (635-638)
    pub fn can_interact_with_buttons(&self) -> bool {
        self.store_time >= 120
            && !self.bubble_click_to_continue
            && self.hatch_timer <= 0
            && !self.wait_for_dialog
    }

    /// ref: SetupForIntro (1179-1185)
    pub fn setup_for_intro(&mut self, dialog_index: i32) {
        self.start_dialog = dialog_index;
        self.hatch_open = false;
        self.back_button.label = "STORE_NEXT_LEVEL_BUTTON";
        self.enable_buttons(false);
    }

    /// ref: EnableButtons (1166-1177)
    pub fn enable_buttons(&mut self, enable: bool) {
        // Legacy force: toggles every button. The screen's own paths use
        // enable_buttons_for, which keeps the C++ arrow gate.
        self.prev_button.mouse_visible = enable;
        self.prev_button.disabled = !enable;
        self.next_button.mouse_visible = enable;
        self.next_button.disabled = !enable;
        self.back_button.mouse_visible = enable;
        self.back_button.disabled = !enable;
    }

    /// ref: EnableButtons (1166-1177) -- the arrows only follow when easy
    /// buying is on, the plant-upgrade page is visible, or the caller is
    /// disabling them; the back plate always follows.
    pub fn enable_buttons_for(&mut self, ctx: &dyn StoreContext, enable: bool) {
        if self.easy_buying_cheat
            || self.is_page_shown(ctx, StorePages::StorePagePlantUpgrades)
            || !enable
        {
            self.prev_button.mouse_visible = enable;
            self.prev_button.disabled = !enable;
            self.next_button.mouse_visible = enable;
            self.next_button.disabled = !enable;
        }
        self.back_button.mouse_visible = enable;
        self.back_button.disabled = !enable;
    }
}

impl StoreScreen {
    /// ref: GetItemCost (882-921) via the ctx's purchase state
    pub fn get_item_cost(&self, ctx: &dyn StoreContext, item: StoreItem) -> i32 {
        item_cost(
            item,
            ctx.purchase(StoreItem::StoreItemBonusLawnMower),
            ctx.purchase(StoreItem::StoreItemPacketUpgrade),
        )
    }

    /// ref: CanAffordItem (923-926)
    pub fn can_afford_item(&self, ctx: &dyn StoreContext, item: StoreItem) -> bool {
        ctx.coins() >= self.get_item_cost(ctx, item)
    }

    /// ref: PurchaseItem (928-1078) -- the entry half. The confirm dialog
    /// comes back through confirm_purchase.
    pub fn purchase_item(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        item: StoreItem,
    ) -> PurchaseDecision {
        let mut host = split_host(ctx, responses);
        self.purchase_item_host(&mut host, item)
    }

    fn purchase_item_host(
        &mut self,
        host: &mut dyn StoreHost,
        item: StoreItem,
    ) -> PurchaseDecision {
        // ref: 930 -- mApp->SetCursor(CURSOR_POINTER)
        host.set_cursor(false);
        self.bubble_count_down = 0;
        host.crazy_dave_stop();
        if !self.can_afford_item(host, item) {
            // ref: 936-943 -- the "not enough money" box
            self.wait_for_dialog = true;
            self.pending_dialog = Some(PendingStoreDialog::NotEnoughMoney);
            return PurchaseDecision::CannotAfford;
        }
        self.wait_for_dialog = true;
        self.pending_dialog = Some(PendingStoreDialog::PurchaseConfirm { item });
        PurchaseDecision::AskConfirm { item }
    }

    /// ref: 958-1076 -- the confirm answer. `accepted` is the Yes button.
    pub fn confirm_purchase(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        item: StoreItem,
        accepted: bool,
    ) {
        let mut host = split_host(ctx, responses);
        self.confirm_purchase_host(&mut host, item, accepted);
    }

    fn confirm_purchase_host(
        &mut self,
        host: &mut dyn StoreHost,
        item: StoreItem,
        accepted: bool,
    ) {
        self.wait_for_dialog = false;
        self.pending_dialog = None;
        if !accepted {
            return;
        }

        // ref: 964
        host.add_coins(-self.get_item_cost(host, item));

        let mut show_upgraded_dialog: Option<i32> = None;
        let mut visit_tree_dialog = false;
        let mut firstaid_bubble = false;

        if item == StoreItem::StoreItemPacketUpgrade {
            // ref: 965-981
            let new_count = host.purchase(item) + 1;
            self.set_purchase(host, item, new_count);
            show_upgraded_dialog = Some(new_count as i32 + 6);
            // ref: 977-980 -- the bank width update runs after the MORE SLOTS
            // box closes, in answer_dialog.
        } else if item == StoreItem::StoreItemBonusLawnMower {
            // ref: 982-985
            let count = host.purchase(item);
            self.set_purchase(host, item, count + 1);
        } else if item == StoreItem::StoreItemRake {
            // ref: 986-989 -- the rake purchase writes a 3 (used count)
            self.set_purchase(host, item, 3);
        } else if item == StoreItem::StoreItemStinkyTheSnail {
            // ref: 990-995 -- stamp = now, 0 becomes 1 (never "not owned")
            let mut stamp = host.now_time() as u32;
            if stamp == 0 {
                stamp = 1;
            }
            self.set_purchase(host, item, stamp);
        } else if item == StoreItem::StoreItemFertilizer || item == StoreItem::StoreItemBugSpray {
            // ref: 996-1003 -- counters live above PURCHASE_COUNT_OFFSET
            let count = host.purchase(item);
            let base = if count < PURCHASE_COUNT_OFFSET {
                PURCHASE_COUNT_OFFSET
            } else {
                count
            };
            self.set_purchase(host, item, base + 5);
        } else if item == StoreItem::StoreItemTreeFood {
            // ref: 1004-1011
            let count = host.purchase(item);
            let base = if count < PURCHASE_COUNT_OFFSET {
                PURCHASE_COUNT_OFFSET
            } else {
                count
            };
            self.set_purchase(host, item, base + 1);
        } else if item == StoreItem::StoreItemTreeOfWisdom {
            // ref: 1012-1037 -- mark owned + the challenge record, then ask
            self.set_purchase(host, item, 1);
            self.set_tree_challenge_record(host);
            visit_tree_dialog = true;
        } else if Self::is_potted_plant(item) {
            // ref: 1038-1044 -- hand the spec over, roll a fresh one, stamp today
            let stamp = host.days_since_2000();
            let spec = self.potted_plant_specs;
            host.add_potted_plant(spec);
            self.roll_marigold_spec(host);
            self.set_purchase(host, item, stamp as u32);
        } else {
            // ref: 1045-1049 -- the plain "owned" flag
            self.set_purchase(host, item, 1);
        }

        // ref: 1051-1054
        if item == StoreItem::StoreItemFirstaid {
            firstaid_bubble = true;
        }

        if let Some(slots) = show_upgraded_dialog {
            // ref: 971-975 -- the "MORE SLOTS!" box
            self.wait_for_dialog = true;
            self.pending_dialog = Some(PendingStoreDialog::Upgraded { new_slots: slots });
        } else if visit_tree_dialog {
            // ref: 1017-1036 -- "visit the tree now?"
            self.wait_for_dialog = true;
            self.pending_dialog = Some(PendingStoreDialog::VisitTree);
        } else if firstaid_bubble {
            self.set_bubble_text_host(host, 3400, 800, false);
        }

        // ref: 1061-1073 -- Morticulturalist when every upgrade plant is owned.
        // The C++ range is the STORE_ITEM ids 0..=8, mapped through
        // SeedType(item + 40) for the HasSeedType calls (cf. DrawItemIcon 404).
        let item_is_plant = (0..=8).contains(&(item as i32));
        let all_plants_owned = (0..=8i32)
            .map(|offset| SeedType::try_from(offset + 40).unwrap_or(SeedType::SeedNone))
            .all(|seed| host.has_seed_type(seed));
        if item_is_plant && all_plants_owned {
            host.give_achievement_morticulturalist();
            self.set_bubble_text_host(host, 4000, 800, false);
        }

        // ref: 1075
        host.write_user_config();
    }

    /// The shell answered one of the pending dialogs.
    pub fn answer_dialog(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        accepted: bool,
    ) {
        let mut host = split_host(ctx, responses);
        self.answer_dialog_host(&mut host, accepted);
    }

    pub fn answer_dialog_host(&mut self, host: &mut dyn StoreHost, accepted: bool) {
        let Some(pending) = self.pending_dialog else {
            return;
        };
        match pending {
            PendingStoreDialog::NotEnoughMoney
            | PendingStoreDialog::FullVersionOnly
            | PendingStoreDialog::BuyPvz => {
                // ref: 943/1150/1158 -- OK closes the box
                self.wait_for_dialog = false;
                self.pending_dialog = None;
            }
            PendingStoreDialog::Upgraded { .. } => {
                // ref: 974-975
                self.wait_for_dialog = false;
                self.pending_dialog = None;
                // ref: 977-980 -- if a board is up, re-measure the seed bank.
                host.seed_bank_update_width();
                // ref: 1056-1059 -- the chooser is told right after the wider
                // bank has been measured, so its bank cards re-lay out with
                // the new slot count.
                host.seed_chooser_update_after_purchase();
            }
            PendingStoreDialog::PurchaseConfirm { item } => {
                self.confirm_purchase_host(host, item, accepted);
            }
            PendingStoreDialog::VisitTree => {
                // ref: 1028-1036
                self.wait_for_dialog = false;
                self.pending_dialog = None;
                if accepted {
                    self.go_to_tree_now = true;
                    self.result = StoreResult::GoToTreeNow;
                }
            }
        }
    }

    /// ref: SetBubbleText (540-545) -- the app stores the text; the store
    /// times the bubble.
    pub fn set_bubble_text(
        &mut self,
        _ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        message_index: i32,
        time: i32,
        click_to_continue: bool,
    ) {
        responses.crazy_dave_talk(message_index);
        self.bubble_count_down = time;
        self.bubble_click_to_continue = click_to_continue;
    }

    fn set_bubble_text_host(
        &mut self,
        host: &mut dyn StoreHost,
        message_index: i32,
        time: i32,
        click_to_continue: bool,
    ) {
        host.crazy_dave_talk(message_index);
        self.bubble_count_down = time;
        self.bubble_click_to_continue = click_to_continue;
    }

    /// purchases live on the profile the ctx fronts; this mirrors the C++
    /// writes through one choke point so shells with interior mutability
    /// only implement the trait, not extra setters.
    fn set_purchase(&self, ctx: &mut dyn StoreContext, item: StoreItem, value: u32) {
        ctx.set_purchase(item, value);
    }

    fn set_tree_challenge_record(&self, ctx: &mut dyn StoreContext) {
        // ref: 1015 -- mChallengeRecords[GAMEMODE_TREE_OF_WISDOM - SURVIVAL_1]
        let index = (GameMode::GamemodeTreeOfWisdom as i32
            - GameMode::GamemodeSurvivalNormalStage1 as i32) as usize;
        ctx.set_challenge_record(index, 1);
    }
}

impl StoreScreen {
    /// ref: UpdateMouse (547-612) -- hover detection + Dave's blurb.
    ///
    /// `mouse` is in store-local coordinates (the C++ subtracts mX/mY).
    pub fn update_mouse(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        mouse: (i32, i32),
    ) {
        let mut host = split_host(ctx, responses);
        self.update_mouse_host(&mut host, mouse);
    }

    fn update_mouse_host(&mut self, host: &mut dyn StoreHost, mouse: (i32, i32)) {
        self.mouse_over_item = StoreItem::StoreItemInvalid;
        // ref: 550 -- the interactivity gate
        if self.store_time < 120
            || self.bubble_click_to_continue
            || self.hatch_timer > 0
            || self.wait_for_dialog
        {
            return;
        }
        let mut show_finger = false;
        for spot in 0..MAX_PAGE_SPOTS {
            let item = self.get_store_item_type(host, spot);
            if item != StoreItem::StoreItemInvalid && !self.is_item_unavailable(host, item) {
                let (item_x, item_y) = Self::store_position(spot);
                // ref: 560 -- the 50x87 hit rect
                if mouse.0 >= item_x
                    && mouse.0 < item_x + 50
                    && mouse.1 >= item_y
                    && mouse.1 < item_y + 87
                {
                    self.mouse_over_item = item;
                    let message = hover_message(
                        item,
                        host.purchase(StoreItem::StoreItemPacketUpgrade),
                    );
                    if message != -1 {
                        // ref: 601-603 -- the same line only refreshes its timer;
                        // a different line restarts Dave's talk.
                        if host.crazy_dave_message_index() != message {
                            self.set_bubble_text_host(host, message, 100, false);
                        } else {
                            self.bubble_count_down = 100;
                        }
                    }
                    // ref: 604
                    show_finger = self.is_full_version_only(host, item)
                        || (!self.is_item_sold_out(host, item)
                            && !self.is_item_unavailable(host, item)
                            && !self.is_coming_soon(host, item));
                    break;
                }
            }
        }
        // ref: 611
        let hand = self.back_button.is_over
            || self.prev_button.is_over
            || self.next_button.is_over
            || show_finger;
        host.set_cursor(hand);
    }

    /// ref: Update (640-791)
    pub fn update(&mut self, ctx: &mut dyn StoreContext, responses: &mut dyn StoreResponses) {
        let mut host = split_host(ctx, responses);
        self.update_host(&mut host);
    }

    pub fn update_host(&mut self, host: &mut dyn StoreHost) {
        // ref: 653-654 -- a modal freezes the world
        if self.wait_for_dialog {
            return;
        }

        // ref: 656-665 -- Dave enters on the first frames
        if host.crazy_dave_state() == CrazyDaveState::CrazyDaveOff {
            let should_preload = if host.is_in_demo_mode() {
                host.updates_since_open() >= 2
            } else {
                self.drawn_once
            };
            if should_preload {
                self.store_preload_host(host);
            }
            return;
        }

        self.store_time += 1;

        // ref: 668-777 -- hatch, intro dialog, bubble countdown, ambient chat
        if host.crazy_dave_state() != CrazyDaveState::CrazyDaveOff
            && host.crazy_dave_state() != CrazyDaveState::CrazyDaveEntering
        {
            if self.hatch_timer > 0 {
                self.hatch_timer -= 1;
                // ref: 673-678 + 715-720 -- each button follows the car shake
                self.offset_buttons(-self.shake_x, -self.shake_y);
                // ref: 696-713 -- the simplified shake (the C++ dead code block
                // 680-694 collapses to: shake Y while the hatch bangs, 0 after)
                if self.hatch_timer == 0 {
                    self.enable_buttons_for(host, true);
                    self.shake_x = 0;
                    self.shake_y = 0;
                } else {
                    self.shake_x = 0;
                    self.shake_y = if self.hatch_timer > 35 {
                        host.rand_range_int(1, 3)
                    } else {
                        0
                    };
                }
                self.offset_buttons(self.shake_x, self.shake_y);
            } else if self.start_dialog != -1 {
                // ref: 722-726
                let dialog = self.start_dialog;
                self.set_bubble_text_host(host, dialog, 0, true);
                self.start_dialog = -1;
            } else if !self.bubble_click_to_continue {
                if self.bubble_count_down > 0 {
                    self.bubble_count_down -= 1;
                    if self.bubble_count_down == 0 {
                        // ref: 734-744 -- hold at 1 while Dave's voice plays
                        if host.dave_voice_playing() {
                            self.bubble_count_down = 1;
                        } else {
                            host.crazy_dave_stop();
                        }
                    }
                } else {
                    // ref: 748-774 -- the weighted ambient chatter
                    self.ambient_speech_count_down -= 1;
                    if self.ambient_speech_count_down <= 0 {
                        let mut weights = [100i32; 4];
                        for (i, w) in weights.iter_mut().enumerate() {
                            let message = 2015 + i as i32;
                            if self.previous_ambient_speech_index == message {
                                *w = 0;
                            } else if i == 3 {
                                *w = if host.has_finished_adventure() { 20 } else { 0 };
                            }
                        }
                        let picked = self.pick_weighted(host, &weights);
                        let message = 2015 + picked as i32;
                        self.previous_ambient_speech_index = message;
                        self.set_bubble_text_host(host, message, 800, false);
                        self.ambient_speech_count_down = host.rand_range_int(500, 1000);
                    }
                }
            }
        }

        let mouse = host.last_mouse_local();
        self.update_mouse_host(host, mouse);

        // ref: 781-785 -- trial unlock while open
        if self.can_interact_with_buttons()
            && self.trial_locked_when_store_opened
            && !host.is_trial_stage_locked()
        {
            self.purchased_full_version = true;
            self.result = StoreResult::PurchasedFullVersion;
        }
    }

    fn offset_buttons(&mut self, dx: i32, dy: i32) {
        for button in [
            &mut self.back_button,
            &mut self.prev_button,
            &mut self.next_button,
        ] {
            button.x += dx;
            button.y += dy;
        }
    }

    /// ref: PvzpPickFromWeightedArray (PvzpCommon.cpp:118-143) -- Sexy::Rand
    /// based; the ctx rand is that stream.
    fn pick_weighted(&self, host: &mut dyn StoreHost, weights: &[i32]) -> usize {
        let total: i32 = weights.iter().sum();
        debug_assert!(total > 0);
        let mut roll = host.rand(total);
        for (i, w) in weights.iter().enumerate() {
            roll -= *w;
            if roll < 0 {
                return i;
            }
        }
        0
    }

    /// ref: StorePreload (614-633) -- resource warm-up is the renderer's job;
    /// the store only reports the gate.
    pub fn store_preload(&mut self, responses: &mut dyn StoreResponses) {
        responses.crazy_dave_enter();
    }

    fn store_preload_host(&mut self, host: &mut dyn StoreHost) {
        host.crazy_dave_enter();
        // ref: 620-632 -- PreloadPlantResources(garlic + the upgrade plants)
        // is renderer-side; CrazyDaveEnter is the only logic half here.
    }

    /// ref: ButtonPress (812-816)
    pub fn button_press(&mut self, responses: &mut dyn StoreResponses, id: StoreButtonId) {
        if id != StoreButtonId::Prev && id != StoreButtonId::Next {
            responses.play_sound(StoreSound::ButtonClick);
        }
    }

    /// ref: ButtonDepress (832-863)
    pub fn button_depress(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        id: StoreButtonId,
    ) {
        let mut host = split_host(ctx, responses);
        self.button_depress_host(&mut host, id);
    }

    pub fn button_depress_host(&mut self, host: &mut dyn StoreHost, id: StoreButtonId) {
        match id {
            StoreButtonId::Back => {
                // ref: 834-835
                self.result = StoreResult::BackToMenu;
            }
            StoreButtonId::Prev | StoreButtonId::Next => {
                self.hatch_timer = 50;
                host.play_sound(StoreSound::HatchbackClose);
                self.bubble_count_down = 0;
                host.crazy_dave_stop();
                self.enable_buttons_for(host, false);
                loop {
                    if id == StoreButtonId::Prev {
                        let prev = StorePages::try_from(self.page as i32 - 1)
                            .unwrap_or(StorePages::StorePageZen2);
                        self.page = prev;
                        if (self.page as i32) < StorePages::StorePageSlotUpgrades as i32 {
                            self.page = StorePages::StorePageZen2;
                        }
                    } else {
                        let next = self.page as i32 + 1;
                        if next >= StorePages::NUM_STORE_PAGES {
                            self.page = StorePages::StorePageSlotUpgrades;
                        } else {
                            self.page = StorePages::try_from(next)
                                .unwrap_or(StorePages::StorePageSlotUpgrades);
                        }
                    }
                    if self.is_page_shown(host, self.page) {
                        break;
                    }
                }
            }
        }
    }

    /// ref: KeyDown (865-880) -- ESC = back; space/return advance the bubble.
    pub fn key_down(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        key: u32,
    ) {
        let mut host = split_host(ctx, responses);
        self.key_down_host(&mut host, key);
    }

    pub fn key_down_host(&mut self, host: &mut dyn StoreHost, key: u32) {
        const KEYCODE_ESCAPE: u32 = 0x1B;
        const KEYCODE_SPACE: u32 = 0x20;
        const KEYCODE_RETURN: u32 = 0x0D;
        if key == KEYCODE_ESCAPE {
            self.button_depress_host(host, StoreButtonId::Back);
            return;
        }
        if self.bubble_click_to_continue && (key == KEYCODE_SPACE || key == KEYCODE_RETURN) {
            self.advance_crazy_dave_dialog_host(host);
        }
    }

    /// ref: AdvanceCrazyDaveDialog (1080-1128)
    pub fn advance_crazy_dave_dialog(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
    ) {
        let mut host = split_host(ctx, responses);
        self.advance_crazy_dave_dialog_host(&mut host);
    }

    pub fn advance_crazy_dave_dialog_host(&mut self, host: &mut dyn StoreHost) {
        if !self.bubble_click_to_continue {
            return;
        }
        // ref: 1086-1091 -- the store intro pops the hatch
        if host.crazy_dave_message_index() == 3100 {
            self.hatch_timer = 150;
            self.hatch_open = true;
            host.play_sound(StoreSound::HatchbackOpen);
        }
        if !host.advance_crazy_dave_text() {
            host.crazy_dave_stop();
            self.bubble_click_to_continue = false;
            self.bubble_count_down = 500;
            if self.hatch_timer == 0 {
                self.enable_buttons_for(host, true);
            }
        } else {
            let index = host.crazy_dave_message_index();
            self.set_bubble_text_host(host, index, 0, true);
        }

        // ref: 1107-1127 -- the message side effects
        let message = host.crazy_dave_message_index();
        if message == 303 || message == 606 || message == 2601 {
            self.hatch_timer = 150;
            self.hatch_open = true;
            host.play_sound(StoreSound::HatchbackOpen);
        } else if message == 603 {
            // ref: 1114-1123 -- the magic taco diamond
            host.set_needs_magic_taco_reward(false);
            host.write_user_config();
            host.play_sound(StoreSound::Diamond);
            let mut coin = Coin::default();
            coin.initialize(
                80.0,
                520.0,
                pvz_core::enums::CoinType::CoinDiamond,
                pvz_core::enums::CoinMotion::CoinMotionFromPresent,
            );
            coin.vel_x = 0.0;
            coin.vel_y = -5.0;
            self.coins.push(coin);
        } else if message == 902 || message == 1002 {
            // ref: 1124-1127
            host.add_coins(100);
        }
    }

    /// ref: MouseDown (1130-1164) -- the whole click routing.
    pub fn mouse_down(
        &mut self,
        ctx: &mut dyn StoreContext,
        responses: &mut dyn StoreResponses,
        x: i32,
        y: i32,
    ) -> MouseDownOutcome {
        let mut host = split_host(ctx, responses);
        self.mouse_down_host(&mut host, x, y)
    }

    pub fn mouse_down_host(
        &mut self,
        host: &mut dyn StoreHost,
        x: i32,
        y: i32,
    ) -> MouseDownOutcome {
        if self.bubble_click_to_continue {
            self.advance_crazy_dave_dialog_host(host);
            return MouseDownOutcome::BubbleAdvanced;
        }
        if !self.can_interact_with_buttons() {
            return MouseDownOutcome::Ignored;
        }
        for spot in 0..MAX_PAGE_SPOTS {
            let item = self.get_store_item_type(host, spot);
            if item == StoreItem::StoreItemInvalid {
                continue;
            }
            let (item_x, item_y) = Self::store_position(spot);
            if x >= item_x && x < item_x + 50 && y >= item_y && y < item_y + 87 {
                if self.is_full_version_only(host, item) {
                    // ref: 1146-1151
                    self.wait_for_dialog = true;
                    self.pending_dialog = Some(PendingStoreDialog::FullVersionOnly);
                    return MouseDownOutcome::DialogOpened;
                }
                if item == StoreItem::StoreItemPvz {
                    // ref: 1152-1158
                    self.wait_for_dialog = true;
                    self.pending_dialog = Some(PendingStoreDialog::BuyPvz);
                    return MouseDownOutcome::DialogOpened;
                }
                if !self.is_item_sold_out(host, item)
                    && !self.is_item_unavailable(host, item)
                    && !self.is_coming_soon(host, item)
                {
                    let _ = self.purchase_item_host(host, item);
                    return MouseDownOutcome::PurchaseStarted;
                }
                return MouseDownOutcome::Ignored;
            }
        }
        MouseDownOutcome::Ignored
    }

    /// Refresh is_over for all three buttons from a store-local point.
    pub fn refresh_button_hover(&mut self, x: i32, y: i32) {
        self.back_button.is_over = self.back_button.mouse_visible && self.back_button.contains(x, y);
        self.prev_button.is_over = self.prev_button.mouse_visible && self.prev_button.contains(x, y);
        self.next_button.is_over = self.next_button.mouse_visible && self.next_button.contains(x, y);
    }

    /// Which button a store-local point is on (disabled/hidden plates do not answer).
    pub fn button_at(&self, x: i32, y: i32) -> Option<StoreButtonId> {
        for (id, button) in [
            (StoreButtonId::Back, &self.back_button),
            (StoreButtonId::Prev, &self.prev_button),
            (StoreButtonId::Next, &self.next_button),
        ] {
            if !button.disabled && button.mouse_visible && button.contains(x, y) {
                return Some(id);
            }
        }
        None
    }

    /// ref: ButtonWidget::MouseDown/MouseUp -- the pressed state.
    pub fn set_button_down(&mut self, id: StoreButtonId, down: bool) {
        match id {
            StoreButtonId::Back => self.back_button.is_down = down,
            StoreButtonId::Prev => self.prev_button.is_down = down,
            StoreButtonId::Next => self.next_button.is_down = down,
        }
    }
}

/// ref: the StoreScreen_Back/Prev/Next ids (StoreScreen.h:44-48)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreButtonId {
    Back,
    Prev,
    Next,
}

/// What mouse_down wants the shell to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseDownOutcome {
    BubbleAdvanced,
    DialogOpened,
    PurchaseStarted,
    Ignored,
}
