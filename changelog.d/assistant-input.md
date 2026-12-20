- Added typed input to the assistant card (opt-in `assistant` feature): clicking
  the one-line field arms a scoped keyboard hook, so only the keys the field
  claims — plain typing, Backspace/Delete, arrows, Home/End, Enter and Esc — are
  consumed while it is armed and every other key keeps reaching the app behind
  the taskbar. Text is translated with the focused app's own keyboard layout
  (dead keys and AltGr included), Ctrl+V pastes through the existing clipboard
  reader and Ctrl+A selects the line; Enter sends one `submit` message to the
  engine. The field shows its own blinking caret, lets go after 30 seconds
  without a key, on Esc, on a click outside or when another window takes the
  foreground, and its text is dropped with the card. Keys are never logged or
  stored anywhere — they only exist in the field's buffer and in the `submit`
  line that leaves the island.
