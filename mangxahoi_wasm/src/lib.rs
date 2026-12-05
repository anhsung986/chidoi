use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    CanvasRenderingContext2d, Document, Event, FileReader, HtmlCanvasElement, HtmlElement,
    HtmlImageElement, HtmlInputElement, HtmlTextAreaElement, ProgressEvent, RequestInit,
    RequestMode, Response, Window,
};

const DB_POSTS_URL: &str = "https://mangxahoi-3620c-default-rtdb.asia-southeast1.firebasedatabase.app/posts";

#[derive(Deserialize, Clone, Default)]
struct PostItem {
    author: Option<String>,
    content: Option<String>,
    #[serde(rename = "imageUrl")]
    image_url: Option<String>,
    password: Option<String>,
    #[serde(rename = "createdAt")]
    created_at: Option<f64>,
}

#[derive(Serialize)]
struct NewPostPayload<'a> {
    author: &'a str,
    content: &'a str,
    #[serde(rename = "imageUrl")]
    image_url: Option<&'a str>,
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

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn is_safe_image_src(src: &str) -> bool {
    let t = src.trim();
    t.starts_with("data:image/")
        || t.starts_with("https://")
        || t.starts_with("http://")
        || t.starts_with("./")
        || t.starts_with('/')
}

fn set_menu_open(doc: &Document, show: bool) {
    for id in ["popoverMenu", "menuBackdrop"] {
        if let Some(el) = doc.get_element_by_id(id) {
            if show {
                let _ = el.class_list().add_1("active");
            } else {
                let _ = el.class_list().remove_1("active");
            }
        }
    }
}

fn clear_image_preview(doc: &Document, image_data: &Rc<RefCell<Option<String>>>) {
    *image_data.borrow_mut() = None;
    if let Some(inp) = doc.get_element_by_id("imageInput").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        inp.set_value("");
    }
    if let Some(prev) = doc.get_element_by_id("previewContainer").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = prev.style().set_property("display", "none");
    }
}

fn format_time_hm(ts_ms: f64) -> String {
    let d = js_sys::Date::new(&JsValue::from_f64(ts_ms));
    let h = d.get_hours();
    let m = d.get_minutes();
    format!("{h:02}:{m:02}")
}

