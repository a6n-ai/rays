//! ftp:// links end to end against a small passive-mode FTP server.
use dl_engine::JobState;
use dl_engine::events::EventHub;
use dl_engine::s3::{MemorySecrets, Secrets};
use dl_engine::scheduler::Scheduler;
use dl_engine::store::Store;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

struct Server {
    addr: SocketAddr,
    log: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn saw(&self, line: &str) -> bool {
        self.log.lock().unwrap().iter().any(|l| l == line)
    }
}

/// `login` is the user and password the server insists on; None lets anyone in. With `cut`, the first transfer
/// stops halfway and says so, as a dropped connection does.
async fn server(content: Vec<u8>, login: Option<(&'static str, &'static str)>, cut: bool) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = log.clone();
    let cut = Arc::new(Mutex::new(cut));
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else { return };
            let (content, log, cut) = (content.clone(), seen.clone(), cut.clone());
            tokio::spawn(async move {
                let mut lines = BufReader::new(socket);
                lines.get_mut().write_all(b"220-Welcome\r\n220 Ready\r\n").await.unwrap();
                let (mut user, mut rest, mut data): (String, usize, Option<TcpListener>) = (String::new(), 0, None);
                loop {
                    let mut line = String::new();
                    if lines.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let line = line.trim_end().to_owned();
                    log.lock().unwrap().push(line.clone());
                    let (cmd, arg) = line.split_once(' ').unwrap_or((line.as_str(), ""));
                    let reply = match cmd {
                        "USER" => {
                            user = arg.to_owned();
                            if login.is_some() { "331 Password please".to_owned() } else { "230 Welcome".to_owned() }
                        }
                        "PASS" if login == Some((user.as_str(), arg)) => "230 In".to_owned(),
                        "PASS" => "530 Login incorrect".to_owned(),
                        "TYPE" => "200 Binary".to_owned(),
                        "SIZE" if arg.ends_with("missing.bin") => "550 No such file".to_owned(),
                        "SIZE" => format!("213 {}", content.len()),
                        "EPSV" => {
                            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                            let port = listener.local_addr().unwrap().port();
                            data = Some(listener);
                            format!("229 Entering Extended Passive Mode (|||{port}|)")
                        }
                        "REST" => {
                            rest = arg.parse().unwrap_or(0);
                            "350 Restarting".to_owned()
                        }
                        "RETR" if arg.ends_with("missing.bin") => "550 No such file".to_owned(),
                        "RETR" => {
                            lines.get_mut().write_all(b"150 Opening data connection\r\n").await.unwrap();
                            let (mut out, _): (TcpStream, _) = data.take().unwrap().accept().await.unwrap();
                            let cut_now = std::mem::take(&mut *cut.lock().unwrap());
                            let end = if cut_now { content.len() / 2 } else { content.len() };
                            out.write_all(&content[rest..end]).await.unwrap();
                            drop(out);
                            if cut_now { "426 Connection closed".to_owned() } else { "226 Done".to_owned() }
                        }
                        "QUIT" => "221 Bye".to_owned(),
                        _ => "502 Not implemented".to_owned(),
                    };
                    lines.get_mut().write_all(format!("{reply}\r\n").as_bytes()).await.unwrap();
                }
            });
        }
    });
    Server { addr, log }
}

fn scheduler(dir: &std::path::Path, secrets: Arc<MemorySecrets>) -> Arc<Scheduler> {
    // SAFETY: every test sets the same value before any download starts.
    unsafe { std::env::set_var("DL_RETRY_SCALE_MS", "1") };
    let store = Arc::new(Store::open(&dir.join("data")).unwrap());
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    Scheduler::new(tokio::runtime::Handle::current(), store, Arc::new(EventHub::new()), downloads, 2, 4, 0, secrets, Arc::new(MemorySecrets::default()), "https://huggingface.co".into()).unwrap()
}

