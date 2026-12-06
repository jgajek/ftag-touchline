//! Installed improve and terminate finders. Native helper annotations are
//! retained separately from action identity; no human utility weights enter.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_map::{attributes, position, Map},
    native_ai_menu::MovementHost,
    native_ai_movement::{self as movement, BasicAction},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Ranked},
    native_ai_reach as reach,
    native_ai_values::Category,
};
pub struct Found {
    pub ranked: Vec<Ranked<Item>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
pub fn attack_maximum(map: &Map, carrier: Option<usize>, out_kick: bool) -> Result<[i32; 2]> {
    let d = if map.own_team == 0 { 1 } else { -1 };
    if out_kick {
        return Ok([if d == 1 { 11 } else { 0 }, 3]);
    }
    let mut p = if let Some(i) = carrier {
        position(
            &map.players
                .get(i)
                .ok_or("Missing native attack carrier")?
                .values,
        )?
    } else {
        [if d == 1 { 0 } else { 11 }, 3]
    };
    for man in &map.players {
        if man.field_id / 100 == map.own_team as u32
            || man.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let at = position(&man.values)?;
        if (at[0] - p[0]) * d > 0 {
            p = at;
        }
    }
    Ok(p)
}
fn attack_rate(team: u8, maximum: [i32; 2], p: [i32; 2]) -> f32 {
    let d = if team == 0 { 1 } else { -1 };
    if (p[0] - maximum[0]) * d > 0 {
        return -50.;
    }
    let vx = 1. - ((if team == 0 { 11 } else { 0 } - p[0]) * d) as f32 / 4.;
    if vx <= 0. {
        return 0.;
    }
    let vy = 1. - (1. - (2. * p[1] as f32) / 6.).abs();
    vx + vy * 0.5
}
pub fn improve(
    map: &Map,
    context: &plan::Context,
    carrier: Option<usize>,
    ball_hand: bool,
    out_kick: bool,
    turn_left: f32,
    selected: Option<usize>,
) -> Result<Found> {
    if ball_hand && carrier.is_some() {
        return Ok(Found {
            ranked: vec![],
            raw: vec![],
            reject: true,
        });
    }
    let max = attack_maximum(map, carrier, out_kick)?;
    let d = if map.own_team == 0 { 1 } else { -1 };
    let order = if let Some(i) = selected {
        vec![i]
    } else {
        map.players
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.field_id / 100 == map.own_team as u32
                    && m.values.member("on").is_some_and(|v| v.truthy())
                    && m.values.member("role").and_then(|v| v.text()) == Some("fw")
            })
            .map(|(i, _)| i)
            .collect()
    };
    let mut ranked = vec![];
    for actor in order {
        let mut board = map.clone();
        board.initialize(&[])?;
        let man = board
            .players
            .get(actor)
            .filter(|m| m.field_id / 100 == map.own_team as u32)
            .ok_or("Invalid native attacking-position actor")?;
        let at = position(&man.values)?;
        let precision = attributes(&man.values)?[0];
        let before = attack_rate(map.own_team, max, at) * precision;
        let mut plans = vec![];
        for x in 1..12 {
            if (x - max[0]) * d > 0 || attack_rate(map.own_team, max, [x, 3]) <= 0. {
                continue;
            }
            for y in 0..7 {
                let p = [x, y];
                if p == at {
                    continue;
                }
                let after = attack_rate(map.own_team, max, p) * precision;
                if after < before {
                    continue;
                }
                // merge.find_join uses only actions with a native join callback.
                // bonus_move has a denumerator, but no join callback in this build.
                if let Some(item) = movement::join_basic(&board, actor, BasicAction::Move, p)? {
                    let mut step = plan::ranking_step(Item::Movement(item));
                    step.overrides.defense = Some(after - before);
                    plans.push(vec![step]);
                }
            }
        }
        let mut settings = context.clone();
        settings.focal_player = actor;
        ranked.extend(plan::rank_steps(
            &mut board,
            &plans,
            &settings,
            rank::Context {
                category: Category::Improve,
                turn_left,
                own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                restart: Default::default(),
            },
        )?);
    }
    rank::sort_list4(&mut ranked);
    Ok(Found {
        ranked,
        raw: vec![],
        reject: false,
    })
}
pub fn terminate(
    map: &Map,
    context: &plan::Context,
    carrier: Option<usize>,
    turn_left: f32,
    selected: Option<usize>,
    enable_skill: bool,
    rng: &mut Generator,
) -> Result<Found> {
    let order = if let Some(i) = selected {
        vec![i]
    } else {
        map.players
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.field_id / 100 == map.own_team as u32
                    && m.values.member("on").is_some_and(|v| v.truthy())
                    && m.values.member("role").and_then(|v| v.text()) != Some("gk")
            })
            .map(|(i, _)| i)
            .collect()
    };
    let mut next = rng.clone();
    let mut raw = vec![];
    let mut ranked = vec![];
    if carrier.is_none() {
        for actor in order {
            let mut board = map.clone();
            board.initialize(&[])?;
            let energy = board
                .players
                .get(actor)
                .filter(|m| m.field_id / 100 == map.own_team as u32)
                .ok_or("Invalid native terminal actor")?
                .values
                .required("energy")?
                .number()?;
            let mut host = MovementHost {
                enable_skill,
                age: 0.,
                local: context.skill.clone(),
            };
            for depth in 1..=3 {
                let routes = reach::find(
                    &board,
                    actor,
                    false,
                    depth,
                    depth as f32,
                    &mut next,
                    &mut host,
                )?;
                raw.extend_from_slice(&routes.raw);
                let Some(path) = routes.join_exact(context.initial_ball, depth)? else {
                    continue;
                };
                let mut steps = path
                    .commands
                    .iter()
                    .map(|c| plan::ranking_step(c.payload))
                    .collect::<Vec<_>>();
                steps[0].overrides.extra = Some(
                    energy
                        + if depth == 1 {
                            20.
                        } else if depth == 2 {
                            10.
                        } else {
                            0.
                        },
                );
                for step in steps.iter_mut().skip(1) {
                    step.overrides.project = Some(true);
                }
                steps.push(plan::ranking_step(Item::Control {
                    at: context.initial_ball,
                    project: true,
                }));
                let mut settings = context.clone();
                settings.focal_player = actor;
                ranked.extend(plan::rank_steps(
                    &mut board,
                    &[steps],
                    &settings,
                    rank::Context {
                        category: Category::Terminate,
                        turn_left,
                        own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                        restart: Default::default(),
                    },
                )?);
                break;
            }
        }
    }
    rank::sort_list4(&mut ranked);
    *rng = next;
    Ok(Found {
        ranked,
        raw,
        reject: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_movement_extra::tests::man;
    fn context() -> plan::Context {
        plan::Context {
            points: 1.,
            initial_ball: [6, 3],
            focal_player: 0,
            flight: Default::default(),
            skill: None,
            capture: None,
        }
    }
    #[test]
    fn terminal_collection_scores_future_projected_commands_but_keeps_original_budget() {
        let map = Map::new(vec![man(0, 0, [4, 3], "df"), man(1, 0, [11, 3], "gk")], 0).unwrap();
        let mut rng = Generator::from_native_seed(4);
        let out = terminate(&map, &context(), None, 0., None, false, &mut rng).unwrap();
        assert_eq!(out.ranked.len(), 1);
        let best = &out.ranked[0];
        assert_eq!(best.value, 110.);
        assert_eq!(best.steps.len(), 3);
        assert!(best.steps[1].overrides.project == Some(true));
        assert!(matches!(
            best.steps[2].payload,
            Some(Item::Control { project: true, .. })
        ));
    }
    #[test]
    fn possession_has_no_terminal_pickup_and_does_not_consume_rng() {
        let map = Map::new(vec![man(0, 0, [4, 3], "df")], 0).unwrap();
        let mut rng = Generator::from_native_seed(4);
        let before = rng.index;
        assert!(
            terminate(&map, &context(), Some(0), 0., None, false, &mut rng)
                .unwrap()
                .ranked
                .is_empty()
        );
        assert_eq!(rng.index, before);
    }
    #[test]
    fn attack_positioning_rejects_a_ball_in_hands_and_keeps_native_join_identity() {
        let mut m = man(0, 0, [7, 0], "fw");
        m.values
            .put("role", crate::roster::Value::Text("fw".into()))
            .unwrap();
        let map = Map::new(
            vec![m, man(1, 0, [9, 3], "df"), man(1, 1, [11, 3], "gk")],
            0,
        )
        .unwrap();
        assert!(
            improve(&map, &context(), Some(0), true, false, 3., None)
                .unwrap()
                .reject
        );
        let found = improve(&map, &context(), None, false, false, 3., None).unwrap();
        assert!(!found.ranked.is_empty());
        assert!(found
            .ranked
            .iter()
            .all(|p| p.steps.len() == 1 && matches!(p.steps[0].payload, Some(Item::Movement(_)))));
    }
}
