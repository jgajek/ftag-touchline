//! Native formation threat participant selectors. Stable ties preserve supplied
//! team order; all indices refer to that list, not reassigned field IDs.
use crate::{
    format::Result,
    formation_analysis::{self, Skills},
    roster::Value,
};
use serde::Serialize;
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    FarPass,
    Flank { right: bool },
    Head { right: bool, skip_midfielder: bool },
    HeadExtended,
    Cannon { right: bool },
    KickForward { right: bool },
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Participant {
    pub role: usize,
    pub player: usize,
}
fn best(slot: &mut Option<(f32, usize)>, key: f32, id: usize) -> Result<()> {
    if !key.is_finite() {
        return Err("Invalid native threat participant key".into());
    }
    if slot.is_none_or(|(old, _)| key > old) {
        *slot = Some((key, id));
    }
    Ok(())
}
fn header_key(player: &Value, skill: &Skills, class: &str) -> Result<Option<f32>> {
    let good = match class {
        "cf" => 2.,
        "fw" => 1.,
        _ => return Ok(None),
    };
    let mut key = skill.get("skill_head_play") * 1000000_f32;
    key += good * 100000.;
    key += player.attribute(0)? * 100.;
    key += player.required("energy")?.number()?;
    Ok(Some(key))
}
pub fn select(team: &[Value], kind: Kind, goalkeeper: &Skills) -> Result<Vec<Participant>> {
    let mut mf = None;
    let mut fw = None;
    for (id, player) in team.iter().enumerate() {
        let Some(info) = formation_analysis::player_info(player)? else {
            continue;
        };
        let class = info.class.as_str();
        let skill = &info.skills;
        match kind {
            Kind::FarPass => {
                if matches!(class, "cm" | "rm" | "lm" | "mf") && skill.get("skill_far_pass") != 0. {
                    let key = skill.get("skill_far_pass")
                        + (player.required("energy")?.number()? / 1000.);
                    best(&mut mf, key, id)?;
                }
                if class == "fw" {
                    let a = skill.get("skill_cannon_kick") - goalkeeper.get("skill_strong_gk");
                    let b = skill.get("skill_avoid_trick") - goalkeeper.get("skill_reaction");
                    if a > 0. || b > 0. {
                        let mut key = a.max(b) * 1000.;
                        key += player.required("energy")?.number()?;
                        best(&mut fw, key, id)?;
                    }
                }
            }
            Kind::Flank { right } => {
                if (class == "rf" && right) || (class == "lf" && !right) {
                    let mut key = player.attribute(3)? * 100000.;
                    key += skill.get("skill_cannon_kick") * 1000.;
                    key += skill.get("skill_avoid_trick") * 100.;
                    key += player.attribute(0)? * 1.;
                    best(&mut fw, key, id)?;
                }
            }
            Kind::Head { right, .. } => {
                let good: f32 =
                    if (class == "rm" && right) || (class == "lm" && !right) || class == "mf" {
                        2.
                    } else if class == "am" {
                        1.
                    } else {
                        0.
                    };
                if good != 0. {
                    let mut key = player.attribute(1)? * 1000.;
                    key += player.required("energy")?.number()?;
                    key += good;
                    best(&mut mf, key, id)?;
                }
                if let Some(key) = header_key(player, skill, class)? {
                    best(&mut fw, key, id)?;
                }
            }
            Kind::HeadExtended => {
                if class == "am" {
                    let mut key = player.attribute(1)? * 1000.;
                    key += player.required("energy")?.number()?;
                    best(&mut mf, key, id)?;
                }
                if let Some(key) = header_key(player, skill, class)? {
                    best(&mut fw, key, id)?;
                }
            }
            Kind::Cannon { right } => {
                let good = (class == "rm" && right)
                    || (class == "lm" && !right)
                    || class == "cm"
                    || class == "mf";
                if good && skill.get("skill_pass_forward") != 0. {
                    // Native assigns rank*10000, then OVERWRITES it with Pas.
                    let mut key = player.attribute(1)? * 1000.;
                    key += player.required("energy")?.number()?;
                    best(&mut mf, key, id)?;
                }
                let good: f32 = if class == "cf" {
                    1.
                } else if class == "fw" {
                    2.
                } else {
                    0.
                };
                if good != 0. && skill.get("skill_cannon_kick") != 0. {
                    let mut key = skill.get("skill_cannon_kick") * 1000000.;
                    key += player.required("energy")?.number()? * 1000.;
                    key += good * 1000.;
                    key += player.attribute(0)?;
                    best(&mut fw, key, id)?;
                }
            }
            Kind::KickForward { right } => {
                if ((class == "rf" && right) || (class == "lf" && !right) || class == "fw")
                    && skill.get("skill_kick_forward") != 0.
                {
                    let mut key = skill.get("skill_kick_forward") * 1000000.;
                    key += player.required("energy")?.number()? * 1000.;
                    key += player.attribute(0)?;
                    best(&mut fw, key, id)?;
                }
            }
        }
    }
    let forward_only = matches!(
        kind,
        Kind::Flank { .. }
            | Kind::KickForward { .. }
            | Kind::Head {
                skip_midfielder: true,
                ..
            }
    );
    if forward_only {
        return Ok(fw
            .map(|(_, player)| vec![Participant { role: 3, player }])
            .unwrap_or_default());
    }
    let (Some((_, mid)), Some((_, forward))) = (mf, fw) else {
        return Ok(vec![]);
    };
    // Heading deliberately tags the delivering midfielder as fw as well.
    let mid_role = if matches!(kind, Kind::Head { .. } | Kind::HeadExtended) {
        3
    } else {
        2
    };
    Ok(vec![
        Participant {
            role: mid_role,
            player: mid,
        },
        Participant {
            role: 3,
            player: forward,
        },
    ])
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(class: &str, attributes: [f32; 4], energy: f64, skills: &[(&str, f64)]) -> Value {
        Value::Object(vec![
            (
                "class".into(),
                Value::Number(if matches!(class, "fw" | "cf" | "lf" | "rf") {
                    3.
                } else {
                    2.
                }),
            ),
            ("class_star".into(), Value::Number(2.)),
            (
                "class2".into(),
                Value::Object(vec![("a".into(), Value::Text(class.into()))]),
            ),
            ("param".into(), Value::Vector(attributes.to_vec())),
            ("energy".into(), Value::Number(energy)),
            (
                "skill".into(),
                Value::Object(
                    (0..2)
                        .map(|i| {
                            (
                                "".into(),
                                skills
                                    .get(i)
                                    .map(|(id, level)| {
                                        Value::Object(vec![
                                            ("id".into(), Value::Text((*id).into())),
                                            ("level".into(), Value::Number(*level)),
                                        ])
                                    })
                                    .unwrap_or(Value::Null),
                            )
                        })
                        .collect(),
                ),
            ),
        ])
    }
    fn ids(participants: Vec<Participant>) -> Vec<(usize, usize)> {
        participants
            .into_iter()
            .map(|p| (p.role, p.player))
            .collect()
    }
    #[test]
    fn far_pass_uses_skill_energy_and_positive_counter_gap_then_preserves_role_order() {
        let team = [
            p("cm", [1.; 4], 90., &[("skill_far_pass", 1.)]),
            p("mf", [1.; 4], 99., &[("skill_far_pass", 1.)]),
            p("fw", [1.; 4], 100., &[("skill_cannon_kick", 2.)]),
            p("fw", [1.; 4], 10., &[("skill_avoid_trick", 3.)]),
        ];
        let gk = Skills(vec![
            ("skill_strong_gk".into(), 2.),
            ("skill_reaction".into(), 1.),
        ]);
        assert_eq!(
            ids(select(&team, Kind::FarPass, &gk).unwrap()),
            vec![(2, 1), (3, 3)]
        );
        let gk = Skills(vec![
            ("skill_strong_gk".into(), 3.),
            ("skill_reaction".into(), 3.),
        ]);
        assert!(select(&team, Kind::FarPass, &gk).unwrap().is_empty());
    }
    #[test]
    fn flank_control_weight_precedes_talents_and_energy_is_not_a_tiebreaker() {
        let team = [
            p("lf", [1., 1., 1., 20.], 0., &[]),
            p("lf", [1., 1., 1., 20.], 100., &[]),
            p(
                "lf",
                [500., 1., 1., 19.],
                100.,
                &[("skill_cannon_kick", 3.)],
            ),
            p("rf", [1., 1., 1., 99.], 100., &[]),
        ];
        assert_eq!(
            ids(select(&team, Kind::Flank { right: false }, &Skills::default()).unwrap()),
            vec![(3, 0)]
        );
        assert_eq!(
            ids(select(&team, Kind::Flank { right: true }, &Skills::default()).unwrap()),
            vec![(3, 3)]
        );
    }
    #[test]
    fn header_uses_cf_bonus_and_tags_delivering_midfielder_as_forward() {
        let team = [
            p("mf", [1., 20., 1., 1.], 98., &[]),
            p("am", [1., 20., 1., 1.], 100., &[]),
            p("fw", [1.; 4], 100., &[("skill_head_play", 2.)]),
            p("cf", [1.; 4], 100., &[("skill_head_play", 1.)]),
        ];
        assert_eq!(
            ids(select(
                &team,
                Kind::Head {
                    right: false,
                    skip_midfielder: false
                },
                &Skills::default()
            )
            .unwrap()),
            vec![(3, 1), (3, 3)]
        );
        assert_eq!(
            ids(select(&team, Kind::HeadExtended, &Skills::default()).unwrap()),
            vec![(3, 1), (3, 3)]
        );
        assert_eq!(
            ids(select(
                &team[2..],
                Kind::Head {
                    right: true,
                    skip_midfielder: true
                },
                &Skills::default()
            )
            .unwrap()),
            vec![(3, 1)]
        );
        assert!(select(&team[2..], Kind::HeadExtended, &Skills::default())
            .unwrap()
            .is_empty());
    }
    #[test]
    fn header_candidate_does_not_require_nonzero_heading_talent() {
        let team = [p("lm", [1.; 4], 100., &[]), p("cf", [1.; 4], 100., &[])];
        assert_eq!(
            ids(select(
                &team,
                Kind::Head {
                    right: false,
                    skip_midfielder: false
                },
                &Skills::default()
            )
            .unwrap()),
            vec![(3, 0), (3, 1)]
        );
        assert!(select(
            &team,
            Kind::Head {
                right: true,
                skip_midfielder: false
            },
            &Skills::default()
        )
        .unwrap()
        .is_empty());
    }
    #[test]
    fn cannon_midfielder_rank_weight_is_overwritten_and_fw_wins_equal_cf_rank_energy() {
        let team = [
            p("cm", [1., 10., 1., 1.], 100., &[("skill_pass_forward", 3.)]),
            p("mf", [1., 20., 1., 1.], 100., &[("skill_pass_forward", 1.)]),
            p("cf", [1.; 4], 100., &[("skill_cannon_kick", 2.)]),
            p("fw", [1.; 4], 100., &[("skill_cannon_kick", 2.)]),
        ];
        assert_eq!(
            ids(select(&team, Kind::Cannon { right: false }, &Skills::default()).unwrap()),
            vec![(2, 1), (3, 3)]
        );
    }
    #[test]
    fn kick_forward_side_rank_and_energy_order_and_low_tier_early_skip_match_native() {
        let low = Value::Object(vec![("class_star".into(), Value::Number(1.))]);
        let team = [
            low,
            p("lf", [1.; 4], 100., &[("skill_kick_forward", 2.)]),
            p("rf", [1.; 4], 100., &[("skill_kick_forward", 3.)]),
            p("fw", [1.; 4], 90., &[("skill_kick_forward", 2.)]),
        ];
        assert_eq!(
            ids(select(
                &team,
                Kind::KickForward { right: false },
                &Skills::default()
            )
            .unwrap()),
            vec![(3, 1)]
        );
        assert_eq!(
            ids(select(&team, Kind::KickForward { right: true }, &Skills::default()).unwrap()),
            vec![(3, 2)]
        );
        assert!(select(
            &team[0..1],
            Kind::KickForward { right: true },
            &Skills::default()
        )
        .unwrap()
        .is_empty());
    }
}
