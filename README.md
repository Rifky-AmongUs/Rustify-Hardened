<p align="center">
  <img src="app/assets/icon-256.png" alt="Rustify Hardened" width="100" />
</p>

<h1 align="center">Rustify Hardened</h1>
<h3 align="center">The Spotify Web Player in a lightweight, security-hardened Rust shell for Windows.</h3>

<div align="center">

<img src="docs/screenshot.png" alt="Rustify Hardened running the Spotify Web Player on Windows" width="100%" />

<p align="center">
  <a href="https://github.com/Rifky-AmongUs/Rustify-Hardened/releases"><img src="https://img.shields.io/github/downloads/Rifky-AmongUs/Rustify-Hardened/total?style=flat&logo=github&logoColor=F8F8F8&label=Downloads&labelColor=212123&color=1ed760" alt="Total Downloads" /></a>
  <a href="https://github.com/Rifky-AmongUs/Rustify-Hardened/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Rifky-AmongUs/Rustify-Hardened/ci.yml?style=flat&logo=githubactions&logoColor=F8F8F8&label=Build&labelColor=000000" alt="Build Status" /></a>
  <a href="https://github.com/Rifky-AmongUs/Rustify-Hardened/releases/latest"><img src="https://img.shields.io/github/v/release/Rifky-AmongUs/Rustify-Hardened?style=flat&logo=semver&logoColor=F8F8F8&label=Version&labelColor=212123&color=1ed760" alt="Latest Version" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-1ed760?style=flat&logoColor=F8F8F8&labelColor=212123" alt="License: MIT" /></a>
</p>

</div>

