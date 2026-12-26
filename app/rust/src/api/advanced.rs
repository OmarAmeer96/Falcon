//! M4 features for the app: scheduler, proxies, saved logins, virus scan, ZIP preview, site
//! grabber and updates. Settings objects travel as JSON (the engine's own serde types), so the
//! Dart side stays small.

use crate::frb_generated::StreamSink;
use falcon_core::{creds, grabber::GrabberProject, net::ProxyMode, scan::ScanConfig, schedule::ScheduleRecord, update};
use std::path::PathBuf;

fn engine() -> anyhow::Result<&'static falcon_core::Engine> {
    super::falcon::engine_ref()
}

fn rt() -> &'static tokio::runtime::Runtime {
    super::falcon::runtime()
}

fn forward<T: serde::Serialize + Clone + Send + 'static>(mut rx: tokio::sync::broadcast::Receiver<T>, sink: StreamSink<String>) {
    rt().spawn(async move {
        loop {
            match rx.recv().await {
                Ok(e) => {
                    if sink.add(serde_json::to_string(&e).unwrap_or_default()).is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
}

// ---------------------------------------------------------------- scheduler

/// JSON list of schedules.
pub fn list_schedules() -> anyhow::Result<String> {
    let _g = rt().enter();
    Ok(serde_json::to_string(&engine()?.schedules()?)?)
}

pub fn save_schedule(json: String) -> anyhow::Result<i64> {
    let _g = rt().enter();
    let s: ScheduleRecord = serde_json::from_str(&json)?;
    Ok(engine()?.save_schedule(&s)?)
}

pub fn delete_schedule(id: i64) -> anyhow::Result<()> {
    let _g = rt().enter();
    Ok(engine()?.delete_schedule(id)?)
}

pub fn start_queue_now(queue_id: i64) -> anyhow::Result<()> {
    let _g = rt().enter();
    Ok(engine()?.start_queue(queue_id)?)
}

pub async fn stop_queue_now(queue_id: i64) -> anyhow::Result<()> {
    let e = engine()?.clone();
    rt().spawn(async move { e.stop_queue(queue_id).await }).await??;
    Ok(())
}

/// Scheduler events as JSON (started / stopped / finished / synced).
pub fn watch_schedule_events(sink: StreamSink<String>) -> anyhow::Result<()> {
    let _g = rt().enter();
    forward(engine()?.schedule_events(), sink);
    Ok(())
}

/// Puts the computer to sleep, hibernates it or shuts it down (after the app's countdown).
/// With FALCON_POWER_DRY_RUN set to a file, writes the action there instead (tests).
pub fn system_action(action: String) -> anyhow::Result<()> {
    let _g = rt().enter();
    if let Some(f) = std::env::var_os("FALCON_POWER_DRY_RUN") {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(f)?;
        writeln!(file, "{action}")?;
        return Ok(());
    }
    crate::power::run(&action)
}

// ---------------------------------------------------------------- connection

/// {"mode":"none"} | {"mode":"system"} | {"mode":"manual","http":..,"https":..,"socks":..,"bypass":[..]}
pub fn set_proxy(json: String) -> anyhow::Result<()> {
    let _g = rt().enter();
    let m: ProxyMode = serde_json::from_str(&json)?;
    engine()?.set_proxy(m);
    Ok(())
}

/// The proxy Falcon would use for an address right now ("direct" or the proxy), to check settings.
pub async fn proxy_for(url: String) -> anyhow::Result<String> {
    let e = engine()?.clone();
    Ok(rt().spawn(async move { e.proxy_for(&url).await }).await?.unwrap_or_else(|| "direct".into()))
}

pub struct LoginView {
    pub host: String,
    pub user: String,
}

pub fn list_logins() -> Vec<LoginView> {
    creds::list().into_iter().map(|(host, user)| LoginView { host, user }).collect()
}

pub fn save_login(host: String, user: String, password: String) -> anyhow::Result<()> {
    let _g = rt().enter();
    let host = host.trim().trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("ftp://").split('/').next().unwrap_or("").to_string();
    anyhow::ensure!(!host.is_empty() && !host.starts_with('~'), "enter a site, like files.example.com");
    Ok(creds::save(&host, &user, &password)?)
}

pub fn remove_login(host: String) -> anyhow::Result<()> {
    let _g = rt().enter();
    Ok(creds::remove(&host)?)
}

// ---------------------------------------------------------------- virus scan

pub fn set_scan(enabled: bool, program: Option<String>, args: String) -> anyhow::Result<()> {
    let _g = rt().enter();
    engine()?.set_scan(ScanConfig { enabled, program: program.filter(|p| !p.trim().is_empty()).map(PathBuf::from), args });
    Ok(())
}

pub fn defender_available() -> bool {
    falcon_core::scan::defender().is_some()
}

// ---------------------------------------------------------------- ZIP preview

pub struct ZipEntryView {
    pub name: String,
    pub size: u64,
    pub compressed: u64,
    pub is_dir: bool,
    pub encrypted: bool,
}

pub async fn zip_list(url: String, referer: Option<String>, cookie: Option<String>) -> anyhow::Result<Vec<ZipEntryView>> {
    let h = super::falcon::headers_for(referer, cookie, None);
    let e = engine()?.clone();
    let list = rt().spawn(async move { e.zip_list(&url, &h).await }).await??;
    Ok(list.into_iter().map(|e| ZipEntryView { name: e.name, size: e.size, compressed: e.compressed, is_dir: e.is_dir, encrypted: e.encrypted }).collect())
}

/// Downloads only the chosen files out of a remote ZIP. Returns the saved paths.
pub async fn zip_extract(url: String, referer: Option<String>, cookie: Option<String>, names: Vec<String>, dir: String) -> anyhow::Result<Vec<String>> {
    let h = super::falcon::headers_for(referer, cookie, None);
    let e = engine()?.clone();
    let out = rt().spawn(async move { e.zip_extract(&url, &h, &names, std::path::Path::new(&dir)).await }).await??;
    Ok(out.into_iter().map(|p| p.to_string_lossy().into_owned()).collect())
}

// ---------------------------------------------------------------- site grabber

pub fn list_grabber_projects() -> anyhow::Result<String> {
    let _g = rt().enter();
    Ok(serde_json::to_string(&engine()?.grabber_projects()?)?)
}

pub fn save_grabber_project(json: String) -> anyhow::Result<i64> {
    let _g = rt().enter();
    let p: GrabberProject = serde_json::from_str(&json)?;
    Ok(engine()?.save_grabber_project(&p)?)
}

pub fn delete_grabber_project(id: i64) -> anyhow::Result<()> {
    let _g = rt().enter();
    Ok(engine()?.delete_grabber_project(id)?)
}

pub fn start_grabber(id: i64) -> anyhow::Result<()> {
    let _g = rt().enter();
    Ok(engine()?.start_grabber(id)?)
}

pub fn stop_grabber(id: i64) -> anyhow::Result<()> {
    let _g = rt().enter();
    engine()?.stop_grabber(id);
    Ok(())
}

pub fn watch_grabber_events(sink: StreamSink<String>) -> anyhow::Result<()> {
    let _g = rt().enter();
    forward(engine()?.grabber_events(), sink);
    Ok(())
}

// ---------------------------------------------------------------- updates

pub fn set_update_token(token: String) -> anyhow::Result<()> {
    let _g = rt().enter();
    if token.trim().is_empty() {
        let _ = creds::remove(creds::UPDATE_TOKEN);
        return Ok(());
    }
    Ok(creds::save(creds::UPDATE_TOKEN, "github", token.trim())?)
}

pub fn has_update_token() -> bool {
    creds::find(creds::UPDATE_TOKEN).is_some()
}

fn update_source(api_base: Option<String>) -> update::UpdateSource {
    let mut s = update::UpdateSource { token: creds::find(creds::UPDATE_TOKEN).map(|l| l.password), ..Default::default() };
    if let Some(b) = api_base.filter(|b| !b.is_empty()) {
        s.api_base = b;
    }
    if let Ok(b) = std::env::var("FALCON_UPDATE_API") {
        s.api_base = b;
    }
    s
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().user_agent(concat!("Falcon/", env!("CARGO_PKG_VERSION"))).build().unwrap_or_default()
}

/// JSON of the newer release, or None when Falcon is up to date.
pub async fn check_update(current: String) -> anyhow::Result<Option<String>> {
    let info = rt().spawn(async move { update::check(&http(), &update_source(None), &current).await }).await??;
    Ok(info.map(|i| serde_json::to_string(&i).unwrap_or_default()))
}

/// Downloads the installer (checksum checked) and starts it quietly. The app quits next.
pub async fn install_update(json: String, current: String) -> anyhow::Result<()> {
    rt().spawn(install_update_inner(json, current)).await?
}

async fn install_update_inner(json: String, current: String) -> anyhow::Result<()> {
    let src = update_source(None);
    // check again so the asset comes straight from GitHub's answer, not from the app
    let info = update::check(&http(), &src, &current).await?.ok_or_else(|| anyhow::anyhow!("Falcon is already up to date"))?;
    let wanted: serde_json::Value = serde_json::from_str(&json)?;
    anyhow::ensure!(wanted.get("tag").and_then(|t| t.as_str()) == Some(info.tag.as_str()), "a newer release appeared; check again");
    let dir = std::env::temp_dir().join("falcon-update");
    let path = update::download(&http(), &src, &info, &dir).await?;
    if std::env::var_os("FALCON_POWER_DRY_RUN").is_some() {
        return Ok(()); // tests: don't run the installer
    }
    update::install(&path)?;
    Ok(())
}
