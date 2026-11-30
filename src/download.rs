// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 EON contributors

//! Downloads (plan: `eon-docs/browser/plan.md`, "Downloads").
//!
//! Servo 0.8 does not download: a response it cannot show becomes its own "Unknown content
//! type" page. The browser notices that page and fetches the address itself, here: through
//! the route process's proxy, so a download goes the same way as the pages (direct, Tor,
//! the person's proxy) under the same speed limits, with the site's cookies so signed-in
//! downloads work. HTTP/1.1 over a TLS stream of its own; the file is written beside its
//! final name as `.part` and renamed when complete, and an existing file is never replaced.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use url::Url;

/// Where a download stands.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Running,
    Done,
    Failed(String),
    Cancelled,
}

/// One download, as the Downloads page shows it.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: u64,
    pub url: String,
    pub name: String,
    pub path: Option<PathBuf>,
    pub received: u64,
    pub total: Option<u64>,
    pub started: Instant,
    pub state: State,
}

/// How a download reaches the network: through the route process's proxy (its address
/// and the `Proxy-Authorization` it demands), or directly when there is none.
#[derive(Clone)]
pub struct Way {
    pub proxy: Option<(String, String)>,
    pub user_agent: String,
}

#[derive(Default)]
pub struct Downloads {
    items: Arc<Mutex<Vec<Item>>>,
    cancelled: Arc<Mutex<HashSet<u64>>>,
    next: AtomicU64,
}

impl Downloads {
    pub fn list(&self) -> Vec<Item> {
        self.items.lock().map(|l| l.clone()).unwrap_or_default()
    }

    pub fn get(&self, id: u64) -> Option<Item> {
        self.list().into_iter().find(|i| i.id == id)
    }

    pub fn cancel(&self, id: u64) {
        if let Ok(mut c) = self.cancelled.lock() {
            c.insert(id);
        }
    }

    /// Start fetching `url` into `dir` on a thread of its own; `changed` is called when
    /// its progress or state changes (at most a few times a second). Returns its id.
    pub fn start(
        &self,
        url: Url,
        cookie: String,
        way: Way,
        dir: PathBuf,
        changed: Arc<dyn Fn() + Send + Sync>,
    ) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let item = Item {
            id,
            url: url.to_string(),
            name: name_from_url(&url),
            path: None,
            received: 0,
            total: None,
            started: Instant::now(),
            state: State::Running,
        };
        if let Ok(mut l) = self.items.lock() {
            l.insert(0, item);
        }
        let items = self.items.clone();
        let cancelled = self.cancelled.clone();
        let _ = std::thread::Builder::new()
            .name(format!("download {id}"))
            .spawn(move || {
                let update = |f: &dyn Fn(&mut Item)| {
                    if let Ok(mut l) = items.lock() {
                        if let Some(i) = l.iter_mut().find(|i| i.id == id) {
                            f(i);
                        }
                    }
                    changed();
                };
                let stop = || cancelled.lock().is_ok_and(|c| c.contains(&id));
                let result = fetch(&url, &cookie, &way, &dir, &update, &stop);
                update(&|i| {
                    i.state = match &result {
                        Ok(()) if i.state == State::Running => State::Done,
                        Ok(()) => i.state.clone(),
                        Err(e) if stop() => {
                            let _ = e;
                            State::Cancelled
                        }
                        Err(e) => State::Failed(e.clone()),
                    };
                });
            });
        id
    }
}

/// The person's Downloads folder (`EON_BROWSER_DOWNLOADS` overrides, for the self-test).
pub fn folder() -> PathBuf {
    if let Some(d) = std::env::var_os("EON_BROWSER_DOWNLOADS") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map_or_else(std::env::temp_dir, PathBuf::from);
    home.join("Downloads")
}

/// How a download thread reports: a change to apply to its `Item`.
type Update<'a> = dyn Fn(&dyn Fn(&mut Item)) + 'a;

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

fn connect(url: &Url, way: &Way) -> Result<Box<dyn Stream>, String> {
    let host = url.host_str().ok_or("no host")?.to_string();
    let port = url.port_or_known_default().ok_or("no port")?;
    let target = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let tcp = if let Some((proxy, auth)) = &way.proxy {
        let mut s = TcpStream::connect(proxy).map_err(|e| format!("route: {e}"))?;
        s.set_read_timeout(Some(Duration::from_secs(60))).ok();
        write!(
            s,
            "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\nProxy-Authorization: {auth}\r\n\r\n"
        )
        .map_err(|e| e.to_string())?;
        let head = read_head(&mut s)?;
        let status = head.split_whitespace().nth(1).unwrap_or("");
        if status != "200" {
            return Err(format!("the route refused the connection ({status})"));
        }
        s
    } else {
        let s = TcpStream::connect(&target).map_err(|e| e.to_string())?;
        s.set_read_timeout(Some(Duration::from_secs(60))).ok();
        s
    };
    if url.scheme() == "http" {
        return Ok(Box::new(tcp));
    }
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host).map_err(|e| e.to_string())?;
    let conn = rustls::ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    Ok(Box::new(rustls::StreamOwned::new(conn, tcp)))
}

