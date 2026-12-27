//! Pinned, hash-verified-at-install-time uBlock Origin Lite (MV3) loading.
//!
//! The ONLY loadable extension directory is `<exe_dir>\extensions\ublock`
//! and the ONLY acceptable manifest version is [`PINNED_UBLOCK_VERSION`]
//! (the zip SHA-256 pin is verified by the installer script at install
//! time; the runtime check here is the exact manifest-version match).
//! There is deliberately NO environment-variable or CLI-argument override
//! of the path and NO extension downloading of any kind.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use crate::logging::log;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use windows::core::Interface as _;

#[cfg(feature = "ublock")]
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Profile7, ICoreWebView2_13};
#[cfg(feature = "ublock")]
use webview2_com::ProfileAddBrowserExtensionCompletedHandler;
#[cfg(feature = "ublock")]
use windows::core::HSTRING;

/// Pinned uBlock Origin Lite manifest version (matches the installer pin
/// in `app/installer/fetch-ublock.ps1`).
pub const PINNED_UBLOCK_VERSION: &str = "2026.1124.1811";

/// Pinned uBlock Origin Lite zip SHA-256. Verified by the installer at
/// install time; kept here as the single source of truth for the pin.
#[allow(dead_code)] // Runtime check is the manifest version; hash pin is install-time.
pub const PINNED_UBLOCK_SHA256: &str =
    "b0472c07028ced638cc0ae7c57403dd95ad6cdfc7391a37f9fa7aaf6239dfc55";

/// The one and only loadable uBlock directory:
/// `<exe_dir>\extensions\ublock`, returned only if its `manifest.json`
/// exists as a file. No overrides of any kind.
pub fn pinned_ublock_path() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let dir = exe_dir.join("extensions").join("ublock");
    if dir.join("manifest.json").is_file() {
        Some(dir)
    } else {
        None
    }
}

/// Hand-parse the first `"version"` key in a manifest: find `"version"`,
/// then the following `:`, then the quoted string value, and return the
/// unquoted contents. `\"` and `\\` escapes inside the value are
/// unescaped; any other `\x` escape yields `x` (the backslash is dropped)
/// — manifests only ever carry a dotted-numeric version here, so this is
/// sufficient. Returns `None` if the key, colon, opening quote, or
/// closing quote is absent/malformed.
///
/// Limitation: this is a textual scan, not a JSON parser — it does not
/// track string context, so a `"version"` substring inside an earlier
/// string value could be mistaken for the key if it is followed by a
/// `: "..."` shape. It never panics on such input.
pub fn parse_manifest_version(manifest_text: &str) -> Option<String> {
    let key_at = manifest_text.find("\"version\"")?;
    let rest = &manifest_text[key_at + "\"version\"".len()..];
    let colon_at = rest.find(':')?;
    let rest = rest[colon_at + 1..].trim_start();
    let rest = rest.strip_prefix('"')?;

    let mut value = String::new();
    let mut chars = rest.chars();
    loop {
        match chars.next()? {
            '"' => return Some(value),
            '\\' => value.push(chars.next()?),
            c => value.push(c),
        }
    }
}

/// Verify that `path` is the pinned uBlock directory: its `manifest.json`
/// must exist, parse, and carry exactly [`PINNED_UBLOCK_VERSION`].
/// Returns the (unchanged) path on success.
pub fn verify_pinned_ublock(path: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let manifest_path = path.join("manifest.json");
    let text = fs::read_to_string(&manifest_path).map_err(|e| -> Box<dyn Error> {
        format!(
            "ublock manifest missing/unreadable at {}: {e}",
            manifest_path.display()
        )
        .into()
    })?;

    let Some(found) = parse_manifest_version(&text) else {
        return Err(format!(
            "ublock manifest at {} has no parseable \"version\" (missing)",
            path.display()
        )
        .into());
    };

    if found != PINNED_UBLOCK_VERSION {
        return Err(format!(
            "ublock manifest version mismatch at {}: found {found}, expected {PINNED_UBLOCK_VERSION}",
            path.display()
        )
        .into());
    }

    Ok(path.to_path_buf())
}

