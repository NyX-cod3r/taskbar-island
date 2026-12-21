- Added the assistant card's body (opt-in `assistant` feature): under the
  input row the card now draws the design mock's violet mic button and its
  two suggestion chips ("Ask about screen", "Circle to search") as honest
  decoration — voice input and screen search do not exist yet, so both take
  no press, are disabled to UI Automation and only explain themselves in a
  tooltip — over a Recent section that shows the engine's last commands as
  rows: category glyph, the sentence you asked, the result line (amber when
  the engine logged a failure), the local `HH:MM` it happened at, and one
  violet button per row. That button offers `Undo` only for the action-log
  id the engine itself declared undoable in `done.undo` and `Again` (re-send
  the same sentence) for every other row, so it can never answer
  `not_undoable`. "All history" widens the section from the two most recent
  commands to the log's whole 30-item retention and makes the rows
  wheel-scrollable one row per notch; the card asks for the matching slice
  of the action log every time it opens, every time the mode flips, when a
  connection lands, and after each finished or failed turn, and the reply is
  stored on the surface so a card rebuild can never lose it. Timestamps are converted
  from the engine's UTC `u` stamp to this machine's clock (a stamp that will
  not parse shows an honest `--:--`), and the input row's own tooltip —
  written in 5.3 but never wired into the tooltip list — now actually
  appears.
