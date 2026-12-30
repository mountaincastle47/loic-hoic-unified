# LOIC + HOIC Unified — Provenance

This repository ships **one program** (`loic-hoic.exe`, crate `loic-hoic`,
`src/`) that merges two previously separate unified projects and all of their
upstream sources into a single-window interface. Detailed per-source tables
live in [`docs/provenance-loic.md`](docs/provenance-loic.md) and
[`docs/provenance-hoic.md`](docs/provenance-hoic.md); this file is the index.

## Repository merge

| What | Where it lives now |
|---|---|
| Unified Rust program (single merged LOIC + HOIC window and engines) | `src/` (`main.rs`, `gui.rs`, `boosterfiles.rs`, `win32.rs`, `common.rs`, `loic/`, `hoic/`, `assets/`, `boosters/`) |
| Bundled `.hoic` boosters | `boosters/` (plus embedded `GenericBoost.hoic` fallback) |
| Unified LOIC legacy tree (16 repos merged) incl. MSBuild Release `LOIC.exe` | `legacy/loic/` |
| Unified HOIC legacy tree (5 sources merged) incl. real `hoic2.1.exe` archive | `legacy/hoic/` |
| Screenshots, historical per-project notes, per-project provenance | `docs/` |

## LOIC — 16 sources (NewEraCracker/LOIC + 15 forks)

| Repo | Unique content | Where it went |
|---|---|---|
| `NewEraCracker/LOIC` | Original C# WinForms LOIC | `legacy/loic/` base; behavior replicated in `src/loic/` |
| `chrisalvagel/LOIC` | Thread cap raised to 1000 (1337 with Konami) in `src/frmMain.cs` | Merged into `legacy/loic/src/frmMain.cs` and `src/gui.rs` |
| `shahzaneer/LOIC` | Python edition (`loic/` package, Docker, docs, extra engine features) | `legacy/loic/ports/shahzaneer-python/`; engine features ported to `src/loic/engine.rs` + CLI |
| `Beoky/LOIC` | `pLOIC.py`, `pyLOIC.py` Python ports | `legacy/loic/ports/beoky-python/` |
| `AdminHcat/LOIC-X` | zh-CN localization (designer/resources/README) | `legacy/loic/localization/loic-x-zh-CN/` |
| `ragingkarson-dev/LOIC` | Incomplete `HTTPFlooder.cs` rewrite (does not compile) | Preserved at `legacy/loic/forks/ragingkarson-dev/`, not built |
| `SkyN9ne/LOIC`, `Trev0rK17/LOIC` | Mono `.NET 4.5` build scripts | `legacy/loic/forks/skyn9ne-trev0rk17/` |
| `Likhithsai2580/LOIC` | `.github/workflows/snorkell-auto-documentation.yml` | `legacy/loic/forks/likhithsai2580/` |
| `marquezalexander1016-arch/LOIC` | Unrelated Android split-APK junk | Omitted |
| `Futuristic-fandic-levels/LOIC`, `wxcvbnm12345a-bot/LOIC`, `buzzlightyear726/LOIC`, `jamestiotio/LOIC`, `aaabbbcccdddeeef/LOIC`, `TW1920/LOIC` | Identical to upstream | Deduplicated |

`legacy/loic/src/bin/Release/LOIC.exe` is the MSBuild Release build of the
merged legacy tree.

## HOIC — 5 sources

| Source | What it is | Where it went |
|---|---|---|
| `DynamicDesignz/HOIC` (original) | Phoenix/Elixir + React/MUI placeholder web app (`Hello Hoic!`) | `legacy/hoic/phoenix-web/` base |
| `bstetzer33/HOIC` (fork) | Placeholder + changed `package-lock.json` | `legacy/hoic/phoenix-web/package-lock.json` |
| `meyoui/HOIC` (fork) | Placeholder + changed `mix.exs`, `config/config.exs`, `config/dev.exs`, `lib/hoic/repo.ex` (no `mix.lock`) | Those files overlaid into `legacy/hoic/phoenix-web/` |
| `Hersi10/HOIC2` (unknown) | MIT repo with copy of real `hoic2.1.exe`, `DutchFreedom.hoic`, `DUTCH FREEDOM.txt`, assets | Unique files copied into `legacy/hoic/hoic2.1/` |
| SourceForge HOIC 2.1 archive | Real `hoic2.1.exe`, `.hoic` boosters, `buttons2/` skin assets, docs, `hoic.rdp.rbp` | `legacy/hoic/hoic2.1/`; engine and booster semantics replicated in `src/hoic/` |

## Rust program

`loic-hoic` is a single std-only Rust package at the repository root targeting
`x86_64-pc-windows-msvc`, with hand-written Win32 FFI (`src/win32.rs`) and zero
crates.io dependencies. `src/gui.rs` is the merged single-window interface:
one target list where each row selects `TCP`, `UDP`, `HTTP`, `HTTP + Booster`
(HOIC `.hoic` engine with Low/Medium/High power), `slowLOIC`, `ReCoil` or
`ICMP`, fired together from one attack button with aggregated output and
status counters. No mode menu, no F2 switch, no second top-level window.
`--headless` routes LOIC-style flags to the LOIC engine and HOIC-style flags
(`--url`, `--booster`, `--power`) to the HOIC engine.