/// Read an HTTP head (status line and headers) byte by byte, up to the blank line.
fn read_head(s: &mut dyn Read) -> Result<String, String> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 64 * 1024 {
            return Err("response headers too long".into());
        }
        match s.read(&mut byte) {
            Ok(0) => return Err("connection closed".into()),
            Ok(_) => head.push(byte[0]),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn parse_head(head: &str) -> Result<Response, String> {
    let mut headers = [httparse::EMPTY_HEADER; 128];
    let mut r = httparse::Response::new(&mut headers);
    r.parse(head.as_bytes()).map_err(|e| e.to_string())?;
    Ok(Response {
        status: r.code.unwrap_or(0),
        headers: r
            .headers
            .iter()
            .map(|h| {
                (
                    h.name.to_string(),
                    String::from_utf8_lossy(h.value).into_owned(),
                )
            })
            .collect(),
    })
}

fn fetch(
    start: &Url,
    cookie: &str,
    way: &Way,
    dir: &Path,
    update: &Update<'_>,
    stop: &dyn Fn() -> bool,
) -> Result<(), String> {
    let mut url = start.clone();
    for _ in 0..10 {
        let mut s = connect(&url, way)?;
        let path = match url.query() {
            Some(q) => format!("{}?{q}", url.path()),
            None => url.path().to_string(),
        };
        let host = match url.port() {
            Some(p) => format!("{}:{p}", url.host_str().unwrap_or("")),
            None => url.host_str().unwrap_or("").to_string(),
        };
        let mut req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {}\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
            way.user_agent
        );
        // Cookies only for the address they were read for: a redirect elsewhere goes without.
        if !cookie.is_empty() && url.host_str() == start.host_str() {
            let _ = write!(req, "Cookie: {cookie}\r\n");
        }
        req.push_str("\r\n");
        s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
        let head = read_head(&mut s)?;
        let response = parse_head(&head)?;
        if (300..400).contains(&response.status) {
            let to = response
                .header("location")
                .ok_or("a redirect without a target")?;
            url = url.join(to).map_err(|e| e.to_string())?;
            continue;
        }
        if response.status != 200 {
            return Err(format!("the server answered {}", response.status));
        }
        let name = response
            .header("content-disposition")
            .and_then(name_from_disposition)
            .map(|n| clean_name(&n))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| name_from_url(&url));
        let total = response
            .header("content-length")
            .and_then(|v| v.trim().parse::<u64>().ok());
        let chunked = response
            .header("transfer-encoding")
            .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let target = unique(dir, &name);
        let part = target.with_file_name(format!(
            "{}.part",
            target
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("download")
        ));
        let shown = target
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or(&name)
            .to_string();
        update(&|i| {
            i.name.clone_from(&shown);
            i.total = total;
        });
        let mut file = File::create(&part).map_err(|e| e.to_string())?;
        let copied = if chunked {
            copy_chunked(BufReader::new(s), &mut file, update, stop)
        } else {
            copy_plain(s, &mut file, total, update, stop)
        };
        drop(file);
        match copied {
            Ok(n) if total.is_none_or(|t| t == n) => {
                std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
                let done = target.clone();
                update(&|i| {
                    i.path = Some(done.clone());
                    i.received = n;
                });
                return Ok(());
            }
            Ok(n) => {
                let _ = std::fs::remove_file(&part);
                return Err(format!("the connection ended after {n} bytes"));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                return Err(e);
            }
        }
    }
    Err("too many redirects".into())
}

fn progress(update: &Update<'_>, n: u64, last: &mut Instant) {
    if last.elapsed() >= Duration::from_millis(250) {
        *last = Instant::now();
        update(&|i| i.received = n);
    }
}

