use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Document, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, RequestInit, RequestMode,
    Response, Window,
};

const DB_SOCIAL_URL: &str =
    "https://mangxahoi-3620c-default-rtdb.asia-southeast1.firebasedatabase.app/social_links";

#[derive(Deserialize, Clone, Default)]
struct SocialLinkItem {
    owner: Option<String>,
    platform: Option<String>,
    url: Option<String>,
    password: Option<String>,
    #[serde(rename = "createdAt")]
    created_at: Option<f64>,
}

#[derive(Serialize)]
struct NewSocialLinkPayload<'a> {
    owner: &'a str,
    platform: &'a str,
    url: &'a str,
    password: Option<&'a str>,
    #[serde(rename = "createdAt")]
    created_at: f64,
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

fn is_safe_http_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("https://") || u.starts_with("http://")
}

fn platform_icon(platform: &str) -> &'static str {
    match platform {
        "Facebook" => "📘",
        "TikTok" => "🎵",
        "Zalo" => "💬",
        "Instagram" => "📸",
        "YouTube" => "🔴",
        _ => "🔗",
    }
}

fn platform_placeholder(platform: &str) -> &'static str {
    match platform {
        "Facebook" => "https://facebook.com/ten-tai-khoan",
        "TikTok" => "https://www.tiktok.com/@username",
        "Zalo" => "https://zalo.me/0901234567",
        "Instagram" => "https://instagram.com/ten-tai-khoan",
        "YouTube" => "https://youtube.com/@ten-kenh",
        _ => "https://example.com",
    }
}

fn host_matches_prefixes(url: &str, prefixes: &[&str]) -> bool {
    let without_scheme = if let Some(rest) = url.trim().to_ascii_lowercase().strip_prefix("https://") {
        rest
    } else if let Some(rest) = url.trim().to_ascii_lowercase().strip_prefix("http://") {
        rest
    } else {
        return false;
    };

    let host_and_path = without_scheme.split('?').next().unwrap_or("");
    let Some(slash_idx) = host_and_path.find('/') else {
        return false;
    };
    let host = &host_and_path[..slash_idx];
    let path = &host_and_path[slash_idx..];
    if path.len() <= 1 {
        return false;
    }

    prefixes.iter().any(|p| host == *p)
}

fn validate_platform_url(platform: &str, url: &str) -> bool {
    match platform {
        "Facebook" => host_matches_prefixes(
            url,
            &[
                "facebook.com",
                "www.facebook.com",
                "m.facebook.com",
                "web.facebook.com",
                "fb.com",
                "www.fb.com",
            ],
        ),
        "TikTok" => host_matches_prefixes(
            url,
            &["tiktok.com", "www.tiktok.com", "vt.tiktok.com", "vm.tiktok.com"],
        ),
        "Zalo" => host_matches_prefixes(url, &["zalo.me", "www.zalo.me"]),
        "Instagram" => host_matches_prefixes(
            url,
            &["instagram.com", "www.instagram.com", "instagr.am", "www.instagr.am"],
        ),
        "YouTube" => host_matches_prefixes(
            url,
            &["youtube.com", "www.youtube.com", "m.youtube.com", "youtu.be"],
        ),
        _ => true,
    }
}

