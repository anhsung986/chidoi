use serde::Deserialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Document, HtmlElement, Window};

const CURRENT_VERSION: &str = "5.8";
const VERSION_URL: &str = "https://raw.githubusercontent.com/anhsung986/chidoi/main/version.json";

#[derive(Deserialize)]
struct VersionData {
    version: Option<String>,
    #[serde(rename = "updateUrl")]
    update_url: Option<String>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn remove_by_id(doc: &Document, id: &str) {
    if let Some(el) = doc.get_element_by_id(id) { el.remove(); }
}

fn show_update_modal(w: &Window, doc: &Document, ver: &str, url: Option<String>) {
    if doc.get_element_by_id("updateModal").is_some() { return; }
    let Some(body) = doc.body() else { return };
    let v = esc(ver);
    let _ = body.insert_adjacent_html("beforeend", &format!(
        r#"<div class="custom-modal" id="updateModal"><div class="custom-modal-content">
          <h3>✨ Đã có phiên bản mới!</h3>
          <p style="text-align:center;">Phiên bản mới <b>v{v}</b> đã sẵn sàng. Bạn có muốn tải phiên bản mới không?</p>
          <div class="modal-actions">
            <button class="btn-modal-secondary" id="btnDismissUpdate">Để sau</button>
            <button class="btn-modal-primary" id="btnDoUpdate">Tải ngay</button>
          </div>
        </div></div>"#
    ));

    if let Some(b) = doc.get_element_by_id("btnDismissUpdate") {
        let (w2, d2) = (w.clone(), doc.clone());
        let cb = Closure::once(Box::new(move || {
            if let Ok(Some(ss)) = w2.session_storage() { let _ = ss.set_item("skip_update", "true"); }
            remove_by_id(&d2, "updateModal");
        }));
        let _ = b.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(b) = doc.get_element_by_id("btnDoUpdate") {
        let w2 = w.clone();
        let cb = Closure::once(Box::new(move || match url {
            Some(u) if !u.is_empty() => { let _ = w2.location().set_href(&u); }
            _ => { let _ = w2.location().reload(); }
        }));
        let _ = b.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

async fn check_updates(w: Window, doc: Document) {
    let ts = js_sys::Date::now() as u64;
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&format!("{VERSION_URL}?t={ts}"))).await else { return };
    let Ok(resp) = rv.dyn_into::<web_sys::Response>() else { return };
    if !resp.ok() { return; }
    let Ok(tp) = resp.text() else { return };
    let Ok(tv) = JsFuture::from(tp).await else { return };
    let Some(raw) = tv.as_string() else { return };
    let Ok(data) = serde_json::from_str::<VersionData>(&raw) else { return };
    let Some(ver) = data.version else { return };
    if ver == CURRENT_VERSION { return; }

    let key = format!("update_shown_v_{ver}");
    let ls = w.local_storage().ok().flatten();
    let ss = w.session_storage().ok().flatten();
    let shown = ls.as_ref().and_then(|s| s.get_item(&key).ok().flatten()).as_deref() == Some("true");
    let skipped = ss.as_ref().and_then(|s| s.get_item("skip_update").ok().flatten()).as_deref() == Some("true");
    if shown || skipped { return; }
    if let Some(s) = ls { let _ = s.set_item(&key, "true"); }
    show_update_modal(&w, &doc, &ver, data.update_url);
}

fn request_onesignal_permission(w: &Window) {
    let arr = js_sys::Reflect::get(w, &JsValue::from_str("OneSignalDeferred"))
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Array>().ok());
    let cb = Closure::once(Box::new(move |os: JsValue| {
        if let Ok(n) = js_sys::Reflect::get(&os, &JsValue::from_str("Notifications")) {
            if let Ok(f) = js_sys::Reflect::get(&n, &JsValue::from_str("requestPermission"))
                .and_then(|x| x.dyn_into::<js_sys::Function>())
            {
                let _ = f.call0(&n);
            }
        }
    }));
    if let Some(a) = arr { let _ = a.push(&cb.as_ref().unchecked_ref()); }
    cb.forget();
}

fn show_notif_modal(w: &Window, doc: &Document) {
    let prompted = w.local_storage().ok().flatten()
        .and_then(|s| s.get_item("notification_prompted").ok().flatten())
        .as_deref() == Some("true");
    if prompted || doc.get_element_by_id("notificationModal").is_some() { return; }
    let Some(body) = doc.body() else { return };

    let _ = body.insert_adjacent_html("beforeend", r#"<div class="custom-modal" id="notificationModal"><div class="custom-modal-content">
      <h3 class="iam-title">Bật thông báo</h3>
      <ul class="iam-list">
        <li>Nhận bản tóm tắt những việc bạn đã làm trong tuần qua và mức độ đạt được.</li>
        <li>Nhận thông báo khi bạn nhận được phản hồi hoặc điểm số.</li>
        <li>Nhận lời nhắc để hoàn thành các mục tiêu và nhiệm vụ hàng tuần của bạn.</li>
      </ul>
      <div class="modal-actions">
        <button class="btn-modal-secondary" id="btnDismissNotif">Để sau</button>
        <button class="btn-modal-primary" id="btnAllowNotif">Cho phép</button>
      </div>
    </div></div>"#);

    if let Some(b) = doc.get_element_by_id("btnDismissNotif") {
        let (w2, d2) = (w.clone(), doc.clone());
        let cb = Closure::once(Box::new(move || {
            if let Ok(Some(s)) = w2.local_storage() { let _ = s.set_item("notification_prompted", "true"); }
            remove_by_id(&d2, "notificationModal");
        }));
        let _ = b.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(b) = doc.get_element_by_id("btnAllowNotif") {
        let (w2, d2) = (w.clone(), doc.clone());
        let cb = Closure::once(Box::new(move || {
            if let Ok(Some(s)) = w2.local_storage() { let _ = s.set_item("notification_prompted", "true"); }
            remove_by_id(&d2, "notificationModal");
            request_onesignal_permission(&w2);
        }));
        let _ = b.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let w = web_sys::window().ok_or("no window")?;
    let doc = w.document().ok_or("no document")?;

    if let Ok(Some(ls)) = w.local_storage() {
        if let Ok(Some(c)) = ls.get_item("app_theme_color") {
            if !c.is_empty() {
                if let Some(el) = doc.document_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                    let _ = el.style().set_property("--app-primary-color", &c);
                }
            }
        }
        if let Ok(Some(u)) = ls.get_item("loggedInUser") {
            if !u.is_empty() {
                let _ = w.location().set_href("home");
                return Ok(());
            }
        }
    }

    let (w_u, d_u) = (w.clone(), doc.clone());
    wasm_bindgen_futures::spawn_local(async move { check_updates(w_u, d_u).await; });

    let (w_n, d_n) = (w.clone(), doc);
    let cb = Closure::once(Box::new(move || show_notif_modal(&w_n, &d_n)));
    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), 1500);
    cb.forget();
    Ok(())
    }
