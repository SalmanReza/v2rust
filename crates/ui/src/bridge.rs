//! Thin bridge to browser and optional Tauri APIs. Application logic stays in Rust.

use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::HtmlInputElement;

use prayer_core::civil::CivilDate;

pub fn now_ms() -> i64 {
    js_sys::Date::now() as i64
}

/// Device UTC offset in minutes, east positive.
pub fn tz_offset_now() -> i32 {
    -(js_sys::Date::new_0().get_timezone_offset() as i32)
}

/// Device UTC offset for a specific local civil date (handles daylight saving).
pub fn tz_offset_for(date: CivilDate) -> i32 {
    let d = js_sys::Date::new_with_year_month_day(date.year as u32, date.month.saturating_sub(1) as i32, date.day as i32);
    -(d.get_timezone_offset() as i32)
}

pub fn local_today(tz_offset_minutes: i32) -> CivilDate {
    prayer_core::civil::local_datetime(now_ms(), tz_offset_minutes).date
}

pub fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?.local_storage().ok()??.get_item(key).ok()?
}

pub fn storage_set(key: &str, value: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
        let _ = storage.set_item(key, value);
    }
}

fn call_bridge(name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let bridge = js_sys::Reflect::get(&window, &JsValue::from_str("ptBridge"))?;
    let func = js_sys::Reflect::get(&bridge, &JsValue::from_str(name))?;
    let func: js_sys::Function = func.dyn_into()?;
    let array = js_sys::Array::new();
    for arg in args {
        array.push(arg);
    }
    func.apply(&bridge, &array)
}

pub fn bridge_tick(layer: &str, style: &str) {
    let _ = call_bridge("tick", &[JsValue::from_str(layer), JsValue::from_str(style)]);
}

pub fn bridge_download(filename: &str, text: &str) {
    let _ = call_bridge("download", &[JsValue::from_str(filename), JsValue::from_str(text)]);
}

pub fn bridge_copy(text: &str) {
    let _ = call_bridge("copy", &[JsValue::from_str(text)]);
}

pub fn bridge_fullscreen() {
    let _ = call_bridge("fullscreen", &[]);
}

pub fn bridge_notify(title: &str, body: &str, desktop: bool) {
    let _ = call_bridge("notify", &[JsValue::from_str(title), JsValue::from_str(body), JsValue::from_bool(desktop)]);
}

pub fn bridge_invoke(cmd: &str, args: JsValue) {
    let _ = call_bridge("invoke", &[JsValue::from_str(cmd), args]);
}

pub fn bridge_set_autostart(enabled: bool) {
    let args = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("enabled"), &JsValue::from_bool(enabled));
    bridge_invoke("set_autostart", args.into());
}

pub fn bridge_set_tray_tooltip(text: &str) {
    let args = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("text"), &JsValue::from_str(text));
    bridge_invoke("set_tray_tooltip", args.into());
}

pub fn bridge_is_tauri() -> bool {
    call_bridge("isTauri", &[]).map(|v| v.as_bool().unwrap_or(false)).unwrap_or(false)
}

pub fn bridge_read_text_file(input: &HtmlInputElement) -> js_sys::Promise {
    let window = web_sys::window().expect("window");
    let bridge = js_sys::Reflect::get(&window, &JsValue::from_str("ptBridge")).expect("ptBridge");
    let func = js_sys::Reflect::get(&bridge, &JsValue::from_str("readTextFile")).expect("readTextFile");
    let func: js_sys::Function = func.dyn_into().expect("function");
    func.call1(&bridge, input).expect("promise").dyn_into().expect("Promise")
}

pub fn set_document_lang(bn: bool) {
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        let _ = doc.document_element().map(|el| el.set_attribute("lang", if bn { "bn" } else { "en" }));
    }
}
