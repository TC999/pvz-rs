// SPDX-License-Identifier: LGPL-3.0-or-later
//! The profile picker: the box the "change user" wood sign opens, plus the
//! name-entry box behind "create" and "rename".
//!
//! Clean-room translation of `src/Lawn/Widget/UserDialog.cpp` (196 lines) and
//! `NewUserDialog.cpp` (121 lines). The C++ builds both on `LawnDialog`; this
//! port composes the same box from `pvz_ui::dialog` and adds the list / edit
//! field the two dialogs own.
//!
//! Every method cites its C++ line range.

use pvz_core::rect::Rect;

use crate::dialog::{ButtonMode, DialogFonts, LawnDialog};
use crate::widget::{rect_contains, Canvas};

/// ref: `GetLeft()` (LawnDialog.cpp:83-86) -- content + background insets
pub const CONTENT_LEFT: i32 = 36;
/// ref: `GetTop()` (93-96) -- the insets plus the header band
pub const CONTENT_TOP: i32 = 35 + 99;
/// ref: UserDialog.cpp:86 -- `mUserList->Resize(GetLeft() + 30, GetTop() + 4,
/// GetWidth() - 60, 200)`
pub const LIST_INSET_X: i32 = 30;
pub const LIST_Y_OFFSET: i32 = 4;
pub const LIST_HEIGHT: i32 = 200;
/// ref: 48 -- `mUserList->mItemHeight = 24`
pub const ITEM_HEIGHT: i32 = 24;
/// ref: 72 -- the list stops offering "create" at eight profiles
pub const MAX_LISTED_USERS: usize = 8;
/// ref: 78 -- `CalcSize(210, 270)`
pub const LIST_EXTRA: (i32, i32) = (210, 270);
/// ref: NewUserDialog.cpp:41-43 -- `mMaxChars = 12`, `CalcSize(110, 40)`
pub const MAX_NAME_CHARS: usize = 12;
pub const NAME_EXTRA: (i32, i32) = (110, 40);
/// ref: NewUserDialog.cpp:69 -- the edit field
pub const EDIT_HEIGHT: i32 = 28;

/// ref: `gUserListWidgetColors` (UserDialog.cpp:31-38)
pub const LIST_BACKGROUND: u32 = 0xFF_17_18_23;
pub const LIST_OUTLINE: u32 = 0xFF_00_00_00;
pub const LIST_TEXT: u32 = 0xFF_EB_E1_B4;
/// ref: `gUserListWidgetColors.mHilite` (35) -- the hovered line's text colour
pub const LIST_HILITE_TEXT: u32 = 0xFF_FF_FF_FF;
/// ref: `gUserListWidgetColors.mSelect` (36) -- the selected line's background.
/// `mSelectText` is `std::nullopt` there, so the selected text keeps `LIST_TEXT`.
pub const LIST_SELECTED_BACKGROUND: u32 = 0xFF_14_B4_0F;
/// ref: FONT_BRIANNETOD16 (44)
pub const FONT_LIST: &str = "FONT_BRIANNETOD16";

/// The "(Create a New User)" line. // ref: 74
///
/// The C++ builds every label with `GetString("KEY", "default")`; the port
/// keeps the `[KEY]` marker and the shipped English default side by side so a
/// missing table entry falls back to the default instead of painting
/// `<Missing KEY>` (StringTable::translate reports the hole, which is what a
/// debug build wants but not what a player should read).
pub const CREATE_NEW_USER: &str = "[CREATE_NEW_USER]";
pub const CREATE_NEW_USER_DEFAULT: &str = "(Create a New User)";
/// ref: 41 -- the header
pub const USER_DIALOG_HEADER: &str = "[WHO_ARE_YOU]";
pub const USER_DIALOG_HEADER_DEFAULT: &str = "WHO ARE YOU?";
/// ref: NewUserDialog.cpp:33-34
pub const NEW_USER_HEADER: &str = "[NEW_USER]";
pub const NEW_USER_HEADER_DEFAULT: &str = "NEW USER";
pub const RENAME_USER_HEADER: &str = "[RENAME_USER]";
pub const RENAME_USER_HEADER_DEFAULT: &str = "RENAME USER";
/// ref: NewUserDialog.cpp:34
pub const PLEASE_ENTER_NAME: &str = "[PLEASE_ENTER_NAME]";
pub const PLEASE_ENTER_NAME_DEFAULT: &str = "Please enter your name:";
/// ref: the `Dialogs` ids (ConstEnums.h:299-304)
pub const USER_DIALOG_ID: i32 = 29;
pub const CREATE_USER_DIALOG_ID: i32 = 30;
pub const RENAME_USER_DIALOG_ID: i32 = 32;

/// ref: UserDialog.cpp:50-51 -- the two extra stone buttons
pub const RENAME_BUTTON: &str = "[RENAME_BUTTON]";
pub const RENAME_BUTTON_DEFAULT: &str = "Rename";
pub const DELETE_BUTTON: &str = "[DELETE_BUTTON]";
pub const DELETE_BUTTON_DEFAULT: &str = "Delete";

/// Resolve a `[KEY]` label against a lookup, falling back to the shipped
/// English default when the table has no entry for it.
///
/// // ref: `GetString(key, default)` (SexyAppBase) -- the C++ hands every label a
/// default for exactly this reason. `StringTable::translate` returns
/// `<Missing KEY>` instead, so the fallback has to be spelled out here.
pub fn localized(lookup: &dyn Fn(&str) -> String, key: &str, default: &str) -> String {
    let text = lookup(key);
    if is_missing(&text, key) {
        default.to_string()
    } else {
        text
    }
}

/// Whether a lookup result means "the table has no entry".
///
/// Two spellings reach this: `StringTable::translate`'s `<Missing KEY>` and a
/// lookup that simply hands the marker back (the app does that while
/// `properties/LawnStrings.txt` is not loaded yet).
fn is_missing(resolved: &str, key: &str) -> bool {
    resolved.starts_with("<Missing ") || resolved == key
}

