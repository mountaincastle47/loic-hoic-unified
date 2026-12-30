# LOIC + HOIC Unified — Provenance

This repository is the combined home of two unified projects. Full per-source
tables live in [`loic/PROVENANCE.md`](loic/PROVENANCE.md) and
[`hoic/PROVENANCE.md`](hoic/PROVENANCE.md); this file is the index.

## LOIC — 16 sources (NewEraCracker/LOIC + 15 forks)

| Repo | Unique content | Where it went |
|---|---|---|
| `NewEraCracker/LOIC` | Original C# WinForms LOIC | `loic/legacy/` base; behavior replicated in `loic/rust/` |
| `chrisalvagel/LOIC` | 100-thread cap raised to 1000 (1337 with Konami) in `src/frmMain.cs` | Merged into `loic/legacy/src/frmMain.cs` and `loic/rust/src/gui.rs` |
| `shahzaneer/LOIC` | Python edition (`loic/` package, Docker, docs, extra engine features) | `loic/legacy/ports/shahzaneer-python/`; engine features ported to `loic/rust/src/engine.rs` + CLI |
| `Beoky/LOIC` | `pLOIC.py`, `pyLOIC.py` Python ports | `loic/legacy/ports/beoky-python/` |
| `AdminHcat/LOIC-X` | zh-CN localization (designer/resources/README) | `loic/legacy/localization/loic-x-zh-CN/` |
| `ragingkarson-dev/LOIC` | Incomplete `HTTPFlooder.cs` rewrite (does not compile) | Preserved at `loic/legacy/forks/ragingkarson-dev/`, not built |
| `SkyN9ne/LOIC`, `Trev0rK17/LOIC` | Mono `.NET 4.5` build scripts | `loic/legacy/forks/skyn9ne-trev0rk17/` |
| `Likhithsai2580/LOIC` | `.github/workflows/snorkell-auto-documentation.yml` | `loic/legacy/forks/likhithsai2580/` |
| `marquezalexander1016-arch/LOIC` | Unrelated Android split-APK junk | Omitted |
| `Futuristic-fandic-levels/LOIC`, `wxcvbnm12345a-bot/LOIC`, `buzzlightyear726/LOIC`, `jamestiotio/LOIC`, `aaabbbcccdddeeef/LOIC`, `TW1920/LOIC` | Identical to upstream | Deduplicated |

`loic/legacy/src/bin/Release/LOIC.exe` is the MSBuild Release build of the merged legacy tree.

## HOIC — 5 sources

| Source | What it is | Where it went |
|---|---|---|
| `DynamicDesignz/HOIC` (original) | Phoenix/Elixir + React/MUI placeholder web app (`Hello Hoic!`) | `hoic/legacy/phoenix-web/` base |
| `bstetzer33/HOIC` (fork) | Placeholder + changed `package-lock.json` | `hoic/legacy/phoenix-web/package-lock.json` |
| `meyoui/HOIC` (fork) | Placeholder + changed `mix.exs`, `config/config.exs`, `config/dev.exs`, `lib/hoic/repo.ex` (no `mix.lock`) | Those files overlaid into `hoic/legacy/phoenix-web/` |
| `Hersi10/HOIC2` (unknown) | MIT repo with copy of real `hoic2.1.exe`, `DutchFreedom.hoic`, `DUTCH FREEDOM.txt`, assets | Unique files copied into `hoic/legacy/hoic2.1/` |
| SourceForge HOIC 2.1 archive | Real `hoic2.1.exe`, `.hoic` boosters, `buttons2/` skin assets, docs, `hoic.rdp.rbp` | `hoic/legacy/hoic2.1/`; UI and booster semantics replicated in `hoic/rust/` |

## Rust ports

Both `loic-rs` and `hoic-rs` are std-only Rust crates in one Cargo workspace
(`loic/rust`, `hoic/rust`), targeting `x86_64-pc-windows-msvc`, with hand-written
Win32 FFI (`win32.rs`) and zero crates.io dependencies.
