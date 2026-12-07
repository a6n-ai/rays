//! Plain FTP: one passive-mode stream, resumed with REST. Nothing is encrypted, so a password crosses the network in the clear.

use super::{Env, STALL, Stop, Transfer, finish, or_cancel, with_job};
use crate::names;
use crate::types::Outcome;
use std::sync::atomic::Ordering;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::watch;

const ANONYMOUS_PASSWORD: &str = "anonymous@";

/// Whether `url` is an ftp link, judged the way the URL parser does (any letter case, leading spaces), not by its first characters.
pub fn is_ftp(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|link| link.scheme() == "ftp")
}

/// A server is not trusted to end its lines: one reply may hold this many lines of this length, so a hostile one cannot fill memory.
const MAX_LINE: u64 = 4096;
const MAX_LINES: usize = 100;

/// The Keychain account for a link's password. A bucket name cannot hold a colon, so this never collides with one.
pub fn account(url: &str) -> Option<String> {
    let link = reqwest::Url::parse(url).ok()?;
    let user = names::pct_decode(link.username());
    Some(format!("ftp:{user}@{}:{}", link.host_str()?, link.port_or_known_default()?))
}

/// The link without its password, and the password if it had one. The stored link must not hold the secret.
pub fn split_login(url: &str) -> (String, Option<String>) {
    let Ok(mut link) = reqwest::Url::parse(url) else { return (url.to_owned(), None) };
    let Some(password) = link.password().map(names::pct_decode) else { return (url.to_owned(), None) };
    let _ = link.set_password(None);
    (link.into(), Some(password))
}

struct Control {
    lines: BufReader<TcpStream>,
}

impl Control {
    /// A reply is one line "123 text", or "123-text" lines closed by a "123 text" line.
    async fn reply(&mut self) -> Result<(u16, String), Stop> {
        let mut text = String::new();
        let mut open: Option<u16> = None;
        for _ in 0..MAX_LINES {
            let mut line = String::new();
            let n = timed((&mut self.lines).take(MAX_LINE).read_line(&mut line)).await?.map_err(|e| Stop::Retry(format!("ftp: {e}")))?;
            if n == 0 {
                return Err(Stop::Retry("ftp: the server closed the connection".to_owned()));
            }
            if !line.ends_with('\n') && n as u64 >= MAX_LINE {
                return Err(Stop::Failed("The FTP server sent a line that is too long".to_owned()));
            }
            let line = line.trim_end();
            text.push_str(line);
            text.push('\n');
            let digits = line.get(..3).and_then(|d| d.parse::<u16>().ok());
            match (digits, line.as_bytes().get(3), open) {
                (Some(d), Some(b'-'), None) => open = Some(d),
                (Some(d), Some(b' ') | None, None) => return Ok((d, text)),
                (Some(d), Some(b' ') | None, Some(o)) if d == o => return Ok((d, text)),
                _ => {}
            }
        }
        Err(Stop::Failed("The FTP server sent too long a reply".to_owned()))
    }

    async fn command(&mut self, line: &str) -> Result<(u16, String), Stop> {
        // The path and login come from a link, so a line break in either would be a second command.
        if line.contains(['\r', '\n']) {
            return Err(Stop::Failed("This FTP link has a line break in it".to_owned()));
        }
        timed(self.lines.get_mut().write_all(format!("{line}\r\n").as_bytes())).await?.map_err(|e| Stop::Retry(format!("ftp: {e}")))?;
        self.reply().await
    }
}

async fn timed<T>(fut: impl Future<Output = T>) -> Result<T, Stop> {
    tokio::time::timeout(STALL, fut).await.map_err(|_| Stop::Retry("timeout: no answer from the FTP server".to_owned()))
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("").trim()
}

fn refused(what: &str, code: u16, text: &str) -> Stop {
    Stop::Failed(format!("FTP {what} refused ({code}): {}", first_line(text)))
}

/// The data port out of a 229 "(|||port|)" or 227 "(h1,h2,h3,h4,p1,p2)" reply.
fn data_port(code: u16, text: &str) -> Option<u16> {
    let inner = text.split_once('(')?.1.split_once(')')?.0;
    if code == 229 {
        inner.split('|').nth(3)?.parse().ok()
    } else {
        let n: Option<Vec<u8>> = inner.split(',').map(|p| p.trim().parse().ok()).collect();
        n.filter(|n| n.len() == 6).map(|n| u16::from(n[4]) * 256 + u16::from(n[5]))
    }
}

