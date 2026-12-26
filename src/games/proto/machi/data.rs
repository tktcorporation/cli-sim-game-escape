//! ひろがる街 — 性質、相性、駒、土地の割り付け。
//!
//! 相性は駒の組ではなく**性質の組**で決まる。初めて見る駒でも、絵から性質が
//! 読めれば当たりを予想できるようにするため。街の6つの性質は、それぞれ3つの
//! 相手と響き合う。半分近くは外れるので、当てた時に「読めた」と感じられる。
//!
//! 海・山・森・星の原へ伸ばすと、それぞれ新しい性質が1つ加わる。どの性質にも、まだ
//! 見ていない相性が残るので、広がった先で同じことの繰り返しにならない。

use crate::dot_field::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trait {
    Light,
    Water,
    Green,
    Wind,
    Sound,
    Fire,
    Wave,
    Snow,
    Weird,
    Star,
}

pub const TRAITS: usize = 10;

impl Trait {
    pub const ALL: [Trait; TRAITS] = [Trait::Light, Trait::Water, Trait::Green, Trait::Wind, Trait::Sound, Trait::Fire, Trait::Wave, Trait::Snow, Trait::Weird, Trait::Star];

    pub fn tone(self) -> Rgb {
        match self {
            Trait::Light => [1.0, 0.88, 0.42],
            Trait::Water => [0.36, 0.76, 1.0],
            Trait::Green => [0.44, 0.88, 0.42],
            Trait::Wind => [0.78, 0.94, 0.94],
            Trait::Sound => [1.0, 0.56, 0.82],
            Trait::Fire => [1.0, 0.48, 0.24],
            Trait::Wave => [0.24, 0.52, 1.0],
            Trait::Snow => [0.86, 0.92, 1.0],
            Trait::Weird => [0.72, 0.48, 1.0],
            Trait::Star => [1.0, 0.66, 0.96],
        }
    }
}

/// 響き合う2つの性質と、その時に起きること。
pub struct Law {
    pub pair: (Trait, Trait),
    pub name: &'static str,
}

const fn law(a: Trait, b: Trait, name: &'static str) -> Law {
    Law { pair: (a, b), name }
}

pub const LAWS: [Law; 27] = {
    use Trait::*;
    [
        law(Light, Water, "きらめき"),
        law(Light, Green, "ほたる"),
        law(Light, Sound, "夜の踊り"),
        law(Water, Green, "花ざかり"),
        law(Water, Fire, "湯けむり"),
        law(Green, Wind, "花吹雪"),
        law(Wind, Sound, "風の調べ"),
        law(Wind, Fire, "気球"),
        law(Sound, Fire, "お祭り"),
        law(Wave, Light, "光る波"),
        law(Wave, Wind, "ヨット"),
        law(Wave, Sound, "くじら"),
        law(Snow, Light, "オーロラ"),
        law(Snow, Water, "氷すべり"),
        law(Snow, Fire, "雪見風呂"),
        law(Weird, Green, "光るきのこ"),
        law(Weird, Sound, "森の楽団"),
        law(Weird, Fire, "魔女の鍋"),
        law(Wave, Snow, "ペンギン"),
        law(Snow, Weird, "歩く雪だるま"),
        law(Weird, Wave, "人魚"),
        law(Star, Water, "天の川"),
        law(Star, Green, "七夕"),
        law(Star, Wind, "流れ星"),
        law(Star, Wave, "星の入り江"),
        law(Star, Snow, "雪の結晶"),
        law(Star, Weird, "宇宙人"),
    ]
};

pub fn law_of(a: Trait, b: Trait) -> Option<usize> {
    LAWS.iter().position(|l| l.pair == (a, b) || l.pair == (b, a))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Lamp,
    Pond,
    Tree,
    Pinwheel,
    Drum,
    Oven,
    Chime,
    Glass,
    Bath,
    Sea,
    Beacon,
    Boat,
    Grill,
    Palm,
    Peak,
    Snowman,
    Bell,
    Spring,
    Elder,
    Shroom,
    Owl,
    Kite,
    Meteor,
    Dome,
    Rocket,
}

pub const KINDS: usize = 25;

impl Kind {
    pub const ALL: [Kind; KINDS] = {
        use Kind::*;
        [Lamp, Pond, Tree, Pinwheel, Drum, Oven, Chime, Glass, Bath, Sea, Beacon, Boat, Grill, Palm, Peak, Snowman, Bell, Spring, Elder, Shroom, Owl, Kite, Meteor, Dome, Rocket]
    };

