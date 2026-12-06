# CLAUDE.md — dex-rust (local push-to-talk voice assistant)

## Project overview

A local-first, push-to-talk voice assistant. Tauri (Rust backend + React/TS
frontend), migrated from an earlier Node.js/TypeScript prototype. A friend
will also clone and run this repo, so setup friction matters.

## Current status (as of 5 Dec 2026)

- Wired up: typed input (`process_text`) → router → Claude → spoken reply
  (Kokoro, falling back to macOS `say`). The app launches and the Rust tests
  pass; this path has not been re-confirmed live.
- Broken: voice input. The global hotkey (Cmd+Shift+Space) only starts and
  stops `sox`; nothing then calls `transcribe` or the brain, and no
  `listening`/`transcribing` events are emitted.
- Likely cause of the old WAV-reading issue (read error not reproduced):
  `recorder.rs` kills `sox` with `Child::kill()` (SIGKILL), so the WAV header
  keeps a placeholder length. Stop it gracefully and wait for it to exit.
- UI (`src/docs/ui-spec.md`): compact and expanded panels are built but not
  visually verified. The app starts hidden with no dock icon and hides on
  blur (not yet click-tested). Still missing: tray icon change while
  listening, pausing animations while hidden.
- RAG pipeline (replacing vault search) is designed but not built.
  `needs_vault` takes the plain chat path; `agentic` gets a canned reply.
- The project is paused for stretches — don't assume this section is still
  accurate without checking the code. Update it when status changes.

## Architecture

- **Tauri 2.x**: `main.rs` is a thin wrapper calling `lib.rs`'s `run()`.
  All module declarations, managed state, plugins, and `invoke_handler`
  registration live in `lib.rs`.
- **pipeline.rs** — the `process_text` command: runs brain → speech and
  reports progress to the UI through events.
- **events.rs** — the `dex://` events; the contract is in
  `src/docs/ui-spec.md`.
- **window.rs** — tray icon, panel toggle and resize, hide (also on blur),
  quit.
