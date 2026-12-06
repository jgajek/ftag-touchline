//! Native action.count_luck/count_luck_weak and field_team's post-aging grant.
use crate::{discipline::Captured, format::Result};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

fn data() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/sporting-anger.json")).unwrap())
}
fn value(key: &str) -> f32 {
    data()["luck"][key].as_f64().unwrap() as f32
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub progress: f32,
    pub factor: f32,
    pub rate: f32,
    pub duration_bonus: i32,
    pub energy_loss: f32,
}
impl State {
    pub fn validate(&self) -> Result<()> {
        if !self.progress.is_finite()
            || self.progress.abs() > 1_000_000.
            || !self.factor.is_finite()
            || !(0. ..=1000.).contains(&self.factor)
            || !self.rate.is_finite()
            || !(0. ..=1000.).contains(&self.rate)
            || !(-1000..=1000).contains(&self.duration_bonus)
            || !self.energy_loss.is_finite()
            || self.energy_loss.abs() > 1000.
        {
            return Err("Invalid captured Motivation state".into());
        }
        Ok(())
    }
}
pub fn rate(campaign: bool, match_id: &str, original_home: bool) -> Result<f32> {
    if !campaign {
        return Ok(value("rate"));
    }
    let final_stage = data()["final_stages"]
        .get(match_id)
        .and_then(|v| v.as_bool())
        .ok_or("Unsupported native competition for Motivation")?;
    Ok(value(if original_home && !final_stage {
        "rate_home"
    } else {
        "rate_away"
    }))
}
pub(crate) fn validate(c: &Captured) -> Result<()> {
    for n in c.players.values() {
        if let Some(s) = &n.sporting_anger {
            s.validate()?;
        }
    }
    Ok(())
}
pub(crate) fn loss(c: &mut Captured, id: u32, potential: u32, roll: u32) {
    if let Some(s) = c
        .players
        .get_mut(&id)
        .and_then(|n| n.sporting_anger.as_mut())
    {
        // Script arithmetic is single precision. Ceil precedes luck_factor;
        // the native routine does not clamp debug rolls above their potential.
        let gain = ((1. - roll as f32 / potential as f32) * s.rate).ceil() * s.factor;
        s.progress += gain;
    }
}
pub(crate) fn duel(c: &mut Captured, ids: [u32; 2], v: [u32; 2], r: [u32; 2]) {
    let loser = usize::from(r[0] >= r[1]);
    loss(c, ids[loser], v[loser], r[loser]);
}
pub(crate) fn weak(c: &mut Captured, id: u32, energy: f64) {
    if energy <= data()["weak_energy"].as_f64().unwrap() {
        if let Some(s) = c
            .players
            .get_mut(&id)
            .and_then(|n| n.sporting_anger.as_mut())
        {
            s.progress += value("weak_bonus");
        }
    }
}
pub(crate) fn duration(class: &str, bonus: i32) -> i32 {
    let base = match class {
        "F" => data()["basic_forward_duration"].as_f64().unwrap() as i32,
        "FW" => data()["forward_duration"].as_f64().unwrap() as i32,
        _ => 6,
    };
    base + bonus
}
pub(crate) fn attribute_bonus() -> f64 {
    value("param_bonus") as f64
}
pub(crate) fn skill_bonus() -> f64 {
    value("skill") as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    fn capture() -> Captured {
        Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            campaign_generator: serde_json::from_str::<crate::draw_forecast::Snapshot>(
                include_str!("../../tests/fixtures/draw-snapshot.json"),
            )
            .unwrap()
            .generator,
            game: Default::default(),
            players: [(
                1,
                crate::discipline::Player {
                    id: 1,
                    sporting_anger: Some(State {
                        progress: 0.,
                        factor: 0.5,
                        rate: 70.,
                        duration_bonus: 0,
                        energy_loss: 0.,
                    }),
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
            restarts: Default::default(),
            turn_state: None,
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [4, 3],
            walls: Default::default(),
            wall_members: Default::default(),
        }
    }
    #[test]
    fn native_rates_use_original_home_competition_presence_and_noncampaign_default() {
        assert_eq!(rate(true, "amateur", true).unwrap(), 100.);
        assert_eq!(rate(true, "amateur", false).unwrap(), 50.);
        for stage in ["world_final", "cont_final"] {
            for home in [false, true] {
                assert_eq!(rate(true, stage, home).unwrap(), 50.);
            }
        }
        assert_eq!(rate(false, "unknown", true).unwrap(), 70.);
        assert!(rate(true, "unknown", true).is_err());
        assert_eq!(duration("F", 2), 9);
        assert_eq!(duration("FW", 0), 7);
        assert_eq!(duration("CF", 2), 8);
    }
    #[test]
    fn count_luck_rounds_before_factor_and_weak_bonus_ignores_factor() {
        let mut c = capture();
        loss(&mut c, 1, 3, 1);
        assert_eq!(
            c.players[&1].sporting_anger.as_ref().unwrap().progress,
            23.5
        );
        weak(&mut c, 1, 50.001);
        assert_eq!(
            c.players[&1].sporting_anger.as_ref().unwrap().progress,
            23.5
        );
        weak(&mut c, 1, 50.);
        assert_eq!(
            c.players[&1].sporting_anger.as_ref().unwrap().progress,
            58.5
        );
        c.players
            .get_mut(&1)
            .unwrap()
            .sporting_anger
            .as_mut()
            .unwrap()
            .duration_bonus = i32::MIN;
        assert!(validate(&c).is_err());
    }
}
