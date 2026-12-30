> Historical per-project notes from the merge phase. The repository now ships ONE merged program: `loic-hoic.exe` (see the root [README](../README.md)).

# LOIC Unified â€” Provenance

All 16 LOIC repositories were cloned, compared against the upstream tree
(`NewEraCracker/LOIC`), and every unique change was merged into `legacy/` or
re-implemented in the Rust port (`rust/`).

## Source repos (16)

| # | Repo | Role / unique content | Where it lives in this tree |
|---|---|---|---|
| 1 | `NewEraCracker/LOIC` | Original upstream C# WinForms LOIC (v2.9.99.99) | `legacy/` base tree |
| 2 | `ragingkarson-dev/LOIC` | Experimental `src/HTTPFlooder.cs` rewrite (incomplete, does not compile: `Recieve` typo, duplicate locals) | Preserved verbatim for reference at `legacy/forks/ragingkarson-dev/HTTPFlooder.cs`; **not** compiled into the release binary |
| 3 | `Futuristic-fandic-levels/LOIC` | Identical to upstream | â€” (deduplicated) |
| 4 | `marquezalexander1016-arch/LOIC` | Upstream + unrelated Android split-APK junk (`apex_info.pb`, `care_map.pb`, `META-INF/â€¦`) | Omitted (binary junk, not source) |
| 5 | `shahzaneer/LOIC` | Python edition: `loic/` package (TCP/UDP/HTTP/slowLOIC/ReCoil/ICMP flooders, CLI, IRC client, metrics, config), Docker files, docs | Full tree at `legacy/ports/shahzaneer-python/`; its extra engine features (TLS, IPv6, rate-limit, ramp-up, jitter, headers, payload-size, output) are implemented in `rust/src/engine.rs` and the CLI |
| 6 | `wxcvbnm12345a-bot/LOIC` | Identical to upstream | â€” |
| 7 | `Trev0rK17/LOIC` | Mono/Linux build scripts using .NET 4.5 (`loic-net4.5.sh`, `loic.sh` tweak) | `legacy/forks/skyn9ne-trev0rk17/loic-net4.5-Trev0rK17.sh`, `loic-Trev0rK17.sh` |
| 8 | `Beoky/LOIC` | Extra Python ports `pLOIC.py`, `pyLOIC.py` | `legacy/ports/beoky-python/` |
| 9 | `Likhithsai2580/LOIC` | Upstream + GitHub Action `.github/workflows/snorkell-auto-documentation.yml` | `legacy/forks/likhithsai2580/snorkell-auto-documentation.yml` |
| 10 | `buzzlightyear726/LOIC` | Identical to upstream | â€” |
| 11 | `chrisalvagel/LOIC` | Modifies `src/frmMain.cs`: thread cap raised from 100 to 1000 (1337 with Konami code) | Merged into `legacy/src/frmMain.cs` (lines 105, 702, 741); same cap implemented in `rust/src/gui.rs` |
| 12 | `SkyN9ne/LOIC` | Mono/Linux .NET 4.5 build script | `legacy/forks/skyn9ne-trev0rk17/loic-net4.5.sh` |
| 13 | `jamestiotio/LOIC` | Identical to upstream | â€” |
| 14 | `aaabbbcccdddeeef/LOIC` | Identical to upstream | â€” |
| 15 | `TW1920/LOIC` | Identical to upstream | â€” |
| 16 | `AdminHcat/LOIC-X` | Chinese localization (zh-CN) of UI strings, resources, README (`README_EN.md`) | Changed files overlaid at `legacy/localization/loic-x-zh-CN/` |

## How the unified legacy tree was assembled

1. `NewEraCracker/LOIC` tree copied as the base of `legacy/`.
2. `chrisalvagel/LOIC` thread-cap edits applied to `legacy/src/frmMain.cs`.
3. Unique files from the remaining forks added under `legacy/ports/`, `legacy/localization/`, and `legacy/forks/`.
4. `legacy/src/LOIC.csproj` built in `Release|AnyCPU` with Visual Studio MSBuild to produce
   `legacy/src/bin/Release/LOIC.exe` (190,976 bytes) alongside `IRC.dll`, `log4net.dll`, `LOIC.exe.config`.

## How the Rust port maps to the original

| Original (C#) | Rust port |
|---|---|
| `frmMain.cs` / `frmMain.Designer.cs` | `rust/src/gui.rs` (same control IDs 101â€“148, fonts, colors, positions, title, Konami, F10 EZGrab) |
| `frmEULA.cs`, `frmEZGrab.cs`, `frmWtf.cs` | `rust/src/gui.rs` dialogs (EULA class `LOIC_EULA_CLASS`, EZGrab 435x279, warning box) |
| `HTTPFlooder.cs`, `XXPFlooder.cs`, `Protocol.cs`, `ReqState.cs` | `rust/src/engine.rs` (TCP, UDP, HTTP, slowLOIC, ReCoil, ICMP, WinHTTP TLS) |
| `IRC/*` (SmartIrc4net) | `rust/src/irc.rs` (Hive Mind client) + `rust/src/overlord.rs` |
| `Program.cs` CLI switches (`/hidden`, `/hivemind`, â€¦) | `rust/src/main.rs` CLI parser + headless mode |
| `Functions.cs`, `Settings.cs`, `Konami.cs` | `rust/src/functions.rs`, `rust/src/gui.rs` |

Rust toolchain: `rustc 1.93.1`, target `x86_64-pc-windows-msvc`, no external crates.

