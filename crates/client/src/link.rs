//! D'où viennent les messages : du serveur, ou d'un salon local en solo.
//! Le reste du client ne voit pas la différence.
use crate::with_app;
use application::{ClientMsg, Hub, ServerMsg};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{MessageEvent, WebSocket};

pub enum Link {
    None,
    Net { ws: WebSocket, open: bool, waiting: Vec<ClientMsg> },
    Solo(Box<Hub>),
}

const ME: u64 = 1;

pub fn random() -> u64 {
    let r = || (js_sys::Math::random() * 4_294_967_296.0) as u64;
    r() << 32 | r()
}

impl Link {
    pub fn solo() -> Link {
        Link::Solo(Box::new(Hub::new(Box::new(random), vec![])))
    }

    pub fn connect() -> Link {
        let loc = web_sys::window().unwrap().location();
        let scheme = if loc.protocol().unwrap() == "https:" { "wss" } else { "ws" };
        let Ok(ws) = WebSocket::new(&format!("{scheme}://{}/ws", loc.host().unwrap())) else { return Link::None };
        // Chaque rappel vérifie qu'il parle bien de la connexion courante.
        let same = {
            let ws = ws.clone();
            move |l: &Link| matches!(l, Link::Net { ws: w, .. } if *w == ws)
        };
        let on_open = {
            let same = same.clone();
            Closure::<dyn Fn()>::new(move || {
                with_app(|a| {
                    if same(&a.link) {
                        if let Link::Net { ws, open, waiting } = &mut a.link {
                            *open = true;
                            for m in waiting.drain(..) {
                                let _ = ws.send_with_str(&serde_json::to_string(&m).unwrap());
                            }
                        }
                        a.connected();
                    }
                })
            })
        };
        let on_msg = {
            let same = same.clone();
            Closure::<dyn Fn(MessageEvent)>::new(move |e: MessageEvent| {
                let Some(text) = e.data().as_string() else { return };
                let Ok(msg) = serde_json::from_str::<ServerMsg>(&text) else { return };
                with_app(|a| {
                    if same(&a.link) {
                        a.inbox.push_back(msg);
                    }
                });
            })
        };
        let on_close = Closure::<dyn Fn()>::new(move || {
            with_app(|a| {
                if same(&a.link) {
                    a.link = Link::None;
                    a.cut_off();
                }
            })
        });
        ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        ws.set_onmessage(Some(on_msg.as_ref().unchecked_ref()));
        ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        on_open.forget();
        on_msg.forget();
        on_close.forget();
        Link::Net { ws, open: false, waiting: vec![] }
    }

    /// Envoie ; en solo, la réponse est immédiate.
    pub fn send(&mut self, msg: ClientMsg, now: f64) -> Vec<ServerMsg> {
        match self {
            Link::None => vec![],
            Link::Net { ws, open: true, .. } => {
                let _ = ws.send_with_str(&serde_json::to_string(&msg).unwrap());
                vec![]
            }
            Link::Net { waiting, .. } => {
                waiting.push(msg);
                vec![]
            }
            Link::Solo(hub) => hub.handle(ME, msg, now).into_iter().map(|m| m.1).collect(),
        }
    }

    pub fn tick(&mut self, now: f64) -> Vec<ServerMsg> {
        match self {
            Link::Solo(hub) => hub.tick(now).into_iter().map(|m| m.1).collect(),
            _ => vec![],
        }
    }

    pub fn close(&mut self) {
        if let Link::Net { ws, .. } = std::mem::replace(self, Link::None) {
            let _ = ws.close();
        }
    }
}
