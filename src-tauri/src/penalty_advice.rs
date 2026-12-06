//! Penalty/shootout advice from independent captured AI and accuracy MT states.
use crate::{
    draw_forecast::{Generator, Snapshot},
    format::Result,
    play_calculator::Scene,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub shootout: bool,
    pub stage: u8,
    pub kick_team: u8,
    pub active_team: u8,
    pub taker: u32,
    pub keeper: u32,
    pub shooter_cell: Option<u8>,
    pub keeper_cell: Option<u8>,
    pub blocked: bool,
    pub ai_teams: [bool; 2],
    pub ai_generator: Option<Generator>,
    pub select_weights: Option<Vec<f32>>,
    pub home_team: u8,
    pub scores: Option<[u32; 2]>,
    pub markers: Option<[Vec<u8>; 2]>,
    pub round: u32,
    pub sudden_death: bool,
}
#[derive(Serialize)]
pub struct Candidate {
    pub cell: u8,
    pub label: String,
    pub accuracy_threshold: f32,
    pub on_target: bool,
    pub outcome: String,
    pub favourable: bool,
    pub recommended: bool,
}
#[derive(Serialize)]
pub struct Advice {
    pub shooting: bool,
    pub shootout: bool,
    pub ai_cell: Option<u8>,
    pub ai_source: String,
    pub accuracy_roll: u32,
    pub recommended_cell: u8,
    pub guaranteed_success: bool,
    pub candidates: Vec<Candidate>,
    pub summary: String,
    pub ai_raw: Vec<u32>,
    pub accuracy_raw: Vec<u32>,
    pub next_ai_generator: Option<Generator>,
    pub next_match_generator: Generator,
}
impl State {
    pub fn validate(&self) -> Result<()> {
        if self.stage > 5
            || self.kick_team > 1
            || self.active_team > 1
            || self.home_team > 1
            || self.taker == self.keeper
            || self.taker == 0
            || self.keeper == 0
            || self.shooter_cell.is_some_and(|c| c >= 6)
            || self.keeper_cell.is_some_and(|c| c >= 6)
        {
            return Err("Invalid captured penalty state".into());
        }
        if let Some(m) = &self.markers {
            if m.iter().any(|s| s.len() > 100 || s.iter().any(|v| *v > 2)) {
                return Err("Invalid shootout markers".into());
            }
        }
        Ok(())
    }
}
pub(crate) fn native_weights() -> Vec<f32> {
    serde_json::from_str::<serde_json::Value>(include_str!("../data/penalty.json")).unwrap()
        ["select"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect()
}
/// select_random uses >= on a zero-based IntRnd, including boundary values.
pub(crate) fn ai_select(g: &mut Generator, weights: &[f32], raw: &mut Vec<u32>) -> Result<u8> {
    g.validate()?;
    if weights.len() != 6 || weights.iter().any(|v| !v.is_finite() || *v < 0.) {
        return Err("Invalid AI penalty target weights".into());
    }
    let total = weights.iter().fold(0_f32, |s, v| s + v);
    if total < 1. || total.fract() != 0. || total > 1_000_000. {
        return Err("Unsupported AI penalty target weight total".into());
    }
    let roll = g.integer(total as u32, raw) as f32;
    let mut sum = 0_f32;
    for (i, w) in weights.iter().enumerate() {
        sum += w;
        if sum >= roll {
            return Ok(i as u8);
        }
    }
    Err("AI penalty selection exceeded its weights".into())
}
pub fn recommend(scene: &Scene, snapshot: &Snapshot, state: &State) -> Result<Advice> {
    state.validate()?;
    snapshot.validate()?;
    if state.stage == 0 {
        return Err(
            "The penalty choice is not ready. Refresh when the goal targets appear in the game."
                .into(),
        );
    }
    if state.stage > 2 {
        return Err("This kick is resolving; refresh at the next selection".into());
    }
    if state.blocked {
        return Err("An injured penalty participant blocks this kick".into());
    }
    let attack = state.kick_team as usize;
    let defend = 1 - attack;
    if !scene
        .players
        .iter()
        .any(|p| p.id == state.taker && p.team as usize == attack)
        || !scene
            .players
            .iter()
            .any(|p| p.id == state.keeper && p.team as usize == defend)
    {
        return Err("Penalty participants do not match the captured teams".into());
    }
    let shooting = if snapshot.human[attack] && snapshot.human[defend] {
        state.active_team as usize == attack
    } else {
        snapshot.human[attack]
    };
    if shooting && state.stage == 2 {
        return Err("The aim is already selected; waiting for the goalkeeper".into());
    }
    if !shooting && !snapshot.human[defend] {
        return Err("No human side controls this penalty".into());
    }
    let side = if shooting { defend } else { attack };
    let mut ai = state.ai_generator.clone();
    let mut ai_raw = vec![];
    let (ai_cell, ai_source) = if !shooting && state.stage == 2 {
        (
            Some(
                state
                    .shooter_cell
                    .ok_or("The AI shooting target was not captured")?,
            ),
            "Captured shooting target".into(),
        )
    } else if state.ai_teams[side] {
        let g = ai
            .as_mut()
            .ok_or("AI random state was not captured; read the running game again")?;
        let weights = state
            .select_weights
            .as_deref()
            .ok_or("AI penalty rules were not verified for this game installation")?;
        (
            Some(ai_select(g, weights, &mut ai_raw)?),
            "AI random state".into(),
        )
    } else {
        (None, "Opponent chooses manually".into())
    };
    let mut match_rng = snapshot.generator.clone();
    let mut accuracy_raw = vec![];
    let roll = match_rng.integer(100, &mut accuracy_raw);
    let mut candidates = vec![];
    for cell in 0..6u8 {
        let shot = if shooting {
            cell
        } else {
            ai_cell.ok_or("The opposing shooting target is not known")?
        };
        let keeper = if shooting { ai_cell } else { Some(cell) };
        let threshold = crate::penalties::kick_chance(scene, state.taker, shot)?;
        let on_target = roll as f32 <= threshold;
        let outcome = if !on_target {
            "miss"
        } else if keeper == Some(shot) {
            "save"
        } else if keeper.is_some() {
            "goal"
        } else {
            "on_target"
        };
        candidates.push(Candidate {
            cell,
            label: crate::penalties::cell_label(cell).into(),
            accuracy_threshold: threshold,
            on_target,
            outcome: outcome.into(),
            favourable: if shooting {
                outcome == "goal"
            } else {
                outcome != "goal"
            },
            recommended: false,
        });
    }
    let recommended = if !shooting {
        ai_cell.unwrap() as usize
    } else {
        (0..6)
            .max_by(|a, b| {
                let rank = |c: &Candidate| match c.outcome.as_str() {
                    "goal" => 3,
                    "on_target" => 2,
                    "save" => 1,
                    _ => 0,
                };
                rank(&candidates[*a])
                    .cmp(&rank(&candidates[*b]))
                    .then_with(|| {
                        candidates[*a]
                            .accuracy_threshold
                            .total_cmp(&candidates[*b].accuracy_threshold)
                    })
                    .then_with(|| b.cmp(a))
            })
            .unwrap()
    };
    candidates[recommended].recommended = true;
    let chosen = &candidates[recommended];
    let guaranteed = ai_cell.is_some() && chosen.favourable;
    let summary = if shooting {
        match chosen.outcome.as_str(){
  "goal"=>format!("Aim {}: on target and clear of the predicted goalkeeper dive.",chosen.label),
  "save"=>"No scoring target for this captured state. The recommended aim stays on target but is saved.".into(),
  "miss"=>"Every target misses for this captured state.".into(),
  _=>format!("Aim {} to stay on target. The opposing goalkeeper choice is not known.",chosen.label)
 }
    } else if chosen.outcome == "miss" {
        format!("The AI kick misses. Its target is {}.", chosen.label)
    } else {
        format!("Dive {} to save the AI kick.", chosen.label)
    };
    Ok(Advice {
        shooting,
        shootout: state.shootout,
        ai_cell,
        ai_source,
        accuracy_roll: roll,
        recommended_cell: recommended as u8,
        guaranteed_success: guaranteed,
        candidates,
        summary,
        ai_raw,
        accuracy_raw,
        next_ai_generator: ai,
        next_match_generator: match_rng,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn untemper(y: u32) -> u32 {
        let mut x = y;
        for _ in 0..2 {
            x = y ^ (x >> 18);
        }
        let y = x;
        for _ in 0..3 {
            x = y ^ ((x << 15) & 0xefc60000);
        }
        let y = x;
        for _ in 0..5 {
            x = y ^ ((x << 7) & 0x9d2c5680);
        }
        let y = x;
        for _ in 0..3 {
            x = y ^ (x >> 11);
        }
        x
    }
    fn generator(roll: u32) -> Generator {
        let raw = ((roll as u64 * 4294967296 + 99) / 100) as u32;
        let mut words = vec![0; 624];
        words[0] = untemper(raw);
        Generator {
            seed: 0,
            index: 9,
            cursor: 0,
            words,
        }
    }
    fn fixture(ai_roll: u32, accuracy: u32) -> (Scene, Snapshot, State) {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        let p = s.players.iter_mut().find(|p| p.id == 2).unwrap();
        p.attributes[0] = 1.;
        p.energy = 100.;
        p.post_condition_attributes = [0.; 4];
        c.players
            .get_mut(&2)
            .unwrap()
            .attribute_model
            .as_mut()
            .unwrap()
            .base[0] = 1.;
        let mut snap: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snap.generator = generator(accuracy);
        snap.human = [true, false];
        let state = State {
            shootout: false,
            stage: 1,
            kick_team: 0,
            active_team: 0,
            taker: 2,
            keeper: 101,
            shooter_cell: None,
            keeper_cell: None,
            blocked: false,
            ai_teams: [false, true],
            ai_generator: Some(generator(ai_roll)),
            select_weights: Some(native_weights()),
            home_team: 0,
            scores: None,
            markers: None,
            round: 1,
            sudden_death: false,
        };
        (s, snap, state)
    }
    #[test]
    fn native_inclusive_weighted_selection_uses_one_ai_word_and_accepts_a_zero_seed() {
        let mut counts = [0; 6];
        for roll in 0..100 {
            let mut g = generator(roll);
            let mut raw = vec![];
            let cell = ai_select(&mut g, &native_weights(), &mut raw).unwrap();
            counts[cell as usize] += 1;
            assert_eq!(raw.len(), 1);
            assert_eq!(g.index, 10);
            assert_eq!(g.cursor, 1);
        }
        assert_eq!(counts, [16, 21, 18, 13, 18, 14]);
    }
    #[test]
    fn shooting_advice_avoids_the_predicted_keeper_and_does_not_mutate_either_generator() {
        let (s, r, state) = fixture(0, 0);
        let before = serde_json::to_value((&s, &r, &state)).unwrap();
        let a = recommend(&s, &r, &state).unwrap();
        assert_eq!(a.ai_cell, Some(0));
        assert_eq!(a.recommended_cell, 1);
        assert!(a.guaranteed_success);
        assert_eq!(a.candidates[0].outcome, "save");
        assert_eq!(a.candidates[1].outcome, "goal");
        assert_eq!(a.accuracy_roll, 0);
        assert_eq!(a.ai_raw.len(), 1);
        assert_eq!(a.accuracy_raw.len(), 1);
        assert_eq!(a.next_ai_generator.as_ref().unwrap().index, 10);
        assert_eq!(a.next_match_generator.index, 10);
        assert_eq!(serde_json::to_value((&s, &r, &state)).unwrap(), before);
    }
    #[test]
    fn no_guaranteed_goal_is_reported_when_every_other_aim_misses() {
        let (s, r, state) = fixture(16, 99);
        let a = recommend(&s, &r, &state).unwrap();
        assert_eq!(a.ai_cell, Some(1));
        assert_eq!(a.recommended_cell, 1);
        assert!(!a.guaranteed_success);
        assert!(a.summary.contains("No scoring target"));
        assert_eq!(a.candidates[1].outcome, "save");
        assert!(a
            .candidates
            .iter()
            .filter(|c| c.cell != 1)
            .all(|c| c.outcome == "miss"));
    }
    #[test]
    fn target_accuracy_uses_the_native_inclusive_threshold() {
        for (roll, on) in [(70, true), (71, false)] {
            let (s, r, state) = fixture(0, roll);
            let a = recommend(&s, &r, &state).unwrap();
            assert_eq!(a.candidates[3].accuracy_threshold, 70.);
            assert_eq!(a.candidates[3].on_target, on);
        }
    }
    #[test]
    fn defending_uses_the_captured_ai_target_without_drawing_it_again() {
        let (s, mut r, mut state) = fixture(99, 0);
        r.human = [false, true];
        state.ai_teams = [true, false];
        state.stage = 2;
        state.active_team = 1;
        state.shooter_cell = Some(4);
        state.ai_generator = None;
        let a = recommend(&s, &r, &state).unwrap();
        assert!(!a.shooting);
        assert_eq!(a.ai_cell, Some(4));
        assert_eq!(a.recommended_cell, 4);
        assert!(a.ai_raw.is_empty());
        assert_eq!(a.candidates[4].outcome, "save");
        assert!(a.guaranteed_success);
        r.generator = generator(99);
        let a = recommend(&s, &r, &state).unwrap();
        assert!(a.candidates.iter().all(|c| c.outcome == "miss"));
        assert!(a.summary.contains("AI kick misses"));
    }
    #[test]
    fn defending_before_the_ai_aim_uses_its_generator_and_shootouts_share_the_kick_rules() {
        let (s, mut r, mut state) = fixture(68, 0);
        r.human = [false, true];
        state.ai_teams = [true, false];
        let a = recommend(&s, &r, &state).unwrap();
        assert_eq!(a.ai_cell, Some(4));
        assert_eq!(a.recommended_cell, 4);
        assert_eq!(a.ai_raw.len(), 1);
        state.shootout = true;
        let b = recommend(&s, &r, &state).unwrap();
        assert_eq!(a.accuracy_roll, b.accuracy_roll);
        assert_eq!(a.ai_cell, b.ai_cell);
        assert_eq!(a.recommended_cell, b.recommended_cell);
        assert!(b.shootout);
    }
    #[test]
    fn unknown_ai_state_and_locked_or_injured_selections_are_not_guessed() {
        let (s, r, state) = fixture(0, 0);
        let mut x = state.clone();
        x.ai_generator = None;
        assert!(recommend(&s, &r, &x).is_err());
        let mut x = state.clone();
        x.select_weights = None;
        assert!(recommend(&s, &r, &x).is_err());
        let mut x = state.clone();
        x.stage = 2;
        assert!(recommend(&s, &r, &x).is_err());
        let mut x = state.clone();
        x.blocked = true;
        assert!(recommend(&s, &r, &x).is_err());
        let mut x = state;
        x.ai_teams = [false, false];
        let a = recommend(&s, &r, &x).unwrap();
        assert_eq!(a.ai_cell, None);
        assert!(!a.guaranteed_success);
        assert_eq!(a.candidates[1].outcome, "on_target");
    }
}