/// The same fallback for a string a screen already holds.
///
/// Used by the picker / name box when their own labels are drawn from a
/// `&str` field rather than a table lookup.
pub fn localized_str(lookup: &dyn Fn(&str) -> String, text: &str) -> String {
    let resolved = lookup(text);
    if is_missing(&resolved, text) {
        match text {
            CREATE_NEW_USER => CREATE_NEW_USER_DEFAULT.to_string(),
            USER_DIALOG_HEADER => USER_DIALOG_HEADER_DEFAULT.to_string(),
            NEW_USER_HEADER => NEW_USER_HEADER_DEFAULT.to_string(),
            RENAME_USER_HEADER => RENAME_USER_HEADER_DEFAULT.to_string(),
            PLEASE_ENTER_NAME => PLEASE_ENTER_NAME_DEFAULT.to_string(),
            RENAME_BUTTON => RENAME_BUTTON_DEFAULT.to_string(),
            DELETE_BUTTON => DELETE_BUTTON_DEFAULT.to_string(),
            other => other.to_string(),
        }
    } else {
        resolved
    }
}

/// What the picker asked the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserAction {
    None,
    /// ref: `FinishUserDialog(true)` (LawnApp.cpp:736-758) -- switch profile
    Select,
    /// ref: 157 -- the last list line opens the create box
    Create,
    /// ref: 178 -- the rename button
    Rename,
    /// ref: 182 -- the delete button
    Delete,
    /// the cancel button / escape
    Cancel,
}

/// The profile list box. // ref: `class UserDialog` (UserDialog.h)
#[derive(Debug, Clone)]
pub struct UserDialog {
    pub box_dialog: LawnDialog,
    /// the profile names, in the C++ map order
    pub names: Vec<String>,
    /// ref: `mNumUsers` -- the real profiles (the create line is not one)
    pub num_users: i32,
    /// ref: `mUserList->mSelectIdx`
    pub selected: i32,
    /// the list rect, filled in by `layout`
    pub list_rect: Rect,
    pub rename_rect: Rect,
    pub delete_rect: Rect,
    /// the name typed into the create / rename box
    pub edit_text: String,
    /// the edit field rect
    pub edit_rect: Rect,
    /// `true` when this is the rename box rather than the create box
    pub rename_mode: bool,
    /// ref: UserDialog.cpp:50-51 -- the two stone buttons' labels
    pub rename_label: String,
    pub delete_label: String,
    /// ref: `mRenameButton->mIsDown` / `mDeleteButton->mIsDown` -- the stone
    /// plate that is being held. A click only counts when the release lands on
    /// the same plate (`ButtonWidget::MouseUp`, 286-294), so the press state has
    /// to outlive the event.
    pub rename_down: bool,
    pub delete_down: bool,
    /// ref: `mIsOver` -- the plate the pointer is over, which lights its label
    pub rename_over: bool,
    pub delete_over: bool,
    /// ref: `mUserList->mHiliteIdx` -- the hovered list line, -1 outside
    pub hilite: i32,
}

impl UserDialog {
    /// ref: `UserDialog::UserDialog` (41-79)
    pub fn new(current: Option<&str>, profiles: &[String]) -> Self {
        let mut names: Vec<String> = Vec::new();
        if let Some(current) = current {
            names.push(current.to_string());
        }
        for name in profiles {
            if Some(name.as_str()) == current {
                continue;
            }
            names.push(name.clone());
        }
        let num_users = names.len() as i32;
        // ref: 54-58 -- only the *current* profile is selected up front
        // (`mUserList->SetSelect(mUserList->AddLine(...))`); with no current
        // profile `mSelectIdx` keeps its -1 from the ListWidget constructor, so
        // rename/delete stay inert until the player picks a line.
        let selected = if current.is_some() && !names.is_empty() {
            0
        } else {
            -1
        };
        if names.len() < MAX_LISTED_USERS {
            names.push(CREATE_NEW_USER.to_string());
        }
        let mut box_dialog = LawnDialog::new(
            USER_DIALOG_ID,
            USER_DIALOG_HEADER,
            "",
            "",
            ButtonMode::OkCancel,
        );
        box_dialog.tall_bottom = true;
        box_dialog.vertical_center_text = false;
        Self {
            box_dialog,
            names,
            num_users,
            selected,
            list_rect: Rect::default(),
            rename_rect: Rect::default(),
            delete_rect: Rect::default(),
            edit_text: String::new(),
            edit_rect: Rect::default(),
            rename_mode: false,
            rename_label: RENAME_BUTTON.to_string(),
            delete_label: DELETE_BUTTON.to_string(),
            rename_down: false,
            delete_down: false,
            rename_over: false,
            delete_over: false,
            hilite: -1,
        }
    }

    /// ref: 77-78 -- the tall footer plus the list's extra height
    pub fn layout(&mut self, fonts: &dyn DialogFonts, center: (i32, i32)) {
        self.box_dialog.layout(fonts, LIST_EXTRA, center);
        self.place_widgets();
    }

    fn place_widgets(&mut self) {
        let bounds = self.box_dialog.bounds;
        let width = bounds.width - CONTENT_LEFT * 2;
        self.list_rect = Rect::new(
            bounds.x + CONTENT_LEFT + LIST_INSET_X,
            bounds.y + CONTENT_TOP + LIST_Y_OFFSET,
            width - 60,
            LIST_HEIGHT,
        );
        // ref: 87-88 -- rename / delete sit directly above yes / no, same size
        if let Some(yes) = self.box_dialog.yes_button {
            self.rename_rect = Rect::new(
                yes.rect.x,
                yes.rect.y - yes.rect.height,
                yes.rect.width,
                yes.rect.height,
            );
        }
        if let Some(no) = self.box_dialog.no_button {
            self.delete_rect = Rect::new(
                no.rect.x,
                no.rect.y - no.rect.height,
                no.rect.width,
                no.rect.height,
            );
        }
    }

