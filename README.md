# LOIC + HOIC Unified — one 64-bit native Windows program

`loic-hoic.exe` is **one merged program** that contains both cannons:

- **LOIC view** — Low Orbit Ion Cannon (v2.9.99.99, NewEraCracker/LOIC + 15 forks merged)
- **HOIC view** — High Orbit Ion Cannon 2.1.003 (DynamicDesignz/HOIC + forks + Hersi10/HOIC2 + real SourceForge HOIC 2.1 archive merged)

Both views and both engines live in the same 64-bit process. A shared **Mode** menu bar (or **F2**) swaps the visible view at runtime — LOIC's original WinForms layout on one side, HOIC 2.1.003's original custom-drawn layout on the other — while the legacy merged C# / Realbasic / Phoenix trees stay preserved under `legacy/`.

Std-only Rust (zero external crates), target `x86_64-pc-windows-msvc`, raw Win32 FFI for GUI and networking.

## Build

```
cargo build --release --target x86_64-pc-windows-msvc
```

Output (single binary):

```
target/x86_64-pc-windows-msvc/release/loic-hoic.exe
```

Requirements: stable Rust with the `x86_64-pc-windows-msvc` target, Windows 10/11 x64. No `[dependencies]`, no crates.io downloads.

Drop the bundled `boosters/` folder next to `loic-hoic.exe` (or in the current directory) so the HOIC view lists all four `.hoic` boosters; `GenericBoost.hoic` is also embedded in the binary as a fallback.

## Repository layout

```
loic-hoic/
├── Cargo.toml              single package `loic-hoic` → loic-hoic.exe
├── src/
│   ├── main.rs             unified entry: GUI shell + headless LOIC/HOIC CLI
│   ├── shell.rs            Mode menu bar, shared menu commands, F2 view switching
│   ├── win32.rs            Win32 FFI (controls, GDI, menus, WinHTTP, Winsock)
│   ├── common.rs           shared RNG / string / int helpers
│   ├── loic/               LOIC engine, WinForms-style GUI, IRC hivemind, Overlord
│   ├── hoic/               HOIC 2.1.003 GUI, HTTP flood engine, .hoic booster interpreter
│   ├── assets/             LOIC banner + icon + EULA, HOIC logo crop, wtf.jpg
│   └── boosters/           embedded fallback GenericBoost.hoic
├── boosters/               all four bundled .hoic boosters
├── legacy/
│   ├── loic/               merged 16-source C# LOIC tree (Release LOIC.exe preserved)
│   └── hoic/               real HOIC 2.1 archive + HOIC2 files + phoenix-web overlay tree
├── docs/                   screenshots + per-project provenance / historical notes
├── PROVENANCE.md           source index
└── README.md
```

## How the unified program works

### GUI mode

```
loic-hoic.exe                  opens the unified window in the LOIC view
loic-hoic.exe --mode hoic      opens the unified window in the HOIC view
loic-hoic.exe --mode loic      same as default
loic-hoic.exe /hidden          LOIC hidden start (minimized)
loic-hoic.exe /hivemind <server> [port=6667] [channel=#loic]
```

- Both top-level windows are created up front in one process (LOIC class `LOIC_RS_WINDOW_CLASS`, HOIC class `HOIC_MAIN_WINDOW`) and carry the same shared **Mode** menu bar:
  - `Mode → LOIC - Low Orbit Ion Cannon (64-bit)`
  - `Mode → HOIC - High Orbit Ion Cannon 2.1.003 (64-bit)`
  - `Mode → Switch Mode` (`F2`)
  - `Mode → Exit` (`Alt+F4`)
- Switching hides the current view and shows the other at the same screen position, updating the check marks. **F2** toggles from either view.
- Closing the visible window stops any active attack in both engines and exits cleanly.
- Both views keep their original client-area layouts pixel-for-pixel; the menu bar sits above the unchanged client area (`AdjustWindowRectEx` with `bMenu = 1`).

### LOIC view (Low Orbit Ion Cannon)

- Original WinForms UI replicated: title `Low Orbit Ion Cannon | When harpoons, air strikes and nukes fail | v. 2.9.99.99`, banner, GitHub link, 5 group boxes, all controls with designer IDs 101–148, original fonts and colors (`#0C1820` bg, `#183040` edits, `#204060` buttons).
- EULA dialog (`LOIC_EULA_CLASS`), Konami code unlock (`*UNLEASHED*` title), F10 EZGrab dialog, warning dialogs, `IMMA CHARGIN' MAH LAZER` / `Stop flooding` toggle, live attack-status counters.
- Methods: TCP, UDP, HTTP (GET/POST, random subsite/message, wait reply, gzip), slowLOIC, ReCoil, ICMP; IRC Hive Mind, Overlord, `/hidden`; 1000-thread cap (1337 with Konami).
- Merged fork features: WinHTTP TLS (`--tls`), IPv6 (`--ipv6`), rate limit, ramp-up, jitter, extra headers, payload padding, JSON/CSV output.
- Legacy C# Release build preserved at `legacy/loic/src/bin/Release/LOIC.exe`.

