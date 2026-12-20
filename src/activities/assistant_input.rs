//! assistant_input.rs — typed input for the assistant card (Step 5.3).
//!
//! Option A from `docs/assistant-input-options.md`, approved by the owner:
//! a scoped `WH_KEYBOARD_LL` hook (already shipped for rail navigation) also
//! forwards keys to the UI thread while the assistant input row is armed. The
//! hook itself only classifies and posts — never translates, never allocates,
//! never blocks — and `ToUnicodeEx` runs on the UI thread, so the foreground
//! app's keyboard state is never touched: nothing is injected and consumed
//! keys simply never reach anyone else.
//!
//! Three rules the owner set with the approval:
//! - keys are **never logged and never stored** anywhere but this field's own
//!   buffer; the only copy that leaves the island is the `submit` message;
//! - only plain typing, Backspace, Delete, arrows, Home, End, Enter and Esc
//!   are consumed; anything with Ctrl, Alt (left) or Win passes through, with
//!   two exceptions — Ctrl+V (paste) and Ctrl+A (select all). Right Alt
//!   (AltGr) is *not* a shortcut modifier: it is translated by `ToUnicodeEx`
//!   so AltGr layouts keep their characters;
//! - the field is behind [`TextInput`], so a real `EDIT` control (option B)
//!   can replace [`BufferedInput`] later without touching the hook or the card.

use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_0, VK_9, VK_A, VK_ADD, VK_BACK, VK_CAPITAL, VK_CONTROL,
    VK_DECIMAL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LCONTROL, VK_LEFT, VK_LMENU,
    VK_LSHIFT, VK_LWIN, VK_MULTIPLY, VK_NUMLOCK, VK_NUMPAD0, VK_NUMPAD9, VK_OEM_1, VK_OEM_102,
    VK_OEM_8, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SCROLL, VK_SHIFT,
    VK_SPACE, VK_SUBTRACT, VK_UP, VK_V, VK_Z,
};

/// How long the field stays armed without a key before it lets go.
pub const INPUT_IDLE_DISARM: Duration = Duration::from_secs(30);

/// Toggle bits carried in a `ToUnicodeEx` state array (`0x40` = toggled).
pub const TOGGLE_CAPS: u8 = 1;
pub const TOGGLE_NUM: u8 = 2;
pub const TOGGLE_SCROLL: u8 = 4;

// ---------------------------------------------------------------------------
// The field, behind an interface
// ---------------------------------------------------------------------------

/// One edit of the field. Everything the card can do to the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Replace the selection (or insert at the caret) with this text.
    Insert(String),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    SelectAll,
}

/// The input field as the card sees it. `BufferedInput` is option A's
/// implementation; a real `EDIT` control (option B) would implement this same
/// trait and the card, the hook and the disarm rules would not change.
pub trait TextInput {
    /// The current text, always valid UTF-8 and free of line breaks.
    fn text(&self) -> &str;
    /// Byte offset of the caret inside `text()`; always on a char boundary.
    fn caret(&self) -> usize;
    /// Selected byte range, normalized `(start, end)`, `None` when empty.
    fn selection(&self) -> Option<(usize, usize)>;
    /// Apply one edit. `true` when the text or caret actually changed.
    fn apply(&mut self, edit: Edit) -> bool;
    /// Drop the text and the selection (card close, submit).
    fn clear(&mut self);
}

/// Option A's field: a `String` plus a caret and an optional selection, both
/// kept on char boundaries. Nothing else — in particular no history, no
/// logging, no persistence (see the module docs).
#[derive(Debug, Default, Clone)]
pub struct BufferedInput {
    text: String,
    caret: usize,
    selection: Option<(usize, usize)>,
}

impl BufferedInput {
    pub fn new() -> BufferedInput {
        BufferedInput::default()
    }

    /// The byte index just after the previous character at or before `at`.
    fn prev_boundary(&self, at: usize) -> usize {
        self.text[..at]
            .chars()
            .next_back()
            .map(|c| at - c.len_utf8())
            .unwrap_or(0)
    }

    /// The byte index just after the character starting at or after `at`.
    fn next_boundary(&self, at: usize) -> usize {
        self.text[at..]
            .chars()
            .next()
            .map(|c| at + c.len_utf8())
            .unwrap_or(self.text.len())
    }

