//! Source-derived logic_param value and filter functions. Candidate generation
//! remains a separate native trace port; these are not heuristic replacements.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai::{RatedAction, Selection},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Kick,
    Kick2,
    Capture,
    Isolate,
    Isolate2,
    Isolate3,
    Improve,
    Defense,
    Terminate,
    CornerKick,
    CornerDefend,
    BreachKick,
    BreachDefend,
    OutKick,
    OutDefend,
}
#[derive(Clone, Copy, Default)]
pub struct Features {
    pub chance: f32,
    pub kick: f32,
    pub bounce: f32,
    pub extra: f32,
    pub act: f32,
    pub line: f32,
    pub isolate: f32,
    pub defense: f32,
}
#[derive(Clone, Copy)]
pub struct Parameters {
    pub minimum: f32,
    pub noise_min: f32,
    pub noise: f32,
}
pub fn parameters(category: Category) -> Parameters {
    use Category::*;
    let (minimum, noise_min, noise) = match category {
        Kick => (14., 9., 6.),
        Kick2 => (0., 15., 6.),
        Capture => (60., 50., 5.),
        Isolate => (70., 50., 80.),
        Isolate2 => (-99., 50., 80.),
        Isolate3 => (0., 5., 3.),
        Improve | Defense => (90., 90., 5.),
        Terminate => (0., 0., 5.),
        CornerKick | BreachKick | OutKick => (0., 0., 1.),
        CornerDefend | BreachDefend | OutDefend => (0., 0., 0.),
    };
    Parameters {
        minimum,
        noise_min,
        noise,
    }
}
pub fn evaluate(category: Category, p: Features, turn_left: f32) -> Result<f32> {
    if [
        p.chance, p.kick, p.bounce, p.extra, p.act, p.line, p.isolate, p.defense, turn_left,
    ]
    .iter()
    .any(|v| !v.is_finite())
    {
        return Err("Invalid native AI trace features".into());
    }
    use Category::*;
    let v = match category {
        Kick => {
            let v = (((p.chance * p.kick) * 100. + ((1. - p.kick) * p.bounce) * 10.) + p.extra)
                * (1. + 0.1 * p.act);
            if p.chance < 0.
                || (p.kick < 0.2 && p.bounce == 0. && turn_left > 3.)
                || (p.kick < 0.1 && p.bounce == 1. && turn_left > 3.)
            {
                0.
            } else {
                v
            }
        }
        Kick2 => {
            let v = (((p.chance * p.kick) * 100. + 5. * p.act) + ((1. - p.kick) * p.bounce) * 10.)
                + p.extra;
            if p.chance < 0.
                || (p.kick < 0.15 && p.bounce == 0. && turn_left > 3.)
                || (p.kick < 0.1 && p.bounce == 1. && turn_left > 3.)
            {
                0.
            } else {
                v
            }
        }
        Capture => {
            (((p.chance * 100.) + (30. + if turn_left == 0. { 20. } else { 0. }) * p.act)
                + (p.line * 10.) * p.chance)
                + p.extra
        }
        Isolate | Isolate2 | Isolate3 => {
            let line = if turn_left < 2. { 0. } else { p.line };
            (((p.chance * 100.)
                + (if matches!(category, Isolate3) {
                    20.
                } else {
                    5.
                }) * p.act)
                + p.isolate)
                + (line * 25.) * p.chance
        }
        Improve => ((p.chance * p.defense) * 100. + 20. * p.act) - 20. * p.line,
        Defense => 20. * p.act + p.extra,
        Terminate => p.extra,
        CornerKick => {
            if p.chance < 0. {
                0.
            } else {
                ((p.chance * p.kick) * 100. + 10. * p.act)
                    + ((1. - p.kick) * p.bounce) * 10.
                    + p.extra
            }
        }
        CornerDefend => ((p.chance * p.kick) * 100. + p.defense) + p.extra,
        BreachKick | OutKick => {
            if p.chance < 0. {
                0.
            } else {
                ((p.chance * p.kick) * 100. + 10. * p.act) + ((1. - p.kick) * p.bounce) * 10.
            }
        }
        BreachDefend => p.defense,
        OutDefend => ((p.chance * p.kick) * 100. + p.defense * 100.) + p.extra,
    };
    if !v.is_finite() {
        return Err("Native AI trace value overflow".into());
    }
    Ok(v)
}
/// Native set_action ranks/noises FIRST, then logic_param.filter consumes its
/// conditional private-AI RNG word. A rejected decision still consumes noise.
pub fn select(
    category: Category,
    actions: &[RatedAction],
    score_difference: f32,
    turn_left: f32,
    force: bool,
    rng: &mut Generator,
) -> Result<Selection> {
    if !score_difference.is_finite() || !turn_left.is_finite() {
        return Err("Invalid native AI filter state".into());
    }
    let p = parameters(category);
    let mut next = rng.clone();
    let mut selection =
        crate::native_ai::select_action(actions, p.noise, p.noise_min, f32::MIN, false, &mut next)?;
    if !actions.is_empty() {
        let mut minimum = p.minimum;
        use Category::*;
        match category {
            Kick => {
                if score_difference == -1. {
                    minimum = 11.;
                }
                if score_difference == -2. {
                    minimum = 4.;
                }
                if score_difference < -2. {
                    minimum = 1.;
                }
                if turn_left < 3. {
                    minimum = 1.;
                }
                if next.float(1., &mut selection.raw) < 0.4 {
                    minimum = 0.;
                }
            }
            Capture if turn_left < 3. => minimum = 40.,
            Isolate | Isolate3 if turn_left == 0. => minimum = 0.,
            Improve | Defense if turn_left < 1. => minimum = 500.,
            _ => (),
        }
        selection.index = selection
            .ranked
            .first()
            .copied()
            .filter(|&i| actions[i].value >= minimum || force);
        selection.result = selection
            .index
            .map_or(0, |i| if actions[i].has_sequence { 2 } else { 1 });
    }
    *rng = next;
    Ok(selection)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_use_native_score_and_remaining_turn_branches() {
        let mut rng = Generator::from_native_seed(1);
        let r = select(
            Category::Capture,
            &[RatedAction {
                value: 45.,
                has_sequence: false,
            }],
            0.,
            2.,
            false,
            &mut rng,
        )
        .unwrap();
        assert_eq!(r.result, 1);
        let r = select(
            Category::Improve,
            &[RatedAction {
                value: 100.,
                has_sequence: true,
            }],
            0.,
            0.,
            false,
            &mut rng,
        )
        .unwrap();
        assert_eq!(r.result, 0);
        let before = rng.index;
        let r = select(
            Category::Kick,
            &[RatedAction {
                value: 20.,
                has_sequence: true,
            }],
            0.,
            4.,
            false,
            &mut rng,
        )
        .unwrap();
        assert_eq!(r.result, 2);
        assert_eq!(rng.index - before, 2);
        assert_eq!(r.raw.len(), 2);
    }
    #[test]
    fn low_probability_shots_are_suppressed_only_with_enough_time() {
        let f = Features {
            chance: 1.,
            kick: 0.19,
            act: 1.,
            ..Default::default()
        };
        assert_eq!(evaluate(Category::Kick, f, 4.).unwrap(), 0.);
        assert!(evaluate(Category::Kick, f, 3.).unwrap() > 0.);
        assert_eq!(
            evaluate(Category::Kick, Features { chance: -1., ..f }, 1.).unwrap(),
            0.
        );
    }
}
