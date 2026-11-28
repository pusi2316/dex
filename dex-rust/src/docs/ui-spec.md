# Dex UI spec — "Reactor" menu bar panel

Implementation spec for the Tauri frontend. The visual source of truth is the
two mockups in `docs/design/`:

- `reactor-compact.dc.html` — compact panel, 360×250
- `reactor-expanded.dc.html` — expanded panel, 360×620

They are design-canvas files: plain HTML/CSS with `{{hole}}` template bindings
and a small `renderVals()` script. Read them for layout, spacing, colors and
animation. Don't copy the template syntax or the `<x-dc>`/`<helmet>` wrappers
into the app; rebuild them as React components.

Live canvas (all directions, for context):
https://claude.ai/artifact/YH3nq4SvBsZSwfoYEWa4af

## Build order

Each step should work on its own before the next starts.

1. **Rust event pipeline** (tutor mode: Tauri events are new).
   Hotkey stop runs transcribe → ask_brain → speak in Rust and emits events
   (contract below). Test with a bare React `listen()` that logs to console.
2. **Menu bar shell**: tray icon, no dock icon, frameless panel positioned
   under the tray icon, hidden on launch and on blur.
3. **Compact panel**: top bar, reactor, status + equalizer + latest reply,
   command input, new conversation button.
4. **Expanded mode**: toggle button, window resize, readouts, stage tracker,
   log.
5. **Tray icon state**, animation pausing, polish.
6. **Context panel**: only after the RAG pipeline exists. Hide it until then.

## Event contract (Rust → frontend)

Emitted with `app_handle.emit(...)`, received with `listen()` from
`@tauri-apps/api/event`. The pipeline runs in Rust and emits whether or not
the panel is open; the UI only renders.

| Event | Payload | When |
|---|---|---|
| `dex://state` | `"idle" \| "listening" \| "transcribing" \| "thinking" \| "speaking" \| "error"` | every stage change |
| `dex://transcript` | `{ text: string, source: "voice" \| "typed", at: string }` | transcript ready, or typed input submitted |
| `dex://reply` | `{ text: string, at: string, model: string, latencyMs: number }` | brain reply ready |
| `dex://context` | `{ chunks: { file: string, score: number }[] }` | after retrieval (RAG; later) |
| `dex://error` | `{ stage: string, message: string }` | any failure |

`at` is an ISO timestamp; the log shows it as `HH:MM:SS`.

Frontend → Rust commands: `process_text(text)` (typed input; joins the
pipeline at the brain stage and emits the same events), `reset_conversation()`
(clears `ConversationState`), `set_panel_mode("compact" | "expanded")`
(resizes the window).

## Window and tray

- Tray: `TrayIconBuilder` (enable the `tray-icon` feature on `tauri`). Left
  click toggles the panel.
- No dock icon: `app.set_activation_policy(tauri::ActivationPolicy::Accessory)`
  on macOS.
- Position under the tray icon with `tauri-plugin-positioner`
  (`Position::TrayCenter`).
- Window: `decorations: false`, `resizable: false`, `visible: false`,
  `alwaysOnTop: true`, `skipTaskbar: true`. Rounded corners need
  `transparent: true`, which on macOS needs `macOSPrivateApi: true` in
  `tauri.conf.json`.
- Hide the window when it loses focus (`WindowEvent::Focused(false)`).
- Sizes: compact 360×250, expanded 360×620. Resize from Rust in
  `set_panel_mode`.
- Tray icon reflects state: a distinct icon while `listening`, so there is
  feedback with the panel closed.

## Design tokens

Define these once as CSS custom properties; never hardcode them in
components.

| Token | Value | Use |
|---|---|---|
| `--bg-page` | `#010203` | behind the panel (transparent window edge) |
| `--bg-panel` | `#04070B` | panel surface |
| `--bg-input` | `#050A10` | input, icon buttons |
| `--bg-active` | `#0B1A2C` | active/pressed button, send button |
| `--grid-line` | `#0B141D` | background grid |
| `--border` | `#17283A` | panel border |
| `--border-control` | `#1B2D40` | buttons, input, cards |
| `--ring-dim` | `#2C4A6B` | inactive rings, pending stage node |
| `--track` | `#132030` | empty meter and score-bar track |
| `--accent` | `#3D9BFF` | primary blue: rings, brackets, bars, prompt |
| `--accent-glow` | `#3D9BFF55` | glows (accent at 33% alpha) |
| `--accent-text` | `#8FD0FF` | state labels, Dex labels |
| `--core` | `#D6ECFF` | reactor core |
| `--text` | `#DCE6F0` | body text, user messages |
| `--text-bright` | `#EAF3FF` | wordmark |
| `--text-soft` | `#A9BCCF` | Dex replies, chunk names |
| `--text-dim` | `#5F7A93` | meta labels, timestamps, placeholder |
| `--icon` | `#8FB3D4` | icon buttons, completed stage labels |
| `--warn` | `#FFB547` | error state only (not in the mockups) |

