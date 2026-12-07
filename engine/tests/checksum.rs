//! A checksum file next to a link, end to end against a local web server.
use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use dl_engine::JobState;
use dl_engine::events::EventHub;
use dl_engine::s3::MemorySecrets;
use dl_engine::scheduler::Scheduler;
use dl_engine::store::Store;
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn content() -> Vec<u8> {
    (0..200_000).map(|i: usize| (i * 13 % 251) as u8).collect()
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Clone)]
struct Site {
    hits: Arc<Mutex<Vec<String>>>,
}

async fn serve(State(site): State<Site>, req: Request) -> Response {
    let path = req.uri().path().to_owned();
    site.hits.lock().unwrap().push(path.clone());
    let good = hex(&content());
    let wrong = hex(b"something else");
    match path.as_str() {
        p if p.ends_with("/f.bin") => content().into_response(),
        "/ok/f.bin.sha256" => format!("{}\n", good.to_uppercase()).into_response(),
        "/bad/f.bin.sha256" => format!("{wrong}  f.bin\n").into_response(),
        "/list/SHA256SUMS" => format!("{wrong}  other.bin\n{good} *f.bin\n").into_response(),
        "/soft/f.bin.sha256" => "<html>Page not found</html>".into_response(),
        "/q/f.bin.sha256" => format!("{wrong}\n").into_response(),
        "/off/f.bin.sha256" => format!("{wrong}\n").into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn site() -> (SocketAddr, Site) {
    let state = Site { hits: Arc::default() };
    let app = Router::new().fallback(serve).with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (addr, state)
}

fn scheduler(dir: &std::path::Path, check: bool) -> Arc<Scheduler> {
    let store = Arc::new(Store::open(&dir.join("data")).unwrap());
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let sched = Scheduler::new(tokio::runtime::Handle::current(), store, Arc::new(EventHub::new()), downloads, 2, 4, 0, Arc::new(MemorySecrets::default()), Arc::new(MemorySecrets::default()), "https://huggingface.co".into()).unwrap();
    sched.set_check_sums(check);
    sched
}

/// Adds `url`, waits for the end, and returns how it ended with whether the row says the checksum matched.
async fn run(sched: &Arc<Scheduler>, url: &str) -> (Result<String, String>, bool) {
    assert!(sched.add(vec![url.to_owned()])[0].error.is_none());
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let view = sched.views().into_iter().find(|v| v.url == url).unwrap();
        match view.state {
            JobState::Done { path } => return (Ok(path), view.verified),
            JobState::Failed { reason } => return (Err(reason), view.verified),
            _ => {}
        }
        assert!(Instant::now() < deadline, "no end for {url}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_matching_checksum_file_verifies_the_download_in_either_form() {
    let (addr, _) = site().await;
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), true);
    for folder in ["ok", "list"] {
        let (done, verified) = run(&sched, &format!("http://{addr}/{folder}/f.bin")).await;
        assert_eq!(std::fs::read(done.unwrap()).unwrap(), content(), "{folder}");
        assert!(verified, "{folder}: the row should say the checksum matched");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_wrong_checksum_deletes_the_file_and_says_whose_it_was() {
    let (addr, _) = site().await;
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), true);
    let (outcome, verified) = run(&sched, &format!("http://{addr}/bad/f.bin")).await;
    assert_eq!(outcome.unwrap_err(), "Checksum didn't match the site's checksum file");
    assert!(!verified);
    let left: Vec<_> = std::fs::read_dir(dir.path().join("downloads")).unwrap().flatten().collect();
    assert!(left.is_empty(), "{left:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_file_a_web_page_a_query_or_the_setting_off_all_leave_the_download_alone() {
    let (addr, site) = site().await;
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), true);
    for link in ["none/f.bin", "soft/f.bin", "q/f.bin?x=1"] {
        let (done, verified) = run(&sched, &format!("http://{addr}/{link}")).await;
        assert!(done.is_ok(), "{link}");
        assert!(!verified, "{link}");
    }
    assert!(!site.hits.lock().unwrap().iter().any(|p| p.starts_with("/q/f.bin.")), "a link with a query must not be looked up");
    let off = scheduler(&tempfile::tempdir().unwrap().keep(), false);
    let (done, verified) = run(&off, &format!("http://{addr}/off/f.bin")).await;
    assert!(done.is_ok() && !verified);
    assert!(!site.hits.lock().unwrap().iter().any(|p| p.starts_with("/off/f.bin.")));
}
