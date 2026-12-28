<p align="center">
  <img src="app/assets/icon-256.png" width="100" alt="Rustify logo">
</p>

<h1 align="center">Rustify</h1>

<p align="center">
  <strong>Your music. Your desktop. Less overhead.</strong><br>
  A lightweight, native Windows desktop client for the official Spotify Web Player, built with Rust and WebView2.
</p>

<p align="center">
  <a href="https://github.com/new-Sinote/Rustify/releases/latest"><img src="https://img.shields.io/github/v/release/new-Sinote/Rustify?style=flat-square&label=release&color=1ed760" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6?style=flat-square" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/telemetry-none-1ed760?style=flat-square" alt="No telemetry">
</p>

<p align="center">
  <a href="https://github.com/new-Sinote/Rustify/releases/latest"><img src="https://img.shields.io/badge/Download_Rustify-v0.4.0-1ed760?style=for-the-badge&logo=windows&logoColor=white" alt="Download Rustify"></a>
  <a href="https://www.scanrepo.dev/scan/github/new-Sinote/Rustify"><img src="https://img.shields.io/badge/Scan_with-ScanRepo-181717?style=for-the-badge&logo=github&logoColor=white" alt="Scan Rustify with ScanRepo"></a>
</p>

<p align="center">
  <sub>Free to use · Open source · No telemetry · Windows 10/11 x64</sub>
</p>

---

## What is Rustify?

Rustify is an independent, lightweight Windows desktop application that wraps the **official Spotify Web Player** in a native Rust-powered shell.

It combines the familiarity of Spotify with native Windows integration and a memory-conscious WebView2 lifecycle.

Rustify includes **uBlock Origin Lite**, bringing built-in content filtering directly into the application.

No Electron. No unnecessary browser interface. No telemetry. Just your music in a lightweight desktop environment.

## Highlights

- **Built-in content filtering:** Includes the official, unmodified uBlock Origin Lite extension with its default rulesets.
- **Lightweight:** Uses Microsoft's WebView2 runtime instead of bundling an entire Chromium browser.
- **Native Windows experience:** System tray, native window behavior, resize edges, and Windows media-session integration.
- **Free and Premium support:** Uses Spotify's official web player, supporting both account types.
- **Privacy-conscious:** No Rustify analytics, telemetry, proxying, or credential extraction.
- **Open source:** Rustify's application code is licensed under MIT.

## Features

| Feature | Description |
|---|---|
| Spotify Web Player | Official `open.spotify.com` experience |
| uBlock Origin Lite | Bundled content filtering with default rulesets |
| Accounts | Spotify Free and Premium |
| Playback | Official Spotify playback, Widevine DRM, and Spotify Connect |
| Native window | Custom caption on Spotify pages (native drag/double-click), stock caption on login/OAuth/error pages; resize edges and DWM shadow preserved |
| System tray | Show Rustify / Quit |
| Close to tray | Closing hides to tray and playback continues |
| Media integration | Windows System Media Transport Controls (SMTC) via Chromium hardware media-key handling |
| Single instance | Prevents multiple application instances |
| Window persistence | Remembers window size, position, and maximized state |
| Privacy | No Rustify telemetry or analytics |
| Installation | Per-user installation without administrator privileges |

## Content filtering with uBlock Origin Lite

<sub>Introduced in v0.3.0; default-on and pinned in v0.4.0</sub>

Rustify bundles **uBlock Origin Lite (uBOL)**, the official, unmodified Chromium extension developed by Raymond Hill and contributors.

Unlike a separate browser extension installation, uBOL is bundled with Rustify and loaded automatically into its WebView2 environment.

### How it works

- The official uBOL extension is included with the application.
- Its default filtering rulesets are enabled.
- The extension is installed automatically alongside Rustify.
- No separate browser or extension installation is required.

### Important limitations

- Rustify does not guarantee a completely ad-free Spotify experience. Spotify audio advertisements may still play.
- WebView2 does not expose uBOL's normal extension popup, dashboard, or per-site settings interface.
- The bundled extension does not update independently. Updates require a new Rustify release.
- Content filtering changes network request behaviour. Spotify account and service policies still apply.

### Third-party licensing

uBlock Origin Lite is licensed under GPL-3.0. Its licence and source information are distributed with the installer.

Rustify's own application code remains MIT licensed.

## Performance

Rustify was designed around a simple idea: a paused music player shouldn't need to consume hundreds of megabytes indefinitely.