    /// Drop the selection and leave the caret where the selection started.
    fn clear_selection(&mut self) {
        if let Some((start, _)) = self.selection.take() {
            self.caret = start;
        }
    }

    /// Replace the selection (or the caret position) with `insert`, leaving
    /// the caret after the inserted text.
    fn replace_range(&mut self, start: usize, end: usize, insert: &str) {
        self.text.replace_range(start..end, insert);
        self.caret = start + insert.len();
        self.selection = None;
    }
}

impl TextInput for BufferedInput {
    fn text(&self) -> &str {
        &self.text
    }

    fn caret(&self) -> usize {
        self.caret
    }

    fn selection(&self) -> Option<(usize, usize)> {
        self.selection
    }

    fn apply(&mut self, edit: Edit) -> bool {
        match edit {
            Edit::Insert(insert) => {
                if insert.is_empty() && self.selection.is_none() {
                    return false;
                }
                let (start, end) = self.selection.unwrap_or((self.caret, self.caret));
                self.replace_range(start, end, &insert);
                true
            }
            Edit::Backspace => match self.selection {
                Some((start, end)) => {
                    self.replace_range(start, end, "");
                    true
                }
                None if self.caret == 0 => false,
                None => {
                    let start = self.prev_boundary(self.caret);
                    self.replace_range(start, self.caret, "");
                    true
                }
            },
            Edit::Delete => match self.selection {
                Some((start, end)) => {
                    self.replace_range(start, end, "");
                    true
                }
                None if self.caret >= self.text.len() => false,
                None => {
                    let end = self.next_boundary(self.caret);
                    self.replace_range(self.caret, end, "");
                    true
                }
            },
            Edit::Left => {
                let target = match self.selection {
                    Some((start, _)) => start,
                    None => self.prev_boundary(self.caret),
                };
                self.selection = None;
                let changed = target != self.caret;
                self.caret = target;
                changed
            }
            Edit::Right => {
                let target = match self.selection {
                    Some((end, _)) => end,
                    None => self.next_boundary(self.caret),
                };
                self.selection = None;
                let changed = target != self.caret;
                self.caret = target;
                changed
            }
            Edit::Home => {
                self.clear_selection();
                let changed = self.caret != 0;
                self.caret = 0;
                changed
            }
            Edit::End => {
                self.clear_selection();
                let end = self.text.len();
                let changed = self.caret != end;
                self.caret = end;
                changed
            }
            Edit::SelectAll => {
                if self.text.is_empty() {
                    return false;
                }
                let all = (0, self.text.len());
                if self.selection == Some(all) {
                    return false;
                }
                self.selection = Some(all);
                true
            }
        }
    }

    fn clear(&mut self) {
        self.text.clear();
        self.caret = 0;
        self.selection = None;
    }
}

/// Turn clipboard text into something a one-line field can hold: line breaks
/// become spaces, other control characters are dropped, the result is trimmed.
/// Unicode (accents, CJK, emoji) is kept as it is.
pub fn sanitize_paste(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            // Any run of whitespace (line breaks, tabs, repeated spaces)
            // collapses into the one separator below, and never leads.
            if !out.is_empty() {
                space = true;
            }
            continue;
        }
        if c.is_control() {
            continue; // bells and the like are simply dropped
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// Which keys are ours
// ---------------------------------------------------------------------------

/// The modifier state the hook tracks (see `window.rs`): left/right variants
/// are collapsed, `alt_right` alone is AltGr rather than a shortcut.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt_left: bool,
    pub alt_right: bool,
    pub win: bool,
    pub shift: bool,
}

/// What the UI thread should do with a key the hook consumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    /// Translate the key (`ToUnicodeEx`) and insert what comes out.
    Char,
    Edit(Edit),
    /// Ctrl+V: read the clipboard on the UI thread and insert it.
    Paste,
    /// Enter: the card submits the field.
    Submit,
    /// Esc: let the field go (the card decides what happens to the text).
    Disarm,
}

