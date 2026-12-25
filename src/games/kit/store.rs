//! セーブの置き場所 (localStorage)。形は各ゲームが決める。

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn save(key: &str, json: &str) {
    if let Some(Err(e)) = storage().map(|st| st.set_item(key, json)) {
        web_sys::console::warn_1(&format!("{key}: 保存できない: {e:?}").into());
    }
}

/// 読めないセーブは捨てずに残し、警告を出して新しく始める。
#[cfg(target_arch = "wasm32")]
pub fn load<T>(key: &str, decode: impl Fn(&str) -> Option<T>) -> Option<T> {
    let json = storage()?.get_item(key).ok()??;
    let loaded = decode(&json);
    if loaded.is_none() {
        web_sys::console::warn_1(&format!("{key}: セーブを読めないので最初から始める").into());
        let _ = storage()?.set_item(&format!("{key}_broken"), &json);
    }
    loaded
}

#[cfg(target_arch = "wasm32")]
pub fn remove(key: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(key);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save(_key: &str, _json: &str) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn load<T>(_key: &str, _decode: impl Fn(&str) -> Option<T>) -> Option<T> {
    None
}