    /// The name under the selection. // ref: 112-119
    pub fn selected_name(&self) -> Option<&str> {
        if self.selected < 0 || self.selected >= self.num_users {
            return None;
        }
        self.names.get(self.selected as usize).map(String::as_str)
    }

    /// ref: 153-167 -- a click in the list selects, the create line opens the
    /// create box, a double click accepts.
    pub fn list_clicked(&mut self, x: i32, y: i32, clicks: i32) -> UserAction {
        if !rect_contains(self.list_rect, x, y) {
            return UserAction::None;
        }
        let index = self.line_at(y);
        if index < 0 {
            return UserAction::None;
        }
        if self.is_create_line(index) {
            return UserAction::Create;
        }
        self.selected = index;
        if clicks == 2 {
            return UserAction::Select;
        }
        UserAction::None
    }

    /// ref: 121-138 -- drop the selected profile from the list.
    pub fn finish_delete_user(&mut self) {
        let index = self.selected.max(0) as usize;
        if index < self.names.len() {
            self.names.remove(index);
        }
        // ref: 126-131 -- the selection steps back one line, clamped at zero,
        // and only sticks while the list still has lines
        let next = (self.selected - 1).max(0);
        if self.names.is_empty() {
            self.selected = -1;
        } else {
            self.selected = next.min(self.names.len() as i32 - 1);
        }
        self.num_users -= 1;
        // ref: 134-137 -- dropping to seven users re-offers the create line
        if self.num_users == 7 && !self.names.iter().any(|n| n == CREATE_NEW_USER) {
            self.names.push(CREATE_NEW_USER.to_string());
        }
    }

    /// Whether the line at `index` is the "(Create a New User)" entry.
    /// // ref: 155 -- `theIdx == mNumUsers` marks it, not the text
    pub fn is_create_line(&self, index: i32) -> bool {
        index >= 0 && index == self.num_users && (index as usize) < self.names.len()
    }

    /// The list line a click lands on, or `-1` outside the list.
    /// // ref: ListWidget::MouseMove (447-474) -- `(y - 4) / itemHeight`
    pub fn line_at(&self, y: i32) -> i32 {
        let index = (y - self.list_rect.y) / ITEM_HEIGHT;
        if index < 0 || index as usize >= self.names.len() {
            -1
        } else {
            index
        }
    }

    /// Move the selection to a line, the way hovering the list does.
    /// // ref: `ListWidget::SetHilite` + `ListClicked` (153-167)
    pub fn select_line(&mut self, index: i32) -> bool {
        if index < 0 || index >= self.num_users || index as usize >= self.names.len() {
            return false;
        }
        self.selected = index;
        true
    }

    /// ref: 140-146
    pub fn finish_rename_user(&mut self, new_name: &str) {
        if self.selected >= 0 && self.selected < self.num_users {
            if let Some(slot) = self.names.get_mut(self.selected as usize) {
                *slot = new_name.to_string();
            }
        }
    }

    /// Drop every held plate without answering.
    ///
    /// // ref: `WidgetManager::SetFocus` -- when a confirm or warning box takes
    /// the focus, the picker under it never sees the matching `MouseUp`, so the
    /// press has to be released by hand; otherwise the plate would still be
    /// down when the box closes and the next release anywhere would fire it.
    pub fn release_buttons(&mut self) {
        self.rename_down = false;
        self.delete_down = false;
        self.rename_over = false;
        self.delete_over = false;
        self.box_dialog.release_buttons();
    }

    /// Hover: track the plate and the list line under the pointer.
    /// // ref: `WidgetManager::MouseMove` -> `ButtonWidget`'s `mIsOver` and
    /// `ListWidget::MouseMove` (447-474), which is what lights a plate's label
    /// and the list's hilite line.
    pub fn mouse_move(&mut self, x: i32, y: i32) {
        self.rename_over = rect_contains(self.rename_rect, x, y);
        self.delete_over = rect_contains(self.delete_rect, x, y);
        self.hilite = if rect_contains(self.list_rect, x, y) {
            self.line_at(y)
        } else {
            -1
        };
        self.box_dialog.update_mouse(x, y);
    }

    /// A press: hold the plate, or click a list line.
    ///
    /// // ref: `WidgetManager::MouseDown` (614-660) -- the widget under the
    /// pointer takes the press; a `ButtonWidget` only records `mIsDown` and
    /// reports the click on release (286-294), and the list reports
    /// `ListClicked` from `MouseDown` (476-480).
    ///
    /// The C++ rename/delete plates are `DialogButton`s built with
    /// `MakeButton`, so they behave exactly like the OK/CANCEL pair: holding
    /// them does nothing on its own.
    pub fn mouse_down(&mut self, x: i32, y: i32, clicks: i32) -> UserAction {
        self.box_dialog.mouse_down(x, y);
        if rect_contains(self.rename_rect, x, y) {
            self.rename_down = true;
            return UserAction::None;
        }
        if rect_contains(self.delete_rect, x, y) {
            self.delete_down = true;
            return UserAction::None;
        }
        self.list_clicked(x, y, clicks)
    }

    /// A release: the plate that was held answers, the list does not.
    ///
    /// // ref: `ButtonWidget::MouseUp` (286-294) -- `mIsOver && mHasFocus`
    /// fires `ButtonDepress`; `UserDialog::ButtonDepress` (169-186) then
    /// ignores both plates while `GetSelName()` is empty.
    pub fn mouse_up(&mut self, x: i32, y: i32) -> UserAction {
        self.rename_over = rect_contains(self.rename_rect, x, y);
        self.delete_over = rect_contains(self.delete_rect, x, y);
        let rename_clicked = std::mem::replace(&mut self.rename_down, false) && self.rename_over;
        let delete_clicked = std::mem::replace(&mut self.delete_down, false) && self.delete_over;
        if rename_clicked && self.selected_name().is_some() {
            return UserAction::Rename;
        }
        if delete_clicked && self.selected_name().is_some() {
            return UserAction::Delete;
        }
        match self.box_dialog.mouse_up(x, y) {
            crate::dialog::DialogResult::Yes => UserAction::Select,
            crate::dialog::DialogResult::No => UserAction::Cancel,
            crate::dialog::DialogResult::Pending => UserAction::None,
        }
    }