/// A key we take while the field is armed, or `None` to pass it through.
///
/// The owner's rule: plain typing, Backspace, Delete, arrows, Home, End,
/// Enter and Esc are consumed; Ctrl/Alt(left)/Win combinations pass through
/// except Ctrl+V and Ctrl+A; AltGr (`alt_right` on its own) is typing, not a
/// shortcut, so AltGr layouts keep working.
pub fn classify(vk: u32, mods: Modifiers) -> Option<Intent> {
    if mods.win || mods.alt_left {
        return None; // Win+*, Alt+* always belong to the system/app
    }
    let altgr = mods.alt_right && !mods.alt_left;
    if mods.ctrl && !altgr {
        // The two exceptions the owner allowed.
        if !mods.shift && vk == VK_A.0 as u32 {
            return Some(Intent::Edit(Edit::SelectAll));
        }
        if !mods.shift && vk == VK_V.0 as u32 {
            return Some(Intent::Paste);
        }
        return None; // every other Ctrl combo passes through
    }
    match vk {
        v if v == VK_RETURN.0 as u32 => Some(Intent::Submit),
        v if v == VK_ESCAPE.0 as u32 => Some(Intent::Disarm),
        v if v == VK_BACK.0 as u32 => Some(Intent::Edit(Edit::Backspace)),
        v if v == VK_DELETE.0 as u32 => Some(Intent::Edit(Edit::Delete)),
        v if v == VK_LEFT.0 as u32 => Some(Intent::Edit(Edit::Left)),
        v if v == VK_RIGHT.0 as u32 => Some(Intent::Edit(Edit::Right)),
        // Up/Down belong to a single line: taken so the taskbar behind us
        // does not react, but they move nothing.
        v if v == VK_UP.0 as u32 || v == VK_DOWN.0 as u32 => Some(Intent::Edit(Edit::Home)),
        v if v == VK_HOME.0 as u32 => Some(Intent::Edit(Edit::Home)),
        v if v == VK_END.0 as u32 => Some(Intent::Edit(Edit::End)),
        v if is_typing_key(v) => Some(Intent::Char),
        _ => None,
    }
}

/// Keys that produce a character: letters, digits, the numpad, Space and the
/// OEM (punctuation) keys, including the ISO key next to the left Shift.
/// Tab and the function keys are deliberately absent — they are not typing.
pub fn is_typing_key(vk: u32) -> bool {
    (VK_A.0 as u32..=VK_Z.0 as u32).contains(&vk)
        || (VK_0.0 as u32..=VK_9.0 as u32).contains(&vk)
        || (VK_NUMPAD0.0 as u32..=VK_NUMPAD9.0 as u32).contains(&vk)
        || matches!(
                vk,
                v if v == VK_SPACE.0 as u32
                || v == VK_DECIMAL.0 as u32
                || v == VK_ADD.0 as u32
                || v == VK_SUBTRACT.0 as u32
                || v == VK_MULTIPLY.0 as u32
                // 0xBA..=0xDF: the OEM punctuation block (US `;:`, `-=`, `[]`,
                // `` ` ``, `'\`, `/,` and the keys beside them), plus the dead
                // keys layouts park in that range — `ToUnicodeEx` decides what
                // they actually produce.
                || (VK_OEM_1.0 as u32..=VK_OEM_8.0 as u32).contains(&v)
                // The extra key on ISO layouts, beside the left Shift.
                || v == VK_OEM_102.0 as u32
        )
}

// ---------------------------------------------------------------------------
// What the hook packs for the UI thread
// ---------------------------------------------------------------------------

/// Modifier bits as the hook tracks them (one bit per left/right pair).
pub const MOD_CTRL: u8 = 1;
pub const MOD_ALT_LEFT: u8 = 2;
pub const MOD_ALT_RIGHT: u8 = 4;
pub const MOD_WIN: u8 = 8;
pub const MOD_SHIFT: u8 = 16;

pub fn mods_bits(m: Modifiers) -> u8 {
    (if m.ctrl { MOD_CTRL } else { 0 })
        | (if m.alt_left { MOD_ALT_LEFT } else { 0 })
        | (if m.alt_right { MOD_ALT_RIGHT } else { 0 })
        | (if m.win { MOD_WIN } else { 0 })
        | (if m.shift { MOD_SHIFT } else { 0 })
}

