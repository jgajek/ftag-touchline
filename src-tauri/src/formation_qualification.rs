//! Native team_power_v and transfer_config top-player vacancy rules.
use crate::{format::Result, roster::Value};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Vacancy {
    pub class: String,
    pub slot: String,
    pub accuracy: Option<f32>,
    pub skills: Vec<String>,
}
#[derive(Deserialize)]
struct Data {
    normal_levels: Vec<f32>,
    hard_levels: Vec<f32>,
    top_club: Vec<Vacancy>,
    top_club_universal: Vec<Vacancy>,
    top_club_intercept: Vec<Vacancy>,
}
fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/formation_qualification.json")).unwrap()
    })
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Definition {
    Normal,
    Universal,
    Intercept,
}
/// The caller supplies actual nation-skill MEMBER PRESENCE, not its numeric
/// truthiness. Intercept overrides universal, matching the source branch order.
pub fn definition(universal_member: bool, intercept_skill: bool) -> Definition {
    if intercept_skill {
        Definition::Intercept
    } else if universal_member {
        Definition::Universal
    } else {
        Definition::Normal
    }
}
pub fn rows(kind: Definition) -> &'static [Vacancy] {
    match kind {
        Definition::Normal => &data().top_club,
        Definition::Universal => &data().top_club_universal,
        Definition::Intercept => &data().top_club_intercept,
    }
}
pub fn power_levels(levels: &[f32], hard: bool) -> Result<f32> {
    if levels.iter().any(|v| !v.is_finite()) {
        return Err("Invalid native team level".into());
    }
    let mut sum = 0_f32;
    let mut weight = 0_f32;
    for v in levels {
        sum += *v;
        weight += 1.;
    }
    if weight == 0. {
        return Ok(0.);
    }
    let mean = sum / weight;
    let thresholds = if hard {
        &data().hard_levels
    } else {
        &data().normal_levels
    };
    let mut power = 0.;
    for threshold in thresholds.iter().skip(1) {
        if mean < *threshold {
            break;
        }
        power += 1.;
    }
    Ok(power)
}
/// National power overrides the roster. Hard-mode selection must come from
/// the caller's actual config (global config and repair config can differ).
pub fn team_power(
    players: Option<&[Value]>,
    national_power: Option<f32>,
    hard: bool,
) -> Result<f32> {
    if let Some(power) = national_power {
        return if power.is_finite() {
            Ok(power)
        } else {
            Err("Invalid native national power".into())
        };
    }
    let Some(players) = players else {
        return Ok(0.);
    };
    let mut levels = vec![];
    for player in players {
        if player.placement()?[1] >= 0. {
            levels.push(player.required("level")?.number()?);
        }
    }
    power_levels(&levels, hard)
}
pub fn is_top_club(power: f32, trophy: bool) -> bool {
    power >= 9. || trophy
}
pub fn test_vacancy(player: &Value, row: &Vacancy, rank: f32) -> Result<bool> {
    if player.required("class_star")?.number()? < 2. {
        return Ok(false);
    }
    if let Some(classes) = player.member("class2") {
        let (Value::Object(entries) | Value::Table(entries)) = classes else {
            return Err("Invalid native vacancy classes".into());
        };
        if !entries
            .iter()
            .any(|(_, c)| c.text() == Some(row.class.as_str()))
        {
            return Ok(false);
        }
    } else if ["gk", "df", "mf", "fw"][player.basic_class()?] != row.class {
        return Ok(false);
    }
    if let Some(minimum) = row.accuracy {
        if player.attribute(0)? < minimum {
            return Ok(false);
        }
    }
    // Native checks prec only: pass fields present in some rows are ignored.
    for id in &row.skills {
        let Value::Object(slots) = player.required("skill")? else {
            return Err("Expected native vacancy skill slots".into());
        };
        if slots.len() < 2 {
            return Err("Missing native vacancy skill slot".into());
        }
        let mut found = false;
        for (_, s) in slots.iter().take(2) {
            if matches!(s, Value::Object(_) | Value::Table(_))
                && s.required("id")?.text() == Some(id.as_str())
                && s.required("level")?.number()? >= rank
            {
                found = true;
            }
        }
        if !found {
            return Ok(false);
        }
    }
    Ok(true)
}
pub fn top_footballer(
    player: &Value,
    power: f32,
    kind: Definition,
) -> Result<Option<&'static Vacancy>> {
    if !power.is_finite() {
        return Err("Invalid native qualification power".into());
    }
    let rank = if power >= 5. {
        3.
    } else if power >= 3. {
        2.
    } else {
        1.
    };
    for row in rows(kind) {
        if test_vacancy(player, row, rank)? {
            return Ok(Some(row));
        }
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn player(class: f64, classes: &[&str], skills: &[(&str, f64)], accuracy: f32) -> Value {
        let mut fields = vec![
            ("class".into(), Value::Number(class)),
            ("class_star".into(), Value::Number(2.)),
            ("param".into(), Value::Vector(vec![accuracy, 1., 1., 1.])),
            (
                "skill".into(),
                Value::Object(
                    (0..2)
                        .map(|i| {
                            (
                                "".into(),
                                skills
                                    .get(i)
                                    .map(|(id, rank)| {
                                        Value::Object(vec![
                                            ("id".into(), Value::Text((*id).into())),
                                            ("level".into(), Value::Number(*rank)),
                                        ])
                                    })
                                    .unwrap_or(Value::Null),
                            )
                        })
                        .collect(),
                ),
            ),
        ];
        if !classes.is_empty() {
            fields.push((
                "class2".into(),
                Value::Object(
                    classes
                        .iter()
                        .enumerate()
                        .map(|(i, c)| {
                            (
                                if i == 0 { "a" } else { "" }.into(),
                                Value::Text((*c).into()),
                            )
                        })
                        .collect(),
                ),
            ));
        }
        Value::Object(fields)
    }
    #[test]
    fn power_thresholds_are_inclusive_uncapped_and_average_field_levels() {
        assert_eq!(power_levels(&[], false).unwrap(), 0.);
        assert_eq!(power_levels(&[7.], false).unwrap(), 0.);
        assert_eq!(power_levels(&[8.], false).unwrap(), 1.);
        assert_eq!(power_levels(&[92.], false).unwrap(), 9.);
        assert_eq!(power_levels(&[93., 93.], true).unwrap(), 10.);
        assert_eq!(team_power(None, Some(12.), false).unwrap(), 12.);
        assert_eq!(team_power(None, None, false).unwrap(), 0.);
        assert!(is_top_club(9., false));
        assert!(is_top_club(0., true));
        assert!(!is_top_club(8., false));
    }
    #[test]
    fn vacancy_requires_every_skill_at_rank_and_uses_secondary_class() {
        let row = &rows(Definition::Normal)[0];
        let p = player(
            0.,
            &["df", "gk"],
            &[("skill_reaction", 2.), ("skill_strong_gk", 1.)],
            0.,
        );
        assert!(test_vacancy(&p, row, 1.).unwrap());
        assert!(!test_vacancy(&p, row, 2.).unwrap());
        let p = player(
            0.,
            &[],
            &[("skill_reaction", 3.), ("skill_reaction", 3.)],
            0.,
        );
        assert!(!test_vacancy(&p, row, 1.).unwrap());
    }
    #[test]
    fn qualification_rank_changes_at_three_and_five_and_returns_first_row() {
        let p = player(
            0.,
            &[],
            &[("skill_reaction", 2.), ("skill_strong_gk", 2.)],
            0.,
        );
        assert_eq!(
            top_footballer(&p, 3., Definition::Normal)
                .unwrap()
                .unwrap()
                .slot,
            "gk0"
        );
        assert!(top_footballer(&p, 5., Definition::Normal)
            .unwrap()
            .is_none());
        let p = player(2., &["am"], &[], 0.);
        assert!(top_footballer(&p, 10., Definition::Normal)
            .unwrap()
            .is_some()); // Native pass120 row ignores Pas.
    }
    #[test]
    fn accuracy_threshold_and_class_star_gate_are_exact() {
        let row = Vacancy {
            class: "am".into(),
            slot: "am0".into(),
            accuracy: Some(100.),
            skills: vec![],
        };
        let mut p = player(2., &["am"], &[], 99.);
        assert!(!test_vacancy(&p, &row, 1.).unwrap());
        p.put("param", Value::Vector(vec![100.; 4])).unwrap();
        assert!(test_vacancy(&p, &row, 1.).unwrap());
        p.put("class_star", Value::Number(1.)).unwrap();
        assert!(!test_vacancy(&p, &row, 1.).unwrap());
        assert!(matches!(definition(true, true), Definition::Intercept));
        assert_eq!(rows(Definition::Normal).len(), 35);
        assert_eq!(rows(Definition::Universal).len(), 33);
        assert_eq!(rows(Definition::Intercept).len(), 36);
    }
    #[test]
    fn team_power_skips_bench_levels_and_override_bypasses_roster_reads() {
        let mut a = player(1., &[], &[], 0.);
        a.put("placement", Value::Vector(vec![3., 2.])).unwrap();
        a.put("level", Value::Number(8.)).unwrap();
        let mut b = a.clone();
        b.put("level", Value::Number(24.)).unwrap();
        let mut bench = player(1., &[], &[], 0.);
        bench
            .put("placement", Value::Vector(vec![0., -1.]))
            .unwrap();
        assert_eq!(team_power(Some(&[a, b, bench]), None, false).unwrap(), 2.);
        assert_eq!(
            team_power(Some(&[Value::Null]), Some(15.), false).unwrap(),
            15.
        );
    }
}