fn render_feed(doc: &Document, posts_map: &HashMap<String, PostItem>, delete_target: &Rc<RefCell<Option<String>>>) {
    let Some(feed) = doc.get_element_by_id("newsFeed") else { return };
    feed.set_inner_html("");

    if posts_map.is_empty() {
        feed.set_inner_html("<p style='text-align:center; color:#888888;'>Chưa có bài viết nào.</p>");
        return;
    }

    let mut items: Vec<(String, PostItem)> = posts_map
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    items.sort_by(|a, b| {
        let ta = a.1.created_at.unwrap_or(0.0);
        let tb = b.1.created_at.unwrap_or(0.0);
        tb.partial_cmp(&ta).unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut html_out = String::new();
    for (id, post) in &items {
        let author = esc_html(post.author.as_deref().unwrap_or("Thành viên"));
        let time_str = format_time_hm(post.created_at.unwrap_or_else(js_sys::Date::now));
        let lock_badge = if post.password.as_deref().map(|p| !p.is_empty()).unwrap_or(false) {
            r#"<span class="lock-badge" title="Bài viết có mật khẩu">🔒</span>"#
        } else {
            ""
        };
        let content_html = post
            .content
            .as_deref()
            .filter(|c| !c.trim().is_empty())
            .map(|c| format!(r#"<div class="post-content">{}</div>"#, esc_html(c)))
            .unwrap_or_default();

        let img_html = post
            .image_url
            .as_deref()
            .filter(|u| is_safe_image_src(u))
            .map(|u| {
                let safe_u = esc_html(u);
                format!(r#"<img src="{safe_u}" class="post-image" alt="Post Image">"#)
            })
            .unwrap_or_default();

        let safe_id = esc_html(id);
        html_out.push_str(&format!(
            r#"<div class="post-card">
              <button type="button" class="delete-btn" data-post-id="{safe_id}">✕</button>
              <div class="user-info">
                <span class="name">{author}</span>{lock_badge}
                <span class="time">{time_str}</span>
              </div>
              {content_html}
              {img_html}
            </div>"#
        ));
    }

    feed.set_inner_html(&html_out);

    let posts_snapshot = Rc::new(posts_map.clone());
    if let Ok(btns) = feed.query_selector_all(".delete-btn") {
        for i in 0..btns.length() {
            if let Some(btn) = btns.item(i) {
                let post_id = btn.get_attribute("data-post-id").unwrap_or_default();
                let (d_m, p_map, del_ref) = (doc.clone(), posts_snapshot.clone(), delete_target.clone());
                let cb = Closure::wrap(Box::new(move || {
                    *del_ref.borrow_mut() = Some(post_id.clone());
                    let pass_inp = d_m.get_element_by_id("verifyPasswordInput");
                    let desc_el = d_m.get_element_by_id("deleteModalDesc");

                    if let Some(inp) = pass_inp.as_ref().and_then(|e| e.dyn_ref::<HtmlInputElement>()) {
                        inp.set_value("");
                    }

                    let has_pass = p_map
                        .get(&post_id)
                        .and_then(|p| p.password.as_deref())
                        .map(|pw| !pw.is_empty())
                        .unwrap_or(false);

                    if has_pass {
                        if let Some(desc) = desc_el {
                            desc.set_text_content(Some(
                                "Bài viết này được bảo vệ bởi mật khẩu. Vui lòng nhập đúng mật khẩu để xóa:",
                            ));
                        }
                        if let Some(el) = pass_inp.and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                            let _ = el.style().set_property("display", "block");
                        }
                    } else {
                        if let Some(desc) = desc_el {
                            desc.set_text_content(Some("Bạn có chắc chắn muốn xóa bài viết này không?"));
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

async fn fetch_posts_once(
    w: &Window,
    doc: &Document,
    all_posts: &Rc<RefCell<HashMap<String, PostItem>>>,
    delete_target: &Rc<RefCell<Option<String>>>,
) {
    let url = format!("{DB_POSTS_URL}.json");
    let Ok(rv) = JsFuture::from(w.fetch_with_str(&url)).await else { return };
    let Ok(resp) = rv.dyn_into::<Response>() else { return };
    if !resp.ok() { return; }
    let Ok(tp) = resp.text() else { return };
    let Ok(tv) = JsFuture::from(tp).await else { return };
    let Some(raw) = tv.as_string() else { return };

    if raw.trim().is_empty() || raw.trim() == "null" {
        all_posts.borrow_mut().clear();
        render_feed(doc, &all_posts.borrow(), delete_target);
        return;
    }

    if let Ok(map) = serde_json::from_str::<HashMap<String, PostItem>>(&raw) {
        *all_posts.borrow_mut() = map;
        render_feed(doc, &all_posts.borrow(), delete_target);
    }
}

async fn create_post(
    w: Window,
    doc: Document,
    author: String,
    image_data: Rc<RefCell<Option<String>>>,
    all_posts: Rc<RefCell<HashMap<String, PostItem>>>,
    delete_target: Rc<RefCell<Option<String>>>,
) {
    let content = doc
        .get_element_by_id("postInput")
        .and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok())
        .map(|t| t.value().trim().to_string())
        .unwrap_or_default();
    let password = doc
        .get_element_by_id("postPassword")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value().trim().to_string())
        .unwrap_or_default();

    let img_opt = image_data.borrow().clone();
    if content.is_empty() && img_opt.is_none() {
        let _ = w.alert_with_message("Vui lòng nhập nội dung hoặc thêm ảnh!");
        return;
    }

    let payload = NewPostPayload {
        author: &author,
        content: &content,
        image_url: img_opt.as_deref(),
        password: if password.is_empty() { None } else { Some(password.as_str()) },
        created_at: js_sys::Date::now(),
    };

    let Ok(body_str) = serde_json::to_string(&payload) else {
        let _ = w.alert_with_message("Lỗi mã hóa dữ liệu đăng bài.");
        return;
    };

    let opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_body(&JsValue::from_str(&body_str));

    let url = format!("{DB_POSTS_URL}.json");
    match JsFuture::from(w.fetch_with_str_and_init(&url, &opts)).await {
        Ok(rv) => {
            if let Ok(resp) = rv.dyn_into::<Response>() {
                if resp.ok() {
                    if let Some(ta) = doc.get_element_by_id("postInput").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()) {
                        ta.set_value("");
                    }
                    if let Some(pi) = doc.get_element_by_id("postPassword").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                        pi.set_value("");
                    }
                    clear_image_preview(&doc, &image_data);
                    fetch_posts_once(&w, &doc, &all_posts, &delete_target).await;
                } else {
                    let _ = w.alert_with_message("Lỗi đăng bài lên máy chủ.");
                }
            }
        }
        Err(err) => {
            let msg = err.as_string().unwrap_or_else(|| "Không thể kết nối".to_string());
            let _ = w.alert_with_message(&format!("Lỗi đăng bài: {msg}"));
        }
    }
}

async fn confirm_delete_post(
    w: Window,
    doc: Document,
    all_posts: Rc<RefCell<HashMap<String, PostItem>>>,
    delete_target: Rc<RefCell<Option<String>>>,
) {
    let Some(target_id) = delete_target.borrow().clone() else { return };

    if let Some(post) = all_posts.borrow().get(&target_id) {
        if let Some(required_pw) = post.password.as_deref().filter(|p| !p.is_empty()) {
            let entered = doc
                .get_element_by_id("verifyPasswordInput")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                .map(|i| i.value().trim().to_string())
                .unwrap_or_default();
            if entered != required_pw {
                let _ = w.alert_with_message("Mật khẩu không đúng! Không thể xóa bài viết.");
                return;
            }
        }
    }

    let encoded_id = js_sys::encode_uri_component(&target_id)
        .as_string()
        .unwrap_or_else(|| target_id.clone());
    let url = format!("{DB_POSTS_URL}/{encoded_id}.json");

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
                    fetch_posts_once(&w, &doc, &all_posts, &delete_target).await;
                } else {
                    let _ = w.alert_with_message("Lỗi khi xóa bài trên máy chủ.");
                }
            }
        }
        Err(err) => {
            let msg = err.as_string().unwrap_or_else(|| "Không thể kết nối".to_string());
            let _ = w.alert_with_message(&format!("Lỗi khi xóa bài: {msg}"));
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

    if let Some(disp) = doc.get_element_by_id("userDisplay") {
        disp.set_text_content(Some(&format!("Đăng bài với tên: {current_user}")));
    }

    if let Some(btn) = doc.get_element_by_id("openMenuBtn") {
        let d = doc.clone();
        let cb = Closure::wrap(Box::new(move || set_menu_open(&d, true)) as Box<dyn FnMut()>);
        let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    for id in ["closeMenuBtn", "menuBackdrop"] {
        if let Some(el) = doc.get_element_by_id(id) {
            let d = doc.clone();
            let cb = Closure::wrap(Box::new(move || set_menu_open(&d, false)) as Box<dyn FnMut()>);
            let _ = el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }

    if let Some(logout_btn) = doc.get_element_by_id("menuLogoutBtn") {
        let w_l = w.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            remove_ls(&w_l, "loggedInUser");
            remove_ls(&w_l, "username");
            remove_ls(&w_l, "social_username");
            let _ = w_l.location().set_href("home.html");
        }) as Box<dyn FnMut(Event)>);
        let _ = logout_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let image_data: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    if let Some(rem_btn) = doc.get_element_by_id("removeImgBtn") {
        let (d_r, img_r) = (doc.clone(), image_data.clone());
        let cb = Closure::wrap(Box::new(move || clear_image_preview(&d_r, &img_r)) as Box<dyn FnMut()>);
        let _ = rem_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(img_inp) = doc.get_element_by_id("imageInput") {
        let (d_i, img_ref) = (doc.clone(), image_data.clone());
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            let Some(input) = d_i.get_element_by_id("imageInput").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) else {
                return;
            };
            let Some(file) = input.files().and_then(|fl| fl.get(0)) else {
                return;
            };
            let Ok(reader) = FileReader::new() else { return };
            let r_clone = reader.clone();
            let (d_load, img_store) = (d_i.clone(), img_ref.clone());

            let onload = Closure::once(Box::new(move |_pe: ProgressEvent| {
                let Ok(res) = r_clone.result() else { return };
                let Some(data_url) = res.as_string() else { return };

                let Ok(img) = HtmlImageElement::new() else { return };
                let img_c = img.clone();
                let (d_img, img_s) = (d_load.clone(), img_store.clone());

                let img_loaded = Closure::once(Box::new(move || {
                    let max_dim = 800.0_f64;
                    let mut width = img_c.natural_width() as f64;
                    let mut height = img_c.natural_height() as f64;
                    if width <= 0.0 || height <= 0.0 {
                        return;
                    }
                    if width > height && width > max_dim {
                        height *= max_dim / width;
                        width = max_dim;
                    } else if height > max_dim {
                        width *= max_dim / height;
                        height = max_dim;
                    }

                    let Some(doc_inner) = web_sys::window().and_then(|win| win.document()) else { return };
                    let Ok(canvas_el) = doc_inner.create_element("canvas") else { return };
                    let Ok(canvas) = canvas_el.dyn_into::<HtmlCanvasElement>() else { return };
                    canvas.set_width(width as u32);
                    canvas.set_height(height as u32);

                    if let Ok(Some(ctx_val)) = canvas.get_context("2d") {
                        if let Ok(ctx) = ctx_val.dyn_into::<CanvasRenderingContext2d>() {
                            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                                &img_c, 0.0, 0.0, width, height,
                            );
                        }
                    }

                    if let Ok(jpeg_url) = canvas.to_data_url_with_type_and_encoder_options(
                        "image/jpeg",
                        &JsValue::from_f64(0.7),
                    ) {
                        *img_s.borrow_mut() = Some(jpeg_url.clone());
                        if let Some(prev_img) = d_img.get_element_by_id("imagePreview").and_then(|e| e.dyn_into::<HtmlImageElement>().ok()) {
                            prev_img.set_src(&jpeg_url);
                        }
                        if let Some(prev_box) = d_img.get_element_by_id("previewContainer").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                            let _ = prev_box.style().set_property("display", "block");
                        }
                    }
                }));
                img.set_onload(Some(img_loaded.as_ref().unchecked_ref()));
                img_loaded.forget();
                img.set_src(&data_url);
            }));

            reader.set_onload(Some(onload.as_ref().unchecked_ref()));
            onload.forget();
            let _ = reader.read_as_data_url(&file);
        }) as Box<dyn FnMut(Event)>);
        let _ = img_inp.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let all_posts: Rc<RefCell<HashMap<String, PostItem>>> = Rc::new(RefCell::new(HashMap::new()));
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
        let (w_cf, d_cf, posts_cf, del_cf) = (w.clone(), doc.clone(), all_posts.clone(), delete_target.clone());
        let cb = Closure::wrap(Box::new(move || {
            let (w2, d2, p2, dl2) = (w_cf.clone(), d_cf.clone(), posts_cf.clone(), del_cf.clone());
            wasm_bindgen_futures::spawn_local(async move {
                confirm_delete_post(w2, d2, p2, dl2).await;
            });
        }) as Box<dyn FnMut()>);
        let _ = confirm_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(post_btn) = doc.get_element_by_id("postBtn") {
        let (w_p, d_p, img_p, posts_p, del_p, auth_p) = (
            w.clone(),
            doc.clone(),
            image_data,
            all_posts.clone(),
            delete_target.clone(),
            current_user,
        );
        let cb = Closure::wrap(Box::new(move || {
            let (w2, d2, i2, p2, dl2, a2) = (
                w_p.clone(),
                d_p.clone(),
                img_p.clone(),
                posts_p.clone(),
                del_p.clone(),
                auth_p.clone(),
            );
            wasm_bindgen_futures::spawn_local(async move {
                create_post(w2, d2, a2, i2, p2, dl2).await;
            });
        }) as Box<dyn FnMut()>);
        let _ = post_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let (w_init, d_init, posts_init, del_init) = (w.clone(), doc.clone(), all_posts.clone(), delete_target.clone());
    wasm_bindgen_futures::spawn_local(async move {
        fetch_posts_once(&w_init, &d_init, &posts_init, &del_init).await;
    });

    let poll_cb = Closure::wrap(Box::new(move || {
        let (w_poll, d_poll, posts_poll, del_poll) = (w.clone(), doc.clone(), all_posts.clone(), delete_target.clone());
        wasm_bindgen_futures::spawn_local(async move {
            fetch_posts_once(&w_poll, &d_poll, &posts_poll, &del_poll).await;
        });
    }) as Box<dyn FnMut()>);
    let _ = web_sys::window()
        .unwrap()
        .set_interval_with_callback_and_timeout_and_arguments_0(poll_cb.as_ref().unchecked_ref(), 5000);
    poll_cb.forget();

    Ok(())
}
