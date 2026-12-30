> Historical per-project notes from the merge phase. The repository now ships ONE merged program: `loic-hoic.exe` (see the root [README](../README.md)).

# LOIC Unified â€” 64-bit Rust port + merged legacy tree

Unified project built from **NewEraCracker/LOIC** (original) and all 15 of its forks,
ported to a native 64-bit Windows executable in Rust (`x86_64-pc-windows-msvc`, **zero external crates**),
replicating the original WinForms UI/UX control-for-control.

## Layout

| Path | What it is |
|---|---|
| `legacy/` | Merged original C# source tree. Base `NewEraCracker/LOIC` + `chrisalvagel` 1000-thread cap edits in `src/frmMain.cs` + `forks/` (unique non-merged files from the other forks) + `ports/shahzaneer-python/` + `ports/beoky-python/` + `localization/loic-x-zh-CN/`. |
| `legacy/src/bin/Release/LOIC.exe` | Release build of the merged original C# WinForms LOIC (x86/AnyCPU, .NET Framework 4.x), built with MSBuild from `legacy/src/LOIC.csproj`. |
| `rust/` | `loic-rs` â€” the 64-bit Rust port (std-only, Win32 FFI). |
| `docs/` | Screenshots / evidence. |

## Original C# build

```
legacy/src/bin/Release/LOIC.exe   (+ IRC.dll, log4net.dll, LOIC.exe.config)
```

Rebuild from source with Visual Studio MSBuild:

```
msbuild legacy\src\LOIC.csproj /p:Configuration=Release /p:Platform=AnyCPU
```

## Rust port (`rust/`, binary `loic-rs`)

```
cd rust
cargo build --release --target x86_64-pc-windows-msvc
target\x86_64-pc-windows-msvc\release\loic-rs.exe
```

- No dependencies â€” `Cargo.toml` has no `[dependencies]`; Win32 is called directly through `src/win32.rs` (user32, gdi32, comctl32, shell32, winhttp, iphlpapi).
- 64-bit native (`x86_64-pc-windows-msvc`), Windows GUI subsystem.

### UI/UX parity

The main window is drawn with the same Win32 common controls, fonts, colors, positions and control IDs as the original `frmMain.Designer.cs`:

- Title `Low Orbit Ion Cannon | When harpoons, air strikes and nukes fail | v. 2.9.99.99` (becomes `*UNLEASHED*` after the Konami code).
- Original banner bitmap + GitHub link, 5 group boxes (Target, Port/Method/Threads/Sockets/Thread, Attack options, Speed, N O N E !), all 38 controls with IDs 101â€“148 matching the designer.
- EULA dialog (`LOIC_EULA_CLASS`, 564x542) with accept checkbox gating the main window; acceptance stored in `%APPDATA%\LOIC-RS\eula.accepted`.
- EZGrab dialog on F10, warning dialogs (`frmWtf` lookalike), Konami code listener.
- Attack button toggling `IMMA CHARGIN' MAH LAZER` / `Stop flooding`, live stat labels, traffic speed trackbar (0â€“50).
- UI screenshot: `docs/loic-rs-main.png`.

### Preserved / ported features

- Flood methods: TCP, UDP, HTTP (GET/POST, random, wait reply, gzip, subsite), slowLOIC, ReCoil, ICMP.
- IRC Hive Mind (`/hivemind <server> [port] [channel]`), Overlord mode, `/hidden` mode (GUI-less tray-less run, immediately enters attacking state via config file when present), Konami code, F10 EZGrab.
- 1000-thread cap from `chrisalvagel/LOIC` (1337 with Konami code), matching the merged legacy C# tree.
- Unified fork feature flags from the Python edition (`shahzaneer/LOIC`) built into the engine: HTTPS via WinHTTP (`--tls`), IPv6 preference (`--ipv6`), per-thread rate limit (`--rate-limit`), ramped thread start (`--ramp-up`), jitter (`--jitter`), extra headers (`--header`), padded payloads (`--payload-size`), JSON/CSV summaries (`--output`).
- Headless CLI (`--headless` / `--cli`) for scripted runs; `--help` prints full usage.

### Headless CLI example

```
loic-rs.exe --headless --target 127.0.0.1 --port 18081 --method tcp --threads 4 --time 2 ^
            --message "hello" --rate-limit 20 --jitter 1 --output result.json
```

Verified against a local loopback server: `requested=160 failed=76 sent=800` (TCP, 4 threads, 2 s, rate-limit 20, jitter 1), JSON summary written via `--output` / `LOIC_OUTPUT`.

### GUI verification

Automated with UI automation against a local loopback listener (`127.0.0.1:18082`):
typed target IP into ID 104, clicked `Lock on` (ID 103 â†’ target `127.0.0.1`), set threads `4`,
clicked attack (ID 119 â†’ button text `Stop flooding`), observed live counters
(`requesting=4, requested=5503, failed=2749`) and stopped cleanly (button back to `IMMA CHARGIN MAH LAZER`).
See `docs/loic-rs-flood.png`.

## Provenance

See `PROVENANCE.md` for the per-repo merge table.

