//! 指とマウスの位置を、押している間ずっと追うための入口。
//!
//! クリックはセル単位で、触れた瞬間しか届かない。掘る向きを指で引く、落とす
//! 場所を滑らせて決めて離す、といった操作には足りないので、`index.html` が
//! 指とマウスを1本の「ポインタ」にまとめ、ゲームは毎フレームその状態を読む。
//! タッチを WASM 側で扱わない決まり (iOS Safari の黒画面対策) もそのまま守る。
//!
//! 受け付ける範囲は `capture` で毎フレーム渡す。範囲の外のタップは、これまで
//! どおりクリックとして届く。

use ratzilla::ratatui::layout::Rect;

/// ある瞬間のポインタ。位置は受け付け範囲の左上を (0,0)、右下を (1,1) とする。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    /// 起動からの押した回数と離した回数。前回との差で「今押した/離した」がわかり、
    /// フレームの合間に終わった短いタップも取りこぼさない。
    pub presses: u32,
    pub releases: u32,
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::{Pointer, Rect};
    use js_sys::{Array, Function, Object, Reflect};
    use web_sys::wasm_bindgen::{JsCast, JsValue};

    /// ポインタを受け付けるセルの矩形を渡す。画面から消える時は必ず `None`。
    pub fn capture(area: Option<Rect>) {
        let Some(win) = web_sys::window() else { return };
        let value = match area {
            None => JsValue::NULL,
            Some(a) => {
                let obj = Object::new();
                let now = win.performance().map(|p| p.now()).unwrap_or(0.0);
                for (key, v) in [("x", a.x), ("y", a.y), ("w", a.width), ("h", a.height)] {
                    let _ = Reflect::set(&obj, &key.into(), &v.into());
                }
                let _ = Reflect::set(&obj, &"updatedAt".into(), &now.into());
                obj.into()
            }
        };
        let _ = Reflect::set(&win, &"dotPointerRect".into(), &value);
    }

    pub fn poll() -> Pointer {
        let read = || -> Option<Pointer> {
            let win = web_sys::window()?;
            let read = Reflect::get(&win, &"__readDotPointer".into()).ok()?.dyn_into::<Function>().ok()?;
            let values = read.call0(&JsValue::NULL).ok()?.dyn_into::<Array>().ok()?;
            let at = |i| values.get(i).as_f64().unwrap_or(0.0);
            Some(Pointer {
                x: at(0) as f32,
                y: at(1) as f32,
                down: at(2) > 0.5,
                presses: at(3) as u32,
                releases: at(4) as u32,
            })
        };
        read().unwrap_or_default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::{Pointer, Rect};

    pub fn capture(_area: Option<Rect>) {}

    pub fn poll() -> Pointer {
        Pointer::default()
    }
}

pub use imp::{capture, poll};
