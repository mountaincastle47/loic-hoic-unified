> Historical per-project notes from the merge phase. The repository now ships ONE merged program: `loic-hoic.exe` (see the root [README](../README.md)).

# HOIC Unified â€” Provenance

All five HOIC sources were cloned / unpacked, compared, and folded into
`legacy/`; the real HOIC 2.1 release was reverse-inspected to drive the Rust port.

## Source repos / archives (5)

| # | Source | What it actually contains | Where it lives in this tree |
|---|---|---|---|
| 1 | `DynamicDesignz/HOIC` (original) | Phoenix (Elixir) + React/MUI placeholder web app (`Hello Hoic!`, home page stub, theme colors) â€” **not** the real HOIC client | `legacy/phoenix-web/` base tree |
| 2 | `bstetzer33/HOIC` (fork) | Same Phoenix/React tree with a changed `package-lock.json` | `legacy/phoenix-web/package-lock.json` overlaid; rest identical (deduplicated) |
| 3 | `meyoui/HOIC` (fork) | Same tree minus `mix.lock`, with changed `mix.exs`, `config/config.exs`, `config/dev.exs`, `lib/hoic/repo.ex` | Those four changed files overlaid into `legacy/phoenix-web/` |
| 4 | `Hersi10/HOIC2` (unknown) | MIT-licensed (Copyright 2021 Yahye Abdirahman) repo holding a copy of the real `hoic2.1.exe`, `DutchFreedom.hoic`, `DUTCH FREEDOM.txt`, `buttons2/`, `hoic.rdp.rbp`, LICENSE, empty README `# HOIC2` | `DutchFreedom.hoic`, `DUTCH FREEDOM.txt`, `LICENSE` copied into `legacy/hoic2.1/` (the duplicate `hoic2.1.exe`/assets are byte-identical to SourceForge) |
| 5 | SourceForge HOIC 2.1 archive | The real Windows HOIC 2.1 release (`hoic2.1.exe` + boosters + skin + docs + Real Studio project) | `legacy/hoic2.1/` |

## Real HOIC 2.1 findings used for the Rust port

- `hoic2.1.exe`: 8,902,228 bytes, Realbasic/Xojo app (window class `RBWindow`), `FileVersion 1.0.0.0`, `OriginalFilename hoic.exe`, main window title `H.O.I.C. | v2.1.003 | Truth is on the side of the oppressed.`, runs natively on Windows 11.
- Binary strings reveal the control set: `lblTargets`, `edtThreads`, `edtBytes`, `txtStatus`, `txtStatus1..12`, `tmrStatus`, `popup`, `attackThread`, `Window1.Http`, `Thread1/2/3`, `thread0`, and messages `Booster (leave blank unless u know what ur doing)` and `You must enter a valid url beginning with HTTP:// or HTTPS://!`.
- Live UI inspection (screenshots + clicks): 919x412 outer window; target table headers `Target | Power | Booster | Status`; `HIGH ORBIT ION CANNON` / `STANDING BY` status block that becomes `ENGAGING TARGETS` while attacking; `FIRE TEH LAZER!` button; `THREADS` spinner; `OUTPUT` bytes box; `TARGETS` `+`/`âˆ’` round buttons; `249 CANNONS DETECTED` footer; `Add Target` popup titled `H.O.I.C. - [Target]` with URL edit, Low/Medium/High power slider, booster dropdown and `Add` button.
- Captured pixel colors: background `#29292C`, table `#000000` with `#828790`/white border, button red gradient `#E80C0C`â†’`#760404`, power `LOW` `#FFFA00`, `HIGH` `#FF0000`, status `READY` `#00CC00`, `ENGAGING` `#FF0000`, plus/minus rings red on dark `#28282A`.
- `buttons2/` assets: `bg.png` (1100x470, globe/hacker artwork + green `HIGH ORBIT ION CANNON` logo), `add.png`/`remove.png` (28x30), `button.png` (121x66), `lazer.png` (200x58), `scripts.png` (150x58), `targets.png` (68x14), `turbo.png` (99x40), plus `buttons/` alternates. The Rust port embeds a 295x337 crop of `bg.png` at (40,55) as its left panel artwork (`rust/assets/hoic_logo.raw`).
- `.hoic` boosters are parsed/interpreter-style scripts using globals `Headers`, `booster`, `lbIndex`, `PostBuffer`, `powerFactor` (0=low, 1=medium, 2=high), `totalbytessent`, `URL`, `UsePost`; functions `Headers.Append(...)`, `RndNumber(a,b)`, `.UBound`, array `.Append`; `//` comments. `visa_stress.hoic` contains malformed `Headers.Append(` lines without closing parens that real HOIC tolerates; the Rust parser tolerates them too.
- Docs in the archive: `INSTRUCTIONS.txt`, `HOIC DOCUMENTATION FOR HACKERS.txt`, `DUTCH FREEDOM.txt`.

## How the unified legacy tree was assembled

1. `DynamicDesignz/HOIC` tree copied as `legacy/phoenix-web/`.
2. `meyoui/HOIC` changed files (`mix.exs`, `config/config.exs`, `config/dev.exs`, `lib/hoic/repo.ex`) and `bstetzer33/HOIC` `package-lock.json` overlaid on top (all three web repos were 49-file Phoenix/React stubs with no real HOIC logic).
3. SourceForge HOIC 2.1 archive copied to `legacy/hoic2.1/`.
4. `Hersi10/HOIC2` unique files (`DutchFreedom.hoic`, `DUTCH FREEDOM.txt`, `LICENSE`) added to `legacy/hoic2.1/`.

## How the Rust port maps to real HOIC 2.1

| Real HOIC 2.1 | Rust port (`rust/src/`) |
|---|---|
| Realbasic main window drawn on canvas with skin PNGs | `gui.rs` Win32 custom-drawn window matching captured layout, colors, fonts, glyphs, logo artwork |
| `Add Target` popup (`Window1`) | `gui.rs` `HOIC_TARGET_DLG` dialog (edit, trackbar, boosterdropdown combo, Add button, URL validation) |
| Booster script interpreter | `booster.rs` tokenizer/parser/evaluator for the `.hoic` subset |
| HTTP worker threads (`attackThread`, `Thread1/2/3`) | `engine.rs` `AttackController` + worker threads, raw HTTP/1.1 and WinHTTP for HTTPS |
| `tmrStatus` updates (`edtBytes`, status texts) | 100 ms `WM_TIMER` repaint loop updating output counter and animated status glyph |
| `/hidden`-style archive launch options | `main.rs` headless CLI (`--headless`, `--list-boosters`, `--help`) |

Rust toolchain: `rustc 1.93.1`, target `x86_64-pc-windows-msvc`, no external crates.

