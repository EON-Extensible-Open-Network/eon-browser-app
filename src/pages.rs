// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 EON contributors

//! EON Browser's own pages, served from `https://page.eon.invalid/` — a host that never
//! resolves, answered by the browser itself. They are plain pages: they can only link to
//! an *action* address (`/choose`, `/proceed`, `/allow-http`), and the browser acts on it
//! only when the page asking is itself one of these (see `Browser::request_navigation`),
//! so no site can change a setting by linking there.

use std::fmt::Write as _;

use eon_browser_core::search::SearchEngine;
use url::Url;

pub const HOST: &str = "page.eon.invalid";

/// The address of an own page.
pub fn url(path_and_query: &str) -> Url {
    Url::parse(&format!("https://{HOST}{path_and_query}"))
        .unwrap_or_else(|_| Url::parse("about:blank").unwrap_or_else(|_| unreachable!()))
}

/// Whether `path` is an action rather than a page.
pub fn is_action(path: &str) -> bool {
    matches!(
        path,
        "/choose"
            | "/proceed"
            | "/allow-http"
            | "/set-route"
            | "/new-identity"
            | "/ext-toggle"
            | "/ext-remove"
            | "/clear-history"
            | "/unbookmark"
            | "/welcomed"
            | "/do-import"
            | "/download-open"
            | "/download-folder"
            | "/download-cancel"
    )
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

const STYLE: &str = r#"
@font-face { font-family: "Geist"; src: url("/fonts/Geist-Variable.woff2") format("woff2"); font-weight: 100 900; }
:root { --ink:#15132b; --deck:#1f1c3d; --raise:#272350; --line:#2f2b58; --mist:#ece9fb; --haze:#a7a2cc;
        --dim:#7e78a8; --pulse:#a08bff; --current:#4fd8e8; --mint:#74e3ae; --amber:#ffc861; --coral:#ff7a7a; }
* { box-sizing: border-box; }
html { background: var(--ink); color: var(--mist); font: 15px/1.55 "Geist", system-ui, sans-serif; }
body { margin: 0; min-height: 100vh; display: flex; justify-content: center; }
main { width: min(680px, 100% - 48px); padding: 12vh 0 64px; }
h1 { font-size: 30px; line-height: 1.2; font-weight: 650; margin: 0 0 12px; letter-spacing: -0.01em; }
p { color: var(--haze); margin: 0 0 16px; }
a { color: var(--pulse); text-underline-offset: 3px; }
a:hover { color: var(--mist); }
kbd { font: 12px "Geist", sans-serif; color: var(--haze); padding: 1px 6px; border: 1px solid var(--line); border-radius: 6px; }
.mark { width: 44px; height: 44px; border-radius: 12px; margin-bottom: 28px;
        background: linear-gradient(135deg, var(--raise), var(--ink)); display: flex; align-items: center;
        justify-content: center; border: 1px solid var(--line); }
.mark i { display: block; width: 18px; height: 6px; border-radius: 3px; background: var(--current); }
.grid { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin: 28px 0; }
a.card { display: block; padding: 14px 16px; border-radius: 12px; background: var(--deck);
         border: 1px solid var(--line); color: var(--mist); text-decoration: none; }
a.card:hover { border-color: var(--pulse); }
a.card b { display: block; font-weight: 600; margin-bottom: 2px; }
a.card span { color: var(--dim); font-size: 13px; }
.actions { display: flex; gap: 10px; margin-top: 28px; flex-wrap: wrap; }
a.btn { padding: 9px 16px; border-radius: 10px; text-decoration: none; font-weight: 600;
        background: var(--pulse); color: var(--ink); }
a.btn.quiet { background: var(--deck); color: var(--mist); border: 1px solid var(--line); }
code { font: 13px ui-monospace, monospace; color: var(--current); word-break: break-all; }
ul.facts { list-style: none; padding: 0; margin: 24px 0; }
ul.facts li { padding: 10px 0; border-top: 1px solid var(--line); color: var(--haze); }
ul.facts li b { color: var(--mist); font-weight: 600; }
.warn h1 { color: var(--amber); }
.hello { background: var(--deck); border: 1px solid var(--line); border-radius: 16px; padding: 22px 22px 20px; margin-bottom: 40px; }
.hello h2 { margin: 0 0 14px; font-size: 18px; font-weight: 650; }
.hello .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 10px; margin-bottom: 16px; }
.hello .cards div { background: var(--ink); border-radius: 12px; padding: 12px 14px; }
.hello .cards b { display: block; margin-bottom: 4px; }
.hello .cards span { color: var(--haze); font-size: 13px; line-height: 1.5; }
"#;

fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>{STYLE}</style></head><body><main>{body}</main></body></html>",
        escape(title)
    )
}

