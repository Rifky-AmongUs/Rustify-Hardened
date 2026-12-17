<p align="center">
  <img src="app/assets/icon-256.png" width="100" alt="Rustify Hardened logo">
</p>

<h1 align="center">Rustify Hardened</h1>

<p align="center">
  <strong>Spotify Web Player in a lightweight Rust shell for Windows, with
  uBlock Origin Lite built in and security hardening on top.</strong><br>
  No Electron, no telemetry, roughly 220 MB of RAM while playing.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6?style=flat-square" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/telemetry-none-1ed760?style=flat-square" alt="No telemetry">
</p>

<p align="center">
  <img src="docs/screenshot.png" alt="Rustify Hardened running the Spotify Web Player on Windows">
</p>

## Download

Grab the installer (`Rustify-Hardened-<version>-x64-setup.exe`) or
`Rustify-Hardened-portable.zip` from the
[latest release](https://github.com/Rifky-AmongUs/Rustify-Hardened/releases/latest).
The installer is per-user, no admin rights; the portable zip just extracts
anywhere and runs `rustify.exe`.
Windows 10/11 with the WebView2 runtime (already present on most systems).

Sign in with your Spotify **email and password**. Google, Apple, Facebook,
and other third-party sign-in buttons do not work yet; third-party sign-in
support is coming soon.
Free and Premium accounts both work, because playback is Spotify's own
official web player with its own DRM.

> The binary is not code-signed, so SmartScreen warns on first run. That is
> expected for an unsigned open-source build. Every release is built by
> GitHub Actions from the tagged source and ships `SHA256SUMS.txt` plus a
> build provenance attestation, so you can verify the file is exactly what
> CI produced:
>
> ```
> gh attestation verify Rustify-Hardened-portable.zip --repo Rifky-AmongUs/Rustify-Hardened
> ```

## Why this fork exists

A wrapper around a login page can, in principle, see everything you type.
[Rustify](https://github.com/new-Sinote/Rustify) by new-Sinote is a clean,
lightweight wrapper, and this fork keeps it that way while removing the
parts a security-conscious user should not have to trust:

- **No remote debugging.** The CDP port, devtools, and benchmark harness
  from upstream are removed from the source, not just switched off.
- **Locked extension.** Only the bundled uBlock Origin Lite payload next to
  the exe can load, and only if its version matches the pinned release
  exactly. The payload itself is fetched at build time from the official
  uBlock Origin release and SHA-256 verified. No flag or environment
  variable can point the app at a different extension folder.
- **Strict navigation.** The window can only reach Spotify domains,
  Cloudflare challenges.
  Popups, downloads, and permission requests are denied. External links
  open in your browser only for `https://spotify.com` and subdomains;
  everything else is blocked instead of being handed to the shell.
- **Verifiable releases.** Tag builds in GitHub Actions, SHA256SUMS,
  provenance attestation, `cargo audit` and a Windows build on every push
  and pull request, Dependabot weekly, and a
  [SECURITY.md](SECURITY.md) with an honest threat model.
- **No telemetry, no accounts of our own.** The app opens
  `open.spotify.com` and nothing else. Your session lives in a local
  WebView2 profile under `%LOCALAPPDATA%\Rustify`, like a browser profile.

Premium upsell buttons, banners, and popups are hidden automatically.
Content filtering may still not remove every audio ad: a short silence
where an ad would have played is normal. Using an ad blocker with Spotify
is subject to Spotify's terms.

## Credit and license

All credit for the original application goes to
[new-Sinote](https://github.com/new-Sinote/Rustify) and its contributors.
The MIT license and copyright notice are preserved in [LICENSE](LICENSE).
The bundled uBlock Origin Lite is a separate GPL-3.0 project; its license
and source information ship inside every release package.

**Unofficial project, not affiliated with Spotify AB.**

Building from source: run `app/installer/fetch-ublock.ps1` to fetch and
hash-verify the pinned uBlock Origin Lite payload, then
`cargo build --release --features ublock --locked` inside `app/`, and place
the payload next to the executable as `extensions/ublock`.

---

## Features

| Feature | Description |
|---|---|
| Spotify Web Player | Official `open.spotify.com` experience, Free and Premium |
| uBlock Origin Lite | Bundled content filtering with default rulesets, loaded automatically |
| Premium upsell popups | Auto-dismissed; upgrade banners hidden |
| Native window | Custom title bar, resize edges, and DWM shadow |
| System tray | Show, hide, reload, and quit; close hides to tray |
| Media integration | Windows System Media Transport Controls (SMTC) |
| Single instance | Prevents multiple application instances |
| Window persistence | Remembers window size and position |
| Installation | Per-user installer or portable zip, no administrator privileges |

## Content filtering limitations

- Filtering does not guarantee a completely ad-free experience. An audio
  ad slot may still pass as a few seconds of silence while its audio is
  blocked.
- WebView2 does not expose uBlock Origin Lite's popup, dashboard, or
  per-site settings interface.
- The bundled extension does not update independently. Updates arrive with
  new Rustify Hardened releases.
- Content filtering changes network request behaviour. Spotify account and
  service policies still apply.

## Performance

Upstream measured Rustify v0.2.0 (before uBlock Origin Lite was added) on a
Windows 11 x64 machine, Proportional Set Size across the whole process
tree:

| Measurement | Rustify 0.2.0 | Spotify Desktop | Spotify in Edge |
|---|---:|---:|---:|
| Paused, hidden peak | **95.1 MB** | 754.6 MB | 754.2 MB |
| Playing peak | **263.3 MB** | 773.4 MB | 732.7 MB |
| Playing average | **226.9 MB** | — | — |

This fork measured about **222 MB** total while playing on the
maintainer's PC with uBlock Origin Lite active. Methodology and caveats for
the upstream numbers: [v0.2.0 Certification Report](docs/CERTIFICATION_0.2.0.md)
and [Performance Research](docs/PERFORMANCE_RESEARCH.md), kept from upstream
with attribution.

## How it works

A native Rust shell (`wry` + `tao`) hosts Microsoft's WebView2 runtime,
which loads the official Spotify Web Player. Playback and Widevine DRM are
Spotify's own; nothing is proxied, re-streamed, or intercepted. uBlock
Origin Lite runs as a WebView2 extension inside that environment. Your
Spotify session lives in a local WebView2 profile under
`%LOCALAPPDATA%\Rustify`, like a browser profile.

## FAQ

**Is this an official Spotify application?**
No. Unofficial and not affiliated with Spotify AB.

**Does it work with Spotify Free?**
Yes, because playback is Spotify's official web player.

**Why can't I sign in with Google?**
Navigation is restricted to Spotify domains and popups are denied, so
third-party sign-in cannot complete yet. Use email and password for now;
third-party sign-in support is coming soon.

**Does it collect my data?**
No telemetry or analytics. Spotify still processes your account and
listening as usual, including things like Spotify Wrapped.

**Will it work on macOS or Linux?**
No. Windows 10/11 x64 only, because WebView2 provides the Widevine support
the web player needs.

**Automatic updates?**
No. New versions are published on GitHub Releases.

**Can I use Spicetify with it?**
No. Spicetify modifies the Spotify desktop app; this hosts the web player.

## Building from source

Prerequisites: Rust toolchain, Windows 10/11 x64, WebView2 Evergreen
Runtime, and NSIS 3 or later for the installer.

```powershell
.\app\installer\fetch-ublock.ps1   # fetch + hash-verify the pinned uBOL payload
cd app
cargo build --release --features ublock --locked
```

Place the payload next to the executable as `extensions\ublock`. It loads
only from there, and only when its manifest version matches the pinned
version exactly. There is no flag or environment override in this fork.

Installer: `.\app\installer\build.ps1` (add `-SkipBuild -SkipUblockFetch`
to package an existing build and payload).

## Contributing

Bug reports and pull requests are welcome; see
[CONTRIBUTING.md](CONTRIBUTING.md). Security reports go through GitHub
private vulnerability reporting, as described in [SECURITY.md](SECURITY.md).

---

<p align="center">
  <strong>Built with Rust. Made for Windows. Powered by Spotify.</strong>
</p>
