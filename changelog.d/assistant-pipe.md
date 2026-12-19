- Added the assistant engine client behind the `assistant` feature (off by
  default): the island now speaks the engine's line protocol over the local
  named pipe `\\.\pipe\DynamicAssistant.v1` - one UTF-8 JSON object per line,
  `ready` read before the first write, unknown or malformed lines dropped
  instead of crashing. The connection starts lazily on the first assistant
  rail click (never at launch, so idle cost is untouched), resolves the host
  from the `assistantHost` setting, then `TASKBAR_ISLAND_ASSISTANT_HOST`, then
  `Assistant.Host.exe` beside the island, starts it with `--parent-pid` and
  retries every second before reporting "engine not found". Reads and writes
  run on two worker threads over an overlapped handle, so nothing ever blocks
  the UI thread; all six engine states, `say`/`done`/`error`, `choose`,
  `confirm.request` and `history` are parsed and unit-tested against the
  contract. The default build is unchanged.
