use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Event, HtmlElement, HtmlInputElement, MouseEvent, Window};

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

fn filter_table(doc: &Document) {
    let filter_raw = doc
        .get_element_by_id("searchInput")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
        .unwrap_or_default();
    let filter_upper = filter_raw.to_uppercase();

    let selected_month = doc
        .get_element_by_id("monthSelect")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
        .unwrap_or_default();

    let target_month: Option<u32> = if selected_month.is_empty() {
        None
    } else {
        selected_month.parse::<u32>().ok()
    };

    let Some(table) = doc.get_element_by_id("myTable") else {
        return;
    };
    let Ok(rows) = table.query_selector_all("tbody tr") else {
        return;
    };

    for i in 0..rows.length() {
        let Some(row_el) = rows.item(i).and_then(|n| n.dyn_into::<HtmlElement>().ok()) else {
            continue;
        };
        let Ok(cells) = row_el.query_selector_all("td") else {
            continue;
        };
        if cells.length() < 3 {
            continue;
        }

        let name_val = cells.item(1).map(|c| c.text_content().unwrap_or_default()).unwrap_or_default();
        let date_val = cells.item(2).map(|c| c.text_content().unwrap_or_default()).unwrap_or_default();

        let matches_search = filter_upper.is_empty()
            || name_val.to_uppercase().contains(&filter_upper)
            || date_val.contains(&filter_raw);

        let matches_month = match target_month {
            None => true,
            Some(m) => {
                let parts: Vec<&str> = date_val.trim().split('/').collect();
                if parts.len() == 3 {
                    parts[1].trim().parse::<u32>().map(|bm| bm == m).unwrap_or(false)
                } else {
                    false
                }
            }
        };

        let _ = row_el.style().set_property(
            "display",
            if matches_search && matches_month { "" } else { "none" },
        );
    }
}

fn close_dropdown(doc: &Document) {
    if let Some(menu) = doc.get_element_by_id("dropdownMenu") {
        let _ = menu.class_list().remove_1("show");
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

    if let Some(btn) = doc.get_element_by_id("dropdownBtn") {
        let d_btn = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(menu) = d_btn.get_element_by_id("dropdownMenu") {
                let _ = menu.class_list().toggle("show");
            }
        }) as Box<dyn FnMut()>);
        let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Ok(items) = doc.query_selector_all("#dropdownMenu .dropdown-item") {
        for i in 0..items.length() {
            if let Some(item) = items.item(i) {
                let month_val = item.get_attribute("data-month").unwrap_or_default();
                let label_val = item.get_attribute("data-label").unwrap_or_default();
                let d_item = doc.clone();
                let cb = Closure::wrap(Box::new(move || {
                    if let Some(hid) = d_item.get_element_by_id("monthSelect").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                        hid.set_value(&month_val);
                    }
                    if let Some(txt) = d_item.get_element_by_id("selectedMonthText") {
                        txt.set_text_content(Some(&label_val));
                    }
                    if let Ok(all_items) = d_item.query_selector_all("#dropdownMenu .dropdown-item") {
                        for j in 0..all_items.length() {
                            if let Some(el) = all_items.item(j) {
                                let _ = el.class_list().remove_1("active");
                            }
                        }
                    }
                    let _ = item.class_list().add_1("active");
                    close_dropdown(&d_item);
                    filter_table(&d_item);
                }) as Box<dyn FnMut()>);
                let _ = item.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }

    let d_doc = doc.clone();
    let cb_doc = Closure::wrap(Box::new(move |ev: MouseEvent| {
        let clicked_inside = ev
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|el| el.closest(".custom-dropdown").ok().flatten())
            .is_some();
        if !clicked_inside {
            close_dropdown(&d_doc);
        }
    }) as Box<dyn FnMut(MouseEvent)>);
    let _ = doc.add_event_listener_with_callback("click", cb_doc.as_ref().unchecked_ref());
    cb_doc.forget();

    if let Some(search_inp) = doc.get_element_by_id("searchInput") {
        let d_search = doc.clone();
        let cb_search = Closure::wrap(Box::new(move |_ev: Event| {
            filter_table(&d_search);
        }) as Box<dyn FnMut(Event)>);
        let _ = search_inp.add_event_listener_with_callback("keyup", cb_search.as_ref().unchecked_ref());
        let _ = search_inp.add_event_listener_with_callback("input", cb_search.as_ref().unchecked_ref());
        cb_search.forget();
    }

    Ok(())
                                       }