fn render_social_list(
    doc: &Document,
    links_map: &HashMap<String, SocialLinkItem>,
    delete_target: &Rc<RefCell<Option<String>>>,
) {
    let Some(container) = doc.get_element_by_id("socialList") else { return };
    container.set_inner_html("");

    if links_map.is_empty() {
        container.set_inner_html(
            "<p style='text-align:center; color:#888888; font-size:13px;'>Chưa có link mạng xã hội nào được chia sẻ.</p>",
        );
        return;
    }

    let mut items: Vec<(String, SocialLinkItem)> = links_map
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    items.sort_by(|a, b| {
        let ta = a.1.created_at.unwrap_or(0.0);
        let tb = b.1.created_at.unwrap_or(0.0);
        tb.partial_cmp(&ta).unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut html_out = String::new();
    for (id, item) in &items {
        let owner = esc_html(item.owner.as_deref().unwrap_or("Thành viên"));
        let platform_raw = item.platform.as_deref().unwrap_or("Khác");
        let platform = esc_html(platform_raw);
        let icon = platform_icon(platform_raw);
        let lock_badge = if item.password.as_deref().map(|p| !p.is_empty()).unwrap_or(false) {
            r#"<span title="Có mật khẩu xóa">🔒</span>"#
        } else {
            ""
        };

        let raw_url = item.url.as_deref().unwrap_or("");
        let safe_url = if is_safe_http_url(raw_url) {
            esc_html(raw_url.trim())
        } else {
            "#".to_string()
        };
        let safe_id = esc_html(id);

        html_out.push_str(&format!(
            r#"<div class="embed-card">
              <div class="embed-header">
                <div class="embed-owner">👤 {owner} {lock_badge}</div>
                <div class="embed-platform">{icon} {platform}</div>
              </div>
              <div class="embed-body">
                <span class="embed-icon">{icon}</span>
                <div class="embed-details">
                  <div class="embed-title">Trang cá nhân {platform}</div>
                  <a href="{safe_url}" target="_blank" rel="noopener noreferrer" class="embed-url">{safe_url}</a>
                </div>
              </div>
              <div class="embed-actions">
                <a href="{safe_url}" target="_blank" rel="noopener noreferrer" class="open-link-btn">🚀 Truy cập</a>
                <button type="button" class="delete-embed-btn" data-link-id="{safe_id}">🗑️ Xóa</button>
              </div>
            </div>"#
        ));
    }

    container.set_inner_html(&html_out);

    let snapshot = Rc::new(links_map.clone());
    if let Ok(btns) = container.query_selector_all(".delete-embed-btn") {
        for i in 0..btns.length() {
            if let Some(btn) = btns.item(i) {
                let link_id = btn.get_attribute("data-link-id").unwrap_or_default();
                let (d_m, map_ref, del_ref) = (doc.clone(), snapshot.clone(), delete_target.clone());
                let cb = Closure::wrap(Box::new(move || {
                    *del_ref.borrow_mut() = Some(link_id.clone());
                    let pass_inp = d_m.get_element_by_id("verifyPasswordInput");
                    let desc_el = d_m.get_element_by_id("deleteModalDesc");

                    if let Some(inp) = pass_inp.as_ref().and_then(|e| e.dyn_ref::<HtmlInputElement>()) {
                        inp.set_value("");
                    }

                    let has_pass = map_ref
                        .get(&link_id)
                        .and_then(|x| x.password.as_deref())
                        .map(|p| !p.is_empty())
                        .unwrap_or(false);

                    if has_pass {
                        if let Some(desc) = desc_el {
                            desc.set_text_content(Some(
                                "Liên kết này có mật khẩu bảo vệ. Vui lòng nhập đúng mật khẩu để xóa:",
                            ));
                        }
                        if let Some(el) = pass_inp.and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                            let _ = el.style().set_property("display", "block");
                        }
                    } else {
                        if let Some(desc) = desc_el {
                            desc.set_text_content(Some(
                                "Bạn có chắc chắn muốn xóa thẻ liên kết này khỏi danh sách không?",
                            ));
                        }
                        if let Some(el) = pass_inp.and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                            let _ = el.style().set_property("display", "none");
                        }
                    }

                    if let Some(modal) = d_m.get_element_by_id("deleteModal").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                        let _ = modal.style().set_property("display", "flex");
                    }
                }) as Box<dyn FnMut()>);
                let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }
}

async fn fetch_links_once(
    w: &Window,
    doc: &Document,
    all_links: &Rc<RefCell<HashMap<String, SocialLinkItem>>>,
    delete_target: &Rc<RefCell<Option<String>>>,
) {
    let url = format!("{DB_SOCIAL_URL}.json");
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&url)).await else { return };
    let Ok(resp) = rv.dyn_into::<Response>() else { return };
    if !resp.ok() { return; }
    let Ok(tp) = resp.text() else { return };
    let Ok(tv) = JsFuture::from(tp).await else { return };
    let Some(raw) = tv.as_string() else { return };

    if raw.trim().is_empty() || raw.trim() == "null" {
        all_links.borrow_mut().clear();
        render_social_list(doc, &all_links.borrow(), delete_target);
        return;
    }

    if let Ok(map) = serde_json::from_str::<HashMap<String, SocialLinkItem>>(&raw) {
        *all_links.borrow_mut() = map;
        render_social_list(doc, &all_links.borrow(), delete_target);
    }
}