### HOIC view (High Orbit Ion Cannon 2.1.003)

- Real HOIC 2.1.003 UI replicated: title `H.O.I.C. | v2.1.003 | Truth is on the side of the oppressed.`, globe/keyboard artwork cropped from `buttons2/bg.png`, `IN GEOSYNCHRONOUS ORBIT`, target table (`Target | Power | Booster | Status`), `HIGH ORBIT ION CANNON` / `STANDING BY` ↔ `ENGAGING TARGETS`, animated status glyph, glossy red `FIRE TEH LAZER!` button, `THREADS` stepper, `OUTPUT` bytes/kb counter, `TARGETS` `+`/`−` circles, `249 CANNONS DETECTED`.
- `Add Target` dialog (`H.O.I.C. - [Target]`, class `HOIC_TARGET_DLG`): URL edit, Low/Medium/High power trackbar, booster dropdown populated from discovered `.hoic` files, `Add`, original URL validation message.
- `.hoic` booster interpreter: arrays, `Headers.Append`, `URL`, `UsePost`, `PostBuffer`, `RndNumber`, `.UBound`, string concat, comments / malformed-line tolerance. Bundled boosters: `GenericBoost.hoic`, `visa_stress.hoic`, `DutchFreedom.hoic`, `user-agent-test.hoic`.
- HTTP flood engine: worker threads round-robin across targets, Low=1 / Medium=2 / High=4 sockets, raw HTTP/1.1 + WinHTTP HTTPS, randomized User-Agent default, live byte counter.
- Legacy archive (real `hoic2.1.exe`, boosters, skin PNGs, `hoic.rdp.rbp`, docs) preserved at `legacy/hoic/hoic2.1/`.

### Headless CLI (one exe, both engines)

The same `loic-hoic.exe` runs headless for either engine. Engine selection auto-detects from the flags (`--url` / `--booster` / `--power` → HOIC, otherwise LOIC); force it with `--mode loic|hoic`.

```
# LOIC headless (TCP/UDP/HTTP/slowLOIC/ReCoil/ICMP)
loic-hoic.exe --headless --target 127.0.0.1 --port 8080 --method tcp \
              --threads 4 --time 5 --message hello --rate-limit 20 --jitter 1 \
              --output

# HOIC headless (.hoic booster engine)
loic-hoic.exe --headless --url http://127.0.0.1:8080/ --power high \
              --threads 2 --booster GenericBoost.hoic --time 2 --output result.json

loic-hoic.exe --list-boosters
loic-hoic.exe --help
```

Both summaries are JSON and carry a `"mode"` field (`"loic"` or `"hoic"`).

## Verification summary

| Check | Result |
|---|---|
| `cargo build --release --target x86_64-pc-windows-msvc` | single `loic-hoic.exe` built |
| Unified headless, LOIC flags (auto-detect) | `{"mode":"loic",...,"requested":160,"failed":76,"bytes_sent":800,...}` vs loopback, 4 threads, 2 s, rate-limit 20, jitter 1 |
| Unified headless, HOIC flags (auto-detect) | `{"mode":"hoic","targets":1,"threads":2,"power":"high","bytes_sent":1736793}` in 2 s with `GenericBoost.hoic` |
| Unified GUI shell | starts with LOIC view visible + HOIC hidden; `Mode → HOIC` shows HOIC and hides LOIC at the same screen position; F2 toggles both ways; `WM_CLOSE` on the visible window exits code 0 |
| Unified GUI HOIC attack | launched with `--mode hoic`, `+` → Add Target dialog → URL `http://127.0.0.1:18091/uni`, HIGH, booster 0 → `FIRE TEH LAZER!` → loopback capture server received the requests |
| LOIC engine details (earlier verified on the shared source) | GUI flood live counters `requested=5503 failed=2749`, button toggles back to `IMMA CHARGIN' MAH LAZER`; EULA accept writes `%APPDATA%\LOIC-RS\eula.accepted` |
| HOIC engine details (earlier verified on the shared source) | `GenericBoost.hoic` 1.75 MB in 2.01 s with booster `Referer`/`User-Agent`/`If-Modified-Since`; local POST booster produced `POST /post-target HTTP/1.1` + custom headers + `Content-Length: 17`; GUI two rows `ENGAGING`, `OUTPUT 297.9883 kb` |
| Legacy C# build | `legacy/loic/src/bin/Release/LOIC.exe` (MSBuild Release, 190,976 bytes + `IRC.dll`, `log4net.dll`, `LOIC.exe.config`) |

Screenshots live in `docs/`: `unified-loic-view.png`, `unified-hoic-view.png` (the unified shell), plus the earlier per-view comparisons against the real HOIC 2.1 executable.

## Provenance

See [`PROVENANCE.md`](PROVENANCE.md); detailed tables live in [`docs/provenance-loic.md`](docs/provenance-loic.md) (16 LOIC repos) and [`docs/provenance-hoic.md`](docs/provenance-hoic.md) (5 HOIC sources).
