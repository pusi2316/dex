# CLAUDE.md — dex-rust (local push-to-talk voice assistant)

## Project overview

A local-first, push-to-talk voice assistant. Tauri (Rust backend + React/TS
frontend), migrated from an earlier Node.js/TypeScript prototype. A friend
will also clone and run this repo, so setup friction matters.

## Current status (as of Nov 2026)

- Working: push-to-talk via global hotkey (Cmd+Shift+Space) → Claude
  responds → spoken reply. This is the one confirmed end-to-end path.
- In progress / not working: the whisper-rs migration hit an unresolved
  WAV-reading issue. A `process_text` command (bypasses recording and
  transcription, sends typed text straight into the brain) exists as a
  workaround so AI-logic work isn't blocked on that fix.
- `chat_processor::process_chat(text)` is currently a stub (echoes input)
  for testing the text-to-speech path before real brain logic is wired in.
- RAG pipeline (replacing vault search) is designed but not built.
- The project is paused for stretches — don't assume this section is still
  accurate without checking the code. Update it when status changes.

## Architecture

- **Tauri 2.x**: `main.rs` is a thin wrapper calling `lib.rs`'s `run()`.
  All module declarations, managed state, plugins, and `invoke_handler`
  registration live in `lib.rs`.
- **audio_modules/**
  - `speaker.rs` — speak via macOS `say`, optional voice parameter.
  - `recorder.rs` — `RecordingState` (`Mutex<Option<Child>>`), sox
    start/stop toggled by the global hotkey. Records 16kHz mono WAV.
  - `whisper_state.rs` — `WhisperState`, the whisper-rs model loaded once
    at startup and held in managed state (never reloaded per call).
  - `paths.rs` — single source of truth for the recording file path.
    Recorder and transcriber must both use it; never hardcode the path.
- **brain/**
  - `claude_api.rs` — reqwest call to the Anthropic Messages API. Takes a
    message list and a model name so Haiku and Sonnet are both reachable.
  - `router.rs` — Haiku-based yes/no classification (e.g. "does this need
    vault search"). Replaced an earlier keyword-matching version that had
    false positives and false negatives.
  - `conversation.rs` — `ConversationState` (`Mutex<Vec<Message>>`). Full
    history is sent each turn; the API has no memory otherwise.
  - `mod.rs` — `ask_brain`, the orchestrator command the frontend calls.
  - `claude_code_search.rs` — shells out to `claude -p` for vault search.
    Being replaced entirely by RAG. Don't extend it.
- **chat_processor** — `process_chat(text)` stub used by `process_text`.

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

## Environment variables

`.env` lives in `src-tauri/`, is gitignored, and is never committed.
`.env.example` holds placeholders and is committed.

    WHISPER_MODEL="/path/to/dex-rust/models/ggml-base.en.bin"
    OBSIDIAN_VAULT_PATH="/path/to/your/vault"
    ANTHROPIC_API_KEY="your-api-key-here"

`WHISPER_BINARY` is retired — unused since the whisper-rs migration.

## Dev gotchas

- `src-tauri/recordings/` is in `.taurignore` — otherwise `tauri dev`
  rebuilds the app every time a recording is written.
- The app's working directory isn't guaranteed to be the project root;
  build paths from a single helper, not relative strings.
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
patterns), follow `.claude/skills/tutor-mode/SKILL.md`: explain first,
check understanding, then implement in small, reviewable increments.
Routine fixes and boilerplate don't need tutor mode — just do them.
