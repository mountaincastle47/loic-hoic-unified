# LOIC + HOIC Unified — one merged 64-bit native Windows program

`loic-hoic.exe` is **one merged program** that contains both cannons in **one
single-window interface**:

- **LOIC** — Low Orbit Ion Cannon (v2.9.99.99, NewEraCracker/LOIC + 15 forks merged)
- **HOIC** — High Orbit Ion Cannon 2.1.003 (DynamicDesignz/HOIC + forks + Hersi10/HOIC2 + real SourceForge HOIC 2.1 archive merged)

No mode switcher, no second window, no menu bar. A single target table drives
both engines: every row picks its own method (`TCP`, `UDP`, `HTTP`,
`HTTP + Booster`, `slowLOIC`, `ReCoil`, `ICMP`) and power/booster when using
the HOIC `.hoic` booster engine. One attack button fires every row at once and
the status panel aggregates all workers. The legacy merged C# / Realbasic /
Phoenix trees stay preserved under `legacy/`.

Std-only Rust (zero external crates), target `x86_64-pc-windows-msvc`, raw
Win32 FFI for GUI and networking.

## Build

```
cargo build --release --target x86_64-pc-windows-msvc
```

Output (single binary):

```
target/x86_64-pc-windows-msvc/release/loic-hoic.exe
```

Requirements: stable Rust with the `x86_64-pc-windows-msvc` target, Windows
10/11 x64. No `[dependencies]`, no crates.io downloads.

Drop the bundled `boosters/` folder next to `loic-hoic.exe` (or in the current
directory) so the Booster dropdown lists all four `.hoic` boosters;
`GenericBoost.hoic` is also embedded in the binary as a fallback.

## Repository layout

```
loic-hoic/
├── Cargo.toml              single package `loic-hoic` v2.1.2 -> loic-hoic.exe
├── src/
│   ├── main.rs             entry: merged GUI + headless LOIC/HOIC CLI
│   ├── gui.rs              merged single-window interface (LOIC + HOIC in one)
│   ├── boosterfiles.rs     shared .hoic booster discovery / loading
│   ├── win32.rs            Win32 FFI (controls, GDI, WinHTTP, Winsock)
│   ├── common.rs           shared RNG / string / int helpers
│   ├── loic/               LOIC flood engine, IRC hivemind, Overlord
│   ├── hoic/               HOIC 2.1.003 HTTP flood engine + .hoic interpreter
│   ├── assets/             LOIC banner + icon + EULA, wtf.jpg
│   └── boosters/           embedded fallback GenericBoost.hoic
├── boosters/               all four bundled .hoic boosters
├── legacy/
│   ├── loic/               merged 16-source C# LOIC tree (Release LOIC.exe preserved)
│   └── hoic/               real HOIC 2.1 archive + HOIC2 files + phoenix-web overlay tree
├── docs/                   screenshots + per-project provenance / historical notes
├── PROVENANCE.md           source index
└── README.md
```

## Merged single-window GUI

```
loic-hoic.exe                  opens the merged window
loic-hoic.exe /hidden          start minimized
loic-hoic.exe /hivemind <server> [port=6667] [channel=#loic]
```

One window, client area 1068x658, dark LOIC theme, Segoe UI / Consolas
ClearType fonts. Checkboxes and radio buttons are custom-drawn owner-draw
controls so their captions use the same ClearType text rendering and theme
colors as the rest of the UI (with visible checked/disabled states).

- **Top strip** — `Manual Mode` / `IRC (HiveMind)` / `DAMN OverLord` radios,
  IRC server/port/channel fields, OverLord URL + interval + `Up?`, connection
  status labels.
- **1. Targets** — `URL`, `IP`, `Port`, `Method` combo (`TCP`, `UDP`, `HTTP`,
  `HTTP + Booster`, `slowLOIC`, `ReCoil`, `ICMP`), `Power` combo
  (`Low`/`Medium`/`High`), `Booster` combo (discovered `.hoic` files, defaults
  to `GenericBoost.hoic`), `Add target` / `Remove` / `Clear`, and the target
  list showing `URL/target | method | power | booster | READY/ENGAGING`.
  Power and Booster stay enabled for every method (values apply to
  `HTTP + Booster` rows); Method, Power and Booster dropdowns open on a click
  on either the arrow or the field. If no rows are added, the attack button
  falls back to the fields as a single target.
- **2. Attack options** — Timeout, HTTP Subsite, `Append random chars to the
  URL`, TCP/UDP message, Threads, Sockets/Thread, `Wait for reply`,
  `Append random chars to the message`, `use GET`, `use gZip`, `TLS (HTTPS)`,
  `IPv6`, speed trackbar, `Rate limit` (req/s), `Jitter (ms)`.
