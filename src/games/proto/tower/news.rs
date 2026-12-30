//! 自販機の塔 — 町のうわさ。持っている物と起きた事に合わせて、一行だけ流れる。

use super::data::Guest;
use super::logic::State;

/// (出る条件の階の数, うわさ)。
const TALK: [(usize, &str); 44] = [
    (1, "だれも通らない路地に、灯りが1つ"),
    (1, "野良猫が、機械の上で寝ている"),
    (1, "みずは、つめたい"),
    (1, "どこかで、小銭の落ちる音"),
    (2, "散歩の人が、2度見した"),
    (2, "川の音で、お茶がすすむ"),
    (2, "釣り人が、釣らずに飲んでいる"),
    (3, "始発の客が、列を作った"),
    (3, "駅員さんも、こっそり1杯"),
    (3, "乗りすごす人が増えているらしい"),
    (4, "湯上がりの子が、2本目をねだる"),
    (4, "番台さん、商売がたきと認める"),
    (4, "絵の山が、少し高くなった気がする"),
    (5, "同じ玉が、3つ続けて出た"),
    (5, "大人のほうが、真剣だ"),
    (5, "射的屋が、のれんをたたんだ"),
    (6, "屋上で、湯気が3分待っている"),
    (6, "会議は、屋上で決まるらしい"),
    (6, "下を見ると、最初の1台が点に見える"),
    (7, "かみなりは、よく冷やしてどうぞ"),
    (7, "髪の立った客が、うれしそうに帰る"),
    (7, "天気予報士が、質問に来た"),
    (8, "わたぐもは、返品できません"),
    (8, "鳥が、小銭を運んでくる"),
    (8, "雨の日は、売り物が減る"),
    (9, "うさぎが、つき方にうるさい"),
    (9, "地球が、手のひらに乗りそうだ"),
    (9, "月に、行列ができている"),
    (10, "ほしは、1人1つまで"),
    (10, "夜空が、少し暗くなった"),
    (10, "願いごとの、取り消しが相次ぐ"),
    (11, "ゆめで買った物が、枕元にある"),
    (11, "羊が、数えられるのをいやがる"),
    (11, "起きたら、もう1本買っていた"),
    (12, "きのうの分は、きのう売り切れた"),
    (12, "このうわさは、あした聞いた"),
    (12, "最初の客は、あなただったらしい"),
    (13, "うらがわでは、客が品を出す"),
    (13, "小銭が、上へ落ちていく"),
    (14, "「  」が、よく売れている"),
    (14, "名前を売った人が、来た人に聞く"),
    (15, "だれもいない路地に、灯りが1つ"),
    (15, "はじまりは、いつも売り切れ"),
    (15, "猫だけが、全部知っている顔"),
];

/// 今の塔に合ううわさを選ぶ。新しい階の話ほど出やすい。
pub fn pick(s: &State, seed: u32) -> String {
    let open = s.open();
    let roll = crate::games::proto::jihan::art::hash(seed * 31 + 7);
    if seed % 5 == 3 && s.town > 0 {
        return format!("前の町から、{}枚ののれんが届いた", s.noren);
    }
    if seed % 6 == 4 && s.caught[0] >= 3 {
        return format!("あの猫、これで{}回目", s.caught[0]);
    }
    if seed % 7 == 5 && s.machines() >= 50 {
        return format!("{}台が、いっせいに光っている", s.machines());
    }
    let near: Vec<&str> = TALK.iter().filter(|t| t.0 <= open && t.0 + 2 > open).map(|t| t.1).collect();
    let all: Vec<&str> = TALK.iter().filter(|t| t.0 <= open).map(|t| t.1).collect();
    let from = if seed % 3 == 2 { &all } else { &near };
    from[(roll * from.len() as f32) as usize % from.len()].to_string()
}

pub fn opened(k: usize) -> &'static str {
    [
        "路地裏に、灯りがともった",
        "川べりに、2つ目の灯り",
        "駅のホームまで、のびた",
        "湯上がりの人が、ふり向いた",
        "夜店の通りが、できていた",
        "気づけば、屋上に出ていた",
        "鉄塔が、鳴っている",
        "雲の上にも、客はいた",
        "うさぎが、小銭を持っている",
        "星が、値札をつけている",
        "ここは、だれの夢だろう",
        "きのうが、売られている",
        "裏返しの町に、着いた",
        "言葉が、足りなくなってきた",
        "この路地を、知っている",
    ][k]
}

pub fn ranked(rank: usize) -> &'static str {
    ["", "電球がついた", "光る看板が出た", "金の縁と赤い敷物", "虹の灯り", "光の粒が舞う", "人があふれる", "光の柱が増えた", "まぶしい", "もう、昼より明るい"][rank.min(9)]
}

pub fn caught(g: Guest, s: &State) -> (String, String) {
    let left = |secs: Option<f64>| secs.map_or(String::new(), |t| format!("{t:.0}秒"));
    match g {
        Guest::Cat => ("猫が招いた ×7".into(), left(s.rush.map(|r| r.1))),
        Guest::Balloon => ("風船の手紙".into(), "小銭がどっさり".into()),
        Guest::Fox => ("狐の行列".into(), left(s.queue.map(|q| q.1))),
        Guest::Tanuki => ("狸の値切り 3割引".into(), left(Some(s.sale))),
        Guest::Whale => ("くじらの落とし物".into(), "小銭の雨".into()),
        Guest::Alien => ("空からの差し入れ".into(), "一番上に、2台".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::proto::tower::data::FLOORS;

    #[test]
    fn every_stage_of_the_tower_has_something_to_say() {
        let mut s = State::new(1);
        for open in 1..=FLOORS {
            s.count[..open].fill(1);
            for seed in 0..60 {
                let line = pick(&s, seed);
                assert!(!line.is_empty() && line.chars().count() <= 17, "{line}");
            }
        }
        assert!((0..FLOORS).all(|k| opened(k).chars().count() <= 17));
    }
}
