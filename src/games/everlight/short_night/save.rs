//! 短夜のセーブ。夜番 (`super::super::save`) とは別のキーに置き、互いの進行を
//! 壊さないようにする。

#[cfg(any(target_arch = "wasm32", test))]
use serde::{Deserialize, Serialize};

#[cfg(any(target_arch = "wasm32", test))]
use super::logic::{Node, Progress};

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "everlight_short_night_save";

#[cfg(any(target_arch = "wasm32", test))]
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct SaveData {
    embers: u64,
    levels: Vec<u8>,
    nights: u32,
    best: u64,
    dawn: Option<u32>,
    seed: u32,
}

#[cfg(any(target_arch = "wasm32", test))]
fn encode(p: &Progress) -> Result<String, serde_json::Error> {
    serde_json::to_string(&SaveData {
        embers: p.embers,
        levels: p.levels.to_vec(),
        nights: p.nights,
        best: p.best,
        dawn: p.dawn,
        seed: p.seed,
    })
}

#[cfg(any(target_arch = "wasm32", test))]
fn decode(json: &str) -> Result<Progress, serde_json::Error> {
    let data: SaveData = serde_json::from_str(json)?;
    let mut p = Progress {
        embers: data.embers,
        nights: data.nights,
        best: data.best,
        dawn: data.dawn,
        seed: data.seed,
        ..Progress::default()
    };
    for (node, level) in Node::ALL.into_iter().zip(data.levels) {
        p.levels[node.index()] = level.min(node.max_level());
    }
    Ok(p)
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn save(p: &Progress) {
    let Some(storage) = storage() else { return };
    match encode(p) {
        Ok(json) => {
            if let Err(e) = storage.set_item(STORAGE_KEY, &json) {
                web_sys::console::warn_1(&format!("短夜: localStorage への保存に失敗: {e:?}").into());
            }
        }
        Err(e) => web_sys::console::warn_1(&format!("短夜: セーブの組み立てに失敗: {e}").into()),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load() -> Option<Progress> {
    let json = storage()?.get_item(STORAGE_KEY).ok()??;
    decode(&json)
        .inspect_err(|e| web_sys::console::warn_1(&format!("短夜: セーブが読めないため最初から始める: {e}").into()))
        .ok()
}

#[cfg(target_arch = "wasm32")]
pub fn delete() {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(STORAGE_KEY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_survives_a_round_trip() {
        let mut p = Progress { embers: 321, nights: 9, best: 88, dawn: Some(8), seed: 5, ..Progress::default() };
        p.levels[Node::Width.index()] = 3;
        assert_eq!(decode(&encode(&p).unwrap()).unwrap(), p);
    }

    #[test]
    fn levels_beyond_the_maximum_are_cut_back() {
        let p = decode(r#"{"levels":[200,200]}"#).unwrap();
        assert_eq!(p.level(Node::Wick), Node::Wick.max_level());
        assert_eq!(p.level(Node::Moon), 0);
    }
}