    /// Resolve the labels the box paints through a `[KEY]` lookup.
    ///
    /// // ref: `UserDialog::UserDialog` (41-51) -- the header, the two stone
    /// buttons and the create line all come from `GetString`.
    pub fn localize(&mut self, lookup: &dyn Fn(&str) -> String) {
        self.box_dialog
            .translate_with(&|text| localized_str(lookup, text));
        for name in self.names.iter_mut() {
            if name == CREATE_NEW_USER {
                *name = localized(lookup, CREATE_NEW_USER, CREATE_NEW_USER_DEFAULT);
            }
        }
        self.rename_label = localized(lookup, RENAME_BUTTON, RENAME_BUTTON_DEFAULT);
        self.delete_label = localized(lookup, DELETE_BUTTON, DELETE_BUTTON_DEFAULT);
    }

    /// Draw the box, its list and its two extra buttons.
    /// // ref: 148-151 (`LawnDialog::Draw`) + the ListWidget paint
    pub fn draw(&self, canvas: &mut dyn Canvas) {
        self.box_dialog.draw(canvas);

        // ref: `mDrawOutline` + the colour scheme (31-38)
        canvas.fill_rect(self.list_rect, LIST_BACKGROUND);
        let outline = Rect::new(
            self.list_rect.x - 1,
            self.list_rect.y - 1,
            self.list_rect.width + 2,
            self.list_rect.height + 2,
        );
        fill_outline(canvas, outline, LIST_OUTLINE);

        canvas.set_font(Some(FONT_LIST));
        for (index, name) in self.names.iter().enumerate() {
            let y = self.list_rect.y + index as i32 * ITEM_HEIGHT;
            if y + ITEM_HEIGHT > self.list_rect.y + self.list_rect.height {
                break;
            }
            // ref: ListWidget::Draw (387-402) -- a selected line gets the
            // `mSelect` background (and `mSelectText`, which the user list
            // leaves unset, so the text stays `mText`); the hilited line only
            // recolours its text. Without the background a selected profile is
            // indistinguishable from the rest.
            let selected = index as i32 == self.selected;
            let hilited = index as i32 == self.hilite;
            if selected {
                canvas.fill_rect(
                    Rect::new(self.list_rect.x, y, self.list_rect.width, ITEM_HEIGHT),
                    LIST_SELECTED_BACKGROUND,
                );
            }
            let color = if hilited { LIST_HILITE_TEXT } else { LIST_TEXT };
            // ref: `JUSTIFY_CENTER` (47)
            let width = canvas.text_width(name);
            canvas.draw_text(
                name,
                self.list_rect.x + (self.list_rect.width - width) / 2,
                y + 16,
                color,
            );
        }
        canvas.set_font(None);

        let art = self.box_dialog.art;
        draw_stone_label(
            canvas,
            self.rename_rect,
            &self.rename_label,
            self.rename_down && self.rename_over,
            self.rename_over,
            art,
        );
        draw_stone_label(
            canvas,
            self.delete_rect,
            &self.delete_label,
            self.delete_down && self.delete_over,
            self.delete_over,
            art,
        );
        // the OK/Cancel row the base dialog already paints
    }
}

fn fill_outline(canvas: &mut dyn Canvas, rect: Rect, color: u32) {
    canvas.fill_rect(Rect::new(rect.x, rect.y, rect.width, 1), color);
    canvas.fill_rect(
        Rect::new(rect.x, rect.y + rect.height - 1, rect.width, 1),
        color,
    );
    canvas.fill_rect(Rect::new(rect.x, rect.y, 1, rect.height), color);
    canvas.fill_rect(
        Rect::new(rect.x + rect.width - 1, rect.y, 1, rect.height),
        color,
    );
}

fn draw_stone_label(
    canvas: &mut dyn Canvas,
    rect: Rect,
    label: &str,
    is_down: bool,
    is_over: bool,
    art: crate::dialog::DialogArt,
) {
    crate::dialog::draw_stone_plate(canvas, rect, label, is_down, is_over, art);
}

// =====================================================================
// The name-entry box
// =====================================================================

/// What the name box answered.
///
/// // ref: LawnApp.cpp:769-835 -- `isYes` plus the typed name; the empty-name
/// and cancel cases are distinct because a first run must not end up with no
/// profile at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameAnswer {
    /// the box is still up
    Pending,
    /// OK / return with the (whitespace-collapsed) name
    Accepted(String),
    /// cancel / escape
    Cancelled,
}

/// The create / rename box. // ref: `class NewUserDialog`
#[derive(Debug, Clone)]
pub struct NewUserDialog {
    pub box_dialog: LawnDialog,
    pub edit_text: String,
    pub edit_rect: Rect,
    pub rename_mode: bool,
    /// the blink phase of the caret, in ticks
    pub caret_phase: i32,
    /// ref: `EditWidget::mCursorPos` -- where the next character lands, counted
    /// in characters. Without it every key appends to the end, so a rename
    /// could only be fixed by backspacing all the way back to the edit.
    pub cursor_pos: usize,
}

impl NewUserDialog {
    /// ref: NewUserDialog.cpp:28-44
    pub fn new(rename_mode: bool, initial: &str) -> Self {
        let mut box_dialog = LawnDialog::new(
            if rename_mode {
                RENAME_USER_DIALOG_ID
            } else {
                CREATE_USER_DIALOG_ID
            },
            if rename_mode {
                RENAME_USER_HEADER
            } else {
                NEW_USER_HEADER
            },
            PLEASE_ENTER_NAME,
            "[DIALOG_BUTTON_OK]",
            ButtonMode::OkCancel,
        );
        box_dialog.vertical_center_text = false;
        Self {
            box_dialog,
            edit_text: initial.to_string(),
            edit_rect: Rect::default(),
            rename_mode,
            caret_phase: 0,
            // ref: LawnApp::DoRenameUserDialog (931) -- SetName puts the cursor
            // after the seeded name (NewUserDialog.cpp:119)
            cursor_pos: initial.chars().take(MAX_NAME_CHARS).count(),
        }
    }

