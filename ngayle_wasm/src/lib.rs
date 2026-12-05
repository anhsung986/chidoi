use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement, Window};

struct Holiday {
    name: &'static str,
    day: i32,
    month: i32,
}

const SOLAR_HOLIDAYS: &[Holiday] = &[
    Holiday { name: "Tết Dương Lịch", day: 1, month: 1 },
    Holiday { name: "Ngày thành lập Đảng CS Việt Nam", day: 3, month: 2 },
    Holiday { name: "Ngày Lễ Tình Nhân (Valentine)", day: 14, month: 2 },
    Holiday { name: "Ngày Thầy thuốc Việt Nam", day: 27, month: 2 },
    Holiday { name: "Ngày Quốc tế Phụ nữ", day: 8, month: 3 },
    Holiday { name: "Ngày thành lập Đoàn TNCS Hồ Chí Minh", day: 26, month: 3 },
    Holiday { name: "Ngày Giải phóng miền Nam", day: 30, month: 4 },
    Holiday { name: "Ngày Quốc tế Lao động", day: 1, month: 5 },
    Holiday { name: "Ngày Chiến thắng Điện Biên Phủ", day: 7, month: 5 },
    Holiday { name: "Ngày sinh Chủ tịch Hồ Chí Minh", day: 19, month: 5 },
    Holiday { name: "Ngày Quốc tế Thiếu nhi", day: 1, month: 6 },
    Holiday { name: "Ngày Thương binh - Liệt sĩ", day: 27, month: 7 },
    Holiday { name: "Ngày Quốc khánh Việt Nam", day: 2, month: 9 },
    Holiday { name: "Ngày Phụ nữ Việt Nam", day: 20, month: 10 },
    Holiday { name: "Ngày Lễ Hóa Lộ (Halloween)", day: 31, month: 10 },
    Holiday { name: "Ngày Nhà giáo Việt Nam", day: 20, month: 11 },
    Holiday { name: "Ngày thành lập Quân đội Nhân dân VN", day: 22, month: 12 },
    Holiday { name: "Ngày Lễ Giáng Sinh (Noel)", day: 25, month: 12 },
];

const LUNAR_HOLIDAYS: &[Holiday] = &[
    Holiday { name: "Tết Nguyên Đán (Mùng 1 Tết)", day: 1, month: 1 },
    Holiday { name: "Giỗ Tổ Hùng Vương", day: 10, month: 3 },
];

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

fn weekday_vi(w: i32) -> &'static str {
    match w {
        0 => "Chủ Nhật",
        1 => "Thứ Hai",
        2 => "Thứ Ba",
        3 => "Thứ Tư",
        4 => "Thứ Năm",
        5 => "Thứ Sáu",
        _ => "Thứ Bảy",
    }
}

fn update_clock(doc: &Document) {
    let now = js_sys::Date::new_0();
    let wd = weekday_vi(now.get_day() as i32);
    let day = now.get_date();
    let month = now.get_month() + 1;
    let year = now.get_full_year();
    let hours = now.get_hours();
    let minutes = now.get_minutes();
    let seconds = now.get_seconds();

    let text = format!(
        "{wd}, {day:02}/{month:02}/{year} - {hours:02}:{minutes:02}:{seconds:02}"
    );
    if let Some(el) = doc.get_element_by_id("current-time") {
        el.set_text_content(Some(&text));
    }
}