Accent options to try later: `#5CC8FF`, `#2F7BFF`, `#7AA8FF`.

Type:
- **JetBrains Mono** 10–13px for labels, meta, timestamps, the input and
  the compact reply line. Uppercase labels use letter-spacing 0.08–0.14em.
- **Space Grotesk** 13px / 1.45 for log message bodies.
- Bundle both fonts locally (e.g. `@fontsource/jetbrains-mono`,
  `@fontsource/space-grotesk`). The app must work offline, so no Google
  Fonts link.

Radius: panel 6px, controls 2–3px. Borders 1px. Corner brackets: 14px
L-shapes, 6px from each corner, in `--accent`.

## Components

- `PanelFrame` — panel surface, grid background, scanline overlay, sweep band,
  corner brackets.
- `TopBar` — pulsing status square, `D.E.X` wordmark, meta text (compact:
  `SYS 0.4 · LINK OK`; expanded: `SESSION nn · n TURNS`), new conversation and
  expand/collapse buttons.
- `Reactor` — tick ring, counter-rotating arc, dashed ring (expanded only),
  glow ring, core. Props: `size` (100 compact, 132 expanded) and `state`.
- `Equalizer` — 24 bars, compact only, visible while `listening`.
- `ReplyLine` — compact only: the latest reply in mono with a blinking cursor.
- `Readouts` — expanded only: MODEL, LATENCY (left), STATE, CONTEXT (right).
- `StageTracker` — expanded only: four diamond nodes STT → VAULT → BRAIN →
  SPEAK. Done = filled, active = outlined + glow + pulse, pending = dim
  outline.
- `Log` — expanded only, scrollable, auto-scrolls to the newest entry. User
  entries: `HH:MM:SS · YOU · VOICE|TYPED` in `--text-dim`, body in `--text`.
  Dex entries: indented with a 1px `--accent` left rule, label in
  `--accent-text`, body in `--text-soft`.
- `ContextPanel` — expanded only, after RAG: `RETRIEVED · RERANKED` and one
  row per chunk (file name, score bar, score).
- `CommandInput` — `>_` prompt, input (placeholder `awaiting input`), send
  button. Enter submits through `process_text`. Needs a real `<label>`
  (visually hidden is fine).

Icon-only buttons get `aria-label`s, as in the mockups.

## State → visuals

| State | Status label | Reactor | Stage tracker |
|---|---|---|---|
| idle | `◇ STANDBY` in `--text-dim` | still, dimmed (no spin, no pulse) | all pending |
| listening | `▲ LISTENING` | full motion, equalizer on | — |
| transcribing | `◆ TRANSCRIBING` | full motion | STT active |
| thinking | `◆ THINKING` | full motion | STT done, VAULT/BRAIN active |
| speaking | `◆ SPEAKING` | full motion, core pulse faster | SPEAK active |
| error | `✕ ERROR · <stage>` in `--warn` | still, rings in `--warn` | failed node in `--warn` |

The idle and error rows aren't drawn in the mockups; follow the table.

The equalizer is decorative for now (CSS animation). Real mic levels would
need a `dex://level` event from the recorder later; don't build that yet.

## Animation

All keyframes are in the mockups' `<style>` blocks: `spin` (tick ring 16–18s),
`spinr` (arc 6–7s, reverse), `spin2` (dashed ring 3s), `scan` (sweep band
5–6s), `pulse` (1.6s), `eq` (0.9s, staggered delays), `blink` (cursor 1s,
`steps(1)`).

Rules:
- Wrap every animation in `@media (prefers-reduced-motion: no-preference)`.
- Pause animations when the panel is hidden or the state is `idle`: put a
  class on the root that sets `animation-play-state: paused` on everything.
  A WebView running constant animations uses CPU even when nobody is looking.
- Animate only `transform` and `opacity`.

## Out of scope for v1

Settings panel, real mic levels, light theme, the context panel before RAG
exists.

## Done when

- The hotkey works with the panel closed, and the tray icon changes while
  listening.
- Opening the panel shows the current state and the latest reply.
- Typed input goes through `process_text` and shows up in the log as TYPED.
- New conversation clears both the UI log and `ConversationState`.
- The expand toggle resizes the window and keeps the log contents.
- With macOS Reduce Motion enabled, nothing animates.
