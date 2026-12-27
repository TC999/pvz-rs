//! Grid items: portals, scary pots, rakes, I-Zombie brains, ladders, craters.
//!
//! Clean-room translation of the logic in `src/Lawn/GridItem.cpp`
//! (`Update` dispatch 559-589, `UpdatePortal` 477-504, `ClosePortal`/
//! `IsOpenPortal` 453-475, `UpdateScaryPot` 506-540, `UpdateBrain`
//! 542-557, `RakeFindZombie`/`UpdateRake` 591-644, `GridItemDie` 65-81).
//! Reanimation/particle/foley interactions go through the `GridItemView`
//! and `GridItemBoard` traits so the state machines stay headless.

use crate::enums::{GridItemState, GridItemType, SeedType};
use crate::rect::Rect;

/// ref: NUM_MOTION_TRAIL_FRAMES
pub const NUM_MOTION_TRAIL_FRAMES: usize = 12;

/// ref: MotionTrailFrame
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MotionTrailFrame {
    pub pos_x: f32,
    pub pos_y: f32,
    pub anim_time: f32,
}

/// ref: class GridItem fields
#[derive(Debug, Clone)]
pub struct GridItem {
    pub grid_item_type: GridItemType,
    pub grid_item_state: GridItemState,
    pub grid_x: i32,
    pub grid_y: i32,
    pub grid_item_counter: i32,
    pub render_order: i32,
    pub dead: bool,
    pub pos_x: f32,
    pub pos_y: f32,
    pub goal_x: f32,
    pub goal_y: f32,
    pub zombie_type: Option<crate::enums::ZombieType>,
    pub seed_type: Option<SeedType>,
    /// ref: mScaryPotType -- which payload a scary pot holds.
    pub scary_pot_type: crate::enums::ScaryPotType,
    pub highlighted: bool,
    pub transparent_counter: i32,
    pub sun_count: i32,
    pub motion_trail_frames: [MotionTrailFrame; NUM_MOTION_TRAIL_FRAMES],
    pub motion_trail_count: i32,
    /// view attachment handles (reanim + particle), opaque to logic
    pub reanim_alive: bool,
    pub particle_alive: bool,
}

impl Default for GridItem {
    fn default() -> Self {
        Self {
            grid_item_type: GridItemType::GriditemNone,
            grid_item_state: GridItemState::GriditemStateNormal,
            grid_x: 0,
            grid_y: 0,
            grid_item_counter: 0,
            render_order: 0,
            dead: false,
            pos_x: 0.0,
            pos_y: 0.0,
            goal_x: 0.0,
            goal_y: 0.0,
            zombie_type: None,
            seed_type: None,
            scary_pot_type: crate::enums::ScaryPotType::ScarypotNone,
            highlighted: false,
            transparent_counter: 0,
            sun_count: 0,
            motion_trail_frames: [MotionTrailFrame::default(); NUM_MOTION_TRAIL_FRAMES],
            motion_trail_count: 0,
            reanim_alive: false,
            particle_alive: false,
        }
    }
}

/// Zombie probe the rake needs.
#[derive(Debug, Clone, Copy)]
pub struct RakeZombieRef {
    pub dead_or_dying: bool,
    pub is_bobsled_team_with_sled: bool,
    pub row: i32,
    pub effected_by_damage: bool,
    pub rect: Rect,
}

/// Board services (plant scan for scare-pot transparency, zombie scan).
pub trait GridItemBoard {
    /// Live, non-dead plants as (seed_type, col, row, not_on_ground).
    /// ref: the mPlants scan in UpdateScaryPot
    fn plantern_near(&self, grid_x: i32, grid_y: i32) -> bool;
    /// Zombies in scan order. // ref: the mZombies loop in RakeFindZombie
    fn zombies(&self) -> Vec<RakeZombieRef>;
    /// ref: mApp->mCheatKeys && SHIFT pressed
    fn shift_cheat_held(&self) -> bool;
    /// Rake hit applies 1800 damage. // ref: aZombie->TakeDamage(1800, 0U)
    fn rake_damage_zombie(&mut self, zombie_index: usize, damage: i32);
}

