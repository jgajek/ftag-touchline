//! Native createSkillPlan draw: three weighted choices without replacement.
//! Local draws never advance a running game's or a campaign's generator.
use crate::format::{Save, Value};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Option {
    pub id: String,
    pub months: f32,
}

pub fn read(s: &Save, id: u32) -> Vec<Option> {
    let Ok(plan) = s.field(id, "skillPlan").and_then(|n| s.follow(n)) else {
        return vec![];
    };
    let Ok(Value::Map(values, keys)) = s.value(plan) else {
        return vec![];
    };
    values
        .iter()
        .zip(keys)
        .filter_map(|(n, key)| {
            s.number(*n).ok().map(|months| Option {
                id: key.clone(),
                months,
            })
        })
        .collect()
}

pub fn draw(seed: u32, category: &str, learned: &[String]) -> Vec<Option> {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../data/skill-plan.json")).unwrap();
    let weights = data["skill_plan_rules"].as_object().unwrap();
    // serde_json maps sort keys; keep the installed table's native definition order.
    let order = [
        "skill_far_pass",
        "skill_pass_forward",
        "skill_kick_forward",
        "skill_corner_maple",
        "skill_roll_up",
        "skill_cannon_kick",
        "skill_avoid_trick",
        "skill_intercept",
        "skill_reaction",
        "skill_out_gk",
        "skill_strong_gk",
        "skill_head_play",
        "skill_throw_in",
    ];
    let mut words = vec![seed.max(1)];
    for i in 1..624 {
        words.push(words[i - 1].wrapping_mul(69069));
    }
    let mut rng = crate::draw_forecast::Generator {
        seed: seed.max(1),
        index: 0,
        cursor: 624,
        words,
    };
    let mut used: Vec<&str> = vec![];
    let mut result = vec![];
    for range in data["skill_plan"].as_array().unwrap() {
        let min = range["min"].as_f64().unwrap() as u32;
        let max = range["max"].as_f64().unwrap() as u32;
        let months = min + ((rng.next() as u64 * (max - min + 1) as u64) >> 32) as u32;
        let next = learned
            .get(result.len())
            .filter(|id| weights.contains_key(id.as_str()));
        let id = if let Some(id) = next {
            id.clone()
        } else {
            let chances: Vec<f32> = order
                .iter()
                .map(|id| weights[*id][category].as_f64().unwrap_or(0.) as f32)
                .collect();
            let excluded: Vec<bool> = order.iter().map(|id| used.contains(id)).collect();
            let total = chances
                .iter()
                .zip(&excluded)
                .filter(|(_, used)| !**used)
                .fold(0_f32, |sum, (w, _)| sum + w);
            if total <= 0. {
                break;
            }
            let r = rng.float(total, &mut vec![]);
            let selected = weighted_index(&chances, &excluded, r);
            order[selected].to_string()
        };
        used.push(order.iter().copied().find(|v| *v == id).unwrap());
        result.push(Option {
            id,
            months: months as f32,
        });
    }
    result
}

/// createSkillPlan initializes x=0, then replaces it only while v > r0.
/// Keep strict float boundaries and the native zero-draw default, including
/// its edge case when index zero was already used.
fn weighted_index(weights: &[f32], used: &[bool], draw: f32) -> usize {
    let mut selected = 0;
    let mut cumulative = 0_f32;
    for (i, weight) in weights.iter().enumerate() {
        if used[i] {
            continue;
        }
        if draw > cumulative {
            selected = i;
        }
        cumulative += weight;
    }
    selected
}

/// init_team.skillLearnCost followed by msg_skillshop.dialog_ok.
pub fn training_days(
    plan: &[Option],
    skill: &str,
    level: u8,
    giftedness: u8,
    time_rank: u8,
) -> crate::format::Result<f32> {
    let index = plan
        .iter()
        .position(|p| p.id == skill)
        .ok_or("Choose a talent from the native draw")?;
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../data/skill-plan.json")).unwrap();
    let rule = data["skill_plan"]
        .get(index)
        .ok_or("Unsupported native skill draw position")?;
    if level > 2 || giftedness > 5 || time_rank > 2 {
        return Err("Invalid native talent training rank".into());
    }
    let mut months = plan[index].months;
    if level > 0 {
        months += rule["upgrade"].as_f64().unwrap() as f32 * level as f32;
        months += rule[format!("g{giftedness}")].as_f64().unwrap() as f32;
    }
    months = (months * (1. + [0., -0.3f32, -0.7f32][time_rank as usize])).ceil();
    Ok(((365f32 / 12.) * months).round())
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_talent_weight_boundaries_select_the_previous_interval() {
        let w = [0.6_f32, 0.7, 1.];
        let used = [false; 3];
        assert_eq!(super::weighted_index(&w, &used, 0.), 0);
        assert_eq!(super::weighted_index(&w, &used, w[0]), 0);
        assert_eq!(
            super::weighted_index(&w, &used, f32::from_bits(w[0].to_bits() + 1)),
            1
        );
        assert_eq!(super::weighted_index(&w, &used, w[0] + w[1]), 1);
        assert_eq!(super::weighted_index(&w, &[true, false, false], 0.), 0);
        assert_eq!(super::weighted_index(&w, &[true, false, false], 0.1), 1);
    }
    #[test]
    fn initial_draw_training_and_upgrade_duration() {
        let plan = vec![super::Option {
            id: "skill_head_play".into(),
            months: 12.,
        }];
        // A new talent has no giftedness discount; that applies to upgrades.
        assert_eq!(
            super::training_days(&plan, "skill_head_play", 0, 5, 0).unwrap(),
            365.
        );
        assert_eq!(
            super::training_days(&plan, "skill_head_play", 1, 5, 0).unwrap(),
            548.
        );
        assert_eq!(
            super::training_days(&plan, "skill_head_play", 0, 5, 1).unwrap(),
            274.
        );
        assert!(super::training_days(&plan, "skill_roll_up", 0, 0, 0).is_err());
    }
    #[test]
    fn legal_weighted_draw_is_stable_and_distinct() {
        for category in ["gk", "df", "mf", "fw"] {
            for seed in 1..100 {
                let plan = super::draw(seed, category, &[]);
                assert_eq!(plan.len(), 3);
                assert_eq!(
                    serde_json::to_string(&plan).unwrap(),
                    serde_json::to_string(&super::draw(seed, category, &[])).unwrap()
                );
                let ids: std::collections::BTreeSet<_> = plan.iter().map(|p| &p.id).collect();
                assert_eq!(ids.len(), 3);
                if category == "gk" {
                    assert!(plan.iter().all(|p| [
                        "skill_far_pass",
                        "skill_reaction",
                        "skill_out_gk",
                        "skill_strong_gk"
                    ]
                    .contains(&p.id.as_str())));
                }
            }
        }
    }
}
