use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Document, Event, EventTarget, Headers, HtmlElement, HtmlInputElement, RequestInit, RequestMode,
    Response, Window,
};

const DB_URL: &str = "https://chidoi-default-rtdb.firebaseio.com";

#[derive(Deserialize, Serialize, Clone, Default)]
struct UserRecord {
    username: String,
    email: String,
    password: String,
    #[serde(flatten)]
    extra: HashMap<String, serde_json::Value>,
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

fn set_root_css_var(doc: &Document, name: &str, val: &str) {
    if let Some(el) = doc.document_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = el.style().set_property(name, val);
    }
}

fn load_map(w: &Window, key: &str) -> HashMap<String, UserRecord> {
    get_ls(w, key)
        .and_then(|raw| serde_json::from_str::<HashMap<String, UserRecord>>(&raw).ok())
        .unwrap_or_default()
}

fn save_map(w: &Window, key: &str, map: &HashMap<String, UserRecord>) {
    if let Ok(json_str) = serde_json::to_string(map) {
        set_ls(w, key, &json_str);
    }
}

fn user_endpoint(username: &str) -> String {
    let encoded = js_sys::encode_uri_component(username)
        .as_string()
        .unwrap_or_else(|| username.to_string());
    format!("{DB_URL}/users/{encoded}.json")
}

async fn fetch_user_exists(w: &Window, username: &str) -> Result<bool, String> {
    let url = user_endpoint(username);
    let rv = JsFuture::from(w.fetch_with_str(&url))
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| "Lỗi mạng".to_string()))?;
    let resp = rv
        .dyn_into::<Response>()
        .map_err(|_| "Phản hồi không hợp lệ".to_string())?;
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let tp = resp.text().map_err(|_| "Không đọc được nội dung".to_string())?;
    let tv = JsFuture::from(tp)
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| "Lỗi đọc dữ liệu".to_string()))?;
    let raw = tv.as_string().unwrap_or_default();
    let trimmed = raw.trim();
    Ok(!trimmed.is_empty() && trimmed != "null")
}

async fn put_user_record(w: &Window, username: &str, record: &UserRecord) -> Result<(), String> {
    let body_str =
        serde_json::to_string(record).map_err(|e| format!("Lỗi mã hóa JSON: {e}"))?;
    let headers = Headers::new().map_err(|_| "Không tạo được header".to_string())?;
    let _ = headers.set("Content-Type", "application/json");

    let opts = RequestInit::new();
    opts.set_method("PUT");
    opts.set_mode(RequestMode::Cors);
    opts.set_headers(&headers);
    opts.set_body(&JsValue::from_str(&body_str));

    let url = user_endpoint(username);
    let rv = JsFuture::from(w.fetch_with_str_and_init(&url, &opts))
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| "Lỗi kết nối".to_string()))?;
    let resp = rv
        .dyn_into::<Response>()
        .map_err(|_| "Phản hồi không hợp lệ".to_string())?;
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    Ok(())
}

async fn refresh_users_cache(w: &Window) {
    if !w.navigator().on_line() {
        return;
    }
    let url = format!("{DB_URL}/users.json");
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&url)).await else { return };
    let Ok(resp) = rv.dyn_into::<Response>() else { return };
    if !resp.ok() { return; }
    let Ok(tp) = resp.text() else { return };
    let Ok(tv) = JsFuture::from(tp).await else { return };
    let Some(raw) = tv.as_string() else { return };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" { return; }
    if let Ok(map) = serde_json::from_str::<HashMap<String, UserRecord>>(trimmed) {
        save_map(w, "firebase_users_cache", &map);
    }
}

async fn sync_pending_registers(w: Window) {
    if !w.navigator().on_line() {
        return;
    }
    let mut pending_list = load_map(&w, "offline_pending_registers");
    if pending_list.is_empty() {
        return;
    }

    let keys: Vec<String> = pending_list.keys().cloned().collect();
    for username in keys {
        let Some(user_data) = pending_list.get(&username).cloned() else { continue };
        match fetch_user_exists(&w, &username).await {
            Ok(exists) => {
                if !exists {
                    if put_user_record(&w, &username, &user_data).await.is_err() {
                        save_map(&w, "offline_pending_registers", &pending_list);
                        return;
                    }
                }
                pending_list.remove(&username);
            }
            Err(_) => {
                save_map(&w, "offline_pending_registers", &pending_list);
                return;
            }
        }
    }

    save_map(&w, "offline_pending_registers", &pending_list);
    refresh_users_cache(&w).await;
}

