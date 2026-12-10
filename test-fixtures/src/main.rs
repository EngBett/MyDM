//! `cargo run -p mydm-fixtures [-- <addr>]` (default 127.0.0.1:8787).

#[tokio::main]
async fn main() {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8787".into());
    let srv = mydm_fixtures::start_on(&addr).await;
    println!("MyDM fixture server on http://{}", srv.addr);
    println!("  files:  /file/big.bin /file/norange.bin /file/flaky.bin /file/slow.bin /file/cookie-required.bin /file/changes.bin");
    println!("  pages:  /pages/index.html (direct, hls, dash, drm, hostile-css, late-video, iframe, cookie)");
    tokio::signal::ctrl_c().await.ok();
}
