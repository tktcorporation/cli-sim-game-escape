//! 西へ、コンビニ — 商品の絵。横14 × 縦13点。

use super::data::Good;
use crate::dot_field::Rgb;

pub const W: usize = 14;
pub const H: usize = 13;
pub type Art = [&'static str; H];

pub fn ink(b: u8) -> Option<Rgb> {
    Some(match b {
        b'w' => [0.98, 0.97, 0.93],
        b'g' => [0.66, 0.70, 0.76],
        b'k' => [0.13, 0.11, 0.14],
        b'n' => [0.12, 0.22, 0.18],
        b'r' => [0.92, 0.24, 0.20],
        b'R' => [0.62, 0.12, 0.12],
        b'o' => [0.98, 0.58, 0.18],
        b'y' => [1.0, 0.82, 0.26],
        b'Y' => [1.0, 0.93, 0.70],
        b't' => [0.90, 0.66, 0.36],
        b'b' => [0.62, 0.36, 0.16],
        b'B' => [0.36, 0.19, 0.09],
        b'v' => [0.42, 0.78, 0.32],
        b'V' => [0.16, 0.48, 0.22],
        b'p' => [1.0, 0.56, 0.62],
        b'u' => [0.36, 0.66, 1.0],
        b'c' => [0.66, 0.90, 1.0],
        _ => return None,
    })
}

pub fn art(g: Good) -> &'static Art {
    &ARTS[g as usize]
}

