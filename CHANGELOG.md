<!--
SPDX-License-Identifier: GPL-3.0-or-later
SPDX-FileCopyrightText: 2026 EON contributors
-->

# Changelog

## v0.0.11 — 1 December 2026

**Windows signing prepared:** the release workflow signs `eon-browser.exe` and
`eon-browser-route.exe` through SignPath Foundation before the archive is made, once the
application is accepted; until then they ship unsigned (eon-docs `docs/signpath.md`).

**Windows: version information and a manifest** in `eon-browser.exe` and
`eon-browser-route.exe` (product, publisher, description, version; `asInvoker`, Windows
10/11, DPI awareness, long paths). Without them an unsigned program is judged far more
harshly by SmartScreen and Defender's machine learning. Defender's own scan of v0.0.10
finds nothing; what remains needs a code-signing certificate
(`eon-docs/docs/windows-warnings.md`).

**Drop-downs, right-click menus and page dialogs work.** Servo asks the browser to draw
these; EON Browser did not, so a `<select>` never opened (forms on e-Devlet, Sahibinden,
any sign-up page), right-click did nothing, and `alert`/`confirm`/`prompt` went
unanswered. They are now drawn in the overlay above the page: a drop-down's options under
it (groups, disabled options, the current choice marked; arrows, Enter, Esc), the
right-click menu Servo offers (copy, open in a new tab, back, reload…), and dialogs that
always say which site is asking ("site.example says"), so a page cannot pass its question
off as the browser's. Two self-test checks click a real drop-down and answer a real
`confirm()` (63 checks).

**Uploading files works.** A page's "Choose file" opens the system's own file dialog
(Windows' common dialog, macOS's panel, the desktop portal on Linux), filtered to what the
page accepts, one file or several; the browser keeps drawing while it is open. A self-test
check clicks a file input and wants the chosen file in the page (64 checks). One new
dependency, `rfd` (MIT), justified in `Cargo.toml`.

**Not yet:** the colour picker (a page keeps its current colour).

**A bookmarks bar** under the address bar, as in Chrome, Edge and Firefox: the bookmarks
and folders at the top level, in order; a bookmark opens in the tab, a folder opens the
bookmarks page. It appears once there is a bookmark; `Ctrl+Shift+B` (or the menu, or the
command bar) hides or shows it, remembered. The page moves down to make room. A
self-test check bookmarks a page and wants it on the bar (61 checks) — and two layout
checks caught a first version whose empty bar still took a row.

## v0.0.10 — 30 November 2026

**Downloads.** Servo 0.8 does not download: a file it cannot show became a page reading
"Unknown content type". EON Browser now notices that page, puts the tab back where it
was, and fetches the file itself — the same way as pages (directly, over Tor or through
your proxy) and under the speed limits you set, with the site's cookies so signed-in
downloads work — into your Downloads folder, under the name the server gives (cleaned:
no folders, no characters Windows refuses), never replacing a file that is there. The
Downloads page (`Ctrl+J`, or the menu) shows progress and speed, and opens a file or its
folder. Measured: GitHub's ZIP of a repository arrives byte for byte as a direct download.
A self-test check serves a 200 KB file as an attachment on 127.0.0.1 and wants exactly
that file, under that name (60 checks).

Not yet: a link the page marks `download`, or a file sent as an attachment that Servo
*can* show (an image, a text file), opens as a page; that needs a change inside Servo.

## v0.0.9 — 30 November 2026

**WhatsApp Web opens.** Its server sent "WhatsApp works with Mozilla Firefox 115 and
newer — update Firefox" to EON Browser's user agent: it wants Firefox's frozen
`Gecko/20100101` token, with `Firefox/…` last. The user agent is now
`… rv:153.0) Servo/0.8.0 Gecko/20100101 Firefox/153.0` — still naming the engine — and
WhatsApp shows its sign-in page; Google's sign-in still accepts it (4 of 4 tries with a
made-up address). Found by reading WhatsApp's own code after the probe showed every
web feature it tests was there (madde 50f amended).

**Sites may keep their data from eviction** (`navigator.storage.persist()`): granted, the
only permission granted without a prompt. It tells the site nothing and Chrome grants it
the same way; WhatsApp Web logged itself out when it was refused. Everything else —
camera, microphone, location, notifications — is still refused until the prompt exists.

**Not yet:** WhatsApp Web's QR code. It shows its sign-in page but never opens its
WebSocket; its first error points at an API Servo does not have yet (`caches`).