pub fn mods_from_bits(bits: u8) -> Modifiers {
    Modifiers {
        ctrl: bits & MOD_CTRL != 0,
        alt_left: bits & MOD_ALT_LEFT != 0,
        alt_right: bits & MOD_ALT_RIGHT != 0,
        win: bits & MOD_WIN != 0,
        shift: bits & MOD_SHIFT != 0,
    }
}

/// The toggle bit a key flips (Caps/Num/Scroll), or `None` for any other
/// key. The toggle keys are never classified, so they always pass through —
/// the hook just keeps the bit current for the next `ToUnicodeEx`.
pub fn toggle_bit(vk: u32) -> Option<u8> {
    if vk == VK_CAPITAL.0 as u32 {
        Some(TOGGLE_CAPS)
    } else if vk == VK_NUMLOCK.0 as u32 {
        Some(TOGGLE_NUM)
    } else if vk == VK_SCROLL.0 as u32 {
        Some(TOGGLE_SCROLL)
    } else {
        None
    }
}

/// Fold one key transition into the modifier bits. Left/right variants
/// collapse into the single bit the classifier uses, and every other key
/// leaves the bits untouched.
pub fn track_modifiers(bits: u8, vk: u32, down: bool) -> u8 {
    let bit = if vk == VK_LCONTROL.0 as u32 || vk == VK_RCONTROL.0 as u32 {
        MOD_CTRL
    } else if vk == VK_LMENU.0 as u32 {
        MOD_ALT_LEFT
    } else if vk == VK_RMENU.0 as u32 {
        MOD_ALT_RIGHT
    } else if vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32 {
        MOD_WIN
    } else if vk == VK_LSHIFT.0 as u32 || vk == VK_RSHIFT.0 as u32 || vk == VK_SHIFT.0 as u32 {
        MOD_SHIFT
    } else {
        return bits;
    };
    if down {
        bits | bit
    } else {
        bits & !bit
    }
}

/// Hook → UI thread: modifiers (bits 0..4), toggles (5..7) and the scan code
/// (8..23) in one machine word, so the message carries the exact snapshot
/// the classifier saw instead of re-reading shared state later.
pub fn pack_key(mods: u8, toggles: u8, scancode: u32) -> u32 {
    (mods as u32 & 0x1F) | ((toggles as u32 & 0x07) << 5) | ((scancode & 0xFFFF) << 8)
}

pub fn unpack_key(packed: u32) -> (Modifiers, u8, u32) {
    (
        mods_from_bits((packed & 0x1F) as u8),
        ((packed >> 5) & 0x07) as u8,
        (packed >> 8) & 0xFFFF,
    )
}

/// The physical modifier state, read once when the row arms: the hook only
/// sees keys from that moment on, and Shift may already be down.
pub fn current_modifiers() -> Modifiers {
    let down = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0 };
    Modifiers {
        shift: down(VK_SHIFT),
        ctrl: down(VK_CONTROL),
        alt_left: down(VK_LMENU),
        alt_right: down(VK_RMENU),
        win: down(VK_LWIN) || down(VK_RWIN),
    }
}

// ---------------------------------------------------------------------------
// Arming
// ---------------------------------------------------------------------------

/// Why the field let go, for the log-free `disarm` result and for tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisarmReason {
    /// Esc.
    Esc,
    /// The card closed.
    CardClosed,
    /// Another window took the foreground, or a click landed outside.
    FocusLost,
    /// [`INPUT_IDLE_DISARM`] passed without a key.
    Idle,
}

/// Armed/disarmed with the idle deadline. Pure: `Instant` is passed in, so
/// the rules are unit-testable without waiting 30 seconds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Arming {
    armed: bool,
    last_key: Option<Instant>,
}

impl Arming {
    pub fn new() -> Arming {
        Arming::default()
    }

    pub fn arm(&mut self, now: Instant) {
        self.armed = true;
        self.last_key = Some(now);
    }

    /// Let go. Returns `true` only when something actually changed, so the
    /// caller knows whether to kill the caret timer.
    pub fn disarm(&mut self, _reason: DisarmReason) -> bool {
        let was = self.armed;
        self.armed = false;
        self.last_key = None;
        was
    }

