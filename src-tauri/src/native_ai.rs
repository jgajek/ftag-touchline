//! Installed AI policy primitives. Native candidate generators and the simulation
//! adapter are still being ported; see native_ai_dispatch and native_ai_trace.
//! Do not substitute seeded human planning for native AI decisions.
use crate::{draw_forecast::Generator, format::Result};
use serde::{Deserialize, Serialize};
/// Private AI RNG and executable continuation capture. A complete continuation
/// does not imply complete candidate generation or an executable whole policy.
#[derive(Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub generator: Generator,
    pub teams: [TeamSnapshot; 2],
    pub continuation_complete: bool,
    #[serde(default)]
    pub warnings: Vec<String>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct TeamSnapshot {
    pub automatic: bool,
    pub armed: bool,
    pub selected_value: Option<f32>,
    pub sequence_length: Option<usize>,
    #[serde(default)]
    pub idea: Option<String>,
    #[serde(default)]
    pub action: Option<crate::native_ai_runtime::Action>,
}
impl Snapshot {
    pub fn validate(&self) -> Result<()> {
        self.generator.validate()?;
        if self.warnings.len() > 64 {
            return Err("Too many native AI capture warnings".into());
        }
        for team in &self.teams {
            team.validate()?;
        }
        Ok(())
    }
}
impl TeamSnapshot {
    pub fn validate(&self) -> Result<()> {
        use crate::native_ai_runtime::Command;
        if self.selected_value.is_some_and(|v| !v.is_finite())
            || self.sequence_length.is_some_and(|n| n > 256)
            || self.idea.as_ref().is_some_and(|s| s.len() > 80)
        {
            return Err("Invalid native AI decision metadata".into());
        }
        if let Some(action) = &self.action {
            if !action.value.is_finite()
                || action.commands.len() > 256
                || self
                    .sequence_length
                    .is_some_and(|n| n != action.commands.len())
            {
                return Err("Invalid native AI continuation length or value".into());
            }
            let position = |p: [i32; 2]| (0..12).contains(&p[0]) && (-1..=7).contains(&p[1]);
            for command in &action.commands {
                let valid = match command {
                    Command::Play {
                        native_id,
                        origin,
                        target,
                        via,
                    } => {
                        !native_id.is_empty()
                            && native_id.len() <= 80
                            && position(*origin)
                            && position(*target)
                            && via.is_none_or(position)
                    }
                    Command::Place { player, target } => {
                        player / 100 <= 1 && (1..=11).contains(&(player % 100)) && position(*target)
                    }
                    Command::Mark { origin, target } => position(*origin) && position(*target),
                };
                if !valid {
                    return Err("Invalid portable native AI command".into());
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct RatedAction {
    pub value: f32,
    pub has_sequence: bool,
}
#[derive(Serialize)]
pub struct Selection {
    pub index: Option<usize>,
    /// Native set_action.r: 0 rejected, 1 accepted, 2 accepted and armed.
    pub result: u8,
    pub ranked: Vec<usize>,
    pub raw: Vec<u32>,
}
#[derive(Clone, Copy, Serialize)]
pub struct TimeInfo {
    pub enable_skill: bool,
    pub point_left: f32,
    pub time_left: f32,
    pub turn_left: f32,
}
/// field_action.time_info, used by trace.init. This counts full remaining
/// turns in the half AFTER the current team's points, not action points.
pub fn time_info(context: &crate::discipline::Captured, team: u8) -> Result<TimeInfo> {
    if team > 1 {
        return Err("Invalid native AI time-info team".into());
    }
    let clock = context
        .turn_state
        .as_ref()
        .ok_or("Missing native AI clock")?;
    clock.validate()?;
    let duration = context.game.duration;
    let action_duration = context.game.action_duration;
    let point_left = context.restarts[team as usize].turns_remaining;
    if !duration.is_finite()
        || !action_duration.is_finite()
        || action_duration <= 0.
        || !point_left.is_finite()
        || point_left < 0.
    {
        return Err("Invalid native AI time-info state".into());
    }
    let time_left = ((clock.max_duration - duration) - (point_left * action_duration))
        .trunc()
        .max(0.);
    let turn_left = (time_left / (clock.actions_per_turn as f32 * action_duration)).ceil();
    Ok(TimeInfo {
        enable_skill: clock.ball_age >= 1,
        point_left,
        time_left,
        turn_left,
    })
}
/// setup_rgen consumes one primary-game word before resetting private AI RNG.
/// Balanced duel history is unchanged by this initialization draw.
pub fn setup_generator(primary: &mut Generator) -> Result<(Generator, Vec<u32>)> {
    primary.validate()?;
    let mut raw = vec![];
    let seed = primary.integer(65536, &mut raw);
    Ok((Generator::from_native_seed(seed), raw))
}
/// logic_state.set_action: noisy stable ranking; threshold tests the original
/// candidate value, not its noisy key. `minimum` must come from logic_param.filter.
pub fn select_action(
    actions: &[RatedAction],
    noise: f32,
    noise_min: f32,
    minimum: f32,
    force: bool,
    rng: &mut Generator,
) -> Result<Selection> {
    rng.validate()?;
    if [noise, noise_min, minimum].iter().any(|v| !v.is_finite())
        || noise < 0.
        || actions.iter().any(|a| !a.value.is_finite())
    {
        return Err("Invalid native AI selection input".into());
    }
    let mut next = rng.clone();
    let mut raw = vec![];
    let mut keys: Vec<_> = actions
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let v = a.value
                + if a.value >= noise_min {
                    next.float(noise, &mut raw)
                } else {
                    0.
                };
            (i, v)
        })
        .collect();
    keys.sort_by(|a, b| b.1.total_cmp(&a.1));
    let index = keys
        .first()
        .map(|v| v.0)
        .filter(|&i| actions[i].value >= minimum || force);
    let result = index.map_or(0, |i| if actions[i].has_sequence { 2 } else { 1 });
    *rng = next;
    Ok(Selection {
        index,
        result,
        ranked: keys.iter().map(|v| v.0).collect(),
        raw,
    })
}
pub(crate) fn unavailable() -> String {
    "No complete native AI reply was evaluated for this result. Read the running game to capture its private AI state; sampled diagnostics are not native AI forecasts.".into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remaining_turns_exclude_current_points_and_skill_requires_ball_age() {
        let mut state = crate::simulation::tests::fixture();
        state.contact_context.game.duration = 20.;
        state.contact_context.restarts[0].turns_remaining = 3.;
        let info = time_info(&state.contact_context, 0).unwrap();
        assert_eq!((info.time_left, info.turn_left), (19., 4.));
        assert!(!info.enable_skill);
        state.contact_context.turn_state.as_mut().unwrap().ball_age = 1;
        state.contact_context.game.duration = 44.;
        let info = time_info(&state.contact_context, 0).unwrap();
        assert_eq!((info.time_left, info.turn_left), (0., 0.));
        assert!(info.enable_skill);
    }
    #[test]
    fn noise_does_not_bypass_native_threshold_and_rejected_trials_consume_rng() {
        let mut rng = Generator {
            seed: 1,
            index: 0,
            cursor: 0,
            words: vec![u32::MAX; 624],
        };
        let result = select_action(
            &[RatedAction {
                value: 3.,
                has_sequence: true,
            }],
            100.,
            0.,
            4.,
            false,
            &mut rng,
        )
        .unwrap();
        assert_eq!(result.index, None);
        assert_eq!(result.raw.len(), 1);
        assert_eq!(rng.index, 1);
        let result = select_action(
            &[RatedAction {
                value: 3.,
                has_sequence: true,
            }],
            0.,
            0.,
            4.,
            true,
            &mut rng,
        )
        .unwrap();
        assert_eq!((result.index, result.result), (Some(0), 2));
    }
}