pub(super) async fn attempt(env: &Env, cancel: &mut watch::Receiver<bool>, received: &mut u64) -> Result<Outcome, Stop> {
    // FTP here opens its own connections, which a proxy would not carry; going direct would leak around it.
    if crate::proxy::is_set() {
        return Err(Stop::Failed("FTP doesn't go through a proxy, so Rays won't send it direct while one is set".to_owned()));
    }
    let (id, url, part) = with_job(&env.live, |j| (j.id, j.url.clone(), j.part_path.clone()));
    let link = reqwest::Url::parse(&url).map_err(|e| Stop::Failed(e.to_string()))?;
    let host = link.host_str().ok_or_else(|| Stop::Failed("This FTP link has no host".to_owned()))?.to_owned();
    let port = link.port_or_known_default().unwrap_or(21);
    let user = if link.username().is_empty() { "anonymous".to_owned() } else { names::pct_decode(link.username()) };
    let password = env.ftp_password.clone().unwrap_or_else(|| ANONYMOUS_PASSWORD.to_owned());
    // One leading slash is the login folder, as curl and browsers read it; %2F at the start would mean the root.
    let path = names::pct_decode(link.path().strip_prefix('/').unwrap_or(link.path()));
    let have = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);

    let socket = or_cancel(cancel, timed(TcpStream::connect((host.as_str(), port)))).await???;
    let peer = socket.peer_addr().map_err(|e| Stop::Retry(format!("ftp: {e}")))?.ip();
    let mut control = Control { lines: BufReader::new(socket) };

    let (code, text) = or_cancel(cancel, control.reply()).await??;
    if code != 220 {
        return Err(refused("greeting", code, &text));
    }
    let (code, text) = or_cancel(cancel, control.command(&format!("USER {user}"))).await??;
    match code {
        230 => {}
        331 | 332 => {
            let (code, text) = or_cancel(cancel, control.command(&format!("PASS {password}"))).await??;
            if code != 230 {
                return Err(Stop::Failed(format!("FTP login refused ({code}): {}", first_line(&text))));
            }
        }
        _ => return Err(refused("login", code, &text)),
    }
    let (code, text) = or_cancel(cancel, control.command("TYPE I")).await??;
    if code != 200 {
        return Err(refused("binary mode", code, &text));
    }

    let (code, text) = or_cancel(cancel, control.command(&format!("SIZE {path}"))).await??;
    if code == 550 {
        return Err(Stop::Failed("Not found on the server (550)".to_owned()));
    }
    let total = if code == 213 { text.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()) } else { None };

    // Passive mode, to the control connection's own address: a reply naming another host is how FTP bounce attacks start.
    let (code, text) = or_cancel(cancel, control.command("EPSV")).await??;
    let (code, text) = if code == 229 { (code, text) } else { or_cancel(cancel, control.command("PASV")).await?? };
    let port = if code == 229 || code == 227 { data_port(code, &text) } else { None }.ok_or_else(|| refused("passive mode", code, &text))?;

    let (code, _) = or_cancel(cancel, control.command(&format!("REST {have}"))).await??;
    let ranged = code == 350;
    let start = if ranged { have } else { 0 };
    with_job(&env.live, |j| {
        j.resumable = ranged;
        if total.is_some() {
            j.total = total;
        }
    });
    env.hub.state_changed(id);

    if let (Some(total), Some(free)) = (total, part.parent().and_then(crate::disk::free_space)) {
        let need = total.saturating_sub(start);
        if need > free {
            return Err(Stop::Failed(format!("Not enough space: needs {}, {} free", super::gigabytes(need), super::gigabytes(free))));
        }
    }

    let mut data = or_cancel(cancel, timed(TcpStream::connect((peer, port)))).await???;
    let (code, text) = or_cancel(cancel, control.command(&format!("RETR {path}"))).await??;
    match code {
        125 | 150 => {}
        550 => return Err(Stop::Failed("Not found on the server (550)".to_owned())),
        _ => return Err(refused("download", code, &text)),
    }

    let mut opts = tokio::fs::OpenOptions::new();
    opts.create(true);
    if ranged {
        opts.append(true);
    } else {
        opts.write(true).truncate(true);
    }
    let mut file = opts.open(&part).await?;
    let transfer = Transfer::start(&env.live);
    let mut offset = start;
    env.live.done.store(offset, Ordering::Relaxed);
    let mut buf = vec![0u8; 64 << 10];
    loop {
        let n = or_cancel(cancel, timed(data.read(&mut buf))).await??.map_err(|e| Stop::Retry(format!("ftp: {e}")))?;
        if n == 0 {
            break;
        }
        or_cancel(cancel, env.limiter.acquire(n)).await?;
        file.write_all(&buf[..n]).await?;
        offset += n as u64;
        *received += n as u64;
        env.live.done.store(offset, Ordering::Relaxed);
        env.hub.progress(id);
    }
    file.flush().await?;
    drop(file);
    drop(transfer);
    with_job(&env.live, |j| j.done = offset);

    let (code, text) = or_cancel(cancel, control.reply()).await??;
    let _ = control.command("QUIT").await;
    if code != 226 && code != 250 {
        return Err(Stop::Retry(format!("ftp: the transfer ended with {code} {}", first_line(&text))));
    }
    finish(env).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_login_takes_the_password_out_of_the_link() {
        let (link, password) = split_login("ftp://bob:p%40ss@host.example/dir/a.zip");
        assert_eq!(link, "ftp://bob@host.example/dir/a.zip");
        assert_eq!(password.as_deref(), Some("p@ss"));
        assert_eq!(split_login("ftp://host.example/a.zip"), ("ftp://host.example/a.zip".to_owned(), None));
    }

    #[test]
    fn is_ftp_follows_the_parser_not_the_spelling() {
        assert!(is_ftp("ftp://h/a") && is_ftp("FTP://h/a") && is_ftp(" ftp://h/a"));
        assert!(!is_ftp("sftp://h/a") && !is_ftp("https://h/ftp://a"));
    }

    #[test]
    fn account_names_the_login_and_server() {
        assert_eq!(account("ftp://bob@host.example/a.zip").as_deref(), Some("ftp:bob@host.example:21"));
    }

    #[test]
    fn data_port_reads_both_reply_forms() {
        assert_eq!(data_port(229, "229 Entering Extended Passive Mode (|||6446|)"), Some(6446));
        assert_eq!(data_port(227, "227 Entering Passive Mode (10,0,0,5,19,137)"), Some(19 * 256 + 137));
        assert_eq!(data_port(227, "227 nonsense"), None);
        assert_eq!(data_port(227, "227 Entering Passive Mode (10,0,0,5,300,137)"), None);
    }
}
