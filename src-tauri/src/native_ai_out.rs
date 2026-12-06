//! Installed ai/out attacking setup, throw fallback and player ordering.
//! Defending setup is a separate policy.
use crate::{
    format::Result,
    native_ai_environment::Environment,
    native_ai_map::{attributes, Map},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Ranked},
    native_ai_values::Category,
};

/// Native ordering is stable: ties preserve team.list order.
pub fn gather_check_list(map: &Map) -> Result<Vec<usize>> {
    let mut list = vec![];
    for (i, man) in map.players.iter().enumerate() {
        if man.field_id / 100 != map.own_team as u32
            || !man.values.required("on")?.truthy()
            || man.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let skill = man.values.required("skill2")?;
        let mut priority = 0;
        if skill.required("mf")?.truthy() {
            priority = 3;
        }
        if skill.required("fw")?.truthy() {
            priority = 4;
        }
        if priority != 0 {
            list.push((i, priority));
        }
    }
    list.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
    Ok(list.into_iter().map(|(i, _)| i).collect())
}
pub fn gather_pass_list(map: &Map) -> Result<Vec<usize>> {
    let mut list = vec![];
    for (i, man) in map.players.iter().enumerate() {
        if man.field_id / 100 != map.own_team as u32
            || !man.values.required("on")?.truthy()
            || man.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let skill = man.values.required("skill")?;
        let value = (attributes(&man.values)?[1] + 20. * skill.required("fps")?.number()?)
            + 20. * skill.required("pfw")?.number()?;
        list.push((i, value));
    }
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok(list.into_iter().map(|(i, _)| i).collect())
}
pub fn setup_throw(
    map: &Map,
    env: &Environment,
    moves: u32,
    points: f32,
) -> Result<Vec<Ranked<Item>>> {
    let ball = env.context.ball_position;
    let (actor, at) = if moves == 0 {
        (
            gather_pass_list(map)?
                .first()
                .copied()
                .ok_or("Native throw fallback has no passer")?,
            ball,
        )
    } else {
        (
            gather_check_list(map)?
                .first()
                .copied()
                .ok_or("Native throw fallback has no recipient")?,
            [ball[0], if ball[1] < 0 { 0 } else { 6 }],
        )
    };
    let mut step = plan::ranking_step(Item::Select {
        player: map.players[actor].field_id,
        at,
        extra: 0.,
        defense: 0.,
    });
    // Unlike free-kick selections, this native fallback has bonus=0.
    step.overrides.bonus = Some(0.);
    let mut board = map.clone();
    board.initialize(&[])?;
    let r = &env.context.restarts[map.own_team as usize];
    plan::rank_steps(
        &mut board,
        &[vec![step]],
        &env.plan(map, actor, points)?,
        rank::Context {
            category: Category::OutKick,
            turn_left: crate::native_ai::time_info(env.context, map.own_team)?.turn_left,
            own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
            restart: rank::Restart {
                corner: r.corner,
                breach: r.free_kick,
                out: r.throw_in,
            },
        },
    )
}

