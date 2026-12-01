<!--
SPDX-License-Identifier: GPL-3.0-or-later
SPDX-FileCopyrightText: 2026 EON contributors
-->

# EON Browser

A web browser on **Servo**, the open engine written in Rust — not Chromium, not a system
webview (plan madde 50). Blocking built in, no telemetry, no AI, and no request at all
until you open a page. Windows, Linux and macOS. **Early alpha.**

![EON Browser v0.0.5: tabs on top, the bar, the menu at the right](docs/window.png)

## What it does

- **Ads, trackers and cookie notices blocked** with EasyList, EasyPrivacy and uBlock
  Origin's lists, through Brave's `adblock` engine in
  [`eon-browser-core`](https://github.com/EON-Extensible-Open-Network/eon-browser-core).
  The lists ship inside each release, so the first start makes no request.
- **Clean links**: tracking parameters (`utm_*`, `fbclid`, `gclid`, …) removed and redirect
  wrappers (`google.com/url`, `l.facebook.com`) skipped — in every window, not only a
  "strict" mode.
- **HTTPS-only**: every site over HTTPS; if a site has none, you decide for that site.
- **No search engine chosen for you**, no suggestions sent while you type (history
  suggestions come from your own computer), Global Privacy Control sent, Firefox ESR's user
  agent so you are one of many.
- Tabs, history with full-text search in the address bar, a private window that writes
  nothing (`Ctrl+Shift+N`), the last session restored.
- **Bring your data over**: bookmarks (with folders) and history from Chrome, Edge, Brave,
  Opera, Vivaldi, Yandex, Firefox, LibreWolf, Waterfox, Zen and Floorp, every profile, in
  one click. Passwords not yet.
- **The route**: directly, **through Tor** (Arti, the Tor Project's Rust Tor, inside the
  browser: a circuit per site, renewed every ten minutes, New identity with
  `Ctrl+Shift+U`, `.onion` addresses), **through Tor's own proxy** (Tor Browser's
  `127.0.0.1:9150` or the tor service's `9050`), or through a SOCKS5 or HTTP server you
  bring. Tor hides your address; it does not make you as hard to recognise as Tor Browser
  does, and the Route panel says so.
- **Light on memory**: a tab you have not looked at for a while goes to sleep (its page is
  unloaded; one click brings it back), 15 minutes by default.
- **Limiters and a monitor**, as Opera GX has them: a memory limit (past it, the tabs used
  longest ago sleep first), download and upload limits for all connections, and a live
  monitor of the browser's memory, processor and network use — read on your computer,
  sent nowhere.
- **A window you already know**: tabs across the top with each site's icon, the address
  bar below them, the menu `⋮` at the right (`Alt+F`) with every action and its shortcut,
  a short welcome the first time. Vertical tabs are one menu item away; docked panels
  (Shield, Connection, Limiters, Monitor) narrow the page instead of covering it; a
  command bar (`Ctrl+K`) finds every action.

- **Extensions from Chrome, Edge, Opera and Firefox**, stage 1:
  `eon-browser --install-extension <file.crx | file.xpi | folder>` shows what the extension
  may do and installs it; its blocking rules (`declarativeNetRequest`) run in the shield,
  its content scripts and styles run in pages. The real uBlock Origin Lite runs 117,636 of
  its rules. Settings pages, pop-ups and background work come next
  ([the stages](https://github.com/EON-Extensible-Open-Network/eon-docs/blob/main/browser/extensions.md)).

## What it does not do yet

**Not sandboxed on Windows** (Servo does not yet isolate pages the way Chrome and Firefox
do) — not for banking yet. Video and sound work on Windows (GStreamer, since v0.0.8), not
yet on Linux and macOS; YouTube's videos and live streams (HLS) do not play yet; no WebGL;
**no DRM** ever. Some sites break. No permission prompts or sync yet; extensions are at their first stage. The roadmap
is [`eon-docs/browser/plan.md`](https://github.com/EON-Extensible-Open-Network/eon-docs/blob/main/browser/plan.md).

## How it is built

One Servo instance draws three views into the window: **the interface** (HTML/CSS/JS in
`src/ui/`, compiled into the program: sidebar, bar, panels), **the page**, in the place the
interface reports for it, and **the overlay** (suggestions, the command bar) above the page
while it is open. The interface talks to the browser only through
`https://ui.eon.invalid/cmd`, a host that never resolves; pages cannot reach it. The
browser's own pages live on `https://page.eon.invalid/` and their links act only when the
page asking is itself one of them, so no site can change a setting.

```
eon-browser [address]          the window: the last session, or the address
eon-browser --private          a private window: nothing written to disk
eon-browser --selftest <file>  the promises, checked offscreen with the real engine; no network
eon-browser --compat <folder>  diagnosis: the most used sites, opened offscreen through the
                               network (1 MB/s at most), with screenshots and a report
```

Data lives in `eon-browser-data/` beside the executable (`EON_BROWSER_DATA` overrides).

The route is a second program, `eon-browser-route`, beside the browser: a proxy on
`127.0.0.1` that answers only to a secret the browser gives it at start, and that exits
when the browser does. It is built separately (`cargo build -p eon-browser-route`):
Arti and Servo cannot share one feature-unified build (see `route/Cargo.toml`).

## Checks

`cargo test`, and `--selftest`: 59 checks through the real engine against pages the
browser serves itself — blocking, element hiding, link cleaning, HTTPS-only, the user agent,
GPC, keyboard (Turkish letters) and wheel input, the bar, the own pages, that a site
can neither reach the bar's bridge nor choose your search engine, the route through a
SOCKS5 proxy, sleeping tabs, the limiters, the monitor, the menu, the command bar and the
first-run welcome, and bookmarks brought over from another browser. Emptying the rules makes
six of them fail, as they should.

## Code signing policy

Windows releases are to carry **free code signing provided by
[SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org)**. The application is pending; until it is
accepted the files are unsigned, Windows may warn about them, and `SHA256SUMS.txt` in each
release is how to check a download.

- **Committers and reviewers:** [SadikArici42](https://github.com/SadikArici42), the
  maintainer. A change from anyone else is reviewed before it is merged.
- **Approvers:** [SadikArici42](https://github.com/SadikArici42) approves every signing
  request by hand.
- **What is signed:** only EON's own executables, built by this repository's `release`
  workflow on GitHub-hosted runners from a tagged commit. Third-party libraries shipped
  beside them are not signed by us.
- **Privacy:** this program will not transfer any information to other networked systems
  unless specifically requested by the user or the person installing or operating it. No
  telemetry, no analytics. It makes no request until you open a page; blocking lists are updated from their publishers only after you allow it.

## Licence

`GPL-3.0-or-later` with the EON Module ABI Exception. Servo and `adblock` are MPL-2.0.
Geist is OFL-1.1.
