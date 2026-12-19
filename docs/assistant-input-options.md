# 5.3 — Typed input for the assistant card: options

DECISION GATE. Nothing below is built yet; the text field waits for the owner's
answer. The card draws everything itself (Direct2D on the island's own window),
the flyout is `WS_EX_NOACTIVATE` — the island can never take keyboard focus —
and there is already a scoped `WH_KEYBOARD_LL` hook used for rail navigation
(`window.rs`: `install_keyboard_hook` / `low_level_keyboard_proc`, armed only
while the rail is up, always forwarding, never swallowing).

All three options share the same field: one line of text, Enter submits,
Esc clears/closes, Backspace edits, the buffer lives only in the card's view
model, is dropped when the card closes, and is **never logged and never sent
anywhere except as the engine's `submit` text**.

## Option A — scoped low-level keyboard hook + self-drawn caret (recommended)

While the input row is armed (the user clicked it), extend the existing
`WH_KEYBOARD_LL` hook: translate each key with `ToUnicodeEx` + `GetKeyboardState`
on the UI thread, append it to the field buffer, and **consume** the key so it
does not also reach the foreground app. Disarm on Esc, click outside, card close
or window destroy. The caret is drawn by us (a thin rect blinking on the card's
own 800 ms cadence, killed when the card closes).

- (+) No change to the island's `WS_EX_NOACTIVATE` model: focus, z-order,
  auto-close and the outside-click hook all keep behaving exactly as today.
- (+) Reuses a hook pattern the repo already ships and tests; `ToUnicodeEx`,
  `GetKeyboardState` are already enabled in `Cargo.toml`
  (`Win32_UI_Input_KeyboardAndMouse`) — no new feature, no new crate.
- (+) The field looks exactly like the rest of the card: our font, radius,
  selection and caret.
- (−) **No IME**: CJK/emoji composition will not work (the brief accepts this).
  Dead keys and layout switches are handled by `ToUnicodeEx`, not by an IME.
- (−) A low-level hook sees every keystroke system-wide while it is installed.
  Mitigation: installed only while the input row is armed, consuming only in
  that window, never writing a key to the log or to disk, and removed on every
  path out (Esc, blur, close, destroy).
- (−) Consuming keys is new behaviour: today's rail hook forwards everything.
  Wrong arming = eaten keystrokes in the user's other app, so arming must be
  explicit (a click into the row) and the test suite must cover arm/disarm.

## Option B — activate the flyout and host a real `EDIT` child control

Make the flyout activatable while the input row is used, and place a Win32
`EDIT` control over the row (styled to match).

- (+) Native caret, selection, clipboard, undo and **IME** support; least code.
- (−) Changes the island's no-activate model exactly where it is most delicate:
  clicking the field would make the island the foreground window, which
  interacts with the outside-click hook, the 700 ms auto-close, the z-order
  guard and "never steals focus from the user's app".
- (−) A themed `EDIT` over a Direct2D card fights the design (background,
  rounding, selection colour, dark mode) and adds a child HWND to a window that
  currently has none.

## Option C — activate the flyout and read `WM_KEYDOWN`/`WM_CHAR` ourselves

Same activation change as B, but no child control: the flyout window proc
receives the keys and we build the string ourselves (still self-drawn caret).

- (+) No hook at all; translation comes from the normal message path.
- (−) Same focus/activation cost as B, and IME would additionally need
  `WM_IME_*` handling — i.e. B's complexity without B's IME payoff.

## Recommendation

**Option A.** It is the only one that keeps the island's window model — the
part of this codebase with the most scar tissue — untouched, it reuses the hook
machinery that already exists, it needs no new dependency, and the cost it
pays (no IME, careful arm/disarm) is exactly what the brief already accepted.

## Not decided here

- Whether the mic button in the same row is wired in 5.3 or left as a
  state-only decoration until voice input exists (5.5 decides the card).
- The exact arming rule (click into the row only, or click anywhere in the
  card) — I propose **click into the row**, so a card opened for reading never
  eats a key.
