use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Document, Event, Headers, HtmlElement, HtmlInputElement, HtmlSelectElement, RequestInit,
    RequestMode, Response, Window,
};

const DB_URL: &str = "https://chidoi-default-rtdb.firebaseio.com";

#[derive(Deserialize, Serialize, Clone, Default)]
struct UserRecord {
    password: Option<String>,
    #[serde(flatten)]
    extra: HashMap<String, serde_json::Value>,
}

#[derive(Serialize)]
struct PasswordPatch<'a> {
    password: &'a str,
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

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn user_endpoint(username: &str) -> String {
    let encoded = js_sys::encode_uri_component(username)
        .as_string()
        .unwrap_or_else(|| username.to_string());
    format!("{DB_URL}/users/{encoded}.json")
}

fn apply_theme_color(w: &Window, doc: &Document, color: &str) {
    let trimmed = color.trim();
    if trimmed.is_empty() {
        return;
    }
    set_root_css_var(doc, "--app-primary-color", trimmed);
    set_ls(w, "app_theme_color", trimmed);
    if let Some(inp) = doc
        .get_element_by_id("themeColorInput")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
    {
        inp.set_value(trimmed);
    }
    let _ = w.alert_with_message("Đã cập nhật và lưu màu sắc toàn app!");
}

fn apply_font_family(w: &Window, doc: &Document, font: &str) {
    let trimmed = font.trim();
    if trimmed.is_empty() {
        return;
    }
    set_root_css_var(doc, "--app-font-family", trimmed);
    set_ls(w, "app_font_family", trimmed);
    let _ = w.alert_with_message("Đã thay đổi phông chữ toàn app!");
}