const ARTS: [Art; Good::ALL.len()] = [
    // おにぎり
    [
        "......ww......",
        ".....wwww.....",
        "....wwwwww....",
        "....wwwwww....",
        "...wwwwwwww...",
        "...wwwwwwww...",
        "..wwwwwwwwww..",
        "..wwwnnnnwww..",
        ".wwwwnnnnwwww.",
        ".wwwwnnnnwwww.",
        ".wwwwnnnnwwww.",
        ".wwwwnnnnwwww.",
        "..wwwnnnnwww..",
    ],
    // お茶
    [
        ".....wwww.....",
        ".....wwww.....",
        "......vv......",
        ".....vvvv.....",
        "....vvvvvv....",
        "....vvvvvv....",
        "....VVVVVV....",
        "....VwwVwV....",
        "....VwVwwV....",
        "....VVwwVV....",
        "....VVVVVV....",
        "....vvvvvv....",
        "....vvvvvv....",
    ],
    // コーヒー
    [
        ".....g..g.....",
        "......g..g....",
        "...wwwwwwww...",
        "..wwwwwwwwww..",
        "...wwwwwwww...",
        "...bbbbbbbb...",
        "...bbbBBbbb...",
        "...bbBwBBbb...",
        "...bbBBwBbb...",
        "....bbBBbb....",
        "....wwwwww....",
        "....wwwwww....",
        "....wwwwww....",
    ],
    // サンドイッチ
    [
        "............w.",
        "..........www.",
        "........wwwyv.",
        "......wwwyyvr.",
        "....wwwyyvvrw.",
        "..wwwyyvvrrww.",
        ".wwyyvvrrwwww.",
        ".wyyvvrrwwwwt.",
        ".wyvvrrwwwwtt.",
        ".wvvrrwwwwtt..",
        ".wvrrwwwwtt...",
        ".wrrwwwttt....",
        ".wwwwttt......",
    ],
    // からあげ
    [
        "....tt..bb....",
        "...tbbttbbt...",
        "..tbbttbbbbt..",
        "..bbtbbttbbt..",
        "..tbbbbbbtbb..",
        "..rrrrrrrrrr..",
        "..rwrrwrrwrr..",
        "..rrrrrrrrrr..",
        "...rrwrrwrr...",
        "...rrrrrrrr...",
        "...rwrrwrrw...",
        "....rrrrrr....",
        "....rrrrrr....",
    ],
    // 弁当
    [
        "..............",
        "..............",
        "kkkkkkkkkkkkkk",
        "kwwwwwwkttbbtk",
        "kwwwwwwkbttbbk",
        "kwwrrwwktbbttk",
        "kwwrrwwkkkkkkk",
        "kwwwwwwkyyyvvk",
        "kwwwwwwkyyyvvk",
        "kwwwwwwkyyyrrk",
        "kkkkkkkkkkkkkk",
        ".RRRRRRRRRRRR.",
        "..............",
    ],
    // アイス
    [
        "......ww......",
        ".....wwww.....",
        "....wwwwww....",
        "....cwwwww....",
        "...wwwwwwcw...",
        "...wwccwwww...",
        "..wwwwwwwwww..",
        "..ttttttttt...",
        "...tbtbtbt....",
        "...ttbtbtt....",
        "....tbtbt.....",
        ".....tbt......",
        "......t.......",
    ],
    // プリン
    [
        "..............",
        "......rr......",
        "......rr......",
        ".....wwww.....",
        "....BBBBBB....",
        "...BBBBBBBB...",
        "...yBByyBBy...",
        "...yyyyyyyy...",
        "..yyyyyyyyyy..",
        "..yyyyyyyyyy..",
        "..yyyyyyyyyy..",
        ".gggggggggggg.",
        "..wwwwwwwwww..",
    ],
    // カップ麺
    [
        ".....g..g.....",
        "......g..g....",
        "..wwwwwwwwww..",
        ".wwwwwwwwwwww.",
        "..yyyyyyyyyy..",
        "..rrrrrrrrrr..",
        "..rrwwwwwwrr..",
        "..rrwrrrrwrr..",
        "..rrwwwwwwrr..",
        "...rrrrrrrr...",
        "...wwwwwwww...",
        "...wwwwwwww...",
        "....wwwwww....",
    ],
    // 肉まん
    [
        ".....g..g.....",
        "......g..g....",
        "......gg......",
        ".....wggw.....",
        "...wwwgwgww...",
        "..wwwgwwgwww..",
        ".wwwgwwwwgwww.",
        ".wwwwwwwwwwww.",
        "wwwwwwwwwwwwww",
        "wwwwwwwwwwwwww",
        ".wwwwwwwwwwwg.",
        "..YYYYYYYYYY..",
        "...tttttttt...",
    ],
    // シウマイ
    [
        "..............",
        "..............",
        "...vv....vv...",
        "..YvvY..YvvY..",
        ".YYppYYYYppYY.",
        ".YppppYYppppY.",
        ".YYYYYYYYYYYY.",
        "..YYYY..YYYY..",
        "tttttttttttttt",
        "tbtbtbtbtbtbtb",
        "tttttttttttttt",
        ".bbbbbbbbbbbb.",
        "..............",
    ],
    // カレーパン
    [
        "..............",
        "..............",
        ".....tttt.....",
        "...tttbttt....",
        "..ttbttttbtt..",
        ".tttttbttttt..",
        ".tbtttttttyoo.",
        ".tttbtttbyooo.",
        ".tttttttyoobo.",
        "..tbtttyoooo..",
        "...ttttyooo...",
        ".....tttoo....",
        "..............",
    ],
    // まぐろ丼
    [
        "..............",
        "....rrr.rrr...",
        "...rrprrrprr..",
        "..vrprrrrprrr.",
        "..vvrrwrrrrww.",
        ".wwwwwwwwwwww.",
        "uuuuuuuuuuuuuu",
        "uwuuwuuwuuwuuu",
        ".uuuuuuuuuuuu.",
        ".uuuuuuuuuuuu.",
        "..uuuuuuuuuu..",
        "...uuuuuuuu...",
        "....wwwwww....",
    ],
    // 味噌カツ
    [
        "..............",
        "..............",
        "..tttttttttt..",
        ".tBBBttBBBttt.",
        ".tBBBBBBBBBBt.",
        ".ttBBBBBBBBBt.",
        ".wtBBBtBBBtBw.",
        ".wwtttwtttwtw.",
        "vvwpwwtwpwtwvv",
        "vvvwwwwwwwwvvv",
        "gwwwwwwwwwwwwg",
        ".gggggggggggg.",
        "..............",
    ],
    // 天むす
    [
        "........rr....",
        ".......rrrr...",
        "......orrr....",
        "....otttr.....",
        "....ttttt.....",
        "...wttttww....",
        "...wwttwwww...",
        "..wwwwwwwwww..",
        "..wnnnnnnnnw..",
        ".wwnnnnnnnnww.",
        ".wwnnnnnnnnww.",
        ".wwwwwwwwwwww.",
        "..wwwwwwwwww..",
    ],
    // 小倉トースト
    [
        "..............",
        "..bbbb..bbbb..",
        ".btttbbbbtttb.",
        ".btttttttttb..",
        ".btRRRRRRRRtb.",
        "..tRBRRRBRRt..",
        "..tRRRwwRRRt..",
        "..tRRwwwwRRt..",
        "..tRBRwwRBRt..",
        "..tRRRRRRRRt..",
        "..tttttttttt..",
        "..bbbbbbbbbb..",
        "..............",
    ],
    // たこ焼き
    [
        "........k.....",
        ".......k......",
        "..bbbbkbbbbb..",
        ".bBBBBkBBBBBb.",
        ".BBvBBwBBvBBB.",
        ".BwwBBBwwBBwB.",
        ".tBBwttBBwBBt.",
        ".tttttttttttt.",
        "..tttt..tttt..",
        "wwwwwwwwwwwwww",
        ".rrwwrrwwrrww.",
        "..wwwwwwwwww..",
        "..............",
    ],
    // 串カツ
    [
        "..............",
        "....tt..tt....",
        "...tbbttbbt...",
        "wwttbbttbbttw.",
        "...tbbttbbt...",
        "....tt..tt....",
        "..............",
        "....tt..tt....",
        "...tbbttbbt...",
        "wwttbbttbbttw.",
        "...tbbttbbt...",
        "....tt..tt....",
        "..............",
    ],
    // ミックスジュース
    [
        ".........rr...",
        "........rr....",
        ".......wr.....",
        "..cccccwcccc..",
        "..cooooooooc..",
        "..cooyooooyc..",
        "..cYooooYooc..",
        "...cooYoooc...",
        "...coooooyc...",
        "...coyooooc...",
        "...cooooYoc...",
        "....cooooc....",
        "....cccccc....",
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_fills_its_frame() {
        for (i, a) in ARTS.iter().enumerate() {
            assert!(a.iter().all(|l| l.len() == W), "{:?}", Good::ALL[i]);
        }
    }
}
