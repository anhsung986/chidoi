use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement, Window};

const TOTAL_DURATION_MS: f64 = 2800.0;
const SPINNER_DURATION_MS: i32 = 1100;

fn set_timeout_ms(window: &Window, ms: i32, cb: Closure<dyn FnMut()>) -> Result<(), JsValue> {
    window.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms)?;
    cb.forget();
    Ok(())
}

fn render_percent(doc: &Document, pct: u32) -> Result<(), JsValue> {
    if let Some(fill) = doc.get_element_by_id("progressFill") {
        let el: HtmlElement = fill.dyn_into()?;
        el.style().set_property("width", &format!("{pct}%"))?;
    }
    if let Some(text) = doc.get_element_by_id("percentText") {
        text.set_text_content(Some(&format!("{pct}%")));
    }
    if let Some(bar) = doc.query_selector("[role=\"progressbar\"]")? {
        bar.set_attribute("aria-valuenow", &pct.to_string())?;
    }
    Ok(())
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let doc = window.document().ok_or("no document")?;
    let perf = window.performance().ok_or("no performance")?;

    if let Some(splash) = doc.get_element_by_id("splashContainer") {
        splash.class_list().add_1("is-visible")?;
    }
    render_percent(&doc, 0)?;

    let started_at = perf.now();
    let current_pct = Rc::new(Cell::new(0u32));
    let opened = Rc::new(Cell::new(false));

    let w_step = window.clone();
    let d_step = doc.clone();
    let pct_ref = current_pct.clone();
    let opened_ref = opened.clone();

    let step_fn: Rc<std::cell::RefCell<Option<Closure<dyn FnMut()>>>> =
        Rc::new(std::cell::RefCell::new(None));
    let step_fn_clone = step_fn.clone();

    *step_fn.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        if opened_ref.get() {
            return;
        }
        let now = web_sys::window().and_then(|w| w.performance()).map(|p| p.now()).unwrap_or(0.0);
        let elapsed = now - started_at;
        let cur = pct_ref.get();

        if elapsed >= TOTAL_DURATION_MS || cur >= 100 {
            pct_ref.set(100);
            let _ = render_percent(&d_step, 100);

            if let Some(p_item) = d_step.get_element_by_id("progressItem") {
                let _ = p_item.class_list().remove_1("is-active");
            }

            let w_spin = w_step.clone();
            let d_spin = d_step.clone();
            let op_spin = opened_ref.clone();

            let to_spinner = Closure::once(Box::new(move || {
                if let Some(s_item) = d_spin.get_element_by_id("spinnerItem") {
                    let _ = s_item.class_list().add_1("is-active");
                }
                let w_nav = w_spin.clone();
                let go = Closure::once(Box::new(move || {
                    if !op_spin.get() {
                        op_spin.set(true);
                        let _ = w_nav.location().replace("./auth.html");
                    }
                }));
                let _ = set_timeout_ms(&w_spin, SPINNER_DURATION_MS, go);
            }));
            let _ = set_timeout_ms(&w_step, 160, to_spinner);
            return;
        }

        let time_prog = (elapsed / TOTAL_DURATION_MS).min(1.0);
        let max_allowed = ((time_prog * 100.0) as u32 + 6).min(99);
        let rand_byte = js_sys::Math::random();
        let step_val = ((rand_byte * 9.0) as u32) + 1;
        let next_val = max_allowed.min(cur + step_val);

        if next_val > cur {
            pct_ref.set(next_val);
            let _ = render_percent(&d_step, next_val);
        }

        let next_delay = (((js_sys::Math::random() * 210.0) as i32) + 130).max(50);
        if let Some(cb) = step_fn_clone.borrow_mut().take() {
            let _ = set_timeout_ms(&w_step, next_delay, cb);
        }
    }) as Box<dyn FnMut()>));

    if let Some(cb) = step_fn.borrow_mut().take() {
        set_timeout_ms(&window, 120, cb)?;
    }

    Ok(())
}
