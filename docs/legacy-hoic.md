> Historical per-project notes from the merge phase. The repository now ships ONE merged program: `loic-hoic.exe` (see the root [README](../README.md)).

# HOIC Unified â€” 64-bit Rust port + merged legacy tree

Unified project built from **DynamicDesignz/HOIC** (original), its forks
`bstetzer33/HOIC` and `meyoui/HOIC`, `Hersi10/HOIC2`, and the **real HOIC 2.1
SourceForge release archive** (`hoic2.1.exe`, ``*.hoic`` boosters, skin assets,
Real Studio project). Ported to a native 64-bit Windows executable in Rust
(`x86_64-pc-windows-msvc`, **zero external crates**), replicating the real
HOIC 2.1.003 interface and `.hoic` booster behaviour.

## Layout

| Path | What it is |
|---|---|
| `legacy/hoic2.1/` | SourceForge HOIC 2.1 archive: `hoic2.1.exe` (Realbasic/Xojo build, v2.1.003), `GenericBoost.hoic`, `visa_stress.hoic`, `user-agent-test.hoic`, `DutchFreedom.hoic` + `DUTCH FREEDOM.txt` + `LICENSE` (from `Hersi10/HOIC2`), `buttons2/` PNG skin assets, `hoic.rdp.rbp` project file, documentation text files, `hoic2.1.7z`. |
| `legacy/phoenix-web/` | Merged Phoenix/Elixir + React/MUI placeholder web stack from `DynamicDesignz/HOIC` (base), with changed files from `meyoui/HOIC` (`mix.exs`, `config/config.exs`, `config/dev.exs`, `lib/hoic/repo.ex`) and `bstetzer33/HOIC` (`package-lock.json`) overlaid. Kept for completeness; ships the original `Hello Hoic!` placeholder. |
| `rust/` | `hoic-rs` â€” the 64-bit Rust port (std-only, Win32 FFI). |
| `docs/` | Screenshots / evidence. |

## Rust port (`rust/`, binary `hoic-rs`)

```
cd rust
cargo build --release --target x86_64-pc-windows-msvc
target\x86_64-pc-windows-msvc\release\hoic-rs.exe
```

- No dependencies â€” `Cargo.toml` has no `[dependencies]`; Win32 is called directly through `src/win32.rs` (user32, gdi32, comctl32, shell32, winhttp).
- 64-bit native (`x86_64-pc-windows-msvc`), Windows GUI subsystem.

### UI/UX parity (real HOIC 2.1.003)

- Window title `H.O.I.C. | v2.1.003 | Truth is on the side of the oppressed.` (Add Target popup titled `H.O.I.C. - [Target]`).
- 911x373 client layout, dark `#29292C` background, `IN GEOSYNCHRONOUS ORBIT` tagline top-right.
- Left panel: HOIC globe/keyboard artwork cropped from `buttons2/bg.png` (`assets/hoic_logo.raw`).
- Target table with headers `Target | Power | Booster | Status`, black interior, white border, selected-row highlight.
  - `Power` column: `LOW` (yellow), `MEDIUM` (orange), `HIGH` (red).
  - `Status` column: `READY` (green) / `ENGAGING` (red).
- Status block: `HIGH ORBIT ION CANNON` / `STANDING BY` while idle; animated gyro glyph and `ENGAGING TARGETS` while firing.
- Glossy red `FIRE TEH LAZER!` button, `THREADS` stepper with `< n >`, `OUTPUT` counter (`bytes` / `kb`), `TARGETS` `+` / `âˆ’` round buttons (dark with red ring, white glyphs), `249 CANNONS DETECTED` footer.
- Add Target dialog: URL edit, `Power` trackbar (`Low` / `Medium` / `High`), `Booster (leave blank unless u know what ur doing)` dropdown populated from discovered `.hoic` files, `Add` button; validates URL and shows the original message `You must enter a valid url beginning with HTTP:// or HTTPS://!` for invalid / empty input.
- Side-by-side reference: original real HOIC 2.1 screenshot at `docs/hoic2.1-original.png`; port screenshots at `docs/hoic-rs-main.png` and `docs/hoic-rs-firing.png`.

