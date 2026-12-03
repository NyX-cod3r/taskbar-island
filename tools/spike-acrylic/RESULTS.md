# Spike: can DWM put a blur behind the island's card?

**Verdict: no. The card fill is opaque instead.**

v0.13.0 had to stop text showing through an open card. The card filled with
`#282828` at 95 % (`design::FLY_FILL_A`), so 5 % of whatever sat behind it
bled into every surface that uses `Theme::fly_fill()` — the flyout, the
notice card and the clipboard preview. Windows' own flyouts never do that,
and the obvious way to match them is DWM's system backdrop, the API Start
menu and the flyouts use.

It does not work here. Everything below was measured, not read off a return
code — every DWM call in these scripts returns `S_OK` regardless of what
actually ends up on screen.

## Scripts

| Script | What it answers |
|---|---|
| `spike.ps1` | Does any backdrop paint behind a `WS_EX_NOREDIRECTIONBITMAP` window shaped by a region? |
| `spike2.ps1` | Does it stop at the window *region*? Does DWM shadow a region window? |
| `spike3.ps1` | Is the backdrop a real blur, or a flat colour? |
| `with-transparency.ps1` | Re-runs `spike3` with Transparency effects on (and restores it). |
| `control-notepad.ps1` | Same attribute on an ordinary app window (Notepad is not installed here). |
| `spike4.ps1` | Which window style, if any, lets DWM blur? |
| `compare.ps1`, `compare2.ps1` | Pixel diffs against a no-window reference, in screen coordinates. |

Shots: `target\soak\acrylic\`, `target\soak\acrylic2\`,
`target\soak\acrylic3\`, `target\soak\acrylic4\`.

## Findings

1. **A backdrop does paint, and it stops at the window rect — not the
   region.** With a window rect of the card and a region of card + 44 DIP
   halo, the painted box was `(300,240)-(698,430)`: the card exactly, halo
   untouched. With the rect grown to card + halo and the region shrunk to
   the card, the painted box was `(256,196)-(743,475)` — the whole rect.
   The region is ignored either way.

   That is fatal for this app: the card host's rect is `anchor.window`, the
   band spanning **pill + card + shadow halo**. A backdrop would lay a glass
   rectangle across the taskbar, and covering the halo would replace our
   hand-drawn shadow with a grey apron.

2. **It is a flat colour, never a blur.** Luminance stddev over the
   high-contrast terminal text genuinely behind the window:

   | variant | mean | stddev | centre |
   |---|---|---|---|
   | `WS_EX_NOREDIRECTIONBITMAP` + acrylic | 211.0 | **0.0** | `#D3D3D3` |
   | … + `DWMWA_USE_IMMERSIVE_DARK_MODE` | 84.0 | **0.0** | `#545454` |
   | plain redirected window + acrylic | 211.0 | **0.0** | `#D3D3D3` |
   | plain + acrylic + immersive dark | 84.0 | **0.0** | `#545454` |
   | plain, `WM_ERASEBKGND` left to DWM | 84.0 | **0.0** | `#545454` |
   | `WS_OVERLAPPEDWINDOW`, topmost or not | — | — | white client, no blur |

   `stddev 0.0` means perfectly uniform: not one trace of the text behind.
   Neither dark mode nor window style changes that, and neither does the
   Transparency effects setting — see 4.

3. **DWM casts no shadow for a region window.** A window with the island's
   region and no backdrop was pixel-identical to the bare desktop, which is
   why the island draws its own shadow inside `SHADOW_HALO` in the first
   place. Turning on a backdrop therefore cannot buy the halo back.

4. **Transparency effects on does not help.** `with-transparency.ps1` sets
   `HKCU\...\Themes\Personalize\EnableTransparency = 1`, broadcasts
   `WM_SETTINGCHANGE("ImmersiveColorSet")` the way Settings does (a bare
   registry write does not reach DWM — the first run proved that), waits, and
   re-measures: still `stddev 0.0` in every variant. The value is restored
   to `0` and re-broadcast in a `finally`, verified afterwards.

5. **No drop shadow is available** either, so the halo and the hand-drawn
   shadow have to stay whatever else changes.

## What shipped instead

`design::FLY_FILL_A` went `0.95 → 1.0`, so `Theme::fly_fill()` is fully
opaque in both taskbar tones. Text can no longer show through an open card,
under any Windows setting, with no screen capture, no extra window and no
new API. `card_fill_never_lets_the_desktop_through` in `theme.rs` guards it.

The pill stays translucent by design: it sits on the taskbar and is meant to
read as part of it. Only the card is opaque.

## Not tried

- A separate plain glass window sized to the card, drawn behind the card
  host, to get a backdrop that respects the card instead of the band. Only
  worth it if a backdrop actually blurred, and finding 2 says it does not.
- Capturing the area behind the card once per open, blurring it and drawing
  it ourselves. This would produce a genuine acrylic look with no DWM
  dependency, but it puts a transient screen snapshot in memory, so it needs
  an owner decision before it is attempted.
