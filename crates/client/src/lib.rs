//! Client Volcano : tout le jeu côté navigateur, compilé en Wasm.
#![cfg(target_arch = "wasm32")]

mod app;
mod fauna;
mod gl;
mod icons;
mod lang;
mod link;
mod math;
mod mesh;
mod models;
mod scene;
mod sound;
mod synth;
mod ui;

use app::App;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Element, HtmlCanvasElement, HtmlInputElement, KeyboardEvent, PointerEvent, WheelEvent};

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Accès unique à l'état ; un événement qui surviendrait pendant un autre est ignoré.
pub fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|a| {
        if let Ok(mut a) = a.try_borrow_mut() {
            if let Some(a) = a.as_mut() {
                f(a);
            }
        }
    });
}

fn listen<E: JsCast + 'static>(target: &web_sys::EventTarget, kind: &str, f: impl Fn(E) + 'static) {
    let c = Closure::<dyn Fn(web_sys::Event)>::new(move |e: web_sys::Event| f(e.unchecked_into()));
    target.add_event_listener_with_callback(kind, c.as_ref().unchecked_ref()).unwrap();
    c.forget();
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    let win = web_sys::window().unwrap();
    let doc = win.document().unwrap();
    lang::choose(lang::Lang::detect(&app::recall("langue")));
    // La police sert aussi à graver les galets : on l'attend avant de peindre l'atlas.
    let ready = doc.fonts().load("800 40px \"Bricolage Grotesque\"");
    let go = Closure::<dyn FnMut(JsValue)>::new(|_| {
        if let Err(e) = boot() {
            let doc = web_sys::window().unwrap().document().unwrap();
            doc.get_element_by_id("page").unwrap().set_inner_html(
                &format!(
                "<div class='sheet'><h1>Volcano</h1><p>{}</p></div>",
                lang::t(
                    "Ce navigateur n'arrive pas à afficher la 3D (WebGL 2). Essaie avec une version récente de Chrome, Firefox, Edge ou Safari, et vérifie que l'accélération matérielle est activée.",
                    "This browser can't display 3D (WebGL 2). Try a recent version of Chrome, Firefox, Edge or Safari, and check that hardware acceleration is turned on.",
                )
            ),
            );
            let _ = doc.body().unwrap().set_attribute("data-erreur", &format!("{e:?}"));
        }
    });
    let _ = ready.then2(&go, &go);
    go.forget();
    Ok(())
}

fn boot() -> Result<(), JsValue> {
    let win = web_sys::window().unwrap();
    let doc = win.document().unwrap();
    let canvas: HtmlCanvasElement = doc.get_element_by_id("sea").unwrap().dyn_into()?;
    let app = App::new(canvas.clone())?;
    APP.with(|a| *a.borrow_mut() = Some(app));

    listen(&canvas, "pointerdown", {
        let canvas = canvas.clone();
        move |e: PointerEvent| {
            let _ = canvas.set_pointer_capture(e.pointer_id());
            if let Some(el) = web_sys::window().unwrap().document().unwrap().active_element() {
                let _ = el.unchecked_into::<web_sys::HtmlElement>().blur();
            }
            with_app(|a| a.press(e.client_x() as f32, e.client_y() as f32))
        }
    });
    listen(&canvas, "pointermove", |e: PointerEvent| with_app(|a| a.point(e.client_x() as f32, e.client_y() as f32)));
    listen(&canvas, "pointerup", |e: PointerEvent| with_app(|a| a.release(e.client_x() as f32, e.client_y() as f32)));
    listen(&canvas, "pointerleave", |_: PointerEvent| with_app(|a| a.leave()));
    listen(&canvas, "contextmenu", |e: web_sys::Event| e.prevent_default());
    listen(&canvas, "wheel", |e: WheelEvent| {
        e.prevent_default();
        with_app(|a| a.zoom(e.delta_y() as f32))
    });
    listen(&doc, "click", |e: web_sys::Event| {
        let Some(el) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(b)) = el.closest("[data-do]") {
            if let Some(cmd) = b.get_attribute("data-do") {
                with_app(|a| a.command(&cmd));
            }
        }
    });
    listen(&doc, "keydown", |e: KeyboardEvent| {
        let field = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
        match (e.key().as_str(), field) {
            ("Enter", Some(f)) => {
                if let Some(cmd) = f.get_attribute("data-enter") {
                    with_app(|a| a.command(&cmd));
                }
            }
            ("Escape", _) => with_app(|a| a.command("close")),
            _ => {}
        }
    });

    let tick: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::default();
    let again = tick.clone();
    *tick.borrow_mut() = Some(Closure::new(move |ms: f64| {
        with_app(|a| a.frame(ms / 1000.0));
        let _ = web_sys::window().unwrap().request_animation_frame(again.borrow().as_ref().unwrap().as_ref().unchecked_ref());
    }));
    win.request_animation_frame(tick.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;
    // Un onglet en arrière-plan ne reçoit plus d'images : on continue à suivre la partie.
    let beat = Closure::<dyn Fn()>::new(|| with_app(|a| a.background_beat()));
    win.set_interval_with_callback_and_timeout_and_arguments_0(beat.as_ref().unchecked_ref(), 1000)?;
    beat.forget();
    Ok(())
}