Diagnosis: `--compat` takes `EON_COMPAT_EVAL` / `EON_COMPAT_AFTER` (a question of one's
own for each page, and its answer three seconds later), and `EON_BROWSER_PREFS` tries a
Servo preference on real sites without a rebuild.

## v0.0.8 — 29 November 2026

**Video and sound, and the sites people use most** (the owner: Reels did not play, YouTube
and search had problems; "start with what people use most"). Priorities come from
Similarweb and Semrush 2026 for the world and Turkey: search, video, mail, social,
assistants, shopping, the state. A new offscreen diagnosis, `--compat <folder>`, opens 27
of those sites through the real network (at most 1 MB/s), presses play where there is a
video, and writes a screenshot, what the page shows, whether time moves in its videos and
its console errors. Before and after, measured with it:

- **Video and audio on Windows** through GStreamer 1.26.11 (Servo's media back end). Its
  libraries ship beside the executable (about 48 MB unpacked: Servo's 36 plugins and the
  47 libraries they use; `GSTREAMER.txt` says where their source is). MP4, WebM, Ogg; HLS
  is not there yet. Measured: **TikTok** plays, **Instagram Reels** decode and play,
  GitHub's 4K videos and a plain MP4 play. Linux and macOS get it once their packages can
  carry GStreamer too; a binary linked to it would not even start without it.
- **Pages that stayed blank now draw.** Servo leaves several web features off by default;
  the ones sites stop without are on: IndexedDB (`indexedDB is not defined` blanked
  TikTok, WhatsApp, Outlook and others), IntersectionObserver, FontFace, multicolumn
  layout, variable fonts, `execCommand` (mail editors), the Permissions and Storage APIs,
  OffscreenCanvas. Anything that would need a permission prompt we do not have yet
  (notifications, reading the clipboard) stays off. **Google search**, **TikTok**,
  **Reddit** (past its script check) and **YouTube's front page** now show their content.
  Sahibinden gets past its "one moment" page but lands on its sign-in page.
- **Instagram no longer stops the browser.** Its deep page structure overflowed the style
  threads' 512 KiB stacks ("StyleThread has overflowed its stack"); they get 4 MiB of
  address space now.

**A private window keeps site storage to itself.** With IndexedDB on, a private session
wrote YouTube's databases into `bottles\` in whatever folder the browser was started from:
Servo 0.8 lets go of its temporary storage folder as soon as it makes it. A private
session now has its own folder in the system's temporary folder, removed when the browser
closes (and at the next start after a crash). A self-test check writes to IndexedDB in a
private session and fails if anything lands outside that folder; it failed before the fix.
To report to Servo.

**The browser always exits.** After a long session (27 heavy sites, video playing) one of
Servo's threads never returned and the process outlived its window. Once the session is
saved, closing gives the engine five seconds, then ends the process.

**Not yet, said plainly:** YouTube's videos. YouTube streams through Media Source
Extensions, which Servo 0.8 does not have; the page now opens and shows the player instead
of "your browser cannot play this video", but the video does not start. That is the next
piece of work. Twitch (HLS) does not play either. WebGL stays off: offscreen it crashed the
process creating a device for YouTube's front page, so it waits until a real window has
run it.

## v0.0.7 — 28 November 2026

**Bring your data over** (the owner's request: everything in a person's old browser should
be able to come here). `eon:import` — also in the menu, the command bar, the bookmarks page
and the first-run welcome — lists every profile of Chrome, Edge, Brave, Opera, Opera GX,
Vivaldi, Yandex, Chromium (and Arc on macOS), Firefox, LibreWolf, Waterfox, Zen and Floorp
on this computer, by the names the person gave them. One click brings **bookmarks**, with
their folders, into a folder named after the browser, and **history**, with titles, visit
counts and dates; bringing them again adds nothing twice. The other browser's files are
copied before they are read and never changed.

**Not yet, and the page says so:** passwords and signed-in sessions. EON Browser has no
password store of its own yet, and Chrome and Edge on Windows lock theirs so only they can
read them.

The bookmarks page now shows folders (imported bookmarks live in them). The self-test has
58 checks: a Chrome profile laid out where Chrome keeps it on each platform is found, its
bookmark comes over in one click, and the bookmarks page shows it in its folder. On this
computer the core found Chrome, Edge and Firefox (31 bookmarks, 38,620 history pages).

## v0.0.6 — 28 November 2026

**Signing in to Google works again** (the owner could not reach their mail: "This browser
or app may not be secure"). The cause, measured rather than guessed: the user agent named
Firefox ESR and dropped Servo's token (madde 50f's first version), and Google's sign-in,
which looks at what the engine does, rejected a browser claiming to be another. A new
offscreen diagnosis, `--probe-signin`, loads Google's sign-in, types a made-up address and
reads the answer: with the borrowed user agent it was rejected 3 times in 4; with the
honest one, `… rv:153.0) Servo/0.8.0 Firefox/153.0` (what Servo itself sends), never —
Google went on to its usual CAPTCHA, which a person solves. The user agent is now the
honest one (madde 50f amended). Servo was recognisable from its behaviour anyway, so the
disguise had fooled header checks only.

`RUST_LOG` and the probe are for diagnosis; `EON_BROWSER_UA` replaces the user agent for
the probe only.

## v0.0.5 — 28 November 2026

**Familiar first** (the owner's request: easy to get used to). Someone coming from
Chrome, Edge or Firefox now finds things where they expect them:
- tabs across the top, with each site's icon, and `+` after the last tab;
- the menu `⋮` at the right end of the bar (`Alt+F`), with every action and its shortcut,
  replacing the v0.0.3 sidebar's tool list;
- *Connection* instead of *Route*;
- a welcome on the first new tab page saying where things are, which **Got it** hides
  for good.

Vertical tabs are one menu item away. A stylesheet collision (the layout's `.page` rule
painted the own-page address icon white) is gone. The self-test has 54 checks (was 49):
the welcome and Got it, the site's icon in its tab, the menu under its button, a menu item
running.

**YouTube opens.** It failed with `client error (SendRequest)` because Servo's HTTP
client keeps hyper's default limit of 16 KiB for an HTTP/2 response's headers. YouTube's
front page sends more, so the `h2` crate reset the stream itself
(`REQUEST_HEADER_FIELDS_TOO_LARGE`). The limit is now 256 KiB, Chrome's value, set by a
one-line patch to Servo's `servo-net` (`patches/README.md`). A unit test fails if a Servo
upgrade drops the patch. Video still does not play: that needs the GStreamer back end.

Also: `RUST_LOG` (for example `RUST_LOG=net=debug,h2=debug`) now turns on Servo's log on
stderr. Nothing is logged without it. That log is how this cause was found; the earlier
guess (HTTP/2 in general) was not specific enough to fix.

## v0.0.4 — 28 November 2026

**v0.0.3 could not open any page over Tor**, and this release fixes it. The route
process's new meter wrote each piece of a connection without flushing it. A TCP stream
sends on write, so the direct and proxy routes worked and the self-test passed. Arti's
Tor stream holds bytes until it is flushed, so nothing reached the site and pages failed
with `client error (Connect)`. Every write is now flushed. A unit test relays through a
stream that, like Arti's, passes nothing on until flushed; that test fails without the
fix. Found by checking the published v0.0.3 file in the window on check.torproject.org,
the check that now passes.

## v0.0.3 — 28 November 2026

The owner's request: the key features of other browsers, in a window made with the design
system (eon-docs `browser/design.md`, madde 50l).

- **A new window.** Tabs in a sidebar (narrow, or across the top), one bar, and docked
  panels — Shield, Route, Limiters, Monitor — that narrow the page rather than cover it.
  Suggestions and the new **command bar (`Ctrl+K`)** are drawn by a third view above the
  page, so the page never reflows for them. Keyboard first, visible focus, numbers written
  out rather than shown by colour alone.
- **Sleeping tabs** (Firefox, Edge): a background tab unused for 15 minutes (or what you
  set) is unloaded; its address and title stay, and a click brings it back where it was.
- **Limiters and a monitor** (Opera GX): a memory limit that puts the least recently used
  tabs to sleep, download and upload limits applied in the route process to every
  connection, and a live monitor of memory, processor and network use, read every two
  seconds on this computer and sent nowhere.
- **Tor's own proxy and SOCKS5 servers**: besides Tor built in (Arti), the route can go
  through Tor Browser's `127.0.0.1:9150`, the tor service's `9050`, or any SOCKS5 or HTTP
  server. With SOCKS5 the site's name goes to the proxy, which looks it up (no DNS leak).
- The self-test has 49 checks (was 40): the page's place in the window, the SOCKS5 route
  against a local server, a tab put to sleep and woken, the monitor, the limiters, and the
  command bar running a command found by typing.

## v0.0.2 — 27 November 2026

What v0.0.1 was meant to ship, with the two fixes its release found. **v0.0.1 was tagged
but never published**: its release stopped at the self-test on Linux and macOS, as it
should. Two timing assumptions, both exposed by a release build compiling its lists at
first start:

- at `HeadParsed`, `WebView::url` could still name the previous page, so a site's hiding
  rules were looked up for the wrong address; the document's own address (recorded from
  its main-frame request) is used, as blocking already did;
- the self-test waited a fixed 500 ms for the bar's first state; it now waits for it.

Also new: **history and bookmarks in the window** — `eon:history` (by day, searchable,
"forget the last hour / today / everything"), `eon:bookmarks`, a star in the bar and
`Ctrl+D`, `Ctrl+H`. The self-test has 40 checks.

## v0.0.1 — 27 November 2026 (tagged, not published)

**The route** (plan madde 50k): every connection goes through a small proxy of the
browser's own, in a process of its own (`eon-browser-route`, shipped beside the browser),
which sends it directly, **through Tor**, or through **a proxy server the person brings**.

- Tor runs through **Arti**, the Tor Project's Rust implementation: a circuit per site,
  renewed every ten minutes, and **New identity** (`Ctrl+Shift+U`, or the route page)
  drops every circuit and clears every cookie. `.onion` addresses open on the Tor route.
- The route page (`eon:route`, or the indicator in the bar) chooses; the choice is kept.
- Tor is not contacted until the person chooses it; the proxy answers only to a secret
  the browser gave it, so no other program can use it; the process exits with the
  browser.
- Measured on 27 November: Tor connects in 2–8 seconds on the owner's connection;
  check.torproject.org in EON Browser: "Congratulations. This browser is configured to
  use Tor."; the same site keeps its exit, another site gets another, New identity
  changes it.
- The self-test grows to 37 checks: the route (4), extensions (6), and that a release
  carries its lists.

**Other browsers' extensions, stage 1** (plan madde 50h): `--install-extension` takes a
Chrome CRX3, a Firefox XPI, a zip or an unpacked folder, says in sentences what the
extension may do, and installs it; `eon:extensions` turns it on, off or removes it. Its
`declarativeNetRequest` rules run in the shield; its content scripts and styles run in
matching pages with `chrome.runtime` and `chrome.i18n`; only its web-accessible files are
served, so sites cannot probe for it. Tried with the real **uBlock Origin Lite** from the
Chrome Web Store: 117,636 rules run, 1,147 not translated yet (redirects, header changes,
conditions not handled), and BBC News shows 21 trackers blocked by its rules alone.
Storage, messaging, background pages and pop-ups are stage 2.

**Fixed: the v0.0.0 Windows file carried no blocking lists** — the release script gave the
build a POSIX path it could not read. The build now stops when lists were asked for and
none were found, and the self-test checks a release carries them.

Found while building: **Arti and Servo cannot share one build** — Arti turns on
`derive_more`'s "full" feature, whose `PartialEq`/`Eq` derives shadow std's inside
webrender (`#[macro_use] extern crate derive_more`), and webrender stops compiling. Hence
the separate process, which is also the safer shape. And **YouTube's failure is inside
Servo's HTTP client**, not the network: curl through the same proxy gets 200.

## v0.0.0 — 26 November 2026

The first version (plan madde 50): Servo 0.8.0 in a window, the bar drawn by Servo itself,
tabs, history, the private window, and `eon-browser-core`'s policy on every request and
navigation. Lists shipped in the release. `--selftest` with 26 checks.

Found while building:

- **Servo links rusqlite 0.38**; the core moved to it, since two SQLite builds cannot link
  into one program.
- **Servo cannot start a script evaluation from inside another's callback** (a `RefCell`
  is borrowed twice). Follow-up scripts are queued and run on the next turn.
- **Inline `<svg><use>` is not drawn by Servo 0.8**; the bar's icons are SVG images.
- **Servo's default features leave out Web Crypto and Brotli streams**; they are on.
  Devtools are off. WebGL needs libclang to build ANGLE's shader translator, so it waits for
  v0.0.1 with video.
- **There is no `Accept-Language` preference and no way to add a request header** in
  Servo's embedding API, so the `Sec-GPC` header is not sent yet; the script-side
  `navigator.globalPrivacyControl` is.
