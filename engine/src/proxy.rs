//! One proxy for everything the engine downloads, set when it starts. Without one, the system's proxy settings apply.

use std::sync::{Mutex, PoisonError};

static CURRENT: Mutex<Option<reqwest::Proxy>> = Mutex::new(None);

/// A proxy link: http, https, socks5 or socks5h (which also resolves names through the proxy), with no login in it,
/// because the setting is stored in plain text.
pub fn parse(text: &str) -> Result<reqwest::Proxy, String> {
    let link = reqwest::Url::parse(text.trim()).map_err(|_| "That isn't a proxy link. Use a form like socks5h://127.0.0.1:1080 or http://proxy.example:8080".to_owned())?;
    if !matches!(link.scheme(), "http" | "https" | "socks5" | "socks5h") {
        return Err("A proxy link starts with http://, https://, socks5:// or socks5h://".to_owned());
    }
    if link.host_str().is_none_or(str::is_empty) {
        return Err("The proxy link needs a host".to_owned());
    }
    if !link.username().is_empty() || link.password().is_some() {
        return Err("A proxy that asks for a login isn't supported yet: the setting is stored in plain text".to_owned());
    }
    reqwest::Proxy::all(link).map_err(|e| e.to_string())
}

/// Sets or clears the proxy. A value that does not parse is an error, never a silent fallback to going direct.
pub fn configure(text: Option<&str>) -> Result<(), String> {
    let proxy = match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(text) => Some(parse(text)?),
        None => None,
    };
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = proxy;
    Ok(())
}

pub fn is_set() -> bool {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner).is_some()
}

/// Routes the builder's requests through the proxy, except to this Mac.
pub fn apply(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    match CURRENT.lock().unwrap_or_else(PoisonError::into_inner).clone() {
        Some(proxy) => builder.proxy(proxy.no_proxy(reqwest::NoProxy::from_string("localhost,127.0.0.1,::1"))),
        None => builder,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_proxy_links_without_a_login_are_accepted() {
        for ok in ["socks5h://127.0.0.1:1080", "http://proxy.example:8080", " https://p.example ", "socks5://localhost:9050"] {
            assert!(parse(ok).is_ok(), "{ok}");
        }
        for bad in ["", "proxy.example:8080", "ftp://p.example", "socks5h://user:pw@p.example:1080", "http://user@p.example", "http://", "not a link"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