- **audio_modules/**
  - `tts.rs` — `TtsState`, Kokoro speech through sherpa-onnx, played with
    rodio.
  - `speech/` — prepares text for Kokoro: `normalize` (markdown, numbers),
    `lexicon`, `phonemize`, `unknown` (logs unpronounceable words).
  - `speaker.rs` — macOS `say`, the fallback when Kokoro is unavailable.
  - `recorder.rs` — `RecordingState` (`Mutex<Option<Child>>`), sox
    start/stop toggled by the global hotkey. Records 16kHz mono WAV.
  - `whisper_state.rs` — `WhisperState`, the whisper-rs model loaded once
    at startup and held in managed state (never reloaded per call).
- **transcription/transcriber.rs** — the `transcribe` command.
- **brain/**
  - `mod.rs` — `think`, the orchestrator. Never fails: errors become a
    spoken apology plus an error-log entry.
  - `claude_api.rs` — reqwest call to the Anthropic Messages API. Takes a
    message list and a model name so Haiku and Sonnet are both reachable.
  - `router.rs` — Haiku classification into `chat`, `needs_vault` or
    `agentic`. Replaced an earlier keyword-matching version that had false
    positives and false negatives.
  - `conversation.rs` — `ConversationState` (`Mutex<Vec<Message>>`). Full
    history is sent each turn; the API has no memory otherwise.
  - `error_log.rs` — `ErrorLog`, persisted to `error_log.jsonl` in the app
    data dir.
  - `claude_code_search.rs` — unused leftover of the old vault search.
    Being replaced entirely by RAG. Don't extend it.

## Rust conventions in this codebase

- Tauri commands return `Result<T, String>`; map errors with
  `.map_err(|e| e.to_string())?`.
- Non-critical failures (file cleanup, optional vault context, routing
  classification) degrade gracefully — `let _ = ...`, `unwrap_or_default()`,
  `unwrap_or(false)` — instead of failing the whole request.
- Never hold a `Mutex` lock across an `.await`. Lock, copy or modify, drop,
  then await.
- Helpers called only from Rust don't get `#[tauri::command]`; only
  frontend-facing entry points do.
- Rust snake_case command args become camelCase in frontend `invoke()` calls.
- Group imports from the same module: `use foo::{a, b, c};`.
- Comments explain why, never what. No comments that restate the code (// create the client), narrate changes (// updated to use paths), or mark sections the structure already makes obvious.Keep a comment only for a non-obvious reason, a gotcha, or a deliberate tradeoff. Teaching explanations go in chat, not in the code. Only comment when needed, mostly if something has to be done or need extra attention.

## Key decisions and why

- **whisper-rs over the whisper-cli binary**: compiles whisper.cpp during
  `cargo build`, so no manual clone/make for a new contributor. The model
  file (`ggml-base.en.bin`) is NOT part of the crate — it's a separate
  download (Hugging Face: ggerganov/whisper.cpp), kept in `dex-rust/models/`,
  path set via `WHISPER_MODEL`. whisper-rs expects f32 samples at 16kHz mono,
  read via the `hound` crate.
- **fastembed-rs over an embeddings API**: local, free, no network
  dependency — fits the "clone and build" goal.
- **Custom HNSW implementation over a vector DB (e.g. LanceDB)**: a
  deliberate choice to learn the algorithm. Don't suggest swapping to a
  packaged vector DB unless asked — that defeats the point.
- **Full RAG pipeline**: chunking (overlapping chunks, not whole notes) →
  embeddings → HNSW retrieval → reranking → prompt assembly. RAG replaces
  `claude_code_search` as the vault-context step. Validate HNSW results
  against brute-force search on the same data before tuning parameters.
- **Claude API directly for the conversational brain, not Claude Code**:
  Claude Code's agentic-coding framing is a poor fit for open-ended
  conversation and planning. Headless `claude -p` calls bill at API rates
  anyway, so they offer no cost advantage.
- **RAG over an MCP memory server**: an MCP knowledge-graph approach
  (obsidian-memory-mcp via `.mcp.json`) was explored and dropped. Don't
  resurrect it without checking in.
- **Jev (TypeSafe AI)** was considered as a cheaper replacement for
  yes/no and scoring steps (router, reranking). Not adopted — an optional
  experiment, not a direction.

## Running and testing

Needs `sox` installed. From `dex-rust/`:

    npm install
    npm run tauri dev
    npx tsc --noEmit

From `src-tauri/`:

    cargo test --lib

Tests marked ignored need the real Kokoro model:

    TTS_MODEL_DIR=/path/to/kokoro-multi-lang-v1_0 cargo test --lib -- --ignored

## Environment variables

`.env` lives in `src-tauri/`, is gitignored, and is never committed.
A committed `.env.example` with placeholders is wanted but doesn't exist yet.

    WHISPER_MODEL="/path/to/dex-rust/models/ggml-base.en.bin"
    TTS_MODEL_DIR="/path/to/dex-rust/models/kokoro-multi-lang-v1_0"
    OBSIDIAN_VAULT_PATH="/path/to/your/vault"
    ANTHROPIC_API_KEY="your-api-key-here"

`WHISPER_MODEL` is required: the app panics at startup without it.
`TTS_MODEL_DIR` is optional (speech falls back to `say`); the model is the
sherpa-onnx `kokoro-multi-lang-v1_0` download. `OBSIDIAN_VAULT_PATH` is not
read by the code yet.

`WHISPER_BINARY` is retired — unused since the whisper-rs migration.

## Dev gotchas

- `src-tauri/recordings/` is in `.taurignore` — otherwise `tauri dev`
  rebuilds the app every time a recording is written.
- The app's working directory isn't guaranteed to be the project root;
  build paths from a single helper, not relative strings. Not yet done:
  `recorder.rs` and `transcriber.rs` both hardcode
  `recordings/dex_recording.wav`.
- Never import a filesystem file into the frontend with `import x from
"./file.wav"` to get a path — Vite turns it into a web asset URL, not a
  path Rust can open. Rust owns file paths.
- Long-term, recordings should move to Tauri's `app_data_dir()`.

## Security

This repo has had a real secret leak (an Anthropic API key committed to
git history, caught by GitHub push protection). Before adding any env var,
confirm `.env` is gitignored. Never print, log, echo, or commit secret
values, even partially. If a secret ever lands in a commit, stop and flag
it before any push — `git revert` does not remove it from history.

## Communication style

- Lead with the result: what changed, what works, what's still broken.
  Don't narrate the steps taken or restate the request.
- If something is blocked, failing, or uncertain, say so plainly and first —
  never bury it under explanation.
- Match length to importance: a one-line fix gets a one-line summary; a
  real architectural choice gets the reasoning and the tradeoff.
- Skip filler, repeated context, and caveats that don't change what I
  should do next. One clear recommendation beats a list of equal options.
- When there's a decision for me to make, state it explicitly as a
  question at the end, not mid-paragraph.

## Learning preference

This project is partly a Rust and AI-systems learning exercise. For new
concepts (especially RAG, HNSW, embeddings, reranking, and unfamiliar Rust
patterns), use the `tutor-mode` skill: explain first, check understanding,
then implement in small, reviewable increments.
Routine fixes and boilerplate don't need tutor mode — just do them.
