use serde::Deserialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Document, Event, HtmlSelectElement, Response, Window};

#[derive(Deserialize)]
struct ColorItem {
    name: Option<String>,
    hex: Option<String>,
}

#[derive(Deserialize)]
struct ColorApiResponse {
    colors: Option<Vec<ColorItem>>,
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn encode_query(s: &str) -> String {
    js_sys::encode_uri_component(s)
        .as_string()
        .unwrap_or_else(|| s.replace(' ', "%20"))
}

fn sanitize_hex_for_css(hex: &str) -> String {
    let trimmed = hex.trim();
    let candidate = if trimmed.starts_with('#') {
        trimmed
    } else {
        return "#e2e8f0".to_string();
    };
    let body = &candidate[1..];
    let valid = matches!(body.len(), 3 | 4 | 6 | 8) && body.chars().all(|c| c.is_ascii_hexdigit());
    if valid {
        candidate.to_string()
    } else {
        "#e2e8f0".to_string()
    }
}

fn register_sw(w: &Window) {
    let nav = w.navigator();
    if let Ok(sw) = js_sys::Reflect::get(&nav, &JsValue::from_str("serviceWorker")) {
        if let Ok(container) = sw.dyn_into::<web_sys::ServiceWorkerContainer>() {
            let _ = container.register("sw.js");
        }
    }
}

async fn fetch_world_colors(w: Window, doc: Document) {
    let Some(query) = doc
        .get_element_by_id("colorSelect")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        .map(|s| s.value())
        .filter(|v| !v.is_empty())
    else {
        return;
    };

    let container = doc.get_element_by_id("colorContainer");
    let status = doc.get_element_by_id("statusMsg");
    let safe_query = esc_html(&query);

    if let Some(ref c) = container {
        c.set_inner_html(r#"<div class="loading">⏳ Đang kết nối mạng để truy vấn cơ sở dữ liệu màu toàn cầu...</div>"#);
    }
    if let Some(ref s) = status {
        s.set_inner_html(&format!("Đang tìm kiếm dữ liệu cho: <strong>{safe_query}</strong>..."));
    }

    let url = format!("https://api.color.pizza/v1/names/?name={}", encode_query(&query));
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&url)).await else {
        if let Some(c) = container { c.set_inner_html(""); }
        if let Some(s) = status {
            s.set_inner_html("⚠️ Lỗi kết nối mạng hoặc máy chủ dữ liệu bên ngoài đang bận. Vui lòng thử lại!");
        }
        return;
    };
    let Ok(resp) = rv.dyn_into::<Response>() else {
        return;
    };
    if !resp.ok() {
        if let Some(c) = container { c.set_inner_html(""); }
        if let Some(s) = status {
            s.set_inner_html("⚠️ Lỗi kết nối mạng hoặc máy chủ dữ liệu bên ngoài đang bận. Vui lòng thử lại!");
        }
        return;
    }

    let Ok(tp) = resp.text() else { return };
    let Ok(tv) = JsFuture::from(tp).await else { return };
    let Some(raw) = tv.as_string() else { return };

    match serde_json::from_str::<ColorApiResponse>(&raw) {
        Ok(data) => {
            let list = data.colors.unwrap_or_default();
            if list.is_empty() {
                if let Some(c) = container { c.set_inner_html(""); }
                if let Some(s) = status {
                    s.set_inner_html("❌ Không tìm thấy màu nào trên hệ thống mạng cho từ khóa này.");
                }
                return;
            }

            if let Some(s) = status {
                s.set_inner_html(&format!(
                    "✨ Đã lấy thành công <strong>{}</strong> kết quả từ máy chủ màu quốc tế!",
                    list.len()
                ));
            }

            let mut cards = String::new();
            for item in list {
                let name = esc_html(item.name.as_deref().unwrap_or("Không rõ tên"));
                let raw_hex = item.hex.as_deref().unwrap_or("#e2e8f0");
                let css_hex = sanitize_hex_for_css(raw_hex);
                let label_hex = esc_html(raw_hex);
                cards.push_str(&format!(
                    r#"<div class="color-card">
                      <div class="color-preview" style="background-color: {css_hex};"></div>
                      <div class="color-info">
                        <div class="color-name">{name}</div>
                        <div class="color-hex">{label_hex}</div>
                      </div>
                    </div>"#
                ));
            }

            if let Some(c) = container {
                c.set_inner_html(&cards);
            }
        }
        Err(_) => {
            if let Some(c) = container { c.set_inner_html(""); }
            if let Some(s) = status {
                s.set_inner_html("⚠️ Lỗi kết nối mạng hoặc máy chủ dữ liệu bên ngoài đang bận. Vui lòng thử lại!");
            }
        }
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let w = web_sys::window().ok_or("no window")?;
    let doc = w.document().ok_or("no document")?;

    let logged_in = w
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item("loggedInUser").ok().flatten())
        .filter(|v| !v.is_empty());

    if logged_in.is_none() {
        let _ = w.location().set_href("auth.html");
        return Ok(());
    }

    register_sw(&w);

    if let Some(select) = doc.get_element_by_id("colorSelect") {
        let (w_c, d_c) = (w, doc);
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            let (w2, d2) = (w_c.clone(), d_c.clone());
            wasm_bindgen_futures::spawn_local(async move {
                fetch_world_colors(w2, d2).await;
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = select.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    Ok(())
                 }
      
