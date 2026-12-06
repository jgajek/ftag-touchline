//! Installed isolation finder, using the inverse capture-risk map and native
//! trace values. It never inspects future match RNG to choose an AI play.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_capture_map::RiskMap,
    native_ai_map::{position, Man, Map, Move},
    native_ai_menu::{MovementHost, PassHost},
    native_ai_plan::{self as plan, Item},
    native_ai_reach as reach,
    native_ai_skill::LocalContext,
    roster::Value,
};
#[derive(Clone)]
pub struct Context {
    pub carrier: Option<usize>,
    pub enemy_has_ball: bool,
    pub ball: [i32; 2],
    pub ball_hand: bool,
    pub first_move: bool,
    pub breach_kick: bool,
    pub out_kick: bool,
    pub enable_skill: bool,
    pub points: f32,
    pub turn_left: f32,
    pub move_depth: usize,
    pub selected: Option<usize>,
    pub local: LocalContext,
    pub flight: crate::native_ai_flight::Context,
}
pub struct Found {
    pub reject: bool,
    pub ranked: Vec<crate::native_ai_rank::Ranked<Item>>,
    pub raw: Vec<u32>,
}
impl Context {
    pub fn from_match(
        map: &Map,
        scene: &crate::play_calculator::Scene,
        c: &crate::discipline::Captured,
        move_depth: usize,
    ) -> Result<Self> {
        let own = map.own_team as usize;
        let local = LocalContext::from_match(map, c, scene.genius_factor as f32)?;
        let time = crate::native_ai::time_info(c, map.own_team)?;
        Ok(Self {
            carrier: local.ball[own],
            enemy_has_ball: local.ball[1 - own].is_some(),
            ball: c.ball_position,
            ball_hand: c.ball_hand,
            first_move: c.restarts[own].first_move,
            breach_kick: c.restarts[own].free_kick,
            out_kick: c.restarts[own].throw_in,
            enable_skill: time.enable_skill,
            points: time.point_left,
            turn_left: time.turn_left,
            move_depth,
            selected: None,
            local,
            flight: crate::native_ai_flight::Context::from_match(map, c)?,
        })
    }
}
fn controlled(man: &Man, genius: f32) -> Result<Man> {
    let mut copy = man.clone();
    let v = &mut copy.values;
    let enhanced = v
        .required("nation_skill")?
        .member("control")
        .is_some_and(Value::truthy);
    let extra = (v
        .required("base")?
        .required("param")?
        .required("cont")?
        .number()?
        * if enhanced { 35. } else { 20. })
        / 100.;
    let p = v
        .member_mut("param")
        .ok_or("Missing native control parameters")?;
    let next = p.required("cont")?.number()? + extra;
    p.put("cont", Value::Number(next as f64))?;
    if enhanced {
        let next = v.required("action_skill")?.number()? + genius;
        v.put("action_skill", Value::Number(next as f64))?;
    }
    Ok(copy)
}
fn delay(map: &Map, at: [i32; 2]) -> bool {
    let goal = [if map.own_team == 0 { 0 } else { 11 }, 3];
    if at == goal {
        return true;
    }
    let other = [11 - goal[0], 3];
    let mut free = 0;
    for x in (at[0] - 1).max(1)..=(at[0] + 1).min(10) {
        for y in (at[1] - 1).max(0)..=(at[1] + 1).min(6) {
            if map
                .at([x, y])
                .is_none_or(|i| map.players[i].field_id / 100 != map.own_team as u32)
            {
                free += 1;
            }
        }
    }
    if (at[0] - other[0]).abs().max((at[1] - other[1]).abs()) <= 1 {
        free += 1;
    }
    free == 0
}
fn endings(
    map: &Map,
    c: &Context,
    risk: &RiskMap,
    actor: usize,
    copy: &Man,
    at: [i32; 2],
) -> Result<Vec<Vec<Item>>> {
    if c.carrier == Some(actor) && c.out_kick || delay(map, at) {
        return Ok(vec![]);
    }
    let man = &map.players[actor];
    let keeper = man.values.required("role")?.text() == Some("gk");
    let value = risk.test(man, at)?;
    let mut result = vec![vec![Item::Isolation { at, value, keeper }]];
    if !keeper {
        let value = risk.test(copy, at)?;
        result.push(vec![
            Item::Control { at, project: false },
            Item::Isolation { at, value, keeper },
        ]);
    }
    Ok(result)
}
fn carry(
    map: &Map,
    c: &Context,
    risk: &RiskMap,
    actor: usize,
    copy: &Man,
    rng: &mut Generator,
) -> Result<(Vec<Vec<Item>>, Vec<u32>)> {
    if c.carrier == Some(actor) && c.out_kick {
        return Ok((vec![], vec![]));
    }
    let mut host = MovementHost {
        enable_skill: c.enable_skill,
        age: 0.,
        local: Some(c.local.clone()),
    };
    let routes = reach::find(map, actor, true, 1, c.points, rng, &mut host)?;
    let mut result = vec![];
    for x in 1..11 {
        for y in 0..7 {
            let at = [x, y];
            if let Some(path) = routes.join_exact(at, 1)? {
                let next = endings(map, c, risk, actor, copy, at)?;
                let prefix = vec![path.commands.iter().map(|p| p.payload).collect()];
                result.extend(crate::native_ai_merge::combine(&prefix, &next));
            }
        }
    }
    Ok((result, routes.raw))
}
pub fn find(map: &Map, c: &Context, risk: &RiskMap, rng: &mut Generator) -> Result<Found> {
    if c.move_depth == 0 || c.move_depth > 3 || !c.points.is_finite() {
        return Err("Invalid native isolation context".into());
    }
    if c.enemy_has_ball
        || c.carrier.is_some_and(|i| {
            map.players
                .get(i)
                .is_none_or(|m| !m.values.member("on").is_some_and(Value::truthy))
        })
    {
        return Ok(Found {
            reject: true,
            ranked: vec![],
            raw: vec![],
        });
    }
    let mut order = map
        .players
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.field_id / 100 == map.own_team as u32
                && m.values.member("on").is_some_and(Value::truthy)
                && m.values.member("role").and_then(Value::text) != Some("gk")
        })
        .map(|(i, m)| {
            Ok((
                i,
                (position(&m.values)?[0] - if map.own_team == 0 { 11 } else { 0 }).abs(),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    order.sort_by_key(|(_, d)| *d);
    if let Some(i) = c.selected {
        if map
            .players
            .get(i)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
        {
            return Err("Invalid native isolation selected player".into());
        }
        order = vec![(i, 0)];
    }
    let mut next = rng.clone();
    let mut raw = vec![];
    let mut ranked = vec![];
    for (actor, _) in order {
        let mut board = map.clone();
        board.initialize(&[])?;
        let copy = controlled(&board.players[actor], c.local.genius_factor)?;
        let at = position(&board.players[actor].values)?;
        let mut candidates = vec![];
        let mut host = PassHost {
            movement: MovementHost {
                enable_skill: c.enable_skill,
                age: 0.,
                local: Some(c.local.clone()),
            },
            flight: c.flight.clone(),
            thrower: c.carrier,
            wall: c.flight.walls.iter().find(|w|board.players[w.player].field_id/100!=map.own_team as u32).map(|w|w.position),
        };
        if let Some(source) = c.carrier {
            let terminal = endings(&board, c, risk, actor, &copy, at)?;
            if !terminal.is_empty() {
                if source == actor {
                    let rows = match board.players[actor].values.required("patch")? {
                        Value::Object(v) | Value::Table(v) => v,
                        _ => return Err("Invalid native isolation patch list".into()),
                    };
                    if rows.iter().any(|(_, v)| {
                        v.member("id").and_then(Value::text) == Some("pressing_target")
                    }) {
                        continue;
                    }
                    if !c.ball_hand && !c.breach_kick && !c.first_move {
                        candidates.extend(terminal);
                    }
                } else {
                    candidates.extend(crate::native_ai_merge::merge_pass(
                        &board,
                        &host,
                        source,
                        actor,
                        &terminal,
                        0,
                        false,
                        crate::native_ai_merge::Flags {
                            first_move: c.first_move,
                            out_kick: c.out_kick,
                        },
                    )?);
                }
            }
            let (moved, draws) = carry(&board, c, risk, actor, &copy, &mut next)?;
            raw.extend(draws);
            if source == actor {
                if !c.ball_hand && !c.breach_kick && !c.first_move {
                    candidates.extend(moved);
                }
            } else if !moved.is_empty() {
                candidates.extend(crate::native_ai_merge::merge_pass(
                    &board,
                    &host,
                    source,
                    actor,
                    &moved,
                    0,
                    false,
                    crate::native_ai_merge::Flags {
                        first_move: c.first_move,
                        out_kick: c.out_kick,
                    },
                )?);
            }
        } else if board.players[actor].values.required("role")?.text() != Some("gk") {
            let terminal = endings(&board, c, risk, actor, &copy, c.ball)?;
            if terminal.is_empty() {
                continue;
            }
            let mut prefix = None;
            for depth in 1..=c.move_depth {
                let routes =
                    reach::find(&board, actor, false, depth, c.points, &mut next, &mut host)?;
                raw.extend_from_slice(&routes.raw);
                if let Some(path) = routes.join_exact(c.ball, depth)? {
                    prefix = Some(path.commands.iter().map(|p| p.payload).collect::<Vec<_>>());
                    break;
                }
            }
            let Some(prefix) = prefix else { continue };
            candidates.extend(crate::native_ai_merge::combine(
                &[prefix.clone()],
                &terminal,
            ));
            if c.move_depth > 1 {
                board.queue(Move::new(actor, at, c.ball, true))?;
                board.update()?;
                let (moved, draws) = carry(&board, c, risk, actor, &copy, &mut next)?;
                raw.extend(draws);
                candidates.extend(crate::native_ai_merge::combine(&[prefix], &moved));
                board.revert(None)?;
            }
        }
        if candidates.is_empty() {
            continue;
        }
        ranked.extend(plan::rank(
            &mut board,
            &candidates,
            &plan::Context {
                points: c.points,
                initial_ball: c.ball,
                focal_player: actor,
                flight: c.flight.clone(),
                skill: Some(c.local.clone()),
                capture: None,
            },
            crate::native_ai_rank::Context {
                category: if c.move_depth < 3 {
                    crate::native_ai_values::Category::Isolate3
                } else {
                    crate::native_ai_values::Category::Isolate
                },
                turn_left: c.turn_left,
                own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                restart: crate::native_ai_rank::Restart {
                    corner: false,
                    breach: c.breach_kick,
                    out: c.out_kick,
                },
            },
        )?);
    }
    crate::native_ai_rank::sort_list4(&mut ranked);
    *rng = next;
    Ok(Found {
        reject: false,
        ranked,
        raw,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_movement_extra::tests::man;
    fn fixture() -> (Map, Context, RiskMap) {
        let mut players = vec![
            man(0, 0, [6, 3], "cm"),
            man(0, 1, [4, 3], "df"),
            man(1, 0, [11, 3], "gk"),
        ];
        for m in &mut players {
            m.values
                .put(
                    "base",
                    Value::Object(vec![(
                        "param".into(),
                        Value::Object(vec![("cont".into(), Value::Number(1.))]),
                    )]),
                )
                .unwrap();
            m.values.put("max_energy", Value::Number(100.)).unwrap();
            m.values.put("action_skill", Value::Number(0.)).unwrap();
            m.values
                .put("action_skill_init", Value::Number(0.))
                .unwrap();
        }
        let map = Map::new(players.clone(), 0).unwrap();
        let inverse = Map::new(vec![players[2].clone(),players[0].clone(),players[1].clone()], 1).unwrap();
        let local = LocalContext {
            genius_factor: 3.,
            ball: [Some(0), None],
            pressing: Default::default(),
            wall: [None, None],
        };
        let risk = RiskMap::build(
            &inverse,
            crate::native_ai_capture::Context {
                ball_carrier: 1,
                ball_position: [6, 3],
                ball_hand: false, capture_gk_used: false,
                enemy_help: false,
                red_cards: 0,
                enable_skill: false,
            },
            &LocalContext{ball:[Some(1),None],..local.clone()},
        )
        .unwrap();
        let context = Context {
            carrier: Some(0),
            enemy_has_ball: false,
            ball: [6, 3],
            ball_hand: false,
            first_move: false,
            breach_kick: false,
            out_kick: false,
            enable_skill: false,
            points: 3.,
            turn_left: 5.,
            move_depth: 3,
            selected: Some(0),
            local,
            flight: Default::default(),
        };
        (map, context, risk)
    }
    #[test]
    fn retention_includes_hold_and_carry_without_executing_virtual_markers() {
        let (map, c, risk) = fixture();
        let before = serde_json::to_value(&map).unwrap();
        let out = find(&map, &c, &risk, &mut Generator::from_native_seed(12)).unwrap();
        assert!(!out.reject);
        assert!(!out.raw.is_empty());
        assert!(out.ranked.iter().any(|p| p
            .steps
            .iter()
            .any(|s| matches!(s.payload, Some(Item::Control { .. })))));
        assert!(out.ranked.iter().any(|p| p.steps.iter().any(|s| matches!(
            s.payload,
            Some(Item::Movement(_)) | Some(Item::SpecialMove(_))
        ))));
        assert!(out.ranked.iter().all(|p| p.terminal.is_some()
            && p.steps
                .iter()
                .all(|s| !matches!(s.payload, Some(Item::Isolation { .. })))));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn rejected_enemy_possession_and_unavailable_carrier_do_not_advance_private_rng() {
        let (mut map, mut c, risk) = fixture();
        let mut rng = Generator::from_native_seed(12);
        let before = serde_json::to_value(&rng).unwrap();
        c.enemy_has_ball = true;
        assert!(find(&map, &c, &risk, &mut rng).unwrap().reject);
        c.enemy_has_ball = false;
        map.players[0].values.put("on", Value::Number(0.)).unwrap();
        assert!(find(&map, &c, &risk, &mut rng).unwrap().reject);
        assert_eq!(serde_json::to_value(&rng).unwrap(), before);
    }
    #[test]
    fn control_copy_uses_base_control_and_enhanced_nationality_skill_bonus() {
        let (map, _, _) = fixture();
        let mut man = map.players[0].clone();
        man.values
            .member_mut("nation_skill")
            .unwrap()
            .put("control", Value::Number(1.))
            .unwrap();
        let result = controlled(&man, 3.).unwrap();
        assert_eq!(
            result
                .values
                .required("param")
                .unwrap()
                .required("cont")
                .unwrap()
                .number()
                .unwrap(),
            1.35
        );
        assert_eq!(
            result
                .values
                .required("action_skill")
                .unwrap()
                .number()
                .unwrap(),
            3.
        );
    }
}
