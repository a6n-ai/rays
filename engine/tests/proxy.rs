//! Every download goes through the configured proxy: the links here use a host name that exists nowhere,
//! so a download can only finish if the proxy carried it. One test, because the proxy is set for the whole process.
use axum::Router;
use axum::extract::Request;
use axum::response::IntoResponse;
use dl_engine::{Engine, EngineConfig, JobState};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

fn content() -> Vec<u8> {
    (0..100_000).map(|i: usize| (i * 11 % 251) as u8).collect()
}

async fn origin() -> SocketAddr {
    let app = Router::new().fallback(|_: Request| async { content().into_response() });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}

/// An HTTP proxy that answers every absolute-form request itself and records the host it was asked for.
async fn http_proxy(asked: Arc<Mutex<Vec<String>>>) -> SocketAddr {
    let app = Router::new().fallback(move |req: Request| {
        let asked = asked.clone();
        async move {
            asked.lock().unwrap().push(req.uri().host().unwrap_or("").to_owned());
            content().into_response()
        }
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}

/// A SOCKS5 proxy with no login that sends every connection to `target`, and records the name it was asked for.
async fn socks_proxy(target: SocketAddr, asked: Arc<Mutex<Vec<String>>>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut client, _)) = listener.accept().await else { return };
            let asked = asked.clone();
            tokio::spawn(async move {
                let mut hello = [0u8; 2];
                client.read_exact(&mut hello).await.unwrap();
                let mut methods = vec![0u8; hello[1] as usize];
                client.read_exact(&mut methods).await.unwrap();
                client.write_all(&[5, 0]).await.unwrap();
                let mut head = [0u8; 4];
                client.read_exact(&mut head).await.unwrap();
                assert_eq!(head[3], 3, "socks5h sends the name, not an address");
                let mut len = [0u8; 1];
                client.read_exact(&mut len).await.unwrap();
                let mut name = vec![0u8; len[0] as usize + 2];
                client.read_exact(&mut name).await.unwrap();
                asked.lock().unwrap().push(String::from_utf8_lossy(&name[..len[0] as usize]).into_owned());
                client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
                let mut upstream = TcpStream::connect(target).await.unwrap();
                let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
            });
        }
    });
    addr
}

fn config(root: &Path, proxy: Option<String>) -> EngineConfig {
    let downloads = root.join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    EngineConfig {
        downloads_dir: downloads.to_string_lossy().into_owned(),
        data_dir: root.join("data").to_string_lossy().into_owned(),
        socket_path: root.join("dl.sock").to_string_lossy().into_owned(),
        max_running: 2,
        connections: 1,
        speed_limit: 0,
        hf_base: None,
        proxy,
    }
}

fn download_through(proxy: String, link: &str) -> Vec<u8> {
    let root = tempfile::tempdir().unwrap();
    let engine = Engine::new(config(root.path(), Some(proxy))).unwrap();
    assert!(engine.add(vec![link.to_owned()])[0].error.is_none());
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match engine.snapshot().into_iter().next().map(|v| v.state) {
            Some(JobState::Done { path }) => return std::fs::read(path).unwrap(),
            Some(JobState::Failed { reason }) => panic!("failed: {reason}"),
            _ => {}
        }
        assert!(Instant::now() < deadline, "not done through {link}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The engine owns a runtime, which cannot be dropped inside another one, so this test is plain and owns the mock servers' runtime.
#[test]
fn http_and_socks_proxies_carry_the_download_and_a_bad_one_is_refused() {
    let servers = tokio::runtime::Runtime::new().unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let proxy = servers.block_on(http_proxy(asked.clone()));
    let body = download_through(format!("http://{proxy}"), "http://nowhere.invalid/f.bin");
    assert_eq!(body, content());
    assert_eq!(asked.lock().unwrap().as_slice(), ["nowhere.invalid"]);

    let origin = servers.block_on(origin());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let socks = servers.block_on(socks_proxy(origin, asked.clone()));
    let body = download_through(format!("socks5h://{socks}"), "http://nowhere.invalid/f.bin");
    assert_eq!(body, content());
    assert_eq!(asked.lock().unwrap().first().map(String::as_str), Some("nowhere.invalid"));

    let root = tempfile::tempdir().unwrap();
    for bad in ["socks5h://user:pw@127.0.0.1:1080", "not a proxy"] {
        assert!(Engine::new(config(root.path(), Some(bad.to_owned()))).is_err(), "{bad}");
    }
}
