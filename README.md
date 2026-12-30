# LOIC + HOIC Unified — 64-bit Rust

One unified repository combining the **LOIC** and **HOIC** projects:

- **LOIC** — NewEraCracker/LOIC + all 15 forks merged, ported to a native 64-bit Rust Windows app replicating the original WinForms LOIC UI/UX (`loic/`).
- **HOIC** — DynamicDesignz/HOIC + forks + Hersi10/HOIC2 + the real SourceForge HOIC 2.1 archive merged, ported to a native 64-bit Rust Windows app replicating the real HOIC 2.1.003 UI/UX and `.hoic` booster engine (`hoic/`).

Both ports are **std-only Rust** (zero external crates), built for `x86_64-pc-windows-msvc`, with raw Win32 FFI for the GUI and networking.

## Repository layout

```
loic-hoic/
├── Cargo.toml            workspace: members = ["loic/rust", "hoic/rust"]
├── loic/
│   ├── legacy/           merged C# LOIC tree + ports + localization + forks + src/bin/Release/LOIC.exe
│   ├── rust/             loic-rs crate (src/, assets/, Cargo.toml)
│   ├── docs/             screenshots
│   ├── README.md         LOIC details
│   └── PROVENANCE.md     16-repo merge table
└── hoic/
    ├── legacy/           hoic2.1/ (real HOIC 2.1 archive + HOIC2 files) + phoenix-web/
    ├── rust/             hoic-rs crate (src/, assets/, boosters/, Cargo.toml)
    ├── docs/             screenshots (original HOIC 2.1 + Rust port)
    ├── README.md         HOIC details
    └── PROVENANCE.md     5-source merge table
```

## Build (both binaries)

```
cargo build --release --target x86_64-pc-windows-msvc
```

Outputs:

```
target/x86_64-pc-windows-msvc/release/loic-rs.exe
target/x86_64-pc-windows-msvc/release/hoic-rs.exe
```

Copy `hoic/rust/boosters/` next to `hoic-rs.exe` (or under a `boosters/` subfolder) to have the GUI discover all four `.hoic` boosters; `GenericBoost.hoic` is also embedded as a fallback.

Requirements: Rust (stable, target `x86_64-pc-windows-msvc`), Windows 10/11 x64. No crates.io dependencies, no `[dependencies]` anywhere.

## What each binary is

### `loic-rs` — Low Orbit Ion Cannon (LOIC)

- Native recreation of the original WinForms UI: same window title (`Low Orbit Ion Cannon | When harpoons, air strikes and nukes fail | v. 2.9.99.99`), banner, GitHub link, 5 group boxes, all 38 controls with designer IDs 101–148, fonts, colors (`#0C1820` bg, `#183040` edits, `#204060` buttons), EULA dialog (`LOIC_EULA_CLASS`), Konami code (`*UNLEASHED*` title), F10 EZGrab dialog, warning dialogs, `IMMA CHARGIN' MAH LAZER` / `Stop flooding` toggle, live stats.
- Methods: TCP, UDP, HTTP (GET/POST/random/wait/gzip/subsite), slowLOIC, ReCoil, ICMP; IRC Hive Mind (`/hivemind`), Overlord, `/hidden`, 1000-thread cap (1337 with Konami).
- Unified fork features: WinHTTP TLS (`--tls`), IPv6 (`--ipv6`), rate limit, ramp-up, jitter, extra headers, payload padding, JSON/CSV `--output`.
- Headless CLI: `loic-rs.exe --headless --target <ip|host> --port <n> --method <tcp|udp|http|slowloic|recoil|icmp> ...` (full usage via `--help`).
- Legacy C# Release build preserved at `loic/legacy/src/bin/Release/LOIC.exe`.

### `hoic-rs` — High Orbit Ion Cannon (HOIC 2.1.003)

- Native recreation of the real HOIC 2.1.003 window: title `H.O.I.C. | v2.1.003 | Truth is on the side of the oppressed.`, globe/keyboard artwork from `buttons2/bg.png`, `IN GEOSYNCHRONOUS ORBIT`, target table (`Target | Power | Booster | Status`), `HIGH ORBIT ION CANNON` / `STANDING BY` ↔ `ENGAGING TARGETS`, glossy red `FIRE TEH LAZER!` button, `THREADS` stepper, `OUTPUT` bytes/kb counter, `TARGETS` `+`/`−` buttons, `249 CANNONS DETECTED`.
- `Add Target` dialog (`H.O.I.C. - [Target]`): URL edit, Low/Medium/High power trackbar, booster dropdown, `Add`, URL validation with the original message.
- `.hoic` booster interpreter (`booster.rs`): arrays, `Headers.Append`, `URL`, `UsePost`, `PostBuffer`, `RndNumber`, `.UBound`, string concat, comment/malformed-line tolerance. Bundled: `GenericBoost.hoic`, `visa_stress.hoic`, `DutchFreedom.hoic`, `user-agent-test.hoic`.
- HTTP flood engine (`engine.rs`): worker threads round-robin across targets, Low=1 / Medium=2 / High=4 sockets, raw HTTP/1.1 + WinHTTP HTTPS, randomized User-Agent default, live byte counter.
- Headless CLI: `hoic-rs.exe --headless --url <http://...> [--power low|medium|high] [--threads N] [--booster f.hoic] [--time S] [--output f.json]`, plus `--list-boosters` and `--help`.
- Legacy archive (real `hoic2.1.exe`, boosters, skin PNGs, `hoic.rdp.rbp`, docs) preserved at `hoic/legacy/hoic2.1/`.

## Verification summary

| Check | Result |
|---|---|
| `cargo build --release --target x86_64-pc-windows-msvc` (workspace) | both `loic-rs.exe` and `hoic-rs.exe` built |
| LOIC headless TCP flood vs loopback server | `requested=160 failed=76 sent=800` (4 threads, 2 s, rate-limit 20, jitter 1), JSON summary written |
| LOIC GUI automated flood | target filled, lock-on works, attack toggles `Stop flooding`, live counters (`requesting=4, requested=5503, failed=2749`), stop restores button |
| LOIC EULA flow | checkbox enables Accept, accept writes `%APPDATA%\LOIC-RS\eula.accepted`, main window opens |
| LOIC legacy C# build | `legacy/src/bin/Release/LOIC.exe` built with MSBuild (190,976 bytes) |
| HOIC headless vs loopback capture server | `GenericBoost.hoic`: 1,753,037 bytes in 2.01 s; captured request carries booster `Referer`, `User-Agent`, `If-Modified-Since` |
| HOIC booster POST + headers (local variant) | `POST /post-target HTTP/1.1` with `User-Agent: HOIC-Test-Agent/2.1`, `Keep-Alive: 115`, `X-Test: alpha`, `Content-Length: 17` |
| HOIC GUI automated flow | `+` opens Add Target dialog, two targets added (HIGH + GenericBoost.hoic, MEDIUM + visa_stress.hoic), `FIRE TEH LAZER!` switches both rows to `ENGAGING`, status `ENGAGING TARGETS`, `OUTPUT` reaches `297.9883 kb`, stop works, process stable |
| Real HOIC 2.1 UI/boosters inspection | original `hoic2.1.exe` launched, screenshotted, clicked through Add Target dialog; layout/colors measured and replicated |

Screenshots live in `loic/docs/` and `hoic/docs/` (Rust port vs original HOIC 2.1).

## Provenance

See `PROVENANCE.md` at the root and the per-project `PROVENANCE.md` files (`loic/PROVENANCE.md` covers all 16 LOIC repos; `hoic/PROVENANCE.md` covers the 5 HOIC sources).
