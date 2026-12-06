//! Installed ai/corner defensive placement and paired marking policy.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_environment::{inverted, Environment},
    native_ai_map::{attributes, position, Map},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Ranked},
    native_ai_values::Category,
};
pub struct Found {
    pub ranked: Vec<Ranked<Item>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
fn own_players(map: &Map) -> Result<Vec<usize>> {
    map.players
        .iter()
        .enumerate()
        .filter(|(_, m)| m.field_id / 100 == map.own_team as u32)
        .filter_map(
            |(i, m)| match (m.values.required("on"), m.values.required("role")) {
                (Ok(on), Ok(role)) if on.truthy() && role.text() != Some("gk") => Some(Ok(i)),
                (Err(e), _) | (_, Err(e)) => Some(Err(e)),
                _ => None,
            },
        )
        .collect()
}
fn score(
    map: &Map,
    env: &Environment,
    actor: usize,
    plans: &[Vec<Item>],
    points: f32,
) -> Result<Vec<Ranked<Item>>> {
    let mut board = map.clone();
    board.initialize(&[])?;
    plan::rank(
        &mut board,
        plans,
        &env.plan(map, actor, points)?,
        rank::Context {
            category: Category::CornerDefend,
            turn_left: crate::native_ai::time_info(env.context, map.own_team)?.turn_left,
            own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
            restart: Default::default(),
        },
    )
}
struct Work<'a, 'b> {
    map: &'a Map,
    env: &'a Environment<'b>,
    points: f32,
    ball: [i32; 2],
    grid: crate::native_ai_defense::Grid,
    rng: &'a mut Generator,
    raw: Vec<u32>,
    ranked: Vec<Ranked<Item>>,
}
impl Work<'_, '_> {
    fn simple_cover(&mut self, players: &[usize], at: [i32; 2]) -> Result<()> {
        for &actor in players {
            let attack =
                crate::native_math::round(attributes(&self.map.players[actor].values)?[2] * 100.)
                    + self.rng.float(1., &mut self.raw);
            self.ranked.extend(score(
                self.map,
                self.env,
                actor,
                &[vec![Item::Select {
                    player: self.map.players[actor].field_id,
                    at,
                    extra: 40.,
                    defense: 1000. + attack,
                }]],
                self.points,
            )?);
        }
        Ok(())
    }
    fn cover(&mut self, players: &[usize], ad: Option<[i32; 2]>, remove: bool) -> Result<()> {
        let x = if self.ball[0] == 0 { 1 } else { 10 };
        let x0 = if x == 1 { 1 } else { 9 };
        let records = self.env.context.restarts[self.map.own_team as usize]
            .corner_cover
            .as_ref()
            .ok_or("Native defensive marking list was not captured")?;
        for &actor in players {
            let man = &self.map.players[actor];
            let at0 = position(&man.values)?;
            for a in x0..=x0 + 1 {
                for b in 0..7 {
                    let at = [a, b];
                    if self.map.at(at).is_some() && (remove || at != at0) {
                        continue;
                    }
                    let mut defense = self.grid[a as usize][b as usize];
                    if a == x && (2..=4).contains(&b) {
                        defense += 10.;
                    }
                    // Native consumes noise even when this square yields no plan.
                    let attack = crate::native_math::round(attributes(&man.values)?[2] * 100.)
                        + self.rng.float(1., &mut self.raw);
                    let targets = (0..7)
                        .filter_map(|y| self.map.at([x, y]))
                        .filter(|&i| self.map.players[i].field_id / 100 != self.map.own_team as u32)
                        .filter(|&i| {
                            position(&self.map.players[i].values)
                                .is_ok_and(|p| (at[0] - p[0]).abs().max((at[1] - p[1]).abs()) <= 1)
                        })
                        .collect::<Vec<_>>();
                    let mut plans = vec![];
                    for &other in &targets {
                        let target = position(&self.map.players[other].values)?;
                        let mut defense1 = self.grid[target[0] as usize][target[1] as usize];
                        if target[0] == x && (2..=4).contains(&target[1]) {
                            defense1 += 10.;
                        }
                        let existing = records
                            .iter()
                            .filter(|r| r.target == self.map.players[other].field_id)
                            .count() as u32;
                        let mut extra = 20. - existing as f32 * 20.;
                        if Some(at) == ad {
                            extra += 40.;
                        }
                        let range_bonus = if self.ball[1] == 0 {
                            [0., 0., 0., 1., 2., 2., 2.]
                        } else {
                            [2., 2., 2., 1., 0., 0., 0.]
                        };
                        extra += 10. * range_bonus[b as usize];
                        let c1 = attributes(&man.values)?[3] * 100.;
                        let c2 = attributes(&self.map.players[other].values)?[3] * 100.;
                        let ch = (c1 + 1.) / (c1 + c2);
                        plans.push(vec![
                            Item::Select {
                                player: man.field_id,
                                at,
                                extra: 0.,
                                defense: (defense + attack) * (1. - ch),
                            },
                            Item::CornerCover {
                                at,
                                target,
                                chance: ch,
                                extra,
                                defense: (defense1 + attack) * ch,
                                existing_marks: existing,
                            },
                        ]);
                    }
                    if targets.is_empty() && defense > 0. {
                        plans.push(vec![Item::Select {
                            player: man.field_id,
                            at,
                            extra: if Some(at) == ad { 40. } else { 0. },
                            defense: defense + attack,
                        }]);
                    }
                    if !plans.is_empty() {
                        self.ranked
                            .extend(score(self.map, self.env, actor, &plans, self.points)?);
                    }
                }
            }
        }
        Ok(())
    }
}
pub fn find(map: &Map, env: &Environment, points: f32, rng: &mut Generator) -> Result<Found> {
    let phase = env
        .context
        .restarts
        .iter()
        .find_map(|r| r.phase.as_ref())
        .filter(|p| p.kind == "corner")
        .ok_or("Missing native corner defense phase")?;
    let inverse = inverted(map)?;
    let mut context = env.context.clone();
    context.restarts[inverse.own_team as usize].corner = true;
    let inverse_env = Environment {
        scene: env.scene,
        context: &context,
    };
    let (grid, raw) = crate::native_ai_defense::gather(&inverse, &inverse_env, None, true, rng)?;
    let mut players = own_players(map)?
        .into_iter()
        .map(|i| attributes(&map.players[i].values).map(|p| (i, p[2])))
        .collect::<Result<Vec<_>>>()?;
    players.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let players = players.into_iter().map(|(i, _)| i).collect::<Vec<_>>();
    let d = if map.own_team == 0 { 1 } else { -1 };
    let x = if map.own_team == 0 { 1 } else { 10 };
    let y = if phase.ball[1] == 0 { 2 } else { 4 };
    let edge = if y == 2 { 1 } else { 5 };
    let as1 = [x, y];
    let ad1 = [x, edge];
    let as2 = [x + d, y];
    let ad2 = [x, y];
    let enemy = |at| {
        map.at(at)
            .filter(|&i| map.players[i].field_id / 100 != map.own_team as u32)
    };
    let use_ad1 = enemy(as1).is_some() && map.at(ad1).is_none();
    let header = enemy(as2)
        .map(|i| {
            map.players[i]
                .values
                .required("talent")?
                .required("head_play")
                .map(crate::roster::Value::truthy)
        })
        .transpose()?
        .unwrap_or(false);
    let use_ad2 = header && map.at(ad2).is_none();
    let swap = map.at(ad2).filter(|&i| {
        map.players[i].field_id / 100 == map.own_team as u32
            && map.players[i]
                .values
                .member("on")
                .is_some_and(crate::roster::Value::truthy)
    });
    let use_swap = header && swap.is_some() && phase.move_count == 3;
    let mut work = Work {
        map,
        env,
        points,
        ball: phase.ball,
        grid,
        rng,
        raw,
        ranked: vec![],
    };
    if use_ad2 || use_swap {
        let mut lists: [Vec<(usize, f32)>; 3] = [vec![], vec![], vec![]];
        let cf_bonus = serde_json::from_str::<serde_json::Value>(include_str!(
            "../data/field-player-parameters.json"
        ))
        .map_err(|e| e.to_string())?["cf_head_play"]
            .as_f64()
            .unwrap()
            != 0.;
        for actor in own_players(map)? {
            let v = &map.players[actor].values;
            let mut hp = v.required("talent")?.required("head_play")?.number()?;
            if v.required("class")?.text() == Some("cf") && cf_bonus {
                hp -= 1.;
            }
            let k1 = hp * 100.;
            let k2 = attributes(v)?[2] * 100.;
            let defender = v.required("role")?.text() == Some("df");
            if k1 > 0. {
                if defender {
                    lists[0].push((actor, k1));
                } else {
                    lists[1].push((actor, k1 + k2));
                }
            } else if defender {
                lists[2].push((actor, k2));
            }
        }
        for list in &mut lists {
            list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        }
        let selected = lists
            .into_iter()
            .find(|l| !l.is_empty())
            .unwrap_or_default();
        if use_swap {
            let source = swap.unwrap();
            let min = selected
                .iter()
                .find(|(i, _)| *i == source)
                .map_or(20., |(_, s)| *s + 20.);
            if selected
                .iter()
                .map(|(_, s)| *s)
                .fold(f32::NEG_INFINITY, f32::max)
                > min
            {
                work.cover(&[source], None, true)?;
            }
        } else {
            work.simple_cover(&selected.iter().map(|(i, _)| *i).collect::<Vec<_>>(), ad2)?;
        }
    }
    if work.ranked.is_empty() {
        work.cover(&players, if use_ad1 { Some(ad1) } else { None }, false)?;
    }
    rank::sort_list4(&mut work.ranked);
    Ok(Found {
        ranked: work.ranked,
        raw: work.raw,
        reject: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_header_on_the_second_column_prioritizes_the_adjacent_blocking_square() {
        let mut i = crate::native_ai_forecast::tests::projected();
        crate::arrangements::begin_phase(&mut i.scene, &mut i.contact_context, "corner", 1, [0, 0])
            .unwrap();
        let mut players = i
            .scene
            .players
            .iter()
            .filter(|p| p.team == 1 && !p.is_goalkeeper());
        let taker = players.next().unwrap().id;
        let target = players.next().unwrap().id;
        for choice in [
            crate::restart_decisions::Choice::Place {
                player: taker,
                position: [0, 0],
            },
            crate::restart_decisions::Choice::Place {
                player: target,
                position: [2, 2],
            },
            crate::restart_decisions::Choice::Skip,
        ] {
            let next =
                crate::restart_decisions::preview(&i.scene, &i.contact_context, &choice).unwrap();
            i.scene = next.scene;
            i.contact_context = next.contact_context;
        }
        let free=(3..9).flat_map(|x|(0..7).map(move|y|[x,y]))
            .find(|at|!i.scene.players.iter().any(|p|[p.x,p.y]==*at)).unwrap();
        if let Some(p)=i.scene.players.iter_mut().find(|p|[p.x,p.y]==[1,2]) {
            p.x=free[0];p.y=free[1];i.contact_context.players.get_mut(&p.id).unwrap().position=free;
        }
        i.contact_context.synchronize_roster(&i.scene).unwrap();
        let mut map = Map::from_match(&i.scene, &i.contact_context, 0).unwrap();
        assert!(map.at([1, 2]).is_none());
        let other = map
            .players
            .iter_mut()
            .find(|p| p.field_id == target)
            .unwrap();
        other
            .values
            .member_mut("talent")
            .unwrap()
            .put("head_play", crate::roster::Value::Number(2.))
            .unwrap();
        let found = find(
            &map,
            &Environment {
                scene: &i.scene,
                context: &i.contact_context,
            },
            3.,
            &mut i.native_ai_snapshot.generator,
        )
        .unwrap();
        assert!(!found.ranked.is_empty());
        assert!(found.ranked.iter().all(|r| r.steps.len() == 1
            && matches!(r.steps[0].payload,
            Some(Item::Select{at:[1,2],defense,..})if defense>=1000.)));
    }
    #[test]
    fn corner_defense_scores_and_executes_one_combined_placement_and_mark() {
        let mut i = crate::native_ai_forecast::tests::projected();
        crate::arrangements::begin_phase(&mut i.scene, &mut i.contact_context, "corner", 1, [0, 0])
            .unwrap();
        let taker = i
            .scene
            .players
            .iter()
            .find(|p| p.team == 1 && !p.is_goalkeeper())
            .unwrap()
            .id;
        let target = i
            .scene
            .players
            .iter()
            .find(|p| p.team == 1 && p.id != taker && !p.is_goalkeeper())
            .unwrap()
            .id;
        for choice in [
            crate::restart_decisions::Choice::Place {
                player: taker,
                position: [0, 0],
            },
            crate::restart_decisions::Choice::Place {
                player: target,
                position: [1, 2],
            },
            crate::restart_decisions::Choice::Skip,
        ] {
            let next =
                crate::restart_decisions::preview(&i.scene, &i.contact_context, &choice).unwrap();
            i.scene = next.scene;
            i.contact_context = next.contact_context;
        }
        let map = Map::from_match(&i.scene, &i.contact_context, 0).unwrap();
        let before = serde_json::to_value((&i.scene, &i.contact_context, &map)).unwrap();
        let env = Environment {
            scene: &i.scene,
            context: &i.contact_context,
        };
        let found = find(&map, &env, 3., &mut i.native_ai_snapshot.generator).unwrap();
        assert!(!found.ranked.is_empty());
        assert!(!found.raw.is_empty());
        let marked = found.ranked.iter().find(|r| r.steps.len() == 2).unwrap();
        let items = marked
            .steps
            .iter()
            .map(|s| s.payload.unwrap())
            .collect::<Vec<_>>();
        let action = crate::native_ai_adapter::portable_action(marked.value, &items).unwrap();
        let [crate::native_ai_runtime::Command::Place { player, target: at }, crate::native_ai_runtime::Command::Mark {
            origin,
            target: other,
        }] = action.commands.as_slice()
        else {
            panic!()
        };
        assert_eq!(at, origin);
        let op = crate::native_ai_runtime::Operation::Place {
            restart: "corner".into(),
            player: *player,
            target: *at,
            cover: Some((*origin, *other)),
        };
        let (_, _, after, step) = crate::native_ai_adapter::replay(
            &i.scene,
            &i.draw_snapshot,
            &i.contact_context,
            0,
            &op,
        )
        .unwrap();
        assert_eq!(step.action, "restart_mark");
        assert!(step.native_logic.state);
        assert!(after.restarts[0]
            .corner_cover
            .as_ref()
            .unwrap()
            .iter()
            .any(|r| r.source == *player && r.target == target));
        assert_eq!(
            serde_json::to_value((&i.scene, &i.contact_context, &map)).unwrap(),
            before
        );
    }
}