fn get_solar_date_from_lunar(lunar_year: i32, lunar_month: i32, lunar_day: i32) -> Option<js_sys::Date> {
    let global = js_sys::global();
    let lc = js_sys::Reflect::get(&global, &JsValue::from_str("LunarCalendar")).ok()?;
    if lc.is_undefined() || lc.is_null() {
        return None;
    }
    let fn_val = js_sys::Reflect::get(&lc, &JsValue::from_str("lunarToSolar")).ok()?;
    let func = fn_val.dyn_ref::<js_sys::Function>()?;

    let converted = func
        .call4(
            &lc,
            &JsValue::from_f64(lunar_year as f64),
            &JsValue::from_f64(lunar_month as f64),
            &JsValue::from_f64(lunar_day as f64),
            &JsValue::from_bool(false),
        )
        .ok()?;
    if converted.is_undefined() || converted.is_null() {
        return None;
    }

    let y = js_sys::Reflect::get(&converted, &JsValue::from_str("year"))
        .ok()?
        .as_f64()? as i32;
    let m = js_sys::Reflect::get(&converted, &JsValue::from_str("month"))
        .ok()?
        .as_f64()? as i32;
    let d = js_sys::Reflect::get(&converted, &JsValue::from_str("day"))
        .ok()?
        .as_f64()? as i32;

    Some(js_sys::Date::new_with_year_month_day(y as u32, m - 1, d))
}

fn check_upcoming_holidays(doc: &Document) {
    let now = js_sys::Date::new_0();
    let current_year = now.get_full_year() as i32;
    let now_ms = now.get_time();
    let ms_per_day = 1000.0 * 60.0 * 60.0 * 24.0;

    let mut nearest_name: Option<&str> = None;
    let mut nearest_date_str = String::new();
    let mut min_days_left: i32 = 999;

    for h in SOLAR_HOLIDAYS {
        let mut h_date = js_sys::Date::new_with_year_month_day(current_year as u32, h.month - 1, h.day);
        let mut diff_days = ((h_date.get_time() - now_ms) / ms_per_day).ceil() as i32;

        if diff_days < 0 {
            h_date = js_sys::Date::new_with_year_month_day((current_year + 1) as u32, h.month - 1, h.day);
            diff_days = ((h_date.get_time() - now_ms) / ms_per_day).ceil() as i32;
        }

        if (0..=7).contains(&diff_days) && diff_days < min_days_left {
            min_days_left = diff_days;
            nearest_name = Some(h.name);
            nearest_date_str = format!("{} tháng {} (Dương lịch)", h.day, h.month);
        }
    }

    for y in [current_year, current_year + 1] {
        for lh in LUNAR_HOLIDAYS {
            if let Some(solar_date) = get_solar_date_from_lunar(y, lh.month, lh.day) {
                let diff_days = ((solar_date.get_time() - now_ms) / ms_per_day).ceil() as i32;
                if (0..=7).contains(&diff_days) && diff_days < min_days_left {
                    min_days_left = diff_days;
                    nearest_name = Some(lh.name);
                    nearest_date_str = format!("{}/{} Âm lịch", lh.day, lh.month);
                }
            }
        }
    }

    let banner = doc
        .get_element_by_id("holiday-alert-banner")
        .and_then(|e| e.dyn_into::<HtmlElement>().ok());
    let alert_text = doc.get_element_by_id("holiday-alert-text");

    if let (Some(b), Some(txt)) = (banner, alert_text) {
        if let Some(name) = nearest_name.filter(|_| min_days_left <= 7) {
            let _ = b.style().set_property("display", "flex");
            let safe_name = esc_html(name);
            if min_days_left == 0 {
                txt.set_inner_html(&format!(
                    "🎉 Hôm nay là <span>{safe_name}</span>! Chúc bạn có một ngày lễ thật ý nghĩa!"
                ));
            } else {
                let safe_date = esc_html(&nearest_date_str);
                txt.set_inner_html(&format!(
                    "⏳ Sắp đến <span>{safe_name}</span> ({safe_date}) - Còn lại {min_days_left} ngày nữa!"
                ));
            }
        } else {
            let _ = b.style().set_property("display", "none");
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

    update_clock(&doc);
    check_upcoming_holidays(&doc);

    let d_tick = doc.clone();
    let cb = Closure::wrap(Box::new(move || {
        update_clock(&d_tick);
        check_upcoming_holidays(&d_tick);
    }) as Box<dyn FnMut()>);
    w.set_interval_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), 1000)?;
    cb.forget();

    Ok(())
  }
