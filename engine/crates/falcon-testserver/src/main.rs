//! `falcon-testserver [bind-address]` — runs the fault-injecting server until Ctrl+C.
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let bind = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8099".into());
    let s = falcon_testserver::TestServer::start_on(&bind).await?;
    println!("listening on http://{}", s.addr);
    tokio::signal::ctrl_c().await?;
    Ok(())
}