### `.hoic` booster engine (`rust/src/booster.rs`)

Interprets the real HOIC 2.1 booster scripts shipped in `legacy/hoic2.1/` and `rust/boosters/`:

- `Dim x() as String`, `x.Append expr` (with or without parentheses), `//` and `'` comments.
- Assignments with `+` concatenation, string/int/bool literals, variable and array indexing `x(expr)`, `x.UBound`, `CStr()`, `Int()`, `Len()`.
- `RndNumber(min, max)` for rotating User-Agents / Referers / URLs.
- Globals exposed to the script: `URL`, `UsePost`, `PostBuffer`, `powerFactor`, `totalbytessent`, `lbIndex`, `Headers`.
- Malformed lines tolerated (e.g. `visa_stress.hoic` has `Headers.Append("Keep-Alive: 115"` lines missing a closing paren).
- The evaluated `URL`, `UsePost` (GET/POST), `PostBuffer`, and `Headers` override the target for each request; URL validation still passes the scheme check.
- Boosters are resolved from: executable directory, current directory, `<exe dir>/boosters/`. `GenericBoost.hoic` is embedded as a compile-time fallback.
- Bundled boosters (`rust/boosters/`): `GenericBoost.hoic`, `visa_stress.hoic`, `DutchFreedom.hoic`, `user-agent-test.hoic`.

### Flood engine (`rust/src/engine.rs`)

- N worker threads (`THREADS`, 1â€“256) round-robin across targets.
- Power selects parallel sockets per target turn: Low = 1, Medium = 2, High = 4.
- Plain HTTP/1.1 with per-request random User-Agent when no booster overrides it; `Connection: close`; reads one response chunk and closes.
- HTTPS targets go through WinHTTP (`WINHTTP_FLAG_SECURE`) with the booster headers/body.
- Live byte counter feeds the `OUTPUT` label.

### Headless CLI

```
hoic-rs.exe --headless --url http://127.0.0.1:18090/ [--url ...]
            [--power low|medium|high] [--threads N] [--booster file.hoic]
            [--time SECONDS] [--output file.json] [--quiet]
hoic-rs.exe --list-boosters
hoic-rs.exe --help
```

`HOIC_OUTPUT` env var also receives the JSON summary.

### Verification evidence

- Headless run against a Python loopback capture server: `GenericBoost.hoic` â†’ 1,753,037 bytes sent in 2.01 s with 2 threads at High; captured request shows `Referer`, rotated `User-Agent` and `If-Modified-Since` headers from the booster.
- `user-agent-test.hoic` â†’ `User-Agent: Mozilla Firefox 2` from the booster.
- Local POST booster â†’ `POST /post-target HTTP/1.1` with `User-Agent: HOIC-Test-Agent/2.1`, `Keep-Alive: 115`, `X-Test: alpha`, `Content-Type: application/x-www-form-urlencoded`, `Content-Length: 17`.
- Real `visa_stress.hoic` / `DutchFreedom.hoic` correctly override the URL to their scripted targets (so 0 hits on a loopback server, as expected).
- GUI automated flow: launch â†’ click `+` â†’ Add Target dialog â†’ type URL / choose Power + Booster â†’ `Add` â†’ row appears (`READY`) â†’ add second target â†’ click `FIRE TEH LAZER!` â†’ statuses switch to `ENGAGING`, status text `ENGAGING TARGETS`, `OUTPUT` climbs (`297.9883 kb`) â†’ click again to stop â†’ all alive and repainted.
- Screenshots: `docs/hoic-rs-main.png`, `docs/hoic-rs-firing.png`.

## Provenance

See `PROVENANCE.md`.

