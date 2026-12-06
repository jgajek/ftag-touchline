//! Native lofted/throw/layoff pass join and probability-trace callbacks.
//! These estimates do not consume RNG or execute seeded game actions.
use crate::{
    format::Result,
    native_ai_flight as flight,
    native_ai_map::{attributes, position, Map, Move},
    native_ai_skill as skill,
    roster::Value,
};
fn rules() -> &'static serde_json::Value {
    static DATA: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/native-ai-passes.json"))
            .expect("native pass definitions")
    })
}
fn number(v: &Value, key: &str) -> Result<f32> {
    v.required(key)?.number()
}
fn valid(p: [i32; 2]) -> bool {
    (0..12).contains(&p[0]) && (0..7).contains(&p[1])
}
fn range(p: [i32; 2], q: [i32; 2]) -> i32 {
    (p[0] - q[0]).abs().max((p[1] - q[1]).abs())
}
fn aim(map: &Map, actor: usize, distance: i32) -> Result<f32> {
    let v = &map
        .players
        .get(actor)
        .ok_or("Missing native aerial passer")?
        .values;
    let plus = v
        .required("nation_skill")?
        .member("nice_lofted_pass")
        .is_some_and(Value::truthy);
    rules()["lofted_pass"][if plus { "aim_plus" } else { "aim" }]
        .as_array()
        .unwrap()
        .get(
            (distance
                - rules()["actions"]["action_lofted_pass"]["min_range"]
                    .as_f64()
                    .unwrap() as i32) as usize,
        )
        .and_then(serde_json::Value::as_f64)
        .map(|v| v as f32)
        .ok_or("Native lofted pass distance outside aim table".into())
}
fn pass_potential(map: &Map, actor: usize) -> Result<f32> {
    Ok(crate::native_math::round(
        attributes(
            &map.players
                .get(actor)
                .ok_or("Missing native aerial passer")?
                .values,
        )?[1]
            * 100.,
    )
    .max(1.))
}
#[derive(Clone, Copy, Debug)]
pub struct Aerial {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub chance: f32,
    /// Native base.bk for throw-ins. Ordinary lofted traces resolve item.p.
    pub thrower: Option<usize>,
}
pub fn join_lofted(
    map: &Map,
    actor: usize,
    target: [i32; 2],
    flight: &flight::Context,
) -> Result<Option<Aerial>> {
    flight::check_context(map, actor, flight)?;
    if !valid(target) {
        return Err("Invalid native lofted-pass target".into());
    }
    let p0 = position(&map.players[actor].values)?;
    let d = range(p0, target);
    let param = &rules()["actions"]["action_lofted_pass"];
    if d < param["min_range"].as_f64().unwrap() as i32
        || d > param["range"].as_f64().unwrap() as i32
    {
        return Ok(None);
    }
    let v0 = pass_potential(map, actor)?;
    let chance = ((v0 + 1.) / (v0 + aim(map, actor, d)?))
        * (1. - flight::cover_chance(map, actor, target, flight)?);
    Ok(Some(Aerial {
        p0,
        p1: target,
        chance,
        thrower: None,
    }))
}
pub fn join_throw(
    map: &Map,
    actor: usize,
    thrower: usize,
    target: [i32; 2],
) -> Result<Option<Aerial>> {
    if !valid(target) {
        return Err("Invalid native throw-in target".into());
    }
    let actor = map
        .players
        .get(actor)
        .ok_or("Missing native throw-in passer")?;
    if map
        .players
        .get(thrower)
        .is_none_or(|p| p.field_id / 100 != actor.field_id / 100)
    {
        return Err("Invalid native designated thrower".into());
    }
    let p0 = position(&actor.values)?;
    let r = 1. + number(actor.values.required("talent")?, "throw_in")?;
    Ok(((range(p0, target) as f32) <= r).then_some(Aerial {
        p0,
        p1: target,
        chance: 1.,
        thrower: Some(thrower),
    }))
}
fn header(map: &Map, actor: usize, keeper: bool, initial: bool, contest: &str) -> Result<f32> {
    let v = &map
        .players
        .get(actor)
        .ok_or("Missing native aerial contest player")?
        .values;
    header_values(v, keeper, initial, contest)
}
pub(crate) fn header_values(v: &Value, keeper: bool, initial: bool, contest: &str) -> Result<f32> {
    let max = number(v, "max_energy")?;
    if max <= 0. {
        return Err("Invalid native aerial maximum energy".into());
    }
    let potential = crate::native_math::round(
        ((number(v, "potential")? * number(v, "energy")?) / max)
            + number(
                v,
                if initial {
                    "action_skill_init"
                } else {
                    "action_skill"
                },
            )?,
    )
    .max(1.);
    let key = if keeper { "out_gk" } else { "head_play" };
    let p = &rules()[if keeper {
        "skill_out_gk"
    } else {
        "skill_head_play"
    }][contest];
    Ok(p["base"].as_f64().unwrap() as f32
        + (p["level"].as_f64().unwrap() as f32 * number(v.required("talent")?, key)?) * potential)
}
fn protected_keeper(map: &Map, actor: usize) -> Result<bool> {
    let man = &map.players[actor];
    let v = &man.values;
    if v.required("role")?.text() != Some("gk") {
        return Ok(false);
    }
    let p = position(v)?;
    let goal = if man.field_id / 100 == 0 { 0 } else { 11 };
    Ok(p == [goal, 3] || p[0] == if goal == 0 { 1 } else { 10 } && (2..=4).contains(&p[1]))
}
/// action/lofted_pass.trace_lofted_pass. Only the penultimate route cell can
/// intercept; the receiving contest is one square farther toward the goal.
pub fn trace_aerial(map: &Map, c: Aerial, flight: &flight::Context) -> Result<f32> {
    if !c.chance.is_finite() || !valid(c.p1) {
        return Err("Invalid native aerial trace".into());
    }
    let throwing = c.thrower.is_some();
    if throwing && range(c.p0, c.p1) == 0 {
        return Ok(c.chance);
    }
    let actor = if let Some(i) = c.thrower {
        i
    } else {
        map.at(c.p0)
            .ok_or("Missing native lofted-pass trace actor")?
    };
    let man = map
        .players
        .get(actor)
        .ok_or("Missing native aerial trace player")?;
    let from = position(&man.values)?;
    let team = man.field_id / 100;
    let mut chance;
    let intercept_base;
    if throwing {
        chance = 1.;
        intercept_base = rules()["actions"]["action_throw_in"]["p0"]
            .as_f64()
            .unwrap() as f32;
    } else {
        intercept_base = aim(map, actor, range(from, c.p1))?;
        let v0 = pass_potential(map, actor)?;
        chance = (v0 + 1.) / (v0 + intercept_base);
    }
    let path = crate::movement::trace(from, c.p1);
    if path.len() > 1 {
        if let Some(other) = map
            .at(path[path.len() - 2])
            .filter(|i| map.players[*i].field_id / 100 != team)
        {
            let v2 = header(map, other, false, true, "intercept_lofted_pass")?;
            chance *= (intercept_base + 1.) / (intercept_base + v2);
        }
    }
    if let Some(receiver) = map.at(c.p1) {
        let front = [c.p1[0] + if team == 0 { 1 } else { -1 }, c.p1[1]];
        if crate::play_calculator::playable_point(front) {
            if let Some(other) = map
                .at(front)
                .filter(|i| map.players[*i].field_id / 100 != team)
            {
                let s0 = header(map, receiver, false, true, "struggle_lofted_pass")?;
                let keeper = protected_keeper(map, other)?;
                let s1 = header(map, other, keeper, !keeper, "struggle_lofted_pass")?;
                chance *= (s0 + 1.) / (s0 + s1);
            }
        }
    }
    if !throwing {
        chance *= 1. - flight::cover_chance(map, actor, c.p1, flight)?;
    }
    Ok(chance)
}
#[derive(Clone, Copy, Debug)]
pub struct Forward {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub p2: [i32; 2],
    pub chance: f32,
    pub bonus: f32,
}
pub fn join_forward(
    map: &Map,
    actor: usize,
    target: [i32; 2],
    receiver_at: [i32; 2],
    wall: Option<[i32; 2]>,
    age: f32,
    flight: &flight::Context,
    local: Option<&skill::LocalContext>,
) -> Result<Option<Forward>> {
    let team = flight::check_context(map, actor, flight)?;
    if !valid(target) {
        return Err("Invalid native layoff target".into());
    }
    if Some(target) == wall || map.at(target).is_some() {
        return Ok(None);
    }
    let from = position(&map.players[actor].values)?;
    let param = skill::parameters("pfw")?;
    if range(from, receiver_at) > param["range"].as_f64().unwrap() as i32 {
        return Ok(None);
    }
    let receiver = map
        .at(receiver_at)
        .filter(|i| map.players[*i].field_id / 100 == team)
        .ok_or("Missing native layoff receiver")?;
    let mut chance = 1. - flight::cover_chance(map, actor, receiver_at, flight)?;
    let mut mask = vec![receiver];
    let mut counter = 0.;
    let mut bonus = 0.;
    let mut chances = vec![];
    for p in crate::movement::trace(from, target) {
        if let Some(other) = map.at(p).filter(|i| map.players[*i].field_id / 100 != team) {
            let r = skill::chance_counter(
                map,
                actor,
                other,
                "pfw",
                &mut counter,
                age,
                local,
                &mut mask,
            )?;
            bonus = r.bonus;
            chances.push(r.chance);
        }
    }
    chance = skill::merge_chance(chance, &chances)?;
    chance *= crate::native_ai_movement::cd_capture_chance(map, receiver, target, &[])?;
    if chance < 0.2 && !flight.corner_kick {
        return Ok(None);
    }
    Ok(Some(Forward {
        p0: from,
        p1: target,
        p2: receiver_at,
        chance,
        bonus,
    }))
}
pub fn trace_forward(map: &mut Map, c: Forward) -> Result<f32> {
    if !valid(c.p1) || !c.chance.is_finite() {
        return Err("Invalid native layoff trace".into());
    }
    if map.at(c.p1).is_some() {
        return Ok(-1.);
    }
    let receiver = map.at(c.p2).ok_or("Missing native layoff trace receiver")?;
    map.queue(Move::new(
        receiver,
        position(&map.players[receiver].values)?,
        c.p1,
        true,
    ))?;
    Ok(c.chance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_movement_extra::tests::{context, man};
    #[test]
    fn lofted_preliminary_aim_and_trace_penultimate_interceptor_are_distinct() {
        let mut map = Map::new(
            vec![
                man(0, 0, [4, 3], "cm"),
                man(0, 1, [6, 3], "cm"),
                man(1, 0, [5, 3], "cm"),
            ],
            0,
        )
        .unwrap();
        let f = flight::Context::default();
        let c = join_lofted(&map, 0, [6, 3], &f).unwrap().unwrap();
        assert_eq!(c.chance, 101f32 / 125.);
        let before = serde_json::to_value(&map).unwrap();
        let out = crate::native_ai_plan::evaluate(
            &mut map,
            &[crate::native_ai_plan::Item::AerialPass(c)],
            &context([4, 3]),
        )
        .unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.chance, (101f32 / 125.) * (26f32 / 50.));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        map.players[0]
            .values
            .member_mut("nation_skill")
            .unwrap()
            .put("nice_lofted_pass", Value::Number(1.))
            .unwrap();
        let c = join_lofted(&map, 0, [6, 3], &f).unwrap().unwrap();
        assert_eq!(c.chance, 101f32 / 115.);
        assert_eq!(
            trace_aerial(&map, c, &f).unwrap(),
            (101f32 / 115.) * (16f32 / 40.)
        );
        assert!(join_lofted(&map, 0, [5, 3], &f).unwrap().is_none());
        assert!(join_lofted(&map, 0, [10, 3], &f).unwrap().is_none());
    }
    #[test]
    fn only_penultimate_route_cell_intercepts_and_receiver_needs_forward_opponent() {
        let f = flight::Context::default();
        let map = Map::new(
            vec![
                man(0, 0, [3, 3], "cm"),
                man(0, 1, [7, 3], "cm"),
                man(1, 0, [4, 3], "cm"),
                man(1, 1, [7, 4], "cm"),
            ],
            0,
        )
        .unwrap();
        let c = join_lofted(&map, 0, [7, 3], &f).unwrap().unwrap();
        assert_eq!(trace_aerial(&map, c, &f).unwrap(), 101f32 / 160.);
    }
    #[test]
    fn aerial_keeper_contest_uses_passive_modifier_and_mirrored_protected_zone() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let mut map = Map::new(
                vec![
                    man(team, 0, mirror([6, 3]), "cm"),
                    man(team, 1, mirror([9, 3]), "cm"),
                    man(1 - team, 0, mirror([10, 3]), "gk"),
                ],
                team,
            )
            .unwrap();
            map.players[1]
                .values
                .member_mut("talent")
                .unwrap()
                .put("head_play", Value::Number(1.))
                .unwrap();
            map.players[2]
                .values
                .member_mut("talent")
                .unwrap()
                .put("out_gk", Value::Number(1.))
                .unwrap();
            map.players[2]
                .values
                .put("action_skill", Value::Number(2.))
                .unwrap();
            map.players[2]
                .values
                .put("action_skill_init", Value::Number(20.))
                .unwrap();
            let f = flight::Context::default();
            let c = join_lofted(&map, 0, mirror([9, 3]), &f).unwrap().unwrap();
            assert_eq!(
                trace_aerial(&map, c, &f).unwrap(),
                (101f32 / 135.) * (66f32 / 138.)
            );
        }
    }
    #[test]
    fn throw_talent_range_and_fixed_thrower_control_the_aerial_trace() {
        let mut map = Map::new(
            vec![
                man(0, 0, [4, -1], "cm"),
                man(0, 1, [4, 2], "cm"),
                man(1, 0, [4, 1], "cm"),
            ],
            0,
        )
        .unwrap();
        map.players[0]
            .values
            .member_mut("talent")
            .unwrap()
            .put("throw_in", Value::Number(2.))
            .unwrap();
        let c = join_throw(&map, 0, 0, [4, 2]).unwrap().unwrap();
        assert_eq!(c.chance, 1.);
        assert_eq!(
            trace_aerial(&map, c, &flight::Context::default()).unwrap(),
            101f32 / 125.
        );
        assert!(join_throw(&map, 0, 0, [5, 3]).unwrap().is_none());
        // p0 may describe another projected passer, but base.bk stays fixed.
        let c = Aerial { p0: [8, 4], ..c };
        assert_eq!(
            trace_aerial(&map, c, &flight::Context::default()).unwrap(),
            101f32 / 125.
        );
        let c = Aerial { p0: [4, 2], ..c };
        assert_eq!(
            trace_aerial(&map, c, &flight::Context::default()).unwrap(),
            1.
        );
    }
    #[test]
    fn layoff_checks_receiver_range_and_wall_then_moves_receiver_without_recalculating_chance() {
        let mut map = Map::new(vec![man(0, 0, [3, 3], "cm"), man(0, 1, [6, 3], "cm")], 0).unwrap();
        map.players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("pfw", Value::Number(1.))
            .unwrap();
        let f = flight::Context::default();
        assert!(
            join_forward(&map, 0, [7, 3], [6, 3], Some([7, 3]), 0., &f, None)
                .unwrap()
                .is_none()
        );
        let c = join_forward(&map, 0, [7, 3], [6, 3], None, 0., &f, None)
            .unwrap()
            .unwrap();
        assert_eq!((c.chance, c.bonus), (1., 0.)); // No defender consumed a skill attempt.
        let before = serde_json::to_value(&map).unwrap();
        assert_eq!(trace_forward(&mut map, c).unwrap(), 1.);
        map.update().unwrap();
        assert_eq!(map.at([7, 3]), Some(1));
        assert_eq!(map.at([3, 3]), Some(0));
        assert!(map.players[1].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn layoff_skill_interception_and_cd_reaction_use_native_join_time_estimates() {
        let mut map = Map::new(
            vec![
                man(0, 0, [3, 3], "cm"),
                man(0, 1, [6, 3], "cm"),
                man(1, 0, [5, 3], "cm"),
            ],
            0,
        )
        .unwrap();
        map.players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("pfw", Value::Number(1.))
            .unwrap();
        let c = join_forward(
            &map,
            0,
            [7, 3],
            [6, 3],
            None,
            0.,
            &flight::Context::default(),
            None,
        )
        .unwrap()
        .unwrap();
        assert_eq!((c.chance, c.bonus), (11f32 / 20., 1.));
        let mut occupied = map.clone();
        occupied.queue(Move::new(2, [5, 3], [7, 3], true)).unwrap();
        occupied.update().unwrap();
        let n = occupied.moves.len();
        assert_eq!(trace_forward(&mut occupied, c).unwrap(), -1.);
        assert_eq!(occupied.moves.len(), n);
    }
    #[test]
    fn concrete_lofted_then_shot_binding_enforces_native_precision_restriction() {
        use crate::native_ai_plan::{self as plan, Item};
        let mut map = Map::new(
            vec![
                man(0, 0, [6, 3], "cm"),
                man(0, 1, [9, 3], "cm"),
                man(1, 0, [11, 3], "gk"),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let c = join_lofted(&map, 0, [9, 3], &flight::Context::default())
            .unwrap()
            .unwrap();
        for action in [flight::Action::Precision, flight::Action::Power] {
            let shot = flight::Shot {
                action,
                p0: [9, 3],
                p1: [11, 3],
                free_kick: false,
            };
            let out = plan::evaluate(
                &mut map,
                &[Item::AerialPass(c), Item::Shot(shot)],
                &context([6, 3]),
            )
            .unwrap();
            assert_eq!(out.failed, action == flight::Action::Precision);
            map.revert(None).unwrap();
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        }
    }
}