const MARK: &str = "<div class=\"mark\"><i></i></div>";

/// Render the own page at `url`, or `None` if there is no such page.
pub fn render(
    url: &Url,
    engines: &[SearchEngine],
    chosen: Option<&str>,
    version: &str,
    welcomed: bool,
) -> Option<String> {
    let q = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default()
    };
    match url.path() {
        "/newtab" => Some(newtab(chosen, engines, welcomed)),
        "/welcome" => Some(welcome(engines, &q("q"))),
        "/blocked" => Some(blocked(&q("url"))),
        "/https-failed" => Some(https_failed(&q("url"))),
        "/about" => Some(about(version)),
        _ => None,
    }
}

/// The first-run welcome: where things are, for someone coming from another browser.
/// One click hides it for good; it never stands in the way.
const WELCOME: &str = "<section class=\"hello\" aria-label=\"Welcome\">\
<h2>Welcome to EON Browser</h2>\
<div class=\"cards\">\
<div><b>Where you expect it</b><span>Tabs along the top, the address bar below them, and \
everything else in the menu <kbd>⋮</kbd> at the right (<kbd>Alt F</kbd>).</span></div>\
<div><b>Ads and trackers blocked</b><span>The green shield beside the address counts what was \
stopped on the page you are on. Click it to see more, or to turn blocking off for a site.</span></div>\
<div><b>Tor in one click</b><span>Menu → <i>Connection</i> to hide your address from sites \
through Tor, Tor Browser's proxy, or a proxy of your own.</span></div>\
</div>\
<div class=\"actions\" style=\"margin-top:0\"><a class=\"btn\" href=\"/welcomed\">Got it</a>\
<a class=\"btn quiet\" href=\"/import\">Bring bookmarks and history from your old browser</a></div></section>";

fn newtab(chosen: Option<&str>, engines: &[SearchEngine], welcomed: bool) -> String {
    let engine = chosen
        .and_then(|id| engines.iter().find(|e| e.id == id))
        .map_or_else(
            || "<a href=\"/welcome\">Choose a search engine</a>".to_string(),
            |e| {
                format!(
                    "Searches go to <b>{}</b>. <a href=\"/welcome\">Change</a>",
                    escape(&e.name)
                )
            },
        );
    page(
        "New tab",
        &format!(
            "{hello}{MARK}<h1>New tab</h1><p>Type in the bar above to search or to go to an address. <kbd>Ctrl K</kbd> finds every command.</p>\
             <p>{engine}</p>\
             <ul class=\"facts\">\
             <li><b>Nothing is sent anywhere</b> until you open a page: no telemetry, no suggestions while you type.</li>\
             <li><b>Ads and trackers are blocked</b> by EasyList, EasyPrivacy and uBlock Origin's lists.</li>\
             <li><b>Tracking parameters are removed</b> from links, and every site is opened over HTTPS.</li>\
             </ul><p><a href=\"/about\">About EON Browser</a></p>",
            hello = if welcomed { "" } else { WELCOME },
        ),
    )
}

fn welcome(engines: &[SearchEngine], query: &str) -> String {
    let mut cards = String::new();
    for e in engines {
        let _ = write!(
            cards,
            "<a class=\"card\" href=\"/choose?engine={}&amp;q={}\"><b>{}</b><span>{}</span></a>",
            enc(&e.id),
            enc(query),
            escape(&e.name),
            escape(&e.about)
        );
    }
    page(
        "Choose a search engine",
        &format!(
            "{MARK}<h1>Choose a search engine</h1>\
             <p>EON Browser has no search deal with anyone, so it does not choose for you. \
             What you type is sent only to the engine you pick, and only when you press Enter.</p>\
             <div class=\"grid\">{cards}</div>\
             <p>You can change it from a new tab at any time. Typing <code>@w</code>, <code>@ddg</code> \
             or another engine's keyword before a search uses that engine once.</p>"
        ),
    )
}

fn blocked(target: &str) -> String {
    page(
        "Site blocked",
        &format!(
            "<div class=\"warn\">{MARK}<h1>A filter list marks this site as harmful</h1>\
             <p>uBlock Origin's badware list, or another list you have on, names <code>{}</code> \
             as a site that tricks or harms people.</p>\
             <div class=\"actions\"><a class=\"btn\" href=\"javascript:history.back()\">Go back</a>\
             <a class=\"btn quiet\" href=\"/proceed?url={}\">Open it anyway</a></div></div>",
            escape(target),
            enc(target)
        ),
    )
}