The numbers below were measured on a Windows 11 x64 test machine for **Rustify v0.4.0** (installed build, signed-in Spotify, uBOL loaded) across the complete process tree (`rustify.exe` + `msedgewebview2.exe` children), sampled per-PID:

- **PrivateUsage** (`private_commit_mb` in the harness) is committed private memory — the headline figure.
- **Private working set** (`private_ws_mb`) is the resident-private subset; **PSS** divides shared pages by their share count and is shown for reference.
- Task Manager working-set sums are **not** used (they double-count shared pages).

| State (v0.4.0) | Processes | PrivateUsage | Private WS | PSS |
|---|---:|---:|---:|---:|
| Playing, foreground | 9 | 505.6 MB | 234.0 MB | 285.5 MB |
| Playing, hidden to tray (post-park) | 10 | 518.6 MB | 277.4 MB | 376.0 MB |
| Paused, foreground (post-pause) | 10 | 544.9 MB | 303.5 MB | 409.4 MB |

Notes:

- Hidden-while-playing does **not** park to LOW immediately (that would break continuous audio); the policy parks only when paused or hidden-and-paused, so hidden-playing stays near foreground levels by design.
- Renderer processes dominate (main renderer ~180–207 MB private WS); the `rustify.exe` host itself is ~2.1 MB private WS.
- CPU while playing foreground was ~2% of all cores (≈33% of one core, mostly the main renderer); hidden-playing ~0.14% all-cores.

Earlier **v0.2.0** benchmarks (different shell: `tao`/`wry`, no uBOL) reported a paused/hidden peak of 95.1 MB PSS vs 754.6 MB for Spotify Desktop — those numbers do not describe v0.4.0 and are retained only in the linked reports:

- [v0.2.0 Certification Report](docs/CERTIFICATION_0.2.0.md)
- [Performance Research](docs/PERFORMANCE_RESEARCH.md)

## Installation

### Requirements

- Windows 10 or Windows 11 (64-bit).
- Microsoft Edge WebView2 Evergreen Runtime.
- A Spotify account (Free or Premium).

### Getting started

