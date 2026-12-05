use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Document, Headers, HtmlElement, HtmlInputElement, HtmlTextAreaElement, RequestInit, RequestMode,
    Response, Window,
};

const DB_NOTIFY_URL: &str = "https://thongbao-e6205-default-rtdb.firebaseio.com/notifications";
const ADMIN_KEY: &str = "sungtuananh";

#[derive(Deserialize, Clone, Default)]
struct NotificationItem {
    time: Option<String>,
    text: Option<String>,
    #[serde(rename = "createdAt")]
    created_at: Option<f64>,
}

#[derive(Serialize)]
struct NewNotificationPayload<'a> {
    time: &'a str,
    text: &'a str,
    #[serde(rename = "createdAt")]
    created_at: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModalKind {
    Alert,
    Confirm,
    Prompt,
}

#[derive(Clone)]
struct PendingModal {
    kind: ModalKind,
    on_done: Rc<RefCell<Option<Box<dyn FnOnce(Option<String>)>>>>,
}

fn get_ls(w: &Window, key: &str) -> Option<String> {
    w.local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(key).ok().flatten())
        .filter(|v| !v.is_empty())
}

fn set_root_css_var(doc: &Document, name: &str, val: &str) {
    if let Some(el) = doc.document_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = el.style().set_property(name, val);
    }
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn open_modal<F>(
    doc: &Document,
    pending: &Rc<RefCell<Option<PendingModal>>>,
    kind: ModalKind,
    title: &str,
    message: &str,
    cb: F,
) where
    F: FnOnce(Option<String>) + 'static,
{
    if let Some(t_el) = doc.get_element_by_id("customEmbedTitle") {
        t_el.set_text_content(Some(title));
    }
    if let Some(m_el) = doc.get_element_by_id("customEmbedMsg") {
        m_el.set_text_content(Some(message));
    }

    let inp = doc.get_element_by_id("customEmbedInput");
    let cancel_btn = doc.get_element_by_id("customEmbedCancelBtn");

    if let Some(i) = inp.as_ref().and_then(|e| e.dyn_ref::<HtmlInputElement>()) {
        i.set_value("");
    }
    if let Some(i_el) = inp.and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let disp = if kind == ModalKind::Prompt { "block" } else { "none" };
        let _ = i_el.style().set_property("display", disp);
        if kind == ModalKind::Prompt {
            let _ = i_el.focus();
        }
    }

    if let Some(c_el) = cancel_btn.and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let disp = if kind == ModalKind::Alert {
            "none"
        } else {
            "inline-block"
        };
        let _ = c_el.style().set_property("display", disp);
    }

    *pending.borrow_mut() = Some(PendingModal {
        kind,
        on_done: Rc::new(RefCell::new(Some(Box::new(cb)))),
    });

    if let Some(ov) = doc.get_element_by_id("customEmbedOverlay") {
        let _ = ov.class_list().add_1("active");
    }
}

fn close_modal(doc: &Document, pending: &Rc<RefCell<Option<PendingModal>>>, result: Option<String>) {
    if let Some(ov) = doc.get_element_by_id("customEmbedOverlay") {
        let _ = ov.class_list().remove_1("active");
    }
    let taken = pending.borrow_mut().take();
    if let Some(m) = taken {
        let f_opt = m.on_done.borrow_mut().take();
        if let Some(f) = f_opt {
            f(result);
        }
    }
}

