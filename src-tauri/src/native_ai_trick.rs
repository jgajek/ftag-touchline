//! Native kick.find_trick/prepend_trick_plan and ai_action.trace_trick_move.
//! This AM action draws an opponent; it does not move the ball carrier.
use crate::{
    format::Result,
    native_ai_map::{position, Map, Move},
    native_ai_plan::Item,
};
#[derive(Clone, Copy)]
pub struct Candidate {
    pub actor: usize,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub destination: [i32; 2],
}
pub struct Generated {
    pub enabled: bool,
    pub candidates: Vec<Candidate>,
}
fn range() -> i32 {
    static VALUE: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        let r: serde_json::Value =
            serde_json::from_str(include_str!("../data/native-ai-movement.json"))
                .expect("native trick definitions");
        r["trick"]["range"].as_f64().unwrap() as i32
    })
}
pub fn find(map: &Map, actor: usize, trick_used: bool, opposing_wall: bool) -> Result<Generated> {
    let m = map
        .players
        .get(actor)
        .ok_or("Missing native AM trick actor")?;
    if m.field_id / 100 != map.own_team as u32 {
        return Err("Invalid native AM trick side".into());
    }
    let p0 = position(&m.values)?;
    let enabled = m.values.required("class")?.text() == Some("am")
        && crate::match_attributes::class_zone("am", map.own_team, p0)
        && !trick_used;
    let mut out = Generated {
        enabled,
        candidates: vec![],
    };
    if !enabled || opposing_wall {
        return Ok(out);
    }
    for other in &map.players {
        if other.field_id / 100 == map.own_team as u32
            || other.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let p1 = position(&other.values)?;
        if !(2..=range()).contains(&(p0[0] - p1[0]).abs().max((p0[1] - p1[1]).abs())) {
            continue;
        }
        let destination = *crate::movement::trace(p1, p0)
            .first()
            .ok_or("Missing native AM pull route")?;
        // Installed find_trick_move checks the occupied first step (p2), not
        // each proposed fallback (p3), in both fallback guards. Consequently
        // a blocked first step cannot produce an alternative displacement.
        if map.at(destination).is_some() {
            continue;
        }
        out.candidates.push(Candidate {
            actor,
            p0,
            p1,
            destination,
        });
    }
    Ok(out)
}
pub fn prepend(candidates: &[Candidate], plan: &[Item]) -> Vec<Vec<Item>> {
    candidates
        .iter()
        .map(|&c| {
            std::iter::once(Item::Trick(c))
                .chain(plan.iter().copied())
                .collect()
        })
        .collect()
}
pub fn trace(map: &mut Map, c: Candidate) -> Result<f32> {
    for p in [c.p1, c.destination] {
        if !(0..12).contains(&p[0]) || !(0..7).contains(&p[1]) {
            return Err("Invalid native AM trick trace coordinates".into());
        }
    }
    let Some(target) = map.at(c.p1) else {
        return Ok(-1.);
    };
    if map.at(c.destination).is_some() {
        return Ok(-1.);
    }
    // Native tracing resolves the current occupant, without rechecking side,
    // role, availability, actor position, or the team's once-per-turn counter.
    map.queue(Move::new(target, c.p1, c.destination, false))?;
    Ok(1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        native_ai_movement_extra::tests::{context, man},
        native_ai_plan as plan,
        roster::Value,
    };
    #[test]
    fn candidates_keep_opponent_order_ignore_availability_and_mirror_displacements() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let mut map = Map::new(
                vec![
                    man(team, 0, mirror([8, 3]), "am"),
                    man(1 - team, 0, mirror([11, 3]), "gk"),
                    man(1 - team, 1, mirror([10, 5]), "cm"),
                    man(1 - team, 2, mirror([10, 1]), "cm"),
                ],
                team,
            )
            .unwrap();
            map.players[2].values.put("on", Value::Number(0.)).unwrap();
            let found = find(&map, 0, false, false).unwrap();
            assert!(found.enabled);
            assert_eq!(found.candidates.len(), 2);
            assert_eq!(
                found
                    .candidates
                    .iter()
                    .map(|c| (c.p1, c.destination))
                    .collect::<Vec<_>>(),
                [
                    (mirror([10, 5]), mirror([9, 4])),
                    (mirror([10, 1]), mirror([9, 2]))
                ]
            );
            assert!(!find(&map, 0, true, false).unwrap().enabled);
            let wall = find(&map, 0, false, true).unwrap();
            assert!(wall.enabled);
            assert!(wall.candidates.is_empty());
        }
    }
    #[test]
    fn blocked_first_step_has_no_native_fallback_despite_free_adjacent_alternatives() {
        let map = Map::new(
            vec![
                man(0, 0, [8, 3], "am"),
                man(0, 1, [9, 3], "cm"),
                man(1, 0, [10, 3], "cm"),
            ],
            0,
        )
        .unwrap();
        let generated = find(&map, 0, false, false).unwrap();
        assert!(generated.enabled);
        assert!(generated.candidates.is_empty());
        assert!(map.at([9, 2]).is_none());
        assert!(map.at([9, 4]).is_none());
    }
    #[test]
    fn trick_trace_moves_only_target_and_disables_it_with_exact_undo() {
        let mut map = Map::new(vec![man(0, 0, [8, 3], "am"), man(1, 0, [10, 5], "cm")], 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let c = find(&map, 0, false, false).unwrap().candidates[0];
        assert_eq!(trace(&mut map, c).unwrap(), 1.);
        assert_eq!(map.moves.len(), 1);
        map.update().unwrap();
        assert_eq!(map.at([8, 3]), Some(0));
        assert_eq!(map.at([9, 4]), Some(1));
        assert!(!map.players[1].values.required("on").unwrap().truthy());
        assert!(map.players[0].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn trace_resolves_current_occupant_and_rejects_missing_or_blocked_target_without_moves() {
        let mut map = Map::new(vec![man(0, 0, [8, 3], "am"), man(0, 1, [10, 5], "cm")], 0).unwrap();
        let c = Candidate {
            actor: 0,
            p0: [8, 3],
            p1: [10, 5],
            destination: [9, 4],
        };
        assert_eq!(trace(&mut map, c).unwrap(), 1.); // No team recheck in native callback.
        map.revert(None).unwrap();
        assert_eq!(
            trace(&mut map, Candidate { p1: [10, 4], ..c }).unwrap(),
            -1.
        );
        assert_eq!(
            trace(
                &mut map,
                Candidate {
                    destination: [8, 3],
                    ..c
                }
            )
            .unwrap(),
            -1.
        );
        assert!(map.moves.is_empty());
    }
    #[test]
    fn real_trick_cannon_plan_preserves_point_and_age_and_receives_native_useless_trick_fine() {
        let mut map = Map::new(
            vec![
                man(0, 0, [8, 3], "am"),
                man(1, 0, [11, 3], "gk"),
                man(1, 1, [10, 5], "cm"),
            ],
            0,
        )
        .unwrap();
        map.players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("cnk", Value::Number(1.))
            .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let cannon = Item::Cannon(crate::native_ai_cannon::Candidate {
            p0: [8, 3],
            p1: [11, 3],
            keeper: 1,
        });
        let generated = find(&map, 0, false, false).unwrap();
        let with = prepend(&generated.candidates, &[cannon]);
        assert_eq!(with.len(), 1);
        let mut context = context([8, 3]);
        context.points = 1.;
        context.skill = Some(crate::native_ai_skill::LocalContext {
            genius_factor: 3.,
            ball: [Some(0), None],
            pressing: Default::default(),
            wall: [None, None],
        });
        let out = plan::evaluate(&mut map, &with[0], &context).unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.act, 0.);
        assert_eq!(out.features.kick, 11f32 / 20.);
        map.revert(None).unwrap();
        let ranked = plan::rank(
            &mut map,
            &[vec![cannon], with[0].clone()],
            &context,
            crate::native_ai_rank::Context {
                category: crate::native_ai_values::Category::Kick,
                turn_left: 5.,
                own_goal: [0, 3],
                restart: Default::default(),
            },
        )
        .unwrap();
        assert_eq!(ranked[0].input_index, 0);
        assert_eq!(ranked[0].value - ranked[1].value, 10.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        // Trick consumes no trace age: keeper luck lasting one age still
        // invalidates the immediate cannon. A real carry expires it instead.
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
                        ("action_age".into(), Value::Number(1.)),
                    ]),
                )]),
            )
            .unwrap();
        assert!(plan::evaluate(&mut map, &with[0], &context).unwrap().failed);
        map.revert(None).unwrap();
        let carry = crate::native_ai_movement::join_basic(
            &map,
            0,
            crate::native_ai_movement::BasicAction::CarryBall,
            [9, 3],
        )
        .unwrap()
        .unwrap();
        let later = Item::Cannon(crate::native_ai_cannon::Candidate {
            p0: [9, 3],
            p1: [11, 3],
            keeper: 1,
        });
        let longer = vec![with[0][0], Item::Movement(carry), later];
        context.points = 2.;
        let out = plan::evaluate(&mut map, &longer, &context).unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.kick, 11f32 / 20.);
        map.revert(None).unwrap();
        context.points = 0.;
        assert!(plan::evaluate(&mut map, &with[0], &context).unwrap().failed);
    }
}
