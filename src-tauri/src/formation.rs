//! Native formation eval_score. Selection and placement consume these scores;
//! top-club/opponent analysis must provide its actual facts, never a heuristic.
use crate::{
    draw_forecast::Generator,
    format::Result,
    roster::{card_status, Value},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Deserialize)]
struct Trial {
    v0: f32,
    v1: f32,
}
#[derive(Deserialize)]
struct Formula {
    v0: f32,
    age: f32,
}
#[derive(Deserialize)]
struct Data {
    cross_weight: [[f32; 4]; 4],
    skill_bonus: [[f32; 4]; 4],
    tour_team_bonus: BTreeMap<String, f32>,
    pos_bonus: [Option<BTreeMap<String, f32>>; 4],
    top_bonus: f32,
    top_bonus_gk: f32,
    top_bonus_gk_rate: f32,
    top_threat_bonus: f32,
    top_pos_bonus: BTreeMap<String, f32>,
    trial_bonus: Vec<Trial>,
    junior_formula: Formula,
}
fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/formation_scoring.json")).unwrap()
    })
}
#[derive(Clone, Debug, Serialize)]
pub struct ScoreParameters {
    pub class_weight: [f32; 4],
    pub match_id: String,
    pub bump_ld: bool,
    pub bump_rd: bool,
    pub bump_head_play: bool,
    pub use_top: bool,
}
impl Default for ScoreParameters {
    fn default() -> Self {
        Self {
            class_weight: [3., 1., 1., 1.],
            match_id: String::new(),
            bump_ld: false,
            bump_rd: false,
            bump_head_play: false,
            use_top: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct ScoreOptions {
    pub repair: bool,
    pub ban: bool,
    pub junior_preset: bool,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TopEvaluation {
    /// Result of transfer_config.test_top_footballer.row.
    pub footballer_is_top: bool,
    /// Result of rate_threat_gk.r (only used for a top goalkeeper).
    pub goalkeeper_threat: f32,
    /// Class name attached to this player in threat_priority, as role0..3.
    pub priority_role: Option<u8>,
}
#[derive(Clone, Debug, Serialize)]
pub struct PlayerScore {
    pub score: [f32; 4],
    pub flag: f32,
}

pub fn evaluate(
    player: &Value,
    params: &ScoreParameters,
    options: ScoreOptions,
    top: Option<TopEvaluation>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<PlayerScore> {
    rng.validate()?;
    let mut next = rng.clone();
    let mut consumed = vec![];
    let result = evaluate_inner(player, params, options, top, &mut next, &mut consumed)?;
    *rng = next;
    raw.extend(consumed);
    Ok(result)
}
fn evaluate_inner(
    player: &Value,
    params: &ScoreParameters,
    options: ScoreOptions,
    top: Option<TopEvaluation>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<PlayerScore> {
    let d = data();
    let class = player.basic_class()?;
    if params.class_weight.iter().any(|v| !v.is_finite()) {
        return Err("Invalid native formation weights".into());
    }
    let mut f = 1_f32;
    if options.junior_preset {
        let age = player.required("age")?.number()?;
        let extra = d.junior_formula.v0 + d.junior_formula.age * age;
        if extra > 0. {
            f += extra / 100.;
        }
    }
    if options.ban && player.required("energy")?.number()? < 45. {
        f = 0.5;
    }
    let Value::Object(skills) = player.required("skill")? else {
        return Err("Expected native formation skills".into());
    };
    if skills.len() < 2 {
        return Err("Missing native formation skill slot".into());
    }
    let mut head_bonus = 0_f32;
    for (_, skill) in skills.iter().take(2) {
        if !matches!(skill, Value::Object(_) | Value::Table(_)) {
            continue;
        }
        let level = skill.required("level")?.number()?;
        if level < 0. {
            return Err("Invalid native talent rank".into());
        }
        f += d.skill_bonus[class][level.min(3.) as usize];
        if skill.required("id")?.text() == Some("skill_head_play") && params.bump_head_play {
            head_bonus = d.top_pos_bonus["df_head_play"];
        }
    }
    if let Some(tours) = player.member("tour_team_bonus") {
        let (Value::Object(tours) | Value::Table(tours)) = tours else {
            return Err("Expected native tournament bonuses".into());
        };
        let mut total = 0_f32;
        for (id, count) in tours {
            total += d.tour_team_bonus.get(id).copied().unwrap_or(0.) * count.number()?;
        }
        f += total * (1_f32 / 100.);
    }
    if options.ban {
        if player.member("trauma_recover").is_some_and(Value::truthy) {
            f = 0.;
        }
        if card_status(player, &params.match_id)?.banned {
            f = 0.;
        }
    }
    let selected = player.selected_class()?;
    let mut bonus = if let Some(id) = selected.as_deref() {
        let mut bonus = [0.5; 4];
        for (role, value) in bonus.iter_mut().enumerate().skip(1) {
            let x = d.pos_bonus[role]
                .as_ref()
                .and_then(|values| values.get(id))
                .copied()
                .unwrap_or(0.);
            if x != 0. {
                *value = x;
            }
        }
        if id == "ld" && params.bump_ld {
            bonus[1] += d.top_pos_bonus["df_ld"];
        }
        if id == "rd" && params.bump_rd {
            bonus[1] += d.top_pos_bonus["df_rd"];
        }
        bonus
    } else {
        let mut bonus = [1.; 4];
        if options.repair && player.required("class_star")?.number()? < 2. && class == 1 {
            bonus[0] = 1.5;
        }
        bonus
    };
    let mut keeper_bonus = 0_f32;
    if params.use_top {
        let top = top.ok_or("Missing native top-footballer/opponent evaluation")?;
        if !top.goalkeeper_threat.is_finite() || top.priority_role.is_some_and(|v| v > 3) {
            return Err("Invalid native top-footballer evaluation".into());
        }
        if top.footballer_is_top {
            bonus[class] += d.top_bonus;
            if class == 0 && top.goalkeeper_threat != 0. {
                keeper_bonus = d.top_bonus_gk + d.top_bonus_gk_rate * top.goalkeeper_threat;
            }
        }
        if let Some(role @ (2 | 3)) = top.priority_role {
            bonus[role as usize] += d.top_threat_bonus;
        }
    }
    bonus[1] += head_bonus;
    let trial = player
        .member("trial")
        .map(Value::number)
        .transpose()?
        .unwrap_or(0.);
    if trial > 0. && trial < 7. {
        let definition = &d.trial_bonus[(trial - 1.) as usize];
        let multiplier = definition.v0 + rng.float(definition.v1 - definition.v0, raw);
        for value in &mut bonus {
            *value *= multiplier;
        }
    }
    let mut attributes = [0_f32; 4];
    let mut weight = [0_f32; 4];
    for role in 0..4 {
        attributes[role] = player.attribute(role)? / 100.;
        weight[role] = (d.cross_weight[class][role] * params.class_weight[role]) * bonus[role];
    }
    let mut score = [0_f32; 4];
    for (role, index) in [2, 2, 1, 0].into_iter().enumerate() {
        score[role] = (attributes[index] * weight[role]) * f;
    }
    if keeper_bonus != 0. {
        score[0] = keeper_bonus * f;
    }
    if selected.as_deref() == Some("dm") {
        score[2] = (attributes[2] * weight[2]) * f;
    }
    if matches!(selected.as_deref(), Some("lf" | "rf")) {
        score[3] = (((attributes[0] + attributes[3]) * 0.5) * weight[3]) * f;
    }
    if !f.is_finite() || score.iter().any(|v| !v.is_finite()) {
        return Err("Invalid native formation score".into());
    }
    Ok(PlayerScore { score, flag: f })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(fields: Vec<(&str, Value)>) -> Value {
        Value::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
    fn player(class: usize, selected: Option<&str>) -> Value {
        let mut fields = vec![
            ("class", Value::Number(class as f64)),
            ("class_star", Value::Number(1.)),
            ("energy", Value::Number(100.)),
            ("age", Value::Number(18.)),
            ("param", Value::Vector(vec![100.; 4])),
            ("skill", object(vec![("", Value::Null), ("", Value::Null)])),
        ];
        if let Some(id) = selected {
            fields.push(("class2", object(vec![("a", Value::Text(id.into()))])));
        }
        object(fields)
    }
    fn set(player: &mut Value, key: &str, value: Value) {
        let Value::Object(v) = player else { panic!() };
        if let Some((_, old)) = v.iter_mut().find(|(k, _)| k == key) {
            *old = value;
        } else {
            v.push((key.into(), value));
        }
    }
    fn skill(id: &str, rank: f64) -> Value {
        object(vec![
            ("id", Value::Text(id.into())),
            ("level", Value::Number(rank)),
        ])
    }
    fn rng() -> Generator {
        Generator {
            seed: 1,
            index: 0,
            cursor: 0,
            words: vec![0; 624],
        }
    }
    fn score(player: &Value, parameters: &ScoreParameters, options: ScoreOptions) -> PlayerScore {
        evaluate(player, parameters, options, None, &mut rng(), &mut vec![]).unwrap()
    }
    #[test]
    fn basic_defender_repair_and_learned_class_use_distinct_cross_role_weights() {
        let p = ScoreParameters::default();
        let options = ScoreOptions {
            repair: true,
            ..Default::default()
        };
        assert_eq!(
            score(&player(1, None), &p, options).score,
            [2.25, 1.5, 1., 0.5]
        );
        assert_eq!(
            score(&player(1, Some("cd")), &p, options).score,
            [0.75, 1.5, 0.5, 0.25]
        );
        assert_eq!(
            score(&player(1, Some("df")), &p, options).score,
            [0.75, 0.75, 0.5, 0.25],
            "universal class has no specialist position-bonus entries"
        );
    }
    #[test]
    fn fatigue_overrides_junior_factor_before_tournament_and_talent_additions() {
        let mut p = player(1, None);
        set(&mut p, "energy", Value::Number(44.));
        set(
            &mut p,
            "tour_team_bonus",
            object(vec![
                ("best", Value::Number(1.)),
                ("unknown", Value::Number(99.)),
            ]),
        );
        let result = score(
            &p,
            &ScoreParameters::default(),
            ScoreOptions {
                ban: true,
                repair: true,
                junior_preset: true,
            },
        );
        assert_eq!(result.flag, 2.);
        assert_eq!(result.score, [4.5, 3., 2., 1.]);
        set(&mut p, "energy", Value::Number(45.));
        assert!(
            score(
                &p,
                &ScoreParameters::default(),
                ScoreOptions {
                    ban: true,
                    junior_preset: true,
                    ..Default::default()
                }
            )
            .flag
                > 3.
        );
        let mut p = player(2, None);
        set(
            &mut p,
            "skill",
            object(vec![
                ("", skill("skill_far_pass", 1.)),
                ("", skill("skill_reaction", 3.)),
            ]),
        );
        assert_eq!(
            score(&p, &ScoreParameters::default(), ScoreOptions::default())
                .flag
                .to_bits(),
            0x400ccccc,
            "two ordered f32 additions differ from a single rounded2.2"
        );
    }
    #[test]
    fn injured_trial_player_still_consumes_one_primary_random_word() {
        let mut p = player(1, None);
        set(&mut p, "trauma_recover", Value::Number(9.));
        set(&mut p, "trial", Value::Number(1.));
        let mut generator = rng();
        let mut raw = vec![];
        let result = evaluate(
            &p,
            &ScoreParameters::default(),
            ScoreOptions {
                ban: true,
                ..Default::default()
            },
            None,
            &mut generator,
            &mut raw,
        )
        .unwrap();
        assert_eq!(result.flag, 0.);
        assert_eq!(result.score, [0.; 4]);
        assert_eq!(raw, vec![0]);
        assert_eq!(generator.index, 1);
        set(&mut p, "trial", Value::Number(7.));
        evaluate(
            &p,
            &ScoreParameters::default(),
            ScoreOptions {
                ban: true,
                ..Default::default()
            },
            None,
            &mut generator,
            &mut raw,
        )
        .unwrap();
        assert_eq!(generator.index, 1, "seventh trial match does not draw");
    }
    #[test]
    fn dm_uses_defence_winger_averages_accuracy_control_and_head_bonus_works_in_second_slot() {
        let mut dm = player(2, Some("dm"));
        set(&mut dm, "param", Value::Vector(vec![100., 10., 200., 300.]));
        assert_eq!(
            score(&dm, &ScoreParameters::default(), ScoreOptions::default()).score[2],
            3.
        );
        let mut wing = player(3, Some("lf"));
        set(
            &mut wing,
            "param",
            Value::Vector(vec![100., 10., 200., 300.]),
        );
        assert_eq!(
            score(&wing, &ScoreParameters::default(), ScoreOptions::default()).score[3],
            3.
        );
        let mut defender = player(1, Some("ld"));
        set(
            &mut defender,
            "skill",
            object(vec![("", Value::Null), ("", skill("skill_head_play", 0.))]),
        );
        let parameters = ScoreParameters {
            bump_ld: true,
            bump_head_play: true,
            ..Default::default()
        };
        assert_eq!(
            score(&defender, &parameters, ScoreOptions::default()).score[1],
            4.5
        );
    }
    #[test]
    fn top_goalkeeper_override_bypasses_trial_weights_and_priority_does_not_require_top_row() {
        let mut p = player(0, None);
        set(&mut p, "trial", Value::Number(2.));
        let parameters = ScoreParameters {
            use_top: true,
            ..Default::default()
        };
        let mut generator = rng();
        let mut raw = vec![];
        let result = evaluate(
            &p,
            &parameters,
            ScoreOptions::default(),
            Some(TopEvaluation {
                footballer_is_top: true,
                goalkeeper_threat: 2.,
                priority_role: None,
            }),
            &mut generator,
            &mut raw,
        )
        .unwrap();
        assert_eq!(result.score[0], 12.);
        assert_eq!(raw.len(), 1);
        let result = evaluate(
            &player(0, None),
            &parameters,
            ScoreOptions::default(),
            Some(TopEvaluation {
                footballer_is_top: false,
                goalkeeper_threat: 0.,
                priority_role: Some(2),
            }),
            &mut rng(),
            &mut vec![],
        )
        .unwrap();
        assert_eq!(result.score[2], 0.6);
        assert!(evaluate(
            &p,
            &parameters,
            ScoreOptions::default(),
            None,
            &mut rng(),
            &mut vec![]
        )
        .is_err());
    }
    #[test]
    fn invalid_score_after_trial_draw_rolls_back_generator_and_raw_log() {
        let mut p = player(1, None);
        set(&mut p, "trial", Value::Number(1.));
        set(&mut p, "param", Value::Vector(vec![f32::NAN; 4]));
        let mut generator = rng();
        let before = serde_json::to_value(&generator).unwrap();
        let mut raw = vec![99];
        assert!(evaluate(
            &p,
            &ScoreParameters::default(),
            ScoreOptions::default(),
            None,
            &mut generator,
            &mut raw
        )
        .is_err());
        assert_eq!(serde_json::to_value(&generator).unwrap(), before);
        assert_eq!(raw, vec![99]);
    }
}
