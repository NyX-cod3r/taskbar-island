# Assistant integration (Step 5) — progress

Re-read this file at the start of every task. Source of truth for the engine side:
`../windows-assistant/docs/ipc-contract.md` and `../windows-assistant/docs/decisions.md`
(read-only).

## 5.1 Worktree and branch (done)

- Read-only checks in `taskbar-island`: current branch **v0.13.4** (HEAD `13940f7`).
  The working tree had 10 **untracked** files under `docs/shelf-research/` (dated
  2026-11-22, old research notes; no modified tracked files) — STOPPED and asked per
  the brief; user said **proceed, leave them untouched**. They stay behind in the main
  checkout (untracked files are not carried into a worktree).
- Worktree created from the current branch:
  `D:\dynamic\taskbar-island-assistant-ui`, branch `feature/assistant` @ `13940f7`.
- Confirmed `git rev-parse --show-toplevel` → `D:/dynamic/taskbar-island-assistant-ui`;
  main checkout `taskbar-island` status unchanged (still only `?? docs/shelf-research/`).
- `docs/assistant-progress.md` (this file) and `docs/assistant-decisions.md` created.

Verified on this PC: branch, worktree path, main checkout untouched.

Next: 5.2 plumbing (feature flag, pipe worker, host launcher, ActivityKind::Assistant,
cfg rail geometry, state.rs priority + tests, fake engine).

## 5.2 Plumbing (pending)

## 5.3 Typed input — DECISION GATE (pending)

## 5.4 Pill states (pending)

## 5.5 Assistant card and history (pending)

## 5.6 Verification (pending)
