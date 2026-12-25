//! もぐら — セーブの形。道と線を点の列で持ち、地面・明かり・鉱脈とのつながりは読み込み時に作り直す。

use serde::{Deserialize, Serialize};

use crate::games::kit::away::Clock;
use super::logic::{Node, State};
use super::relics;

/// 稼ぎの倍率が f64 と f32 に収まる範囲。
const MOUNTAIN_MAX: u32 = 60;

/// 道は (x, y, 親までさかのぼる数)。位置は 1/10 点の整数で持つ。
type Trail = Vec<(i32, i32, u32)>;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SaveData {
    seed: u32,
    trail: Trail,
    /// 引いてある線 (先端の番号, これから掘る点)。
    routes: Vec<(usize, Vec<(i32, i32)>)>,
    /// 線ごとの、次の点を掘り進めたぶん。深い土は1点に何十分もかかるので、
    /// 残さないと、こまめに開くほど掘り進まない。
    dug: Vec<f32>,
    taken: Vec<usize>,
    coins: f64,
    levels: [u8; 3],
    found: [bool; 6],
    mountain: u32,
    /// 持ち帰った塊と、棚に並んだ物 (掘り出し物の番号)。
    bag: Vec<usize>,
    relics: Vec<usize>,
    /// 掘り当てた塊 (埋まっていた順番)。
    lumps: Vec<usize>,
    lamps: Vec<(i32, i32)>,
    hurried: bool,
    clock: Clock,
}

fn picked(flags: impl Iterator<Item = bool>) -> Vec<usize> {
    flags.enumerate().filter(|(_, on)| *on).map(|(i, _)| i).collect()
}

fn tenth(v: f32) -> i32 {
    (v * 10.0).round() as i32
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    serde_json::to_string(&SaveData {
        seed: s.seed,
        trail: s.nodes.iter().enumerate().map(|(i, n)| (tenth(n.x), tenth(n.y), (i - n.parent) as u32)).collect(),
        routes: s.routes.iter().map(|r| (r.from, r.ahead.iter().map(|&(x, y)| (tenth(x), tenth(y))).collect())).collect(),
        dug: s.routes.iter().map(|r| r.done).collect(),
        taken: picked(s.world.gems.iter().map(|g| g.taken)),
        coins: s.coins + s.harvest.as_ref().map_or(0.0, |h| h.coins),
        levels: s.levels,
        found: s.found,
        mountain: s.mountain,
        bag: s.bag.clone(),
        relics: picked(s.relics.iter().copied()),
        lumps: picked(s.world.lumps.iter().map(|l| l.taken)),
        hurried: s.hurried,
        lamps: s.lamps.iter().map(|&(x, y)| (tenth(x), tenth(y))).collect(),
        clock,
    })
    .ok()
}

pub fn decode(json: &str) -> Option<(State, Clock)> {
    let data: SaveData = serde_json::from_str(json).ok()?;
    let mut s = State::on_mountain(data.seed, data.mountain.min(MOUNTAIN_MAX));
    let nodes: Option<Vec<Node>> = data
        .trail
        .iter()
        .enumerate()
        // 親は必ず手前の点。自分を親に持つと、家までの道をたどれず止まらなくなる。
        .map(|(i, &(x, y, back))| {
            let parent = if i == 0 { 0 } else { i.checked_sub(back.max(1) as usize)? };
            Some(Node { x: x as f32 / 10.0, y: y as f32 / 10.0, parent, fresh: false })
        })
        .collect();
    s.nodes = nodes.filter(|n| !n.is_empty())?;
    for i in data.taken {
        s.world.gems.get_mut(i)?.taken = true;
    }
    for i in data.lumps {
        s.world.lumps.get_mut(i)?.taken = true;
    }
    for i in data.relics {
        *s.relics.get_mut(i)? = true;
    }
    s.bag = data.bag.into_iter().filter(|&k| k < relics::COUNT).collect();
    s.hurried = data.hurried;
    s.lamps = data.lamps.iter().map(|&(x, y)| (x as f32 / 10.0, y as f32 / 10.0)).collect();
    s.coins = data.coins.max(0.0);
    s.levels = data.levels.map(|l| l.min(16));
    s.found = data.found;
    s.refresh();
    for (i, (from, points)) in data.routes.into_iter().enumerate() {
        if from < s.nodes.len() {
            let done = data.dug.get(i).map_or(0.0, |d| d.max(0.0));
            s.restore_line(from, points.iter().map(|&(x, y)| (x as f32 / 10.0, y as f32 / 10.0)).collect(), done);
        }
    }
    s.resume();
    Some((s, data.clock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnels_lines_and_uncollected_coins_survive_closing_the_page() {
        let mut s = State::new(9);
        let from = s.nodes.len() - 1;
        s.plan(from, &[(54.0, 90.0), (70.0, 150.0)]);
        s.leave(8.0);
        let (coins, tip) = (s.harvest.as_ref().unwrap().coins, s.nodes.len());
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        s.collect();
        assert_eq!(back.nodes.len(), tip);
        let lost = back.world.dug.iter().zip(&s.world.dug).filter(|(a, b)| a != b).count();
        assert_eq!(lost, 0);
        assert!((back.coins - coins).abs() < 1e-6);
        assert_eq!(back.routes.len(), s.routes.len());
        assert_eq!(back.routes[0].ahead.len(), s.routes[0].ahead.len());
        assert_eq!(back.income(), s.income(), "鉱脈とのつながりも戻る");
    }

    #[test]
    fn opening_often_digs_as_far_as_leaving_it_alone() {
        // 1点掘るのにかかる時間より、短く刻んだ留守で比べる。
        let start = || {
            let mut s = State::new(9);
            let from = s.nodes.len() - 1;
            s.plan(from, &[(54.0, 90.0), (54.0, 200.0)]);
            s
        };
        let mut whole = start();
        let mut often = start();
        let points = whole.routes[0].ahead.len();
        whole.leave(20.0);
        for _ in 0..400 {
            often.leave(0.05);
            often.collect();
            often = decode(&encode(&often, Clock::default()).unwrap()).unwrap().0;
        }
        let left = |s: &State| s.routes.first().map_or(0, |r| r.ahead.len());
        let (a, b) = (left(&whole), left(&often));
        assert!(0 < a && a < points && a.abs_diff(b) <= 1, "残りの点: まとめて {a} / こまめに {b}");
    }

    #[test]
    fn lamps_relics_and_the_mountain_survive_closing_the_page() {
        let mut s = State::on_mountain(5, 1);
        s.hurried = true;
        s.lamps.push((30.0, 200.0));
        s.bag = vec![3, 7];
        s.relics[11] = true;
        s.world.lumps[2].taken = true;
        s.refresh();
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!((back.mountain, &back.bag, back.relics, &back.lamps), (1, &s.bag, s.relics, &s.lamps));
        assert!(back.world.lumps[2].taken && back.hurried);
        assert_eq!(back.world.lit, s.world.lit, "蛍で照らした所も戻る");
    }

    #[test]
    fn a_save_whose_tunnel_points_at_itself_still_opens() {
        let json = encode(&State::new(5), Clock::default()).unwrap().replace(",1]", ",0]");
        assert!(json.contains(",0]"));
        let (mut back, _) = decode(&json).unwrap();
        for _ in 0..60 {
            back.step(crate::games::kit::Touch::default());
        }
    }
}
