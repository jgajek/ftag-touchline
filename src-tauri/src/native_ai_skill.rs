//! Installed ai/ai_action chance_skill/chance_skill_counter/skill_merge_chance
//! and reaction.local_modify_skill(v=0,gather=0). These are the opponent's
//! deterministic probability estimates, separate from seeded skill execution.
use crate::{
    format::Result,
    native_ai_map::{position, Map},
    roster::Value,
};
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/native-ai-skills.json"))
            .expect("installed native AI skill definitions")
    })
}
pub(crate) fn parameters(short: &str) -> Result<&'static serde_json::Value> {
    rules()["skill_parameters"]
        .get(short)
        .ok_or("Unknown native AI skill definition".into())
}
fn scalar(values: &Value, key: &str) -> Result<f32> {
    values.required(key)?.number()
}
fn rows(value: &Value) -> Result<&[(String, Value)]> {
    match value {
        Value::Object(v) | Value::Table(v) => Ok(v),
        _ => Err("Invalid native AI skill patch list".into()),
    }
}
fn player(map: &Map, index: usize) -> Result<&Value> {
    Ok(&map
        .players
        .get(index)
        .ok_or("Missing native AI skill player")?
        .values)
}
fn level(value: f32) -> Result<usize> {
    if value >= 0. && value <= 64. && value.fract() == 0. {
        Ok(value as usize)
    } else {
        Err("Invalid native AI skill/talent level".into())
    }
}
fn skill_levels(map: &Map, p0: usize, p1: usize, skill: &str) -> Result<(usize, usize)> {
    if !rules()["skills"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s.as_str() == Some(skill))
    {
        return Err("Unknown native AI skill short key".into());
    }
    let attacker = player(map, p0)?;
    let defender = player(map, p1)?;
    let active = level(scalar(attacker.required("skill")?, skill)?)?;
    let defensive = match rules()["counters"][skill].as_str() {
        Some(key) => level(scalar(defender.required("talent")?, key)?)?,
        None => 0,
    };
    Ok((active, defensive))
}
pub(crate) fn potential(values: &Value, initial: bool) -> Result<f32> {
    let max = scalar(values, "max_energy")?;
    if max <= 0. {
        return Err("Invalid native AI maximum skill energy".into());
    }
    let v = crate::native_math::round(
        ((scalar(values, "potential")? * scalar(values, "energy")?) / max)
            + scalar(
                values,
                if initial {
                    "action_skill_init"
                } else {
                    "action_skill"
                },
            )?,
    )
    .max(1.);
    if !v.is_finite() {
        return Err("Invalid native AI skill potential".into());
    }
    Ok(v)
}
#[derive(Clone)]
pub struct LocalContext {
    pub genius_factor: f32,
    /// Native global team.ball references are fixed during this probability trace.
    pub ball: [Option<usize>; 2],
    pub pressing: [Vec<usize>; 2],
    pub wall: [Option<[i32; 2]>; 2],
}
impl LocalContext {
    pub fn from_match(
        map: &Map,
        captured: &crate::discipline::Captured,
        genius_factor: f32,
    ) -> Result<Self> {
        let mut ball = [None; 2];
        let mut pressing: [Vec<usize>; 2] = Default::default();
        let mut wall = [None; 2];
        let index = |id| {
            map.players
                .iter()
                .position(|p| p.field_id == id)
                .ok_or_else(|| format!("Missing native AI skill slot {id}"))
        };
        for team in 0..2 {
            let slot = captured.restarts[team].ball_slot;
            if !(-1..=10).contains(&slot) {
                return Err("Invalid native AI skill ball slot".into());
            }
            if slot >= 0 {
                ball[team] = Some(index(team as u32 * 100 + slot as u32 + 1)?);
            }
            for record in captured.restarts[team]
                .pressing
                .as_ref()
                .ok_or("Native AI pressing state was not captured")?
            {
                if let Some(id) = record.source {
                    pressing[team].push(index(id)?);
                }
            }
            wall[team] = captured.wall_members[team].first().map(|w| w.position);
        }
        let result = Self {
            genius_factor,
            ball,
            pressing,
            wall,
        };
        result.validate(map)?;
        Ok(result)
    }
    pub(crate) fn validate(&self, map: &Map) -> Result<()> {
        if !self.genius_factor.is_finite() || self.genius_factor < 0. {
            return Err("Invalid native AI local skill context".into());
        }
        for team in 0..2 {
            if self.ball[team]
                .into_iter()
                .chain(self.pressing[team].iter().copied())
                .any(|i| {
                    map.players
                        .get(i)
                        .is_none_or(|p| p.field_id / 100 != team as u32)
                })
            {
                return Err("Invalid native AI pressing/ball identity".into());
            }
        }
        Ok(())
    }
}
/// get_luck returns immediately at trace age zero, or from the FIRST luck patch
/// at later ages. It does not consume RNG or mutate luck counters.
pub fn luck(map: &Map, man: usize, age: f32) -> Result<bool> {
    if !age.is_finite() {
        return Err("Invalid native AI skill trace age".into());
    }
    let values = player(map, man)?;
    if scalar(values, "luck_bonus")? == 0. {
        return Ok(false);
    }
    if age == 0. {
        return Ok(true);
    }
    for (_, patch) in rows(values.required("patch")?)? {
        if patch.member("id").and_then(Value::text) == Some("luck") {
            return Ok(scalar(patch, "action_age")? > age);
        }
    }
    Ok(false)
}
/// Local automatic fullback damping. An empty mask has native false truthiness:
/// it is neither consulted nor appended; a nonempty mask shares object identity
/// exclusions across both sides of a duel and subsequent linked contests.
pub fn local_modify(
    map: &Map,
    target: usize,
    other_position: [i32; 2],
    value: f32,
    context: &LocalContext,
    mask: &mut Vec<usize>,
) -> Result<f32> {
    if !value.is_finite() {
        return Err("Invalid native AI local skill value".into());
    }
    if value <= 1. {
        return Ok(value);
    }
    context.validate(map)?;
    if mask.iter().any(|i| *i >= map.players.len()) {
        return Err("Invalid native AI pressing mask".into());
    }
    let target_values = player(map, target)?;
    let team = map.players[target].field_id / 100;
    let at = position(target_values)?;
    let other_team = 1 - team as usize;
    let mut damp = 0.;
    for (i, man) in map.players.iter().enumerate() {
        if man.field_id / 100 == team || context.ball[other_team] == Some(i) {
            continue;
        }
        let double = context.pressing[other_team].contains(&i);
        if !man.values.required("on")?.truthy() && !double {
            continue;
        }
        let p = position(&man.values)?;
        if p == other_position
            || (!mask.is_empty() && mask.contains(&i))
            || Some(p) == context.wall[other_team]
            || (at[0] - p[0]).abs().max((at[1] - p[1]).abs()) > 1
        {
            continue;
        }
        let class = man
            .values
            .required("class")?
            .text()
            .ok_or("Invalid native AI presser class")?;
        if !matches!(class, "rd" | "ld")
            || !crate::match_attributes::class_zone(class, (man.field_id / 100) as u8, p)
        {
            continue;
        }
        let coefficient = rules()["fullback"][if double { "damp_skill2" } else { "damp_skill" }]
            .as_f64()
            .unwrap() as f32;
        let mut one = coefficient * context.genius_factor;
        if !double {
            one += (potential(&man.values, false)? / 2.).floor();
        }
        if one != 0. {
            if !mask.is_empty() {
                mask.push(i);
            }
            damp += one;
        }
    }
    Ok(if value - damp <= 1. { 1. } else { value - damp })
}
#[derive(Clone, Copy, Debug)]
pub struct Estimate {
    pub chance: f32,
    pub bonus: f32,
}
#[derive(Clone, Debug)]
pub struct CounterEstimate {
    pub chance: Vec<f32>,
    pub bonus: f32,
}
fn modify_duel(
    map: &Map,
    p0: usize,
    p1: usize,
    mut v0: f32,
    mut v1: f32,
    context: Option<&LocalContext>,
    mask: &mut Vec<usize>,
) -> Result<(f32, f32)> {
    if let Some(context) = context {
        v0 = local_modify(map, p0, position(player(map, p1)?)?, v0, context, mask)?;
        v1 = local_modify(map, p1, position(player(map, p0)?)?, v1, context, mask)?;
    }
    if !v0.is_finite() || !v1.is_finite() {
        return Err("Invalid native AI modified skill potential".into());
    }
    Ok((v0, v1))
}
pub fn chance(
    map: &Map,
    p0: usize,
    p1: usize,
    skill: &str,
    age: f32,
    context: Option<&LocalContext>,
    mask: &mut Vec<usize>,
) -> Result<Estimate> {
    let (level, talent) = skill_levels(map, p0, p1, skill)?;
    let (v0, v1) = modify_duel(
        map,
        p0,
        p1,
        potential(player(map, p0)?, true)?,
        potential(player(map, p1)?, false)?,
        context,
        mask,
    )?;
    let r0 = (v0 + 1.) / (v0 + v1);
    let mut result = 0.;
    for _ in 0..level.saturating_sub(talent) {
        result = (result + r0) - (result * r0);
    }
    let f1 = f32::from(luck(map, p1, age)?) - scalar(player(map, p1)?, "weak_skill")?;
    if f1 < 0. {
        result = 1.;
    }
    if f1 > 0. {
        result = -1.;
    }
    Ok(Estimate {
        chance: result,
        bonus: 1.,
    })
}
/// The counter variant deliberately uses ten, not player potential, and leaves
/// the passive defender potential unrounded. Native chance vectors retain the
/// ORIGINAL active level while only remaining attempts fill their leading cells.
pub fn chance_counter(
    map: &Map,
    p0: usize,
    p1: usize,
    skill: &str,
    counter: &mut f32,
    age: f32,
    context: Option<&LocalContext>,
    mask: &mut Vec<usize>,
) -> Result<CounterEstimate> {
    if !counter.is_finite() || *counter < 0. {
        return Err("Invalid native AI skill counter".into());
    }
    let (level, talent) = skill_levels(map, p0, p1, skill)?;
    let remaining = ((level as f32 - *counter).max(0.) - talent as f32).max(0.);
    let attacker = player(map, p0)?;
    let defender = player(map, p1)?;
    let max = scalar(attacker, "max_energy")?;
    if max <= 0. {
        return Err("Invalid native AI counter skill energy".into());
    }
    let v0 = crate::native_math::round(
        ((10. * scalar(attacker, "energy")?) / max) + scalar(attacker, "action_skill_init")?,
    )
    .max(1.);
    let v1 = (10. + scalar(defender, "action_skill")?).max(1.);
    let (v0, v1) = modify_duel(map, p0, p1, v0, v1, context, mask)?;
    let r0 = (v0 + 1.) / (v0 + v1);
    let mut chance = vec![0.; level];
    let mut r = 0.;
    for cell in chance.iter_mut().take(remaining as usize) {
        r = (r + r0) - (r * r0);
        *cell = r;
    }
    let f1 = f32::from(luck(map, p1, age)?) - scalar(defender, "weak_skill")?;
    if f1 < 0. {
        chance.fill(1.);
    }
    if f1 > 0. {
        chance.fill(0.);
    }
    let next = (*counter + talent as f32) + f32::from(f1 >= 0.);
    if !next.is_finite() {
        return Err("Native AI skill counter overflow".into());
    }
    if f1 == 0. && remaining == 0. {
        chance.fill(0.);
    }
    *counter = next;
    Ok(CounterEstimate { chance, bonus: 1. })
}
/// Elementwise products followed by max, not a product of each contest's max.
/// Zero-length vectors have no usable native skill level and are rejected until
/// the installed builtin's empty-vector behavior has been verified.
pub fn merge_chance(initial: f32, list: &[Vec<f32>]) -> Result<f32> {
    if !initial.is_finite() {
        return Err("Invalid native AI initial skill chance".into());
    }
    let Some(first) = list.first() else {
        return Ok(initial);
    };
    if first.is_empty()
        || list
            .iter()
            .any(|v| v.len() != first.len() || v.iter().any(|v| !v.is_finite()))
    {
        return Err("Unsupported empty or inconsistent native AI skill chance vectors".into());
    }
    let mut merged = first.clone();
    for next in &list[1..] {
        for (value, factor) in merged.iter_mut().zip(next) {
            *value *= factor;
        }
    }
    Ok(initial * merged.into_iter().reduce(f32::max).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_map::Man;
    fn man(team: u8, slot: usize, p: [i32; 2], class: &str, potential: f32) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text(class.into())).unwrap();
        values.put("energy", Value::Number(100.)).unwrap();
        values
            .put("potential", Value::Number(potential as f64))
            .unwrap();
        for key in ["prec", "pass", "atak", "cont"] {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
        }
        for (kind, short, _) in crate::field_player::ability_catalog() {
            values
                .member_mut(kind)
                .unwrap()
                .put(short, Value::Number(0.))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    fn map() -> Map {
        let mut a = man(0, 0, [5, 3], "cm", 20.);
        a.values
            .member_mut("skill")
            .unwrap()
            .put("cnk", Value::Number(3.))
            .unwrap();
        let mut d = man(1, 0, [8, 3], "gk", 5.);
        d.values
            .member_mut("talent")
            .unwrap()
            .put("strong_gk", Value::Number(1.))
            .unwrap();
        Map::new(vec![a, d], 0).unwrap()
    }
    #[test]
    fn ordinary_estimate_uses_potential_and_repeated_attempts_without_mutating_players() {
        let map = map();
        let before = serde_json::to_value(&map).unwrap();
        let r = chance(&map, 0, 1, "cnk", 0., None, &mut vec![]).unwrap();
        let one = 21f32 / 25.;
        assert_eq!(r.chance, (one + one) - (one * one));
        assert_eq!(r.bonus, 1.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn counter_vectors_use_ten_and_keep_unused_original_level_cells() {
        let map = map();
        let mut counter = 0.;
        let r = chance_counter(&map, 0, 1, "cnk", &mut counter, 0., None, &mut vec![]).unwrap();
        let one = 11f32 / 20.;
        assert_eq!(r.chance, [one, (one + one) - (one * one), 0.]);
        assert_eq!(counter, 2.);
        let r = chance_counter(&map, 0, 1, "cnk", &mut counter, 0., None, &mut vec![]).unwrap();
        assert_eq!(r.chance, [0., 0., 0.]);
        assert_eq!(counter, 4.);
    }
    #[test]
    fn passive_counter_potential_is_not_rounded_or_scaled_by_energy() {
        let mut map = map();
        map.players[1]
            .values
            .put("potential", Value::Number(10000.))
            .unwrap();
        map.players[1]
            .values
            .put("energy", Value::Number(0.))
            .unwrap();
        map.players[1]
            .values
            .put("action_skill", Value::Number(0.25))
            .unwrap();
        let r = chance_counter(&map, 0, 1, "cnk", &mut 0., 0., None, &mut vec![]).unwrap();
        assert_eq!(r.chance[0], 11f32 / 20.25);
    }
    #[test]
    fn luck_and_weakness_apply_after_attempt_estimation_at_native_expiry_boundary() {
        let mut map = map();
        map.players[1]
            .values
            .put("luck_bonus", Value::Number(1.))
            .unwrap();
        map.players[1]
            .values
            .put(
                "patch",
                Value::Object(vec![(
                    String::new(),
                    Value::Object(vec![
                        ("id".into(), Value::Text("luck".into())),
                        ("action_age".into(), Value::Number(2.)),
                    ]),
                )]),
            )
            .unwrap();
        assert_eq!(
            chance(&map, 0, 1, "cnk", 0., None, &mut vec![])
                .unwrap()
                .chance,
            -1.
        );
        assert_eq!(
            chance(&map, 0, 1, "cnk", 1., None, &mut vec![])
                .unwrap()
                .chance,
            -1.
        );
        assert!(
            chance(&map, 0, 1, "cnk", 2., None, &mut vec![])
                .unwrap()
                .chance
                > 0.
        );
        map.players[1]
            .values
            .put("weak_skill", Value::Number(1.))
            .unwrap();
        assert!(
            chance(&map, 0, 1, "cnk", 0., None, &mut vec![])
                .unwrap()
                .chance
                > 0.
        );
        assert_eq!(
            chance(&map, 0, 1, "cnk", 2., None, &mut vec![])
                .unwrap()
                .chance,
            1.
        );
        let mut counter = 0.;
        let r = chance_counter(&map, 0, 1, "cnk", &mut counter, 2., None, &mut vec![]).unwrap();
        assert_eq!(r.chance, [1., 1., 1.]);
        assert_eq!(counter, 1., "weakness skips the additional attempt cost");
    }
    #[test]
    fn local_fullback_damping_distinguishes_manual_pressing_and_nonempty_identity_masks() {
        let mut map = Map::new(
            vec![
                man(0, 0, [5, 0], "cm", 20.),
                man(1, 0, [6, 1], "df", 5.),
                man(1, 1, [6, 0], "rd", 10.),
            ],
            0,
        )
        .unwrap();
        let mut context = LocalContext {
            genius_factor: 3.,
            ball: [None, None],
            pressing: Default::default(),
            wall: [None, None],
        };
        let mut empty = vec![];
        assert_eq!(
            local_modify(&map, 0, [6, 1], 20., &context, &mut empty).unwrap(),
            12.
        );
        assert!(empty.is_empty());
        let mut mask = vec![0];
        assert_eq!(
            local_modify(&map, 0, [6, 1], 20., &context, &mut mask).unwrap(),
            12.
        );
        assert_eq!(mask, [0, 2]);
        assert_eq!(
            local_modify(&map, 0, [6, 1], 20., &context, &mut mask).unwrap(),
            20.
        );
        map.players[2].values.put("on", Value::Number(0.)).unwrap();
        assert_eq!(
            local_modify(&map, 0, [6, 1], 20., &context, &mut vec![]).unwrap(),
            20.
        );
        context.pressing[1] = vec![2];
        assert_eq!(
            local_modify(&map, 0, [6, 1], 20., &context, &mut vec![]).unwrap(),
            17.
        );
        context.ball[1] = Some(2);
        assert_eq!(
            local_modify(&map, 0, [6, 1], 20., &context, &mut vec![]).unwrap(),
            20.
        );
        context.ball[1] = None;
        context.wall[1] = Some([6, 0]);
        assert_eq!(
            local_modify(&map, 0, [6, 1], 20., &context, &mut vec![]).unwrap(),
            20.
        );
    }
    #[test]
    fn merging_multiplies_corresponding_attempt_cells_before_taking_maximum() {
        assert_eq!(
            merge_chance(0.5, &[vec![0.8, 0.2], vec![0.2, 0.8]]).unwrap(),
            0.5 * (0.8f32 * 0.2)
        );
        assert_eq!(merge_chance(0.75, &[]).unwrap(), 0.75);
        assert!(merge_chance(1., &[vec![]]).is_err());
        assert!(merge_chance(1., &[vec![0.5], vec![0.5, 0.6]]).is_err());
    }
}
