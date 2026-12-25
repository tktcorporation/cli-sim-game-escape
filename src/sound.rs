//! 操作フィードバック (効果音 + ハプティクス) の薄いラッパー。
//!
//! 実体は `index.html` の `window.__playSound(name)`。同じ name で
//! - 効果音: Web Audio API で oscillator + envelope を合成 (`SOUNDS` テーブル)
//! - 振動:   Vibration API (`navigator.vibrate`) で触覚 (`VIBRATION` テーブル)
//! を駆動する。振動は Android Chrome 等のみで、iOS Safari は Vibration API
//! 非対応のため別途 index.html 側の touch ハンドラが `<input switch>` トリック
//! でタップ触覚を出す (こちらは `play()` 経由ではなく実ジェスチャ駆動)。
//!
//! Rust 側はキー名を渡すだけで、音色・振動パターンの定義や AudioContext の
//! ライフサイクルは JS 側が握る。
//!
//! WASM ビルドでのみ実フィードバックを出し、native (cargo test) では no-op。
//! `play("...")` を呼ぶ箇所はゲームロジックの好きな場所に置いてよい。
//!
//! ## イベント名一覧 (JS 側 `SOUNDS` / `VIBRATION` テーブルと同期させる)
//!
//! - 汎用: `click`, `select`, `error`
//! - 購入系: `purchase`, `enhance`
//! - 進化系: `level_up`
//! - 汎用フィードバック (複数ゲームで使う想定): `damage`, `victory`, `defeat`
//! - 群れを薙ぐゲーム向け (1秒に何度も鳴る前提の軽い音): `kill`, `ember`, `drill`, `tick`, `sand`, `bloom`
//! - abyss: `gacha`, `hit_hero`, `boss_appear`, `floor_clear`, `critical`

#[cfg(target_arch = "wasm32")]
mod imp {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        // index.html の `<script>` 内で `window.__playSound` として定義。
        // catch (_e) で握りつぶしているので `js_name` 解決失敗以外は throw しない。
        #[wasm_bindgen(js_namespace = window, js_name = __playSound, catch)]
        fn js_play_sound(name: &str) -> Result<(), JsValue>;
    }

    pub fn play(name: &str) {
        // 失敗 (関数が未定義 / AudioContext 未対応) は無視。音が出ないだけで
        // ゲーム本体は止めない。
        let _ = js_play_sound(name);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    pub fn play(_name: &str) {
        // native (cargo test) では何もしない。テストから sound::play() を
        // 呼ぶコード経路を素通しさせるための stub。
    }
}

pub use imp::play;

// 音色名は文字列 1 箇所に集約する。typo を防ぐ意図と、JS 側の `SOUNDS`
// テーブルとの対応関係を Rust 側から grep 一発で辿れるようにするため。
pub const CLICK: &str = "click";
pub const SELECT: &str = "select";
pub const ERROR: &str = "error";
pub const PURCHASE: &str = "purchase";
pub const ENHANCE: &str = "enhance";
pub const LEVEL_UP: &str = "level_up";

// 汎用フィードバック。特定ゲームに紐付かない「ダメージを受けた/与えた」
// 「勝った/負けた」を表す。
pub const DAMAGE: &str = "damage";
pub const VICTORY: &str = "victory";
pub const DEFEAT: &str = "defeat";

// 1秒に何度も鳴る前提の軽い音。`EMBER` は続けて鳴らすと JS 側で音程が
// 上がっていき、まとめて拾うほど気持ちよくなる。
pub const KILL: &str = "kill";
pub const EMBER: &str = "ember";
/// 土を削る音。掘っている間、鳴らし続ける。
pub const DRILL: &str = "drill";
/// 灯りが1つ進む音。
pub const TICK: &str = "tick";
/// 砂の塊が落ちて崩れる音。
pub const SAND: &str = "sand";
/// 花火が開く音。連鎖の速さで重なる。
pub const BLOOM: &str = "bloom";

pub const GACHA: &str = "gacha";
pub const HIT_HERO: &str = "hit_hero";
pub const BOSS_APPEAR: &str = "boss_appear";
pub const FLOOR_CLEAR: &str = "floor_clear";
pub const CRITICAL: &str = "critical";