    pub fn layout(&mut self, fonts: &dyn DialogFonts, center: (i32, i32)) {
        self.box_dialog.layout(fonts, NAME_EXTRA, center);
        let bounds = self.box_dialog.bounds;
        // ref: 69 -- `mNameEditWidget->Resize(mContentInsets.mLeft + 12,
        // mHeight - 155, mWidth - left - right - 24, 28)`
        self.edit_rect = Rect::new(
            bounds.x + 36 + 12,
            bounds.y + bounds.height - 155,
            bounds.width - 36 - 46 - 24,
            EDIT_HEIGHT,
        );
    }

    /// ref: 83-86 -- alphanumeric and space only
    pub fn allow_char(ch: char) -> bool {
        ch.is_ascii_alphanumeric() || ch == ' '
    }

    /// ref: 88-114 -- collapse runs of spaces and trim the trailing one.
    pub fn name(&self) -> String {
        let mut out = String::new();
        let mut last = ' ';
        for ch in self.edit_text.chars() {
            if ch != ' ' {
                out.push(ch);
            } else if last != ' ' {
                out.push(' ');
            }
            last = ch;
        }
        while out.ends_with(' ') {
            out.pop();
        }
        out
    }

    /// ref: 116-121 -- prefill for a rename. `SetName` also parks the cursor
    /// after the text and clears the hilite (119-120).
    pub fn set_name(&mut self, name: &str) {
        self.edit_text = name.chars().take(MAX_NAME_CHARS).collect();
        self.cursor_pos = self.edit_text.chars().count();
    }

    /// Type one character at the cursor. // ref: `EditWidget::KeyChar`
    pub fn key_char(&mut self, ch: char) {
        if !Self::allow_char(ch) {
            return;
        }
        if self.edit_text.chars().count() >= MAX_NAME_CHARS {
            return;
        }
        let at = self.cursor_pos.min(self.edit_text.chars().count());
        let mut chars: Vec<char> = self.edit_text.chars().collect();
        chars.insert(at, ch);
        self.edit_text = chars.into_iter().collect();
        self.cursor_pos = at + 1;
        self.caret_phase = 0;
    }

    /// Backspace: drop the character before the cursor.
    /// // ref: `EditWidget::ProcessKey`'s `KEYCODE_BACK` arm (428-455)
    pub fn backspace(&mut self) {
        let at = self.cursor_pos.min(self.edit_text.chars().count());
        if at == 0 {
            return;
        }
        let mut chars: Vec<char> = self.edit_text.chars().collect();
        chars.remove(at - 1);
        self.edit_text = chars.into_iter().collect();
        self.cursor_pos = at - 1;
        self.caret_phase = 0;
    }

    /// Delete: drop the character after the cursor.
    /// // ref: `EditWidget::ProcessKey`'s `KEYCODE_DELETE` arm (456-481)
    pub fn delete_forward(&mut self) {
        let count = self.edit_text.chars().count();
        let at = self.cursor_pos.min(count);
        if at >= count {
            return;
        }
        let mut chars: Vec<char> = self.edit_text.chars().collect();
        chars.remove(at);
        self.edit_text = chars.into_iter().collect();
        self.caret_phase = 0;
    }

    /// Move the caret one character. // ref: `KEYCODE_LEFT` / `KEYCODE_RIGHT`
    pub fn move_cursor(&mut self, delta: i32) {
        let count = self.edit_text.chars().count() as i32;
        self.cursor_pos = (self.cursor_pos as i32 + delta).clamp(0, count) as usize;
        self.caret_phase = 0;
    }

    /// Put the caret where the player clicked. // ref: `EditWidget::GetCharAt`
    /// (637-657) plus `MouseDown`, which sets `mCursorPos` from it.
    ///
    /// `text_width` measures a slice with the field's font, so the mapping stays
    /// correct for any font the renderer hands in.
    pub fn set_cursor_from_x(&mut self, x: i32, text_width: &dyn Fn(&str) -> i32) {
        // ref: 643-654 -- GetCharAt walks the string from `mLeftPos` (always 0
        // here) and takes each boundary whose midpoint plus the 5 px bias the
        // click already passed
        let target = (x - self.edit_rect.x).max(0);
        let chars: Vec<char> = self.edit_text.chars().collect();
        let mut pos = 0usize;
        for end in 1..=chars.len() {
            let slice: String = chars[..end].iter().collect();
            let lo: String = chars[..end - 1].iter().collect();
            let lo_len = text_width(&lo);
            let hi_len = text_width(&slice);
            if target >= (lo_len + hi_len) / 2 + 5 {
                pos = end;
            }
        }
        self.cursor_pos = pos;
        self.caret_phase = 0;
    }

    /// A press inside the edit field parks the caret.
    ///
    /// // ref: `EditWidget::MouseDown` -- the field takes the click itself and
    /// moves `mCursorPos` to `GetCharAt(x)`; without this a click in the text
    /// does nothing and the player can only edit from the end.
    pub fn edit_click(&mut self, x: i32, y: i32, text_width: &dyn Fn(&str) -> i32) -> bool {
        if !rect_contains(self.edit_rect, x, y) {
            return false;
        }
        self.set_cursor_from_x(x, text_width);
        true
    }