fn select(map: &Map, actor: usize, bonus: f32, chance: f32) -> Result<rank::Step<Item>> {
    let mut step = plan::ranking_step(Item::Select {
        player: map.players[actor].field_id,
        at: crate::native_ai_map::position(&map.players[actor].values)?,
        extra: 0.,
        defense: 0.,
    });
    step.overrides.bonus = Some(bonus);
    step.overrides.chance = Some(chance);
    Ok(step)
}
fn prefix(map: &Map, actor: usize, source: usize, step: u32) -> Result<Vec<rank::Step<Item>>> {
    let v = crate::native_ai_pass_extra::header_values(
        &map.players[actor].values,
        false,
        true,
        "struggle_lofted_pass",
    )?;
    let rules: serde_json::Value =
        serde_json::from_str(include_str!("../data/native-ai-passes.json"))
            .expect("native aerial parameters");
    let base = rules["skill_head_play"]["struggle_lofted_pass"]["base"]
        .as_f64()
        .unwrap() as f32;
    let mut items = vec![];
    if step == 0 {
        items.push(select(map, source, 0., 1.)?);
    }
    items.push(select(map, actor, 1., (v + 1.) / (v + base))?);
    Ok(items)
}
fn project_kick(
    map: &Map,
    env: &Environment,
    actor: usize,
    source: usize,
    step: u32,
) -> Result<Vec<Vec<rank::Step<Item>>>> {
    let prefix = prefix(map, actor, source, step)?;
    let mut c = env.attack(map, actor)?;
    let actions = crate::native_ai_attack::gather(map, &c)?;
    // ai/out.find_kick accepts only the current square and does not have
    // kick.find_kick's wall-origin exclusion.
    c.wall = None;
    let at = crate::native_ai_map::position(&map.players[actor].values)?;
    let kicks = crate::native_ai_attack::find_kick(map, &c, &actions, 0, false)?;
    let mut plans = vec![];
    for kick in kicks.into_iter().filter(|k| k.origin == at) {
        let mut p = prefix.clone();
        let mut item = plan::ranking_step(kick.item);
        // out.find_kick initializes each entry to chance=1, bonus=0.
        // Its later assignments target the list object, not these entries.
        item.overrides.chance = Some(1.);
        item.overrides.bonus = Some(0.);
        p.push(item);
        plans.push(p);
    }
    let crosses = crate::native_ai_crossing::find_kick(
        map,
        actor,
        crate::native_ai_crossing::Find {
            corner_taker: c.carrier == Some(actor) && c.corner_kick,
            wall: env.attack(map, actor)?.wall,
            state: crate::native_ai_crossing::State {
                carrier: c.carrier,
                out_kick: c.out_kick,
                corner: false,
            },
            ..Default::default()
        },
    )?;
    for cross in crosses.into_iter().filter(|k| k.p0 == at) {
        let mut p = prefix.clone();
        p.push(plan::ranking_step(Item::Crossing(cross)));
        plans.push(p);
    }
    Ok(plans)
}
fn project_isolate(
    map: &Map,
    actor: usize,
    source: usize,
    step: u32,
    risk: &crate::native_ai_capture_map::RiskMap,
) -> Result<Vec<Vec<rank::Step<Item>>>> {
    let at = crate::native_ai_map::position(&map.players[actor].values)?;
    let mut p = prefix(map, actor, source, step)?;
    p.push(plan::ranking_step(Item::Isolation {
        at,
        value: risk.test(&map.players[actor], at)?,
        keeper: false,
    }));
    Ok(vec![p])
}
struct Search<'a> {
    env: &'a Environment<'a>,
    points: f32,
    moves: u32,
    risk: Option<&'a crate::native_ai_capture_map::RiskMap>,
}
fn search_throw_in(
    map: &Map,
    source: usize,
    actor: usize,
    search: &Search,
) -> Result<Vec<Ranked<Item>>> {
    use crate::native_ai_map::{position, Move};
    let radius = 1.
        + map.players[source]
            .values
            .required("talent")?
            .required("throw_in")?
            .number()?;
    if radius.fract() != 0. || !(1. ..=1000.).contains(&radius) {
        return Err("Invalid native throw-in search range".into());
    }
    let ball = search.env.context.ball_position;
    let mut ranked = vec![];
    // Native nested loops scan x, then y, including the radius endpoints.
    for dx in -(radius as i32)..=radius as i32 {
        for dy in -(radius as i32)..=radius as i32 {
            let at = [ball[0] + dx, ball[1] + dy];
            if !(1..11).contains(&at[0]) || !(0..7).contains(&at[1]) {
                continue;
            }
            if at != position(&map.players[actor].values)?
                && at != position(&map.players[source].values)?
                && map
                    .at(at)
                    .is_some_and(|i| map.players[i].field_id / 100 == map.own_team as u32)
            {
                continue;
            }
            let mut board = map.clone();
            if search.moves == 0 {
                board.queue(Move::new(
                    source,
                    position(&board.players[source].values)?,
                    ball,
                    false,
                ))?;
            }
            board.queue(Move::new(
                actor,
                position(&board.players[actor].values)?,
                at,
                true,
            ))?;
            board.update()?;
            let plans = if let Some(risk) = search.risk {
                project_isolate(&board, actor, source, search.moves, risk)?
            } else {
                project_kick(&board, search.env, actor, source, search.moves)?
            };
            if plans.is_empty() {
                continue;
            }
            let r = &search.env.context.restarts[map.own_team as usize];
            let scored = plan::rank_steps(
                &mut board,
                &plans,
                &search.env.plan(map, actor, search.points)?,
                rank::Context {
                    category: if search.risk.is_some() {
                        Category::Isolate
                    } else {
                        Category::OutKick
                    },
                    turn_left: crate::native_ai::time_info(search.env.context, map.own_team)?
                        .turn_left,
                    own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                    restart: rank::Restart {
                        corner: r.corner,
                        breach: r.free_kick,
                        out: r.throw_in,
                    },
                },
            )?;
            let maximum = if search.risk.is_some() {
                1000.
            } else {
                rank::kick_maximum()
            };
            let done = scored.first().is_some_and(|r| r.value > maximum);
            ranked.extend(scored);
            if done {
                return Ok(ranked);
            }
        }
    }
    Ok(ranked)
}
pub fn setup_kick(
    map: &Map,
    env: &Environment,
    moves: u32,
    points: f32,
    selected: Option<usize>,
) -> Result<Vec<Ranked<Item>>> {
    let risk =
        crate::native_ai_capture_map::RiskMap::from_match(env.scene, env.context, map.own_team)?;
    let mut actors = gather_check_list(map)?;
    if moves == 0 {
        if let Some(i) = selected {
            actors = vec![i];
        }
    }
    let sources = if moves == 0 {
        gather_pass_list(map)?
    } else {
        vec![env.local(map)?.ball[map.own_team as usize]
            .ok_or("Native throw-in setup requires designated thrower")?]
    };
    let mut board = map.clone();
    board.initialize(&[])?;
    // The entire shot search completes first. Any candidate list, even one
    // with a low score, suppresses the subsequent retention search.
    for capture_risk in [None, Some(&risk)] {
        let mut ranked = vec![];
        for &source in &sources {
            for &actor in &actors {
                if source == actor {
                    continue;
                }
                ranked.extend(search_throw_in(
                    &board,
                    source,
                    actor,
                    &Search {
                        env,
                        points,
                        moves,
                        risk: capture_risk,
                    },
                )?);
            }
        }
        if !ranked.is_empty() {
            rank::sort_list4(&mut ranked);
            return Ok(ranked);
        }
    }
    Ok(vec![])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placed_thrower_searches_receiver_shots_before_retention() {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        c.ball_position = [9, 0];
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_reflect = None;
        for r in &mut c.restarts {
            r.ball_slot = -1;
            r.pressing = Some(vec![]);
            r.corner_cover = Some(vec![]);
            r.capture_gk_used = Some(false);
            r.trick_used = Some(0);
        }
        c.restarts[0].ball_slot = 0;
        let thrower = s.players.iter_mut().find(|p| p.id == 1).unwrap();
        thrower.x = 9;
        thrower.y = 0;
        let map = Map::from_match(&s, &c, 0).unwrap();
        let before = serde_json::to_value((&c, &s, &map)).unwrap();
        let out = setup_kick(
            &map,
            &Environment {
                scene: &s,
                context: &c,
            },
            1,
            3.,
            None,
        )
        .unwrap();
        assert!(!out.is_empty());
        for row in &out {
            assert!(
                row.terminal.is_none(),
                "native shot plans must suppress retention fallback"
            );
            assert!(matches!(
                row.steps[0].payload,
                Some(Item::Select { player: 2, .. })
            ));
            assert_eq!(row.steps[0].overrides.bonus, Some(1.));
            let chance = row.steps[0].overrides.chance.unwrap();
            assert!(chance > 0. && chance <= 1.);
        }
        assert_eq!(serde_json::to_value((&c, &s, &map)).unwrap(), before);
    }
    #[test]
    fn fallback_places_the_passer_then_recipient_with_zero_bonus() {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        c.ball_position = [5, 0];
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_reflect = None;
        for r in &mut c.restarts {
            r.ball_slot = -1;
            r.pressing = Some(vec![]);
            r.corner_cover = Some(vec![]);
            r.capture_gk_used = Some(false);
            r.trick_used = Some(0);
        }
        let map = Map::from_match(&s, &c, 0).unwrap();
        assert_eq!(gather_pass_list(&map).unwrap(), vec![1]);
        let before = serde_json::to_value((&s, &c, &map)).unwrap();
        let out = setup_throw(
            &map,
            &Environment {
                scene: &s,
                context: &c,
            },
            0,
            3.,
        )
        .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].steps[0].overrides.bonus, Some(0.));
        assert_eq!(out[0].features.unwrap().act, 2.);
        assert!(matches!(
            out[0].steps[0].payload,
            Some(Item::Select {
                player: 2,
                at: [5, 0],
                ..
            })
        ));
        assert_eq!(serde_json::to_value((&s, &c, &map)).unwrap(), before);
    }
}
