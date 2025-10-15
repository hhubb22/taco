# AGENTS.md — Working with this Repo (Rust CLI, Subtitles + LLM)

This document guides agents and contributors working in this repository. It defines the code layout, constraints, coding conventions, and how to build, test, and extend the CLI.

## Overview
- Purpose: A minimal, extensible CLI to translate subtitle files (SRT/VTT/ASS) using LLM providers.
- Language: Rust (edition 2024).
- Error handling: `anyhow` for boundary errors and context; `thiserror` for typed provider-layer errors.
- CLI: Built with `clap` 4.

## Project Layout
- `src/cli.rs` — CLI surface (flags, args, subcommands). Keep help text authoritative.
- `src/main.rs` — Entry point, command routing, option resolution, and user-facing output.
- `src/config.rs` — Config types (`Config`), loading/merging logic, env fallbacks, and template rendering/writing.
- `src/providers/` — Error modeling and provider trait; concrete providers live here (e.g., `openai.rs`, `ollama.rs`).
- `src/test_support.rs` — Test helpers: global lock, env wrappers, unique temp directories.

## Build & Test
- Build: `cargo build`
- Run tests: `cargo test`
- Notes:
  - Tests create temporary directories under the system temp dir and may write small files there.
  - Some tests modify `cwd` and environment variables. They acquire a global lock to avoid races.

## CLI Contract
- Root command: `taco`
- Global flags:
  - `-v/--verbose` (counted)
  - `-c/--config <FILE>`
- Subcommands:
  - `translate` — Translate a subtitle file via an LLM
    - Key args: `--provider`, `--model`, `--from`, `--to`, `--batch-size`, `--concurrency`, `--format`, `--dry-run`
    - `--to` is OPTIONAL. If omitted, it is read from config (`[default].to`). If still missing, the command errors with a clear message.
    - Precedence: CLI > config file > env > built-in defaults (documented in help text).
  - `init` — Create a default config (`taco.toml`)
    - `--file <PATH>` (default `taco.toml`)
    - `--provider`, `--model`, `--to`, `--from`, `--force`, `--stdout`
    - `--stdout` prints template only and conflicts with `--force`. When `--stdout` is present, nothing is written.

## Config & Defaults
- Default locations: explicit `--config` path; otherwise, `./taco.toml` if present; otherwise empty config with env fallbacks.
- Env fallbacks (only fill missing values):
  - `OPENAI_API_KEY` → `providers.openai.api_key`
  - `OLLAMA_HOST` → `providers.ollama.host`
- Precedence: CLI > config file > env > built-in defaults (e.g., `provider=openai`, `from=auto`, `batch_size=16`, `concurrency=4`).
- The loader does not search parent directories.

## Error Handling & Logging
- Use `anyhow::Result` at command boundaries. Add `.context("…")` or `.with_context(|| format!(…))` on i/o, parsing, and provider calls.
- Provider/network layer should use typed errors: see `src/providers/mod.rs` (`ProviderError`). Map HTTP/transport/errors into these variants.
- `main()` prints the top-level error and its cause chain for easier diagnosis.
- Logging: if adding logs, prefer `tracing` and map `-v` verbosity to levels (e.g., `-v`→info, `-vv`→debug, `-vvv`→trace). Keep user-facing messages clean.

## Coding Conventions
- Keep changes minimal and focused; do not refactor broadly unless asked.
- Follow existing naming and module structure. Prefer small, composable functions.
- Avoid panics in library-like code paths. Return errors with context.
- Update help text when changing CLI semantics. Keep `long_about` and arg help authoritative.
- Do not add license/copyright headers unless explicitly requested.

## Testing Guidelines
- Prefer unit tests close to the code for pure logic; use `tests/` for black-box E2E (optional future move).
- When tests mutate env or `cwd`, always:
  - Acquire `test_support::test_lock()` first.
  - Use `test_support::set_env/remove_env` wrappers (Rust 2024 marks env mutation as `unsafe`).
  - Use `test_support::unique_temp_dir(prefix)` for isolated directories.
  - Canonicalize paths before equality checks (macOS `/var` vs `/private/var`).
- For CLI parsing tests, use `Cli::try_parse_from([...])` and call the resolution layer to assert the final behavior.

## Providers
- Add new providers under `src/providers/` and implement the `Provider` trait.
- Map remote/API errors to `ProviderError`. Examples:
  - 408/timeout → `ProviderError::Timeout`
  - 401 → `Unauthorized`; 403 → `Forbidden`; 404 → `NotFound`
  - 429 → `RateLimited { retry_after_secs }`
  - 5xx → `ServerError { status: Some(code) }`
  - Connectivity → `Transport("…")`
  - Invalid request payload → `InvalidRequest { reason }`
- Keep dependency features minimal (e.g., `reqwest` with `rustls-tls`, no default features) if/when added.

## Extending the CLI
- If adding new flags or subcommands:
  - Document precedence and defaults clearly in help text.
  - Add unit tests for option resolution and E2E tests for CLI parsing.
  - Respect existing constraints (e.g., `--stdout` conflicts with `--force`). Use clap constraints where relevant.

## Common Commands
- Build: `cargo build`
- Tests: `cargo test`
- Example usage:
  - `taco init --file taco.toml --provider openai --model gpt-4o-mini --to zh`
  - `taco init --stdout --provider ollama --to ja`
  - `taco translate input.srt --to zh`
  - `taco translate input.vtt --provider ollama --model qwen2.5:7b --concurrency 4`

## PR/Change Checklist (for agents)
- [ ] Update CLI help text if behavior changes
- [ ] Add/adjust tests (unit + E2E) for new paths
- [ ] Keep dependencies lean; justify new ones
- [ ] Run `cargo test` locally
- [ ] Avoid unrelated refactors; call them out separately if needed