async fn patch_user_password(w: &Window, username: &str, new_pass: &str) -> Result<(), String> {
    let body_str = serde_json::to_string(&PasswordPatch { password: new_pass })
        .map_err(|e| format!("Lỗi mã hóa JSON: {e}"))?;
    let headers = Headers::new().map_err(|_| "Không tạo được header".to_string())?;
    let _ = headers.set("Content-Type", "application/json");

    let opts = RequestInit::new();
    opts.set_method("PATCH");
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

async fn delete_user_record(w: &Window, username: &str) -> Result<(), String> {
    let opts = RequestInit::new();
    opts.set_method("DELETE");
    opts.set_mode(RequestMode::Cors);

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

async fn refresh_users_list(w: Window, doc: Document) {
    let Some(container) = doc.get_element_by_id("userListContainer") else { return };

    let url = format!("{DB_URL}/users.json");
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&url)).await else {
        container.set_inner_html("Không thể tải danh sách tài khoản.");
        return;
    };
    let Ok(resp) = rv.dyn_into::<Response>() else { return };
    if !resp.ok() {
        container.set_inner_html("Lỗi khi tải danh sách tài khoản.");
        return;
    }
    let Ok(tp) = resp.text() else { return };
    let Ok(tv) = JsFuture::from(tp).await else { return };
    let raw = tv.as_string().unwrap_or_default();
    let trimmed = raw.trim();

    if trimmed.is_empty() || trimmed == "null" {
        container.set_inner_html("Chưa có tài khoản nào.");
        return;
    }

    let Ok(users_map) = serde_json::from_str::<HashMap<String, UserRecord>>(trimmed) else {
        container.set_inner_html("Dữ liệu tài khoản không hợp lệ.");
        return;
    };

    if users_map.is_empty() {
        container.set_inner_html("Chưa có tài khoản nào.");
        return;
    }

    let mut usernames: Vec<String> = users_map.keys().cloned().collect();
    usernames.sort();

    let mut html_out = String::new();
    for username in &usernames {
        let pass_str = users_map
            .get(username)
            .and_then(|u| u.password.as_deref())
            .unwrap_or("");
        let safe_user = esc_html(username);
        let safe_pass = esc_html(pass_str);

        html_out.push_str(&format!(
            r#"<div class="user-row">
              <div>
                <strong>TK:</strong> {safe_user} | <strong>MK:</strong> <span>{safe_pass}</span>
              </div>
              <div class="user-actions">
                <button type="button" class="copy-pass-btn" data-pass="{safe_pass}">Copy MK</button>
                <button type="button" class="edit-pass-btn" data-user="{safe_user}" style="background: #f59e0b; color: #000000;">Đổi MK</button>
                <button type="button" class="del-user-btn btn-danger" data-user="{safe_user}">Xóa</button>
              </div>
            </div>"#
        ));
    }

    container.set_inner_html(&html_out);

    if let Ok(copy_btns) = container.query_selector_all(".copy-pass-btn") {
        for i in 0..copy_btns.length() {
            if let Some(btn) = copy_btns.item(i) {
                let pass_val = btn.get_attribute("data-pass").unwrap_or_default();
                let w_cp = w.clone();
                let cb = Closure::wrap(Box::new(move || {
                    if let Some(cb_api) = w_cp.navigator().clipboard() {
                        let p = cb_api.write_text(&pass_val);
                        let w_done = w_cp.clone();
                        wasm_bindgen_futures::spawn_local(async move {
                            if JsFuture::from(p).await.is_ok() {
                                let _ = w_done.alert_with_message("Đã copy mật khẩu vào bộ nhớ tạm!");
                            }
                        });
                    }
                }) as Box<dyn FnMut()>);
                let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }

    if let Ok(edit_btns) = container.query_selector_all(".edit-pass-btn") {
        for i in 0..edit_btns.length() {
            if let Some(btn) = edit_btns.item(i) {
                let uname = btn.get_attribute("data-user").unwrap_or_default();
                let (w_ed, d_ed) = (w.clone(), doc.clone());
                let cb = Closure::wrap(Box::new(move || {
                    let prompt_msg = format!("Nhập mật khẩu mới cho tài khoản [{uname}]:");
                    if let Ok(Some(ans)) = w_ed.prompt_with_message(&prompt_msg) {
                        let new_pw = ans.trim().to_string();
                        if !new_pw.is_empty() {
                            let (w2, d2, u2) = (w_ed.clone(), d_ed.clone(), uname.clone());
                            wasm_bindgen_futures::spawn_local(async move {
                                match patch_user_password(&w2, &u2, &new_pw).await {
                                    Ok(()) => {
                                        let _ = w2.alert_with_message(
                                            "Đã cập nhật mật khẩu thành công trên Database!",
                                        );
                                        refresh_users_list(w2, d2).await;
                                    }
                                    Err(err) => {
                                        let _ = w2.alert_with_message(&format!("Lỗi cập nhật: {err}"));
                                    }
                                }
                            });
                        }
                    }
                }) as Box<dyn FnMut()>);
                let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }

    if let Ok(del_btns) = container.query_selector_all(".del-user-btn") {
        for i in 0..del_btns.length() {
            if let Some(btn) = del_btns.item(i) {
                let uname = btn.get_attribute("data-user").unwrap_or_default();
                let (w_dl, d_dl) = (w.clone(), doc.clone());
                let cb = Closure::wrap(Box::new(move || {
                    let confirm_msg =
                        format!("Bạn có chắc chắn muốn xóa tài khoản {uname} khỏi hệ thống không?");
                    if w_dl.confirm_with_message(&confirm_msg).unwrap_or(false) {
                        let (w2, d2, u2) = (w_dl.clone(), d_dl.clone(), uname.clone());
                        wasm_bindgen_futures::spawn_local(async move {
                            match delete_user_record(&w2, &u2).await {
                                Ok(()) => {
                                    let _ = w2.alert_with_message("Đã xóa tài khoản thành công!");
                                    refresh_users_list(w2, d2).await;
                                }
                                Err(err) => {
                                    let _ = w2.alert_with_message(&format!("Lỗi xóa tài khoản: {err}"));
                                }
                            }
                        });
                    }
                }) as Box<dyn FnMut()>);
                let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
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
        if let Some(inp) = doc
            .get_element_by_id("themeColorInput")
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            inp.set_value(&c);
        }
    }

    if let Some(f) = get_ls(&w, "app_font_family") {
        set_root_css_var(&doc, "--app-font-family", &f);
        if let Some(sel) = doc
            .get_element_by_id("fontSelect")
            .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        {
            sel.set_value(&f);
        }
    }

    if let Some(apply_btn) = doc.get_element_by_id("applyThemeBtn") {
        let (w_a, d_a) = (w.clone(), doc.clone());
        let cb = Closure::wrap(Box::new(move || {
            let val = d_a
                .get_element_by_id("themeColorInput")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                .map(|i| i.value())
                .unwrap_or_default();
            apply_theme_color(&w_a, &d_a, &val);
        }) as Box<dyn FnMut()>);
        let _ = apply_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(presets) = doc.query_selector_all(".preset-color-btn").ok() {
        for i in 0..presets.length() {
            if let Some(btn) = presets.item(i) {
                let hex = btn.get_attribute("data-color").unwrap_or_default();
                let (w_p, d_p) = (w.clone(), doc.clone());
                let cb = Closure::wrap(Box::new(move || {
                    apply_theme_color(&w_p, &d_p, &hex);
                }) as Box<dyn FnMut()>);
                let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }

    if let Some(font_sel) = doc.get_element_by_id("fontSelect") {
        let (w_f, d_f) = (w.clone(), doc.clone());
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            if let Some(sel) = d_f
                .get_element_by_id("fontSelect")
                .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
            {
                apply_font_family(&w_f, &d_f, &sel.value());
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = font_sel.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let (w_init, d_init) = (w.clone(), doc.clone());
    wasm_bindgen_futures::spawn_local(async move {
        refresh_users_list(w_init, d_init).await;
    });

    let poll_cb = Closure::wrap(Box::new(move || {
        let (w_poll, d_poll) = (w.clone(), doc.clone());
        wasm_bindgen_futures::spawn_local(async move {
            refresh_users_list(w_poll, d_poll).await;
        });
    }) as Box<dyn FnMut()>);
    let _ = web_sys::window()
        .unwrap()
        .set_interval_with_callback_and_timeout_and_arguments_0(poll_cb.as_ref().unchecked_ref(), 6000);
    poll_cb.forget();

    Ok(())
  }
                                  
