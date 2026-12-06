//! Installed action/crossing enum_pos, test_pos and trace probability heuristic.
//! This deliberately differs from find_kick2 and seeded crossing execution.
use crate::{
    format::Result,
    native_ai_flight as flight,
    native_ai_map::{attributes, position, Map},
};
fn parameters() -> &'static serde_json::Value {
    static DATA: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/native-ai-crossing.json"))
            .expect("native crossing parameters")
    })
}
#[derive(Clone, Copy, Default)]
pub struct State {
    /// Fixed native team.ball object; its position is read from the projected map.
    pub carrier: Option<usize>,
    pub out_kick: bool,
    /// Native base.corner, distinct from team.corner_kick. trace.init sets it null.
    pub corner: bool,
}
#[derive(Clone, Copy)]
pub struct Candidate {
    pub actor: usize,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub chance: f32,
    pub aim: f32,
    pub state: State,
}
#[derive(Clone, Copy)]
pub struct Find {
    pub corner_taker: bool,
    pub wall: Option<[i32; 2]>,
    pub no_replace: bool,
    pub fixed_position: bool,
    pub use_chance: bool,
    pub state: State,
}
impl Default for Find {
    fn default() -> Self {
        Self {
            corner_taker: false,
            wall: None,
            no_replace: true,
            fixed_position: false,
            use_chance: true,
            state: State::default(),
        }
    }
}
fn geometry(team: u8) -> Result<(i32, i32)> {
    match team {
        0 => Ok((10, -1)),
        1 => Ok((1, 1)),
        _ => Err("Invalid native crossing side".into()),
    }
}
fn valid([x, y]: [i32; 2]) -> bool {
    (0..12).contains(&x) && (0..7).contains(&y)
}
/// Native order: four upper-flank origins, then four lower-flank origins.
/// Team 1 reverses x direction but preserves the explicit y order.
pub fn origins(team: u8, corner_taker: bool) -> Result<Vec<([i32; 2], [i32; 2])>> {
    let (x, d) = geometry(team)?;
    if corner_taker {
        return Ok(vec![([x - d, 0], [x, 5]), ([x - d, 6], [x, 1])]);
    }
    Ok(vec![
        ([x, 0], [x, 5]),
        ([x, 1], [x, 5]),
        ([x + d, 0], [x, 5]),
        ([x + d, 1], [x, 5]),
        ([x, 6], [x, 1]),
        ([x, 5], [x, 1]),
        ([x + d, 6], [x, 1]),
        ([x + d, 5], [x, 1]),
    ])
}
fn aim(team: u8, p: [i32; 2]) -> Result<f32> {
    let (x, d) = geometry(team)?;
    let action = &parameters()["action"];
    let level = match p {
        [px, 0 | 6] if px == x => 3,
        [px, 1 | 5] if px == x => 2,
        [px, 0 | 6] if px == x + d => 1,
        [px, 1 | 5] if px == x + d => 0,
        [px, 0 | 6] if px == x - d => return Ok(action["corner_aim"].as_f64().unwrap() as f32),
        _ => return Err("Invalid native crossing origin".into()),
    };
    Ok(action["aim"][level].as_f64().unwrap() as f32)
}
/// crossing.find_kick filters before test_pos, but test_pos is still evaluated
/// when use_chance=false: only its chance vector is then replaced by ones.
pub fn find_kick(map: &Map, actor: usize, c: Find) -> Result<Vec<Candidate>> {
    let man = map.players.get(actor).ok_or("Missing native crosser")?;
    if man.field_id / 100 != map.own_team as u32 {
        return Err("Invalid native crosser side".into());
    }
    let own = position(&man.values)?;
    let mut result = vec![];
    for (p0, p1) in origins(map.own_team, c.corner_taker)? {
        if Some(p0) == c.wall
            || c.no_replace && p0 != own && map.at(p0).is_some()
            || c.fixed_position && p0 != own
        {
            continue;
        }
        let v = crate::native_math::round(attributes(&man.values)?[1] * 100.).max(1.);
        let aim = aim(map.own_team, p0)?;
        let chance = (v + 1.) / (v + aim);
        result.push(Candidate {
            actor,
            p0,
            p1,
            aim,
            chance: if c.use_chance { chance } else { 1. },
            state: c.state,
        });
    }
    Ok(result)
}
/// AI trace's order is near runner, deep runner, then square occupant. The
/// seeded game callback find_kick2 uses deep/near/occupant instead.
pub fn headers(map: &Map, c: Candidate) -> Result<Vec<(usize, [i32; 2])>> {
    if !valid(c.p0) || !valid(c.p1) {
        return Err("Invalid native crossing trace points".into());
    }
    let (x, d) = geometry(map.own_team)?;
    let y = c.p0[1] + if c.p0[1] > 3 { -1 } else { 1 };
    let block = crate::movement::trace([x, y], c.p1);
    let mut result = vec![];
    let team = |index: Option<usize>| {
        index
            .map(|i| (map.players[i].field_id / 100) as i32)
            .unwrap_or(-1)
    };
    let has_head = |i: usize| -> Result<bool> {
        Ok(map.players[i]
            .values
            .required("talent")?
            .required("head_play")?
            .number()?
            > 0.)
    };
    for p in block.iter().take(block.len().saturating_sub(1)).copied() {
        if p[0] != x || !(2..=4).contains(&p[1]) {
            continue;
        }
        let occupant = map.at(p);
        let near = map.at([p[0] + d, p[1]]);
        let deep = map.at([p[0] + 2 * d, p[1]]);
        if let Some(i) = near {
            if team(near) != team(occupant) && has_head(i)? {
                result.push((i, p));
            }
        }
        if let Some(i) = deep {
            // Installed line 127 compares numeric cell.team with the team
            // OBJECT base.team. Different VM tags never compare equal, so
            // this guard does not suppress an allied near runner.
            if team(deep) == map.own_team as i32
                && has_head(i)?
                && team(occupant) != map.own_team as i32
                && !(occupant.is_some() && near.is_some())
            {
                result.push((i, p));
            }
        }
        if let Some(i) = occupant {
            result.push((i, p));
        }
    }
    Ok(result)
}
pub fn keeper_potential(map: &Map, index: usize) -> Result<f32> {
    let factor = parameters()["header"]["gk"].as_f64().unwrap() as f32;
    let refreshed = map.refreshed_player(index, factor)?;
    let control =
        crate::native_math::round(refreshed.required("param")?.required("cont")?.number()? * 100.);
    let extra =
        crate::native_ai_pass_extra::header_values(&refreshed, true, false, "crossing_defense")?;
    Ok((control + extra).max(1.))
}
/// Complete installed crossing.process_man. Unlike ordinary kicking it has no
/// third-layer branch/refinement, and its pickup reach reserves no point.
/// insert_help and the top-level crossing.find selection are separate callbacks.
pub fn process_man(
    map: &Map,
    c: &crate::native_ai_attack::Context,
    p: crate::native_ai_attack::Process<'_>,
    corner: bool,
    flight: &flight::Context,
    rng: &mut crate::draw_forecast::Generator,
) -> Result<crate::native_ai_attack::Routes> {
    use crate::native_ai_attack as attack;
    if c.carrier == Some(c.actor) && c.out_kick {
        return Ok(attack::Routes {
            plans: vec![],
            raw: vec![],
        });
    }
    let mut crosses = find_kick(
        map,
        c.actor,
        Find {
            corner_taker: c.corner_kick && c.carrier == Some(c.actor),
            wall: c.wall,
            state: State {
                carrier: c.carrier,
                out_kick: c.out_kick,
                corner,
            },
            ..Default::default()
        },
    )?;
    crosses.sort_by(|a, b| {
        b.chance
            .partial_cmp(&a.chance)
            .expect("finite native crossing chance")
    });
    if crosses.is_empty() {
        return Ok(attack::Routes {
            plans: vec![],
            raw: vec![],
        });
    }
    let maximum = attack::attack_maximum(map, c)?;
    let targets = crosses
        .into_iter()
        .map(|c| attack::Candidate {
            action: attack::Action::Crossing,
            origin: c.p0,
            chance: c.chance,
            bonus: 0.,
            item: crate::native_ai_plan::Item::Crossing(c),
        })
        .collect::<Vec<_>>();
    attack::assemble(
        map,
        c,
        p,
        flight,
        rng,
        &targets,
        maximum,
        attack::Assembly {
            refine: false,
            three: false,
            pickup_reserve: 0.,
        },
    )
}
/// Native test_improve_help uses the precomputed EMPTY destination list. After
/// the first helper projection that same list can contain the helper's new
/// origin, so a second move by that player must advance toward the goal.
pub fn improves_help(
    team: u8,
    from: [i32; 2],
    to: [i32; 2],
    destinations: &[[i32; 2]],
) -> Result<bool> {
    let (_, d) = geometry(team)?;
    Ok(!destinations.contains(&from) || (to[0] - from[0]) * d < 0)
}
pub struct Priorities {
    pub crossers: Vec<usize>,
    pub helpers: Vec<usize>,
}
pub fn priorities(
    map: &Map,
    carrier: Option<usize>,
    selected: Option<usize>,
) -> Result<Priorities> {
    for index in carrier.into_iter().chain(selected) {
        if map
            .players
            .get(index)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
        {
            return Err("Invalid native crossing priority player".into());
        }
    }
    let mut crossers = vec![];
    let mut helpers = vec![];
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    for (i, m) in map.players.iter().enumerate() {
        if m.field_id / 100 != map.own_team as u32
            || !m.values.required("on")?.truthy()
            || m.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let pass = attributes(&m.values)?[1] + if carrier == Some(i) { 100. } else { 0. };
        crossers.push((i, pass));
        let p = position(&m.values)?;
        if carrier != Some(i) && (p[0] - goal[0]).abs().max((p[1] - goal[1]).abs()) <= 5 {
            helpers.push((
                i,
                m.values
                    .required("talent")?
                    .required("head_play")?
                    .number()?,
            ));
        }
    }
    crossers.sort_by(|a, b| b.1.total_cmp(&a.1));
    helpers.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok(Priorities {
        crossers: selected
            .map(|i| vec![i])
            .unwrap_or_else(|| crossers.into_iter().map(|k| k.0).collect()),
        helpers: helpers.into_iter().map(|k| k.0).collect(),
    })
}
pub struct Found {
    pub ranked: Vec<crate::native_ai_rank::Ranked<crate::native_ai_plan::Item>>,
    pub raw: Vec<u32>,
}
/// Full installed crossing.find. It retains nonnegative plans in each crosser's
/// ranked order, then continues to every remaining crosser; there is no global
/// sort, value early exit, or selection noise inside this finder.
pub fn find(
    map: &Map,
    context: &crate::native_ai_attack::Context,
    process: crate::native_ai_attack::Process<'_>,
    corner: bool,
    turn_left: f32,
    selected: Option<usize>,
    flight: &flight::Context,
    rng: &mut crate::draw_forecast::Generator,
) -> Result<Found> {
    use crate::{native_ai_plan as plan, native_ai_rank as rank};
    if !turn_left.is_finite() || turn_left < 0. {
        return Err("Invalid native crossing finder time".into());
    }
    let order = priorities(map, context.carrier, selected)?;
    let mut board = map.clone();
    board.initialize(&[])?;
    let mut next = rng.clone();
    let mut ranked = vec![];
    let mut raw = vec![];
    for actor in order.crossers {
        board.revert(None)?;
        let mut c = context.clone();
        c.actor = actor;
        c.age = 0.;
        let routes = process_man(&board, &c, process, corner, flight, &mut next)?;
        raw.extend(routes.raw);
        if routes.plans.is_empty() {
            continue;
        }
        let settings = plan::Context {
            points: process.points,
            initial_ball: process.ball_position,
            focal_player: actor,
            flight: flight.clone(),
            skill: c.local.clone(),
            capture: None,
        };
        let helped = insert_help(&board, &routes.plans, &order.helpers, &settings, 0.)?;
        let scored = plan::rank(
            &mut board,
            &helped,
            &settings,
            rank::Context {
                category: crate::native_ai_values::Category::Kick,
                turn_left,
                own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                restart: rank::Restart {
                    corner: c.corner_kick,
                    breach: c.breach_kick,
                    out: c.out_kick,
                },
            },
        )?;
        ranked.extend(scored.into_iter().filter(|p| p.value >= 0.));
    }
    *rng = next;
    Ok(Found { ranked, raw })
}
/// Installed crossing.insert_help. Keep every original first, then append
/// helper alternatives in plan/player/destination order. Prefix callbacks run
/// without age increments or sweeper reactions; no private RNG is consumed.
pub fn insert_help(
    map: &Map,
    plans: &[Vec<crate::native_ai_plan::Item>],
    helpers: &[usize],
    settings: &crate::native_ai_plan::Context,
    age: f32,
) -> Result<Vec<Vec<crate::native_ai_plan::Item>>> {
    use crate::{
        native_ai_map::Move,
        native_ai_movement::{self as movement, BasicAction},
        native_ai_plan::{self as plan, Item},
    };
    if !settings.points.is_finite() || !age.is_finite() {
        return Err("Invalid native crossing helper budget or age".into());
    }
    for &i in helpers {
        if map
            .players
            .get(i)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
        {
            return Err("Invalid native crossing helper player".into());
        }
    }
    let (x, d) = geometry(map.own_team)?;
    let destinations = [x, x + d, x + 2 * d]
        .into_iter()
        .flat_map(|x| [2, 3, 4].map(|y| [x, y]))
        .collect::<Vec<_>>();
    let mut result = plans.to_vec();
    for original in plans {
        let (last, prefix) = original
            .split_last()
            .ok_or("Empty native crossing helper plan")?;
        let Item::Crossing(cross) = last else {
            return Err("Non-crossing terminal in native crossing helpers".into());
        };
        let mut board = map.clone();
        let mut points = settings.points;
        let mut failed = false;
        for &item in prefix {
            if points == 0. {
                failed = true;
                break;
            }
            let mut command = plan::command(&item);
            plan::trace_item(&mut board, item, settings, age, &mut command)?;
            if command.chance < 0. {
                failed = true;
                break;
            }
            board.update()?;
            points = (points - 1.) + command.bonus;
        }
        points = (points - 1.) + plan::command(last).bonus;
        if failed || points <= 0. {
            continue;
        }
        let empty = destinations
            .iter()
            .copied()
            .filter(|p| board.at(*p).is_none())
            .collect::<Vec<_>>();
        let crosser = board.at(cross.p0);
        for &helper in helpers {
            if Some(helper) == crosser {
                continue;
            }
            let mut active_helper = helper;
            for (destination_index, &destination) in empty.iter().enumerate() {
                let from = position(&board.players[helper].values)?;
                if !improves_help(map.own_team, from, destination, &empty)? {
                    continue;
                }
                // Only action_move.move has a join callback in move_list.
                // bonus_move is deliberately not offered by merge.find_join.
                // The second-helper loop overwrites base.man and never
                // restores it before the next first-destination iteration.
                let first =
                    movement::join_basic(&board, active_helper, BasicAction::Move, destination)?;
                if let Some(first) = first {
                    let mut joined = prefix.to_vec();
                    joined.push(Item::Movement(first));
                    joined.push(*last);
                    result.push(joined);
                }
                if points == 1. {
                    continue;
                }
                // Native projects this first move even if find_join was empty.
                let mut projected = board.clone();
                projected.queue(Move::new(helper, from, destination, true))?;
                projected.update()?;
                for &other in helpers {
                    if Some(other) == crosser {
                        continue;
                    }
                    active_helper = other;
                    for (second_index, &second) in empty.iter().enumerate() {
                        if second_index == destination_index {
                            continue;
                        }
                        let from2 = position(&projected.players[other].values)?;
                        if !improves_help(map.own_team, from2, second, &empty)? {
                            continue;
                        }
                        let next =
                            movement::join_basic(&projected, other, BasicAction::Move, second)?;
                        if let (Some(first), Some(next)) = (first, next) {
                            let mut joined = prefix.to_vec();
                            joined.extend([Item::Movement(first), Item::Movement(next), *last]);
                            result.push(joined);
                        }
                    }
                }
            }
        }
    }
    Ok(result)
}
pub fn trace(map: &Map, c: Candidate, flight: &flight::Context) -> Result<flight::Estimate> {
    flight::check_context(map, c.actor, flight)?;
    if !c.chance.is_finite() || !c.aim.is_finite() {
        return Err("Invalid native crossing estimate".into());
    }
    let gate = [if map.own_team == 0 { 11 } else { 0 }, 3];
    let keeper = match map.at(gate) {
        Some(i) => keeper_potential(map, i)?.max(1.),
        None => 0.,
    };
    let maximum = if c.state.corner {
        gate
    } else {
        crate::native_ai_attack::maximum(map, c.state.carrier, c.state.out_kick)?
    };
    let direction = if map.own_team == 0 { 1 } else { -1 };
    let mut flight_chance = c.chance;
    let mut goal = 0.;
    for (index, destination) in headers(map, c)? {
        let man = &map.players[index];
        let p = position(&man.values)?;
        let contest = format!("crossing{}", (destination[0] - p[0]).abs() + 1);
        let v =
            crate::native_ai_pass_extra::header_values(&man.values, false, true, &contest)?.max(1.);
        let mut kc = (v + 1.) / (v + c.aim);
        if man.field_id / 100 == map.own_team as u32 {
            if (p[0] - maximum[0]) * direction > 0 {
                return Ok(flight::Estimate {
                    chance: -1.,
                    bounce: 0.,
                });
            }
            kc *= 1. - flight::cover_chance(map, c.actor, p, flight)?;
            let gc = (v + 1.) / (v + keeper);
            goal += (gc * kc) * flight_chance;
            // Native does not reduce flight_chance after a friendly header.
        } else {
            flight_chance *= 1. - kc;
        }
    }
    Ok(if goal > 0. {
        flight::Estimate {
            chance: goal,
            bounce: 1.,
        }
    } else {
        flight::Estimate {
            chance: -1.,
            bounce: 0.,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        native_ai_movement_extra::tests::man,
        native_ai_plan::{self as plan, Item},
        roster::Value,
    };
    fn head(map: &mut Map, index: usize, level: f64) {
        map.players[index]
            .values
            .member_mut("talent")
            .unwrap()
            .put("head_play", Value::Number(level))
            .unwrap();
    }
    fn fixture(team: u8) -> (Map, Candidate) {
        let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
        let mut map = Map::new(
            vec![
                man(team, 0, mirror([10, 0]), "cm"),
                man(team, 1, mirror([9, 3]), "cm"),
                man(team, 2, mirror([8, 3]), "cm"),
                man(team, 3, mirror([10, 2]), "cm"),
                man(1 - team, 0, mirror([9, 2]), "cm"),
            ],
            team,
        )
        .unwrap();
        for index in [1, 2, 4] {
            head(&mut map, index, 1.);
        }
        let c = find_kick(
            &map,
            0,
            Find {
                state: State {
                    carrier: Some(0),
                    ..Default::default()
                },
                fixed_position: true,
                ..Default::default()
            },
        )
        .unwrap()
        .remove(0);
        (map, c)
    }
    #[test]
    fn origins_and_preliminary_aims_keep_native_side_and_filter_order() {
        assert_eq!(
            origins(1, false)
                .unwrap()
                .iter()
                .map(|p| p.0)
                .collect::<Vec<_>>(),
            [
                [1, 0],
                [1, 1],
                [2, 0],
                [2, 1],
                [1, 6],
                [1, 5],
                [2, 6],
                [2, 5]
            ]
        );
        assert_eq!(
            origins(0, true).unwrap(),
            [([11, 0], [10, 5]), ([11, 6], [10, 1])]
        );
        let map = Map::new(vec![man(0, 0, [10, 0], "cm"), man(0, 1, [9, 0], "cm")], 0).unwrap();
        let list = find_kick(
            &map,
            0,
            Find {
                wall: Some([10, 1]),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            list.iter().map(|c| c.p0).collect::<Vec<_>>(),
            [[10, 0], [9, 1], [10, 6], [10, 5], [9, 6], [9, 5]]
        );
        assert_eq!(list[0].chance, 101f32 / 115.);
        let fixed = find_kick(
            &map,
            0,
            Find {
                fixed_position: true,
                use_chance: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(fixed.len(), 1);
        assert_eq!((fixed[0].aim, fixed[0].chance), (15., 1.));
    }
    #[test]
    fn ai_headers_keep_near_deep_occupant_order_and_the_object_comparison_quirk() {
        for team in 0..2 {
            let (map, c) = fixture(team);
            let indices = headers(&map, c)
                .unwrap()
                .iter()
                .map(|(i, _)| *i)
                .collect::<Vec<_>>();
            assert_eq!(indices, [4, 3, 1, 2]);
            let before = serde_json::to_value(&map).unwrap();
            let r = trace(&map, c, &Default::default()).unwrap();
            let flight = (101f32 / 115.) * (1. - 49f32 / 63.);
            let expected = (((26f32 / 25.) * (26f32 / 40.)) * flight
                + ((49f32 / 48.) * (49f32 / 63.)) * flight)
                + ((33f32 / 32.) * (33f32 / 47.)) * flight;
            assert_eq!(r.chance, expected);
            assert_eq!(r.bounce, 1.);
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
            let out = plan::evaluate(
                &mut map.clone(),
                &[Item::Crossing(c)],
                &plan::Context {
                    points: 3.,
                    initial_ball: c.p0,
                    focal_player: 0,
                    flight: Default::default(),
                    skill: None,
                    capture: None,
                },
            )
            .unwrap();
            assert_eq!(out.features.kick, expected);
            assert_eq!(out.features.bounce, 1.);
            assert_eq!(out.features.chance, 1.);
            assert_eq!(out.features.act, 2.);
            let portable =
                crate::native_ai_adapter::portable_action(10., &[Item::Crossing(c)]).unwrap();
            assert!(
                matches!(portable.commands.as_slice(), [crate::native_ai_runtime::Command::Play {native_id, origin, target, via: None}]
                if native_id == "crossing" && *origin == c.p0 && *target == c.p1)
            );
        }
    }
    #[test]
    fn corner_flag_is_distinct_from_corner_restart_and_marking_uses_original_header_square() {
        let (map, mut c) = fixture(0);
        c.state.carrier = None;
        assert_eq!(trace(&map, c, &Default::default()).unwrap().chance, -1.);
        let restart = flight::Context {
            corner_kick: true,
            ..Default::default()
        };
        assert_eq!(trace(&map, c, &restart).unwrap().chance, -1.);
        c.state.corner = true;
        let plain = trace(&map, c, &restart).unwrap().chance;
        let cover = flight::Context {
            covers: vec![flight::Cover {
                source: 4,
                target: 1,
                position: [9, 3],
            }],
            ..Default::default()
        };
        let marked = trace(&map, c, &cover).unwrap().chance;
        let reduction = ((49f32 / 48.) * ((49f32 / 63.) * (101f32 / 200.)))
            * ((101f32 / 115.) * (1. - 49f32 / 63.));
        assert!((plain - marked - reduction).abs() < 1e-6);
    }
    #[test]
    fn keeper_calculation_rebuilds_a_copy_from_its_own_base_and_ordered_patches() {
        let mut map =
            Map::new(vec![man(0, 0, [10, 0], "cm"), man(1, 0, [11, 3], "gk")], 0).unwrap();
        assert!(keeper_potential(&map, 1)
            .unwrap_err()
            .contains("environment"));
        let keeper = &mut map.players[1].values;
        keeper
            .member_mut("talent")
            .unwrap()
            .put("out_gk", Value::Number(2.))
            .unwrap();
        for key in ["param", "skill", "talent", "skill2", "skill_info"] {
            let value = keeper.required(key).unwrap().clone();
            keeper.member_mut("base").unwrap().put(key, value).unwrap();
        }
        keeper
            .member_mut("base")
            .unwrap()
            .member_mut("param")
            .unwrap()
            .put("cont", Value::Number(0.5))
            .unwrap();
        keeper
            .member_mut("param")
            .unwrap()
            .put("cont", Value::Number(9.))
            .unwrap();
        keeper.put("action_skill", Value::Number(99.)).unwrap();
        map.refresh = Some(crate::native_ai_map::Refresh {
            weather: "normal".into(),
            genius_factor: 3.,
            red_cards: [0, 0],
            patches: vec![
                vec![],
                vec![crate::match_attributes::Patch {
                    modeled: true,
                    attribute_delta: [0., 0., 0., 20.],
                    passive_skill_delta: 2.,
                    ..Default::default()
                }],
            ],
        });
        let before = serde_json::to_value(&map).unwrap();
        assert_eq!(keeper_potential(&map, 1).unwrap(), 70. + 8. * 12.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    fn context() -> crate::native_ai_attack::Context {
        crate::native_ai_attack::Context {
            actor: 0,
            keeper: 1,
            carrier: Some(0),
            out_kick: false,
            first_move: false,
            breach_kick: false,
            trick_used: false,
            corner_kick: false,
            enable_skill: false,
            use_kick: true,
            use_corner_kick: true,
            wall: None,
            walls: vec![],
            age: 0.,
            local: None,
        }
    }
    #[test]
    fn helper_destinations_use_fixed_empty_list_and_ordinary_join_range() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let empty = [mirror([10, 2]), mirror([9, 2]), mirror([8, 2])];
            assert!(improves_help(team, mirror([7, 2]), mirror([6, 2]), &empty).unwrap());
            assert!(improves_help(team, mirror([8, 2]), mirror([9, 2]), &empty).unwrap());
            assert!(!improves_help(team, mirror([9, 2]), mirror([8, 2]), &empty).unwrap());
            let map = Map::new(
                vec![
                    man(team, 0, mirror([10, 0]), "cm"),
                    man(team, 1, mirror([8, 3]), "lm"),
                ],
                team,
            )
            .unwrap();
            let cross = find_kick(
                &map,
                0,
                Find {
                    fixed_position: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .remove(0);
            let original = vec![Item::Crossing(cross)];
            let mut settings = plan::Context {
                points: 2.,
                initial_ball: cross.p0,
                focal_player: 0,
                flight: Default::default(),
                skill: None,
                capture: None,
            };
            let before = serde_json::to_value(&map).unwrap();
            let out = insert_help(&map, &[original.clone()], &[1], &settings, 0.).unwrap();
            assert!(out.len() > 1);
            assert!(out.iter().skip(1).all(|p| matches!(p.as_slice(), [Item::Movement(m), Item::Crossing(_)]
                if (m.movement.p1[0]-m.movement.p0[0]).abs().max((m.movement.p1[1]-m.movement.p0[1]).abs()) <= 1)));
            assert!(!out.iter().skip(1).any(
                |p| matches!(p.first(), Some(Item::Movement(m)) if m.movement.p1 == mirror([10, 3]))
            ));
            settings.points = 1.;
            assert_eq!(
                insert_help(&map, &[original], &[1], &settings, 0.)
                    .unwrap()
                    .len(),
                1
            );
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        }
    }
    #[test]
    fn crossing_priorities_keep_pass_and_header_sorts_independent() {
        let mut map = Map::new(
            vec![
                man(0, 0, [10, 0], "cm"),
                man(0, 1, [9, 3], "cm"),
                man(0, 2, [8, 3], "cm"),
                man(0, 3, [3, 3], "cm"),
                man(0, 4, [0, 3], "gk"),
            ],
            0,
        )
        .unwrap();
        for (i, pass) in [(1, 2.), (2, 2.), (3, 5.)] {
            map.players[i]
                .values
                .member_mut("param")
                .unwrap()
                .put("pass", Value::Number(pass))
                .unwrap();
        }
        head(&mut map, 1, 1.);
        head(&mut map, 2, 3.);
        map.players[4].values.put("on", Value::Number(0.)).unwrap();
        let order = priorities(&map, Some(0), None).unwrap();
        assert_eq!(order.crossers, [0, 3, 1, 2]);
        assert_eq!(order.helpers, [2, 1]);
        let selected = priorities(&map, Some(0), Some(4)).unwrap();
        assert_eq!(selected.crossers, [4]);
        assert_eq!(selected.helpers, order.helpers);
    }
    #[test]
    fn helper_second_loop_leaves_native_current_player_for_later_first_joins() {
        let map = Map::new(
            vec![
                man(0, 0, [10, 0], "cm"),
                man(0, 1, [9, 1], "cm"),
                man(0, 2, [8, 3], "cm"),
            ],
            0,
        )
        .unwrap();
        let cross = find_kick(
            &map,
            0,
            Find {
                fixed_position: true,
                ..Default::default()
            },
        )
        .unwrap()
        .remove(0);
        let settings = plan::Context {
            points: 3.,
            initial_ball: cross.p0,
            focal_player: 0,
            flight: Default::default(),
            skill: None,
            capture: None,
        };
        let out =
            insert_help(&map, &[vec![Item::Crossing(cross)]], &[1, 2], &settings, 0.).unwrap();
        assert!(
            matches!(out[1].as_slice(), [Item::Movement(m), Item::Crossing(_)] if m.movement.p0 == [9, 1] && m.movement.p1 == [10, 2])
        );
        let stale = out.iter().find(|p| matches!(p.as_slice(), [Item::Movement(first), Item::Movement(second), Item::Crossing(_)]
            if first.movement.p0 == [8, 3] && first.movement.p1 == [9, 2] && second.movement.p0 == [8, 3] && second.movement.p1 == [9, 3])).unwrap();
        assert!(
            plan::evaluate(&mut map.clone(), stale, &settings)
                .unwrap()
                .failed
        );
    }
    #[test]
    fn crossing_process_keeps_preliminary_sort_order_and_has_no_third_layer() {
        let map = Map::new(vec![man(0, 0, [10, 0], "cm"), man(1, 0, [0, 3], "gk")], 0).unwrap();
        let c = context();
        let mut targets = find_kick(
            &map,
            0,
            Find {
                state: State {
                    carrier: Some(0),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .unwrap();
        targets.sort_by(|a, b| b.chance.partial_cmp(&a.chance).unwrap());
        let targets = targets
            .into_iter()
            .map(|c| crate::native_ai_attack::Candidate {
                action: crate::native_ai_attack::Action::Crossing,
                origin: c.p0,
                chance: c.chance,
                bonus: 0.,
                item: Item::Crossing(c),
            })
            .collect::<Vec<_>>();
        let mut rng = crate::draw_forecast::Generator::from_native_seed(42);
        let mut expected_rng = rng.clone();
        let expected = crate::native_ai_attack::same_player_short(
            &map,
            &c,
            &targets,
            3.,
            0,
            &mut expected_rng,
        )
        .unwrap();
        let out = process_man(
            &map,
            &c,
            crate::native_ai_attack::Process {
                points: 3.,
                ball_position: [10, 0],
                take_check_list: &[],
                thrower: None,
            },
            false,
            &Default::default(),
            &mut rng,
        )
        .unwrap();
        let ids = |plans: &[Vec<Item>]| {
            plans
                .iter()
                .map(|p| {
                    p.iter()
                        .map(|i| {
                            let step = plan::ranking_step(*i);
                            (step.action, step.destination)
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&out.plans), ids(&expected.plans));
        assert!(out.plans.iter().any(|p| p.len() == 3));
        assert!(out.plans.iter().all(|p| p.len() <= 3));
        assert_eq!(out.raw, expected.raw);
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&expected_rng).unwrap()
        );
    }
    #[test]
    fn crossing_pickup_uses_full_budget_and_final_scoring_rejects_over_budget_plans() {
        let map = Map::new(vec![man(0, 0, [10, 0], "cm"), man(1, 0, [0, 3], "gk")], 0).unwrap();
        let mut c = context();
        c.carrier = None;
        let setup = crate::native_ai_attack::Process {
            points: 1.,
            ball_position: [10, 1],
            take_check_list: &[0],
            thrower: None,
        };
        let mut rng = crate::draw_forecast::Generator::from_native_seed(42);
        let out = process_man(&map, &c, setup, false, &Default::default(), &mut rng).unwrap();
        assert!(!out.raw.is_empty());
        assert!(out.plans.iter().any(|p| matches!(p.as_slice(), [Item::Movement(m), Item::Crossing(c)] if !m.movement.carries_ball && c.p0 == [10, 1])));
        assert!(out.plans.iter().all(|p| crate::native_ai_trace::plan_stat(
            &p.iter().map(plan::command).collect::<Vec<_>>(),
            1.
        )
        .unwrap()));
        let ordinary =
            crate::native_ai_attack::process_man(&map, &c, setup, &Default::default(), &mut rng)
                .unwrap();
        assert!(ordinary.routes.plans.is_empty());
        assert!(ordinary.routes.raw.is_empty());
        c.carrier = Some(0);
        c.out_kick = true;
        let before = serde_json::to_value(&rng).unwrap();
        let rejected = process_man(&map, &c, setup, false, &Default::default(), &mut rng).unwrap();
        assert!(rejected.raw.is_empty() && rejected.plans.is_empty());
        assert_eq!(serde_json::to_value(&rng).unwrap(), before);
    }
}