/// Reanimation/particle view hooks (portal anim states, foley).
pub trait GridItemView {
    /// ref: aPortalReanim->mLoopCount > 0 (appear/disappear finished)
    fn reanim_loop_count(&self) -> i32;
    /// ref: aPortalReanim->mLoopType == REANIM_PLAY_ONCE_AND_HOLD
    fn reanim_is_play_once_and_hold(&self) -> bool;
    /// ref: PlayReanim(...) calls
    fn play_reanim(&mut self, layer: &str);
    /// ref: ShouldTriggerTimedEvent(0.8f) — rake swing hit moment
    fn should_trigger_timed_event(&self, fraction: f32) -> bool;
    /// ref: mApp->PlayFoley / AddPvzpParticle side effects
    fn on_event(&mut self, event: GridItemEvent);
}

/// View events the logic emits (sound/particle/anim-rate side effects).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridItemEvent {
    PortalOpened,
    PortalPulseStarted,
    RakeSwingStarted,
    RakeHit,
}

impl GridItem {
    /// ref: GridItemDie (GridItem.cpp:65-81)
    pub fn die(&mut self, view: &mut dyn GridItemView) {
        self.dead = true;
        if self.reanim_alive {
            self.reanim_alive = false;
        }
        if self.particle_alive {
            self.particle_alive = false;
        }
        let _ = view;
    }

    /// ref: IsOpenPortal (GridItem.cpp:471-475)
    pub fn is_open_portal(&self) -> bool {
        self.grid_item_state != GridItemState::GriditemStatePortalClosed
            && matches!(
                self.grid_item_type,
                GridItemType::GriditemPortalCircle | GridItemType::GriditemPortalSquare
            )
    }

    /// ref: ClosePortal (GridItem.cpp:453-469)
    pub fn close_portal(&mut self, view: &mut dyn GridItemView) {
        view.play_reanim("anim_dissapear");
        self.particle_alive = false;
        self.grid_item_state = GridItemState::GriditemStatePortalClosed;
    }

    /// ref: UpdatePortal (GridItem.cpp:477-504)
    pub fn update_portal(&mut self, view: &mut dyn GridItemView) {
        if self.grid_item_state == GridItemState::GriditemStatePortalClosed {
            if view.reanim_loop_count() > 0 {
                self.die(view);
            }
        } else if view.reanim_is_play_once_and_hold() && view.reanim_loop_count() > 0 {
            view.play_reanim("anim_pulse");
            self.particle_alive = true; // portal circle/square particle
            view.on_event(GridItemEvent::PortalPulseStarted);
        }
    }

    /// ref: UpdateScaryPot (GridItem.cpp:506-540)
    pub fn update_scary_pot(&mut self, board: &dyn GridItemBoard) {
        if board.shift_cheat_held() {
            if self.transparent_counter < 50 {
                self.transparent_counter += 1;
            }
            return;
        }

        // a plantern within 1 cell makes the pot transparent
        if board.plantern_near(self.grid_x, self.grid_y) {
            if self.transparent_counter < 50 {
                self.transparent_counter += 1;
            }
            return;
        }

        if self.transparent_counter > 0 {
            self.transparent_counter -= 1;
        }
    }

    /// ref: UpdateBrain (GridItem.cpp:542-557)
    pub fn update_brain(&mut self) {
        if self.grid_item_state == GridItemState::GriditemStateBrainSquished {
            self.grid_item_counter -= 1;
            if self.grid_item_counter <= 0 {
                self.dead = true;
            }
        }

        if self.transparent_counter > 0 {
            self.transparent_counter -= 1;
        }
    }

    /// ref: RakeFindZombie (GridItem.cpp:591-610). Returns the zombie index
    /// into the board's zombie list (view/board applies the damage).
    pub fn rake_find_zombie(&self, board: &dyn GridItemBoard) -> Option<usize> {
        let rake_rect = Rect::new(self.pos_x as i32, self.pos_y as i32, 63, 80);
        for (idx, z) in board.zombies().iter().enumerate() {
            if z.dead_or_dying
                || z.is_bobsled_team_with_sled
                || z.row - self.grid_y != 0
                || !z.effected_by_damage
            {
                continue;
            }
            // ref: GetRectOverlap(aRakeRect, aZombieRect) >= 0
            if Rect::overlap(&rake_rect, &z.rect) >= 0 {
                return Some(idx);
            }
        }
        None
    }

