//! Installed capture.find/process_man/join_capture, including pressing
//! combinations and native probability ranking. This finder does not replace
//! logic_state's remaining finders or execute a selected opponent action.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_capture as capture,
    native_ai_map::{position, Map},
    native_ai_menu::MovementHost,
    native_ai_plan::Item,
    native_ai_reach as reach,
    native_ai_skill::LocalContext,
};

pub struct Priorities {
    pub pressing: Vec<usize>,
    pub tackling: Vec<usize>,
}
/// Stable native sorts in team.list order. The universal MF/FW distance
/// reduction also applies to the tackling key; specialist reductions do not.
pub fn priorities(map: &Map, c: &capture::Context, selected: Option<usize>) -> Result<Priorities> {
    let mut keys = vec![];
    for (i, man) in map
        .players
        .iter()
        .enumerate()
        .filter(|(_, m)| m.field_id / 100 == map.own_team as u32)
    {
        let value = &man.values;
        let at = position(value)?;
        let mut distance = (at[0] - c.ball_position[0])
            .abs()
            .max((at[1] - c.ball_position[1]).abs()) as f32;
        let universal = value.required("skill2")?;
        if universal.member("mf").is_some_and(|v| v.truthy())
            || universal.member("fw").is_some_and(|v| v.truthy())
        {
            distance -= 1.;
        }
        let specialist = match value.required("class")?.text() {
            Some("ld" | "rd") => 2.5,
            Some("lm" | "rm" | "cm") => 2.,
            _ => 0.,
        };
        let tackle = distance
            - value.required("skill")?.required("rlu")?.number()?
            - value.required("param")?.required("atak")?.number()? / 100.;
        keys.push((i, distance - specialist, tackle));
    }
    if let Some(i) = selected {
        if !keys.iter().any(|k| k.0 == i) {
            return Err("Invalid native capture selected player".into());
        }
    }
    let mut pressing = keys.clone();
    pressing.sort_by(|a, b| a.1.total_cmp(&b.1));
    keys.sort_by(|a, b| a.2.total_cmp(&b.2));
    Ok(Priorities {
        pressing: pressing.into_iter().map(|k| k.0).collect(),
        tackling: selected.map_or_else(|| keys.into_iter().map(|k| k.0).collect(), |i| vec![i]),
    })
}
pub struct Routes {
    pub plans: Vec<Vec<Item>>,
    pub raw: Vec<u32>,
}
/// Full per-tackler process_man. Even an empty raw capture set still explores
/// pressing routes, because those reach searches consume private AI RNG.
pub fn process_man(
    map: &Map,
    actor: usize,
    c: &capture::Context,
    order: &[usize],
    age: f32,
    points: f32,
    local: &LocalContext,
    rng: &mut Generator,
) -> Result<Routes> {
    let mut next = rng.clone();
    let raw_routes = join(map, actor, c, age, points, Some(local), &mut next)?;
    let mut plans = raw_routes.plans.clone();
    let mut raw = raw_routes.raw;
    if !map.players[actor].values.required("on")?.truthy() {
        return Ok(Routes { plans, raw });
    }
    let mut pressers = vec![];
    for &other in order {
        let man = map
            .players
            .get(other)
            .filter(|m| m.field_id / 100 == map.own_team as u32)
            .ok_or("Invalid native capture presser priority")?;
        if other == actor || !man.values.required("on")?.truthy() {
            continue;
        }
        pressers.push(other);
        let press = crate::native_ai_pressing::join(
            map,
            &pressers,
            c.ball_position,
            age,
            points,
            local,
            c.enable_skill,
            &mut next,
        )?;
        raw.extend(press.raw);
        plans.extend(crate::native_ai_merge::combine(
            &press.plans,
            &raw_routes.plans,
        ));
        if pressers.len() == 2 {
            break;
        }
    }
    *rng = next;
    Ok(Routes { plans, raw })
}
pub struct Found {
    pub ranked: Vec<crate::native_ai_rank::Ranked<Item>>,
    pub raw: Vec<u32>,
}
/// Native capture.find returns all accumulated ranked plans, stopping its
/// ordered player scan only when that player's best value is strictly >180.
/// Selection noise/filtering occur later in logic_state.set_action.
pub fn find(
    map: &Map,
    c: &capture::Context,
    points: f32,
    turn_left: f32,
    local: &LocalContext,
    flight: &crate::native_ai_flight::Context,
    selected: Option<usize>,
    rng: &mut Generator,
) -> Result<Found> {
    if !points.is_finite() || !turn_left.is_finite() {
        return Err("Invalid native capture finder time".into());
    }
    local.validate(map)?;
    let priority = priorities(map, c, selected)?;
    let mut board = map.clone();
    board.initialize(&[])?;
    let mut next = rng.clone();
    let mut raw = vec![];
    let mut ranked = vec![];
    for actor in priority.tackling {
        board.revert(None)?;
        let routes = process_man(
            &board,
            actor,
            c,
            &priority.pressing,
            0.,
            points,
            local,
            &mut next,
        )?;
        raw.extend(routes.raw);
        if routes.plans.is_empty() {
            continue;
        }
        let scored = crate::native_ai_plan::rank(
            &mut board,
            &routes.plans,
            &crate::native_ai_plan::Context {
                points,
                initial_ball: c.ball_position,
                focal_player: actor,
                flight: flight.clone(),
                skill: Some(local.clone()),
                capture: Some(*c),
            },
            crate::native_ai_rank::Context {
                category: crate::native_ai_values::Category::Capture,
                turn_left,
                own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                restart: Default::default(),
            },
        )?;
        let done = scored.first().is_some_and(|p| p.value > 180.);
        ranked.extend(scored);
        if done {
            break;
        }
    }
    crate::native_ai_rank::sort_list4(&mut ranked);
    *rng = next;
    Ok(Found { ranked, raw })
}
/// Both native off-ball reach searches run before capture origin generation,
/// including for a goalkeeper who cannot use their resulting routes.
pub fn join(
    map: &Map,
    actor: usize,
    c: &capture::Context,
    age: f32,
    points: f32,
    local: Option<&LocalContext>,
    rng: &mut Generator,
) -> Result<Routes> {
    if !points.is_finite() || !age.is_finite() {
        return Err("Invalid native capture route budget or age".into());
    }
    let man = map
        .players
        .get(actor)
        .filter(|m| m.field_id / 100 == map.own_team as u32)
        .ok_or("Invalid native capture route actor")?;
    if !man.values.required("on")?.truthy() {
        return Ok(Routes {
            plans: vec![],
            raw: vec![],
        });
    }
    let at = position(&man.values)?;
    let keeper = man.values.required("role")?.text() == Some("gk");
    // capture_list's original order, verified against installed script globals.
    let actions = [
        capture::Action::Capture,
        capture::Action::Keeper,
        capture::Action::HardTackle,
        capture::Action::RollUp,
    ]
    .into_iter()
    .filter_map(|a| match capture::eligible(map, actor, a, c) {
        Ok(true) => Some(Ok(a)),
        Ok(false) => None,
        Err(e) => Some(Err(e)),
    })
    .collect::<Result<Vec<_>>>()?;
    let mut next = rng.clone();
    let mut host = MovementHost {
        enable_skill: c.enable_skill,
        age,
        local: local.cloned(),
    };
    let one = reach::find(map, actor, false, 1, points, &mut next, &mut host)?;
    let two = reach::find(map, actor, false, 2, points, &mut next, &mut host)?;
    let mut plans = vec![];
    for level in 0..=2 {
        let mut candidates = vec![];
        for action in &actions {
            candidates.extend(capture::generate(
                map, actor, *action, level, age, c, local,
            )?);
        }
        candidates.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        for item in candidates {
            if item.origin.p0 == at {
                plans.push(vec![Item::Capture(item)]);
            } else if !keeper {
                for (routes, depth) in [(&one, 1), (&two, 2)] {
                    if let Some(path) = routes.join_exact(item.origin.p0, depth)? {
                        plans.push(
                            path.commands
                                .iter()
                                .map(|c| c.payload)
                                .chain(std::iter::once(Item::Capture(item)))
                                .collect(),
                        );
                    }
                }
            }
        }
    }
    let mut raw = one.raw;
    raw.extend(two.raw);
    *rng = next;
    Ok(Routes { plans, raw })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_movement_extra::tests::man;
    fn context() -> capture::Context {
        capture::Context {
            ball_carrier: 2,
            ball_position: [7, 3],
            ball_hand: false, capture_gk_used: false,
            enemy_help: false,
            red_cards: 0,
            enable_skill: false,
        }
    }
    #[test]
    fn full_capture_finder_ranks_free_pressing_before_capture_and_preserves_input() {
        let mut players = vec![
            man(0, 0, [6, 2], "df"),
            man(0, 1, [6, 4], "cm"),
            man(1, 0, [7, 3], "cm"),
        ];
        for m in &mut players {
            for (key, value) in [
                ("max_energy", 100.),
                ("action_skill", 0.),
                ("action_skill_init", 0.),
            ] {
                m.values
                    .put(key, crate::roster::Value::Number(value))
                    .unwrap();
            }
        }
        let map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let local = LocalContext {
            genius_factor: 3.,
            ball: [None, Some(2)],
            pressing: Default::default(),
            wall: [None, None],
        };
        let out = find(
            &map,
            &context(),
            3.,
            4.,
            &local,
            &Default::default(),
            None,
            &mut Generator::from_native_seed(9),
        )
        .unwrap();
        assert!(!out.ranked.is_empty());
        assert!(out.ranked.iter().any(|p| p
            .steps
            .iter()
            .any(|s| matches!(s.payload, Some(Item::Pressing(_))))));
        assert!(out.ranked.windows(2).all(|p| p[0].value >= p[1].value));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn keeper_still_consumes_both_reach_searches_but_never_joins_their_moves() {
        let map = Map::new(
            vec![
                man(0, 0, [5, 3], "gk"),
                man(0, 1, [4, 3], "cm"),
                man(1, 0, [7, 3], "cm"),
            ],
            0,
        )
        .unwrap();
        let c = context();
        let mut rng = Generator::from_native_seed(55);
        let mut expected = rng.clone();
        let mut host = MovementHost {
            enable_skill: false,
            age: 0.,
            local: None,
        };
        let a = reach::find(&map, 0, false, 1, 3., &mut expected, &mut host).unwrap();
        let b = reach::find(&map, 0, false, 2, 3., &mut expected, &mut host).unwrap();
        let out = join(&map, 0, &c, 0., 3., None, &mut rng).unwrap();
        assert!(out.plans.is_empty());
        assert!(!out.raw.is_empty());
        assert_eq!(out.raw, a.raw.into_iter().chain(b.raw).collect::<Vec<_>>());
        assert_eq!(
            serde_json::to_value(rng).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
    }
    #[test]
    fn capture_routes_include_approach_then_tackle_and_leave_the_board_unchanged() {
        let map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm"),
                man(0, 1, [3, 3], "cm"),
                man(1, 0, [7, 3], "cm"),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let out = join(
            &map,
            0,
            &context(),
            0.,
            3.,
            None,
            &mut Generator::from_native_seed(42),
        )
        .unwrap();
        assert!(out.plans.iter().any(|p| p.len() == 2
            && matches!(p[0], Item::Movement(_))
            && matches!(p[1], Item::Capture(_))));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn specialist_and_universal_priorities_are_separate_and_selection_only_limits_tacklers() {
        let mut players = vec![
            man(0, 0, [5, 3], "ld"),
            man(0, 1, [5, 4], "cm"),
            man(1, 0, [7, 3], "cm"),
        ];
        players[1]
            .values
            .member_mut("skill2")
            .unwrap()
            .put("mf", crate::roster::Value::Number(1.))
            .unwrap();
        let map = Map::new(players, 0).unwrap();
        let p = priorities(&map, &context(), Some(0)).unwrap();
        assert_eq!(p.pressing, vec![1, 0]);
        assert_eq!(p.tackling, vec![0]);
        let p = priorities(&map, &context(), None).unwrap();
        assert_eq!(p.tackling, vec![1, 0]);
    }
}