async fn handle_register_submit(w: Window, doc: Document) {
    let user = doc
        .get_element_by_id("regUser")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value().trim().to_string())
        .unwrap_or_default();
    let email = doc
        .get_element_by_id("regEmail")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value().trim().to_string())
        .unwrap_or_default();
    let pass = doc
        .get_element_by_id("regPass")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
        .unwrap_or_default();

    if user.is_empty() {
        let _ = w.alert_with_message("Vui lòng nhập tên đăng nhập mới!");
        return;
    }

    if pass.chars().count() < 6 {
        let _ = w.alert_with_message("Mật khẩu tối thiểu phải từ 6 ký tự!");
        return;
    }

    let new_user_data = UserRecord {
        username: user.clone(),
        email,
        password: pass,
        extra: HashMap::new(),
    };

    let mut cached_users = load_map(&w, "firebase_users_cache");
    let mut pending_list = load_map(&w, "offline_pending_registers");

    if cached_users.contains_key(&user) || pending_list.contains_key(&user) {
        let _ = w.alert_with_message("Tên đăng nhập này đã có người sử dụng rồi!");
        return;
    }

    if !w.navigator().on_line() {
        pending_list.insert(user.clone(), new_user_data.clone());
        save_map(&w, "offline_pending_registers", &pending_list);

        cached_users.insert(user, new_user_data);
        save_map(&w, "firebase_users_cache", &cached_users);

        let _ = w.alert_with_message(
            "⚠️ Bạn đang mất mạng! Tài khoản đã được lưu tạm trên thiết bị. Khi có mạng trở lại, app sẽ tự động đồng bộ lên hệ thống.",
        );
        let _ = w.location().set_href("login.html");
        return;
    }

    match fetch_user_exists(&w, &user).await {
        Ok(true) => {
            let _ = w.alert_with_message("Tên đăng nhập này đã có người sử dụng rồi!");
        }
        Ok(false) => match put_user_record(&w, &user, &new_user_data).await {
            Ok(()) => {
                cached_users.insert(user, new_user_data);
                save_map(&w, "firebase_users_cache", &cached_users);

                let _ = w.alert_with_message("Đăng ký tài khoản và lưu vào Database thành công!");
                let _ = w.location().set_href("login.html");
            }
            Err(err_msg) => {
                let _ = w.alert_with_message(&format!("Lỗi lưu dữ liệu: {err_msg}"));
            }
        },
        Err(_) => {
            pending_list.insert(user.clone(), new_user_data.clone());
            save_map(&w, "offline_pending_registers", &pending_list);

            cached_users.insert(user, new_user_data);
            save_map(&w, "firebase_users_cache", &cached_users);

            let _ = w.alert_with_message(
                "⚠️ Mất kết nối đột ngột! Tài khoản đã được lưu tạm trên máy và sẽ tự động đồng bộ sau.",
            );
            let _ = w.location().set_href("login.html");
        }
    }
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

    let w_online = w.clone();
    let online_cb = Closure::wrap(Box::new(move |_ev: Event| {
        let w2 = w_online.clone();
        wasm_bindgen_futures::spawn_local(async move {
            sync_pending_registers(w2).await;
        });
    }) as Box<dyn FnMut(Event)>);
    let target: EventTarget = w.clone().into();
    let _ = target.add_event_listener_with_callback("online", online_cb.as_ref().unchecked_ref());
    online_cb.forget();

    if w.navigator().on_line() {
        let w_init = w.clone();
        wasm_bindgen_futures::spawn_local(async move {
            sync_pending_registers(w_init.clone()).await;
            refresh_users_cache(&w_init).await;
        });
    }

    if let Some(form) = doc.get_element_by_id("registerForm") {
        let (w_f, d_f) = (w, doc);
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            let (w2, d2) = (w_f.clone(), d_f.clone());
            wasm_bindgen_futures::spawn_local(async move {
                handle_register_submit(w2, d2).await;
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = form.add_event_listener_with_callback("submit", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    Ok(())
                                                                    }
      
