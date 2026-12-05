use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Document, Event, HtmlElement, HtmlInputElement, Response, Window};

const DB_URL: &str = "https://chidoi-default-rtdb.firebaseio.com";
const ADMIN_PASS: &str = "0011032012";

#[derive(Deserialize, Serialize, Clone, Default)]
struct UserRecord {
    password: Option<String>,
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

fn load_cache(w: &Window) -> HashMap<String, UserRecord> {
    get_ls(w, "firebase_users_cache")
        .and_then(|raw| serde_json::from_str::<HashMap<String, UserRecord>>(&raw).ok())
        .unwrap_or_default()
}

fn save_cache(w: &Window, cache: &HashMap<String, UserRecord>) {
    if let Ok(json_str) = serde_json::to_string(cache) {
        set_ls(w, "firebase_users_cache", &json_str);
    }
}

fn show_toast(w: &Window, doc: &Document, message: &str, kind: &str, timer_gen: &Rc<Cell<u32>>) {
    let Some(toast) = doc.get_element_by_id("custom-toast") else { return };
    let Some(msg_el) = doc.get_element_by_id("toast-msg") else { return };

    msg_el.set_text_content(Some(message));
    toast.set_class_name(&format!("show {kind}"));

    let next_gen = timer_gen.get().wrapping_add(1);
    timer_gen.set(next_gen);

    let gen_ref = timer_gen.clone();
    let toast_ref = toast.clone();
    let cb = Closure::once(Box::new(move || {
        if gen_ref.get() == next_gen {
            toast_ref.set_class_name("");
        }
    }));
    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), 2500);
    cb.forget();
}

fn redirect_after_delay(w: &Window, href: &str, delay_ms: i32) {
    let w_nav = w.clone();
    let target = href.to_string();
    let cb = Closure::once(Box::new(move || {
        let _ = w_nav.location().set_href(&target);
    }));
    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), delay_ms);
    cb.forget();
}

async fn sync_users_cache(w: Window) {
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
    if raw == "null" || raw.is_empty() { return; }
    if let Ok(map) = serde_json::from_str::<HashMap<String, UserRecord>>(&raw) {
        save_cache(&w, &map);
    }
}

async fn handle_login_submit(w: Window, doc: Document, user: String, pass: String, timer_gen: Rc<Cell<u32>>) {
    if user.is_empty() && pass == ADMIN_PASS {
        show_toast(
            &w,
            &doc,
            "Xác thực mã bí mật thành công! Đang vào trang quản trị...",
            "success",
            &timer_gen,
        );
        redirect_after_delay(&w, "settings-app.html", 1000);
        return;
    }

    if user.is_empty() || pass.is_empty() {
        show_toast(
            &w,
            &doc,
            "Vui lòng điền đầy đủ thông tin đăng nhập!",
            "error",
            &timer_gen,
        );
        return;
    }

    let mut cached_users = load_cache(&w);

    if !w.navigator().on_line() {
        if cached_users
            .get(&user)
            .and_then(|u| u.password.as_deref())
            == Some(pass.as_str())
        {
            show_toast(
                &w,
                &doc,
                &format!("Đăng nhập ngoại tuyến thành công! Chào {user}"),
                "success",
                &timer_gen,
            );
            set_ls(&w, "loggedInUser", &user);
            set_ls(&w, "da_dang_nhap", "true");
            redirect_after_delay(&w, "home.html", 1000);
        } else {
            show_toast(
                &w,
                &doc,
                "Mất mạng và tài khoản/mật khẩu không khớp với dữ liệu lưu trong máy!",
                "error",
                &timer_gen,
            );
        }
        return;
    }

    let encoded_user = js_sys::encode_uri_component(&user)
        .as_string()
        .unwrap_or_else(|| user.clone());
    let url = format!("{DB_URL}/users/{encoded_user}.json");

    match JsFuture::from(w.fetch_with_str(&url)).await {
        Ok(rv) => {
            let Ok(resp) = rv.dyn_into::<Response>() else { return };
            if !resp.ok() {
                show_toast(&w, &doc, "Lỗi kết nối máy chủ!", "error", &timer_gen);
                return;
            }
            let Ok(tp) = resp.text() else { return };
            let Ok(tv) = JsFuture::from(tp).await else { return };
            let raw = tv.as_string().unwrap_or_default();

            if raw.trim().is_empty() || raw.trim() == "null" {
                show_toast(&w, &doc, "Tài khoản này không tồn tại!", "error", &timer_gen);
                return;
            }

            match serde_json::from_str::<UserRecord>(&raw) {
                Ok(user_data) => {
                    if user_data.password.as_deref() == Some(pass.as_str()) {
                        show_toast(
                            &w,
                            &doc,
                            &format!("Đăng nhập thành công! Chào mừng {user}"),
                            "success",
                            &timer_gen,
                        );
                        set_ls(&w, "loggedInUser", &user);
                        set_ls(&w, "da_dang_nhap", "true");

                        cached_users.insert(user, user_data);
                        save_cache(&w, &cached_users);

                        redirect_after_delay(&w, "home.html", 1000);
                    } else {
                        show_toast(&w, &doc, "Mật khẩu nhập chưa đúng!", "error", &timer_gen);
                    }
                }
                Err(_) => {
                    show_toast(&w, &doc, "Tài khoản này không tồn tại!", "error", &timer_gen);
                }
            }
        }
        Err(err) => {
            if cached_users
                .get(&user)
                .and_then(|u| u.password.as_deref())
                == Some(pass.as_str())
            {
                show_toast(
                    &w,
                    &doc,
                    "Đăng nhập thành công bằng dữ liệu lưu trữ máy!",
                    "success",
                    &timer_gen,
                );
                set_ls(&w, "loggedInUser", &user);
                set_ls(&w, "da_dang_nhap", "true");
                redirect_after_delay(&w, "home.html", 1000);
            } else {
                let err_msg = err.as_string().unwrap_or_else(|| "Không thể kết nối".to_string());
                show_toast(
                    &w,
                    &doc,
                    &format!("Lỗi kết nối: {err_msg}"),
                    "error",
                    &timer_gen,
                );
            }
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

    let w_sync = w.clone();
    wasm_bindgen_futures::spawn_local(async move {
        sync_users_cache(w_sync).await;
    });

    let timer_gen = Rc::new(Cell::new(0u32));

    if let Some(form) = doc.get_element_by_id("loginForm") {
        let (w_f, d_f, g_f) = (w, doc, timer_gen);
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            let user = d_f
                .get_element_by_id("username")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                .map(|i| i.value().trim().to_string())
                .unwrap_or_default();
            let pass = d_f
                .get_element_by_id("password")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                .map(|i| i.value().trim().to_string())
                .unwrap_or_default();

            let (w2, d2, g2) = (w_f.clone(), d_f.clone(), g_f.clone());
            wasm_bindgen_futures::spawn_local(async move {
                handle_login_submit(w2, d2, user, pass, g2).await;
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = form.add_event_listener_with_callback("submit", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    Ok(())
          }
          
