//! 西へ、コンビニ — 商品と街の中身。

/// 棚に並べる商品。並びはセーブの番号になる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Good {
    Onigiri,
    Tea,
    Coffee,
    Sandwich,
    Chicken,
    Bento,
    Ice,
    Pudding,
    Noodle,
    Bun,
    Shumai,
    CurryBread,
    TunaBowl,
    MisoKatsu,
    Tenmusu,
    AnToast,
    Takoyaki,
    Kushikatsu,
    MixJuice,
}

use Good::*;

impl Good {
    pub const ALL: [Good; 19] = [
        Onigiri, Tea, Coffee, Sandwich, Chicken, Bento, Ice, Pudding, Noodle, Bun, Shumai, CurryBread, TunaBowl, MisoKatsu, Tenmusu, AnToast, Takoyaki, Kushikatsu, MixJuice,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Onigiri => "おにぎり",
            Tea => "お茶",
            Coffee => "コーヒー",
            Sandwich => "サンドイッチ",
            Chicken => "からあげ",
            Bento => "弁当",
            Ice => "アイス",
            Pudding => "プリン",
            Noodle => "カップ麺",
            Bun => "肉まん",
            Shumai => "シウマイ",
            CurryBread => "カレーパン",
            TunaBowl => "まぐろ丼",
            MisoKatsu => "味噌カツ",
            Tenmusu => "天むす",
            AnToast => "小倉トースト",
            Takoyaki => "たこ焼き",
            Kushikatsu => "串カツ",
            MixJuice => "ミックスジュース",
        }
    }

    pub fn price(self) -> u32 {
        match self {
            Onigiri => 150,
            Tea => 160,
            Coffee => 130,
            Sandwich => 320,
            Chicken => 260,
            Bento => 580,
            Ice => 180,
            Pudding => 220,
            Noodle => 240,
            Bun => 170,
            Shumai => 420,
            CurryBread => 240,
            TunaBowl => 880,
            MisoKatsu => 640,
            Tenmusu => 380,
            AnToast => 300,
            Takoyaki => 480,
            Kushikatsu => 360,
            MixJuice => 280,
        }
    }
}

pub struct City {
    pub name: &'static str,
    /// 経度と緯度。
    pub at: (f32, f32),
    /// 入荷する順の商品と、客がどれだけ欲しがるか。先頭の `FIRST_GOODS` 種は最初から選べる。
    pub goods: &'static [(Good, f32)],
    /// 1回の出店で増える店の数。
    pub unit: u32,
    /// 街へ進む値段と、この街で最初に店を増やす値段。
    pub entry: f64,
    pub cost: f64,
}

pub const FIRST_GOODS: usize = 4;

/// 同じ商品でも、街が替わると売れ方が変わる。前の街の棚をそのまま写しても通じない。
pub const CITIES: [City; 4] = [
    City {
        name: "東京",
        at: (139.75, 35.68),
        goods: &[(Onigiri, 6.0), (Tea, 3.0), (Coffee, 6.0), (Ice, 1.0), (Sandwich, 4.5), (Bun, 1.5), (Bento, 3.0), (Noodle, 1.5), (Pudding, 4.0), (Chicken, 2.0)],
        unit: 1,
        entry: 0.0,
        cost: 1_200.0,
    },
    City {
        name: "神奈川",
        at: (139.62, 35.44),
        goods: &[(Tea, 5.0), (Coffee, 1.5), (Shumai, 4.0), (Onigiri, 2.0), (Ice, 7.0), (Sandwich, 1.2), (CurryBread, 6.0), (Chicken, 5.0), (Bento, 1.0), (TunaBowl, 3.0), (Pudding, 2.0)],
        unit: 5,
        entry: 30_000.0,
        cost: 16_000.0,
    },
    City {
        name: "名古屋",
        at: (136.90, 35.17),
        goods: &[(Coffee, 7.0), (Onigiri, 1.0), (Tenmusu, 5.0), (Tea, 3.0), (AnToast, 7.0), (Bun, 2.5), (Bento, 1.0), (MisoKatsu, 5.0), (Sandwich, 1.0), (Noodle, 5.0), (Ice, 1.5)],
        unit: 30,
        entry: 1_300_000.0,
        cost: 480_000.0,
    },
    City {
        name: "大阪",
        at: (135.50, 34.69),
        goods: &[(Onigiri, 2.0), (Tea, 4.0), (Bun, 8.0), (Takoyaki, 5.0), (Coffee, 1.5), (MixJuice, 6.0), (Noodle, 3.0), (Kushikatsu, 7.0), (Pudding, 1.0), (Chicken, 4.0), (Bento, 1.5)],
        unit: 200,
        entry: 40_000_000.0,
        cost: 15_000_000.0,
    },
];

/// 店を増やしていくと届く物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gift {
    Good,
    Slot,
}

/// 出店の回数がここへ届くと、街に新しい商品か棚が増える。
pub const GIFTS: [(u32, Gift); 10] = [
    (2, Gift::Good),
    (3, Gift::Slot),
    (5, Gift::Good),
    (7, Gift::Good),
    (9, Gift::Slot),
    (11, Gift::Good),
    (13, Gift::Slot),
    (16, Gift::Good),
    (19, Gift::Good),
    (23, Gift::Good),
];

pub const FIRST_SLOTS: usize = 3;
pub const SLOTS: usize = 6;

/// その街で初めて売れるようになる名物。
pub fn specialty(city: usize) -> Good {
    let seen = |g: Good| CITIES[..city].iter().any(|c| c.goods.iter().any(|k| k.0 == g));
    CITIES[city].goods.iter().map(|k| k.0).find(|&g| !seen(g)).unwrap_or(CITIES[city].goods[0].0)
}
