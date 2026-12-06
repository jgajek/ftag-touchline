//! Native mode-two shootout scheduling, separate from regulation statistics.
//! A completed kick is supplied by the penalty resolver. This controller does
//! not award goals, saves, XP, or consume target/accuracy/animation randomness.
use crate::{draw_forecast::Generator, format::Result};
use serde::{Deserialize, Serialize};

const KICKS: u32 = 5;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Participant {
    pub id: u32,
    /// Runtime param.prec; slot zero's native sorting key is forced to zero.
    pub precision: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome { Goal, Save, Miss }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode { Normal, SuddenDeath, Finished }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kick {
    pub team: u8,
    pub taker: u32,
    pub keeper: u32,
    pub round: u32,
    pub sudden_death: bool,
}

/// Construct through start: deserializing an arbitrary intermediate controller
/// could bypass its ordering, attempt counts and termination invariants.
#[derive(Clone, Debug, Serialize)]
pub struct Series {
    regular_score: [u32; 2],
    score: [u32; 2],
    attempts: [u32; 2],
    teams_sorted: [Vec<u32>; 2],
    keepers: [u32; 2],
    next_team: u8,
    round: u32,
    current_kicker: usize,
    queue: u8,
    mode: Mode,
}

impl Series {
    /// Team order is setup-team order, retained independently of pitch swaps.
    /// Exactly one primary-generator IntRnd(2) is consumed after validation.
    pub fn start(teams: &[Vec<Participant>; 2], regular_score: [u32; 2],
                 generator: &mut Generator, raw: &mut Vec<u32>) -> Result<Self> {
        generator.validate()?;
        if teams.iter().any(|t| t.is_empty() || t.len() > 11)
            || teams.iter().flatten().any(|p| p.id == 0 || !p.precision.is_finite()
                || !(0. ..=1_000_000.).contains(&p.precision))
            || regular_score.iter().any(|s| *s > 1_000_000) {
            return Err("Invalid shootout participants or regulation score".into());
        }
        let mut ids = std::collections::HashSet::new();
        if teams.iter().flatten().any(|p| !ids.insert(p.id)) {
            return Err("Duplicate shootout participant".into());
        }
        let count = teams[0].len().min(teams[1].len());
        let teams_sorted = std::array::from_fn(|side| {
            let mut ordered: Vec<_> = teams[side].iter().enumerate().collect();
            // Stable native sorting, including equal zero keys. Numeric
            // comparison keeps +0 and -0 equal rather than ordering their bits.
            ordered.sort_by(|(a, p), (b, q)| {
                let a = if *a == 0 { 0. } else { p.precision };
                let b = if *b == 0 { 0. } else { q.precision };
                b.partial_cmp(&a).unwrap()
            });
            ordered.truncate(count);
            ordered.into_iter().map(|(_, p)| p.id).collect()
        });
        Ok(Self {
            regular_score, score: [0; 2], attempts: [0; 2], teams_sorted,
            keepers: [teams[0][0].id, teams[1][0].id],
            next_team: generator.integer(2, raw) as u8,
            round: 1, current_kicker: 0, queue: 0, mode: Mode::Normal,
        })
    }

    pub fn next(&self) -> Option<Kick> {
        (self.mode != Mode::Finished).then(|| Kick {
            team: self.next_team,
            taker: self.teams_sorted[self.next_team as usize][self.current_kicker],
            keeper: self.keepers[1 - self.next_team as usize],
            round: self.round,
            sudden_death: self.mode == Mode::SuddenDeath,
        })
    }
    pub fn score(&self) -> [u32; 2] { self.score }
    pub fn regular_score(&self) -> [u32; 2] { self.regular_score }
    pub fn winner(&self) -> Option<u8> {
        (self.mode == Mode::Finished).then(|| u8::from(self.score[1] > self.score[0]))
    }

    /// Called once after resolution/animation has supplied the kick outcome.
    /// Normal rounds can finish after either kick; sudden death finishes only
    /// after a complete pair. Invalid calls leave this controller unchanged.
    pub fn record(&mut self, outcome: Outcome) -> Result<Kick> {
        let kick = self.next().ok_or("Shootout is already complete")?;
        if self.round == u32::MAX {
            return Err("Shootout round counter exhausted".into());
        }
        let side = self.next_team as usize;
        self.attempts[side] += 1;
        if outcome == Outcome::Goal { self.score[side] += 1; }
        self.next_team = 1 - self.next_team;
        self.queue += 1;
        if self.queue == 2 {
            self.round += 1;
            self.current_kicker = (self.current_kicker + 1) % self.teams_sorted[0].len();
            if self.round > KICKS {
                self.mode = if self.score[0] == self.score[1] {
                    Mode::SuddenDeath
                } else { Mode::Finished };
            }
            self.queue = 0;
        }
        if self.mode == Mode::Normal {
            let left = self.attempts.map(|n| KICKS - n);
            if self.score[0] > self.score[1] + left[1]
                || self.score[1] > self.score[0] + left[0] {
                self.mode = Mode::Finished;
            }
        }
        Ok(kick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn teams() -> [Vec<Participant>; 2] {
        [vec![(1, 99.), (2, 10.), (3, 20.)], vec![(4, 99.), (5, 15.)]]
            .map(|t| t.into_iter().map(|(id, precision)| Participant {id, precision}).collect())
    }
    fn start() -> Series {
        Series::start(&teams(), [2, 2], &mut Generator::from_native_seed(7), &mut vec![]).unwrap()
    }
    #[test]
    fn equal_roster_rotation_and_original_keeper() {
        let mut s = start();
        assert_eq!(s.teams_sorted, [vec![3, 2], vec![5, 4]]);
        for i in 0..16 {
            let k = s.next().unwrap();
            assert_eq!(k.taker, s.teams_sorted[k.team as usize][(i / 2) % 2]);
            assert_eq!(k.keeper, [4, 1][k.team as usize]);
            s.record(Outcome::Goal).unwrap();
            assert_eq!(s.winner(), None);
        }
        assert_eq!(s.score(), [8, 8]);
        assert_eq!(s.regular_score(), [2, 2]);
    }
    #[test]
    fn sudden_death_waits_for_reply_and_finished_is_immutable() {
        let mut s = start();
        for _ in 0..10 { s.record(Outcome::Miss).unwrap(); }
        assert_eq!(s.mode, Mode::SuddenDeath);
        let leader = s.next().unwrap().team;
        s.record(Outcome::Goal).unwrap();
        assert_eq!(s.winner(), None);
        s.record(Outcome::Save).unwrap();
        assert_eq!(s.winner(), Some(leader));
        let before = serde_json::to_value(&s).unwrap();
        assert!(s.record(Outcome::Goal).is_err());
        assert_eq!(serde_json::to_value(&s).unwrap(), before);
    }
    #[test]
    fn early_finish_and_invalid_start_do_not_spend_randomness() {
        let mut s = start();
        for _ in 0..3 {
            s.record(Outcome::Goal).unwrap();
            s.record(Outcome::Miss).unwrap();
        }
        assert!(s.winner().is_some());
        assert_eq!(s.attempts, [3, 3]);
        let mut g = Generator::from_native_seed(1);
        let before = serde_json::to_value(&g).unwrap();
        let mut t = teams(); t[1][0].id = 1;
        let mut raw = vec![];
        assert!(Series::start(&t, [0, 0], &mut g, &mut raw).is_err());
        assert_eq!(serde_json::to_value(&g).unwrap(), before);
        assert!(raw.is_empty());
    }
}
