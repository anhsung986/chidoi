use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Document, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, Window,
};

fn set_root_css_var(doc: &Document, name: &str, val: &str) {
    if let Some(el) = doc.document_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = el.style().set_property(name, val);
    }
}

fn get_ls(w: &Window, key: &str) -> Option<String> {
    w.local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(key).ok().flatten())
        .filter(|v| !v.is_empty())
}

fn set_ls(w: &Window, key: &str, val: &str) {
    if let Ok(Some(s)) = w.local_storage() {
        let _ = s.set_item(key, val);
    }
}

fn remove_ls(w: &Window, key: &str) {
    if let Ok(Some(s)) = w.local_storage() {
        let _ = s.remove_item(key);
    }
}

fn toggle_menu(doc: &Document) {
    for id in ["mySidebar", "overlay", "menuBtn"] {
        if let Some(el) = doc.get_element_by_id(id) {
            let _ = el.class_list().toggle("active");
        }
    }
}

async fn embed_dialog(doc: &Document, message: &str, title: &str, is_confirm: bool) -> bool {
    let Some(overlay) = doc.get_element_by_id("customEmbedOverlay") else {
        return true;
    };
    let Some(ok_btn) = doc.get_element_by_id("customEmbedOkBtn") else {
        return true;
    };
    let cancel_btn = doc.get_element_by_id("customEmbedCancelBtn");

    if let Some(t) = doc.get_element_by_id("customEmbedTitle") {
        t.set_text_content(Some(title));
    }
    if let Some(m) = doc.get_element_by_id("customEmbedMsg") {
        m.set_text_content(Some(message));
    }
    if let Some(c) = cancel_btn.as_ref().and_then(|e| e.dyn_ref::<HtmlElement>()) {
        let _ = c.style().set_property("display", if is_confirm { "inline-block" } else { "none" });
    }
    let _ = overlay.class_list().add_1("active");

    let result = Rc::new(Cell::new(None::<bool>));
    let r_ok = result.clone();
    let r_cancel = result.clone();

    let cb_ok = Closure::once(Box::new(move || {
        r_ok.set(Some(true));
    }));
    let cb_cancel = Closure::once(Box::new(move || {
        r_cancel.set(Some(false));
    }));

    let _ = ok_btn.add_event_listener_with_callback("click", cb_ok.as_ref().unchecked_ref());
    if let Some(c) = cancel_btn.as_ref() {
        let _ = c.add_event_listener_with_callback("click", cb_cancel.as_ref().unchecked_ref());
    }

    let w = web_sys::window();
    while result.get().is_none() {
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            if let Some(win) = w.as_ref() {
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 30);
            }
        });
        let _ = JsFuture::from(promise).await;
    }

    let _ = ok_btn.remove_event_listener_with_callback("click", cb_ok.as_ref().unchecked_ref());
    if let Some(c) = cancel_btn.as_ref() {
        let _ = c.remove_event_listener_with_callback("click", cb_cancel.as_ref().unchecked_ref());
    }
    let _ = overlay.class_list().remove_1("active");

    result.get().unwrap_or(false)
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let w = web_sys::window().ok_or("no window")?;
    let doc = w.document().ok_or("no document")?;

    let saved_color = get_ls(&w, "app_theme_color");
    if let Some(ref c) = saved_color {
        set_root_css_var(&doc, "--app-primary-color", c);
    }

    let saved_font = get_ls(&w, "app_font_family");
    if let Some(ref f) = saved_font {
        set_root_css_var(&doc, "--app-font-family", f);
    }

    let logged_in_user = get_ls(&w, "loggedInUser");
    if logged_in_user.is_none() {
        let _ = w.location().set_href("auth.html");
        return Ok(());
    }

    if let Some(ref u) = logged_in_user {
        if let Some(inp) = doc.get_element_by_id("usernameInput").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
            inp.set_value(u);
        }
    }
    if let Some(ref c) = saved_color {
        if let Some(inp) = doc.get_element_by_id("themeColorInput").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
            inp.set_value(c);
        }
    }
    if let Some(ref f) = saved_font {
        if let Some(sel) = doc.get_element_by_id("fontSelect").and_then(|e| e.dyn_into::<HtmlSelectElement>().ok()) {
            sel.set_value(f);
        }
    }

    for id in ["menuBtn", "overlay"] {
        if let Some(el) = doc.get_element_by_id(id) {
            let d = doc.clone();
            let cb = Closure::wrap(Box::new(move || toggle_menu(&d)) as Box<dyn FnMut()>);
            let _ = el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }

    if let Ok(btns) = doc.query_selector_all(".color-btn") {
        for i in 0..btns.length() {
            if let Some(btn) = btns.item(i) {
                let hex = btn.get_attribute("data-color").unwrap_or_default();
                let d = doc.clone();
                let cb = Closure::wrap(Box::new(move || {
                    if !hex.is_empty() {
                        if let Some(inp) = d.get_element_by_id("themeColorInput").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                            inp.set_value(&hex);
                        }
                        set_root_css_var(&d, "--app-primary-color", &hex);
                    }
                }) as Box<dyn FnMut()>);
                let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }

    if let Some(form) = doc.get_element_by_id("settingsForm") {
        let (w_f, d_f) = (w.clone(), doc.clone());
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            let (w2, d2) = (w_f.clone(), d_f.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let new_name = d2.get_element_by_id("usernameInput")
                    .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                    .map(|i| i.value().trim().to_string())
                    .unwrap_or_default();
                let custom_color = d2.get_element_by_id("themeColorInput")
                    .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                    .map(|i| i.value().trim().to_string())
                    .unwrap_or_default();
                let selected_font = d2.get_element_by_id("fontSelect")
                    .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                    .map(|s| s.value())
                    .unwrap_or_default();

                if !new_name.is_empty() {
                    set_ls(&w2, "loggedInUser", &new_name);
                }
                if !custom_color.is_empty() {
                    set_ls(&w2, "app_theme_color", &custom_color);
                    set_root_css_var(&d2, "--app-primary-color", &custom_color);
                }
                if !selected_font.is_empty() {
                    set_ls(&w2, "app_font_family", &selected_font);
                    set_root_css_var(&d2, "--app-font-family", &selected_font);
                }

                embed_dialog(
                    &d2,
                    "Đã lưu các tùy chỉnh cài đặt thành công và đồng bộ cho toàn app! ✨",
                    "THÔNG BÁO",
                    false,
                )
                .await;
                let _ = w2.location().set_href("home.html");
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = form.add_event_listener_with_callback("submit", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(logout_el) = doc.get_element_by_id("logoutLink") {
        let (w_l, d_l) = (w.clone(), doc.clone());
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            let (w2, d2) = (w_l.clone(), d_l.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let ok = embed_dialog(
                    &d2,
                    "Bạn có chắc chắn muốn thoát hệ thống không?",
                    "XÁC NHẬN",
                    true,
                )
                .await;
                if ok {
                    remove_ls(&w2, "loggedInUser");
                    let _ = w2.location().set_href("auth.html");
                }
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = logout_el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    Ok(())
          }
                                         