fn https_failed(target: &str) -> String {
    page(
        "No secure connection",
        &format!(
            "<div class=\"warn\">{MARK}<h1>This site does not offer a secure connection</h1>\
             <p>EON Browser opens every site over HTTPS. <code>{}</code> did not answer that way, \
             so what you send and receive there could be read or changed on the way.</p>\
             <div class=\"actions\"><a class=\"btn\" href=\"javascript:history.back()\">Go back</a>\
             <a class=\"btn quiet\" href=\"/allow-http?url={}\">Continue on HTTP for this site</a></div>\
             <p style=\"margin-top:20px\">Your choice is remembered for this site only.</p></div>",
            escape(target),
            enc(target)
        ),
    )
}

/// The route page (madde 50k).
pub fn route(status: Option<&crate::route_client::Status>) -> String {
    let Some(s) = status else {
        return page(
            "Route",
            &format!(
                "{MARK}<h1>Route</h1><p>The route program (<code>eon-browser-route</code>) is not \
                 beside EON Browser, so every connection goes directly. Put it back from the \
                 release to use Tor or a proxy server.</p>"
            ),
        );
    };
    let tor_line = match s.tor.as_str() {
        "connecting" => "Connecting to the Tor network…".to_string(),
        "ready" => "Connected to the Tor network.".to_string(),
        "failed" => format!(
            "Could not reach the Tor network: {}. Tor may be blocked on this connection; \
             bridges come in a later version.",
            escape(&s.detail)
        ),
        _ => "Not connected. Nothing is sent to the Tor network until you choose it.".to_string(),
    };
    let card = |kind: &str, title: &str, text: &str| {
        let on = if s.kind == kind {
            " style=\"border-color:var(--pulse)\""
        } else {
            ""
        };
        format!(
            "<a class=\"card\" href=\"/set-route?kind={kind}\"{on}><b>{title}{}</b><span>{text}</span></a>",
            if s.kind == kind { " — on" } else { "" }
        )
    };
    let identity = if s.kind == "tor" {
        "<div class=\"actions\"><a class=\"btn\" href=\"/new-identity\">New identity</a></div>\
         <p style=\"margin-top:12px\">New circuits for every site and every cookie cleared \
         (<code>Ctrl+Shift+U</code>). Each site already gets its own circuit, renewed every \
         ten minutes, so the address it sees keeps changing.</p>"
    } else {
        ""
    };
    page(
        "Route",
        &format!(
            "{MARK}<h1>Route</h1><p>How EON Browser reaches the web.</p>\
             <div class=\"grid\">{}{}</div>\
             <form action=\"/set-route\" method=\"get\" class=\"card\" style=\"display:block\">\
             <b>Your proxy server{}</b><span>An HTTP proxy you run or trust, \
             <code>http://host:port</code>.</span>\
             <input type=\"hidden\" name=\"kind\" value=\"proxy\">\
             <p><input name=\"address\" value=\"{}\" placeholder=\"http://host:port\" \
             style=\"width:100%;padding:8px;border-radius:8px;border:1px solid var(--line);\
             background:var(--ink);color:var(--mist)\"></p>\
             <button style=\"padding:8px 14px;border-radius:8px;border:0;background:var(--pulse);\
             color:var(--ink);font-weight:600\">Use this server</button></form>\
             <p><b>Tor:</b> {tor_line}</p>{identity}\
             <ul class=\"facts\"><li><b>What Tor does here:</b> sites see a Tor exit's address \
             instead of yours, and your network sees only that you use Tor.</li>\
             <li><b>What it does not do:</b> make you as hard to recognise as Tor Browser does. \
             Tor Browser makes every user look alike; EON Browser does not join that crowd. \
             For the strongest anonymity, use Tor Browser.</li></ul>",
            card(
                "direct",
                "Direct",
                "Straight to each site, as fast as your connection."
            ),
            card(
                "tor",
                "Tor",
                "Through three volunteer relays; a circuit per site, renewed every ten minutes."
            ),
            if s.kind == "proxy" { " — on" } else { "" },
            escape(&s.address)
        ),
    )
}

