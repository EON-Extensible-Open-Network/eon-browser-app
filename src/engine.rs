// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 EON contributors

//! Servo, set up the way madde 50 asks.

use std::path::{Path, PathBuf};

use eon_browser_core::fingerprint::{self, Platform};
use servo::{EventLoopWaker, Opts, PrefValue, Preferences, ServoBuilder};

/// The engine's own token in the user agent (madde 50f: honest about the engine).
pub const ENGINE_TOKEN: &str = "Servo/0.8.0";

/// A builder for the engine. A private window keeps cookies in memory and site storage in
/// a temporary folder removed when it closes; otherwise they live in `data/engine`. The user agent names Servo and keeps Firefox
/// ESR's compatibility tokens (madde 50f, amended 28 November).
/// `proxy` is the route process's address (madde 50k): every connection goes through it.
/// `webgl` off refuses every WebGL context: on a software (offscreen) context surfman
/// crashed the process opening a WebGL device for YouTube's front page (29 Nov 2026).
pub fn builder(
    private: bool,
    data: &Path,
    proxy: Option<&str>,
    waker: Box<dyn EventLoopWaker>,
    webgl: bool,
) -> ServoBuilder {
    let mut opts = Opts::default();
    if private {
        opts.temporary_storage = true;
        // Not `None`: Servo 0.8 then makes a temporary folder for site storage and lets
        // go of it at once (`let _ = temp_dir;` in a `move` closure moves nothing), so the
        // storage registry falls back to memory with an empty base path and IndexedDB
        // files land in `bottles\` in whatever folder the browser was started from —
        // found 29 Nov 2026, YouTube in a private session. A folder of our own, removed
        // when the browser closes (and at the next start, after a crash).
        opts.config_dir = Some(private_storage_dir());
    } else {
        opts.config_dir = Some(data.join("engine"));
    }
    let mut prefs = Preferences {
        // `EON_BROWSER_UA` replaces it for diagnosis only (`--probe-signin`).
        user_agent: user_agent(),
        // WebGPU stays off: attack surface and an unstudied fingerprinting surface.
        dom_webgpu_enabled: false,
        // Without WebGL a page gets `null` from `getContext("webgl")`, as on a computer
        // without a graphics driver; with it refused this way nothing reaches the WebGL thread.
        webgl_testing_context_creation_error: !webgl,
        // Servo's "experimental" features (partial implementations its book says to turn
        // on), the ones the most used sites stop without: YouTube, Instagram, WhatsApp and
        // Outlook threw `indexedDB is not defined` and stayed blank (29 Nov 2026). Left
        // off: anything that would need a permission prompt we do not have yet
        // (notifications, reading the clipboard, protocol handlers), the file-system
        // entries and sanitizer APIs, WebGL2 and WebGPU.
        dom_indexeddb_enabled: true,
        dom_intersection_observer_enabled: true,
        dom_fontface_enabled: true,
        layout_css_columns_enabled: true,
        layout_css_font_variations_enabled: true,
        dom_exec_command_enabled: true,
        dom_permissions_enabled: true,
        dom_storage_manager_api_enabled: true,
        dom_offscreen_canvas_enabled: true,
        network_http_proxy_uri: proxy.unwrap_or_default().to_string(),
        network_https_proxy_uri: proxy.unwrap_or_default().to_string(),
        network_http_no_proxy: String::new(),
        ..Preferences::default()
    };
    // Diagnosis only: `EON_BROWSER_PREFS="dom_serviceworker_enabled=true,…"` tries a
    // Servo preference on real sites without a rebuild (`--compat`). Booleans only.
    if let Ok(list) = std::env::var("EON_BROWSER_PREFS") {
        for item in list.split(',').filter(|i| !i.is_empty()) {
            if let Some((name, value)) = item.split_once('=') {
                prefs.set_value(name.trim(), PrefValue::Bool(value.trim() == "true"));
            }
        }
    }
    ServoBuilder::default()
        .opts(opts)
        .preferences(prefs)
        .event_loop_waker(waker)
}

/// The user agent every request sends, pages and downloads alike. `EON_BROWSER_UA`
/// replaces it for diagnosis only (`--probe-signin`).
pub fn user_agent() -> String {
    std::env::var("EON_BROWSER_UA")
        .ok()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| fingerprint::user_agent(Platform::current(), ENGINE_TOKEN))
}

/// This process's folder for a private session's site storage, in the system's temporary
/// folder. Folders that private sessions which have ended left behind go first.
pub fn private_storage_dir() -> PathBuf {
    let base = std::env::temp_dir();
    let mine = format!("eon-browser-private-{}", std::process::id());
    if let Ok(entries) = std::fs::read_dir(&base) {
        let mut system = sysinfo::System::new();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(pid) = name.strip_prefix("eon-browser-private-") else {
                continue;
            };
            let alive = pid
                .parse::<u32>()
                .is_ok_and(|p| system.process(sysinfo::Pid::from_u32(p)).is_some());
            if name != mine && !alive {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    let dir = base.join(mine);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Remove this process's private storage folder (the session is over).
pub fn remove_private_storage() {
    let dir = std::env::temp_dir().join(format!("eon-browser-private-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(dir);
}

/// Install the TLS crypto provider Servo's networking expects. Once per process.
pub fn install_crypto() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

#[cfg(test)]
mod tests {
    /// YouTube's front page sends more than hyper's default 16 KiB of HTTP/2 headers; the
    /// patched `servo-net` raises the limit (patches/README.md). A Servo upgrade that drops
    /// the patch without carrying the change upstream must fail here, not on YouTube.
    #[test]
    fn servo_net_accepts_large_http2_headers() {
        let manifest = include_str!("../Cargo.toml");
        let connector = include_str!("../patches/servo-net/connector.rs");
        assert!(manifest.contains("servo-net = { path = \"patches/servo-net\" }"));
        assert!(connector.contains(".http2_max_header_list_size(256 * 1024)"));
    }
}
