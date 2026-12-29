//! `falcon-testserver [bind-address]` — runs the fault-injecting server until Ctrl+C.
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let bind = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8099".into());
    if bind == "update-key" {
        println!("{}", falcon_testserver::gh_public_key()); // what the stand-in for GitHub signs with
        return Ok(());
    }
    let s = falcon_testserver::TestServer::start_on(&bind).await?;
    if let Some(dir) = std::env::args().nth(2) {
        s.stats.set_static_root(std::path::Path::new(&dir)); // pages for browser tests at /static/
    }
    println!("listening on http://{}", s.addr);
    tokio::signal::ctrl_c().await?;
    Ok(())
}