- **3. Ready?** — `IMMA CHARGIN MAH LAZER` / `Stop flooding`.
- **Output** — live aggregated `TOTAL OUTPUT` (bytes/kb/mb/gb) across LOIC
  workers and HOIC booster bytes, plus `STANDING BY` / `ENGAGING TARGETS`.
- **Attack status** — aggregated `Idle`, `Connecting`, `Requesting`,
  `Downloading`, `Downloaded`, `Requested`, `Failed` counters.
- Preserved extras: EULA dialog (`LOIC_EULA_CLASS`, `%APPDATA%\LOIC-RS\eula.accepted`),
  Konami code unlock (`*UNLEASHED*` title, 1337-thread cap), F10 EZGrab dialog,
  warning dialogs, IRC HiveMind, Overlord polling.

### How rows are dispatched

- `HTTP + Booster` rows → HOIC engine (`hoic::engine`): URL normalized to
  `http://` if needed, selected `.hoic` booster parsed, `Low`/`Medium`/`High`
  power = 1/2/4 sockets per worker, shared threads setting.
- All other rows → LOIC engine (`loic::engine`) per target: `TCP`, `UDP`,
  `HTTP` (GET/POST, random subsite/message, gzip, TLS, IPv6), `slowLOIC`,
  `ReCoil`, `ICMP`; shared data/subsite/timeout/threads/sockets/wait/speed/
  rate-limit/jitter options.
- All rows start together; all stop together; `WM_CLOSE` stops every engine,
  IRC thread and Overlord timer and exits cleanly.

## Headless CLI (one exe, both engines)

The same `loic-hoic.exe` runs headless for either engine. Engine selection
auto-detects from the flags (`--url` / `--booster` / `--power` → HOIC, otherwise
LOIC); force it with `--mode loic|hoic`.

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
| `cargo build --release --target x86_64-pc-windows-msvc` | single `loic-hoic.exe` built (v2.1.2) |
| Headless LOIC (auto-detect) | `{"mode":"loic","target":"127.0.0.1","port":18082,"method":"TCP","threads":2,"duration_ms":2000,"requested":3680,"downloaded":0,"failed":6,"bytes_sent":58880,"bytes_received":0}` vs loopback capture server |
| Headless HOIC (auto-detect) | `{"mode":"hoic","targets":1,"threads":2,"power":"low","duration_ms":2000,"bytes_sent":354695}` vs loopback capture server with `GenericBoost.hoic` |
| `--list-boosters` | lists `DutchFreedom.hoic`, `GenericBoost.hoic`, `user-agent-test.hoic`, `visa_stress.hoic` |
| Merged GUI launch | single top-level window `LOIC_UNIFIED_WINDOW`, 50 child controls, no menu bar, no second window |
| Dropdowns (real mouse clicks) | Method, Power and Booster combos each open by clicking either the arrow or the field, show all items, and select the clicked item; Power/Booster stay enabled for every method |
| Checkboxes/radios (real mouse clicks) | custom-drawn toggles render ClearType text; clicking `use GET`, `use gZip`, `Wait for reply`, `TLS`, `IPv6` toggles checked state; HTTP attack with `use GET` clicked sent `GET /gettest HTTP/1.1` (9,087 requests/1.5 s); radios switch and IRC validation fires |
| Mixed-target attack | added `http://127.0.0.1:18080/` as `HTTP + Booster` + `127.0.0.1:18081` as `TCP`; fired → loopback HTTP server got ~15,000 requests, TCP server got 12 connections carrying `HELLO_FROM_MERGED_GUI`, output `3.57 mb`, rows `ENGAGING`, stop returns rows to `READY` and restores `IMMA CHARGIN MAH LAZER` / `STANDING BY` |
| Merged GUI close | `WM_CLOSE` exits code 0 with all engines joined |
| Legacy C# build | `legacy/loic/src/bin/Release/LOIC.exe` (MSBuild Release, 190,976 bytes + `IRC.dll`, `log4net.dll`, `LOIC.exe.config`) |

Screenshots live in `docs/`: `unified-merged.png` (idle with two targets) and
`unified-merged-firing.png` (both engines firing against loopback), plus the
earlier per-project comparisons (`hoic2.1-original*.png`, `loic-rs-*.png`,
`hoic-rs-*.png`).

## Provenance

See [`PROVENANCE.md`](PROVENANCE.md); detailed tables live in
[`docs/provenance-loic.md`](docs/provenance-loic.md) (16 LOIC repos) and
[`docs/provenance-hoic.md`](docs/provenance-hoic.md) (5 HOIC sources).
