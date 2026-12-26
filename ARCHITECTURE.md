# CRONCH Architecture

## Crate Boundaries

- `crates/cronch-core` (active library crate): Pure Rust, zero external dependencies. Owns all simulation state across `types`, `relics`, `recipes`, `grid`, `machines`, `ecology`, `combat`, and `world` (deterministic world generation, factory automation, living colony behavior, player mechanics, and siege combat).
- `crates/cronch-app` (active binary crate): Thin Bevy presentation, input, rendering, game-feel, procedural audio, and UI shell (`sprites`, `input`, `render`, `juice`, `audio`, `hud`, `main`) depending strictly one-way on `cronch-core`. Holds simulation state in a Bevy resource, steps at fixed 60 Hz gated by hitstop, routes focus-gated hotkeys and UI actions through `HudAction`, drives pooled pixel particles and trauma camera shake via `JuiceState`, synthesizes procedural 16-bit PCM WAV SFX and species syllable voices at startup with graceful headless degradation, and renders immutable simulation snapshots and emitted events.

Dependency direction is strictly `cronch-app -> cronch-core`. `cronch-core` never depends on rendering, audio, windowing, or OS crates.

## Simulation Architecture & Invariants

- **Deterministic 60 Hz fixed-step core**: All positions and velocities use fixed-point integer sub-tile coordinates with zero floating-point math, zero `HashMap`/`HashSet` iteration, and a seeded PRNG. Identical seed and input streams produce identical state transitions and events.
- **3-Room `RoomId` layout**: World state is partitioned into three distinct spatial rooms addressed by `RoomId`, keeping room-local geometry, entities, and transitions explicit and bounded.
- **Living subterranean ecology**: Four subterranean species (`GlowSlime`, `ArmoredBeetle`, `RivalGoblin`, and ambient `CaveGrub`) span ten castes across three leader-led colonies plus ambient fauna, interacting with harvesting, factory machines, and siege combat.
- **3-Dreadnought gauntlet and Endless mode**: Rival encounters advance sequentially through three escalating dreadnoughts while factory state persists, followed by Endless scaling after the gauntlet clears.
- **Domain invariants**: Validated coordinates (`TileCoord`), bounded carry stack (`HeadStack`), bitset collections (`RelicSet`, `AffixSet`), `TickRng`, `NonZeroU16` wave/max-HP/transition values, and exhaustive phase/work enums constrain illegal states, while active positions, identifiers, and current HP (`SubCoord`, `EntityId`, `hp`) use plain integer fields.

## Art Pipeline & Cross-Platform Targets

- **Hi-Fi Muted Pixel Art PNG sprites**: 77 canonical sprites live under `assets/sprites/*.png`, embedded via `include_bytes!` and decoded through Bevy's built-in PNG loader using `ImageSampler::nearest()`, with zero `resvg` or vector-rasterizer dependencies.
- **Linux and macOS portability**: Both platforms are first-class targets. The repository contains no `.cargo/config.toml` linker or CPU overrides, no Linux-only dependencies, and no hardcoded OS paths.

## Codebase Hygiene Gates

- **Zero code comments**: All Rust source files under `crates/` must contain zero comments (`//`, `///`, `//!`, `/* ... */`), enforced deterministically by `.design-checks.sh`.
- **Workspace lint baseline**: `unsafe_code = "forbid"`, `unused = "deny"`, Clippy `all = "deny"`, `pedantic = "warn"`, and `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro` denied in production code (test-only allowances configured in `clippy.toml`).
- **Asset integrity**: `.design-checks.sh` validates every `assets/sprites/*.png` file for a valid PNG signature, `IHDR` header, and non-zero dimensions alongside `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