fn copy_plain(
    mut s: Box<dyn Stream>,
    out: &mut File,
    total: Option<u64>,
    update: &Update<'_>,
    stop: &dyn Fn() -> bool,
) -> Result<u64, String> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut n = 0u64;
    let mut last = Instant::now();
    loop {
        if stop() {
            return Err("cancelled".into());
        }
        if total.is_some_and(|t| n >= t) {
            return Ok(n);
        }
        match s.read(&mut buf) {
            Ok(0) => return Ok(n),
            Ok(k) => {
                out.write_all(&buf[..k]).map_err(|e| e.to_string())?;
                n += k as u64;
                progress(update, n, &mut last);
            }
            // A TLS peer that closes without close_notify, after everything was sent.
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && total.is_none() => {
                return Ok(n)
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn copy_chunked(
    mut s: BufReader<Box<dyn Stream>>,
    out: &mut File,
    update: &Update<'_>,
    stop: &dyn Fn() -> bool,
) -> Result<u64, String> {
    let mut n = 0u64;
    let mut last = Instant::now();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if stop() {
            return Err("cancelled".into());
        }
        let mut line = String::new();
        s.read_line(&mut line).map_err(|e| e.to_string())?;
        let size = u64::from_str_radix(line.trim().split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| "a malformed chunk".to_string())?;
        if size == 0 {
            return Ok(n);
        }
        let mut left = size;
        while left > 0 {
            let want = buf.len().min(usize::try_from(left).unwrap_or(buf.len()));
            let k = s.read(&mut buf[..want]).map_err(|e| e.to_string())?;
            if k == 0 {
                return Err("the connection ended inside a chunk".into());
            }
            out.write_all(&buf[..k]).map_err(|e| e.to_string())?;
            left -= k as u64;
            n += k as u64;
            progress(update, n, &mut last);
        }
        let mut crlf = String::new();
        s.read_line(&mut crlf).map_err(|e| e.to_string())?;
    }
}

/// The file name a `Content-Disposition` header gives: `filename*=UTF-8''…` first.
pub fn name_from_disposition(v: &str) -> Option<String> {
    let mut plain = None;
    for part in v.split(';').map(str::trim) {
        let Some((k, val)) = part.split_once('=') else {
            continue;
        };
        let k = k.trim().to_ascii_lowercase();
        let val = val.trim();
        if k == "filename*" {
            let encoded = val.split("''").nth(1).unwrap_or(val);
            let decoded = percent_decode(encoded);
            if !decoded.is_empty() {
                return Some(decoded);
            }
        } else if k == "filename" {
            plain = Some(val.trim_matches('"').to_string());
        }
    }
    plain
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The last segment of the address, decoded and cleaned, or `download`.
pub fn name_from_url(url: &Url) -> String {
    let last = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .map(percent_decode)
        .unwrap_or_default();
    let name = clean_name(&last);
    if name.is_empty() {
        "download".into()
    } else {
        name
    }
}

/// A name safe on every platform: no folders, no characters Windows refuses, no names
/// Windows reserves, no leading or trailing dots and spaces, at most 150 characters.
pub fn clean_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut out: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    out = out
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_string();
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        out.insert(0, '_');
    }
    out.chars().take(150).collect()
}

/// `dir/name`, or `dir/name (1).ext`, `(2)`… if taken (by a file or a `.part`).
fn unique(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    let taken = |p: &Path| {
        p.exists()
            || p.with_file_name(format!(
                "{}.part",
                p.file_name().and_then(|f| f.to_str()).unwrap_or("")
            ))
            .exists()
    };
    if !taken(&first) {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 1..10_000 {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if !taken(&p) {
            return p;
        }
    }
    dir.join(format!("{stem} ({}){ext}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_header_first_and_are_made_safe() {
        assert_eq!(
            name_from_disposition("attachment; filename=\"report.pdf\"").as_deref(),
            Some("report.pdf")
        );
        assert_eq!(
            name_from_disposition(
                "attachment; filename=\"x.zip\"; filename*=UTF-8''%C3%B6zet%20v2.zip"
            )
            .as_deref(),
            Some("özet v2.zip")
        );
        assert_eq!(clean_name("..\\..\\Windows\\evil.exe"), "evil.exe");
        assert_eq!(clean_name("a<b>:c?.txt"), "a_b__c_.txt");
        assert_eq!(clean_name("CON.txt"), "_CON.txt");
        assert_eq!(clean_name(" .hidden. "), "hidden");
        let url = Url::parse("https://example.com/files/My%20File.zip?x=1")
            .unwrap_or_else(|_| unreachable!());
        assert_eq!(name_from_url(&url), "My File.zip");
        let bare = Url::parse("https://example.com/").unwrap_or_else(|_| unreachable!());
        assert_eq!(name_from_url(&bare), "download");
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("eon-dl-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|_| unreachable!());
        assert_eq!(unique(&dir, "a.zip"), dir.join("a.zip"));
        std::fs::write(dir.join("a.zip"), b"x").unwrap_or_else(|_| unreachable!());
        assert_eq!(unique(&dir, "a.zip"), dir.join("a (1).zip"));
        std::fs::write(dir.join("a (1).zip.part"), b"x").unwrap_or_else(|_| unreachable!());
        assert_eq!(unique(&dir, "a.zip"), dir.join("a (2).zip"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