    /// ref: UpdateRake (GridItem.cpp:612-644)
    pub fn update_rake(&mut self, board: &mut dyn GridItemBoard, view: &mut dyn GridItemView) {
        if self.grid_item_state == GridItemState::GriditemStateRakeAttracting
            || self.grid_item_state == GridItemState::GriditemStateRakeWaiting
        {
            if self.rake_find_zombie(board).is_some() {
                // ref: aRakeReanim->mAnimRate = 20.0f + counter/state/foley
                self.grid_item_counter = 200;
                self.grid_item_state = GridItemState::GriditemStateRakeTriggered;
                view.on_event(GridItemEvent::RakeSwingStarted);
            }
        } else if self.grid_item_state == GridItemState::GriditemStateRakeTriggered {
            if view.should_trigger_timed_event(0.8) {
                if let Some(idx) = self.rake_find_zombie(board) {
                    board.rake_damage_zombie(idx, 1800);
                    view.on_event(GridItemEvent::RakeHit);
                }
            }

            self.grid_item_counter -= 1;
            if self.grid_item_counter == 0 {
                self.die(view);
            }
        }
    }

    /// ref: Update dispatch (GridItem.cpp:559-589)
    pub fn update(&mut self, board: &mut dyn GridItemBoard, view: &mut dyn GridItemView) {
        match self.grid_item_type {
            GridItemType::GriditemPortalCircle | GridItemType::GriditemPortalSquare => {
                self.update_portal(view);
            }
            GridItemType::GriditemScaryPot => {
                self.update_scary_pot(board);
            }
            GridItemType::GriditemRake => {
                self.update_rake(board, view);
            }
            GridItemType::GriditemIzombieBrain => {
                self.update_brain();
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    struct TestBoard {
        plantern: bool,
        zombies: Vec<RakeZombieRef>,
        shift: bool,
        damage: Vec<(usize, i32)>,
    }

    impl TestBoard {
        fn new() -> Self {
            Self {
                plantern: false,
                zombies: Vec::new(),
                shift: false,
                damage: Vec::new(),
            }
        }
    }

    impl GridItemBoard for TestBoard {
        fn plantern_near(&self, _x: i32, _y: i32) -> bool {
            self.plantern
        }
        fn zombies(&self) -> Vec<RakeZombieRef> {
            self.zombies.clone()
        }
        fn shift_cheat_held(&self) -> bool {
            self.shift
        }
        fn rake_damage_zombie(&mut self, zombie_index: usize, damage: i32) {
            self.damage.push((zombie_index, damage));
        }
    }

    #[derive(Default)]
    struct TestView {
        loop_count: i32,
        play_once_hold: bool,
        played: Vec<String>,
        events: Vec<GridItemEvent>,
        timed_event: bool,
    }

    impl GridItemView for TestView {
        fn reanim_loop_count(&self) -> i32 {
            self.loop_count
        }
        fn reanim_is_play_once_and_hold(&self) -> bool {
            self.play_once_hold
        }
        fn play_reanim(&mut self, layer: &str) {
            self.played.push(layer.to_string());
        }
        fn should_trigger_timed_event(&self, _fraction: f32) -> bool {
            self.timed_event
        }
        fn on_event(&mut self, event: GridItemEvent) {
            self.events.push(event);
        }
    }

    fn rake_zombie(x: f32, row: i32) -> RakeZombieRef {
        RakeZombieRef {
            dead_or_dying: false,
            is_bobsled_team_with_sled: false,
            row,
            effected_by_damage: true,
            rect: Rect::new(x as i32, 0, 40, 80),
        }
    }

    fn rake_item() -> GridItem {
        let mut gi = GridItem::default();
        gi.grid_item_type = GridItemType::GriditemRake;
        gi.grid_item_state = GridItemState::GriditemStateRakeWaiting;
        gi.pos_x = 100.0;
        gi.pos_y = 100.0;
        gi.grid_y = 0;
        gi
    }

    #[test]
    fn rake_triggers_and_hits_for_1800() {
        let mut board = TestBoard::new();
        board.zombies = vec![rake_zombie(120.0, 0)]; // overlaps rake rect (63x80 at 100)
        let mut view = TestView::default();
        let mut rake = rake_item();

        rake.update(&mut board, &mut view);
        assert_eq!(
            rake.grid_item_state,
            GridItemState::GriditemStateRakeTriggered
        );
        assert_eq!(rake.grid_item_counter, 200);
        assert!(view.events.contains(&GridItemEvent::RakeSwingStarted));

        // the swing lands at the 0.8 timed event
        view.timed_event = true;
        rake.update(&mut board, &mut view);
        assert_eq!(board.damage, vec![(0, 1800)]);
        assert!(view.events.contains(&GridItemEvent::RakeHit));
    }

    #[test]
    fn rake_ignores_dead_or_wrong_row() {
        let mut board = TestBoard::new();
        let mut z = rake_zombie(120.0, 0);
        z.dead_or_dying = true;
        board.zombies = vec![z];
        let mut view = TestView::default();
        let mut rake = rake_item();
        rake.update(&mut board, &mut view);
        assert_eq!(
            rake.grid_item_state,
            GridItemState::GriditemStateRakeWaiting
        );
    }

    #[test]
    fn rake_dies_after_200_ticks() {
        let mut board = TestBoard::new();
        board.zombies = vec![rake_zombie(120.0, 0)];
        let mut view = TestView::default();
        let mut rake = rake_item();
        rake.update(&mut board, &mut view); // trigger
        for _ in 0..200 {
            rake.update(&mut board, &mut view);
            if rake.dead {
                break;
            }
        }
        assert!(rake.dead);
    }

    #[test]
    fn scary_pot_transparent_near_plantern() {
        let mut board = TestBoard::new();
        let mut pot = GridItem {
            grid_item_type: GridItemType::GriditemScaryPot,
            grid_y: 2,
            grid_x: 3,
            ..Default::default()
        };
        // no plantern: counter decays to 0
        pot.update_scary_pot(&board);
        assert_eq!(pot.transparent_counter, 0);
        // plantern adjacent: counter climbs (cap 50)
        board.plantern = true;
        for _ in 0..60 {
            pot.update_scary_pot(&board);
        }
        assert_eq!(pot.transparent_counter, 50);
    }

    #[test]
    fn portal_closes_then_dies_after_disappear_anim() {
        let mut view = TestView::default();
        let mut portal = GridItem {
            grid_item_type: GridItemType::GriditemPortalCircle,
            grid_item_state: GridItemState::GriditemStateNormal,
            reanim_alive: true,
            particle_alive: true,
            ..Default::default()
        };
        assert!(portal.is_open_portal());
        portal.close_portal(&mut view);
        assert_eq!(
            portal.grid_item_state,
            GridItemState::GriditemStatePortalClosed
        );
        assert!(!portal.is_open_portal());
        assert!(!portal.particle_alive);

        // disappearance anim finished → die
        view.loop_count = 1;
        portal.update_portal(&mut view);
        assert!(portal.dead);
        assert!(!portal.reanim_alive);
    }

    #[test]
    fn portal_pulses_after_appear() {
        let mut view = TestView {
            play_once_hold: true,
            loop_count: 1,
            ..Default::default()
        };
        let mut portal = GridItem {
            grid_item_type: GridItemType::GriditemPortalSquare,
            grid_item_state: GridItemState::GriditemStateNormal,
            ..Default::default()
        };
        portal.update_portal(&mut view);
        assert!(view.played.contains(&"anim_pulse".to_string()));
        assert!(portal.particle_alive);
        assert!(view.events.contains(&GridItemEvent::PortalPulseStarted));
    }

    #[test]
    fn brain_squished_counts_down_to_death() {
        let mut brain = GridItem {
            grid_item_type: GridItemType::GriditemIzombieBrain,
            grid_item_state: GridItemState::GriditemStateBrainSquished,
            grid_item_counter: 5,
            transparent_counter: 3,
            ..Default::default()
        };
        for _ in 0..5 {
            brain.update_brain();
        }
        assert!(brain.dead);
        // transparent counter also drained
        assert_eq!(brain.transparent_counter, 0);
    }
}