fn render_notifications(
    doc: &Document,
    data_map: Option<&HashMap<String, NotificationItem>>,
    is_admin: bool,
    w: &Window,
    pending_modal: &Rc<RefCell<Option<PendingModal>>>,
) {
    let Some(list) = doc.get_element_by_id("notifyList") else { return };

    let Some(map) = data_map.filter(|m| !m.is_empty()) else {
        list.set_inner_html(
            r#"<div class="notify-item">
              <span class="notify-time">Hệ Thống • Vừa xong</span>
              <p class="notify-content">Chưa có thông báo nào. Bấm "Chế độ Admin" bên dưới để đăng thông báo đầu tiên! 🎉</p>
            </div>"#,
        );
        return;
    };

    let mut items: Vec<(String, NotificationItem)> =
        map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    items.sort_by(|a, b| {
        let ta = a.1.created_at.unwrap_or(0.0);
        let tb = b.1.created_at.unwrap_or(0.0);
        tb.partial_cmp(&ta).unwrap_or(std::cmp::Ordering::Equal)
    });

    let del_display = if is_admin { "block" } else { "none" };
    let mut html_out = String::new();

    for (id, item) in &items {
        let time_str = esc_html(item.time.as_deref().unwrap_or(""));
        let text_str = esc_html(item.text.as_deref().unwrap_or(""));
        let safe_id = esc_html(id);

        html_out.push_str(&format!(
            r#"<div class="notify-item">
              <span class="notify-time">⏱ {time_str}</span>
              <p class="notify-content">{text_str}</p>
              <button type="button" class="btn-delete-item" style="display: {del_display}" data-id="{safe_id}">🗑</button>
            </div>"#
        ));
    }

    list.set_inner_html(&html_out);

    if let Ok(btns) = list.query_selector_all(".btn-delete-item") {
        for i in 0..btns.length() {
            if let Some(btn) = btns.item(i) {
                let item_id = btn.get_attribute("data-id").unwrap_or_default();
                let (w_d, d_d, p_d) = (w.clone(), doc.clone(), pending_modal.clone());
                let cb = Closure::wrap(Box::new(move || {
                    let (w2, d2, p2, id2) = (w_d.clone(), d_d.clone(), p_d.clone(), item_id.clone());
                    open_modal(
                        &d2,
                        &p2,
                        ModalKind::Confirm,
                        "XÁC NHẬN",
                        "Bạn có chắc chắn muốn xóa thông báo này không?",
                        move |res| {
                            if res.as_deref() == Some("ok") {
                                wasm_bindgen_futures::spawn_local(async move {
                                    delete_notification(&w2, &d2, &p2, &id2).await;
                                });
                            }
                        },
                    );
                }) as Box<dyn FnMut()>);
                let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }
}

async fn fetch_notifications_once(
    w: &Window,
    doc: &Document,
    cached_map: &Rc<RefCell<Option<HashMap<String, NotificationItem>>>>,
    is_admin: &Rc<RefCell<bool>>,
    pending_modal: &Rc<RefCell<Option<PendingModal>>>,
) {
    let url = format!("{DB_NOTIFY_URL}.json");
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&url)).await else { return };
    let Ok(resp) = rv.dyn_into::<Response>() else { return };
    if !resp.ok() { return; }
    let Ok(tp) = resp.text() else { return };
    let Ok(tv) = JsFuture::from(tp).await else { return };
    let raw = tv.as_string().unwrap_or_default();
    let trimmed = raw.trim();

    if trimmed.is_empty() || trimmed == "null" {
        *cached_map.borrow_mut() = None;
        render_notifications(doc, None, *is_admin.borrow(), w, pending_modal);
        return;
    }

    if let Ok(map) = serde_json::from_str::<HashMap<String, NotificationItem>>(trimmed) {
        let adm = *is_admin.borrow();
        *cached_map.borrow_mut() = Some(map.clone());
        render_notifications(doc, Some(&map), adm, w, pending_modal);
    }
}

