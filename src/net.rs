// One ordered bidirectional stream per guest. The host never trusts a seat
// number from the wire. Dropping the room cancels outstanding I/O.
use crate::room::Message;
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender, bounded};
use iroh::{
    Endpoint, EndpointAddr, RelayMode,
    endpoint::{Connection, presets},
};

const PROTOCOL: &[u8] = b"president/table/2";
pub type Outbox = Sender<Message>;
pub enum Event {
    Ready(String),
    Connected(u64, Outbox),
    Packet(u64, Message),
    Left(u64),
    Error(String),
}

pub struct Network {
    pub events: Receiver<Event>,
    _stop: Sender<()>,
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn(f: impl Future<Output = ()> + Send + 'static) {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap()
        })
        .spawn(f);
}
#[cfg(target_arch = "wasm32")]
fn spawn(f: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(f);
}

fn parse(ticket: &str) -> Result<EndpointAddr> {
    let code = ticket.trim().rsplit('#').next().unwrap_or_default();
    let (id, relay) = code.split_once('@').context("Paste the full invite")?;
    let url = format!("https://{relay}/").parse()?;
    ensure!(
        RelayMode::Default.relay_map().contains(&url),
        "Unknown relay"
    );
    Ok(EndpointAddr::new(id.parse()?).with_relay_url(url))
}

impl Network {
    pub fn start(invite: Option<String>, relay_only: bool) -> Self {
        let (tx, events) = bounded(64);
        let (stop, cancel) = bounded(1);
        spawn(async move {
            if let Err(e) = run(invite, relay_only, tx.clone(), cancel).await {
                let _ = tx.send(Event::Error(e.to_string())).await;
            }
        });
        Self {
            events,
            _stop: stop,
        }
    }
}

async fn run(
    invite: Option<String>,
    relay_only: bool,
    events: Sender<Event>,
    cancel: Receiver<()>,
) -> Result<()> {
    let builder = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Default)
        .alpns(vec![PROTOCOL.to_vec()]);
    #[cfg(target_arch = "wasm32")]
    let _ = relay_only;
    #[cfg(not(target_arch = "wasm32"))]
    let builder = if relay_only {
        builder.clear_ip_transports()
    } else {
        builder
    };
    let endpoint = builder.bind().await?;
    let result = tokio::select! {
        _=cancel.recv()=> Ok(()),
        result=serve(&endpoint,invite,events)=>result,
    };
    // Flush the close packet before dropping the endpoint, so a departing
    // player can be replaced immediately instead of waiting for idle timeout.
    endpoint.close().await;
    result
}

async fn serve(endpoint: &Endpoint, invite: Option<String>, events: Sender<Event>) -> Result<()> {
    if let Some(code) = invite {
        let addr = parse(&code).context("Invalid invite. Copy it again.")?;
        let conn = endpoint
            .connect(addr, PROTOCOL)
            .await
            .context("Could not reach the host")?;
        session(conn, 0, false, events).await?;
    } else {
        endpoint.online().await;
        let addr = endpoint.addr();
        let relay = addr.relay_urls().next().context("Relay unavailable")?;
        let ticket = format!(
            "{}@{}",
            addr.id,
            relay.host_str().context("Missing relay address")?
        );
        events.send(Event::Ready(ticket)).await?;
        let mut serial = 0;
        let slots = std::sync::Arc::new(tokio::sync::Semaphore::new(crate::game::MAX_PLAYERS + 4));
        while let Some(incoming) = endpoint.accept().await {
            let Ok(permit) = slots.clone().try_acquire_owned() else {
                incoming.refuse();
                continue;
            };
            serial += 1;
            let tx = events.clone();
            spawn(async move {
                let _permit = permit;
                if let Ok(conn) = incoming.await {
                    let _ = session(conn, serial, true, tx.clone()).await;
                    let _ = tx.send(Event::Left(serial)).await;
                }
            });
        }
    }
    Ok(())
}

async fn session(conn: Connection, id: u64, host: bool, events: Sender<Event>) -> Result<()> {
    let (outbox, rx) = bounded(16);
    events.send(Event::Connected(id, outbox)).await?;
    let (mut send, mut recv) = if host {
        conn.accept_bi().await?
    } else {
        conn.open_bi().await?
    };
    let read = async {
        while !events.is_closed() {
            let mut size = [0; 2];
            recv.read_exact(&mut size).await?;
            let n = u16::from_be_bytes(size) as usize;
            ensure!(n <= 4096, "Invalid packet");
            let mut buf = vec![0; n];
            recv.read_exact(&mut buf).await?;
            events
                .send(Event::Packet(id, serde_json::from_slice(&buf)?))
                .await?;
        }
        Ok::<(), anyhow::Error>(())
    };
    let write = async {
        while let Ok(msg) = rx.recv().await {
            let data = serde_json::to_vec(&msg)?;
            send.write_all(&(data.len() as u16).to_be_bytes()).await?;
            send.write_all(&data).await?;
        }
        send.finish()?;
        let _ = send.stopped().await;
        Ok::<(), anyhow::Error>(())
    };
    tokio::select! {r=read => r, r=write => r}
}