/// The day a Unix time falls on, as `YYYY-MM-DD` (UTC).
fn day(at: u64) -> String {
    let days = (at / 86_400) as i64;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn link_row(url: &str, title: Option<&str>, extra: &str) -> String {
    format!(
        "<li><a href=\"{}\" style=\"color:var(--mist);text-decoration:none\">{}</a>\
         <br><code style=\"color:var(--dim)\">{}</code>{extra}</li>",
        escape(url),
        escape(title.filter(|t| !t.is_empty()).unwrap_or(url)),
        escape(url)
    )
}

const SEARCH_FORM: &str = "<form action=\"/history\" method=\"get\"><input name=\"q\" \
    placeholder=\"Search your history\" style=\"width:100%;padding:10px;border-radius:10px;\
    border:1px solid var(--line);background:var(--deck);color:var(--mist);font:inherit\"></form>";

/// The history page: recent visits by day, kept only on this computer.
pub fn history(visits: &[eon_browser_core::profile::Visit], private: bool) -> String {
    let mut body = String::new();
    let mut current = String::new();
    for v in visits {
        let d = day(v.at);
        if d != current {
            if !current.is_empty() {
                body.push_str("</ul>");
            }
            let _ = write!(
                body,
                "<h2 style=\"font-size:15px;margin:28px 0 4px\">{d}</h2><ul class=\"facts\">"
            );
            current = d;
        }
        body.push_str(&link_row(&v.url, v.title.as_deref(), ""));
    }
    if !current.is_empty() {
        body.push_str("</ul>");
    }
    if visits.is_empty() {
        body = if private {
            "<p>A private window keeps no history.</p>".into()
        } else {
            "<p>No history yet.</p>".into()
        };
    }
    page(
        "History",
        &format!(
            "{MARK}<h1>History</h1><p>Kept only on this computer; nothing about it is sent \
             anywhere.</p>{SEARCH_FORM}\
             <div class=\"actions\"><a class=\"btn quiet\" href=\"/clear-history?since=hour\">Forget the last hour</a>\
             <a class=\"btn quiet\" href=\"/clear-history?since=today\">Forget today</a>\
             <a class=\"btn quiet\" href=\"/clear-history?since=all\">Forget everything</a></div>{body}"
        ),
    )
}

/// History search results.
pub fn history_search(q: &str, found: &[eon_browser_core::profile::Suggestion]) -> String {
    let rows = found.iter().fold(String::new(), |mut out, s| {
        out.push_str(&link_row(&s.url, s.title.as_deref(), ""));
        out
    });
    page(
        "History",
        &format!(
            "{MARK}<h1>History</h1>{SEARCH_FORM}<p style=\"margin-top:16px\">{} for <b>{}</b>. \
             <a href=\"/history\">All history</a></p><ul class=\"facts\">{rows}</ul>",
            if found.len() == 1 {
                "1 page".to_string()
            } else {
                format!("{} pages", found.len())
            },
            escape(q)
        ),
    )
}

/// The Downloads page: what was fetched, where it went, and what is still coming. It
/// reloads itself each second while something is running.
pub fn downloads(list: &[crate::download::Item], folder: &str) -> String {
    use crate::download::State;
    let running = list.iter().any(|i| i.state == State::Running);
    let rows = list.iter().fold(String::new(), |mut out, i| {
        let size = |n: u64| {
            if n >= 1 << 30 {
                format!("{:.1} GB", n as f64 / f64::from(1u32 << 30))
            } else if n >= 1 << 20 {
                format!("{:.1} MB", n as f64 / f64::from(1u32 << 20))
            } else {
                format!("{} KB", n.div_ceil(1024))
            }
        };
        let status = match &i.state {
            State::Running => {
                let secs = i.started.elapsed().as_secs_f64().max(0.5);
                let speed = size((i.received as f64 / secs) as u64);
                match i.total {
                    Some(t) if t > 0 => format!(
                        "{} of {} ({}%) · {speed}/s · <a href=\"/download-cancel?id={}\">Cancel</a>",
                        size(i.received),
                        size(t),
                        i.received * 100 / t,
                        i.id
                    ),
                    _ => format!(
                        "{} · {speed}/s · <a href=\"/download-cancel?id={}\">Cancel</a>",
                        size(i.received),
                        i.id
                    ),
                }
            }
            State::Done => format!(
                "{} · <a href=\"/download-open?id={id}\">Open</a> · <a href=\"/download-folder?id={id}\">Show in folder</a>",
                size(i.received),
                id = i.id
            ),
            State::Failed(e) => format!("Failed: {}", escape(e)),
            State::Cancelled => "Cancelled".to_string(),
        };
        let _ = write!(
            out,
            "<li><b>{}</b><br><span style=\"color:var(--dim);font-size:13px\">{}</span><br><span style=\"font-size:13px\">{status}</span></li>",
            escape(&i.name),
            escape(&i.url)
        );
        out
    });
    let body = if rows.is_empty() {
        "<p>Nothing downloaded yet in this session.</p>".to_string()
    } else {
        format!("<ul class=\"facts\">{rows}</ul>")
    };
    let refresh = if running {
        "<meta http-equiv=\"refresh\" content=\"1\">"
    } else {
        ""
    };
    page(
        "Downloads",
        &format!(
            "{refresh}{MARK}<h1>Downloads</h1><p style=\"color:var(--dim)\">Saved to {}. Downloads go the same way as pages — directly, over Tor or through your proxy — with the speed limits you set.</p>{body}",
            escape(folder)
        ),
    )
}

/// The bookmarks page.
/// The bookmarks, folders included: `list` is the tree walked in order, each with its depth.
pub fn bookmarks(list: &[(usize, eon_browser_core::profile::Bookmark)]) -> String {
    let rows = list.iter().fold(String::new(), |mut out, (depth, b)| {
        let indent = depth * 18;
        let remove = format!(
            " <a href=\"/unbookmark?id={}\" style=\"color:var(--dim);font-size:13px\">Remove</a>",
            b.id
        );
        match b.url.as_deref() {
            Some(url) => {
                {
                    let _ = write!(out, "<div style=\"margin-left:{indent}px\">");
                };
                out.push_str(&link_row(url, Some(&b.title), &remove));
                out.push_str("</div>");
            }
            None => {
                let _ = write!(
                    out,
                    "<li style=\"margin-left:{indent}px\"><b>{}</b>{remove}</li>",
                    escape(&b.title)
                );
            }
        }
        out
    });
    let body = if rows.is_empty() {
        "<p>No bookmarks yet. Press <code>Ctrl+D</code> or the star in the bar on any page.</p>"
            .to_string()
    } else {
        format!("<ul class=\"facts\">{rows}</ul>")
    };
    page(
        "Bookmarks",
        &format!(
            "{MARK}<h1>Bookmarks</h1><p><a href=\"/import\">Bring bookmarks and history from another browser</a></p>{body}"
        ),
    )
}

/// What another browser on this computer can bring over: one card per profile, and what
/// does not come over yet, said plainly.
pub fn import(found: &[(String, String)], done: Option<&str>) -> String {
    let banner = done.map_or_else(String::new, |d| {
        format!(
            "<p style=\"color:var(--mint);font-weight:600\">{}</p>",
            escape(d)
        )
    });
    let cards = found
        .iter()
        .enumerate()
        .fold(String::new(), |mut out, (i, (label, detail))| {
            { let _ = write!(out,
                "<div class=\"card\" style=\"margin-bottom:10px\"><b>{}</b><span>{}</span>\
                 <div class=\"actions\" style=\"margin-top:12px\">\
                 <a class=\"btn\" href=\"/do-import?i={i}&amp;bookmarks=1&amp;history=1\">Bookmarks and history</a>\
                 <a class=\"btn quiet\" href=\"/do-import?i={i}&amp;bookmarks=1\">Bookmarks only</a></div></div>",
                escape(label),
                escape(detail)
            ); };
            out
        });
    let body = if found.is_empty() {
        "<p>No other browser with bookmarks or history was found on this computer (Chrome, \
         Edge, Brave, Opera, Vivaldi, Yandex, Firefox, LibreWolf, Waterfox, Zen and Floorp are \
         looked for).</p>"
            .to_string()
    } else {
        cards
    };
    page(
        "Bring your data over",
        &format!(
            "{MARK}<h1>Bring your data over</h1><p>Bookmarks (with their folders) and history \
             from the browser you used before. Nothing is changed in that browser, and nothing \
             leaves this computer.</p>{banner}{body}\
             <ul class=\"facts\"><li><b>Passwords and signed-in sessions</b> do not come over \
             yet: EON Browser has no password store of its own yet, and Chrome and Edge on \
             Windows lock theirs so that only they can read them. Export your passwords from \
             the old browser to a password manager in the meantime.</li>\
             <li>If a browser is open, its newest history may be missing; closing it first helps.</li></ul>"
        ),
    )
}

/// The extensions page (madde 50h, stage 1).
pub fn extensions(list: &[crate::extensions::Installed]) -> String {
    let mut rows = String::new();
    for e in list {
        let perms = e.permissions.iter().fold(String::new(), |mut out, p| {
            let _ = write!(out, "<li>{}</li>", escape(p));
            out
        });
        let rules = if e.rules > 0 {
            format!(
                "<p>{} blocking rules run in the shield{}.</p>",
                e.rules,
                if e.rules_skipped > 0 {
                    format!("; {} could not be translated yet", e.rules_skipped)
                } else {
                    String::new()
                }
            )
        } else {
            String::new()
        };
        let _ = write!(
            rows,
            "<div class=\"card\" style=\"margin:12px 0\"><b>{} <span>{} · {}</span></b>\
             <span>{}</span><ul class=\"facts\">{perms}</ul>{rules}\
             <div class=\"actions\"><a class=\"btn{}\" href=\"/ext-toggle?id={}\">{}</a>\
             <a class=\"btn quiet\" href=\"/ext-remove?id={}\">Remove</a></div></div>",
            escape(&e.manifest.name),
            escape(&e.manifest.version),
            escape(&e.source),
            escape(&e.manifest.description),
            if e.enabled { " quiet" } else { "" },
            enc(&e.id),
            if e.enabled { "Turn off" } else { "Turn on" },
            enc(&e.id),
        );
    }
    if rows.is_empty() {
        rows = "<p>No extensions yet.</p>".into();
    }
    page(
        "Extensions",
        &format!(
            "{MARK}<h1>Extensions</h1><p>Extensions made for Chrome, Edge, Opera and Firefox, \
             running on EON Browser's own core. This is the first stage: their blocking rules \
             and the scripts and styles they add to pages. Settings pages, pop-ups and \
             background work come next.</p>{rows}\
             <ul class=\"facts\"><li><b>Install:</b> download the extension's file (<code>.crx</code> \
             from a Chrome store, <code>.xpi</code> from Firefox's), then run \
             <code>eon-browser --install-extension &lt;file&gt;</code>. What it may do is listed \
             here; an extension that can read every site can read every site.</li></ul>"
        ),
    )
}

fn about(version: &str) -> String {
    page(
        "About EON Browser",
        &format!(
            "{MARK}<h1>EON Browser {}</h1>\
             <p>A web browser on Servo, the open engine written in Rust. Free, open source, \
             <code>GPL-3.0-or-later</code>. Part of EON, an open ecosystem for everyone.</p>\
             <ul class=\"facts\">\
             <li><b>No telemetry.</b> Nothing about you or your browsing is collected, by EON or by anyone through EON.</li>\
             <li><b>No AI, no sponsored tiles, no affiliate links,</b> no search engine chosen for you.</li>\
             <li><b>An early alpha.</b> Some sites will not work yet. Video with DRM (Netflix and similar) never will.</li>\
             <li><b>Not yet sandboxed on Windows.</b> Servo does not isolate pages from each other or from your \
             computer the way Chrome and Firefox do. Prefer another browser for banking until it does.</li>\
             </ul>",
            escape(version)
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_escape_what_they_show() {
        let u = url("/blocked?url=%3Cscript%3Ealert(1)%3C%2Fscript%3E");
        let html = render(&u, &[], None, "0", false).unwrap_or_default();
        assert!(!html.contains("<script>alert"), "{html}");
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn the_welcome_shows_until_dismissed() {
        let first = render(&url("/newtab"), &[], None, "0", false).unwrap_or_default();
        let later = render(&url("/newtab"), &[], None, "0", true).unwrap_or_default();
        assert!(first.contains("Welcome to EON Browser") && first.contains("href=\"/welcomed\""));
        assert!(!later.contains("Welcome to EON Browser"));
        assert!(is_action("/welcomed"));
    }

    #[test]
    fn unknown_pages_and_actions() {
        assert!(render(&url("/nope"), &[], None, "0", false).is_none());
        assert!(is_action("/choose") && is_action("/allow-http") && !is_action("/welcome"));
    }

    #[test]
    fn days_from_unix_time() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_764_201_600), "2025-11-27");
        assert_eq!(day(1_709_164_800), "2024-02-29");
    }

    #[test]
    fn welcome_lists_every_engine() {
        let engines = eon_browser_core::search::catalogue();
        let html = render(&url("/welcome?q=rust"), &engines, None, "0", false).unwrap_or_default();
        for e in &engines {
            assert!(html.contains(&format!("engine={}", e.id)), "{}", e.id);
        }
        assert!(html.contains("q=rust"));
    }
}
