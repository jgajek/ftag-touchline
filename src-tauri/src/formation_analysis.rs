//! Opponent skill aggregation, attack classification and keeper threat rating
//! from the installed formation.script. These routines consume no RNG.
use crate::{format::Result, formation_top::Attacks, roster::Value};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Skills(pub Vec<(String, f32)>);
impl Skills {
    pub fn get(&self, id: &str) -> f32 {
        self.0.iter().find(|(k, _)| k == id).map_or(0., |(_, v)| *v)
    }
    fn add(&mut self, id: &str, amount: f32) {
        if let Some((_, v)) = self.0.iter_mut().find(|(k, _)| k == id) {
            *v += amount;
        } else {
            self.0.push((id.into(), amount));
        }
    }
}
pub(crate) fn skills(player: &Value, cf_bonus: bool) -> Result<Skills> {
    let mut result = Skills::default();
    skills_into(player, cf_bonus, &mut result)?;
    Ok(result)
}
#[derive(Clone, Debug, Serialize)]
pub struct PlayerInfo {
    pub class: String,
    pub skills: Skills,
}
pub(crate) fn class_name(player: &Value) -> Result<String> {
    Ok(player
        .selected_class()?
        .unwrap_or(["gk", "df", "mf", "fw"][player.basic_class()?].into()))
}
pub fn player_info(player: &Value) -> Result<Option<PlayerInfo>> {
    if player.required("class_star")?.number()? < 2. {
        return Ok(None);
    }
    Ok(Some(PlayerInfo {
        class: class_name(player)?,
        skills: skills(player, true)?,
    }))
}
fn skills_into(player: &Value, cf_bonus: bool, result: &mut Skills) -> Result<()> {
    let Value::Object(slots) = player.required("skill")? else {
        return Err("Expected native opponent skill slots".into());
    };
    if slots.len() < 2 {
        return Err("Missing native opponent skill slot".into());
    }
    for (_, skill) in slots.iter().take(2) {
        if !matches!(skill, Value::Object(_) | Value::Table(_)) {
            continue;
        }
        let id = skill
            .required("id")?
            .text()
            .ok_or("Invalid native opponent skill ID")?;
        let rank = skill.required("level")?.number()?;
        result.add(id, rank);
        if cf_bonus
            && rank != 0.
            && id == "skill_head_play"
            && player.selected_class()?.as_deref() == Some("cf")
        {
            result.add(id, 1.);
        }
    }
    Ok(())
}
pub fn skill_threat(team: &[Value]) -> Result<Skills> {
    let mut result = Skills::default();
    for player in team {
        if player.placement()?[1] < 0. {
            continue;
        }
        skills_into(player, true, &mut result)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player(
        base: f64,
        class: Option<&str>,
        p: [f32; 2],
        star: f64,
        slots: [Option<(&str, f64)>; 2],
    ) -> Value {
        let mut fields = vec![
            ("class".into(), Value::Number(base)),
            ("class_star".into(), Value::Number(star)),
            ("placement".into(), Value::Vector(p.to_vec())),
            (
                "skill".into(),
                Value::Object(
                    slots
                        .into_iter()
                        .map(|slot| {
                            (
                                "".into(),
                                slot.map(|(id, rank)| {
                                    Value::Object(vec![
                                        ("id".into(), Value::Text(id.into())),
                                        ("level".into(), Value::Number(rank)),
                                    ])
                                })
                                .unwrap_or(Value::Null),
                            )
                        })
                        .collect(),
                ),
            ),
        ];
        if let Some(class) = class {
            fields.push((
                "class2".into(),
                Value::Object(vec![("a".into(), Value::Text(class.into()))]),
            ));
        }
        Value::Object(fields)
    }
    #[test]
    fn skill_threat_counts_field_players_of_any_tier_and_cf_bonus_per_nonzero_slot() {
        let team = [
            player(
                3.,
                Some("cf"),
                [3., 8.],
                1.,
                [Some(("skill_head_play", 1.)), Some(("skill_head_play", 0.))],
            ),
            player(2., None, [3., 5.], 1., [Some(("skill_far_pass", 2.)), None]),
            player(
                3.,
                Some("cf"),
                [0., -1.],
                2.,
                [Some(("skill_head_play", 3.)), None],
            ),
        ];
        let s = skill_threat(&team).unwrap();
        assert_eq!(
            s.0,
            vec![
                ("skill_head_play".into(), 2.),
                ("skill_far_pass".into(), 2.)
            ]
        );
        let a = attack_type(&team).unwrap();
        assert!(a.defense_type.is_none());
        assert!(a.ranked.iter().all(|(_, v)| *v == 0.));
    }
    #[test]
    fn field_slot_order_is_used_directly_for_global_f32_accumulation() {
        let mut p = player(3., None, [3., 8.], 2., [Some(("x", 1.)), Some(("x", 1.))]);
        let big = player(3., None, [2., 8.], 2., [Some(("x", 16777216.)), None]);
        assert_eq!(skill_threat(&[big, p.clone()]).unwrap().get("x"), 16777216.);
        p.put("placement", Value::Vector(vec![0., -1.])).unwrap();
        assert!(skill_threat(&[p]).unwrap().0.is_empty());
    }
    #[test]
    fn cf_heading_bonus_and_reflected_attack_masks_match_source() {
        let team = [
            player(3., Some("lf"), [1., 8.], 2., [None, None]),
            player(
                3.,
                Some("cf"),
                [2., 8.],
                2.,
                [Some(("skill_head_play", 1.)), None],
            ),
        ];
        let a = attack_type(&team).unwrap();
        assert_eq!(a.ranked[0], ("flank_run".into(), 30.));
        assert_eq!(a.ranked[1], ("head_play".into(), 30.));
        assert_eq!(a.positions.flank, [0., 0., 0., 0., 0., 1., 0.]);
        assert_eq!(a.positions.head, [0., 0., 0., 0., 1., 0., 0.]);
        assert_eq!(a.defense_type.as_deref(), Some("head_play_df"));
    }
    #[test]
    fn universal_forward_and_midfield_delivery_scores_combine_in_native_order() {
        let team = [
            player(
                3.,
                None,
                [3., 8.],
                2.,
                [
                    Some(("skill_cannon_kick", 2.)),
                    Some(("skill_avoid_trick", 1.)),
                ],
            ),
            player(
                2.,
                Some("lm"),
                [1., 5.],
                2.,
                [
                    Some(("skill_far_pass", 1.)),
                    Some(("skill_pass_forward", 2.)),
                ],
            ),
        ];
        let a = attack_type(&team).unwrap();
        assert_eq!(
            a.ranked,
            vec![
                ("far_pass".into(), 50.),
                ("cannon_kick".into(), 30.),
                ("head_play".into(), 5.),
                ("flank_run".into(), 0.)
            ]
        );
        assert_eq!(a.defense_type.as_deref(), Some("far_pass_cannon_kick_df"));
    }
    #[test]
    fn advanced_wide_midfield_attack_adds_heading_support_without_a_head_mask() {
        for class in ["lm", "rm", "am", "mf"] {
            let y = if class == "rm" { 5. } else { 1. };
            let a = attack_type(&[player(2., Some(class), [y, 8.], 2., [None, None])]).unwrap();
            assert_eq!(a.ranked[0], ("head_play".into(), 20.));
            assert_eq!(a.positions.head, [0.; 7]);
            assert_eq!(a.defense_type.as_deref(), Some("head_play_df"));
        }
    }
    #[test]
    fn goalkeeper_threat_strict_comparisons_keep_native_tie_zero() {
        let p = player(
            0.,
            None,
            [3., 0.],
            2.,
            [Some(("skill_reaction", 3.)), Some(("skill_strong_gk", 2.))],
        );
        let totals = |c, a, h| {
            Skills(vec![
                ("skill_cannon_kick".into(), c),
                ("skill_avoid_trick".into(), a),
                ("skill_head_play".into(), h),
            ])
        };
        assert_eq!(goalkeeper_threat(&p, &totals(2., 2., 1.)).unwrap(), 5.);
        assert_eq!(goalkeeper_threat(&p, &totals(2., 1., 2.)).unwrap(), 2.);
        assert_eq!(goalkeeper_threat(&p, &totals(1., 2., 2.)).unwrap(), 2.);
        assert_eq!(goalkeeper_threat(&p, &totals(2., 1., 1.)).unwrap(), 0.);
        assert_eq!(goalkeeper_threat(&p, &totals(0., 0., 0.)).unwrap(), 0.);
    }
    #[test]
    fn actual_threat_squads_cover_every_single_and_dual_defense_classification() {
        let players = [
            player(2., None, [3., 5.], 2., [Some(("skill_far_pass", 1.)), None]),
            player(3., Some("lf"), [1., 8.], 2., [None, None]),
            player(
                3.,
                Some("cf"),
                [3., 8.],
                2.,
                [Some(("skill_head_play", 1.)), None],
            ),
            player(
                3.,
                None,
                [3., 7.],
                2.,
                [Some(("skill_cannon_kick", 1.)), None],
            ),
        ];
        for (i, kind) in [
            "far_pass_df",
            "flank_run_df",
            "head_play_df",
            "cannon_kick_df",
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(
                attack_type(&[players[i].clone()])
                    .unwrap()
                    .defense_type
                    .as_deref(),
                Some(*kind)
            );
        }
        for (a, b, kind) in [
            (0, 1, "far_pass_flank_run_df"),
            (0, 2, "far_pass_head_play_df"),
            (0, 3, "far_pass_cannon_kick_df"),
            (1, 2, "head_play_df"),
            (1, 3, "flank_run_cannon_kick_df"),
            (2, 3, "head_play_df"),
        ] {
            assert_eq!(
                attack_type(&[players[a].clone(), players[b].clone()])
                    .unwrap()
                    .defense_type
                    .as_deref(),
                Some(kind)
            );
        }
    }
}
/// Native compares the three attack totals strictly. A tie for least threat
/// takes none of the branches and returns zero, not a default keeper score.
pub fn goalkeeper_threat(player: &Value, opponent: &Skills) -> Result<f32> {
    let own = skills(player, false)?;
    let cannon = opponent.get("skill_cannon_kick");
    let avoid = opponent.get("skill_avoid_trick");
    let head = opponent.get("skill_head_play");
    if cannon > head && avoid > head {
        return Ok(own.get("skill_reaction") + own.get("skill_strong_gk"));
    }
    if cannon > avoid && head > avoid {
        return Ok(own.get("skill_strong_gk") + own.get("skill_out_gk"));
    }
    if avoid > cannon && head > cannon {
        return Ok(own.get("skill_strong_gk") + own.get("skill_out_gk"));
    }
    Ok(0.)
}
#[derive(Clone, Debug, Serialize)]
pub struct AttackAnalysis {
    pub ranked: Vec<(String, f32)>,
    pub positions: Attacks,
    pub defense_type: Option<String>,
}
pub fn attack_type(team: &[Value]) -> Result<AttackAnalysis> {
    let mut far = 0_f32;
    let mut flank = 0_f32;
    let mut head = 0_f32;
    let mut cannon = 0_f32;
    let mut positions = Attacks::default();
    for player in team {
        let p = player.placement()?;
        if p[1] < 0. || player.required("class_star")?.number()? < 2. {
            continue;
        }
        if p[0].fract() != 0. || !(0. ..=6.).contains(&p[0]) {
            return Err("Invalid native attack placement row".into());
        }
        let skill = skills(player, true)?;
        let class = player
            .selected_class()?
            .unwrap_or(["gk", "df", "mf", "fw"][player.basic_class()?].into());
        if p[1] == 8.
            && class == "fw"
            && (skill.get("skill_cannon_kick") != 0. || skill.get("skill_avoid_trick") != 0.)
        {
            far += 10.;
            far += 5. * skill.get("skill_cannon_kick");
            far += 5. * skill.get("skill_avoid_trick");
        }
        if p[1] == 5. && skill.get("skill_far_pass") != 0. {
            far += 20.;
            far += 5. * skill.get("skill_far_pass");
        }
        if (p == [5., 8.] && class == "rf") || (p == [1., 8.] && class == "lf") {
            flank += 30.;
            positions.flank[6 - p[0] as usize] = 1.;
        }
        if p[1] == 8. && [2., 3., 4.].contains(&p[0]) && skill.get("skill_head_play") != 0. {
            head += 10.;
            head += 10. * skill.get("skill_head_play");
            positions.head[6 - p[0] as usize] = 1.;
        }
        if ((p == [0., 5.] || p == [1., 5.]) && class == "lm")
            || ((p == [5., 5.] || p == [6., 5.]) && class == "rm")
        {
            head += 5.;
        }
        if (p == [1., 8.] && class == "lm")
            || (p == [5., 8.] && class == "rm")
            || ((p == [1., 8.] || p == [5., 8.]) && (class == "am" || class == "mf"))
        {
            head += 20.;
        }
        if p[1] == 5. && skill.get("skill_pass_forward") != 0. {
            cannon += 5.;
            cannon += 5. * skill.get("skill_pass_forward");
        }
        if (p[1] == 7. || p[1] == 8.) && skill.get("skill_cannon_kick") != 0. {
            cannon += 5.;
            cannon += 5. * skill.get("skill_cannon_kick");
        }
    }
    let mut keyed = vec![
        ("far_pass", far, far + 0.3_f32),
        ("flank_run", flank, flank + 0.2_f32),
        ("head_play", head, head + 0.1_f32),
        ("cannon_kick", cannon, cannon),
    ];
    keyed.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
    let first = keyed[0];
    let second = keyed[1];
    let kind = if first.1 > 0. && second.1 == 0. {
        Some(match first.0 {
            "far_pass" => "far_pass_df",
            "flank_run" => "flank_run_df",
            "head_play" => "head_play_df",
            _ => "cannon_kick_df",
        })
    } else if first.1 > 0. && second.1 > 0. {
        let has = |id| first.0 == id || second.0 == id;
        Some(if has("far_pass") {
            if has("flank_run") {
                "far_pass_flank_run_df"
            } else if has("head_play") {
                "far_pass_head_play_df"
            } else {
                "far_pass_cannon_kick_df"
            }
        } else if has("head_play") {
            "head_play_df"
        } else {
            "flank_run_cannon_kick_df"
        })
    } else {
        None
    };
    Ok(AttackAnalysis {
        ranked: keyed.into_iter().map(|(id, v, _)| (id.into(), v)).collect(),
        positions,
        defense_type: kind.map(str::to_owned),
    })
}
