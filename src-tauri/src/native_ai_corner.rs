//! Installed ai/corner attacking setup and ordered player lists.
//! Setup moves speculate by changing player.p without changing occupancy.
use crate::{
    format::Result,
    native_ai_environment::Environment,
    native_ai_map::{attributes, position, Map},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Ranked, Step},
    native_ai_values::Category,
    roster::Value,
};

pub struct Found {
    pub ranked: Vec<Ranked<Item>>,
    /// Idea attached to the first native select command, in ranked order.
    pub ideas: Vec<Option<String>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
fn role(map: &Map, i: usize) -> Result<&str> {
    map.players[i]
        .values
        .required("role")?
        .text()
        .ok_or("Invalid native corner role".into())
}
fn scalar(map: &Map, i: usize, kind: &str, key: &str) -> Result<f32> {
    map.players[i]
        .values
        .required(kind)?
        .required(key)?
        .number()
}
fn own(map: &Map) -> Result<Vec<usize>> {
    let mut out = vec![];
    for (i, m) in map.players.iter().enumerate() {
        if m.field_id / 100 == map.own_team as u32 && m.values.required("on")?.truthy() {
            out.push(i);
        }
    }
    Ok(out)
}
fn ordered(mut rows: Vec<(usize, f32)>) -> Result<Vec<usize>> {
    if rows.iter().any(|(_, v)| !v.is_finite()) {
        return Err("Invalid native corner priority".into());
    }
    rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    Ok(rows.into_iter().map(|r| r.0).collect())
}
fn goal(map: &Map) -> [i32; 2] {
    [if map.own_team == 0 { 11 } else { 0 }, 3]
}
fn cover_risk(map: &Map) -> Result<(f32, f32)> {
    let mut list = vec![];
    for (i, m) in map.players.iter().enumerate() {
        if m.field_id / 100 != map.own_team as u32 && role(map, i)? != "gk" {
            list.push((i, attributes(&m.values)?[2]));
        }
    }
    let order = ordered(list)?;
    let mut attack = 0.;
    let mut control = 0.;
    let mut n = 0.;
    for i in order.into_iter().take(3) {
        let a = attributes(&map.players[i].values)?;
        attack += a[2];
        control += a[3];
        n += 1.;
    }
    if n == 0. {
        return Err("Native corner cover has no outfield opponents".into());
    }
    Ok((
        crate::native_math::round(attack / n * 100.),
        crate::native_math::round(control / n * 100.),
    ))
}
fn check_list(map: &Map, target_corner: bool) -> Result<Vec<usize>> {
    let keeper = map.at(goal(map));
    let attack = keeper
        .map(|i| attributes(&map.players[i].values).map(|a| crate::native_math::round(a[2] * 100.)))
        .transpose()?
        .unwrap_or(0.);
    let mut rows = vec![];
    for i in own(map)? {
        if role(map, i)? == "gk" {
            continue;
        }
        let skill = if target_corner {
            scalar(map, i, "skill", "crm")?
        } else {
            scalar(map, i, "skill", "cnk")?
                .max(scalar(map, i, "skill", "atr")?)
                .max(scalar(map, i, "skill", "kfw")?)
        };
        let precision = crate::native_math::round(attributes(&map.players[i].values)?[0] * 100.);
        rows.push((i, (precision + skill * 50.) / (precision + attack)));
    }
    ordered(rows)
}
fn pass_list(map: &Map, target_corner: bool) -> Result<Vec<usize>> {
    let mut rows = vec![];
    for i in own(map)? {
        if role(map, i)? == "gk" || target_corner && role(map, i)? == "df" {
            continue;
        }
        rows.push((
            i,
            (attributes(&map.players[i].values)?[1] + 20. * scalar(map, i, "skill", "fps")?)
                + 20. * scalar(map, i, "skill", "pfw")?,
        ));
    }
    ordered(rows)
}
fn crossing_list(map: &Map, kind: u8) -> Result<Vec<usize>> {
    let keeper = map.at(goal(map));
    let out = keeper
        .map(|i| scalar(map, i, "talent", "out_gk"))
        .transpose()?
        .unwrap_or(0.);
    let head = if let Some(i) = keeper {
        let v = &map.players[i].values;
        let s = crate::native_ai_pass_extra::header_values(v, true, false, "crossing_defense")?;
        let rules: serde_json::Value =
            serde_json::from_str(include_str!("../data/native-ai-crossing.json")).unwrap();
        crate::native_math::round(
            (attributes(v)?[3] * rules["header"]["gk"].as_f64().unwrap() as f32) * 100.,
        ) + s
    } else {
        0.
    };
    let mut rows = vec![];
    for i in own(map)? {
        let hp = scalar(map, i, "talent", "head_play")?;
        let value = match kind {
            1 => {
                if role(map, i)? == "gk" || hp == 0. {
                    continue;
                }
                let h = crate::native_ai_pass_extra::header_values(
                    &map.players[i].values,
                    false,
                    true,
                    "crossing1",
                )?;
                let value = h / (h + head);
                if value == 0. {
                    continue;
                }
                value
            }
            // Native rejects role!='fw': these helpers prefer forwards only.
            2 => {
                if role(map, i)? != "fw" || hp == 0. || hp < out {
                    continue;
                }
                hp * 100. + attributes(&map.players[i].values)?[0]
            }
            3 => {
                if role(map, i)? != "fw" {
                    continue;
                }
                attributes(&map.players[i].values)?[3] * 100.
            }
            _ => return Err("Invalid native corner header group".into()),
        };
        rows.push((i, value));
    }
    ordered(rows)
}
fn set(map: &mut Map, i: usize, p: [i32; 2]) -> Result<()> {
    map.players[i]
        .values
        .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
}
fn select(map: &Map, i: usize, bonus: f32, chance: f32, extra: f32) -> Result<Step<Item>> {
    let mut s = plan::ranking_step(Item::Select {
        player: map.players[i].field_id,
        at: position(&map.players[i].values)?,
        extra,
        defense: 0.,
    });
    s.overrides.bonus = Some(bonus);
    s.overrides.chance = Some(chance);
    Ok(s)
}
/// corner.find_kick has its own current-square filter and initializes every
/// entry to chance=1/bonus=0; subsequent chance writes target the list object.
fn kicks(
    map: &Map,
    env: &Environment,
    actor: usize,
    level: u8,
    corner: bool,
) -> Result<Vec<Step<Item>>> {
    let mut c = env.attack(map, actor)?;
    let actions = if corner {
        let learned = c.enable_skill && scalar(map, actor, "skill", "crm")? != 0.;
        if learned
            && !map.players[c.keeper]
                .values
                .required("luck_bonus")?
                .truthy()
        {
            vec![crate::native_ai_attack::Action::CornerMaple]
        } else {
            vec![]
        }
    } else {
        crate::native_ai_attack::gather(map, &c)?
    };
    c.wall = None;
    let at = position(&map.players[actor].values)?;
    let candidates = crate::native_ai_attack::find_kick(map, &c, &actions, level, false)?;
    Ok(candidates
        .into_iter()
        .filter(|c| c.origin == at)
        .map(|c| {
            let mut s = plan::ranking_step(c.item);
            s.overrides.chance = Some(1.);
            s.overrides.bonus = Some(0.);
            s
        })
        .collect())
}
fn direct(map: &Map, env: &Environment, source: usize) -> Result<Vec<Vec<Step<Item>>>> {
    let first = select(map, source, 1., 1., 0.)?;
    Ok(kicks(map, env, source, 0, true)?
        .into_iter()
        .map(|k| vec![first.clone(), k])
        .collect())
}
fn passes(
    map: &Map,
    env: &Environment,
    source: usize,
    actor: usize,
    cover: f32,
    select_source: bool,
) -> Result<Vec<Vec<Step<Item>>>> {
    let a = attributes(&map.players[source].values)?;
    let v = (a[1] * 100. + scalar(map, source, "skill", "fps")? * 20.)
        + scalar(map, source, "skill", "pfw")? * 20.;
    let chance = v / (v + cover);
    let mut prefix = vec![];
    if select_source {
        prefix.push(select(map, source, 0., 1., 0.)?);
    }
    prefix.push(select(map, actor, 1., chance, 0.)?);
    let mut plans = vec![];
    for level in 0..=2 {
        for kick in kicks(map, env, actor, level, false)? {
            let mut p = prefix.clone();
            p.push(kick);
            plans.push(p);
        }
    }
    Ok(plans)
}
fn crosses(
    map: &Map,
    env: &Environment,
    source: usize,
    actor: usize,
    initial: bool,
) -> Result<Vec<Vec<Step<Item>>>> {
    let mut prefix = vec![];
    if initial {
        let v = attributes(&map.players[source].values)?[1] * 100.;
        prefix.push(select(map, source, 0., v / (v + 25.), 0.)?);
    }
    prefix.push(select(map, actor, 1., 1., 0.)?);
    // Both callbacks leave base.man=src, even though their select command
    // positions man. Initial setup also clears base.bk before ranking.
    let generated = crate::native_ai_crossing::find_kick(
        map,
        source,
        crate::native_ai_crossing::Find {
            corner_taker: true,
            fixed_position: true,
            use_chance: !initial,
            wall: env.attack(map, source)?.wall,
            state: crate::native_ai_crossing::State {
                carrier: if initial { None } else { Some(source) },
                out_kick: env.context.restarts[map.own_team as usize].throw_in,
                corner: false,
            },
            ..Default::default()
        },
    )?;
    Ok(generated
        .into_iter()
        .map(|c| {
            let mut p = prefix.clone();
            p.push(plan::ranking_step(Item::Crossing(c)));
            p
        })
        .collect())
}
struct Work<'a> {
    map: &'a Map,
    env: &'a Environment<'a>,
    points: f32,
    rows: Vec<(Ranked<Item>, Option<String>)>,
}
impl Work<'_> {
    fn insert(
        &mut self,
        plans: Vec<Vec<Step<Item>>>,
        focal: usize,
        idea: Option<&str>,
        crossing: bool,
    ) -> Result<bool> {
        if plans.is_empty() {
            return Ok(false);
        }
        let mut board = self.map.clone();
        board.initialize(&[])?;
        let mut settings = self.env.plan(&board, focal, self.points)?;
        if crossing {
            settings.flight.corner_kick = false;
        }
        let r = &self.env.context.restarts[self.map.own_team as usize];
        let rows = plan::rank_steps(
            &mut board,
            &plans,
            &settings,
            rank::Context {
                category: Category::CornerKick,
                turn_left: crate::native_ai::time_info(self.env.context, self.map.own_team)?
                    .turn_left,
                own_goal: [if self.map.own_team == 0 { 0 } else { 11 }, 3],
                restart: rank::Restart {
                    corner: !crossing && r.corner,
                    breach: r.free_kick,
                    out: r.throw_in,
                },
            },
        )?;
        let done = rows.first().is_some_and(|r| r.value > rank::kick_maximum());
        self.rows
            .extend(rows.into_iter().map(|r| (r, idea.map(str::to_string))));
        Ok(done)
    }
}
pub fn setup_kick(
    map: &Map,
    env: &Environment,
    moves: u32,
    points: f32,
    idea: Option<&str>,
    invert: bool,
) -> Result<Found> {
    let local = env.local(map)?;
    let ball = local.ball[map.own_team as usize]
        .or(local.ball[1 - map.own_team as usize])
        .map(|i| position(&map.players[i].values))
        .transpose()?
        .unwrap_or(env.context.ball_position);
    let d = if map.own_team == 0 { 1 } else { -1 };
    let x = goal(map)[0] - d;
    let mut work = Work {
        map,
        env,
        points,
        rows: vec![],
    };
    if moves == 0 {
        let (cover_attack, _) = cover_risk(map)?;
        for source in check_list(map, true)? {
            let mut board = map.clone();
            set(&mut board, source, ball)?;
            if work.insert(
                direct(&board, env, source)?,
                source,
                Some("corner_kick"),
                false,
            )? {
                break;
            }
        }
        let passers = pass_list(map, true)?;
        let shooters = check_list(map, false)?;
        for &source in &passers {
            for &actor in &shooters {
                if source == actor {
                    continue;
                }
                let mut board = map.clone();
                set(&mut board, source, ball)?;
                set(&mut board, actor, [x, 3])?;
                if work.insert(
                    passes(&board, env, source, actor, cover_attack, true)?,
                    actor,
                    Some("pass_kick"),
                    false,
                )? {
                    break;
                }
            }
        }
        let headers = crossing_list(map, 1)?;
        for &source in &passers {
            for &actor in &headers {
                if source == actor {
                    continue;
                }
                let mut board = map.clone();
                set(&mut board, source, ball)?;
                set(&mut board, actor, [x - d, if ball[1] == 0 { 2 } else { 4 }])?;
                if work.insert(
                    crosses(&board, env, source, actor, true)?,
                    source,
                    Some("crossing"),
                    true,
                )? {
                    break;
                }
            }
        }
    } else {
        let source = local.ball[map.own_team as usize]
            .ok_or("Native corner setup has no designated taker")?;
        let idea = if invert { None } else { idea }.unwrap_or("pass_kick");
        if idea == "crossing" {
            let (actors, at) = if moves == 1 {
                (
                    crossing_list(map, 1)?,
                    [x - d, if ball[1] == 0 { 2 } else { 4 }],
                )
            } else {
                let second = crossing_list(map, 2)?;
                if second.is_empty() {
                    (
                        crossing_list(map, 3)?,
                        [x, if ball[1] == 0 { 4 } else { 2 }],
                    )
                } else {
                    (second, [x - d, 3])
                }
            };
            for actor in actors {
                let mut board = map.clone();
                set(&mut board, actor, at)?;
                if work.insert(
                    crosses(&board, env, source, actor, false)?,
                    source,
                    None,
                    true,
                )? {
                    break;
                }
            }
        } else {
            let (cover_attack, cover_control) = cover_risk(map)?;
            let edge = if ball[1] == 0 { 1 } else { 5 };
            let dy = if ball[1] == 0 { 1 } else { -1 };
            let start = if idea == "corner_kick" {
                edge
            } else {
                edge + dy
            };
            let at = (0..=2).map(|n| [x, start + dy * n]).find(|&p| {
                map.at(p)
                    .is_none_or(|i| map.players[i].field_id / 100 != map.own_team as u32)
            });
            if let Some(at) = at {
                for actor in check_list(map, false)? {
                    let mut board = map.clone();
                    set(&mut board, actor, at)?;
                    let plans = match idea {
                        "pass_kick" => passes(&board, env, source, actor, cover_attack, false)?,
                        "corner_kick" => {
                            let v = attributes(&board.players[actor].values)?[3] * 100.;
                            vec![vec![select(
                                &board,
                                actor,
                                1.,
                                1.,
                                crate::native_math::round(v / (v + cover_control) * 100.),
                            )?]]
                        }
                        _ => vec![],
                    };
                    // process_corner_kick does not assign base.man. The source
                    // remains focal from trace.init; no shot uses that annotation.
                    if work.insert(plans, actor, None, false)? {
                        break;
                    }
                }
            }
        }
    }
    work.rows
        .sort_by(|a, b| b.0.value.partial_cmp(&a.0.value).unwrap());
    let (ranked, ideas) = work.rows.into_iter().unzip();
    Ok(Found {
        ranked,
        ideas,
        raw: vec![],
        reject: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_corner_selection_replays_through_every_placement_phase() {
        for (team, ball) in [(0, [11, 0]), (1, [0, 6])] {
            let mut i = crate::native_ai_forecast::tests::projected();
            crate::arrangements::begin_phase(
                &mut i.scene,
                &mut i.contact_context,
                "corner",
                team,
                ball,
            )
            .unwrap();
            let before =
                serde_json::to_value((&i.scene, &i.contact_context, &i.native_ai_snapshot))
                    .unwrap();
            let map = Map::from_match(&i.scene, &i.contact_context, team).unwrap();
            let env = Environment {
                scene: &i.scene,
                context: &i.contact_context,
            };
            let found = setup_kick(&map, &env, 0, 3., None, false).unwrap();
            assert!(!found.ranked.is_empty());
            assert_eq!(found.ideas.len(), found.ranked.len());
            assert!(found.ideas.iter().all(Option::is_some));
            assert_eq!(
                serde_json::to_value((&i.scene, &i.contact_context, &i.native_ai_snapshot))
                    .unwrap(),
                before
            );
            let mut decisions = 0;
            while let Some(phase) = i
                .contact_context
                .restarts
                .iter()
                .find_map(|r| r.phase.as_ref())
                .cloned()
            {
                assert!(decisions < 8, "corner placement never completed");
                let side = phase.active_team;
                let out = crate::native_ai_controller::advance(
                    &i.scene,
                    &i.contact_context,
                    side,
                    &i.native_ai_snapshot,
                )
                .unwrap();
                i.native_ai_snapshot = out.snapshot;
                if decisions == 0 {
                    assert!(i.native_ai_snapshot.teams[team as usize].idea.is_some());
                }
                let action = i.native_ai_snapshot.teams[side as usize].action.as_ref();
                let operation = if let Some(a) = action {
                    let crate::native_ai_runtime::Command::Place { player, target } = a.commands[0]
                    else {
                        panic!("corner selected a non-placement")
                    };
                    let cover = match a.commands.get(1) {
                        Some(crate::native_ai_runtime::Command::Mark { origin, target }) => {
                            Some((*origin, *target))
                        }
                        _ => None,
                    };
                    crate::native_ai_runtime::Operation::Place {
                        restart: "corner".into(),
                        player,
                        target,
                        cover,
                    }
                } else {
                    crate::native_ai_runtime::Operation::SkipSetup {
                        restart: "corner".into(),
                    }
                };
                let (s, d, c, step) = crate::native_ai_adapter::replay(
                    &i.scene,
                    &i.draw_snapshot,
                    &i.contact_context,
                    side,
                    &operation,
                )
                .unwrap_or_else(|e|panic!("corner side {side}, move {}, operation {operation:?}: {e}",phase.move_count));
                step.native_logic.apply(&mut i.native_ai_snapshot);
                i.scene = s;
                i.draw_snapshot = d;
                i.contact_context = c;
                decisions += 1;
            }
            assert!(decisions >= 5);
            assert!(i.contact_context.restarts[team as usize].corner);
        }
    }
    #[test]
    fn native_header_helpers_require_forward_role_and_cover_counts_unavailable_defenders() {
        let i = crate::native_ai_forecast::tests::projected();
        let mut map = Map::from_match(&i.scene, &i.contact_context, 0).unwrap();
        for m in &mut map.players {
            if m.field_id / 100 == 0 {
                m.values.put("role", Value::Text("mf".into())).unwrap();
                m.values
                    .member_mut("talent")
                    .unwrap()
                    .put("head_play", Value::Number(3.))
                    .unwrap();
            }
        }
        assert!(crossing_list(&map, 2).unwrap().is_empty());
        assert!(crossing_list(&map, 3).unwrap().is_empty());
        map.players[1]
            .values
            .put("role", Value::Text("fw".into()))
            .unwrap();
        assert_eq!(crossing_list(&map, 3).unwrap(), vec![1]);
        // An unavailable strong defender still contributes to native cover risk.
        let other = map
            .players
            .iter()
            .position(|m| {
                m.field_id / 100 == 1 && m.values.member("role").and_then(Value::text) != Some("gk")
            })
            .unwrap();
        map.players[other]
            .values
            .put("on", Value::Number(0.))
            .unwrap();
        let risk = cover_risk(&map).unwrap();
        assert!(risk.0 > 0. && risk.1 > 0.);
    }
}