async fn post_notification(
    w: &Window,
    doc: &Document,
    pending_modal: &Rc<RefCell<Option<PendingModal>>>,
    cached_map: &Rc<RefCell<Option<HashMap<String, NotificationItem>>>>,
    is_admin: &Rc<RefCell<bool>>,
) {
    let text = doc
        .get_element_by_id("notifyInput")
        .and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok())
        .map(|t| t.value().trim().to_string())
        .unwrap_or_default();

    if text.is_empty() {
        open_modal(
            doc,
            pending_modal,
            ModalKind::Alert,
            "THÔNG BÁO",
            "Vui lòng nhập nội dung!",
            |_| {},
        );
        return;
    }

    let now = js_sys::Date::new_0();
    let time_string = format!(
        "{}/{}/{} lúc {:02}:{:02}",
        now.get_date(),
        now.get_month() + 1,
        now.get_full_year(),
        now.get_hours(),
        now.get_minutes()
    );

    let payload = NewNotificationPayload {
        time: &time_string,
        text: &text,
        created_at: js_sys::Date::now(),
    };

    let Ok(body_str) = serde_json::to_string(&payload) else {
        open_modal(
            doc,
            pending_modal,
            ModalKind::Alert,
            "THÔNG BÁO",
            "❌ Lỗi mã hóa dữ liệu thông báo.",
            |_| {},
        );
        return;
    };

    let headers = match Headers::new() {
        Ok(h) => h,
        Err(_) => return,
    };
    let _ = headers.set("Content-Type", "application/json");

    let opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_headers(&headers);
    opts.set_body(&JsValue::from_str(&body_str));

    let url = format!("{DB_NOTIFY_URL}.json");
    match JsFuture::from(w.fetch_with_str_and_init(&url, &opts)).await {
        Ok(rv) => {
            if let Ok(resp) = rv.dyn_into::<Response>() {
                if resp.ok() {
                    if let Some(ta) = doc
                        .get_element_by_id("notifyInput")
                        .and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok())
                    {
                        ta.set_value("");
                    }
                    fetch_notifications_once(w, doc, cached_map, is_admin, pending_modal).await;
                    open_modal(
                        doc,
                        pending_modal,
                        ModalKind::Alert,
                        "THÔNG BÁO",
                        "🎉 Đã đăng thông báo lên Firebase thành công!",
                        |_| {},
                    );
                } else {
                    open_modal(
                        doc,
                        pending_modal,
                        ModalKind::Alert,
                        "THÔNG BÁO",
                        "❌ Lỗi khi đăng thông báo lên máy chủ.",
                        |_| {},
                    );
                }
            }
        }
        Err(err) => {
            let msg = err.as_string().unwrap_or_else(|| "Không thể kết nối".to_string());
            open_modal(
                doc,
                pending_modal,
                ModalKind::Alert,
                "THÔNG BÁO",
                &format!("❌ Lỗi: {msg}"),
                |_| {},
            );
        }
    }
}