async fn outcome(sched: &Scheduler, url: &str) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match sched.views().into_iter().find(|v| v.url == url).map(|v| v.state) {
            Some(JobState::Done { path }) => return Ok(path),
            Some(JobState::Failed { reason }) => return Err(reason),
            _ => {}
        }
        assert!(Instant::now() < deadline, "no outcome for {url}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn content() -> Vec<u8> {
    (0..300_000).map(|i: usize| (i * 7 % 251) as u8).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn anonymous_download_matches_source_and_reads_the_path_from_the_login_folder() {
    let ftp = server(content(), None, false).await;
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), Arc::default());
    let url = format!("ftp://{}/pub/data.bin", ftp.addr);
    assert!(sched.add(vec![url.clone()])[0].error.is_none());
    let path = outcome(&sched, &url).await.unwrap();
    assert_eq!(std::fs::read(path).unwrap(), content());
    assert!(ftp.saw("USER anonymous") && ftp.saw("SIZE pub/data.bin"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_dropped_transfer_resumes_with_rest() {
    let ftp = server(content(), None, true).await;
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), Arc::default());
    let url = format!("ftp://{}/data.bin", ftp.addr);
    sched.add(vec![url.clone()]);
    let path = outcome(&sched, &url).await.unwrap();
    assert_eq!(std::fs::read(path).unwrap(), content());
    assert!(ftp.saw("REST 150000"), "{:?}", ftp.log.lock().unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_password_goes_to_the_secret_store_and_not_into_the_row() {
    let ftp = server(content(), Some(("bob", "p@ss")), false).await;
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::default());
    let sched = scheduler(dir.path(), secrets.clone());
    let kept = format!("ftp://bob@{}/data.bin", ftp.addr);
    assert!(sched.add(vec![format!("ftp://bob:p%40ss@{}/data.bin", ftp.addr)])[0].error.is_none());
    assert!(sched.views().iter().all(|v| !v.url.contains("p%40ss") && !v.url.contains("p@ss")));
    assert_eq!(secrets.get(&format!("ftp:bob@{}", ftp.addr)).as_deref(), Some("p@ss"));
    let path = outcome(&sched, &kept).await.unwrap();
    assert_eq!(std::fs::read(path).unwrap(), content());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_wrong_password_fails_without_retrying_and_a_missing_file_says_so() {
    let ftp = server(content(), Some(("bob", "right")), false).await;
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), Arc::default());
    let wrong = format!("ftp://bob:wrong@{}/data.bin", ftp.addr);
    sched.add(vec![wrong]);
    let reason = outcome(&sched, &format!("ftp://bob@{}/data.bin", ftp.addr)).await.unwrap_err();
    assert!(reason.contains("login refused (530)"), "{reason}");

    let open = server(content(), None, false).await;
    let missing = format!("ftp://{}/missing.bin", open.addr);
    sched.add(vec![missing.clone()]);
    assert_eq!(outcome(&sched, &missing).await.unwrap_err(), "Not found on the server (550)");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_line_break_in_the_path_never_reaches_the_server_as_a_command() {
    let ftp = server(content(), None, false).await;
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), Arc::default());
    let url = format!("ftp://{}/a%0D%0ADELE%20x", ftp.addr);
    sched.add(vec![url.clone()]);
    let reason = outcome(&sched, &url).await.unwrap_err();
    assert!(reason.contains("line break"), "{reason}");
    assert!(ftp.log.lock().unwrap().iter().all(|l| !l.starts_with("DELE")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_ftp_link_takes_no_headers_or_mirrors() {
    let dir = tempfile::tempdir().unwrap();
    let sched = scheduler(dir.path(), Arc::default());
    let added = sched.add_with(vec!["ftp://127.0.0.1:1/a.bin".into()], None, Vec::new(), Vec::new(), vec![vec!["https://m.example/a.bin".into()]], Vec::new(), None);
    assert_eq!(added[0].error.as_deref(), Some("an ftp link takes no mirrors or headers"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_upper_case_scheme_still_keeps_the_password_out_of_the_row_and_a_never_ending_line_fails() {
    let ftp = server(content(), Some(("bob", "p@ss")), false).await;
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::default());
    let sched = scheduler(dir.path(), secrets.clone());
    assert!(sched.add(vec![format!("FTP://bob:p%40ss@{}/data.bin", ftp.addr)])[0].error.is_none());
    assert!(sched.views().iter().all(|v| !v.url.contains("p%40ss") && !v.url.contains("p@ss") && v.url.starts_with("ftp://")));
    assert_eq!(secrets.get(&format!("ftp:bob@{}", ftp.addr)).as_deref(), Some("p@ss"));
    assert!(outcome(&sched, &format!("ftp://bob@{}/data.bin", ftp.addr)).await.is_ok());

    let hostile = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = hostile.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = hostile.accept().await.unwrap();
        let junk = vec![b'a'; 64 << 10];
        while socket.write_all(&junk).await.is_ok() {}
    });
    let url = format!("ftp://{addr}/x.bin");
    sched.add(vec![url.clone()]);
    assert_eq!(outcome(&sched, &url).await.unwrap_err(), "The FTP server sent a line that is too long");
}
