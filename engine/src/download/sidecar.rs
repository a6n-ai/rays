//! A checksum file a site publishes next to a download: `<link>.sha256`, or a `SHA256SUMS` list in the same folder.
//! Looked up only for plain http(s) links, and a hash is taken only when the file names exactly this download.

use crate::names;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(4);
const MAX_BYTES: usize = 64 << 10;
/// A fetched answer, including a miss, is reused this long, so a page of files asks for its `SHA256SUMS` once.
const KEEP: Duration = Duration::from_secs(300);

/// The checksum the site publishes for `url`, or None when it publishes none, publishes it for another file, or the link is not eligible.
pub(super) async fn find(client: &reqwest::Client, url: &str) -> Option<String> {
    let (own, folder, name) = places(url)?;
    let candidates = [(format!("{own}.sha256"), true), (format!("{own}.sha256sum"), true), (format!("{folder}SHA256SUMS"), false), (format!("{folder}SHA256SUMS.txt"), false), (format!("{folder}sha256sums.txt"), false)];
    let mut fetches = tokio::task::JoinSet::new();
    for (i, (link, bare_ok)) in candidates.into_iter().enumerate() {
        let client = client.clone();
        let name = name.clone();
        fetches.spawn(async move { (i, fetch(&client, &link).await.and_then(|text| parse(&text, &name, bare_ok))) });
    }
    let mut found: Vec<Option<String>> = vec![None; 5];
    while let Some(Ok((i, hash))) = fetches.join_next().await {
        found[i] = hash;
    }
    found.into_iter().flatten().next()
}

/// The link, its folder with a trailing slash, and the file's name. None for a link with a query (it may be signed) or a login.
fn places(url: &str) -> Option<(String, String, String)> {
    let link = reqwest::Url::parse(url).ok()?;
    if !matches!(link.scheme(), "http" | "https") || link.query().is_some() || link.fragment().is_some() || !link.username().is_empty() || link.password().is_some() {
        return None;
    }
    let name = names::from_url(url);
    let path = link.path();
    let folder_len = path.rfind('/')? + 1;
    if folder_len == path.len() || name == "download" {
        return None;
    }
    let mut folder = link.clone();
    folder.set_path(&path[..folder_len]);
    Some((url.to_owned(), folder.into(), name))
}

type Answers = Mutex<HashMap<String, (Instant, Option<String>)>>;

fn cache() -> &'static Answers {
    static CACHE: OnceLock<Answers> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

async fn fetch(client: &reqwest::Client, link: &str) -> Option<String> {
    if let Some((at, text)) = cache().lock().unwrap_or_else(PoisonError::into_inner).get(link)
        && at.elapsed() < KEEP
    {
        return text.clone();
    }
    let text = tokio::time::timeout(WAIT, get_small(client, link)).await.ok().flatten();
    cache().lock().unwrap_or_else(PoisonError::into_inner).insert(link.to_owned(), (Instant::now(), text.clone()));
    text
}

async fn get_small(client: &reqwest::Client, link: &str) -> Option<String> {
    let mut resp = client.get(link).send().await.ok()?;
    if resp.status().as_u16() != 200 || resp.content_length().is_some_and(|n| n > MAX_BYTES as u64) {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.ok()? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BYTES {
            return None;
        }
    }
    String::from_utf8(body).ok()
}

fn is_hash(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Takes the hash for `name` out of a checksum file: a lone hash (when `bare_ok`), `hash  name`, `hash *name` or `SHA256 (name) = hash`.
fn parse(text: &str, name: &str, bare_ok: bool) -> Option<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    if bare_ok && let [only] = lines.as_slice() && is_hash(only) {
        return Some(only.to_ascii_lowercase());
    }
    for line in lines {
        if let Some(rest) = line.strip_prefix("SHA256 (")
            && let Some((file, hash)) = rest.split_once(") = ")
            && same_file(file, name)
            && is_hash(hash.trim())
        {
            return Some(hash.trim().to_ascii_lowercase());
        }
        let Some((hash, rest)) = line.split_once(char::is_whitespace) else { continue };
        if is_hash(hash) && same_file(rest.trim_start_matches([' ', '*']), name) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn same_file(listed: &str, name: &str) -> bool {
    listed.strip_prefix("./").unwrap_or(listed) == name
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn a_lone_hash_is_taken_only_from_a_file_named_for_this_download() {
        assert_eq!(parse(&format!("{A}\n"), "x.zip", true), Some(A.to_ascii_lowercase()));
        assert_eq!(parse(&format!("{A}\n"), "x.zip", false), None);
        assert_eq!(parse(&format!("{A}  x.zip\n"), "x.zip", true), Some(A.to_ascii_lowercase()));
        assert_eq!(parse(&format!("{A}  other.zip\n"), "x.zip", true), None);
    }

    #[test]
    fn a_list_gives_the_line_for_this_file_in_any_common_form() {
        let list = format!("# sums\n{B}  y.zip\n{A} *./x.zip\n");
        assert_eq!(parse(&list, "x.zip", false), Some(A.to_ascii_lowercase()));
        assert_eq!(parse(&list, "y.zip", false), Some(B.to_owned()));
        assert_eq!(parse(&format!("SHA256 (x.zip) = {A}"), "x.zip", false), Some(A.to_ascii_lowercase()));
        assert_eq!(parse(&list, "z.zip", false), None);
        assert_eq!(parse("<html>Not found</html>", "x.zip", true), None);
        assert_eq!(parse(&format!("{A}  x.zip.bak"), "x.zip", false), None);
    }

    #[test]
    fn signed_login_and_folder_links_are_not_looked_up() {
        assert!(places("https://h.example/a/x.zip").is_some());
        assert!(places("https://h.example/a/x.zip?X-Amz-Signature=1").is_none());
        assert!(places("https://u:p@h.example/a/x.zip").is_none());
        assert!(places("https://h.example/a/").is_none());
        assert!(places("ftp://h.example/a/x.zip").is_none());
        assert_eq!(places("https://h.example/a/x.zip").unwrap().1, "https://h.example/a/");
    }
}
