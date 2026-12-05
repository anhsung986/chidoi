use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Document, HtmlElement, HtmlImageElement, HtmlInputElement, RequestInit, RequestMode, Response,
    Window,
};

const DB_BASE_URL: &str = "https://thongtin-21697-default-rtdb.asia-southeast1.firebasedatabase.app";

#[derive(Deserialize, Default)]
struct ProfileRecord {
    avatar: Option<String>,
    username: Option<String>,
    birthday: Option<String>,
    nickname: Option<String>,
    hobby: Option<String>,
}

#[derive(Serialize)]
struct ProfilePayload<'a> {
    #[serde(rename = "accountName")]
    account_name: &'a str,
    avatar: &'a str,
    username: &'a str,
    birthday: &'a str,
    nickname: &'a str,
    hobby: &'a str,
    #[serde(rename = "updatedAt")]
    updated_at: String,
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

fn set_input_val(doc: &Document, id: &str, val: &str) {
    if let Some(inp) = doc.get_element_by_id(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        inp.set_value(val);
    }
}

fn get_input_val(doc: &Document, id: &str) -> String {
    doc.get_element_by_id(id)
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
        .unwrap_or_default()
}

fn update_avatar_preview(doc: &Document) {
    let raw = get_input_val(doc, "avatarUrl");
    let trimmed = raw.trim();
    let src = if trimmed.is_empty() { "icon.png" } else { trimmed };
    if let Some(img) = doc.get_element_by_id("avatarPreview").and_then(|e| e.dyn_into::<HtmlImageElement>().ok()) {
        img.set_src(src);
    }
}

fn resolve_account_and_key(w: &Window) -> (String, String) {
    let account = get_ls(w, "loggedInUser")
        .or_else(|| get_ls(w, "user_id"))
        .unwrap_or_else(|| {
            let rand_part: String = js_sys::Math::random().to_string().chars().skip(2).take(9).collect();
            let generated = format!("user_{rand_part}");
            set_ls(w, "user_id", &generated);
            generated
        });

    let key: String = account
        .chars()
        .map(|c| if c == '@' || c == '.' { '_' } else { c })
        .collect();
    (account, key)
}

async fn load_profile(w: Window, doc: Document, user_key: String) {
    let url = format!("{DB_BASE_URL}/users/{user_key}.json");
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&url)).await else {
        return;
    };
    let Ok(resp) = rv.dyn_into::<Response>() else {
        return;
    };
    if !resp.ok() {
        return;
    }
    let Ok(tp) = resp.text() else {
        return;
    };
    let Ok(tv) = JsFuture::from(tp).await else {
        return;
    };
    let Some(raw) = tv.as_string() else {
        return;
    };
    if raw == "null" || raw.is_empty() {
        return;
    }
    let Ok(data) = serde_json::from_str::<ProfileRecord>(&raw) else {
        return;
    };

    if let Some(av) = data.avatar {
        set_input_val(&doc, "avatarUrl", &av);
        update_avatar_preview(&doc);
    }
    if let Some(u) = data.username {
        set_input_val(&doc, "username", &u);
    }
    if let Some(b) = data.birthday {
        set_input_val(&doc, "birthday", &b);
    }
    if let Some(n) = data.nickname {
        set_input_val(&doc, "nickname", &n);
    }
    if let Some(h) = data.hobby {
        set_input_val(&doc, "hobby", &h);
    }
}

async fn save_profile(w: Window, doc: Document, account: String, user_key: String) {
    let avatar_raw = get_input_val(&doc, "avatarUrl");
    let avatar_trimmed = avatar_raw.trim();
    let avatar_val = if avatar_trimmed.is_empty() { "icon.png" } else { avatar_trimmed };
    let name = get_input_val(&doc, "username");
    let birth = get_input_val(&doc, "birthday");
    let nick = get_input_val(&doc, "nickname");
    let hobby = get_input_val(&doc, "hobby");
    let updated_at = js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default();

    let payload = ProfilePayload {
        account_name: &account,
        avatar: avatar_val,
        username: &name,
        birthday: &birth,
        nickname: &nick,
        hobby: &hobby,
        updated_at,
    };

    let Ok(body_str) = serde_json::to_string(&payload) else {
        let _ = w.alert_with_message("❌ Lỗi mã hóa dữ liệu.");
        return;
    };

    let opts = RequestInit::new();
    opts.set_method("PUT");
    opts.set_mode(RequestMode::Cors);
    opts.set_body(&JsValue::from_str(&body_str));

    let url = format!("{DB_BASE_URL}/users/{user_key}.json");
    match JsFuture::from(w.fetch_with_str_and_init(&url, &opts)).await {
        Ok(rv) => {
            if let Ok(resp) = rv.dyn_into::<Response>() {
                if resp.ok() {
                    let _ = w.alert_with_message("🎉 Đã lưu thông tin của bạn lên hệ thống thành công!");
                } else {
                    let _ = w.alert_with_message("❌ Lỗi lưu dữ liệu lên hệ thống.");
                }
            }
        }
        Err(err) => {
            let msg = err.as_string().unwrap_or_else(|| "Không thể kết nối máy chủ".to_string());
            let _ = w.alert_with_message(&format!("❌ Lỗi: {msg}"));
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

    if let Some(body) = doc.body() {
        let is_dark = get_ls(&w, "appDarkMode").as_deref() == Some("true");
        if is_dark {
            let _ = body.style().set_property("background-color", "#0b0f19");
            let _ = body.style().set_property("color", "#f3f4f6");
        } else {
            let _ = body.style().set_property("background-color", "");
            let _ = body.style().set_property("color", "");
        }
    }

    if let Some(av_inp) = doc.get_element_by_id("avatarUrl") {
        let d_inp = doc.clone();
        let cb = Closure::wrap(Box::new(move || update_avatar_preview(&d_inp)) as Box<dyn FnMut()>);
        let _ = av_inp.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let (account, user_key) = resolve_account_and_key(&w);

    let (w_load, d_load, k_load) = (w.clone(), doc.clone(), user_key.clone());
    wasm_bindgen_futures::spawn_local(async move {
        load_profile(w_load, d_load, k_load).await;
    });

    if let Some(btn) = doc.get_element_by_id("saveBtn") {
        let (w_save, d_save) = (w, doc);
        let cb = Closure::wrap(Box::new(move || {
            let (w2, d2, a2, k2) = (w_save.clone(), d_save.clone(), account.clone(), user_key.clone());
            wasm_bindgen_futures::spawn_local(async move {
                save_profile(w2, d2, a2, k2).await;
            });
        }) as Box<dyn FnMut()>);
        let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    Ok(())
  }
      