1. Download the latest installer from [GitHub Releases](https://github.com/new-Sinote/Rustify/releases/latest).
2. Run `Rustify-0.4.0-x64-setup.exe`.
3. Complete the installation. Administrator privileges are not required.
4. Launch Rustify.
5. Sign in using your Spotify account.

uBlock Origin Lite is included and loaded automatically.

### Windows SmartScreen

Rustify is currently unsigned. Windows SmartScreen may display an unknown publisher warning.

You can verify the installer against the SHA-256 checksum published with the release before running it.

### Uninstallation

Navigate to:

`Settings → Apps → Installed apps → Rustify`

The uninstaller will ask whether you want to remove your local application profile and settings.

## How it works

Rustify uses a native Rust application shell built directly on Win32 (the `windows` crate) and Microsoft's WebView2 runtime (`webview2-com`), on a single UI thread with a blocking message loop.

```mermaid
flowchart TD
    A["Rustify · Rust application"] --> B["Native Win32 shell"]
    A --> C["WebView2 environment"]
    C --> D["Official Spotify Web Player"]
    C --> E["uBlock Origin Lite"]
    D --> F["Spotify playback and Widevine"]
    B --> G["System tray and Windows integration"]
    E --> H["Content filtering"]
```

The application hosts Spotify's official web player rather than implementing its own playback engine.

uBlock Origin Lite provides declarative content filtering through the WebView2 extension environment.

Rustify does not proxy Spotify traffic, extract account credentials, or re-stream audio.

## Privacy and security

Privacy is an important part of Rustify's design.

- **No telemetry:** Rustify does not add analytics or usage tracking.
- **No credential extraction:** Login and authentication remain within Spotify's official web player.
- **No proxy:** Rustify does not route Spotify traffic through external servers.
- **No audio interception:** Playback remains within Spotify's official player.
- **Local profile:** Application data is stored locally on your Windows machine.

### Security scanning

Want to inspect the repository before installing?

<a href="https://www.scanrepo.dev/scan/github/new-Sinote/Rustify"><img src="https://img.shields.io/badge/Scan_repository_with-ScanRepo-181717?style=for-the-badge&logo=github&logoColor=white" alt="Scan repository with ScanRepo"></a>

[Open the Rustify ScanRepo report](https://www.scanrepo.dev/scan/github/new-Sinote/Rustify)

Security scanning results are provided by ScanRepo and should be considered alongside your own review of the source code and release artifacts.

## Frequently asked questions

**Is Rustify an official Spotify application?**

No. Rustify is an independent, unofficial application. It is not affiliated with, endorsed by, or supported by Spotify AB.

**Does Rustify support Spotify Free?**

Yes. Rustify uses the official Spotify Web Player and supports both Free and Premium accounts.

**Does Rustify include an ad blocker?**

Yes. Rustify bundles the official uBlock Origin Lite extension (on by default since v0.3.0; pinned in v0.4.0). Its default filtering rulesets are enabled automatically.

However, this does not guarantee that all advertisements, particularly Spotify audio advertisements, will be blocked.

**Do I need to install uBlock Origin separately?**

No. uBlock Origin Lite is bundled with Rustify and installed automatically.

**Does uBlock Origin Lite have its settings interface?**

Not currently. WebView2 does not expose the extension's standard popup or dashboard interface in Rustify.

**Does Rustify collect my data?**

Rustify itself does not implement telemetry, analytics, or usage tracking. Spotify still processes the information associated with your Spotify account and use of its service.

**Will Rustify work on macOS or Linux?**

No. Rustify currently targets Windows 10/11 x64.

**Does Rustify support automatic updates?**

No. Updates are currently distributed manually through GitHub Releases.

**Can I use Spicetify with Rustify?**

No. Spicetify modifies the installed Spotify desktop application, whereas Rustify hosts the Spotify Web Player.

## Building from source

### Prerequisites

- Rust toolchain with the MSVC target installed (`x86_64-pc-windows-msvc`).
- Visual Studio Build Tools with the C++ build tools and Windows SDK 10.0.26100 or newer.
- Microsoft WebView2 Evergreen Runtime.
- NSIS 3 or later (for installer generation).

### Build the application

```powershell
cd app
cargo build --release --target x86_64-pc-windows-msvc
```

The uBlock Origin Lite feature is enabled by default, so no additional feature flag is required. The extension payload is loaded from the pinned `extensions\ublock` directory alongside the executable; there is no CLI or environment override for a custom extension path.

### Build the benchmark configuration

```powershell
cargo build --features bench --target x86_64-pc-windows-msvc
```

The bench feature exposes a local CDP port and a `--url` flag for the soak harness in debug builds only. Release builds never expose CDP or DevTools.

### Build the installer

```powershell
.\app\installer\build.ps1
```

The installer build script downloads and verifies the pinned uBlock Origin Lite payload, builds the application with `--target x86_64-pc-windows-msvc`, and generates the Windows installer (`Rustify-0.4.0-x64-setup.exe`) and SHA-256 checksums.

For additional development information, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Repository structure

```text
Rustify/
├── app/
│   ├── src/
│   │   ├── main.rs
│   │   ├── app.rs
│   │   ├── window.rs
│   │   ├── webview.rs
│   │   ├── tray.rs
│   │   ├── platform.rs
│   │   ├── config.rs
│   │   ├── memory.rs
│   │   ├── extensions.rs
│   │   └── logging.rs
│   ├── installer/
│   └── assets/
├── bench/
│   ├── wryhost/
│   ├── tauri-shell/
│   ├── measure/
│   └── results/
├── docs/
│   ├── CERTIFICATION_0.2.0.md
│   ├── PERFORMANCE_RESEARCH.md
│   ├── UBOL_INTEGRATION_RESEARCH.md
│   └── releases/
├── spike/
├── LICENSE
├── CONTRIBUTING.md
└── README.md
```

## Contributing

Contributions, suggestions, and bug reports are welcome.

Before submitting changes, please read [CONTRIBUTING.md](CONTRIBUTING.md).

Rustify aims to remain lightweight, transparent, privacy-conscious, and open source.

## Licensing

Rustify's original application code is licensed under the **MIT License**.

The bundled uBlock Origin Lite extension is separately licensed under **GPL-3.0**. Its original licence and source information are included with the distribution.

See [LICENSE](LICENSE) for Rustify's licence.

---

<p align="center">
  <strong>Built with Rust. Made for Windows. Powered by Spotify.</strong>
</p>

<p align="center">
  <a href="https://github.com/new-Sinote/Rustify">GitHub Repository</a> ·
  <a href="https://github.com/new-Sinote/Rustify/releases">Releases</a> ·
  <a href="https://github.com/new-Sinote/Rustify/issues">Report an Issue</a> ·
  <a href="https://www.scanrepo.dev/scan/github/new-Sinote/Rustify">Security Scan</a>
</p>
