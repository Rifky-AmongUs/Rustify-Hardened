# Contributing

Rustify is a research project first. Changes are judged on whether they preserve the measured configuration, not only on whether they compile.

## Scope

Accepted:

- Native shell features: window chrome, tray behaviour, media keys, SMTC, single-instance, installer, updater.
- WebView2 lifecycle and memory policy work that leaves the default build's official player playback, DRM, and advertising path intact.
- Measurement harness improvements, portability fixes, and documentation.
- Build, packaging, accessibility, and reliability fixes.

Not accepted:

- Ad blocking, skipping, muting, request filtering, DNS/proxy filtering, or any change that alters ad delivery in the default build beyond the bundled, pinned uBlock Origin Lite (default-on; see `app/src/extensions.rs`). Audio-ad skipping/muting remains out of scope.
- DRM circumvention, audio extraction, re-streaming, or alternate audio sources.
- Credential or token extraction, session scraping, or undocumented Spotify APIs.
- General page injection, arbitrary extension loading, or modified Spotify clients outside the disclosed, pinned uBOL bundle. The default build ships exactly one scoped cosmetic stylesheet (hides the Premium upsell / download prompts in the nav bar, plus the Task-2 custom-caption drag surface and buttons on `open.spotify.com` only). Expanding that rule beyond its scoped selectors, injecting into playback/DRM paths, or touching ads/network traffic in the default build is out of scope.
- Security weakening, such as disabling site isolation or the GPU process, to win a benchmark.

Benchmark-only code (`bench/`, the `bench` feature: CDP port + `--url` for the soak harness) must stay clearly separated from the measured default build: debug-only, off in release, never shipped in the installer. The `ublock` feature is **default-on** and pinned (hash-verified payload, manifest-version checked at runtime; no CLI/env override) — it is part of the measured configuration, not an opt-in experiment. The `--hide-upsells` / `--custom-chrome` flags in `bench/wryhost` are historical bench-only examples.

## Before opening a pull request

1. Build the affected crate on Windows with the MSVC toolchain. The default shell is `app/Cargo.toml`; build it with `cargo build --release --target x86_64-pc-windows-msvc --manifest-path app/Cargo.toml` (uBOL is a default feature — no `--features ublock` needed). Release builds must keep CDP/DevTools off.
2. If the change touches the shell or the memory policy, run the relevant harness in `bench/measure/` and include before/after numbers.
3. Keep the measured build free of the benchmark-only flags unless the test is explicitly about them.
4. Update the relevant document in `docs/` if a measured claim changes.
5. Do not commit browser profiles, cookies, logs with track metadata, screenshots of a signed-in account, or build output. `.gitignore` covers the usual cases; check `git status` before committing.

## Reporting security issues

Do not open a public issue for a session leak, credential exposure, or a way to escape the navigation allowlist. Use GitHub's private security advisory flow for this repository instead.

## Licence

By contributing, you agree that your contribution is licensed under the repository's MIT licence.
