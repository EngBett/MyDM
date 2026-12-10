//! Bridge security + capture flow (BUILD_SPEC phase 4 and §5).

use std::{
    sync::{Arc, RwLock},
    time::Duration,
};

use mydm_lib::{
    bridge::{self, pairing::Pairing, BridgeState},
    db::Db,
    engine::{Engine, EngineConfig, NullSink},
    model::Status,
    settings::Settings,
};
use serde_json::{json, Value};

const EXT: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";

struct Ctx {
    _dir: tempfile::TempDir,
    engine: Arc<Engine>,
    pairing: Arc<Pairing>,
    base: String,
    _bridge: bridge::RunningBridge,
    http: reqwest::Client,
}

async fn setup() -> Ctx {
    let dir = tempfile::tempdir().unwrap();
    let settings = Settings { default_dir: dir.path().join("dl").display().to_string(), ..Default::default() };
    let db = Db::open(&dir.path().join("mydm.db")).await.unwrap();
    let engine = Engine::new(db.clone(), EngineConfig::from_settings(&settings, dir.path().join("tmp")), None, Arc::new(NullSink));
    let pairing = Arc::new(Pairing::load(db).await.unwrap());
    let state = BridgeState::new(engine.clone(), Arc::new(RwLock::new(settings)), pairing.clone(), None);
    // Port 0 isn't in the range logic; use a high random port range for the test.
    let port = 40000 + (rand::random::<u16>() % 20000);
    let running = bridge::start(state, port).await.unwrap();
    let base = format!("http://127.0.0.1:{}", running.port);
    Ctx { _dir: dir, engine, pairing, base, _bridge: running, http: reqwest::Client::new() }
}

async fn pair(c: &Ctx) -> String {
    let code = c.pairing.new_code();
    let r = c.http.post(format!("{}/pair", c.base)).header("Origin", EXT).json(&json!({ "code": code })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    r.json::<Value>().await.unwrap()["token"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn binds_to_loopback_only() {
    let c = setup().await;
    assert!(c.base.starts_with("http://127.0.0.1:"));
    let port: u16 = c.base.rsplit(':').next().unwrap().parse().unwrap();
    // Not reachable on another local interface address (0.0.0.0 bind would accept this).
    let lan = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("192.0.2.1:9").map(|_| s))
        .and_then(|s| s.local_addr())
        .map(|a| a.ip());
    if let Ok(ip) = lan {
        if !ip.is_loopback() && !ip.is_unspecified() {
            let r = tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect((ip, port))).await;
            assert!(!matches!(r, Ok(Ok(_))), "bridge reachable on {ip}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pairing_and_token_rules() {
    let c = setup().await;
    // health works without auth (extension origin or none) but not from web pages
    let r = c.http.get(format!("{}/health", c.base)).header("Origin", EXT).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let r = c.http.get(format!("{}/health", c.base)).header("Origin", "https://evil.example").send().await.unwrap();
    assert_eq!(r.status(), 403);

    // wrong code rejected; 5 failures burn the code
    let code = c.pairing.new_code();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        let r = c.http.post(format!("{}/pair", c.base)).header("Origin", EXT).json(&json!({ "code": wrong })).send().await.unwrap();
        assert_eq!(r.status(), 403);
    }
    let r = c.http.post(format!("{}/pair", c.base)).header("Origin", EXT).json(&json!({ "code": code })).send().await.unwrap();
    assert_eq!(r.status(), 403, "code must be burned after too many failures");

    // a web page can't pair even with the right code
    let code = c.pairing.new_code();
    let r = c.http.post(format!("{}/pair", c.base)).header("Origin", "https://evil.example").json(&json!({ "code": code })).send().await.unwrap();
    assert_eq!(r.status(), 403);

    let token = pair(&c).await;
    assert_eq!(token.len(), 64);
    let body = json!({ "url": "http://127.0.0.1:9/x.zip", "kind": "file", "pageUrl": "", "headers": {} });

    // no token / bad token / web origin / different extension origin → rejected
    let url = format!("{}/capture-rules", c.base);
    assert_eq!(c.http.get(&url).header("Origin", EXT).send().await.unwrap().status(), 401);
    assert_eq!(c.http.get(&url).header("Origin", EXT).bearer_auth("nope").send().await.unwrap().status(), 401);
    assert_eq!(
        c.http.get(&url).header("Origin", "https://evil.example").bearer_auth(&token).send().await.unwrap().status(),
        403
    );
    assert_eq!(
        c.http.get(&url).header("Origin", "chrome-extension://otherextensionid").bearer_auth(&token).send().await.unwrap().status(),
        401
    );
    assert_eq!(c.http.get(&url).header("Origin", EXT).bearer_auth(&token).send().await.unwrap().status(), 200);

    // body size limit
    let big = "x".repeat(100 * 1024);
    let r = c
        .http
        .post(format!("{}/downloads", c.base))
        .header("Origin", EXT)
        .bearer_auth(&token)
        .json(&json!({ "url": "http://a.test/a", "kind": "file", "pageUrl": big, "headers": {} }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 413);
    let _ = body;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn capture_with_cookie_downloads_protected_file() {
    let srv = mydm_fixtures::start().await;
    let c = setup().await;
    let token = pair(&c).await;
    let r = c
        .http
        .post(format!("{}/downloads", c.base))
        .header("Origin", EXT)
        .bearer_auth(&token)
        .json(&json!({
            "url": srv.url("/file/cookie-required.bin"),
            "kind": "file",
            "pageUrl": srv.url("/video/cookie.html"),
            "headers": { "Cookie": "session=letmein", "Referer": srv.url("/video/cookie.html") }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "{}", r.text().await.unwrap());
    let id = r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let d = c.engine.get(&id).await.unwrap();
        if d.status == Status::Completed && !c.engine.is_running(&id) {
            break;
        }
        assert_ne!(d.status, Status::Failed, "{:?}", d.error);
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let status: Value = c
        .http
        .get(format!("{}/downloads/{id}", c.base))
        .header("Origin", EXT)
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status["status"], "completed");
}