async fn add_social_link(
    w: Window,
    doc: Document,
    owner: String,
    all_links: Rc<RefCell<HashMap<String, SocialLinkItem>>>,
    delete_target: Rc<RefCell<Option<String>>>,
) {
    let platform = doc
        .get_element_by_id("platformSelect")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        .map(|s| s.value())
        .unwrap_or_else(|| "Khác".to_string());
    let url = doc
        .get_element_by_id("linkInput")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value().trim().to_string())
        .unwrap_or_default();
    let password = doc
        .get_element_by_id("linkPassword")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value().trim().to_string())
        .unwrap_or_default();

    if url.is_empty() {
        let _ = w.alert_with_message("Vui lòng nhập đường dẫn!");
        return;
    }
    if !is_safe_http_url(&url) {
        let _ = w.alert_with_message("Đường dẫn phải bắt đầu bằng http:// hoặc https://");
        return;
    }
    if !validate_platform_url(&platform, &url) {
        let _ = w.alert_with_message(&format!(
            "Đường dẫn không khớp với nền tảng {platform}!\nVí dụ đúng: {}",
            platform_placeholder(&platform)
        ));
        return;
    }

    let payload = NewSocialLinkPayload {
        owner: &owner,
        platform: &platform,
        url: &url,
        password: if password.is_empty() { None } else { Some(password.as_str()) },
        created_at: js_sys::Date::now(),
    };

    let Ok(body_str) = serde_json::to_string(&payload) else {
        let _ = w.alert_with_message("Lỗi mã hóa dữ liệu liên kết.");
        return;
    };

    let opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_body(&JsValue::from_str(&body_str));

    let endpoint = format!("{DB_SOCIAL_URL}.json");
    match JsFuture::from(w.fetch_with_str_and_init(&endpoint, &opts)).await {
        Ok(rv) => {
            if let Ok(resp) = rv.dyn_into::<Response>() {
                if resp.ok() {
                    if let Some(li) = doc.get_element_by_id("linkInput").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                        li.set_value("");
                    }
                    if let Some(lp) = doc.get_element_by_id("linkPassword").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                        lp.set_value("");
                    }
                    fetch_links_once(&w, &doc, &all_links, &delete_target).await;
                } else {
                    let _ = w.alert_with_message("Lỗi khi thêm link lên máy chủ.");
                }
            }
        }
        Err(err) => {
            let msg = err.as_string().unwrap_or_else(|| "Không thể kết nối".to_string());
            let _ = w.alert_with_message(&format!("Lỗi khi thêm link: {msg}"));
        }
    }
}

