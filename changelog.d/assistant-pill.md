- Added the assistant's pill states (opt-in `assistant` feature): the pill
  rests on "Ask your PC" and claims nothing while the engine is idle, runs a
  travelling wave under its words whenever the engine is listening, thinking
  or working, swaps to a green check when a turn finishes and to an amber
  "Failed" tile when it does not. The picture comes from one pure function,
  so the open card and the pill can never disagree, and the 80 ms animation
  tick exists only while there is a wave to draw — an idle engine still costs
  0 % CPU. Clicking the assistant's pill now starts the engine too (the rail
  button already did), and a submit typed before the engine is reachable
  keeps its line instead of losing it.