/// Install the pinned uBlock Origin Lite extension into `webview`'s
/// profile. Graceful by design: a missing directory or a pin mismatch is
/// logged and returns `Ok(())` so extension problems never break app
/// start; `Err` is propagated only for the WebView2 cast /
/// `AddBrowserExtension` calls themselves (the caller logs it).
#[cfg(feature = "ublock")]
pub fn install_pinned_ublock(webview: &ICoreWebView2) -> Result<(), windows::core::Error> {
    let Some(path) = pinned_ublock_path() else {
        log("ublock_ext=none");
        return Ok(());
    };
    log(format!("ublock_ext={}", path.display()));

    if let Err(e) = verify_pinned_ublock(&path) {
        log(format!(
            "ublock_pin_mismatch path={} error={e}",
            path.display()
        ));
        return Ok(());
    }

    let webview13 = webview.cast::<ICoreWebView2_13>()?;
    // SAFETY: `webview13` is a live WebView2 interface owned by the caller
    // on the UI/STA thread for the duration of this call; `Profile()` only
    // reads a vtable slot on that live interface.
    let profile = unsafe { webview13.Profile()? };
    let profile7 = profile.cast::<ICoreWebView2Profile7>()?;

    let handler =
        ProfileAddBrowserExtensionCompletedHandler::create(Box::new(|result, _extension| {
            match result {
                Ok(()) => log("ublock_install_ok"),
                Err(error) => log(format!(
                    "ublock_install_failed code={:#x} message={}",
                    error.code().0,
                    error.message()
                )),
            }
            Ok(())
        }));

    let path_hstring = HSTRING::from(path.as_os_str());
    // SAFETY: `profile7` is live on the caller's UI/STA thread; the local
    // `path_hstring` lives through this synchronous call, which copies the
    // path before returning; the handler closure only logs.
    unsafe { profile7.AddBrowserExtension(&path_hstring, &handler)? };

    log("ublock_install_requested");
    Ok(())
}

/// `ublock` feature disabled at build time: the pinned extension is not
/// installed and nothing is loaded.
#[cfg(not(feature = "ublock"))]
pub fn install_pinned_ublock(_webview: &ICoreWebView2) -> Result<(), windows::core::Error> {
    log("ublock_feature_disabled");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parse_normal_manifest() {
        let text =
            r#"{"manifest_version":3,"name":"uBlock Origin Lite","version":"2026.1124.1811"}"#;
        assert_eq!(
            parse_manifest_version(text).as_deref(),
            Some(PINNED_UBLOCK_VERSION)
        );
    }

    #[test]
    fn parse_extra_whitespace_and_newlines() {
        let text = "{\n  \"version\" \t:\n\t \"1.2.3\"\n}";
        assert_eq!(parse_manifest_version(text).as_deref(), Some("1.2.3"));
    }

    #[test]
    fn parse_missing_key_is_none() {
        assert_eq!(parse_manifest_version(r#"{"name":"x"}"#), None);
        assert_eq!(parse_manifest_version(""), None);
    }

    #[test]
    fn parse_malformed_no_closing_quote_is_none() {
        assert_eq!(parse_manifest_version(r#"{"version":"1.2.3"#), None);
        assert_eq!(parse_manifest_version(r#"{"version": "#), None);
        assert_eq!(parse_manifest_version(r#"{"version" "#), None);
    }

    #[test]
    fn parse_version_substring_in_earlier_string_does_not_crash() {
        // Documented limitation: textual scan finds the first `"version"`
        // even inside a string value. Here that occurrence is followed by
        // the real key's colon, so the real version still comes back;
        // the contract is only that this never panics.
        let text = r#"{"description":"see \"version\" below","version":"2026.1124.1811"}"#;
        assert_eq!(
            parse_manifest_version(text).as_deref(),
            Some(PINNED_UBLOCK_VERSION)
        );
    }

    fn temp_ext_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("rustify-ext-test-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp ext dir");
        dir
    }

    #[test]
    fn verify_pin_version_ok() {
        let dir = temp_ext_dir();
        fs::write(
            dir.join("manifest.json"),
            format!(r#"{{"version":"{PINNED_UBLOCK_VERSION}"}}"#),
        )
        .expect("write manifest");
        let result = verify_pinned_ublock(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(result.expect("pin version verifies"), dir);
    }

    #[test]
    fn verify_wrong_version_err() {
        let dir = temp_ext_dir();
        fs::write(dir.join("manifest.json"), r#"{"version":"0.0.0"}"#).expect("write manifest");
        let result = verify_pinned_ublock(&dir);
        let _ = fs::remove_dir_all(&dir);
        let err = result.expect_err("wrong version must fail");
        assert!(
            err.to_string().contains("0.0.0"),
            "error names found version: {err}"
        );
    }

    #[test]
    fn verify_missing_manifest_err() {
        let dir = temp_ext_dir();
        let result = verify_pinned_ublock(&dir);
        let _ = fs::remove_dir_all(&dir);
        let err = result.expect_err("missing manifest must fail");
        assert!(
            err.to_string().contains("missing"),
            "error says missing: {err}"
        );
    }
}
