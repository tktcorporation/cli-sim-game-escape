//! 試作のセーブ。文字列1つをそのまま置くだけの薄い入口。
//!
//! キーは必ず `proto_` で始め、収録中のゲームのセーブと混ざらないようにする。

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn save(key: &str, value: &str) {
    if let Some(Err(e)) = storage().map(|s| s.set_item(key, value)) {
        web_sys::console::warn_1(&format!("試作: {key} を保存できない: {e:?}").into());
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load(key: &str) -> Option<String> {
    storage()?.get_item(key).ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn remove(key: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(key);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save(_key: &str, _value: &str) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn load(_key: &str) -> Option<String> {
    None
}
