//! Local replay of a captured FTG randomGenerator. Never calls or modifies the game.
use crate::format::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Generator {
    pub seed: u32,
    pub index: u32,
    pub cursor: usize,
    pub words: Vec<u32>,
}
impl Generator {
    /// Execution-context GLOBAL MT at context+200. Native randomGenerator
    /// objects have a different leading reference-count word; do not decode
    /// their buffers with this layout.
    pub fn from_execution_context_bytes(bytes:&[u8])->Result<Self> {
        if bytes.len()!=2508 {return Err("Invalid global generator capture size".into());}
        let word=|offset|u32::from_le_bytes(bytes[offset..offset+4].try_into().unwrap());
        let generator=Self{seed:word(0),index:word(4),cursor:word(2504) as usize,
            words:bytes[8..2504].chunks_exact(4).map(|v|u32::from_le_bytes(v.try_into().unwrap())).collect()};
        generator.validate()?;Ok(generator)
    }
    /// Installed old-MT initializer, with zero coerced to one.
    pub fn from_native_seed(seed: u32) -> Self {
        let seed = seed.max(1);
        let mut words = vec![seed; 624];
        for i in 1..624 { words[i] = words[i-1].wrapping_mul(69069); }
        Self { seed, index: 0, cursor: 624, words }
    }
    pub(crate) fn integer(&mut self,count:u32,raw:&mut Vec<u32>)->u32 {
        let r=self.next();raw.push(r);((r as u64 * count as u64)>>32) as u32
    }
    pub(crate) fn float(&mut self, max: f32, raw: &mut Vec<u32>) -> f32 {
        let r = self.next();
        raw.push(r);
        ((r as f64 / 4294967295.0) * max as f64) as f32
    }
    /// Native randomSequence(generator, values): one FloatRnd key per value,
    /// followed by a stable ascending sort. Even a singleton consumes a word.
    /// This does not update the balanced duel-roll history.
    pub fn random_sequence<T: Clone>(&mut self, values: &[T], raw: &mut Vec<u32>) -> Vec<T> {
        let mut keyed: Vec<_> = values.iter().map(|v| (self.float(1., raw), v)).collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
        keyed.into_iter().map(|(_, v)| v.clone()).collect()
    }
    pub fn validate(&self) -> Result<()> {
        if self.words.len() != 624 || self.cursor > 624 {
            return Err("Invalid captured generator state".into());
        }
        Ok(())
    }
    pub(crate) fn next(&mut self) -> u32 {
        if self.cursor == 624 {
            for i in 0..624 {
                let y = (self.words[i] & 0x8000_0000) | (self.words[(i + 1) % 624] & 0x7fff_ffff);
                self.words[i] = self.words[(i + 397) % 624]
                    ^ (y >> 1)
                    ^ if y & 1 != 0 { 0x9908_b0df } else { 0 };
            }
            self.cursor = 0;
        }
        let mut y = self.words[self.cursor];
        self.cursor += 1;
        self.index = self.index.wrapping_add(1);
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub generator: Generator,
    pub history: Vec<i32>,
    pub balanced: bool,
    pub low_random: u8,
    pub human: [bool; 2],
    pub warnings: Vec<String>,
}
#[derive(Deserialize)]
pub struct Duel {
    /// Final displayed potentials: energy, weather and action modifiers already included.
    pub potentials: [u32; 2],
    pub giftedness: [u8; 2],
    pub teams: [u8; 2],
    pub attempts: u8,
}
#[derive(Serialize)]
pub struct Attempt {
    pub rolls: [u32; 2],
    pub won: bool,
}
#[derive(Serialize)]
pub struct Forecast {
    pub attempts: Vec<Attempt>,
    pub won: bool,
    pub raw: Vec<u32>,
    pub next_index: u32,
}
impl Snapshot {
    pub fn validate(&self) -> Result<()> {
        self.generator.validate()?;
        if self.history.len() != 20
            || self.history.iter().any(|&v| !(-1..=100000).contains(&v))
            || self.low_random > 3
            || self.warnings.len() > 64
        {
            return Err("Invalid captured draw settings".into());
        }
        Ok(())
    }
    fn sample(&mut self, min: u32, max: u32, raw: &mut Vec<u32>) -> u32 {
        if min == max {
            return min;
        }
        let all: Vec<u32> = (min..max).collect();
        let mut candidates = all.clone();
        if self.balanced {
            let mut cleared = self.history.clone();
            for past in &mut cleared {
                if let Some(i) = candidates.iter().position(|&v| v as i32 == *past) {
                    candidates.remove(i);
                    *past = -1;
                }
            }
            if candidates.is_empty() {
                self.history = cleared;
                candidates = all;
            }
        }
        let r = self.generator.next();
        raw.push(r);
        candidates[((u64::from(r) * candidates.len() as u64) >> 32) as usize]
    }
    pub(crate) fn roll(&mut self, max: u32, gift: u8, team: u8, raw: &mut Vec<u32>) -> u32 {
        self.roll_for(max, gift, Some(team), raw)
    }
    pub(crate) fn neutral_roll(&mut self, max: u32, raw: &mut Vec<u32>) -> u32 {
        self.roll_for(max, 0, None, raw)
    }
    /// Wall defence deliberately ignores the player's RNG floor/favourable mode.
    /// Native check_wall_skill records the zero-based sample before clamping it.
    pub(crate) fn wall_roll(&mut self, max: u32, raw: &mut Vec<u32>) -> u32 {
        let r = self.sample(0, max.max(1), raw);
        self.history.remove(0);
        self.history.push(r as i32);
        r.max(1)
    }
    pub(crate) fn unit(&mut self, raw: &mut Vec<u32>) -> f64 {
        self.float(1., raw) as f64
    }
    pub(crate) fn float(&mut self, max: f32, raw: &mut Vec<u32>) -> f32 {
        self.generator.float(max, raw)
    }
    pub(crate) fn integer(&mut self, count: u32, raw: &mut Vec<u32>) -> u32 {
        self.generator.integer(count,raw)
    }
    fn roll_for(&mut self, max: u32, gift: u8, team: Option<u8>, raw: &mut Vec<u32>) -> u32 {
        let fraction = match self.low_random {
            1 => 0.3_f32,
            3 => [0., 0.1, 0.2, 0.3, 0.4, 0.6][gift as usize],
            _ => 0.,
        };
        let min = (crate::native_math::round(max as f32 * fraction) as u32).max(1);
        if max <= min {
            return min;
        }
        let mut r = self.sample(min, max, raw);
        if self.low_random == 2 && team.is_some_and(|t| self.human[t as usize]) {
            r = r.max(self.sample(min, max, raw));
        }
        self.history.remove(0);
        self.history.push(r as i32);
        r
    }
}
pub fn forecast(snapshot: &Snapshot, duel: &Duel) -> Result<Forecast> {
    snapshot.validate()?;
    if duel.potentials.iter().any(|&v| !(1..=10000).contains(&v))
        || duel.giftedness.iter().any(|&v| v > 5)
        || duel.teams.iter().any(|&v| v > 1)
        || !(1..=3).contains(&duel.attempts)
    {
        return Err(
            "Invalid duel: potentials 1–10000, giftedness 0–5, and 1–3 attempts required".into(),
        );
    }
    let mut copy = snapshot.clone();
    let mut result = Forecast {
        attempts: vec![],
        won: false,
        raw: vec![],
        next_index: copy.generator.index,
    };
    for _ in 0..duel.attempts {
        let a = copy.roll(
            duel.potentials[0],
            duel.giftedness[0],
            duel.teams[0],
            &mut result.raw,
        );
        let b = copy.roll(
            duel.potentials[1],
            duel.giftedness[1],
            duel.teams[1],
            &mut result.raw,
        );
        let won = a >= b;
        result.attempts.push(Attempt { rolls: [a, b], won });
        if won {
            result.won = true;
            break;
        }
    }
    result.next_index = copy.generator.index;
    Ok(result)
}

#[cfg(test)]
mod tests {
    #[test]
    fn global_execution_layout_preserves_all_words_and_rejects_wrong_buffer_sizes() {
        let mut g=super::Generator::from_native_seed(0x01020304);
        for _ in 0..5 {g.next();}
        let mut bytes=vec![];
        for n in [g.seed,g.index].into_iter().chain(g.words.iter().copied()).chain([g.cursor as u32]) {bytes.extend_from_slice(&n.to_le_bytes());}
        assert_eq!(bytes.len(),2508);assert_eq!(super::Generator::from_execution_context_bytes(&bytes).unwrap(),g);
        assert!(super::Generator::from_execution_context_bytes(&bytes[..2504]).is_err());
        let mut object_layout=vec![0u8;4];object_layout.extend_from_slice(&bytes);assert!(super::Generator::from_execution_context_bytes(&object_layout).is_err());
        bytes[2504..].copy_from_slice(&625u32.to_le_bytes());assert!(super::Generator::from_execution_context_bytes(&bytes).is_err());
    }
    use super::*;
    fn seeded(seed: u32) -> Generator {
        Generator::from_native_seed(seed)
    }
    #[test]
    fn independently_captured_campaign_generator() {
        let native = include_bytes!("../../tests/fixtures/campaign-rng-native-state.bin");
        let word =
            |offset: usize| u32::from_le_bytes(native[offset..offset + 4].try_into().unwrap());
        let mut g = seeded(word(0));
        for _ in 0..word(4) {
            g.next();
        }
        assert_eq!(g.cursor, word(2504) as usize);
        assert_eq!(
            g.words,
            native[8..2504]
                .chunks_exact(4)
                .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
                .collect::<Vec<_>>()
        );
        let mut snapshot: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        let history = snapshot.history.clone();
        let mut raw = vec![];
        snapshot.float(100., &mut raw);
        assert_eq!(
            snapshot.history, history,
            "FloatRnd must not enter balanced dice history"
        );
    }
    #[test]
    fn captured_native_state_and_draws() {
        // Complete 624-word game state independently captured at index 111.
        let native = include_bytes!("../../tests/fixtures/rng-native-state.bin");
        let mut g = seeded(56313);
        for _ in 0..111 {
            g.next();
        }
        assert_eq!(g.cursor, 111);
        assert_eq!(
            g.words,
            native[12..2508]
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (g.next(), g.next(), g.next()),
            (1684270141, 1792753723, 626500752)
        );
    }
    #[test]
    fn balanced_history_and_no_mutation() {
        let mut generator = seeded(15899);
        for _ in 0..5 {
            generator.next();
        }
        let mut history = vec![-1; 16];
        history.extend([16, 3, 4, 1]);
        let s = Snapshot {
            generator,
            history,
            balanced: true,
            low_random: 0,
            human: [false, true],
            warnings: vec![],
        };
        let d = Duel {
            potentials: [6, 9],
            giftedness: [0, 0],
            teams: [1, 0],
            attempts: 1,
        };
        let f = forecast(&s, &d).unwrap();
        assert_eq!(f.attempts[0].rolls, [5, 8]);
        assert!(!f.won);
        assert_eq!(s.generator.index, 5);
        assert_eq!(s.history[19], 1);
        let mut bad = s.clone();
        bad.generator.cursor = 625;
        assert!(forecast(&bad, &d).is_err());
    }
    #[test]
    fn floors_favourable_and_exhausted_pool() {
        let mut s = Snapshot {
            generator: seeded(1),
            history: vec![1; 20],
            balanced: true,
            low_random: 0,
            human: [true, false],
            warnings: vec![],
        };
        let mut raw = vec![];
        assert_eq!(s.sample(1, 3, &mut raw), 2);
        s.history = vec![1; 20];
        s.history[0] = 2;
        let v = s.sample(1, 3, &mut raw);
        assert!((1..=2).contains(&v));
        assert_eq!(&s.history[..2], &[-1, -1]);
        s.low_random = 3;
        assert_eq!(s.roll(1, 5, 0, &mut raw), 1);
        s.low_random = 2;
        let before = raw.len();
        s.roll(10, 0, 0, &mut raw);
        assert_eq!(raw.len() - before, 2);
        s.low_random = 3;
        for _ in 0..30 {
            assert!(s.roll(10, 5, 0, &mut raw) >= 6);
        }
    }
    #[test]
    fn native_random_sequence_consumes_every_key_and_keeps_float_ties_stable() {
        fn untemper(mut y: u32) -> u32 {
            let mut x = y;
            for _ in 0..2 {
                x = y ^ (x >> 18);
            }
            y = x;
            for _ in 0..3 {
                x = y ^ ((x << 15) & 0xefc60000);
            }
            y = x;
            for _ in 0..5 {
                x = y ^ ((x << 7) & 0x9d2c5680);
            }
            y = x;
            for _ in 0..3 {
                x = y ^ (x >> 11);
            }
            x
        }
        let mut g = Generator {
            seed: 1,
            index: 10,
            cursor: 0,
            words: vec![0; 624],
        };
        // These distinct raw values collapse to the same native f32 key.
        g.words[0] = untemper(0x80000000);
        g.words[1] = untemper(0x80000001);
        let mut raw = vec![];
        assert_eq!(g.random_sequence(&[-1, 0, 1], &mut raw), vec![1, -1, 0]);
        assert_eq!(raw, vec![0x80000000, 0x80000001, 0]);
        assert_eq!(g.index, 13);
        assert_eq!(g.cursor, 3);
        assert_eq!(g.random_sequence(&[42], &mut raw), vec![42]);
        assert_eq!(g.index, 14);
        assert!(g.random_sequence::<i32>(&[], &mut raw).is_empty());
        assert_eq!(g.index, 14);
        let before = g.index;
        assert_eq!(g.random_sequence(&[3, 2, 1], &mut raw), vec![3, 2, 1]);
        assert_eq!(g.index, before + 3);
    }
}