    pub fn is_armed(&self) -> bool {
        self.armed
    }

    /// A key arrived: keep the field alive for another
    /// [`INPUT_IDLE_DISARM`].
    pub fn key(&mut self, now: Instant) {
        if self.armed {
            self.last_key = Some(now);
        }
    }

    /// `Some(DisarmReason::Idle)` once the field has been silent for too
    /// long; `None` while it should stay up.
    pub fn idle(&self, now: Instant) -> Option<DisarmReason> {
        if !self.armed {
            return None;
        }
        let last = self.last_key?;
        (now.duration_since(last) >= INPUT_IDLE_DISARM).then_some(DisarmReason::Idle)
    }
}

// ---------------------------------------------------------------------------
// The state array ToUnicodeEx wants
// ---------------------------------------------------------------------------

/// Build the 256-byte keyboard state for `ToUnicodeEx` from the modifiers the
/// hook tracks and the toggle bits (Caps/Num/Scroll) the island maintains.
///
/// AltGr sets the Control bit as well as the Menu bit, which is exactly how
/// Windows presents Right Alt to a layout — that is what makes `AltGr+Q` an
/// `@` on an AltGr keyboard.
pub fn key_state(mods: Modifiers, toggles: u8) -> [u8; 256] {
    let mut state = [0u8; 256];
    let mut press = |vk: u16| state[vk as usize] |= 0x80;
    let altgr = mods.alt_right && !mods.alt_left;
    if mods.shift {
        press(VK_SHIFT.0);
        press(VK_LSHIFT.0);
        press(VK_RSHIFT.0);
    }
    if mods.ctrl || altgr {
        press(VK_CONTROL_CODE);
        press(VK_LCONTROL.0);
        press(VK_RCONTROL.0);
    }
    if mods.alt_left || mods.alt_right {
        press(VK_MENU_CODE);
        press(VK_LMENU.0);
        press(VK_RMENU.0);
    }
    if mods.win {
        press(VK_LWIN.0);
        press(VK_RWIN.0);
    }
    if toggles & TOGGLE_CAPS != 0 {
        state[VK_CAPITAL.0 as usize] |= 0x40;
    }
    if toggles & TOGGLE_NUM != 0 {
        state[VK_NUMLOCK.0 as usize] |= 0x40;
    }
    if toggles & TOGGLE_SCROLL != 0 {
        state[VK_SCROLL.0 as usize] |= 0x40;
    }
    state
}

/// `VK_CONTROL` (0x11).
const VK_CONTROL_CODE: u16 = 0x11;
/// `VK_MENU` (Alt, 0x12).
const VK_MENU_CODE: u16 = 0x12;

