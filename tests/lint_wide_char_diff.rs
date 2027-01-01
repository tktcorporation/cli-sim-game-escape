//! ratzilla 0.3.0 の DOM 描画が依存する ratatui の差分仕様を固定するテスト。
//!
//! ratzilla は全角文字を描くと右隣のセルを幅 0 にし、そのセルが差分に
//! 再び現れるまで戻さない。ratatui-core 0.1.2 は全角の後続セルを再送しないため、
//! 日本語が空白や半角に置き換わる行が左へ詰まる。

use ratzilla::ratatui::buffer::Buffer;

#[test]
fn replacing_wide_chars_redraws_the_trailing_cells() {
    let previous = Buffer::with_lines(["設定ok"]);
    let next = Buffer::with_lines(["    ok"]);

    let columns: Vec<u16> = previous.diff(&next).iter().map(|(x, _, _)| *x).collect();

    assert_eq!(columns, vec![0, 1, 2, 3]);
}
