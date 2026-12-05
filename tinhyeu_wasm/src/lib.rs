use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement, HtmlInputElement, Window};

const ADMIN_KEY: &str = "sungtuananh";
const HISTORY_KEY: &str = "love_v4";

#[derive(Deserialize, Serialize, Clone)]
struct LoveHistoryItem {
    id: i64,
    info: String,
    val: String,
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

fn close_modal(doc: &Document) {
    if let Some(m) = doc
        .get_element_by_id("customModal")
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
    {
        let _ = m.style().set_property("display", "none");
    }
}

fn bind_close_button(doc: &Document) {
    if let Some(btn) = doc.get_element_by_id("modalCloseBtn") {
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            close_modal(&d_c);
        }) as Box<dyn FnMut()>);
        let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

fn show_custom_alert(doc: &Document, msg: &str) {
    if let Some(txt) = doc.get_element_by_id("modalText") {
        txt.set_text_content(Some(msg));
    }
    if let Some(pc) = doc
        .get_element_by_id("passwordContainer")
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
    {
        let _ = pc.style().set_property("display", "none");
    }
    if let Some(btns) = doc.get_element_by_id("modalButtons") {
        btns.set_inner_html(r#"<button type="button" class="btn-modal" id="modalCloseBtn">Đóng</button>"#);
        bind_close_button(doc);
    }
    if let Some(m) = doc
        .get_element_by_id("customModal")
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
    {
        let _ = m.style().set_property("display", "flex");
    }
}

fn load_history_items(w: &Window) -> Vec<LoveHistoryItem> {
    let mut items: Vec<LoveHistoryItem> = get_ls(w, HISTORY_KEY)
        .and_then(|raw| serde_json::from_str::<Vec<LoveHistoryItem>>(&raw).ok())
        .unwrap_or_default();

    for item in &mut items {
        if item.info.contains('&') {
            item.info = item.info.replace('&', "-");
        }
    }

    if let Ok(encoded) = serde_json::to_string(&items) {
        set_ls(w, HISTORY_KEY, &encoded);
    }
    items
}

fn render_history(w: &Window, doc: &Document) {
    let Some(list) = doc.get_element_by_id("historyList") else { return };
    let items = load_history_items(w);

    let mut html_out = String::new();
    for item in &items {
        let safe_info = esc_html(&item.info);
        let safe_val = esc_html(&item.val);
        html_out.push_str(&format!(
            r#"<li class="history-item">
              <input type="checkbox" class="del-check" data-id="{}">
              <div class="item-info">
                <span>{safe_info}</span>
                <strong>{safe_val}</strong>
              </div>
            </li>"#,
            item.id
        ));
    }
    list.set_inner_html(&html_out);
}

fn calculate_love(w: &Window, doc: &Document) {
    let read_num = |id: &str| -> Option<i64> {
        doc.get_element_by_id(id)
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
            .and_then(|i| {
                let v = i.value().trim().to_string();
                if v.is_empty() { None } else { v.parse::<i64>().ok() }
            })
    };

    let (Some(d1), Some(m1), Some(d2), Some(m2)) =
        (read_num("d1"), read_num("m1"), read_num("d2"), read_num("m2"))
    else {
        show_custom_alert(doc, "Vui lòng điền đầy đủ thông tin ngày tháng!");
        return;
    };

    if !(1..=31).contains(&d1)
        || !(1..=31).contains(&d2)
        || !(1..=12).contains(&m1)
        || !(1..=12).contains(&m2)
    {
        show_custom_alert(doc, "Ngày hoặc tháng nhập vào không hợp lệ!");
        return;
    }

    let val1 = d1 * 31 + m1;
    let val2 = d2 * 31 + m2;

    let sum_val = val1 + val2;
    let diff_val = (val1 - val2).abs();
    let prod_val = (val1 * val2) % 997;

    let raw_score = (sum_val * 7 + prod_val * 13 - diff_val * 3) % 51;
    let score = 50 + raw_score.abs();
    let score_str = format!("{score}%");

    if let Some(res_el) = doc.get_element_by_id("result") {
        res_el.set_text_content(Some(&score_str));
    }

    let mut history = load_history_items(w);
    let info_key = format!("{d1}/{m1} - {d2}/{m2}");
    history.retain(|x| x.info != info_key);

    let now_id = js_sys::Date::now() as i64;
    history.insert(
        0,
        LoveHistoryItem {
            id: now_id,
            info: info_key,
            val: score_str,
        },
    );

    if let Ok(encoded) = serde_json::to_string(&history) {
        set_ls(w, HISTORY_KEY, &encoded);
    }

    render_history(w, doc);
}

fn open_delete_modal(w: &Window, doc: &Document) {
    let Ok(checked) = doc.query_selector_all(".del-check:checked") else { return };
    if checked.length() == 0 {
        show_custom_alert(doc, "Vui lòng tích chọn mục cần xóa trong danh sách!");
        return;
    }

    if let Some(txt) = doc.get_element_by_id("modalText") {
        txt.set_text_content(Some("XÁC NHẬN ADMIN\nNhập mật mã Quản trị viên để xóa:"));
    }
    if let Some(pw_inp) = doc
        .get_element_by_id("adminPassInput")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
    {
        pw_inp.set_value("");
    }
    if let Some(pc) = doc
        .get_element_by_id("passwordContainer")
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
    {
        let _ = pc.style().set_property("display", "flex");
    }
    if let Some(btns) = doc.get_element_by_id("modalButtons") {
        btns.set_inner_html(
            r#"<button type="button" class="btn-modal btn-secondary" id="modalCloseBtn">Hủy</button>
              <button type="button" class="btn-modal" id="modalConfirmDelBtn">Xác nhận</button>"#,
        );
        bind_close_button(doc);

        if let Some(cf_btn) = doc.get_element_by_id("modalConfirmDelBtn") {
            let (w_cf, d_cf) = (w.clone(), doc.clone());
            let cb = Closure::wrap(Box::new(move || {
                confirm_delete(&w_cf, &d_cf);
            }) as Box<dyn FnMut()>);
            let _ = cf_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }
    if let Some(m) = doc
        .get_element_by_id("customModal")
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
    {
        let _ = m.style().set_property("display", "flex");
    }
}

fn confirm_delete(w: &Window, doc: &Document) {
    let pass = doc
        .get_element_by_id("adminPassInput")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
        .unwrap_or_default();

    if pass == ADMIN_KEY {
        let mut ids_to_delete: HashSet<i64> = HashSet::new();
        if let Ok(checked) = doc.query_selector_all(".del-check:checked") {
            for i in 0..checked.length() {
                if let Some(el) = checked.item(i) {
                    if let Ok(id_val) = el.get_attribute("data-id").unwrap_or_default().parse::<i64>() {
                        ids_to_delete.insert(id_val);
                    }
                }
            }
        }

        let history = load_history_items(w);
        let new_history: Vec<LoveHistoryItem> = history
            .into_iter()
            .filter(|item| !ids_to_delete.contains(&item.id))
            .collect();

        if let Ok(encoded) = serde_json::to_string(&new_history) {
            set_ls(w, HISTORY_KEY, &encoded);
        }

        render_history(w, doc);
        close_modal(doc);
        show_custom_alert(doc, "Hệ thống đã xóa dữ liệu thành công.");
    } else {
        show_custom_alert(doc, "Mật mã quản trị không chính xác!");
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

    render_history(&w, &doc);
    bind_close_button(&doc);

    if let Some(calc_btn) = doc.get_element_by_id("calcBtn") {
        let (w_c, d_c) = (w.clone(), doc.clone());
        let cb = Closure::wrap(Box::new(move || {
            calculate_love(&w_c, &d_c);
        }) as Box<dyn FnMut()>);
        let _ = calc_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(del_btn) = doc.get_element_by_id("openDeleteModalBtn") {
        let (w_o, d_o) = (w, doc);
        let cb = Closure::wrap(Box::new(move || {
            open_delete_modal(&w_o, &d_o);
        }) as Box<dyn FnMut()>);
        let _ = del_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    Ok(())
  }
              
