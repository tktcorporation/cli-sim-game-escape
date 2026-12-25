//! 割った星が残る夜空。

use super::planet::{Kind, RADII};

/// 夜空に1つずつ描く星の数。
pub const SHOWN: usize = 160;

/// 割った星。夜空に残って、稼ぎを少しずつ増やす。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    pub kind: Kind,
    pub size: usize,
}

/// 何か月も遊ぶと星は数万に届く。1つずつ覚えると、稼ぎの計算もセーブも重くなる
/// ので、種類と大きさごとの数と、描くぶんの新しい星だけを持つ。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sky {
    tally: [[u64; RADII.len()]; Kind::ALL.len()],
    count: u64,
    glory: u64,
    recent: Vec<Star>,
}

impl Sky {
    /// セーブから組み立てる。`recent` は古い順。
    pub fn restore(tally: [[u64; RADII.len()]; Kind::ALL.len()], recent: Vec<Star>) -> Self {
        let mut sky = Self { tally, ..Self::default() };
        for sizes in tally {
            for (size, n) in sizes.into_iter().enumerate() {
                sky.count = sky.count.saturating_add(n);
                sky.glory = sky.glory.saturating_add(n.saturating_mul(weight(size)));
            }
        }
        let keep = recent.len().min(SHOWN).min(sky.count as usize);
        sky.recent = recent[recent.len() - keep..].to_vec();
        sky
    }

    pub fn add(&mut self, star: Star) {
        self.tally[star.kind as usize][star.size] += 1;
        self.count += 1;
        self.glory += weight(star.size);
        if self.recent.len() == SHOWN {
            self.recent.remove(0);
        }
        self.recent.push(star);
    }

    pub fn len(&self) -> u64 {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// 星の重みの合計。
    pub fn glory(&self) -> u64 {
        self.glory
    }

    pub fn has(&self, kind: Kind) -> bool {
        self.tally[kind as usize].iter().any(|&n| n > 0)
    }

    pub fn tally(&self) -> [[u64; RADII.len()]; Kind::ALL.len()] {
        self.tally
    }

    /// 描くぶんの星 (古い順)。番号は割った順で、夜空での場所が後から動かない。
    pub fn recent(&self) -> impl Iterator<Item = (u64, Star)> + '_ {
        let first = self.count - self.recent.len() as u64;
        self.recent.iter().enumerate().map(move |(i, &s)| (first + i as u64, s))
    }

    pub fn last(&self) -> Option<Star> {
        self.recent.last().copied()
    }
}

/// 大きい星ほど重い。
fn weight(size: usize) -> u64 {
    [1, 3, 8][size]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting_goes_on_after_the_sky_is_full() {
        let mut sky = Sky::default();
        for k in 0..500 {
            sky.add(Star { kind: if k == 0 { Kind::Ice } else { Kind::Rock }, size: k % 3 });
        }
        assert_eq!((sky.len(), sky.recent().count()), (500, SHOWN));
        assert_eq!(sky.glory(), 167 + 167 * 3 + 166 * 8);
        assert!(sky.has(Kind::Ice) && !sky.has(Kind::Iron));
        assert_eq!(sky.recent().last().unwrap().0, 499);
        assert_eq!(Sky::restore(sky.tally(), sky.recent().map(|(_, s)| s).collect()), sky);
    }
}
