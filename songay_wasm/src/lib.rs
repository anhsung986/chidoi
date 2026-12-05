use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, Event, HtmlElement, HtmlInputElement, Window};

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

fn format_thousands_sep(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (digits.len() - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

fn parse_birth_ymd(input: &str) -> Option<(i32, i32, i32)> {
    let parts: Vec<&str> = input.trim().split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i32 = parts[0].parse().ok()?;
    let m: i32 = parts[1].parse().ok()?;
    let d: i32 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || y <= 0 {
        return None;
    }
    Some((y, m, d))
}

fn calculate_life(doc: &Document, birth_input: &str) {
    let Some((by, bm, bd)) = parse_birth_ymd(birth_input) else {
        return;
    };

    let today = js_sys::Date::new_0();
    let birth_date = js_sys::Date::new_with_year_month_day(by as u32, bm - 1, bd);

    let diff_time = today.get_time() - birth_date.get_time();
    if diff_time.is_nan() {
        return;
    }

    let total_days = (diff_time / (1000.0 * 60.0 * 60.0 * 24.0)).floor() as i64;

    let ty = today.get_full_year() as i32;
    let tm = (today.get_month() + 1) as i32;
    let td = today.get_date() as i32;

    let mut years = ty - by;
    let mut months = tm - bm;
    if months < 0 || (months == 0 && td < bd) {
        years -= 1;
        months += 12;
    }

    let total_months = (years as i64) * 12 + (months as i64);

    if let Some(info_el) = doc.get_element_by_id("infoText") {
        info_el.set_text_content(Some(&format!("Sinh ngày: {bd}/{bm}/{by}")));
    }
    if let Some(days_el) = doc.get_element_by_id("resDays") {
        days_el.set_text_content(Some(&format_thousands_sep(total_days)));
    }
    if let Some(months_el) = doc.get_element_by_id("resMonths") {
        months_el.set_text_content(Some(&format_thousands_sep(total_months)));
    }
    if let Some(years_el) = doc.get_element_by_id("resYears") {
        years_el.set_text_content(Some(&years.to_string()));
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

    if let Some(saved_birth) = get_ls(&w, "userBirthDate") {
        if let Some(inp) = doc
            .get_element_by_id("birthDateInput")
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            inp.set_value(&saved_birth);
        }
        calculate_life(&doc, &saved_birth);
    } else if let Some(info_el) = doc.get_element_by_id("infoText") {
        info_el.set_text_content(Some("Vui lòng chọn ngày sinh"));
    }

    if let Some(inp) = doc.get_element_by_id("birthDateInput") {
        let (w_i, d_i) = (w, doc);
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            if let Some(el) = d_i
                .get_element_by_id("birthDateInput")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
            {
                let val = el.value();
                set_ls(&w_i, "userBirthDate", &val);
                calculate_life(&d_i, &val);
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = inp.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    Ok(())
}
