//! A tiny FTP server for tests: serves generated files at `/file/<size>/<seed>[/drop<bytes>][/rate<bytes_per_s>][/stall<bytes>][/nosize]`.
//! `stall` keeps the first two transfers open and silent after that many bytes; `nosize` answers 502 to SIZE.
//! Supports USER/PASS, TYPE, SIZE, MDTM, REST, PASV/EPSV, RETR, FEAT, QUIT.

use crate::fill_content;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

#[derive(Default)]
pub struct FtpStats {
    pub retr: AtomicU64,
    pub data_in_flight: AtomicUsize,
    pub max_data_in_flight: AtomicUsize,
    pub bytes_sent: AtomicU64,
}

pub struct FtpServer {
    pub addr: SocketAddr,
    pub stats: Arc<FtpStats>,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
}

impl Drop for FtpServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

struct FileSpec {
    size: u64,
    seed: u64,
    drop_after: Option<u64>,
    rate: Option<u64>,
    stall_after: Option<u64>,
    nosize: bool,
}

fn parse_path(p: &str) -> Option<FileSpec> {
    let mut it = p.trim_start_matches('/').split('/');
    if it.next()? != "file" {
        return None;
    }
    let size = it.next()?.parse().ok()?;
    let seed = it.next()?.parse().ok()?;
    let mut spec = FileSpec { size, seed, drop_after: None, rate: None, stall_after: None, nosize: false };
    for extra in it {
        if let Some(v) = extra.strip_prefix("drop") {
            spec.drop_after = v.parse().ok();
        } else if let Some(v) = extra.strip_prefix("rate") {
            spec.rate = v.parse().ok();
        } else if let Some(v) = extra.strip_prefix("stall") {
            spec.stall_after = v.parse().ok();
        } else if extra == "nosize" {
            spec.nosize = true;
        }
    }
    Some(spec)
}

impl FtpServer {
    pub async fn start() -> std::io::Result<FtpServer> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let stats = Arc::new(FtpStats::default());
        let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();
        let st = stats.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    acc = listener.accept() => {
                        let Ok((sock, _)) = acc else { continue };
                        let st = st.clone();
                        tokio::spawn(async move { let _ = session(sock, st).await; });
                    }
                }
            }
        });
        Ok(FtpServer { addr, stats, shutdown: Some(tx) })
    }

    pub fn url(&self, path: &str) -> String {
        format!("ftp://{}{}", self.addr, path)
    }
}

async fn session(sock: TcpStream, stats: Arc<FtpStats>) -> std::io::Result<()> {
    let (r, mut w) = sock.into_split();
    let mut lines = BufReader::new(r).lines();
    w.write_all(b"220 Falcon test FTP ready\r\n").await?;
    let mut rest: u64 = 0;
    let mut pasv: Option<TcpListener> = None;
    while let Some(line) = lines.next_line().await? {
        let (cmd, arg) = match line.split_once(' ') {
            Some((c, a)) => (c.to_ascii_uppercase(), a.trim().to_string()),
            None => (line.trim().to_ascii_uppercase(), String::new()),
        };
        match cmd.as_str() {
            "USER" => w.write_all(b"331 Password please\r\n").await?,
            "PASS" => w.write_all(b"230 Logged in\r\n").await?,
            "SYST" => w.write_all(b"215 UNIX Type: L8\r\n").await?,
            "TYPE" | "MODE" | "STRU" => w.write_all(b"200 OK\r\n").await?,
            "OPTS" | "NOOP" => w.write_all(b"200 OK\r\n").await?,
            "PWD" => w.write_all(b"257 \"/\"\r\n").await?,
            "FEAT" => w.write_all(b"211-Features:\r\n SIZE\r\n MDTM\r\n REST STREAM\r\n EPSV\r\n UTF8\r\n211 End\r\n").await?,
            "SIZE" => match parse_path(&arg) {
                Some(s) if s.nosize => w.write_all(b"502 Not implemented\r\n").await?,
                Some(s) => w.write_all(format!("213 {}\r\n", s.size).as_bytes()).await?,
                None => w.write_all(b"550 No such file\r\n").await?,
            },
            "MDTM" => match parse_path(&arg) {
                Some(_) => w.write_all(b"213 20261223100000\r\n").await?,
                None => w.write_all(b"550 No such file\r\n").await?,
            },
            "REST" => {
                rest = arg.parse().unwrap_or(0);
                w.write_all(format!("350 Restarting at {rest}\r\n").as_bytes()).await?;
            }
            "PASV" | "EPSV" => {
                let l = TcpListener::bind("127.0.0.1:0").await?;
                let port = l.local_addr()?.port();
                pasv = Some(l);
                if cmd == "PASV" {
                    w.write_all(format!("227 Entering Passive Mode (127,0,0,1,{},{})\r\n", port >> 8, port & 0xff).as_bytes()).await?;
                } else {
                    w.write_all(format!("229 Entering Extended Passive Mode (|||{port}|)\r\n").as_bytes()).await?;
                }
            }
            "RETR" => {
                let Some(spec) = parse_path(&arg) else {
                    w.write_all(b"550 No such file\r\n").await?;
                    continue;
                };
                let Some(l) = pasv.take() else {
                    w.write_all(b"425 Use PASV first\r\n").await?;
                    continue;
                };
                let nth = stats.retr.fetch_add(1, Ordering::SeqCst) + 1;
                w.write_all(b"150 Opening BINARY data connection\r\n").await?;
                let (mut data, _) = l.accept().await?;
                let n = stats.data_in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                stats.max_data_in_flight.fetch_max(n, Ordering::SeqCst);
                let start = rest.min(spec.size);
                rest = 0;
                let mut off = start;
                let mut sent = 0u64;
                let t0 = tokio::time::Instant::now();
                let mut buf = vec![0u8; 64 * 1024];
                let mut ok = true;
                while off < spec.size {
                    let mut n = ((spec.size - off) as usize).min(buf.len());
                    if let Some(d) = spec.drop_after {
                        if sent >= d {
                            ok = false;
                            break;
                        }
                        n = n.min((d - sent) as usize);
                    }
                    if let Some(d) = spec.stall_after.filter(|_| nth <= 2) {
                        if sent >= d {
                            // silent, until the client closes the control connection
                            let _ = lines.next_line().await;
                            ok = false;
                            break;
                        }
                        n = n.min((d - sent) as usize);
                    }
                    if let Some(r) = spec.rate {
                        let due = Duration::from_secs_f64((sent + n as u64) as f64 / r as f64);
                        let el = t0.elapsed();
                        if due > el {
                            tokio::time::sleep(due - el).await;
                        }
                    }
                    fill_content(spec.seed, off, &mut buf[..n]);
                    if data.write_all(&buf[..n]).await.is_err() {
                        ok = false;
                        break;
                    }
                    stats.bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                    off += n as u64;
                    sent += n as u64;
                }
                drop(data);
                stats.data_in_flight.fetch_sub(1, Ordering::SeqCst);
                if ok {
                    w.write_all(b"226 Transfer complete\r\n").await?;
                } else {
                    w.write_all(b"426 Connection closed; transfer aborted\r\n").await?;
                }
            }
            "ABOR" => w.write_all(b"226 Aborted\r\n").await?,
            "QUIT" => {
                w.write_all(b"221 Bye\r\n").await?;
                break;
            }
            _ => w.write_all(b"502 Not implemented\r\n").await?,
        }
    }
    Ok(())
}