> [!IMPORTANT]
> **Official builds come only from [GitHub Releases](https://github.com/Rifky-AmongUs/Rustify-Hardened/releases) on this repository.** Every release is built by GitHub Actions from the tagged source and ships `SHA256SUMS.txt` plus a build provenance attestation, so you can verify the file is exactly what CI produced. A copy from anywhere else is not from us.

## About

Rustify Hardened wraps the **official Spotify Web Player** (`open.spotify.com`) in a native Rust shell with Microsoft's WebView2 runtime. Your account, playlists, playback, and Widevine DRM are Spotify's own. Free and Premium both work.

It is a fork of [Rustify](https://github.com/new-Sinote/Rustify) by new-Sinote, kept lightweight while removing the parts a security-conscious user should not have to trust. A wrapper around a login page can, in principle, see everything you type, so this fork is built to be verifiable: no remote debugging code, a locked extension payload, navigation restricted to Spotify domains, and CI-built releases with checksums and attestation.

**Good for:** listening on Windows without ads and without the desktop app's memory footprint, keeping Spotify in the system tray, and knowing exactly what the binary on your machine is.

## Highlights

- 🎵 **Real Spotify.** The official `open.spotify.com` web player, your account, your playlists, Spotify's own playback and Widevine DRM. Free and Premium both work, and listening counts toward things like Spotify Wrapped.
- 🪶 **Lightweight.** No Electron, no bundled Chromium, no browser chrome around the player. Roughly **300 MB of RAM** while playing, measured on the maintainer's PC, against 730+ MB for Spotify in a browser tab.
- 🛡️ **No remote debugging.** The CDP port, devtools, and benchmark harness from upstream are removed from the source, not just switched off.
- 🔒 **Locked extension.** Only the bundled uBlock Origin Lite payload next to the exe can load, and only if its version matches the pinned release exactly. No flag or environment override.
- 🧭 **Restricted navigation.** The shell only navigates to Spotify domains. External links open in your browser only for `spotify.com` and its subdomains; popups, downloads, and permission requests are denied.
- 🚫 **No telemetry.** No analytics, no proxying, no credential extraction, no update checks, no network client in the app code. Your session lives in a local WebView2 profile under `%LOCALAPPDATA%\Rustify`, like a browser profile.
- 🚫 **No ads.** uBlock Origin Lite is built in and loaded automatically, nothing extra to install, so audio ads and ad banners are filtered out on a Free account, the same way they are in a browser with an ad blocker. Premium upsell popups are auto-dismissed and upgrade banners hidden too. Honest limit: an audio ad slot can still pass as a few seconds of silence while its audio is blocked, see [Content filtering limitations](#content-filtering-limitations).
- 🖥️ **Native Windows feel.** Custom title bar, resize edges, DWM shadow, and a window that remembers its size and position.
- 📌 **System tray.** Close hides to tray and keeps playing; show, hide, reload, and quit from the tray menu. Single instance, so it never opens twice.
- 🎛️ **Media keys and SMTC.** Windows media-session integration, so the keyboard media keys and the Windows volume overlay control playback.
- 📦 **Installer or portable.** A per-user installer with no administrator rights, or a portable zip that extracts anywhere and runs. The uninstaller asks whether to delete your local profile.
- ✅ **Verifiable releases.** Built by GitHub Actions from the tagged source, with `SHA256SUMS.txt`, a build provenance attestation, actions pinned to full commit SHAs, minimal workflow permissions, Dependabot, and `cargo audit` in CI.
- 🔍 **Small enough to audit.** The app is essentially one Rust file, `app/src/main.rs`, with the full source public.
- 🦀 **Rust + WebView2.** A native shell built on `wry` and `tao`, using the WebView2 runtime already on most Windows systems instead of shipping a whole browser.
- 💸 **Free and open source.** MIT licensed, upstream credit preserved, no account with us, no subscription, no paywall.

## Security

This is the point of the fork, so here it is plainly. **Any wrapper around a web player controls the WebView in which you sign in.** A malicious wrapper could inject script into the login page and steal your sign-in code, password, or session. That is true of every app in this category, including this one, and no amount of marketing changes it.

What Rustify Hardened does about it:

- **Small enough to audit.** The app is essentially one Rust file, `app/src/main.rs`, and the full source is public.
- **No remote debugging.** No CDP port, devtools disabled, and the benchmark harness that used CDP was removed from this fork entirely, not switched off.
- **Locked extension.** The uBlock Origin Lite payload is pinned to one version, fetched from the official uBlock Origin release at build time, and verified against a SHA-256 hash before use. At runtime the app refuses to load it if the bundled manifest version does not match the pin exactly. There is no flag or environment override to load a different extension.
- **Restricted navigation.** Inside the app, navigation is limited to an allowlist of Spotify and Cloudflare challenge hosts. Links elsewhere are blocked, not handed to the shell; only `https://spotify.com` and its subdomains may open in your default browser. Popups, downloads, and permission requests from the page are denied.
- **Nothing phoning home.** No telemetry, no analytics, no update checks, and no network client in the app code. The only traffic is the Spotify Web Player inside WebView2.
- **Verifiable releases.** Built by GitHub Actions from the tagged source, with `SHA256SUMS.txt` and a build provenance attestation. Actions are pinned to full commit SHAs, workflow permissions are minimal, dependencies are audited with `cargo audit` in CI and kept current by Dependabot.
- **Your session stays local.** It lives only in the WebView2 profile under `%LOCALAPPDATA%\Rustify`, like a browser profile, and the uninstaller asks whether to delete it.

Known limits, honestly: the binary is not code-signed, so SmartScreen warns on first run; verify the checksum and attestation, or build from source. A clean `cargo audit` is not a guarantee. The full threat model and how to report a vulnerability privately are in [SECURITY.md](SECURITY.md).

## Download

Two ways in, both from the [latest release](https://github.com/Rifky-AmongUs/Rustify-Hardened/releases/latest):

1. **The installer** (`Rustify-Hardened-<version>-x64-setup.exe`) is the easy one. Per-user, no administrator rights, Start Menu and Desktop shortcuts. Start here.
2. **The portable zip** (`Rustify-Hardened-portable.zip`) extracts anywhere and runs `rustify.exe`. For when you want no install at all.

Rustify Hardened is **young**: it works, and it still has edges. [Say so](https://github.com/Rifky-AmongUs/Rustify-Hardened/issues) when you find one.

Sign in with your Spotify **email**: Spotify emails you a one-time code, or use **Log in with password** if your account has one set. Google, Apple, Facebook, and other third-party sign-in buttons do not work yet; third-party sign-in support is **coming soon**.

**Platforms**

- ✅ **Windows** · 10/11 x64. An installer and a portable zip. If SmartScreen stops the unsigned build: **More info** › **Run anyway**
- ❌ **macOS** · not supported. The shell is built on WebView2, which only exists on Windows, and its Widevine support is what lets the Spotify Web Player play protected audio.
- ❌ **Linux** · not supported, for the same reason. The usual Linux webview (WebKitGTK) has no Widevine, so the web player would load but not play.
- ❌ **Android / iOS** · not supported. Spotify's own app is the way there.

✅ Supported · ❌ Not supported

**System requirements:** Windows 10/11 x64 and the WebView2 Evergreen Runtime, already present on most systems.

**[Security policy](SECURITY.md)**: why the Windows builds are not signed yet, what the app sends over the network (nothing of its own), and how to verify a release yourself:

```sh
gh attestation verify Rustify-Hardened-portable.zip --repo Rifky-AmongUs/Rustify-Hardened
```

## Performance

Measured on the maintainer's PC with **Rustify Hardened v0.3.2**, private working set across the whole process tree, uBlock Origin Lite active:

| Condition | RAM |
|---|---:|
| Playing, window open, Canvas animation running | **~295 MB** average, 314 MB peak |
| Playing, hidden in the tray, settled | **~90-135 MB** |
| Playing, hidden in the tray, track change | **~280 MB** briefly, then settles again |

Right after hiding, usage stays near the window-open figure for a while, then Windows trims the working set and it settles around 90-135 MB. That drop is Windows reclaiming pages, not the app freeing its heap.

**Why it jumps when the track changes:** a new track is the busiest moment for the web player. Spotify loads the next song's audio, artwork, Canvas animation, lyrics and queue state, and redraws the Now Playing panel, all at once. Pages Windows had trimmed get faulted back in, so usage briefly returns to roughly 280 MB, spiking higher, up to about 415 MB in our testing, before settling again. That sawtooth is normal for a web player in a WebView; what would worry us is a number that only climbs and never comes back down, and we did not see that.

For comparison, upstream measured Spotify Desktop at **773.4 MB** and Spotify in Edge at **732.7 MB** playing peak on a Windows 11 x64 machine ([v0.2.0 Certification Report](docs/CERTIFICATION_0.2.0.md), [Performance Research](docs/PERFORMANCE_RESEARCH.md), kept from upstream with attribution). Different machine and method, so read it as an order of magnitude, not a lab result.

## Content filtering limitations

- Filtering does not guarantee a completely ad-free experience. An audio ad slot may still pass as a few seconds of silence while its audio is blocked.
- WebView2 does not expose uBlock Origin Lite's popup, dashboard, or per-site settings interface.
- The bundled extension does not update independently. Updates arrive with new Rustify Hardened releases.
- Content filtering changes network request behaviour. Spotify account and service policies still apply.

## FAQ

**Is this an official Spotify application?**
No. Unofficial and not affiliated with Spotify AB.

**Does it work with Spotify Free?**
Yes, because playback is Spotify's official web player.

**Why can't I sign in with Google?**
Navigation is restricted to Spotify domains and popups are denied, so third-party sign-in cannot complete yet. Use your email with the one-time code Spotify sends you, or your password if you have one set, for now; third-party sign-in support is coming soon.

**Does it collect my data?**
No telemetry or analytics. Spotify still processes your account and listening as usual, including things like Spotify Wrapped.

**Will it work on macOS or Linux?**
No. Windows 10/11 x64 only, because WebView2 provides the Widevine support the web player needs.

**Automatic updates?**
No. New versions are published on GitHub Releases.

**Can I use Spicetify with it?**
No. Spicetify modifies the Spotify desktop app; this hosts the web player.

## Build from source

You need the Rust toolchain, Windows 10/11 x64, the WebView2 Evergreen Runtime, and NSIS 3 or later for the installer.

```powershell
.\app\installer\fetch-ublock.ps1   # fetch + hash-verify the pinned uBOL payload
cd app
cargo build --release --features ublock --locked
```

Place the payload next to the executable as `extensions\ublock`. It loads only from there, and only when its manifest version matches the pinned version exactly.

Installer: `.\app\installer\build.ps1` (add `-SkipBuild -SkipUblockFetch` to package an existing build and payload).

## How to Contribute

> [!IMPORTANT]
> The best way to contribute is to grab a build from the [Releases](https://github.com/Rifky-AmongUs/Rustify-Hardened/releases) page and use it: find where it breaks, and say where it could be better.
>
> Ready to write code? [CONTRIBUTING.md](./CONTRIBUTING.md) covers setup and the checks to run. Security reports go through GitHub private vulnerability reporting, as described in [SECURITY.md](SECURITY.md).

## Contributors

<a href="https://github.com/Rifky-AmongUs/Rustify-Hardened/graphs/contributors">
  <img alt="Contributors" src="https://contrib.rocks/image?repo=Rifky-AmongUs/Rustify-Hardened">
</a>

All credit for the original application goes to [new-Sinote](https://github.com/new-Sinote/Rustify) and its contributors.

## Licence

- Rustify Hardened is free software under the [MIT License](LICENSE), with the upstream copyright notice preserved.
- The bundled uBlock Origin Lite is a separate GPL-3.0 project; its license and source information ship inside every release package.

**Unofficial project, not affiliated with Spotify AB.**