/// Extract the three toggle bits from a `GetKeyboardState` array, so a hook
/// install starts from whatever the thread last knew.
pub fn toggles_from(state: &[u8; 256]) -> u8 {
    let mut toggles = 0u8;
    if state[VK_CAPITAL.0 as usize] & 0x40 != 0 {
        toggles |= TOGGLE_CAPS;
    }
    if state[VK_NUMLOCK.0 as usize] & 0x40 != 0 {
        toggles |= TOGGLE_NUM;
    }
    if state[VK_SCROLL.0 as usize] & 0x40 != 0 {
        toggles |= TOGGLE_SCROLL;
    }
    toggles
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_C, VK_D, VK_OEM_COMMA, VK_Q, VK_TAB, VK_X,
    };

    fn plain() -> Modifiers {
        Modifiers::default()
    }

    fn ctrl() -> Modifiers {
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        }
    }

    #[test]
    fn only_the_allowed_keys_are_taken() {
        // Plain typing and the editing keys the owner listed.
        assert_eq!(classify(VK_A.0 as u32, plain()), Some(Intent::Char));
        assert_eq!(classify(VK_SPACE.0 as u32, plain()), Some(Intent::Char));
        assert_eq!(classify(VK_OEM_COMMA.0 as u32, plain()), Some(Intent::Char));
        assert_eq!(
            classify(VK_BACK.0 as u32, plain()),
            Some(Intent::Edit(Edit::Backspace))
        );
        assert_eq!(
            classify(VK_DELETE.0 as u32, plain()),
            Some(Intent::Edit(Edit::Delete))
        );
        assert_eq!(
            classify(VK_LEFT.0 as u32, plain()),
            Some(Intent::Edit(Edit::Left))
        );
        assert_eq!(
            classify(VK_RIGHT.0 as u32, plain()),
            Some(Intent::Edit(Edit::Right))
        );
        assert_eq!(
            classify(VK_HOME.0 as u32, plain()),
            Some(Intent::Edit(Edit::Home))
        );
        assert_eq!(
            classify(VK_END.0 as u32, plain()),
            Some(Intent::Edit(Edit::End))
        );
        assert_eq!(classify(VK_RETURN.0 as u32, plain()), Some(Intent::Submit));
        assert_eq!(classify(VK_ESCAPE.0 as u32, plain()), Some(Intent::Disarm));
        // Shift is not a shortcut modifier: it still types.
        assert_eq!(
            classify(
                VK_A.0 as u32,
                Modifiers {
                    shift: true,
                    ..plain()
                }
            ),
            Some(Intent::Char)
        );
    }

    #[test]
    fn shortcuts_pass_through_except_paste_and_select_all() {
        // Everything with Ctrl, Alt (left) or Win passes through...
        assert_eq!(classify(VK_C.0 as u32, ctrl()), None);
        assert_eq!(classify(VK_X.0 as u32, ctrl()), None);
        assert_eq!(
            classify(
                VK_TAB.0 as u32,
                Modifiers {
                    alt_left: true,
                    ..plain()
                }
            ),
            None
        );
        assert_eq!(
            classify(
                VK_D.0 as u32,
                Modifiers {
                    win: true,
                    ..plain()
                }
            ),
            None
        );
        // ... except Ctrl+V and Ctrl+A, exactly as approved.
        assert_eq!(classify(VK_V.0 as u32, ctrl()), Some(Intent::Paste));
        assert_eq!(
            classify(VK_A.0 as u32, ctrl()),
            Some(Intent::Edit(Edit::SelectAll))
        );
        // Ctrl+Shift+A is not Ctrl+A: it passes.
        assert_eq!(
            classify(
                VK_A.0 as u32,
                Modifiers {
                    ctrl: true,
                    shift: true,
                    ..plain()
                }
            ),
            None
        );
        // Nor is Ctrl+Alt+V (an AltGr keyboard's Ctrl+Alt emulation).
        assert_eq!(
            classify(
                VK_V.0 as u32,
                Modifiers {
                    ctrl: true,
                    alt_left: true,
                    ..plain()
                }
            ),
            None
        );
    }

    #[test]
    fn altgr_is_typing_not_a_shortcut() {
        let altgr = Modifiers {
            alt_right: true,
            ..plain()
        };
        // Right Alt alone must not swallow the key: AltGr layouts type with it.
        assert_eq!(classify(VK_Q.0 as u32, altgr), Some(Intent::Char));
        assert_eq!(classify(VK_OEM_COMMA.0 as u32, altgr), Some(Intent::Char));
        // ... and the state array carries Control+Menu, as Windows does.
        let state = key_state(altgr, 0);
        assert!(state[VK_CONTROL_CODE as usize] & 0x80 != 0);
        assert!(state[VK_MENU_CODE as usize] & 0x80 != 0);
        // Left Alt is still a shortcut modifier.
        assert_eq!(
            classify(
                VK_Q.0 as u32,
                Modifiers {
                    alt_left: true,
                    ..plain()
                }
            ),
            None
        );
    }

    #[test]
    fn keys_that_are_not_typing_pass_through() {
        assert_eq!(classify(VK_TAB.0 as u32, plain()), None);
        assert_eq!(classify(VK_F5_CODE, plain()), None);
        assert_eq!(classify(VK_ESCAPE.0 as u32, ctrl()), None); // Ctrl+Esc is the Start menu
        assert_eq!(classify(VK_RETURN.0 as u32, ctrl()), None);
    }

    const VK_F5_CODE: u32 = 0x74;

    #[test]
    fn the_field_edits_text_on_char_boundaries() {
        let mut field = BufferedInput::new();
        assert!(field.apply(Edit::Insert("wifi off".into())));
        assert_eq!(field.text(), "wifi off");
        assert_eq!(field.caret(), 8);

        assert!(field.apply(Edit::Left));
        assert!(field.apply(Edit::Left));
        assert!(field.apply(Edit::Left));
        assert!(field.apply(Edit::Insert("X".into())));
        assert_eq!(field.text(), "wifi Xoff");

        assert!(field.apply(Edit::Home));
        assert!(field.apply(Edit::Delete));
        assert_eq!(field.text(), "ifi Xoff");

        assert!(field.apply(Edit::End));
        assert!(!field.apply(Edit::Delete)); // nothing past the end
        assert!(field.apply(Edit::Backspace));
        assert_eq!(field.text(), "ifi Xof");
        assert!(field.apply(Edit::Backspace));
        assert_eq!(field.text(), "ifi Xo");
        // Both backspaces left the caret at the end, so Delete has nothing.
        assert!(!field.apply(Edit::Delete));
    }

    #[test]
    fn unicode_survives_editing_and_paste() {
        let mut field = BufferedInput::new();
        field.apply(Edit::Insert("héllo नमस्ते 🎉".into()));
        assert_eq!(field.caret(), field.text().len());
        field.apply(Edit::Home);
        field.apply(Edit::Right);
        field.apply(Edit::Backspace);
        assert_eq!(field.text(), "éllo नमस्ते 🎉");

        field.apply(Edit::SelectAll);
        assert_eq!(field.selection(), Some((0, field.text().len())));
        field.apply(Edit::Insert("wifi off".into()));
        assert_eq!(field.text(), "wifi off");
        assert_eq!(field.selection(), None);
    }

    #[test]
    fn selection_collapses_the_way_a_text_field_does() {
        let mut field = BufferedInput::new();
        field.apply(Edit::Insert("abcdef".into()));
        field.apply(Edit::Home);
        field.apply(Edit::Right);
        field.apply(Edit::Right);
        // Shift is not modelled: the card selects with Ctrl+A, so a selection
        // only ever comes from there — moving collapses it to its start.
        field.apply(Edit::SelectAll);
        field.apply(Edit::Left);
        assert_eq!(field.selection(), None);
        assert_eq!(field.caret(), 0);
    }

    #[test]
    fn pasted_text_becomes_one_clean_line() {
        assert_eq!(sanitize_paste("two\r\nlines\there"), "two lines here");
        assert_eq!(sanitize_paste("  spaced  out  "), "spaced out");
        assert_eq!(sanitize_paste("a  \r\n  b"), "a b");
        assert_eq!(sanitize_paste("café ☕"), "café ☕");
        assert_eq!(sanitize_paste("bell\u{7}end"), "bellend");
        assert_eq!(sanitize_paste("\r\n"), "");
        assert_eq!(sanitize_paste(""), "");
    }

    #[test]
    fn the_field_only_stores_what_was_typed() {
        // The owner's privacy rule: the buffer is the single copy; `clear`
        // leaves nothing behind for a later card to find.
        let mut field = BufferedInput::new();
        field.apply(Edit::Insert("secret command".into()));
        assert_eq!(field.text(), "secret command");
        field.clear();
        assert_eq!(field.text(), "");
        assert_eq!(field.caret(), 0);
        assert_eq!(field.selection(), None);
    }

    #[test]
    fn disarm_rules_follow_the_owners_list() {
        let t0 = Instant::now();
        let mut arming = Arming::new();
        assert!(!arming.is_armed());

        // Arming twice is idempotent and restarts the idle clock.
        arming.arm(t0);
        assert!(arming.is_armed());
        arming.arm(t0 + Duration::from_secs(10));
        assert!(arming.is_armed());

        // The clock restarted at t0+10, so 30 s of silence means t0+40.
        assert_eq!(arming.idle(t0 + Duration::from_secs(39)), None);
        assert_eq!(
            arming.idle(t0 + Duration::from_secs(40)),
            Some(DisarmReason::Idle)
        );

        // Any key buys another full window.
        arming.key(t0 + Duration::from_secs(39));
        assert_eq!(arming.idle(t0 + Duration::from_secs(68)), None);
        assert_eq!(
            arming.idle(t0 + Duration::from_secs(69)),
            Some(DisarmReason::Idle)
        );

        // Esc, card close and focus loss all let go, exactly once each.
        assert!(arming.disarm(DisarmReason::Esc));
        assert!(!arming.is_armed());
        assert!(!arming.disarm(DisarmReason::Esc));
        assert!(!arming.disarm(DisarmReason::CardClosed));
        assert!(!arming.disarm(DisarmReason::FocusLost));
        // A disarmed field never reports idle and never restarts on a key.
        assert_eq!(arming.idle(t0 + Duration::from_secs(600)), None);
        arming.key(t0 + Duration::from_secs(601));
        assert!(!arming.is_armed());
    }

    #[test]
    fn the_idle_window_is_thirty_seconds() {
        assert_eq!(INPUT_IDLE_DISARM, Duration::from_secs(30));
    }

    #[test]
    fn toggles_round_trip_through_the_state_array() {
        let state = key_state(plain(), TOGGLE_CAPS | TOGGLE_SCROLL);
        assert!(state[VK_CAPITAL.0 as usize] & 0x40 != 0);
        assert!(state[VK_SCROLL.0 as usize] & 0x40 != 0);
        assert_eq!(state[VK_NUMLOCK.0 as usize] & 0x40, 0);
        assert_eq!(toggles_from(&state), TOGGLE_CAPS | TOGGLE_SCROLL);

        let shifted = key_state(
            Modifiers {
                shift: true,
                ctrl: true,
                alt_left: true,
                win: true,
                ..plain()
            },
            0,
        );
        assert!(shifted[VK_SHIFT.0 as usize] & 0x80 != 0);
        assert!(shifted[VK_CONTROL_CODE as usize] & 0x80 != 0);
        assert!(shifted[VK_MENU_CODE as usize] & 0x80 != 0);
        assert!(shifted[VK_LWIN.0 as usize] & 0x80 != 0);
    }

    #[test]
    fn modifier_bits_round_trip_and_track_transitions() {
        let mut bits = 0;
        // Press and release each modifier; the pair collapses to one bit.
        bits = track_modifiers(bits, VK_LCONTROL.0 as u32, true);
        assert!(mods_from_bits(bits).ctrl);
        bits = track_modifiers(bits, VK_RCONTROL.0 as u32, false);
        assert!(!mods_from_bits(bits).ctrl);
        bits = track_modifiers(bits, VK_LSHIFT.0 as u32, true);
        bits = track_modifiers(bits, VK_RMENU.0 as u32, true);
        let mods = mods_from_bits(bits);
        assert!(mods.shift && mods.alt_right && !mods.alt_left && !mods.ctrl);
        assert_eq!(mods_bits(mods), bits);
        // A typing key never changes the bits.
        assert_eq!(track_modifiers(bits, VK_A.0 as u32, true), bits);
    }

    #[test]
    fn the_hook_snapshot_packs_modifiers_toggles_and_scancode() {
        let mods = MOD_CTRL | MOD_ALT_RIGHT;
        let packed = pack_key(mods, TOGGLE_CAPS | TOGGLE_NUM, 0x1E);
        let (out, toggles, scancode) = unpack_key(packed);
        assert_eq!(mods_bits(out), mods);
        assert_eq!(toggles, TOGGLE_CAPS | TOGGLE_NUM);
        assert_eq!(scancode, 0x1E);
        // Nothing spills between the three fields, and the top byte stays
        // free for a future field (16777215 = 0x00FF_FFFF).
        assert_eq!(pack_key(0, 0, 0), 0);
        assert_eq!(pack_key(0x1F, 0x07, 0xFFFF), 0x00FF_FFFF);
    }

    #[test]
    fn only_the_three_toggle_keys_report_a_toggle_bit() {
        assert_eq!(toggle_bit(VK_CAPITAL.0 as u32), Some(TOGGLE_CAPS));
        assert_eq!(toggle_bit(VK_NUMLOCK.0 as u32), Some(TOGGLE_NUM));
        assert_eq!(toggle_bit(VK_SCROLL.0 as u32), Some(TOGGLE_SCROLL));
        assert_eq!(toggle_bit(VK_A.0 as u32), None);
        assert_eq!(toggle_bit(VK_RETURN.0 as u32), None);
    }
}
