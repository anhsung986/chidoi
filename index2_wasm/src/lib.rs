use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement, Window};

const TOTAL_DURATION_MS: f64 = 2800.0;
const SPINNER_DURATION_MS: i32 = 1100;

fn schedule_ms(w: &Window, ms: i32, cb: Closure<dyn FnMut()>) -> Result<(), JsValue> {
    w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms)?;
    cb.forget();
    Ok(())
}

fn render_percent(doc: &Document, pct: u32) {
    if let Some(el) = doc
        .get_element_by_id("progressFill")
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
    {
        let _ = el.style().set_property("width", &format!("{pct}%"));
    }
    if let Some(el) = doc.get_element_by_id("percentText") {
        el.set_text_content(Some(&format!("{pct}%")));
    }
    if let Some(bar) = doc.query_selector("[role=\"progressbar\"]").ok().flatten() {
        let _ = bar.set_attribute("aria-valuenow", &pct.to_string());
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let w = web_sys::window().ok_or("no window")?;
    let doc = w.document().ok_or("no document")?;
    let started_at = w.performance().map(|p| p.now()).unwrap_or(0.0);

    if let Some(splash) = doc.get_element_by_id("splashContainer") {
        splash.class_list().add_1("is-visible")?;
    }
    render_percent(&doc, 0);

    let current_pct = Rc::new(Cell::new(0u32));
    let opened = Rc::new(Cell::new(false));
    let step_holder: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
    let step_ref = step_holder.clone();

    let w_loop = w.clone();
    let d_loop = doc.clone();
    *step_holder.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        if opened.get() {
            return;
        }
        let now = web_sys::window()
            .and_then(|win| win.performance())
            .map(|p| p.now())
            .unwrap_or(0.0);
        let elapsed = now - started_at;
        let cur = current_pct.get();

        if elapsed >= TOTAL_DURATION_MS || cur >= 100 {
            current_pct.set(100);
            render_percent(&d_loop, 100);

            if let Some(p_item) = d_loop.get_element_by_id("progressItem") {
                let _ = p_item.class_list().remove_1("is-active");
            }

            let w_spin = w_loop.clone();
            let d_spin = d_loop.clone();
            let op_spin = opened.clone();

            let to_spinner = Closure::once(Box::new(move || {
                if let Some(s_item) = d_spin.get_element_by_id("spinnerItem") {
                    let _ = s_item.class_list().add_1("is-active");
                }
                let go_next = Closure::once(Box::new(move || {
                    if !op_spin.get() {
                        op_spin.set(true);
                        let _ = w_spin.location().replace("./auth.html");
                    }
                }));
                let _ = schedule_ms(&w_loop, SPINNER_DURATION_MS, go_next);
            }));
            let _ = schedule_ms(&w_loop, 160, to_spinner);
            return;
        }

        let time_prog = (elapsed / TOTAL_DURATION_MS).min(1.0);
        let max_allowed = ((time_prog * 100.0) as u32 + 6).min(99);
        let step_val = ((js_sys::Math::random() * 9.0) as u32) + 1;
        let next_val = max_allowed.min(cur + step_val);

        if next_val > cur {
            current_pct.set(next_val);
            render_percent(&d_loop, next_val);
        }

        let next_delay = (((js_sys::Math::random() * 210.0) as i32) + 130).max(50);
        if let Some(cb) = step_ref.borrow_mut().take() {
            let _ = schedule_ms(&w_loop, next_delay, cb);
        }
    }) as Box<dyn FnMut()>));

    if let Some(cb) = step_holder.borrow_mut().take() {
        schedule_ms(&w, 120, cb)?;
    }

    Ok(())
}
