// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 EON contributors

//! Servo, set up the way madde 50 asks.

use std::path::Path;

use eon_browser_core::fingerprint::{self, Platform};
use servo::{EventLoopWaker, Opts, Preferences, ServoBuilder};

/// The engine's own token in the user agent (madde 50f: honest about the engine).
pub const ENGINE_TOKEN: &str = "Servo/0.8.0";

/// A builder for the engine. A private window keeps cookies and storage in memory only;
/// otherwise they live in `data/engine`. The user agent names Servo and keeps Firefox
/// ESR's compatibility tokens (madde 50f, amended 28 November).
/// `proxy` is the route process's address (madde 50k): every connection goes through it.
pub fn builder(
    private: bool,
    data: &Path,
    proxy: Option<&str>,
    waker: Box<dyn EventLoopWaker>,
) -> ServoBuilder {
    let mut opts = Opts::default();
    if private {
        opts.temporary_storage = true;
        opts.config_dir = None;
    } else {
        opts.config_dir = Some(data.join("engine"));
    }
    let prefs = Preferences {
        // `EON_BROWSER_UA` replaces it for diagnosis only (`--probe-signin`).
        user_agent: std::env::var("EON_BROWSER_UA")
            .ok()
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| fingerprint::user_agent(Platform::current(), ENGINE_TOKEN)),
        // WebGPU stays off: attack surface and an unstudied fingerprinting surface.
        dom_webgpu_enabled: false,
        network_http_proxy_uri: proxy.unwrap_or_default().to_string(),
        network_https_proxy_uri: proxy.unwrap_or_default().to_string(),
        network_http_no_proxy: String::new(),
        ..Preferences::default()
    };
    ServoBuilder::default()
        .opts(opts)
        .preferences(prefs)
        .event_loop_waker(waker)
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
