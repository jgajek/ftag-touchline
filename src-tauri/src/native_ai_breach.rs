//! Installed ai/breach setup_kick/find_kick/process_man and setup_defend.
//! Setup candidates contain virtual selections; only the chosen placement is
//! executed by input_logic, which replans at the next setup decision.
use crate::{
    format::Result,
    native_ai_environment::Environment,
    native_ai_map::{attributes, position, Map},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Ranked},
    native_ai_values::Category,
    roster::Value,
};
#[derive(Clone, Copy)]
pub struct Breach {
    pub wall: [i32; 2],
    pub move_count: u32,
}
pub struct Found {
    pub ranked: Vec<Ranked<Item>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
fn role(v: &Value) -> Result<&str> {
    v.required("role")?
        .text()
        .ok_or("Invalid native free-kick role".into())
}
fn set_position(map: &mut Map, actor: usize, at: [i32; 2]) -> Result<()> {
    map.players[actor]
        .values
        .put("p", Value::Vector(at.map(|v| v as f32).to_vec()))
}
fn selection(map: &Map, actor: usize, at: [i32; 2], defense: f32) -> Item {
    Item::Select {
        player: map.players[actor].field_id,
        at,
        extra: 0.,
        defense,
    }
}
struct Processed {
    plans: Vec<Vec<Item>>,
    focal: usize,
}
fn process_man(
    map: &Map,
    env: &Environment,
    actor: usize,
    passers: &[usize],
    init_breach: bool,
) -> Result<Processed> {
    use crate::{
        native_ai_attack as attack,
        native_ai_menu::{MovementHost, PassHost},
        native_ai_merge as merge,
    };
    let mut c = env.attack(map, actor)?;
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    let maximum = if init_breach {
        [goal[0] - if map.own_team == 0 { 1 } else { -1 }, 3]
    } else {
        attack::attack_maximum(map, &c)?
    };
    let actions = attack::gather(map, &c)?;
    let free = if c.carrier.is_some() {
        position(&map.players[*passers.first().ok_or("Missing native free-kick passer")?].values)?
    } else {
        env.context.ball_position
    };
    let select = selection(map, actor, free, 0.);
    let mut plans = vec![];
    let mut focal = actor;
    let mut flight = env.flight(map)?;
    flight.init_breach = init_breach;
    let host = PassHost {
        movement: MovementHost {
            enable_skill: c.enable_skill,
            age: 0.,
            local: c.local.clone(),
        },
        flight,
        thrower: c.carrier,
        wall: c.wall,
    };
    for level in 0..=2 {
        focal = actor;
        let mut projected = map.clone();
        // Native temporarily changes the object position, without changing
        // occupancy or enqueueing a trace move, for origin/chance enumeration.
        set_position(&mut projected, actor, free)?;
        c.actor = actor;
        let mut kicks = attack::find_kick(&projected, &c, &actions, level, true)?;
        kicks.sort_by(|a, b| {
            b.chance
                .partial_cmp(&a.chance)
                .expect("finite free-kick origin score")
        });
        if map.players[actor].values.required("on")?.truthy() && c.carrier.is_none() {
            for kick in &kicks {
                if Some(kick.origin) == c.wall || kick.origin != free {
                    continue;
                }
                let mut item = kick.item;
                if let Item::Shot(ref mut shot) = item {
                    shot.free_kick = true;
                }
                plans.push(vec![select, item]);
            }
        }
        for &passer in passers.iter().take(3) {
            if passer == actor {
                continue;
            }
            focal = passer;
            let mut board = map.clone();
            set_position(&mut board, passer, free)?;
            for kick in &kicks {
                if Some(kick.origin) == c.wall
                    || kick.origin == free
                    || (kick.origin[0] - maximum[0]) * if map.own_team == 0 { 1 } else { -1 } > 0
                {
                    continue;
                }
                let receiver = selection(map, actor, kick.origin, 0.);
                // Native leaves base.man=man1 here. merge_pass therefore
                // receives the passer as BOTH src and current recipient,
                // retaining its zero-distance ordinary-pass alternatives.
                let merged = merge::merge_pass(
                    &board,
                    &host,
                    passer,
                    passer,
                    &[vec![kick.item]],
                    0,
                    false,
                    merge::Flags {
                        first_move: c.first_move,
                        out_kick: c.out_kick,
                    },
                )?;
                for suffix in merged {
                    let mut plan = vec![];
                    if map.players[passer].values.required("on")?.truthy() {
                        plan.push(selection(map, passer, free, 0.));
                    }
                    plan.push(receiver);
                    plan.extend(suffix);
                    plans.push(plan);
                }
            }
        }
    }
    Ok(Processed { plans, focal })
}
pub fn find_kick(
    map: &Map,
    env: &Environment,
    breach: Breach,
    selected: Option<usize>,
    init_breach: bool,
) -> Result<Found> {
    let local = env.local(map)?;
    let mut shooters = vec![];
    let mut passers = vec![];
    for (i, m) in map.players.iter().enumerate() {
        if m.field_id / 100 != map.own_team as u32
            || !m.values.required("on")?.truthy()
            || matches!(role(&m.values)?, "gk" | "df")
        {
            continue;
        }
        let a = attributes(&m.values)?;
        let skill = m.values.required("skill")?;
        shooters.push((
            i,
            ((a[0] + a[3] * 0.5) + skill.required("cnk")?.number()?)
                + skill.required("atr")?.number()?,
        ));
        passers.push((
            i,
            (a[1] + skill.required("pfw")?.number()?) + skill.required("fps")?.number()?,
        ));
    }
    shooters.sort_by(|a, b| b.1.total_cmp(&a.1));
    passers.sort_by(|a, b| b.1.total_cmp(&a.1));
    let order = selected
        .map(|i| vec![i])
        .unwrap_or_else(|| shooters.into_iter().map(|k| k.0).collect());
    let passers = local.ball[map.own_team as usize]
        .map(|i| vec![i])
        .unwrap_or_else(|| passers.into_iter().map(|k| k.0).collect());
    if order.iter().any(|&i| {
        map.players
            .get(i)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
    }) {
        return Err("Invalid native free-kick selected player".into());
    }
    let remove = if breach.move_count < 4 {
        map.players
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                (m.field_id / 100 != map.own_team as u32
                    && m.values.member("on").is_some_and(Value::truthy)
                    && matches!(
                        m.values.member("role").and_then(Value::text),
                        Some("df" | "mf")
                    ))
                .then_some(i)
            })
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    let mut board = map.clone();
    board.initialize_reserved(&remove)?;
    let mut ranked = vec![];
    for actor in order {
        board.revert(None)?;
        let generated = process_man(&board, env, actor, &passers, init_breach)?;
        if generated.plans.is_empty() {
            continue;
        }
        let mut settings = env.plan(&board, generated.focal, 2.)?;
        settings.flight.init_breach = init_breach;
        let r = &env.context.restarts[map.own_team as usize];
        let scored = plan::rank(
            &mut board,
            &generated.plans,
            &settings,
            rank::Context {
                category: Category::Kick,
                turn_left: crate::native_ai::time_info(env.context, map.own_team)?.turn_left,
                own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                restart: rank::Restart {
                    corner: r.corner,
                    breach: r.free_kick,
                    out: r.throw_in,
                },
            },
        )?;
        let done = scored
            .first()
            .is_some_and(|p| p.value > rank::kick_maximum());
        ranked.extend(scored);
        if done {
            break;
        }
    }
    rank::sort_list4(&mut ranked);
    Ok(Found {
        ranked,
        raw: vec![],
        reject: false,
    })
}
fn defense_map(map: &Map, ranked: &[Ranked<Item>]) -> Result<crate::native_ai_defense::Grid> {
    let mut grid = [[0f32; 7]; 12];
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    for row in ranked {
        let Some(item) = row.steps.last().and_then(|s| s.payload) else {
            continue;
        };
        let action = crate::native_ai_adapter::portable_action(row.value, &[item])?;
        let Some(crate::native_ai_runtime::Command::Play { origin, .. }) = action.commands.first()
        else {
            return Err("Native breach map terminal is not a kick".into());
        };
        for p in std::iter::once(*origin).chain(crate::movement::trace(*origin, goal)) {
            grid[p[0] as usize][p[1] as usize] = grid[p[0] as usize][p[1] as usize].max(row.value);
        }
    }
    Ok(grid)
}
pub fn setup_defend(
    map: &Map,
    env: &Environment,
    breach: Breach,
    selected: Option<usize>,
    points: f32,
) -> Result<Found> {
    let inverse0 = crate::native_ai_environment::inverted(map)?;
    let mut players = inverse0.players.clone();
    for m in &mut players {
        m.values.put("on", Value::Number(1.))?;
    }
    let mut inverse = Map::new(players, inverse0.own_team)?;
    inverse.refresh = inverse0.refresh;
    inverse.wall_squares = inverse0.wall_squares;
    inverse.initialize(&[])?;
    let kick = find_kick(&inverse, env, breach, None, true)?;
    let grid = defense_map(&inverse, &kick.ranked)?;
    let d = if map.own_team == 0 { 1 } else { -1 };
    let area = [if map.own_team == 0 { 1 } else { 10 }, 3];
    let penalty = [area, [area[0], 2], [area[0], 4]];
    let mut order = vec![];
    for (i, m) in map.players.iter().enumerate() {
        if m.field_id / 100 != map.own_team as u32
            || !m.values.required("on")?.truthy()
            || role(&m.values)? == "gk"
            || penalty.contains(&position(&m.values)?)
        {
            continue;
        }
        order.push((i, attributes(&m.values)?[2]));
    }
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let order = selected
        .map(|i| vec![i])
        .unwrap_or_else(|| order.into_iter().map(|k| k.0).collect());
    let mut destinations = penalty.to_vec();
    let wall_value = grid
        .get(breach.wall[0] as usize)
        .and_then(|r| r.get(breach.wall[1] as usize))
        .copied()
        .ok_or("Native free-kick wall outside board")?;
    let better = (-1..=1).any(|dx| {
        (-1..=1).any(|dy| {
            let p = [breach.wall[0] + dx, breach.wall[1] + dy];
            (0..12).contains(&p[0])
                && (0..7).contains(&p[1])
                && ((1..11).contains(&p[0]) || p[1] == 3)
                && grid[p[0] as usize][p[1] as usize] > wall_value
        })
    });
    if !better {
        destinations.push(breach.wall);
    }
    let mut board = map.clone();
    board.initialize(&[])?;
    let ball = env.context.ball_position;
    let mut plans = vec![];
    for actor in order {
        let m = board
            .players
            .get(actor)
            .filter(|m| m.field_id / 100 == map.own_team as u32)
            .ok_or("Invalid native defending placement player")?;
        let attack = crate::native_math::round(attributes(&m.values)?[2] * 100.);
        for &p in &destinations {
            if p == ball || p == position(&m.values)? || board.at(p).is_some() && p != breach.wall {
                continue;
            }
            plans.push(vec![selection(
                &board,
                actor,
                p,
                attack + grid[p[0] as usize][p[1] as usize],
            )]);
        }
    }
    let actor = board
        .players
        .iter()
        .position(|m| m.field_id / 100 == map.own_team as u32)
        .ok_or("Missing native defending team")?;
    let r = &env.context.restarts[map.own_team as usize];
    let ranked = plan::rank(
        &mut board,
        &plans,
        &env.plan(map, actor, points)?,
        rank::Context {
            category: Category::BreachDefend,
            turn_left: crate::native_ai::time_info(env.context, map.own_team)?.turn_left,
            own_goal: [if d == 1 { 0 } else { 11 }, 3],
            restart: rank::Restart {
                corner: r.corner,
                breach: r.free_kick,
                out: r.throw_in,
            },
        },
    )?;
    Ok(Found {
        ranked,
        raw: vec![],
        reject: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (crate::discipline::Captured, crate::play_calculator::Scene) {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_reflect = None;
        c.ball_position = [9, 3];
        for r in &mut c.restarts {
            r.ball_slot = -1;
            r.pressing = Some(vec![]);
            r.corner_cover = Some(vec![]);
            r.capture_gk_used = Some(false);
            r.trick_used = Some(0);
        }
        for p in &mut s.players {
            if p.id == 101 {
                p.x = 11;
                p.y = 6;
            }
        }
        (c, s)
    }
    #[test]
    fn loose_free_kick_selects_before_shooting_without_mutating_inputs() {
        let (c, s) = fixture();
        let env = Environment {
            scene: &s,
            context: &c,
        };
        let map = Map::from_match(&s, &c, 0).unwrap();
        let actor = map.players.iter().position(|p| p.field_id == 2).unwrap();
        let before = serde_json::to_value((&s, &c, &map)).unwrap();
        let generated = process_man(&map, &env, actor, &[actor], false).unwrap();
        assert!(!generated.plans.is_empty());
        for row in &generated.plans {
            assert!(matches!(
                row[0],
                Item::Select {
                    player: 2,
                    at: [9, 3],
                    ..
                }
            ));
            if let Item::Shot(shot) = row[1] {
                assert!(shot.free_kick);
            }
        }
        let out = find_kick(
            &map,
            &env,
            Breach {
                wall: [8, 3],
                move_count: 4,
            },
            Some(actor),
            false,
        )
        .unwrap();
        assert!(!out.ranked.is_empty());
        assert!(out.raw.is_empty());
        assert!(out
            .ranked
            .iter()
            .all(|r| matches!(r.steps[0].payload, Some(Item::Select { .. }))));
        assert_eq!(serde_json::to_value((&s, &c, &map)).unwrap(), before);
    }
    #[test]
    fn defending_placements_rank_attack_and_shot_lane_threat() {
        let (c, s) = fixture();
        let env = Environment {
            scene: &s,
            context: &c,
        };
        let map = Map::from_match(&s, &c, 1).unwrap();
        let before = serde_json::to_value((&c, &s, &map)).unwrap();
        let out = setup_defend(
            &map,
            &env,
            Breach {
                wall: [8, 3],
                move_count: 0,
            },
            None,
            3.,
        )
        .unwrap();
        assert!(!out.ranked.is_empty());
        assert!(out.raw.is_empty());
        for row in &out.ranked {
            let Some(Item::Select {
                player,
                at,
                defense,
                ..
            }) = row.steps[0].payload
            else {
                panic!()
            };
            assert_eq!(player / 100, 1);
            assert!([[10, 3], [10, 2], [10, 4], [8, 3]].contains(&at));
            assert!(defense > 0.);
            let f = row.features.unwrap();
            assert_eq!(
                row.value,
                crate::native_ai_values::evaluate(
                    Category::BreachDefend,
                    f,
                    crate::native_ai::time_info(&c, 1).unwrap().turn_left
                )
                .unwrap()
            );
        }
        assert_eq!(serde_json::to_value((&c, &s, &map)).unwrap(), before);
    }
}