    /// The OK/Cancel routing.
    ///
    /// // ref: `Dialog::ButtonDepress` -> `LawnApp::FinishCreateUserDialog`
    /// (LawnApp.cpp:769-835) -- the answer matters as much as the name: a
    /// cancel with no profile yet raises the name-error box instead of
    /// closing, so the two cases cannot be collapsed into `Option<String>`.
    pub fn mouse_up(&mut self, x: i32, y: i32) -> NameAnswer {
        match self.box_dialog.mouse_up(x, y) {
            crate::dialog::DialogResult::Yes => NameAnswer::Accepted(self.name()),
            crate::dialog::DialogResult::No => NameAnswer::Cancelled,
            crate::dialog::DialogResult::Pending => NameAnswer::Pending,
        }
    }

    /// Enter accepts, escape cancels. // ref: `EditWidgetText` (78-81)
    pub fn key_down(&mut self, key: u32) -> NameAnswer {
        const KEYCODE_ESCAPE: u32 = 0x1B;
        const KEYCODE_RETURN: u32 = 0x0D;
        if key == KEYCODE_RETURN {
            return NameAnswer::Accepted(self.name());
        }
        if key == KEYCODE_ESCAPE {
            self.box_dialog.result = crate::dialog::DialogResult::No;
            return NameAnswer::Cancelled;
        }
        NameAnswer::Pending
    }

    pub fn draw(&self, canvas: &mut dyn Canvas) {
        self.box_dialog.draw(canvas);
        // ref: `DrawEditBox` -- the sunken field with the typed name
        canvas.fill_rect(self.edit_rect, 0xFF_00_00_00);
        canvas.fill_rect(
            Rect::new(
                self.edit_rect.x + 1,
                self.edit_rect.y + 1,
                self.edit_rect.width - 2,
                self.edit_rect.height - 2,
            ),
            0xFF_30_30_30,
        );
        canvas.set_font(Some(FONT_LIST));
        canvas.draw_text(
            &self.edit_text,
            self.edit_rect.x + 6,
            self.edit_rect.y + 19,
            0xFF_FF_FF_FF,
        );
        // ref: `EditWidget::Draw` -- the caret blinks at the cursor position, not
        // always at the end, and `DrawEditBox` frames the field with the sunken
        // art (`DrawImageBox(IMAGE_EDITBOX)`, LawnCommon.cpp:149-153)
        if self.caret_on() {
            let before: String = self.edit_text.chars().take(self.cursor_pos).collect();
            let width = canvas.text_width(&before);
            canvas.fill_rect(
                Rect::new(self.edit_rect.x + 6 + width, self.edit_rect.y + 5, 1, 18),
                0xFF_FF_FF_FF,
            );
        }
        canvas.set_font(None);
    }

    /// The caret phase: on for the first half of every 60 ticks.
    /// // ref: `EditWidget`'s blink counter (a 500 ms toggle at 100 Hz)
    pub fn caret_on(&self) -> bool {
        (self.caret_phase % 60) < 30
    }

    /// Advance the caret blink. // ref: the `mCursorFlash` counter
    pub fn tick(&mut self) {
        self.caret_phase = self.caret_phase.wrapping_add(1);
    }

    /// Drop any held button without answering.
    ///
    /// Used when a warning box opens over the name field: the press that raised
    /// it must not complete when the player releases over the same button after
    /// dismissing the warning.
    /// // ref: `WidgetManager::SetFocus` -- the focused widget is swapped, so the
    /// original button never sees its `MouseUp`
    pub fn release_buttons(&mut self) {
        self.box_dialog.release_buttons();
    }

