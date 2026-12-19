- Added an opt-in `assistant` cargo feature (off by default): the rail gains a
  sixth Assistant button drawn as the app's own circle-and-wave mark in violet
  #B69CFF. Six buttons fit the fixed card by re-pitching the stack (26 DIP
  buttons, 4 DIP gaps, 8 DIP spare at the bottom) while every hit target keeps
  its full 36 physical px and never overlaps its neighbour, and the
  assistant's pill priority — above music and the timer, never above a call,
  released again at idle — is unit-tested. The default build behaves exactly
  as before.
