//! もぐら — セーブの置き場所。形は `codec.rs` が決める。

use super::away::Clock;
use super::logic::State;

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "mogura_save_v1";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn save(s: &State, clock: Clock) {
    let Some(json) = super::codec::encode(s, clock) else { return };
    if let Some(Err(e)) = storage().map(|st| st.set_item(STORAGE_KEY, &json)) {
        web_sys::console::warn_1(&format!("もぐら: 保存できない: {e:?}").into());
    }
}

/// 読めないセーブは捨てずに残し、警告を出して新しく始める。
#[cfg(target_arch = "wasm32")]
pub fn load() -> Option<(State, Clock)> {
    let json = storage()?.get_item(STORAGE_KEY).ok()??;
    let loaded = super::codec::decode(&json);
    if loaded.is_none() {
        web_sys::console::warn_1(&"もぐら: セーブを読めないので最初から始める".into());
        let _ = storage()?.set_item(&format!("{STORAGE_KEY}_broken"), &json);
    }
    loaded
}

#[cfg(target_arch = "wasm32")]
pub fn delete_save() {
    if let Some(s) = storage() {
        let _ = s.remove_item(STORAGE_KEY);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save(_s: &State, _clock: Clock) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn load() -> Option<(State, Clock)> {
    None
}