async fn confirm_delete_link(
    w: Window,
    doc: Document,
    all_links: Rc<RefCell<HashMap<String, SocialLinkItem>>>,
    delete_target: Rc<RefCell<Option<String>>>,
) {
    let Some(target_id) = delete_target.borrow().clone() else { return };

    if let Some(item) = all_links.borrow().get(&target_id) {
        if let Some(required_pw) = item.password.as_deref().filter(|p| !p.is_empty()) {
            let entered = doc
                .get_element_by_id("verifyPasswordInput")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                .map(|i| i.value().trim().to_string())
                .unwrap_or_default();
            if entered != required_pw {
                let _ = w.alert_with_message("Mật khẩu không đúng!");
                return;
            }
        }
    }

    let encoded_id = js_sys::encode_uri_component(&target_id)
        .as_string()
        .unwrap_or_else(|| target_id.clone());
    let url = format!("{DB_SOCIAL_URL}/{encoded_id}.json");

    let opts = RequestInit::new();
    opts.set_method("DELETE");
    opts.set_mode(RequestMode::Cors);

    match JsFuture::from(w.fetch_with_str_and_init(&url, &opts)).await {
        Ok(rv) => {
            if let Ok(resp) = rv.dyn_into::<Response>() {
                if resp.ok() {
                    *delete_target.borrow_mut() = None;
                    if let Some(modal) = doc.get_element_by_id("deleteModal").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                        let _ = modal.style().set_property("display", "none");
                    }
                    fetch_links_once(&w, &doc, &all_links, &delete_target).await;
                } else {
                    let _ = w.alert_with_message("Lỗi khi xóa liên kết trên máy chủ.");
                }
            }
        }
        Err(err) => {
            let msg = err.as_string().unwrap_or_else(|| "Không thể kết nối".to_string());
            let _ = w.alert_with_message(&format!("Lỗi khi xóa: {msg}"));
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

    let current_user = get_ls(&w, "loggedInUser")
        .or_else(|| get_ls(&w, "username"))
        .or_else(|| get_ls(&w, "user"))
        .or_else(|| get_ls(&w, "social_username"))
        .unwrap_or_else(|| "Thành viên".to_string());

    if let Some(sel) = doc.get_element_by_id("platformSelect") {
        let d_s = doc.clone();
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            if let Some(s) = d_s.get_element_by_id("platformSelect").and_then(|e| e.dyn_into::<HtmlSelectElement>().ok()) {
                if let Some(inp) = d_s.get_element_by_id("linkInput").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                    inp.set_placeholder(platform_placeholder(&s.value()));
                }
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = sel.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let all_links: Rc<RefCell<HashMap<String, SocialLinkItem>>> = Rc::new(RefCell::new(HashMap::new()));
    let delete_target: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    if let Some(cancel_btn) = doc.get_element_by_id("cancelDeleteBtn") {
        let (d_c, del_c) = (doc.clone(), delete_target.clone());
        let cb = Closure::wrap(Box::new(move || {
            *del_c.borrow_mut() = None;
            if let Some(modal) = d_c.get_element_by_id("deleteModal").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                let _ = modal.style().set_property("display", "none");
            }
        }) as Box<dyn FnMut()>);
        let _ = cancel_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(confirm_btn) = doc.get_element_by_id("confirmDeleteBtn") {
        let (w_cf, d_cf, links_cf, del_cf) =
            (w.clone(), doc.clone(), all_links.clone(), delete_target.clone());
        let cb = Closure::wrap(Box::new(move || {
            let (w2, d2, l2, dl2) =
                (w_cf.clone(), d_cf.clone(), links_cf.clone(), del_cf.clone());
            wasm_bindgen_futures::spawn_local(async move {
                confirm_delete_link(w2, d2, l2, dl2).await;
            });
        }) as Box<dyn FnMut()>);
        let _ = confirm_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(add_btn) = doc.get_element_by_id("addLinkBtn") {
        let (w_a, d_a, links_a, del_a, own_a) = (
            w.clone(),
            doc.clone(),
            all_links.clone(),
            delete_target.clone(),
            current_user,
        );
        let cb = Closure::wrap(Box::new(move || {
            let (w2, d2, l2, dl2, o2) = (
                w_a.clone(),
                d_a.clone(),
                links_a.clone(),
                del_a.clone(),
                own_a.clone(),
            );
            wasm_bindgen_futures::spawn_local(async move {
                add_social_link(w2, d2, o2, l2, dl2).await;
            });
        }) as Box<dyn FnMut()>);
        let _ = add_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let (w_init, d_init, links_init, del_init) =
        (w.clone(), doc.clone(), all_links.clone(), delete_target.clone());
    wasm_bindgen_futures::spawn_local(async move {
        fetch_links_once(&w_init, &d_init, &links_init, &del_init).await;
    });

    let poll_cb = Closure::wrap(Box::new(move || {
        let (w_poll, d_poll, links_poll, del_poll) =
            (w.clone(), doc.clone(), all_links.clone(), delete_target.clone());
        wasm_bindgen_futures::spawn_local(async move {
            fetch_links_once(&w_poll, &d_poll, &links_poll, &del_poll).await;
        });
    }) as Box<dyn FnMut()>);
    let _ = web_sys::window()
        .unwrap()
        .set_interval_with_callback_and_timeout_and_arguments_0(poll_cb.as_ref().unchecked_ref(), 5000);
    poll_cb.forget();

    Ok(())
      }