    pub fn traits(self) -> &'static [Trait] {
        use Trait::*;
        match self {
            Kind::Lamp | Kind::Beacon => &[Light],
            Kind::Pond | Kind::Spring => &[Water],
            Kind::Tree | Kind::Palm => &[Green],
            Kind::Pinwheel | Kind::Kite => &[Wind],
            Kind::Drum | Kind::Bell => &[Sound],
            Kind::Oven => &[Fire],
            Kind::Chime => &[Wind, Sound],
            Kind::Glass => &[Green, Light],
            Kind::Bath => &[Water, Fire],
            Kind::Sea => &[Wave],
            Kind::Boat => &[Wave, Wind],
            Kind::Grill => &[Fire, Sound],
            Kind::Peak | Kind::Snowman => &[Snow],
            Kind::Elder | Kind::Shroom => &[Weird],
            Kind::Owl => &[Weird, Sound],
            Kind::Meteor | Kind::Dome => &[Star],
            Kind::Rocket => &[Star, Fire],
        }
    }

    /// 土地と一体の物。動かせないので、周りに何を置くかだけを選べる。
    pub fn rooted(self) -> bool {
        matches!(self, Kind::Sea | Kind::Peak | Kind::Elder | Kind::Meteor)
    }

    /// 1秒の稼ぎ。広がった先の物ほど桁が大きい。
    pub fn worth(self) -> f64 {
        match self {
            Kind::Lamp | Kind::Pond | Kind::Tree | Kind::Pinwheel | Kind::Drum | Kind::Oven => 1.0,
            Kind::Chime | Kind::Glass | Kind::Bath => 2.0,
            Kind::Sea | Kind::Peak | Kind::Elder | Kind::Meteor => 6.0,
            Kind::Beacon | Kind::Palm | Kind::Snowman | Kind::Bell | Kind::Spring | Kind::Shroom | Kind::Kite | Kind::Dome => 12.0,
            Kind::Boat | Kind::Grill | Kind::Owl | Kind::Rocket => 24.0,
        }
    }

    fn of(c: u8) -> Option<Kind> {
        Some(match c {
            b'L' => Kind::Lamp,
            b'P' => Kind::Pond,
            b'T' => Kind::Tree,
            b'W' => Kind::Pinwheel,
            b'D' => Kind::Drum,
            b'O' => Kind::Oven,
            b'C' => Kind::Chime,
            b'G' => Kind::Glass,
            b'B' => Kind::Bath,
            b'~' => Kind::Sea,
            b'!' => Kind::Beacon,
            b'b' => Kind::Boat,
            b'g' => Kind::Grill,
            b'p' => Kind::Palm,
            b'^' => Kind::Peak,
            b's' => Kind::Snowman,
            b'l' => Kind::Bell,
            b'q' => Kind::Spring,
            b'E' => Kind::Elder,
            b'm' => Kind::Shroom,
            b'o' => Kind::Owl,
            b'k' => Kind::Kite,
            b'x' => Kind::Meteor,
            b'a' => Kind::Dome,
            b'R' => Kind::Rocket,
            _ => return None,
        })
    }
}

/// 世界の一辺 (マス)。
pub const SIDE: usize = 15;
pub const CELLS: usize = SIDE * SIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Town,
    Sea,
    Mountain,
    Forest,
    Stars,
}

impl Biome {
    /// その土地でしか手に入らない性質。
    pub fn gift(self) -> Option<Trait> {
        match self {
            Biome::Town => None,
            Biome::Mountain => Some(Trait::Snow),
            Biome::Sea => Some(Trait::Wave),
            Biome::Forest => Some(Trait::Weird),
            Biome::Stars => Some(Trait::Star),
        }
    }
}

pub fn biome(cell: usize) -> Biome {
    let (x, y) = ((cell % SIDE) as i32 - 7, (cell / SIDE) as i32 - 7);
    if x.abs() <= 2 && y.abs() <= 2 {
        Biome::Town
    } else if y < -2 && -y >= x.abs() {
        Biome::Mountain
    } else if y > 2 && y >= x.abs() {
        Biome::Stars
    } else if x > 2 {
        Biome::Sea
    } else {
        Biome::Forest
    }
}

