//! Native ai/action_pass.join_far_pass and ai/ai_action.trace_corner_block.
//! The far-pass trace callback is native trace_empty: its join-time estimate
//! remains attached to the plan, and it does not project defender movement.
use crate::{
    format::Result,
    native_ai_flight as flight,
    native_ai_map::{position, Map},
    native_ai_skill as skill,
};

#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub chance: f32,
    pub bonus: f32,
}
/// Direct route occupants precede intermediate corner markers. Identity dedup
/// applies to the appended markers, preserving the installed record order.
pub fn corner_blocks(
    map: &Map,
    actor: usize,
    target: [i32; 2],
    context: &flight::Context,
) -> Result<Vec<usize>> {
    let team = flight::check_context(map, actor, context)?;
    if !(0..12).contains(&target[0]) || !(0..7).contains(&target[1]) {
        return Err("Invalid native skill-pass target".into());
    }
    let from = position(&map.players[actor].values)?;
    let path = crate::movement::trace(from, target);
    let mut result = vec![];
    for p in &path {
        if let Some(i) = map.at(*p) {
            if map.players[i].field_id / 100 != team {
                result.push(i);
            }
        }
    }
    for p in path.iter().take(path.len().saturating_sub(1)) {
        for cover in context.covers.iter().filter(|c| c.position == *p) {
            if !result.contains(&cover.source) {
                result.push(cover.source);
            }
        }
    }
    Ok(result)
}
/// Range and probability join only; native action/skill enablement belongs to
/// gather_element/reach.expand_pass. A missing receiving field object is an
/// unsupported join context, never an invented receiver or proxy pass.
pub fn join(
    map: &Map,
    actor: usize,
    target: [i32; 2],
    age: f32,
    flight: &flight::Context,
    local: Option<&skill::LocalContext>,
) -> Result<Option<Candidate>> {
    let team = flight::check_context(map, actor, flight)?;
    if !(0..12).contains(&target[0]) || !(0..7).contains(&target[1]) {
        return Err("Invalid native long-pass join target".into());
    }
    let from = position(&map.players[actor].values)?;
    let distance = (from[0] - target[0]).abs().max((from[1] - target[1]).abs());
    let param = skill::parameters("fps")?;
    if distance > param["range"].as_f64().unwrap() as i32
        || distance < param["min_range"].as_f64().unwrap() as i32
    {
        return Ok(None);
    }
    let receiver = map
        .at(target)
        .filter(|&i| map.players[i].field_id / 100 == team)
        .ok_or("Native long-pass join requires a receiving teammate")?;
    let chance = 1. - flight::cover_chance(map, actor, target, flight)?;
    let mut pressing_mask = vec![receiver];
    let mut counter = 0.;
    let mut bonus = 0.;
    let mut chances = vec![];
    for other in corner_blocks(map, actor, target, flight)? {
        let r = skill::chance_counter(
            map,
            actor,
            other,
            "fps",
            &mut counter,
            age,
            local,
            &mut pressing_mask,
        )?;
        chances.push(r.chance);
        bonus = r.bonus;
    }
    let chance = skill::merge_chance(chance, &chances)?;
    if chance < 0.2 && !flight.corner_kick {
        return Ok(None);
    }
    Ok(Some(Candidate {
        p0: from,
        p1: target,
        chance,
        bonus,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_ai_map::Man, roster::Value};
    fn man(team: u8, slot: usize, p: [i32; 2]) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text("cm".into())).unwrap();
        values.put("energy", Value::Number(100.)).unwrap();
        values.put("potential", Value::Number(20.)).unwrap();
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
    fn map(interceptors: usize) -> Map {
        let mut a = man(0, 0, [4, 3]);
        a.values
            .member_mut("skill")
            .unwrap()
            .put("fps", Value::Number(3.))
            .unwrap();
        let mut list = vec![a, man(0, 1, [8, 3])];
        for slot in 0..interceptors {
            list.push(man(1, slot, [5 + slot as i32, 3]));
        }
        Map::new(list, 0).unwrap()
    }
    #[test]
    fn successive_interceptors_merge_attempt_cells_and_preserve_input() {
        let map = map(2);
        let before = serde_json::to_value(&map).unwrap();
        let c = join(&map, 0, [8, 3], 0., &flight::Context::default(), None)
            .unwrap()
            .unwrap();
        let one = 11f32 / 20.;
        let two = (one + one) - (one * one);
        assert_eq!(c.chance, two * two);
        assert_eq!(c.bonus, 1.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn low_chance_rejection_has_the_native_corner_exception() {
        let map = map(3);
        assert!(join(&map, 0, [8, 3], 0., &flight::Context::default(), None)
            .unwrap()
            .is_none());
        let context = flight::Context {
            corner_kick: true,
            ..Default::default()
        };
        let c = join(&map, 0, [8, 3], 0., &context, None).unwrap().unwrap();
        assert_eq!(c.chance, (0.55f32 * 0.55) * 0.55);
    }
    #[test]
    fn route_order_precedes_deduplicated_corner_markers() {
        let mut players = map(2).players;
        players.push(man(1, 2, [6, 2]));
        let map = Map::new(players, 0).unwrap();
        let c = flight::Context {
            covers: vec![
                flight::Cover {
                    source: 3,
                    target: 1,
                    position: [5, 3],
                },
                flight::Cover {
                    source: 4,
                    target: 1,
                    position: [6, 3],
                },
                flight::Cover {
                    source: 4,
                    target: 1,
                    position: [7, 3],
                },
            ],
            ..Default::default()
        };
        assert_eq!(corner_blocks(&map, 0, [8, 3], &c).unwrap(), [2, 3, 4]);
    }
    #[test]
    fn out_of_range_does_not_require_a_receiver_and_uncontested_join_has_no_bonus() {
        let map = map(0);
        assert!(join(&map, 0, [7, 3], 0., &flight::Context::default(), None)
            .unwrap()
            .is_none());
        let c = join(&map, 0, [8, 3], 0., &flight::Context::default(), None)
            .unwrap()
            .unwrap();
        assert_eq!((c.chance, c.bonus), (1., 0.));
        assert!(join(&map, 0, [9, 3], 0., &flight::Context::default(), None).is_err());
    }
}