    /// Resolve the header / body / button labels through a `[KEY]` lookup.
    /// // ref: NewUserDialog.cpp:28-36
    pub fn localize(&mut self, lookup: &dyn Fn(&str) -> String) {
        self.box_dialog
            .translate_with(&|text| localized_str(lookup, text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::RoughFonts;

    fn names() -> Vec<String> {
        vec!["Dave".to_string(), "Penny".to_string()]
    }

    #[test]
    fn the_list_puts_the_current_profile_first() {
        // ref: 53-70
        let dialog = UserDialog::new(Some("Dave"), &names());
        assert_eq!(dialog.names[0], "Dave");
        assert_eq!(dialog.names[1], "Penny");
        assert_eq!(dialog.num_users, 2);
        assert_eq!(dialog.selected, 0);
    }

    #[test]
    fn the_create_line_only_appears_below_eight_profiles() {
        // ref: 72-75
        let two = UserDialog::new(None, &names());
        assert_eq!(two.names.last().map(String::as_str), Some(CREATE_NEW_USER));

        let many: Vec<String> = (0..9).map(|i| format!("user{i}")).collect();
        let full = UserDialog::new(None, &many);
        assert_eq!(full.num_users, 9);
        assert!(!full.names.iter().any(|n| n == CREATE_NEW_USER));
    }

    #[test]
    fn clicking_the_create_line_opens_the_create_box() {
        // ref: 155-158
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        let y = dialog.list_rect.y + dialog.num_users * ITEM_HEIGHT + 4;
        assert_eq!(
            dialog.list_clicked(dialog.list_rect.x + 5, y, 1),
            UserAction::Create
        );
    }

    #[test]
    fn a_double_click_switches_profile() {
        // ref: 159-166
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        let y = dialog.list_rect.y + ITEM_HEIGHT + 4;
        assert_eq!(
            dialog.list_clicked(dialog.list_rect.x + 5, y, 1),
            UserAction::None
        );
        assert_eq!(dialog.selected, 1);
        assert_eq!(dialog.selected_name(), Some("Penny"));
        assert_eq!(
            dialog.list_clicked(dialog.list_rect.x + 5, y, 2),
            UserAction::Select
        );
    }

    #[test]
    fn deleting_keeps_a_valid_selection() {
        // ref: 121-138
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        dialog.selected = 1;
        dialog.finish_delete_user();
        assert_eq!(dialog.num_users, 1);
        assert_eq!(dialog.selected, 0);
        assert_eq!(dialog.selected_name(), Some("Dave"));
    }

    #[test]
    fn renaming_edits_the_selected_line() {
        // ref: 140-146
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.selected = 1;
        dialog.finish_rename_user("Zed");
        assert_eq!(dialog.selected_name(), Some("Zed"));
    }

    #[test]
    fn the_edit_box_accepts_twelve_alphanumeric_characters() {
        // ref: NewUserDialog.cpp:41 / 83-86
        let mut name_box = NewUserDialog::new(false, "");
        name_box.key_char('A');
        name_box.key_char('!');
        name_box.key_char('b');
        assert_eq!(name_box.edit_text, "Ab");
        for _ in 0..20 {
            name_box.key_char('x');
        }
        assert_eq!(name_box.edit_text.chars().count(), MAX_NAME_CHARS);
        name_box.backspace();
        assert_eq!(name_box.edit_text.chars().count(), MAX_NAME_CHARS - 1);
    }

    #[test]
    fn the_name_collapses_spaces_and_trims() {
        // ref: 88-114
        let mut name_box = NewUserDialog::new(false, "");
        // ref: 88-114 -- a run of spaces collapses to one and the trailing
        // one is trimmed; leading spaces collapse away because `aLastChar`
        // starts as a space
        name_box.edit_text = "  Dave   Smith  ".to_string();
        assert_eq!(name_box.name(), "Dave Smith");
    }

    #[test]
    fn the_ok_button_returns_the_name() {
        let mut name_box = NewUserDialog::new(false, "");
        name_box.layout(&RoughFonts, (400, 300));
        name_box.edit_text = "Dave".to_string();
        let yes = name_box.box_dialog.yes_button.unwrap().rect;
        name_box.box_dialog.mouse_down(yes.x + 5, yes.y + 5);
        assert_eq!(
            name_box.mouse_up(yes.x + 5, yes.y + 5),
            NameAnswer::Accepted("Dave".to_string())
        );
    }

    #[test]
    fn cancel_and_escape_report_a_cancel_not_a_pending_answer() {
        // ref: LawnApp.cpp:789-804 -- a cancel on a first run keeps the box up
        let mut name_box = NewUserDialog::new(false, "");
        name_box.layout(&RoughFonts, (400, 300));
        let no = name_box.box_dialog.no_button.unwrap().rect;
        name_box.box_dialog.mouse_down(no.x + 5, no.y + 5);
        assert_eq!(name_box.mouse_up(no.x + 5, no.y + 5), NameAnswer::Cancelled);

        let mut name_box = NewUserDialog::new(false, "");
        name_box.layout(&RoughFonts, (400, 300));
        assert_eq!(name_box.key_down(0x1B), NameAnswer::Cancelled);
    }

    #[test]
    fn return_answers_the_name_and_escape_cancels() {
        // ref: EditWidget::ProcessKey (KEYCODE_RETURN -> EditWidgetText) and
        // NewUserDialog::EditWidgetText (78-81), which is what turns a return
        // into the dialog's yes answer
        let mut name_box = NewUserDialog::new(false, "");
        name_box.edit_text = "Dave".to_string();
        assert_eq!(
            name_box.key_down(0x0D),
            NameAnswer::Accepted("Dave".to_string())
        );
        assert_eq!(name_box.key_down(0x1B), NameAnswer::Cancelled);
    }

    #[test]
    fn a_rename_box_is_prefilled_and_says_so() {
        // ref: NewUserDialog.cpp:28-36 -- the header and the dialog id flip
        // with isRename, and LawnApp::DoRenameUserDialog (931) seeds the field
        let mut name_box = NewUserDialog::new(true, "Dave");
        assert_eq!(name_box.box_dialog.id, RENAME_USER_DIALOG_ID);
        assert_eq!(name_box.box_dialog.header, RENAME_USER_HEADER);
        assert!(name_box.rename_mode);
        assert_eq!(name_box.edit_text, "Dave");
        assert_eq!(name_box.name(), "Dave");

        let create = NewUserDialog::new(false, "");
        assert_eq!(create.box_dialog.id, CREATE_USER_DIALOG_ID);
        assert_eq!(create.box_dialog.header, NEW_USER_HEADER);
    }

    #[test]
    fn typing_lands_at_the_cursor_not_always_at_the_end() {
        // ref: EditWidget::InsertTextAtCursor -- the caret is where the next
        // character goes, so a rename can be fixed in the middle
        let mut name_box = NewUserDialog::new(true, "Dave");
        assert_eq!(
            name_box.cursor_pos, 4,
            "a rename seeds the cursor at the end"
        );
        name_box.move_cursor(-2);
        assert_eq!(name_box.cursor_pos, 2);
        name_box.key_char('Z');
        assert_eq!(name_box.edit_text, "DaZve");
        assert_eq!(name_box.cursor_pos, 3);
    }

    #[test]
    fn backspace_and_delete_work_around_the_cursor() {
        // ref: ProcessKey's KEYCODE_BACK (428-455) / KEYCODE_DELETE (456-481)
        let mut name_box = NewUserDialog::new(false, "Dave");
        name_box.move_cursor(-2);
        name_box.backspace();
        assert_eq!(name_box.edit_text, "Dve");
        assert_eq!(name_box.cursor_pos, 1);
        name_box.delete_forward();
        assert_eq!(name_box.edit_text, "De");
        // the caret clamps at both ends
        name_box.move_cursor(-99);
        assert_eq!(name_box.cursor_pos, 0);
        name_box.move_cursor(99);
        assert_eq!(name_box.cursor_pos, 2);
    }

    #[test]
    fn clicking_the_field_parks_the_caret_under_the_pointer() {
        // ref: EditWidget::GetCharAt (637-657) -- the click snaps to the nearer
        // character boundary
        let mut name_box = NewUserDialog::new(true, "Dave");
        name_box.layout(&RoughFonts, (400, 300));
        let measure = |text: &str| text.chars().count() as i32 * 10;
        let field = name_box.edit_rect;
        // 4 px of padding plus two 10 px characters
        assert!(name_box.edit_click(field.x + 4 + 25, field.y + 5, &measure));
        assert_eq!(name_box.cursor_pos, 2);
        // a click outside the field is not the field's
        assert!(!name_box.edit_click(field.x - 40, field.y + 5, &measure));
        assert_eq!(name_box.cursor_pos, 2, "and it did not move");
    }

    #[test]
    fn the_caret_blinks() {
        let mut name_box = NewUserDialog::new(false, "");
        assert!(name_box.caret_on(), "it starts visible");
        for _ in 0..30 {
            name_box.tick();
        }
        assert!(!name_box.caret_on(), "and blinks off");
        for _ in 0..30 {
            name_box.tick();
        }
        assert!(name_box.caret_on(), "and back on");
    }

    #[test]
    fn the_labels_fall_back_to_english_when_the_table_is_empty() {
        // ref: GetString(key, default) -- a missing key must not paint
        // `<Missing KEY>` on a player-facing box
        let empty = |text: &str| text.to_string();
        assert_eq!(
            localized(&empty, CREATE_NEW_USER, CREATE_NEW_USER_DEFAULT),
            "(Create a New User)"
        );
        let missing = |text: &str| format!("<Missing {}>", &text[1..text.len() - 1]);
        assert_eq!(
            localized(&missing, USER_DIALOG_HEADER, USER_DIALOG_HEADER_DEFAULT),
            "WHO ARE YOU?"
        );
        // a real translation wins over the default
        let table = |text: &str| {
            if text == "[WHO_ARE_YOU]" {
                "¿QUIÉN ERES?".to_string()
            } else {
                text.to_string()
            }
        };
        assert_eq!(
            localized(&table, USER_DIALOG_HEADER, USER_DIALOG_HEADER_DEFAULT),
            "¿QUIÉN ERES?"
        );
    }

    #[test]
    fn a_first_run_has_no_selection_so_rename_and_delete_stay_inert() {
        // ref: UserDialog.cpp:53-70 -- mSelectIdx stays -1 without a current
        // profile, so GetSelName() is empty and ButtonDepress does nothing
        let mut dialog = UserDialog::new(None, &names());
        assert_eq!(dialog.selected, -1);
        assert_eq!(dialog.selected_name(), None);
        dialog.layout(&RoughFonts, (400, 300));
        let rename = dialog.rename_rect;
        assert_eq!(
            dialog.mouse_down(rename.x + 5, rename.y + 5, 1),
            UserAction::None
        );
    }

    #[test]
    fn the_rename_plate_answers_on_release_not_on_press() {
        // ref: ButtonWidget::MouseDown (277-284) records mIsDown only;
        // MouseUp (286-294) is what fires ButtonDepress
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        let rename = dialog.rename_rect;
        let (x, y) = (rename.x + 5, rename.y + 5);
        assert_eq!(
            dialog.mouse_down(x, y, 1),
            UserAction::None,
            "holding the plate does nothing yet"
        );
        assert!(dialog.rename_down, "but the plate is held");
        assert_eq!(dialog.mouse_up(x, y), UserAction::Rename);
        assert!(!dialog.rename_down, "and released");
    }

    #[test]
    fn the_delete_plate_answers_on_release_not_on_press() {
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        let delete = dialog.delete_rect;
        let (x, y) = (delete.x + 5, delete.y + 5);
        assert_eq!(dialog.mouse_down(x, y, 1), UserAction::None);
        assert_eq!(dialog.mouse_up(x, y), UserAction::Delete);
    }

    #[test]
    fn releasing_off_the_plate_answers_nothing() {
        // ref: ButtonWidget::MouseUp (290) -- the release must land on the
        // widget that took the press
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        let rename = dialog.rename_rect;
        assert_eq!(
            dialog.mouse_down(rename.x + 5, rename.y + 5, 1),
            UserAction::None
        );
        assert_eq!(
            dialog.mouse_up(rename.x + 5, rename.y + rename.height + 60),
            UserAction::None,
            "a release elsewhere cancels the click"
        );
        assert!(!dialog.rename_down);
    }

    #[test]
    fn a_confirm_box_releases_the_held_plate() {
        // ref: WidgetManager::SetFocus -- the picker under the confirm never
        // sees the MouseUp, so its press has to be cleared by hand
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        let delete = dialog.delete_rect;
        dialog.mouse_down(delete.x + 5, delete.y + 5, 1);
        assert!(dialog.delete_down);
        dialog.release_buttons();
        assert!(!dialog.delete_down);
        assert!(!dialog.delete_over, "and the hover label goes back");
    }

    #[test]
    fn a_press_on_the_plates_never_selects_a_list_line() {
        // the plates sit above the OK row, well outside the list; a press there
        // used to fall through to list_clicked and could change the selection
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        let before = dialog.selected;
        let rename = dialog.rename_rect;
        dialog.mouse_down(rename.x + 5, rename.y + 5, 1);
        assert_eq!(dialog.selected, before);
    }

    #[test]
    fn clicking_a_line_selects_it() {
        // ref: 159-166
        let mut dialog = UserDialog::new(Some("Dave"), &names());
        dialog.layout(&RoughFonts, (400, 300));
        assert_eq!(dialog.selected, 0);
        let y = dialog.list_rect.y + ITEM_HEIGHT + 4;
        assert_eq!(dialog.line_at(y), 1);
        assert!(dialog.select_line(1));
        assert_eq!(dialog.selected_name(), Some("Penny"));
        assert!(!dialog.select_line(99), "past the end is not a line");
    }

    #[test]
    fn the_edit_field_sits_inside_the_box() {
        // ref: 69
        let mut name_box = NewUserDialog::new(false, "");
        name_box.layout(&RoughFonts, (400, 300));
        let bounds = name_box.box_dialog.bounds;
        assert_eq!(name_box.edit_rect.y, bounds.y + bounds.height - 155);
        assert!(name_box.edit_rect.x > bounds.x);
        assert!(name_box.edit_rect.x + name_box.edit_rect.width < bounds.x + bounds.width);
    }
}
