**EON Browser** is a web browser on Servo, the open engine written in Rust — not Chromium,
not a system webview. This is an **early alpha** (plan madde 50).

**What it does now**
- Ads and trackers blocked out of the box (EasyList, EasyPrivacy, uBlock Origin's lists and
  the EasyList cookie list, shipped inside the program): no request is made until you open a page.
- Tracking parameters removed from links (`utm_*`, `fbclid`, `gclid`, …) and redirect
  wrappers skipped, in every window. Every site opened over HTTPS; if a site has none, you
  choose to continue on HTTP for that site.
- No search engine chosen for you; no suggestions sent while you type; no telemetry, no AI.
- Tabs, history with search in the address bar, a private window (`Ctrl+Shift+N`).
- **Tor in the browser** (from v0.0.2): choose the route in the Route panel — direct, Tor (a
  circuit per site, renewed every ten minutes, New identity with `Ctrl+Shift+U`), Tor
  Browser's or the tor service's own proxy (from v0.0.3), or your own SOCKS5 or HTTP server.
  Tor hides your address from sites; it does not make you as hard to recognise as Tor
  Browser does.
- **Light and in your control** (from v0.0.3): unused tabs go to sleep; a memory limit,
  download and upload limits, and a live monitor of what the browser uses, read on your
  computer only.
- **A window you already know** (from v0.0.5): tabs on top with site icons, the menu `⋮` at
  the right (`Alt+F`), a short welcome the first time; vertical tabs if you prefer them.
- **YouTube opens** (from v0.0.5); its videos do not play yet (it needs Media Source
  Extensions, which the engine does not have yet).
- **Video and sound on Windows** (from v0.0.8): TikTok, Instagram Reels, MP4 and WebM in
  pages play. Linux and macOS next. Several pages that stayed blank (Google search, TikTok,
  Reddit, YouTube's front page) now show their content.
- **Google sign-in (Gmail and the rest) is accepted** (from v0.0.6): the browser names its
  engine honestly instead of claiming to be Firefox. Google may ask for a CAPTCHA the first
  time.
- **Bring your data over** (from v0.0.7): bookmarks and history from Chrome, Edge, Brave,
  Opera, Vivaldi, Yandex, Firefox, LibreWolf, Waterfox, Zen or Floorp, in one click (menu →
  *Import from another browser*). Passwords do not come over yet.

- **Extensions from other browsers** (from v0.0.2, first stage): install a Chrome `.crx`,
  a Firefox `.xpi` or a folder with `eon-browser --install-extension <file>`; it shows what
  the extension may do first. Blocking rules and page scripts and styles run; settings
  pages, pop-ups and background work come next.

**What it does not do yet — read before using it**
- **Not sandboxed on Windows.** Servo does not yet isolate pages from each other or from your
  computer the way Chrome and Firefox do. Do not use it for banking or anything sensitive yet.
- **No video or audio on Linux and macOS** yet; on Windows, no YouTube videos and no live
  streams (HLS) yet. No WebGL yet. **No DRM**, ever: Netflix and similar will not play.
- Some sites render wrongly or not at all; Servo is younger than the big engines.
- No permission prompts or sync yet. Downloads (from v0.0.10) are
  files Servo cannot show; a link the page marks `download` still opens as a page.

**Run it:** download the archive for your system, check it against `SHA256SUMS.txt`, and
keep every file of the archive in the same folder (on Windows the GStreamer libraries
beside `eon-browser.exe` play video and sound).
`eon-browser --selftest report.txt` checks what the browser promises, offscreen.

**Not signed yet:** Windows code signing is being arranged through SignPath Foundation. Until then Windows may warn: SmartScreen's "Windows protected your PC" (*More info* → *Run anyway*), or Defender flagging the file by a machine-learning guess such as `Wacatac!ml`. Check the file against `SHA256SUMS.txt` first. Smart App Control, if it is on, refuses unsigned downloads outright.