async fn delete_notification(
    w: &Window,
    doc: &Document,
    pending_modal: &Rc<RefCell<Option<PendingModal>>>,
    id: &str,
) {
    let encoded_id = js_sys::encode_uri_component(id)
        .as_string()
        .unwrap_or_else(|| id.to_string());
    let url = format!("{DB_NOTIFY_URL}/{encoded_id}.json");

    let opts = RequestInit::new();
    opts.set_method("DELETE");
    opts.set_mode(RequestMode::Cors);

    match JsFuture::from(w.fetch_with_str_and_init(&url, &opts)).await {
        Ok(rv) => {
            if let Ok(resp) = rv.dyn_into::<Response>() {
                if !resp.ok() {
                    open_modal(
                        doc,
                        pending_modal,
                        ModalKind::Alert,
                        "THÔNG BÁO",
                        "❌ Lỗi khi xóa thông báo trên máy chủ.",
                        |_| {},
                    );
                }
            }
        }
        Err(err) => {
            let msg = err.as_string().unwrap_or_else(|| "Không thể kết nối".to_string());
            open_modal(
                doc,
                pending_modal,
                ModalKind::Alert,
                "THÔNG BÁO",
                &format!("❌ Lỗi khi xóa: {msg}"),
                |_| {},
            );
        }
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let w = web_sys::window().ok_or("no window")?;
    let doc = w.document().ok_or("no document")?;

    if get_ls(&w, "loggedInUser").is_none() {
        let _ = w.location().set_href("auth.html");
        return Ok(());
    }

    if let Some(c) = get_ls(&w, "app_theme_color") {
        set_root_css_var(&doc, "--app-primary-color", &c);
    }
    if let Some(f) = get_ls(&w, "app_font_family") {
        set_root_css_var(&doc, "--app-font-family", &f);
    }

    let pending_modal: Rc<RefCell<Option<PendingModal>>> = Rc::new(RefCell::new(None));
    let cached_map: Rc<RefCell<Option<HashMap<String, NotificationItem>>>> = Rc::new(RefCell::new(None));
    let is_admin: Rc<RefCell<bool>> = Rc::new(RefCell::new(false));

    if let Some(ok_btn) = doc.get_element_by_id("customEmbedOkBtn") {
        let (d_ok, p_ok) = (doc.clone(), pending_modal.clone());
        let cb = Closure::wrap(Box::new(move || {
            let kind = p_ok.borrow().as_ref().map(|m| m.kind);
            let res = match kind {
                Some(ModalKind::Prompt) => d_ok
                    .get_element_by_id("customEmbedInput")
                    .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                    .map(|i| i.value()),
                Some(ModalKind::Confirm) | Some(ModalKind::Alert) => Some("ok".to_string()),
                None => None,
            };
            close_modal(&d_ok, &p_ok, res);
        }) as Box<dyn FnMut()>);
        let _ = ok_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(cancel_btn) = doc.get_element_by_id("customEmbedCancelBtn") {
        let (d_ca, p_ca) = (doc.clone(), pending_modal.clone());
        let cb = Closure::wrap(Box::new(move || {
            close_modal(&d_ca, &p_ca, None);
        }) as Box<dyn FnMut()>);
        let _ = cancel_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(trig) = doc.get_element_by_id("adminTrigger") {
        let (d_tr, p_tr, adm_tr, map_tr, w_tr) = (
            doc.clone(),
            pending_modal.clone(),
            is_admin.clone(),
            cached_map.clone(),
            w.clone(),
        );
        let cb = Closure::wrap(Box::new(move || {
            let (d2, p2, a2, m2, w2) = (
                d_tr.clone(),
                p_tr.clone(),
                adm_tr.clone(),
                map_tr.clone(),
                w_tr.clone(),
            );
            open_modal(
                &d2,
                &p2,
                ModalKind::Prompt,
                "QUYỀN QUẢN TRỊ",
                "Nhập mật mã để kích hoạt tính năng đăng bài:",
                move |pass_opt| {
                    if let Some(pass) = pass_opt {
                        if pass == ADMIN_KEY {
                            *a2.borrow_mut() = true;
                            if let Some(panel) = d2
                                .get_element_by_id("adminPanel")
                                .and_then(|e| e.dyn_into::<HtmlElement>().ok())
                            {
                                let _ = panel.style().set_property("display", "block");
                            }
                            let cur_map = m2.borrow().clone();
                            render_notifications(&d2, cur_map.as_ref(), true, &w2, &p2);
                            open_modal(
                                &d2,
                                &p2,
                                ModalKind::Alert,
                                "THÔNG BÁO",
                                "Xác thực Admin thành công! Bạn có thể ĐĂNG hoặc XÓA thông báo.",
                                |_| {},
                            );
                        } else {
                            open_modal(
                                &d2,
                                &p2,
                                ModalKind::Alert,
                                "THÔNG BÁO",
                                "Mật mã không chính xác!",
                                |_| {},
                            );
                        }
                    }
                },
            );
        }) as Box<dyn FnMut()>);
        let _ = trig.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(close_adm) = doc.get_element_by_id("btnCancel") {
        let d_cl = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(panel) = d_cl
                .get_element_by_id("adminPanel")
                .and_then(|e| e.dyn_into::<HtmlElement>().ok())
            {
                let _ = panel.style().set_property("display", "none");
            }
        }) as Box<dyn FnMut()>);
        let _ = close_adm.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(post_btn) = doc.get_element_by_id("btnPost") {
        let (w_po, d_po, p_po, m_po, a_po) = (
            w.clone(),
            doc.clone(),
            pending_modal.clone(),
            cached_map.clone(),
            is_admin.clone(),
        );
        let cb = Closure::wrap(Box::new(move || {
            let (w2, d2, p2, m2, a2) = (
                w_po.clone(),
                d_po.clone(),
                p_po.clone(),
                m_po.clone(),
                a_po.clone(),
            );
            wasm_bindgen_futures::spawn_local(async move {
                post_notification(&w2, &d2, &p2, &m2, &a2).await;
            });
        }) as Box<dyn FnMut()>);
        let _ = post_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let (w_i, d_i, m_i, a_i, p_i) = (
        w.clone(),
        doc.clone(),
        cached_map.clone(),
        is_admin.clone(),
        pending_modal.clone(),
    );
    wasm_bindgen_futures::spawn_local(async move {
        fetch_notifications_once(&w_i, &d_i, &m_i, &a_i, &p_i).await;
    });

    let poll_cb = Closure::wrap(Box::new(move || {
        let (w2, d2, m2, a2, p2) = (
            w.clone(),
            doc.clone(),
            cached_map.clone(),
            is_admin.clone(),
            pending_modal.clone(),
        );
        wasm_bindgen_futures::spawn_local(async move {
            fetch_notifications_once(&w2, &d2, &m2, &a2, &p2).await;
        });
    }) as Box<dyn FnMut()>);
    let _ = web_sys::window()
        .unwrap()
        .set_interval_with_callback_and_timeout_and_arguments_0(poll_cb.as_ref().unchecked_ref(), 5000);
    poll_cb.forget();

    Ok(())
               }
  