/// どの土地と一緒に開くか。`0` は初めから、`a`〜`j` は街、`k`〜`p` は山、
/// `q`〜`v` は海、`A`〜`F` は森、`w`〜`z` と `G` `H` は星の原。`.` は、この試作では
/// まだ先の土地。
const PLOTS_MAP: [&str; SIDE] = [
    ".....pppoo.....",
    ".....npppo.....",
    ".....nnnoo.....",
    ".....kllmm.....",
    ".....kkllm.....",
    "FFFDDggghhssttt",
    "FEECDccaddqsstv",
    "EECCAe000iqqrtv",
    "EBBAAefbiiurrvv",
    "BBBBAffjjjuuuuv",
    ".....wwxxx.....",
    ".....wyyxz.....",
    ".....Gyyzz.....",
    ".....GGHzz.....",
    ".....GHHHz.....",
];

/// 土地を開いた時に、そこにある物。
const PIECES_MAP: [&str; SIDE] = [
    ".....^^ql^.....",
    ".....^s^^......",
    ".....l.^O^.....",
    ".....s^.q^.....",
    ".....O^ls......",
    "EoEkmCTLG.p~b~~",
    "Tm.EkO.TWL!g~!~",
    "EDE.mPL.PWp~.~~",
    "m.EoTDTDP.b~k~~",
    "E.mED.OBW.g.~p~",
    ".....a.xT......",
    ".....xq.kx.....",
    "......xR.a.....",
    ".....Txl.x.....",
    ".....a.qxR.....",
];

/// 出だしに売り出す土地の順。
pub const LESSONS: [usize; 4] = [5, 6, 9, 1];

pub const PLOTS: usize = 35;
/// 街の土地の数。ここまで開くと画面が引く。
pub const TOWN_PLOTS: usize = 11;

/// そのマスが属する土地。まだ先の土地は `None`。
pub fn plot(cell: usize) -> Option<usize> {
    match PLOTS_MAP[cell / SIDE].as_bytes()[cell % SIDE] {
        b'0' => Some(0),
        c @ b'a'..=b'z' => Some((c - b'a') as usize + 1),
        c @ b'A'..=b'H' => Some((c - b'A') as usize + 27),
        _ => None,
    }
}

pub fn piece(cell: usize) -> Option<Kind> {
    Kind::of(PIECES_MAP[cell / SIDE].as_bytes()[cell % SIDE])
}

/// 上下左右の隣。
pub fn beside(cell: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((cell % SIDE) as i32, (cell / SIDE) as i32);
    [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().map(move |(dx, dy)| (x + dx, y + dy)).filter(|&(x, y)| x >= 0 && y >= 0 && x < SIDE as i32 && y < SIDE as i32).map(|(x, y)| y as usize * SIDE + x as usize)
}

/// 縦横の歩数。
pub fn steps(a: usize, b: usize) -> usize {
    (a % SIDE).abs_diff(b % SIDE) + (a / SIDE).abs_diff(b / SIDE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trait_has_as_many_partners_as_the_others() {
        let partners = |t: Trait, among: &[Trait]| among.iter().filter(|&&o| law_of(t, o).is_some()).count();
        for t in Trait::ALL {
            assert_eq!(partners(t, &Trait::ALL[..6]), 3, "{t:?}");
            assert_eq!(law_of(t, t), None);
        }
    }

    #[test]
    fn every_plot_is_one_piece_of_land() {
        assert_eq!((0..CELLS).filter_map(plot).max(), Some(PLOTS - 1));
        for p in 0..PLOTS {
            let cells: Vec<usize> = (0..CELLS).filter(|&c| plot(c) == Some(p)).collect();
            let mut seen = vec![cells[0]];
            let mut i = 0;
            while i < seen.len() {
                beside(seen[i]).filter(|n| cells.contains(n)).for_each(|n| if !seen.contains(&n) { seen.push(n) });
                i += 1;
            }
            assert_eq!(seen.len(), cells.len(), "土地{p}が飛び地になっている");
        }
    }

    #[test]
    fn every_kind_appears_somewhere_and_land_never_hides_a_piece() {
        for k in Kind::ALL {
            assert!((0..CELLS).any(|c| piece(c) == Some(k)), "{k:?}");
        }
        assert!((0..CELLS).all(|c| plot(c).is_some() || piece(c).is_none()));
    }

    /// 相性は、広がった先ごとに新しく見つかる物がある。
    #[test]
    fn each_direction_brings_laws_of_its_own() {
        for t in [Trait::Wave, Trait::Snow, Trait::Weird, Trait::Star] {
            assert_eq!(LAWS.iter().filter(|l| l.pair.0 == t || l.pair.1 == t).count(), 6);
        }
    }
}
