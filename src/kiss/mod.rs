mod parse;

use std::time::{Duration, Instant};

use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::sync::mpsc;

use crate::connection::Connection;
use crate::errors::{Error, Result};
use crate::frame::{Frame, Observation};
use crate::retry;

const META_WAIT: Duration = Duration::from_millis(500);

async fn send_all(out: &mpsc::Sender<Observation>, frames: Vec<Frame>) -> bool {
    for f in frames {
        if out.send(Observation::Frame(f)).await.is_err() {
            return false;
        }
    }
    true
}

async fn read_kiss(address: &str, out: &mpsc::Sender<Observation>, link: &Connection) -> Result<()> {
    let mut stream = TcpStream::connect(address).await.map_err(|source| Error::Connect {
        what: "KISS port",
        address: address.to_owned(),
        source,
    })?;
    tracing::info!("KISS connected to {address}");
    let _open = link.open();
    let mut deframer = parse::Deframer::default();
    let mut assembler = parse::Assembler::default();
    let mut buf = [0u8; 2048];
    loop {
        let read = tokio::time::timeout(META_WAIT, stream.read(&mut buf)).await;
        let frames = match read {
            Err(_) => assembler.flush().into_iter().collect(),
            Ok(Ok(0)) => return Ok(()),
            Ok(Ok(n)) => deframer
                .feed(&buf[..n])
                .iter()
                .filter_map(|raw| {
                    parse::kiss(raw)
                        .map_err(|e| tracing::debug!("KISS: frame skipped: {e}"))
                        .ok()
                })
                .flat_map(|k| assembler.push(k))
                .collect(),
            Ok(Err(e)) => return Err(e.into()),
        };
        if !send_all(out, frames).await {
            return Ok(());
        }
    }
}

pub(crate) async fn run(host: String, port: u16, out: mpsc::Sender<Observation>, link: Connection) {
    let address = format!("{host}:{port}");
    let mut delay = retry::MIN;
    while !out.is_closed() {
        let started = Instant::now();
        let result = read_kiss(&address, &out, &link).await;
        delay = retry::next(delay, started.elapsed());
        match result {
            Ok(()) => tracing::warn!(
                "KISS port at {address} closed the connection; retrying in {} s",
                delay.as_secs()
            ),
            Err(e) => tracing::warn!("KISS: {e}; retrying in {} s", delay.as_secs()),
        }
        tokio::time::sleep(delay).await;
    }
}
