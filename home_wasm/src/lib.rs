use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, Event, HtmlElement, Window};

fn get_ls(w: &Window, key: &str) -> Option<String> {
    w.local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(key).ok().flatten())
        .filter(|v| !v.is_empty())
}

fn remove_ls(w: &Window, key: &str) {
    if let Ok(Some(s)) = w.local_storage() {
        let _ = s.remove_item(key);
    }
}

fn set_root_css_var(doc: &Document, name: &str, val: &str) {
    if let Some(el) = doc.document_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = el.style().set_property(name, val);
    }
}

fn toggle_menu(doc: &Document) {
    for id in ["mySidebar", "overlay", "menuBtn"] {
        if let Some(el) = doc.get_element_by_id(id) {
            let _ = el.class_list().toggle("active");
        }
    }
}

fn show_logout_toast(w: &Window, doc: &Document) {
    let Some(toast) = doc.get_element_by_id("custom-toast") else { return };
    let Some(msg_el) = doc.get_element_by_id("toast-message") else { return };
    let Some(actions_el) = doc.get_element_by_id("toast-actions") else { return };

    msg_el.set_text_content(Some("Bạn có chắc chắn muốn thoát hệ thống không?"));
    actions_el.set_inner_html("");

    if let Ok(btn_cancel) = doc.create_element("button") {
        btn_cancel.set_class_name("toast-btn cancel");
        btn_cancel.set_text_content(Some("Hủy"));
        let t_c = toast.clone();
        let cb_c = Closure::wrap(Box::new(move || {
            let _ = t_c.class_list().remove_1("show");
        }) as Box<dyn FnMut()>);
        let _ = btn_cancel.add_event_listener_with_callback("click", cb_c.as_ref().unchecked_ref());
        cb_c.forget();
        let _ = actions_el.append_child(&btn_cancel);
    }

    if let Ok(btn_ok) = doc.create_element("button") {
        btn_ok.set_class_name("toast-btn confirm");
        btn_ok.set_text_content(Some("Xác nhận"));
        let (w_ok, t_ok) = (w.clone(), toast.clone());
        let cb_ok = Closure::wrap(Box::new(move || {
            let _ = t_ok.class_list().remove_1("show");
            remove_ls(&w_ok, "loggedInUser");
            let _ = w_ok.location().set_href("auth.html");
        }) as Box<dyn FnMut()>);
        let _ = btn_ok.add_event_listener_with_callback("click", cb_ok.as_ref().unchecked_ref());
        cb_ok.forget();
        let _ = actions_el.append_child(&btn_ok);
    }

    let _ = toast.class_list().add_1("show");
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let w = web_sys::window().ok_or("no window")?;
    let doc = w.document().ok_or("no document")?;

    if let Some(c) = get_ls(&w, "app_theme_color") {
        set_root_css_var(&doc, "--app-primary-color", &c);
    }
    if let Some(f) = get_ls(&w, "app_font_family") {
        set_root_css_var(&doc, "--app-font-family", &f);
    }

    let Some(user) = get_ls(&w, "loggedInUser") else {
        let _ = w.location().set_href("auth.html");
        return Ok(());
    };

    if let Some(disp) = doc.get_element_by_id("userDisplay") {
        disp.set_text_content(Some(&user));
    }

    for id in ["menuBtn", "overlay"] {
        if let Some(el) = doc.get_element_by_id(id) {
            let d = doc.clone();
            let cb = Closure::wrap(Box::new(move || toggle_menu(&d)) as Box<dyn FnMut()>);
            let _ = el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }

    for id in ["logoutBtn", "sidebarLogoutLink"] {
        if let Some(el) = doc.get_element_by_id(id) {
            let (w_l, d_l) = (w.clone(), doc.clone());
            let cb = Closure::wrap(Box::new(move |ev: Event| {
                ev.prevent_default();
                show_logout_toast(&w_l, &d_l);
            }) as Box<dyn FnMut(Event)>);
            let _ = el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }

    Ok(())
}
