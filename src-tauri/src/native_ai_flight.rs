//! Native AI ground-pass and ordinary-shot flight estimates. This reproduces
//! action_kick.gather_df and ai/action_kick.trace_kick's probability heuristic;
//! it does not substitute seeded outcomes for the installed opponent policy.
use crate::{
    format::Result,
    native_ai_map::{attributes, position, Map, Move},
    roster::Value,
};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pass,
    Precision,
    Power,
}
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/native-ai-flight.json"))
            .expect("installed native flight definitions")
    })
}
fn parameters(action: Action) -> &'static serde_json::Value {
    &rules()["actions"][match action {
        Action::Pass => "action_pass",
        Action::Precision => "action_aim_kick",
        Action::Power => "action_strong_kick",
    }]
}
fn number(v: &serde_json::Value, key: &str) -> f32 {
    v[key].as_f64().expect("native flight parameter") as f32
}
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub player: usize,
    pub position: [i32; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Cover {
    pub source: usize,
    pub target: usize,
    pub position: [i32; 2],
}
#[derive(Clone, Default)]
pub struct Context {
    pub init_breach: bool,
    pub corner_kick: bool,
    pub walls: Vec<Wall>,
    pub covers: Vec<Cover>,
}
impl Context {
    /// Import native numeric slot references from a synchronized board. trace.init
    /// starts with init_breach=false; breach setup changes it at its own callback.
    pub fn from_match(map: &Map, captured: &crate::discipline::Captured) -> Result<Self> {
        let own = map.own_team as usize;
        if own > 1 {
            return Err("Invalid native flight import team".into());
        }
        let index = |id| {
            map.players
                .iter()
                .position(|m| m.field_id == id)
                .ok_or_else(|| format!("Missing native flight player slot {id}"))
        };
        let walls = captured.wall_members[1 - own]
            .iter()
            .map(|w| {
                Ok(Wall {
                    player: index(w.player)?,
                    position: w.position,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let covers = captured.restarts[1 - own]
            .corner_cover
            .as_ref()
            .ok_or("Native corner marking state was not captured")?
            .iter()
            .map(|c| {
                Ok(Cover {
                    source: index(c.source)?,
                    target: index(c.target)?,
                    position: c.p1,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            init_breach: false,
            corner_kick: captured.restarts[own].corner,
            walls,
            covers,
        })
    }
}
#[derive(Clone, Debug)]
pub struct Defender {
    pub player: usize,
    pub position: [i32; 2],
    pub direct: bool,
    pub moves: bool,
    /// Modified native normalized atak, including merged support contributions.
    pub attack: f32,
}
#[derive(Clone, Debug)]
pub struct Chain {
    pub defenders: Vec<Defender>,
    pub wall_block: Option<[i32; 2]>,
}
#[derive(Clone, Copy, Debug)]
pub struct Estimate {
    pub chance: f32,
    pub bounce: f32,
}
fn class(values: &Value) -> Result<&str> {
    values
        .required("class")?
        .text()
        .ok_or("Invalid native flight class".into())
}
fn valid(p: [i32; 2]) -> bool {
    (0..12).contains(&p[0]) && (0..7).contains(&p[1])
}
pub(crate) fn check_context(map: &Map, actor: usize, c: &Context) -> Result<u32> {
    let team = map
        .players
        .get(actor)
        .ok_or("Missing native flight actor")?
        .field_id
        / 100;
    for wall in &c.walls {
        if !valid(wall.position)
            || map
                .players
                .get(wall.player)
                .is_none_or(|m| m.field_id / 100 == team)
        {
            return Err("Invalid native opposing flight wall".into());
        }
    }
    for cover in &c.covers {
        if !valid(cover.position)
            || map
                .players
                .get(cover.source)
                .is_none_or(|m| m.field_id / 100 == team)
            || map
                .players
                .get(cover.target)
                .is_none_or(|m| m.field_id / 100 != team)
        {
            return Err("Invalid native flight marking record".into());
        }
    }
    Ok(team)
}
/// action_kick.gather_kick_block: reserve on-route and wall players before
/// inserting off-route supporters in native opponent-list order.
fn blocks(
    map: &Map,
    actor: usize,
    target: [i32; 2],
    action: Action,
    context: &Context,
) -> Result<(Vec<[i32; 2]>, Option<[i32; 2]>)> {
    let team = check_context(map, actor, context)?;
    let from = position(&map.players[actor].values)?;
    let path = crate::movement::trace(from, target);
    let mut used = vec![false; map.players.len()];
    for &p in &path {
        if let Some(i) = map.at(p) {
            if map.players[i].field_id / 100 != team {
                used[i] = true;
            }
        }
    }
    for wall in &context.walls {
        used[wall.player] = true;
    }
    let wall_position = context.walls.last().map(|w| w.position);
    let mut result = vec![];
    let mut wall_block = None;
    let kind = if action == Action::Pass {
        "pass"
    } else {
        "kick"
    };
    for p in path {
        result.push(p);
        if Some(p) == wall_position {
            wall_block = Some(p);
            break;
        }
        if map.at(p).is_some() {
            continue;
        }
        for (i, man) in map.players.iter().enumerate() {
            if man.field_id / 100 == team || used[i] {
                continue;
            }
            let at = position(&man.values)?;
            let star = man.values.required("class_star")?.number()?;
            let class = class(&man.values)?;
            let key = match class {
                "df" if star > 1. => "df",
                "df" if star == 1. => "df0",
                "sw" => "sw",
                "dm" => "dm",
                _ => "",
            };
            let mut range = rules()["class_intercept"][key][kind].as_f64().unwrap_or(0.) as i32;
            if class == "df" {
                range = i32::from(range != 0);
            }
            if matches!(class, "sw" | "dm")
                && !crate::match_attributes::class_zone(class, (man.field_id / 100) as u8, at)
            {
                range = 0;
            }
            if range == 0 {
                used[i] = true;
                continue;
            }
            if [0, 11].contains(&p[0]) || (at[0] - p[0]).abs().max((at[1] - p[1]).abs()) > range {
                continue;
            }
            if range > 1
                && crate::movement::trace(at, p).iter().any(|p| {
                    map.at(*p)
                        .is_some_and(|j| map.players[j].field_id / 100 == team)
                })
            {
                continue;
            }
            result.push(at);
            used[i] = true;
        }
    }
    Ok((result, wall_block))
}

pub fn gather(
    map: &Map,
    actor: usize,
    target: [i32; 2],
    action: Action,
    context: &Context,
) -> Result<Chain> {
    if !valid(target) {
        return Err("Invalid native flight target".into());
    }
    let (blocks, wall_block) = blocks(map, actor, target, action, context)?;
    let src = &map.players[actor];
    let team = src.field_id / 100;
    let from = position(&src.values)?;
    let path = crate::movement::trace(from, target);
    let mut direct = vec![false; map.players.len()];
    for p in path {
        if let Some(i) = map.at(p) {
            if map.players[i].field_id / 100 != team {
                direct[i] = true;
            }
        }
    }
    let keeper = map
        .players
        .iter()
        .enumerate()
        .find(|(_, m)| {
            m.field_id / 100 != team && m.values.member("role").and_then(Value::text) == Some("gk")
        })
        .map(|(i, _)| i);
    let am = action == Action::Pass
        && class(&src.values)? == "am"
        && crate::match_attributes::class_zone("am", team as u8, from);
    let param = parameters(action);
    let mut defenders: Vec<Defender> = vec![];
    let mut empty = None;
    let mut leader: Option<usize> = None;
    for p in blocks {
        let Some(i) = map.at(p) else {
            empty = Some(p);
            leader = None;
            continue;
        };
        let man = &map.players[i];
        if man.field_id / 100 == team {
            continue;
        }
        let mut attack = attributes(&man.values)?[2];
        let mut df0 = number(param, "df0");
        let mut df1 = number(param, "df1");
        if class(&man.values)? == "dm"
            && action == Action::Pass
            && crate::match_attributes::class_zone("dm", (man.field_id / 100) as u8, p)
        {
            df0 *= number(&rules()["class_intercept"]["dm"], "df0");
            df1 *= number(&rules()["class_intercept"]["dm"], "df1");
        }
        if keeper == Some(i) {
            attack *= number(param, "gk");
        }
        if am {
            attack *= number(rules(), "am_factor");
        }
        let is_direct = direct[i];
        let mut moves = false;
        let destination;
        if is_direct {
            if keeper != Some(i) {
                attack *= df0;
            }
            destination = p;
        } else {
            if keeper != Some(i) {
                attack = crate::native_math::round((attack * df1) * 100.) / 100.;
            }
            destination = empty.ok_or("Native support defender has no flight square")?;
            if let Some(old) = leader {
                let prior = &map.players[defenders[old].player].values;
                let prior_energy = prior.required("energy")?.number()?;
                let energy = man.values.required("energy")?.number()?;
                if prior_energy < energy || prior_energy == energy && defenders[old].attack < attack
                {
                    attack += defenders[old].attack;
                    defenders[old].attack = 0.;
                    defenders[old].moves = false;
                    moves = true;
                    leader = Some(defenders.len());
                } else {
                    defenders[old].attack += attack;
                    attack = 0.;
                }
            } else {
                leader = Some(defenders.len());
                moves = true;
            }
        }
        defenders.push(Defender {
            player: i,
            position: destination,
            direct: is_direct,
            moves,
            attack,
        });
    }
    Ok(Chain {
        defenders,
        wall_block,
    })
}
pub(crate) fn chance_action(map: &Map, p0: usize, p1: usize, a0: usize, a1: usize) -> Result<f32> {
    let v0 = crate::native_math::round(attributes(&map.players[p0].values)?[a0] * 100.).max(1.);
    let v1 = crate::native_math::round(attributes(&map.players[p1].values)?[a1] * 100.).max(1.);
    Ok((v0 + 1.) / (v0 + v1))
}
pub fn cover_chance(map: &Map, actor: usize, target: [i32; 2], context: &Context) -> Result<f32> {
    check_context(map, actor, context)?;
    let mut chance = 0.;
    for cover in context.covers.iter().filter(|c| c.position == target) {
        let one = chance_action(map, cover.source, cover.target, 3, 3)?;
        chance += (1. - chance) * one;
    }
    Ok(chance)
}
/// ai/action_kick.trace_kick or trace_corner_pass. Defender moves are queued
/// after rejecting a zero-valued support record, never applied immediately.
pub fn trace_flight(
    map: &mut Map,
    actor: usize,
    target: [i32; 2],
    action: Action,
    attack: f32,
    context: &Context,
    corner_pass: bool,
) -> Result<Estimate> {
    if !attack.is_finite() || attack < 0. {
        return Err("Invalid native flight attacking potential".into());
    }
    let chain = gather(map, actor, target, action, context)?;
    let mut result = Estimate {
        chance: 1.,
        bounce: 0.,
    };
    for d in chain.defenders {
        if !d.direct && d.attack == 0. {
            continue;
        }
        let man = &map.players[d.player];
        if context.init_breach
            && man.values.required("role")?.text() != Some("gk")
            && man.values.required("on")?.truthy()
        {
            continue;
        }
        let from = position(&man.values)?;
        let mut chance =
            (attack + 1.) / (attack + crate::native_math::round(d.attack * 100.).max(1.));
        if corner_pass {
            if let Some(mark) = context.covers.iter().find(|c| c.source == d.player) {
                let cover = chance_action(map, d.player, mark.target, 3, 3)?;
                chance = 1. - ((1. - cover) * (1. - chance));
            }
        }
        if d.moves {
            map.queue(Move::new(d.player, from, d.position, false))?;
        }
        result.chance *= chance;
        result.bounce = 1.;
    }
    Ok(result)
}

#[derive(Clone, Copy, Debug)]
pub struct Pass {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub chance: f32,
    pub chance_join: f32,
    pub chance_pass: f32,
}
/// ai/action_pass.join_pass. Receiver eligibility is checked by reach.expand_pass,
/// not by this joiner. Marking at the destination and along the route remains
/// separate from the defender flight trace used later to score the whole plan.
pub fn join_pass(
    map: &Map,
    actor: usize,
    target: [i32; 2],
    context: &Context,
) -> Result<Option<Pass>> {
    check_context(map, actor, context)?;
    if !valid(target) {
        return Err("Invalid native pass join target".into());
    }
    let from = position(&map.players[actor].values)?;
    let distance = (from[0] - target[0]).abs().max((from[1] - target[1]).abs());
    if distance > number(parameters(Action::Pass), "range") as i32 {
        return Ok(None);
    }
    let chance_join = 1. - cover_chance(map, actor, target, context)?;
    let mut chance_pass = 1.;
    if context.corner_kick {
        let path = crate::movement::trace(from, target);
        for p in path.iter().take(path.len().saturating_sub(1)) {
            for cover in context.covers.iter().filter(|c| c.position == *p) {
                let marking = chance_action(map, cover.source, cover.target, 3, 3)?;
                let passing = chance_action(map, actor, cover.source, 1, 2)?;
                chance_pass *= 1. - (marking * (1. - passing));
            }
        }
    }
    let chance = chance_join * chance_pass;
    if chance < 0.2 && !context.corner_kick {
        return Ok(None);
    }
    Ok(Some(Pass {
        p0: from,
        p1: target,
        chance,
        chance_join,
        chance_pass,
    }))
}
/// ai/action_pass.trace_pass, including the native corner correction's original
/// floating-point expression. This can be below zero and reject a plan.
pub fn trace_pass(map: &mut Map, candidate: Pass, context: &Context) -> Result<f32> {
    if [
        candidate.chance,
        candidate.chance_join,
        candidate.chance_pass,
    ]
    .iter()
    .any(|v| !v.is_finite())
    {
        return Err("Invalid native pass trace chance".into());
    }
    let actor = map
        .at(candidate.p0)
        .ok_or("Missing native pass trace actor")?;
    let attack = crate::native_math::round(attributes(&map.players[actor].values)?[1] * 100.);
    let flight = trace_flight(
        map,
        actor,
        candidate.p1,
        Action::Pass,
        attack,
        context,
        context.corner_kick,
    )?;
    let chance_pass = if context.corner_kick {
        1. - (((1. - candidate.chance_pass) + 1.) - flight.chance)
    } else {
        flight.chance
    };
    Ok(candidate.chance_join * chance_pass)
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub action: Action,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub free_kick: bool,
}
/// enum_aim_kick emits shooting ORIGINS, not playable moves. Reach/join routines
/// must establish how the ball reaches these squares; occupancy is not filtered.
pub fn shot_origins(map: &Map, actor: usize, action: Action, level: u8) -> Result<Vec<[i32; 2]>> {
    if action == Action::Pass || level > 2 {
        return Err("Invalid native shot-origin request".into());
    }
    let man = map
        .players
        .get(actor)
        .ok_or("Missing native shot-origin actor")?;
    let at = position(&man.values)?;
    let goal = [if man.field_id / 100 == 0 { 11 } else { 0 }, 3];
    let direction = if man.field_id / 100 == 0 { 1 } else { -1 };
    let range = number(parameters(action), "range") as i32;
    let mut result = vec![];
    let reachable = |p: [i32; 2]| (p[0] - goal[0]).abs().max((p[1] - goal[1]).abs()) <= range;
    if level == 0 {
        if reachable(at) {
            result.push(at);
        }
    } else if level == 1 {
        for dx in -1..=1 {
            for dy in -2..=2 {
                let p = [at[0] + dx, at[1] + dy];
                if (1..11).contains(&p[0]) && (0..7).contains(&p[1]) && p != at && reachable(p) {
                    result.push(p);
                }
            }
        }
    } else {
        for n in 1..=range {
            let x = goal[0] - direction * n;
            if (x - at[0]).abs() <= 1 {
                continue;
            }
            for dy in -2..=2 {
                let p = [x, at[1] + dy];
                if (0..7).contains(&p[1]) && p != at && reachable(p) {
                    result.push(p);
                }
            }
        }
    }
    Ok(result)
}
/// chance_aim_kick's preliminary origin score. It intentionally omits the
/// detailed flight, AM distance adjustment and free-kick wall calculations.
pub fn origin_chances(
    map: &Map,
    actor: usize,
    keeper: usize,
    origins: &[[i32; 2]],
    action: Action,
) -> Result<Vec<f32>> {
    if action == Action::Pass {
        return Err("Pass has no native shooting-origin score".into());
    }
    let man = map
        .players
        .get(actor)
        .ok_or("Missing native shooting-origin actor")?;
    let keeper = map
        .players
        .get(keeper)
        .ok_or("Missing native shooting-origin keeper")?;
    let goal = [if man.field_id / 100 == 0 { 11 } else { 0 }, 3];
    let v1 = crate::native_math::round(attributes(&keeper.values)?[2] * 100.);
    let source = attributes(&man.values)?[0];
    origins
        .iter()
        .map(|p| {
            if !valid(*p) {
                return Err("Invalid native shooting-origin coordinates".into());
            }
            let distance = (p[0] - goal[0]).abs().max((p[1] - goal[1]).abs());
            let rate = parameters(action)["p0%"]
                .get((distance - 1) as usize)
                .and_then(|v| v.as_f64())
                .ok_or("Invalid native shooting-origin distance")? as f32;
            let v0 = crate::native_math::round((source * rate) * 100.).max(1.);
            Ok((v0 + 1.) / (v0 + v1))
        })
        .collect()
}
/// ai/action_kick.trace_aim_kick, used by both ordinary shot types. The focal
/// player is base.man, which may differ from the player at the current origin.
pub fn trace_shot(
    map: &mut Map,
    shot: Shot,
    focal_player: usize,
    trace_age: f32,
    context: &Context,
) -> Result<Estimate> {
    if shot.action == Action::Pass || !trace_age.is_finite() || !valid(shot.p0) || !valid(shot.p1) {
        return Err("Invalid native shot trace".into());
    }
    let actor = map.at(shot.p0).ok_or("Missing native shot trace actor")?;
    if shot.action == Action::Precision {
        let focus = &map
            .players
            .get(focal_player)
            .ok_or("Missing native shot focal player")?
            .values;
        let patches = match focus.required("patch")? {
            Value::Object(v) | Value::Table(v) => v,
            _ => return Err("Invalid native shot patch list".into()),
        };
        if let Some((_, patch)) = patches
            .iter()
            .find(|(_, p)| p.member("id").and_then(Value::text) == Some("lofted_pass"))
        {
            if patch.required("action_age")?.number()? > trace_age {
                return Ok(Estimate {
                    chance: -1.,
                    bounce: 0.,
                });
            }
        }
    }
    let distance = (shot.p0[0] - shot.p1[0])
        .abs()
        .max((shot.p0[1] - shot.p1[1]).abs());
    let mut rate = parameters(shot.action)["p0%"]
        .get((distance - 1) as usize)
        .and_then(|v| v.as_f64())
        .ok_or("Invalid native shot trace distance")? as f32;
    let mut attack = attributes(&map.players[actor].values)?[0] * 100.;
    if shot.free_kick {
        attack *= 2.;
    }
    if class(&map.players[actor].values)? == "am" {
        rate = 1. - ((1. - rate) * 0.5);
    }
    attack = crate::native_math::round(attack * rate).max(1.);
    check_context(map, actor, context)?;
    let mut chance = 1.;
    if shot.free_kick {
        let mut defence = 0.;
        for wall in &context.walls {
            defence +=
                crate::native_math::round(attributes(&map.players[wall.player].values)?[2] * 100.)
                    .max(1.);
        }
        if defence != 0. {
            chance *= (attack + 1.) / (attack + defence);
        }
    }
    let flight = trace_flight(map, actor, shot.p1, shot.action, attack, context, false)?;
    Ok(Estimate {
        chance: chance * flight.chance,
        bounce: if shot.action == Action::Power {
            flight.bounce
        } else {
            0.
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_map::Man;
    fn man(team: u8, slot: usize, p: [i32; 2], class: &str, attack: f32) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text(class.into())).unwrap();
        values.put("class_star", Value::Number(2.)).unwrap();
        values
            .put(
                "role",
                Value::Text(if class == "gk" { "gk" } else { "df" }.into()),
            )
            .unwrap();
        values.put("energy", Value::Number(100.)).unwrap();
        for (key, v) in ["prec", "pass", "atak", "cont"]
            .into_iter()
            .zip([1., 1., attack, 1.])
        {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(v as f64))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    #[test]
    fn direct_flight_uses_native_ratio_product_and_keeps_unavailable_interceptors() {
        let mut first = man(1, 0, [6, 3], "df", 2.);
        first.values.put("on", Value::Number(0.)).unwrap();
        let mut map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm", 1.),
                man(0, 1, [8, 3], "cm", 1.),
                first,
                man(1, 1, [7, 3], "df", 3.),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let chain = gather(&map, 0, [8, 3], Action::Pass, &Context::default()).unwrap();
        assert_eq!(
            chain.defenders.iter().map(|d| d.player).collect::<Vec<_>>(),
            [2, 3]
        );
        assert!(chain.defenders.iter().all(|d| d.direct && !d.moves));
        let r = trace_flight(
            &mut map,
            0,
            [8, 3],
            Action::Pass,
            100.,
            &Context::default(),
            false,
        )
        .unwrap();
        assert_eq!(r.chance, (101f32 / 300.) * (101f32 / 400.));
        assert_eq!(r.bounce, 1.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn support_merges_in_list_order_and_only_the_energy_leader_moves() {
        let mut low = man(1, 0, [6, 2], "df", 1.);
        low.values.put("energy", Value::Number(40.)).unwrap();
        let mut map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm", 1.),
                man(0, 1, [8, 3], "cm", 1.),
                low,
                man(1, 1, [6, 4], "df", 2.),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let chain = gather(&map, 0, [8, 3], Action::Pass, &Context::default()).unwrap();
        assert_eq!(chain.defenders.len(), 2);
        assert_eq!(chain.defenders[0].attack, 0.);
        assert!(!chain.defenders[0].moves);
        assert_eq!(chain.defenders[1].attack, 1.5);
        assert!(chain.defenders[1].moves);
        let r = trace_flight(
            &mut map,
            0,
            [8, 3],
            Action::Pass,
            100.,
            &Context::default(),
            false,
        )
        .unwrap();
        assert_eq!(r.chance, 101f32 / 250.);
        assert_eq!(map.moves.len(), 1);
        assert_eq!(map.moves[0].player, 3);
        map.update().unwrap();
        assert_eq!(map.at([6, 3]), Some(3));
        assert!(!map.players[3].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn on_route_defender_is_reserved_before_adjacent_support_is_gathered() {
        let map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm", 1.),
                man(0, 1, [8, 3], "cm", 1.),
                man(1, 0, [7, 3], "df", 2.),
                man(1, 1, [6, 2], "df", 2.),
            ],
            0,
        )
        .unwrap();
        let chain = gather(&map, 0, [8, 3], Action::Pass, &Context::default()).unwrap();
        assert_eq!(
            chain
                .defenders
                .iter()
                .map(|d| (d.player, d.direct, d.position))
                .collect::<Vec<_>>(),
            [(3, false, [6, 3]), (2, true, [7, 3])]
        );
    }
    #[test]
    fn long_dm_interception_is_blocked_by_the_attacking_team() {
        let mut map = Map::new(
            vec![
                man(0, 0, [5, 0], "cm", 1.),
                man(0, 1, [7, 1], "cm", 1.),
                man(1, 0, [8, 2], "dm", 2.),
            ],
            0,
        )
        .unwrap();
        assert!(gather(&map, 0, [6, 0], Action::Pass, &Context::default())
            .unwrap()
            .defenders
            .is_empty());
        map.players[1]
            .values
            .put("p", Value::Vector(vec![3., 1.]))
            .unwrap();
        map.initialize(&[]).unwrap(); // Native backup restores the original position.
        assert!(gather(&map, 0, [6, 0], Action::Pass, &Context::default())
            .unwrap()
            .defenders
            .is_empty());
        let map = Map::new(
            vec![man(0, 0, [5, 0], "cm", 1.), man(1, 0, [8, 2], "dm", 2.)],
            0,
        )
        .unwrap();
        let chain = gather(&map, 0, [6, 0], Action::Pass, &Context::default()).unwrap();
        assert_eq!(chain.defenders.len(), 1);
        assert_eq!(chain.defenders[0].position, [6, 0]);
        assert_eq!(chain.defenders[0].attack, 2.);
    }
    #[test]
    fn am_and_dm_bonuses_are_applied_in_native_float_order() {
        let map = Map::new(
            vec![man(0, 0, [6, 3], "am", 1.), man(1, 0, [8, 3], "dm", 2.)],
            0,
        )
        .unwrap();
        let chain = gather(&map, 0, [8, 3], Action::Pass, &Context::default()).unwrap();
        assert_eq!(chain.defenders[0].attack, (2f32 * 0.4) * 2.);
        let chain = gather(&map, 0, [8, 3], Action::Power, &Context::default()).unwrap();
        assert_eq!(chain.defenders[0].attack, 2.);
    }
    #[test]
    fn keeper_uses_gk_scaling_and_breach_skips_only_available_outfield_defenders() {
        let mut map = Map::new(
            vec![
                man(0, 0, [8, 3], "cm", 1.),
                man(1, 0, [9, 3], "df", 2.),
                man(1, 1, [11, 3], "gk", 3.),
            ],
            0,
        )
        .unwrap();
        let ctx = Context {
            init_breach: true,
            ..Default::default()
        };
        let r = trace_flight(&mut map, 0, [11, 3], Action::Precision, 100., &ctx, false).unwrap();
        let v1 = crate::native_math::round((3f32 * 0.65) * 100.).max(1.);
        assert_eq!(r.chance, 101f32 / (100. + v1));
        map.players[1].values.put("on", Value::Number(0.)).unwrap();
        let r = trace_flight(&mut map, 0, [11, 3], Action::Precision, 100., &ctx, false).unwrap();
        assert_eq!(
            r.chance,
            (101f32 / (100. + crate::native_math::round((2f32 * 0.65) * 100.)))
                * (101f32 / (100. + v1))
        );
    }
    #[test]
    fn marking_join_and_corner_flight_use_distinct_native_estimates() {
        let mut map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm", 1.),
                man(0, 1, [8, 3], "cm", 1.),
                man(1, 0, [6, 3], "df", 2.),
            ],
            0,
        )
        .unwrap();
        let ctx = Context {
            corner_kick: true,
            covers: vec![Cover {
                source: 2,
                target: 1,
                position: [6, 3],
            }],
            ..Default::default()
        };
        let candidate = join_pass(&map, 0, [8, 3], &ctx).unwrap().unwrap();
        let marking = 101f32 / 200.;
        let passing = 101f32 / 300.;
        assert_eq!(candidate.chance_pass, 1. - (marking * (1. - passing)));
        let flight = 1. - ((1. - marking) * (1. - passing));
        assert_eq!(
            trace_pass(&mut map, candidate, &ctx).unwrap(),
            1. - (((1. - candidate.chance_pass) + 1.) - flight)
        );
        let ctx = Context {
            covers: vec![Cover {
                source: 2,
                target: 1,
                position: [8, 3],
            }],
            ..Default::default()
        };
        assert_eq!(cover_chance(&map, 0, [8, 3], &ctx).unwrap(), marking);
        assert_eq!(
            join_pass(&map, 0, [8, 3], &ctx)
                .unwrap()
                .unwrap()
                .chance_join,
            1. - marking
        );
    }
    #[test]
    fn shot_origin_levels_are_disjoint_and_keep_native_enumeration_order() {
        let map = Map::new(
            vec![man(0, 0, [7, 3], "cm", 1.), man(1, 0, [11, 3], "gk", 2.)],
            0,
        )
        .unwrap();
        let a = shot_origins(&map, 0, Action::Precision, 0).unwrap();
        let b = shot_origins(&map, 0, Action::Precision, 1).unwrap();
        let c = shot_origins(&map, 0, Action::Precision, 2).unwrap();
        assert_eq!(a, [[7, 3]]);
        assert_eq!(
            b,
            [
                [7, 1],
                [7, 2],
                [7, 4],
                [7, 5],
                [8, 1],
                [8, 2],
                [8, 3],
                [8, 4],
                [8, 5]
            ]
        );
        assert_eq!(
            c,
            [
                [10, 1],
                [10, 2],
                [10, 3],
                [10, 4],
                [10, 5],
                [9, 1],
                [9, 2],
                [9, 3],
                [9, 4],
                [9, 5]
            ]
        );
        assert_eq!(
            origin_chances(&map, 0, 1, &a, Action::Precision).unwrap(),
            [(30f32 + 1.) / (30. + 200.)]
        );
    }
    #[test]
    fn lofted_patch_checks_focal_player_and_expires_at_the_exact_trace_age() {
        let mut focus = man(0, 0, [7, 2], "cm", 1.);
        focus
            .values
            .put(
                "patch",
                Value::Object(vec![(
                    String::new(),
                    Value::Object(vec![
                        ("id".into(), Value::Text("lofted_pass".into())),
                        ("action_age".into(), Value::Number(2.)),
                    ]),
                )]),
            )
            .unwrap();
        let mut map = Map::new(
            vec![
                focus,
                man(0, 1, [8, 3], "cm", 1.),
                man(1, 0, [11, 3], "gk", 2.),
            ],
            0,
        )
        .unwrap();
        let shot = Shot {
            action: Action::Precision,
            p0: [8, 3],
            p1: [11, 3],
            free_kick: false,
        };
        assert_eq!(
            trace_shot(&mut map, shot, 0, 1., &Context::default())
                .unwrap()
                .chance,
            -1.
        );
        assert!(
            trace_shot(&mut map, shot, 0, 2., &Context::default())
                .unwrap()
                .chance
                > 0.
        );
        assert!(
            trace_shot(
                &mut map,
                Shot {
                    action: Action::Power,
                    ..shot
                },
                0,
                0.,
                &Context::default()
            )
            .unwrap()
            .chance
                > 0.
        );
    }
    #[test]
    fn free_kick_combines_doubled_shooter_wall_sum_and_keeper_flight() {
        let mut map = Map::new(
            vec![
                man(0, 0, [8, 3], "cm", 1.),
                man(1, 0, [9, 3], "df", 2.),
                man(1, 1, [9, 3], "df", 3.),
                man(1, 2, [11, 3], "gk", 4.),
            ],
            0,
        )
        .unwrap();
        map.wall_squares = vec![[9, 3]];
        map.initialize(&[]).unwrap();
        let ctx = Context {
            walls: vec![
                Wall {
                    player: 1,
                    position: [9, 3],
                },
                Wall {
                    player: 2,
                    position: [9, 3],
                },
            ],
            ..Default::default()
        };
        let shot = Shot {
            action: Action::Power,
            p0: [8, 3],
            p1: [11, 3],
            free_kick: true,
        };
        let r = trace_shot(&mut map, shot, 0, 0., &ctx).unwrap();
        // The wall terminates gather_kick_block; keeper flight is not appended.
        assert_eq!(r.chance, 101f32 / 600.);
        assert_eq!(
            r.bounce, 0.,
            "native power bounce ignores the separate wall-local flag"
        );
        assert_eq!(
            gather(&map, 0, [11, 3], Action::Power, &ctx)
                .unwrap()
                .wall_block,
            Some([9, 3])
        );
    }
}
