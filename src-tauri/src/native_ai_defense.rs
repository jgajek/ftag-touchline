//! Installed improve_defense finder and its nested, RNG-consuming attacking
//! maps. These are native AI estimates, not perfect-forecast human objectives.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_attack as attack,
    native_ai_environment::{inverted, Environment},
    native_ai_map::{attributes, position, Map, Move},
    native_ai_menu::{MovementHost, PassHost},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Step},
    native_ai_reach as reach,
    native_ai_values::Category,
    roster::Value,
};
pub type Grid = [[f32; 7]; 12];
type Plans = Vec<Vec<Step<Item>>>;
pub struct Found {
    pub ranked: Vec<rank::Ranked<Item>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
fn distance(a: [i32; 2], b: [i32; 2]) -> i32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
}
fn original(map: &Map, actor: usize) -> Result<[i32; 2]> {
    let m = &map.players[actor];
    match m.values.required("p0")? {
        Value::Vector(v) if v.len() == 2 => Ok([v[0] as i32, v[1] as i32]),
        _ => Err("Missing native initial defensive position".into()),
    }
}
pub fn gather(
    map: &Map,
    env: &Environment,
    selected: Option<&[usize]>,
    corner: bool,
    rng: &mut Generator,
) -> Result<(Grid, Vec<u32>)> {
    let mut grid = [[0.; 7]; 12];
    let mut raw = vec![];
    let local = env.local(map)?;
    let own = map.own_team as usize;
    let r = &env.context.restarts[own];
    let Some(source) = local.ball[own] else {
        return Ok((grid, raw));
    };
    let depth = if r.throw_in || corner { 1 } else { 2 };
    let order = if let Some(list) = selected.filter(|s| !s.is_empty()) {
        list.to_vec()
    } else {
        map.players
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.field_id / 100 == own as u32
                    && m.values.member("role").and_then(Value::text) != Some("gk")
                    && (r.throw_in
                        || r.corner
                        || m.values.member("role").and_then(Value::text) != Some("df"))
            })
            .map(|(i, _)| i)
            .collect()
    };
    let mut next = rng.clone();
    let flight = env.flight(map)?;
    let wall = flight
        .walls
        .iter()
        .find(|w| map.players[w.player].field_id / 100 != own as u32)
        .map(|w| w.position);
    let mut host = PassHost {
        movement: MovementHost {
            enable_skill: crate::native_ai::time_info(env.context, map.own_team)?.enable_skill,
            age: 0.,
            local: Some(local),
        },
        flight,
        thrower: Some(source),
        wall,
    };
    let goal = [if own == 0 { 11 } else { 0 }, 3];
    for actor in order {
        let routes = reach::find_pass(
            map,
            reach::PassSearch {
                source,
                receiver: actor,
                depth,
                route_depth: 0,
                points: depth as f32,
                first_move: r.first_move,
                out_kick: r.throw_in,
                corner_kick: r.corner,
                maximum: None,
                force_move: false,
            },
            &mut next,
            &mut host,
        )?;
        raw.extend_from_slice(&routes.raw);
        // The native offside-map caller supplies defenders from the other side as
        // destinations. No own-team pass/carry can end with that recipient; native
        // identity filtering therefore removes every value, but reach draws remain.
        if map
            .players
            .get(actor)
            .is_none_or(|m| m.field_id / 100 != own as u32)
        {
            continue;
        }
        let c = env.attack(map, actor)?;
        let actions = attack::gather(map, &c)?;
        let mut values = routes.values;
        for level in 0..=2 {
            for item in attack::find_kick(map, &c, &actions, level, false)? {
                let at = item.origin;
                if item.chance <= 0. || values[at[0] as usize][at[1] as usize] <= 0. {
                    continue;
                }
                let prefix = &routes.plans[at[0] as usize][at[1] as usize]
                    .as_ref()
                    .ok_or("Missing native defensive pass plan")?
                    .commands;
                if reach::trace_plan_result(map, prefix, at)? != Some(actor) {
                    values[at[0] as usize][at[1] as usize] = 0.;
                    continue;
                }
                let score = values[at[0] as usize][at[1] as usize] * item.chance;
                for p in std::iter::once(at).chain(crate::movement::trace(at, goal)) {
                    grid[p[0] as usize][p[1] as usize] =
                        score.max(grid[p[0] as usize][p[1] as usize]);
                }
            }
        }
    }
    *rng = next;
    Ok((grid, raw))
}
fn df_score(map: &Map, actor: usize) -> Result<f32> {
    let v = &map.players[actor].values;
    let attack = crate::native_math::round(attributes(v)?[2] * 100.);
    let mut score = attack + v.required("skill")?.required("rlu")?.number()? * 20.;
    score += v.required("talent")?.required("head_play")?.number()? * 10.;
    match v.required("class")?.text() {
        Some("sw" | "cd") => score += 50.,
        Some("df" | "dm") => score += attack,
        _ => (),
    }
    match v.required("role")?.text() {
        Some("gk") => score = (score + attack * 4.) + 100.,
        Some("df") => score += 100.,
        Some("mf") => score += 50.,
        _ => (),
    }
    Ok(score)
}
fn threat(map: &Map, env: &Environment) -> Result<bool> {
    let d = if map.own_team == 0 { 1 } else { -1 };
    let other = 1 - map.own_team as usize;
    let mut value = false;
    for (i, m) in map
        .players
        .iter()
        .enumerate()
        .filter(|(_, m)| m.field_id / 100 == other as u32)
    {
        if m.values.required("role")?.text() != Some("fw") {
            continue;
        }
        let at = position(&m.values)?;
        let initial = original(map, i)?;
        if at == initial {
            continue;
        }
        if (at[0] - initial[0]) * d < 0 || env.context.restarts[other].ball_slot == 0 {
            value = true;
        }
    }
    Ok(value || env.context.restarts[other].throw_in)
}
fn ordered(
    map: &Map,
    designated: Option<usize>,
    relax: bool,
    selected: Option<usize>,
) -> Result<Vec<(usize, f32)>> {
    if let Some(i) = selected {
        if map
            .players
            .get(i)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
        {
            return Err("Invalid native defensive selected player".into());
        }
        return Ok(vec![(i, df_score(map, i)?)]);
    }
    let mut list = vec![];
    for (i, m) in map
        .players
        .iter()
        .enumerate()
        .filter(|(_, m)| m.field_id / 100 == map.own_team as u32)
    {
        if !m.values.required("on")?.truthy()
            || Some(i) == designated
            || m.values.required("role")?.text() == Some("fw")
        {
            continue;
        }
        if relax && position(&m.values)? == original(map, i)? {
            continue;
        }
        list.push((i, df_score(map, i)?));
    }
    list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    Ok(list)
}
fn path(
    map: &Map,
    actor: usize,
    destination: [i32; 2],
    depths: usize,
    ball: bool,
    env: &Environment,
    score: f32,
    defense: f32,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
    plans: &mut Plans,
) -> Result<()> {
    let mut host = MovementHost {
        enable_skill: crate::native_ai::time_info(env.context, map.own_team)?.enable_skill,
        age: 0.,
        local: Some(env.local(map)?),
    };
    // Both/all three searches happen before the first join is inspected.
    let mut reaches = vec![];
    for depth in 1..=depths {
        let routes = reach::find(map, actor, ball, depth, 3., rng, &mut host)?;
        raw.extend_from_slice(&routes.raw);
        reaches.push(routes);
    }
    for (i, r) in reaches.iter().enumerate() {
        if let Some(route) = r.join_exact(destination, i + 1)? {
            let mut steps = route
                .commands
                .iter()
                .map(|c| plan::ranking_step(c.payload))
                .collect::<Vec<_>>();
            let per = crate::native_math::round(score / steps.len() as f32);
            for step in &mut steps {
                step.overrides.extra = Some(per);
            }
            for step in steps.iter_mut().skip(1) {
                step.overrides.project = Some(true);
            }
            steps.last_mut().unwrap().overrides.defense = Some(defense);
            plans.push(steps);
            break;
        }
    }
    Ok(())
}
fn setup(map: &Map, actor: usize, p: [i32; 2], score: f32, defense: f32, plans: &mut Plans) {
    plans.push(vec![plan::ranking_step(Item::Select {
        player: map.players[actor].field_id,
        at: p,
        extra: score,
        defense,
    })]);
}
fn gate(
    map: &Map,
    env: &Environment,
    grid: &Grid,
    selected: Option<usize>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
    plans: &mut Plans,
) -> Result<()> {
    let own = map.own_team as usize;
    let d = if own == 0 { 1 } else { -1 };
    let goal = [if own == 0 { 0 } else { 11 }, 3];
    let p0 = [goal[0] + d, 3];
    let local = env.local(map)?;
    let designated = local.ball[own].or(local.ball[1 - own]);
    let targets = [
        p0,
        [p0[0], 4],
        [p0[0], 2],
        [p0[0] + d, 3],
        [p0[0] + d, 5],
        [p0[0] + d, 1],
    ];
    let weights = [1., 1., 1., 0.7, 0.7, 0.7];
    for (actor, score) in ordered(map, designated, false, selected)? {
        let at = position(&map.players[actor].values)?;
        let initial = original(map, actor)?;
        let keeper = map.players[actor].values.required("role")?.text() == Some("gk");
        let targets = if keeper { &[goal][..] } else { &targets[..] };
        if targets.contains(&at) {
            continue;
        }
        for (i, &p) in targets.iter().enumerate() {
            let mut score = score;
            if p == initial {
                score += 50.;
            }
            if p[1] == 3 {
                score += 10.;
            }
            let defense =
                (grid[p[0] as usize][p[1] as usize] + grid[goal[0] as usize][3]) * weights[i];
            if env.context.restarts[1 - own].throw_in {
                if map.at(p).is_some() {
                    continue;
                }
                setup(
                    map,
                    actor,
                    p,
                    score + (100. - 10. * distance(at, p) as f32),
                    defense,
                    plans,
                );
            } else {
                path(
                    map,
                    actor,
                    p,
                    2,
                    Some(actor) == designated,
                    env,
                    score,
                    defense,
                    rng,
                    raw,
                    plans,
                )?;
            }
        }
    }
    Ok(())
}
fn relax(
    map: &Map,
    env: &Environment,
    grid: &Grid,
    selected: Option<usize>,
    keep_gate: bool,
    keep_offside: bool,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
    plans: &mut Plans,
) -> Result<()> {
    let own = map.own_team as usize;
    let d = if own == 0 { 1 } else { -1 };
    let goal = [if own == 0 { 0 } else { 11 }, 3];
    let front = goal[0] + d;
    let local = env.local(map)?;
    let designated = local.ball[own].or(local.ball[1 - own]);
    for (actor, score) in ordered(map, designated, true, selected)? {
        let at = position(&map.players[actor].values)?;
        let p = original(map, actor)?;
        if at == p {
            continue;
        }
        if keep_offside && p[0] == front || keep_gate && at[0] == front && (2..=4).contains(&at[1])
        {
            continue;
        }
        let defense = grid[p[0] as usize][p[1] as usize] + grid[goal[0] as usize][3];
        if env.context.restarts[1 - own].throw_in {
            if map.at(p).is_none() {
                setup(
                    map,
                    actor,
                    p,
                    score + (100. - 10. * distance(at, p) as f32),
                    defense,
                    plans,
                );
            }
        } else {
            path(
                map,
                actor,
                p,
                3,
                Some(actor) == designated,
                env,
                score,
                defense,
                rng,
                raw,
                plans,
            )?;
        }
    }
    Ok(())
}
fn offside(
    map: &Map,
    env: &Environment,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
    plans: &mut Plans,
) -> Result<bool> {
    let own = map.own_team as usize;
    if env.context.restarts[1 - own].throw_in {
        return Ok(false);
    }
    let d = if own == 0 { 1 } else { -1 };
    let goal = [if own == 0 { 0 } else { 11 }, 3];
    let front = goal[0] + d;
    let local = env.local(map)?;
    let designated = local.ball[own].or(local.ball[1 - own]);
    let mut selected = vec![];
    let mut disabled = false;
    for y in [3, 4, 2] {
        if let Some(i) = map.at([front, y]) {
            if map.players[i].field_id / 100 != own as u32 {
                continue;
            }
            selected.push(i);
            if Some(i) == designated {
                disabled = true;
            }
            let at = position(&map.players[i].values)?;
            for other in map
                .players
                .iter()
                .filter(|m| m.field_id / 100 != own as u32)
            {
                if distance(at, position(&other.values)?) == 1 {
                    disabled = true;
                    break;
                }
            }
        }
    }
    if selected.is_empty() || disabled {
        return Ok(false);
    }
    let mut movers = vec![];
    for (i, m) in map
        .players
        .iter()
        .enumerate()
        .filter(|(_, m)| m.field_id / 100 == own as u32)
    {
        let at = position(&m.values)?;
        if m.values.required("role")?.text() == Some("gk") {
            if at != goal {
                return Ok(false);
            }
        } else if at[0] == front {
            if !m.values.required("on")?.truthy() {
                return Ok(false);
            }
            movers.push(i);
        }
    }
    if movers.len() as f32 > env.context.restarts[own].turns_remaining {
        return Ok(false);
    }
    let inverse = inverted(map)?;
    let ids = selected
        .iter()
        .map(|&i| map.players[i].field_id)
        .collect::<Vec<_>>();
    let selected = ids
        .iter()
        .map(|id| {
            inverse
                .players
                .iter()
                .position(|m| m.field_id == *id)
                .ok_or("Missing native offside-map identity".to_string())
        })
        .collect::<Result<Vec<_>>>()?;
    let (_, draws) = gather(&inverse, env, Some(&selected), false, rng)?;
    raw.extend(draws);
    let ys = [3, 2, 4, 1, 5, 0, 6];
    movers.sort_by_key(|&i| {
        ys.iter()
            .position(|&y| position(&map.players[i].values).is_ok_and(|p| p[1] == y))
            .unwrap_or(7)
    });
    let mut board = map.clone();
    board.initialize(&[])?;
    let mut steps = vec![];
    let mut previous = None;
    for actor in movers {
        let at = position(&board.players[actor].values)?;
        let mut host = MovementHost {
            enable_skill: crate::native_ai::time_info(env.context, map.own_team)?.enable_skill,
            age: 0.,
            local: Some(env.local(&board)?),
        };
        let routes = reach::find(
            &board,
            actor,
            Some(actor) == designated,
            1,
            1.,
            rng,
            &mut host,
        )?;
        raw.extend_from_slice(&routes.raw);
        for y in ys {
            let p = [at[0] + d, y];
            if let Some(path) = routes.join_exact(p, 1)? {
                previous = Some(
                    path.commands
                        .iter()
                        .map(|c| plan::ranking_step(c.payload))
                        .collect::<Vec<_>>(),
                );
                board.queue(Move::new(actor, at, p, true))?;
                board.update()?;
                break;
            }
        }
        let Some(path) = &previous else {
            return Ok(false);
        };
        // Native setValue targets a temporary numeric index and the mover list,
        // rather than a command. Those stores do not annotate the planned actions.
        steps.extend(path.clone());
    }
    if !steps.is_empty() {
        plans.push(steps);
    }
    Ok(true)
}
pub fn find(
    map: &Map,
    env: &Environment,
    points: f32,
    turn_left: f32,
    selected: Option<usize>,
    rng: &mut Generator,
) -> Result<Found> {
    let own = map.own_team as usize;
    let local = env.local(map)?;
    if env.context.ball_hand && local.ball[own].is_some() {
        return Ok(Found {
            ranked: vec![],
            raw: vec![],
            reject: true,
        });
    }
    let mut next = rng.clone();
    let mut raw = vec![];
    let inverse = inverted(map)?;
    let (grid, draws) = gather(&inverse, env, None, false, &mut next)?;
    raw.extend(draws);
    let mut plans = vec![];
    if threat(map, env)? {
        let offside = offside(map, env, &mut next, &mut raw, &mut plans)?;
        gate(map, env, &grid, selected, &mut next, &mut raw, &mut plans)?;
        if plans.is_empty() {
            relax(
                map, env, &grid, selected, true, offside, &mut next, &mut raw, &mut plans,
            )?;
        }
    } else {
        relax(
            map, env, &grid, selected, false, false, &mut next, &mut raw, &mut plans,
        )?;
    }
    let mut board = map.clone();
    board.initialize(&[])?;
    let actor = map
        .players
        .iter()
        .position(|m| m.field_id / 100 == own as u32)
        .ok_or("No native defensive player")?;
    let settings = env.plan(&board, actor, points)?;
    let ranked = plan::rank_with_rate(
        &mut board,
        &plans,
        &settings,
        rank::Context {
            category: Category::Defense,
            turn_left,
            own_goal: [if own == 0 { 0 } else { 11 }, 3],
            restart: Default::default(),
        },
        &mut |board, _, features| {
            board.update()?;
            let inverse = inverted(board)?;
            let (after, draws) = gather(&inverse, env, None, false, &mut next)?;
            raw.extend(draws);
            let value = ((20. * features.act) + features.extra) + features.defense
                - after[if own == 0 { 0 } else { 11 }][3];
            if !value.is_finite() {
                return Err("Native defensive score overflow".into());
            }
            Ok(value)
        },
    )?;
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
    fn fixture() -> (crate::discipline::Captured, crate::play_calculator::Scene) {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        c.ball_hand = false;
        c.ball_head = false;
        c.turn_state.as_mut().unwrap().ball_age = 1;
        for r in &mut c.restarts {
            r.pressing = Some(vec![]);
            r.capture_gk_used = Some(false);
            r.trick_used = Some(0);
            r.corner_cover=Some(vec![]);
        }
        (c, s)
    }
    #[test]
    fn no_possession_means_no_attacking_threat_map_or_private_draws() {
        let (mut c, s) = fixture();
        for r in &mut c.restarts {
            r.ball_slot = -1;
        }
        let map = Map::from_match(&s, &c, 0).unwrap();
        let env = Environment {
            scene: &s,
            context: &c,
        };
        let mut rng = Generator::from_native_seed(4);
        let before = serde_json::to_value(&rng).unwrap();
        let (grid, raw) = gather(&map, &env, None, false, &mut rng).unwrap();
        assert_eq!(grid, [[0.; 7]; 12]);
        assert!(raw.is_empty());
        assert_eq!(serde_json::to_value(&rng).unwrap(), before);
    }
    #[test]
    fn returning_to_shape_uses_nested_native_rate_and_preserves_the_capture() {
        let (mut c, mut s) = fixture();
        for r in &mut c.restarts {
            r.ball_slot = -1;
        }
        let p = s
            .players
            .iter_mut()
            .find(|p| p.team == 0 && !p.is_goalkeeper())
            .unwrap();
        p.x += 1;
        let before = serde_json::to_value((&s, &c)).unwrap();
        let map = Map::from_match(&s, &c, 0).unwrap();
        let env = Environment {
            scene: &s,
            context: &c,
        };
        let mut rng = Generator::from_native_seed(44);
        let out = find(&map, &env, 3., 4., None, &mut rng).unwrap();
        assert!(!out.reject);
        assert!(!out.ranked.is_empty());
        assert!(!out.raw.is_empty());
        let best = &out.ranked[0];
        let f = best.features.unwrap();
        assert_eq!(best.value, ((20. * f.act) + f.extra) + f.defense);
        assert_eq!(serde_json::to_value((&s, &c)).unwrap(), before);
    }
    #[test]
    fn native_df_priority_counts_universal_defense_twice() {
        let mut man = crate::native_ai_movement_extra::tests::man(0, 0, [4, 3], "df");
        man.values.put("role", Value::Text("df".into())).unwrap();
        let map = Map::new(vec![man], 0).unwrap();
        assert_eq!(df_score(&map, 0).unwrap(), 300.);
    }
}
