//! Serveur de partie pour le réseau local : un seul exécutable, qui embarque
//! aussi le site (page, styles et moteur Wasm).

use application::{ClientMsg, Conn, Hub, Outbox, ServerMsg};
use axum::{
    extract::{
        ws::{Message, WebSocket},
        State, WebSocketUpgrade,
    },
    http::{header, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
    serve::ListenerExt,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

#[derive(rust_embed::Embed)]
#[folder = "../../web/dist"]
struct Site;

struct Post {
    hub: Mutex<Hub>,
    lines: Mutex<HashMap<Conn, mpsc::UnboundedSender<ServerMsg>>>,
    next: AtomicU64,
    born: Instant,
}

impl Post {
    fn now(&self) -> f64 {
        self.born.elapsed().as_secs_f64()
    }
    fn deliver(&self, out: Outbox) {
        let lines = self.lines.lock().unwrap();
        for (conn, msg) in out {
            if let Some(tx) = lines.get(&conn) {
                let _ = tx.send(msg);
            }
        }
    }
    /// Le verrou du salon est tenu jusqu'à la livraison : l'ordre est garanti.
    fn with_hub(&self, f: impl FnOnce(&mut Hub, f64) -> Outbox) {
        let mut hub = self.hub.lock().unwrap();
        let out = f(&mut hub, self.now());
        self.deliver(out);
    }
}

/// Le terminal parle français si le système le fait, anglais sinon.
fn t(fr: &'static str, en: &'static str) -> &'static str {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
    if locale.is_some_and(|l| l.starts_with("fr")) { fr } else { en }
}

fn entropy() -> u64 {
    getrandom::u64().expect("source de hasard du système indisponible")
}

/// Adresse de cette machine sur le réseau local (aucun paquet n'est émis).
fn lan_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

#[tokio::main]
async fn main() {
    let mut port = 8080u16;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match (a.as_str(), args.next().and_then(|p| p.parse().ok())) {
            ("--port" | "-p", Some(p)) => port = p,
            _ => {
                eprintln!("{} volcano [--port 8080]", t("Usage :", "Usage:"));
                std::process::exit(2);
            }
        }
    }
    let listener = match tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Port {port} : {} ({e}).\n{} --port 9000", t("indisponible", "unavailable"), t("Essaie avec un autre :", "Try another one:"));
            std::process::exit(1);
        }
    };
    let urls: Vec<String> = lan_ip().map(|ip| format!("http://{ip}:{port}")).into_iter().collect();

    println!("\n  {}\n", t("Volcano est prêt.", "Volcano is ready."));
    println!("  {}    http://localhost:{port}", t("Sur cet ordinateur ", "On this computer   "));
    for u in &urls {
        println!("  {}    {u}", t("Sur le réseau local", "On the local network"));
    }
    println!("\n  {}\n", t("Ctrl+C pour arrêter.", "Press Ctrl+C to stop."));

    let post = Arc::new(Post {
        hub: Mutex::new(Hub::new(Box::new(entropy), urls)),
        lines: Mutex::default(),
        next: AtomicU64::new(1),
        born: Instant::now(),
    });
    let clock = post.clone();
    tokio::spawn(async move {
        let mut beat = tokio::time::interval(Duration::from_millis(100));
        loop {
            beat.tick().await;
            clock.with_hub(|h, now| h.tick(now));
        }
    });

    let app = Router::new().route("/ws", get(join)).fallback(asset).with_state(post);
    // Sans cela, TCP retient les petits messages une quarantaine de millisecondes.
    let listener = listener.tap_io(|s| {
        let _ = s.set_nodelay(true);
    });
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            println!("  {}", t("À bientôt !", "See you soon!"));
            std::process::exit(0);
        })
        .await
        .unwrap();
}

async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some(file) = Site::get(path) else { return StatusCode::NOT_FOUND.into_response() };
    let kind = match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "woff2" => "font/woff2",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-cache")], file.data.into_owned()).into_response()
}

async fn join(State(post): State<Arc<Post>>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    // Un site tiers ouvert dans le même navigateur ne peut pas parler à la partie.
    let get = |k| headers.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    let (origin, host) = (get(header::ORIGIN), get(header::HOST));
    if !origin.is_empty() && origin.split("://").nth(1) != Some(host) {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(16 * 1024).on_upgrade(move |s| talk(post, s))
}

async fn talk(post: Arc<Post>, socket: WebSocket) {
    let conn = post.next.fetch_add(1, Ordering::Relaxed);
    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMsg>();
    post.lines.lock().unwrap().insert(conn, tx);
    let (mut sink, mut stream) = socket.split();
    let mut pulse = tokio::time::interval(Duration::from_secs(10));
    let mut heard = Instant::now();
    loop {
        tokio::select! {
            msg = rx.recv() => {
                let Some(msg) = msg else { break };
                let text = serde_json::to_string(&msg).unwrap();
                if sink.send(Message::Text(text.into())).await.is_err() { break }
            }
            _ = pulse.tick() => {
                // Un ordinateur mis en veille ne ferme pas sa connexion : on la détecte ici.
                if heard.elapsed() > Duration::from_secs(35) { break }
                if sink.send(Message::Ping(Default::default())).await.is_err() { break }
            }
            got = stream.next() => match got {
                Some(Ok(Message::Text(t))) => {
                    heard = Instant::now();
                    if let Ok(msg) = serde_json::from_str::<ClientMsg>(&t) {
                        post.with_hub(|h, now| h.handle(conn, msg, now));
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => heard = Instant::now(),
            }
        }
    }
    post.lines.lock().unwrap().remove(&conn);
    post.with_hub(|h, now| h.disconnect(conn, now));
}
