# Security policy

Rustify Hardened is a security-focused fork of
[new-Sinote/Rustify](https://github.com/new-Sinote/Rustify). It is an
unofficial project and is not affiliated with Spotify AB.

## Threat model, honestly

Any wrapper around a web player controls the WebView in which you type your
password. A malicious wrapper could, in principle, inject script into the
login page and steal your sign-in code, password, or session. That is true of every app
in this category, including this one. No amount of marketing changes it.

What this fork does about it:

- The full source is public and small enough to audit: a handful of Rust
  files under `app/src/`, on the raw `windows` crate and `webview2-com`
  since the upstream v0.4.0 rewrite this fork is based on.
- Releases are built by GitHub Actions from the tagged source, with a
  SHA256SUMS file and a build provenance attestation, so a downloaded
  binary can be checked against the source it claims to come from.
- No telemetry, no analytics, no update checks, and no network client in
  the app code. The only network traffic is the Spotify Web Player inside
  WebView2 and, for links you click, your default browser.
- Navigation inside the app is restricted to an allowlist: Spotify,
  Cloudflare challenge, and the Google/Apple/Facebook sign-in hosts.
  Links to other hosts are blocked, not handed to the shell. Only
  `https://spotify.com` and its subdomains may open in your default
  browser. Blocked navigations are logged by host only, never full URI.
- There is no remote debugging, no CDP port, and devtools are disabled.
  The benchmark harness that used CDP was removed from this fork.
- The bundled uBlock Origin Lite payload is pinned to one version. Its
  archive is fetched from the official uBlock Origin GitHub release at
  build time and verified against a SHA-256 hash before use, and the app
  refuses to load the extension if the bundled manifest version does not
  match the pinned version exactly. There is no command-line or
  environment override to load a different extension.
- Popups only navigate in place when the target host is allowlisted
  (that is how OAuth sign-in completes); other popups, downloads, and
  permission requests from the page are denied.
- Your Spotify session lives only in the local WebView2 profile under
  `%LOCALAPPDATA%\Rustify`, the same way a browser profile would. The
  uninstaller asks whether to delete it.

Known limits:

- The binary is not code-signed, so Windows SmartScreen will warn on first
  run. Verify the SHA-256 checksum and the provenance attestation before
  running a release, or build from source yourself.
- Content filtering may not remove every Spotify audio ad, and using any
  ad blocker with Spotify is subject to Spotify's terms. That risk is
  yours to judge.
- Dependencies are audited in CI with `cargo audit` and kept current with
  Dependabot, but a clean audit is not a guarantee.

## Reporting a vulnerability

Please report security issues privately through GitHub's private
vulnerability reporting on this repository (Security tab, "Report a
vulnerability"). Do not open a public issue for a vulnerability. Include
the version, what you observed, and steps to reproduce if you have them.
