//! Installed ai/kick_out.find and process_man_out_kick. This is the
//! possession distribution fallback used by logic_state's out_kick branch.
use crate::{
    format::Result,
    native_ai_environment::Environment,
    native_ai_map::Map,
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Ranked},
    native_ai_values::Category,
};

pub struct Found {
    pub ranked: Vec<Ranked<Item>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
pub fn find(map: &Map, env: &Environment, points: f32, selected: Option<usize>) -> Result<Found> {
    let local = env.local(map)?;
    let source = local.ball[map.own_team as usize]
        .ok_or("Native kick-out finder requires an own carrier")?;
    let mut order = vec![];
    for (i, man) in map.players.iter().enumerate() {
        if man.field_id / 100 != map.own_team as u32
            || !man.values.required("on")?.truthy()
            || i == source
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
        // The native loop index equal to team.ball overrides both roles,
        // although that designated carrier was already excluded above.
        order.push((i, priority));
    }
    order.sort_by_key(|(_, priority)| std::cmp::Reverse(*priority));
    let order = selected
        .map(|i| vec![i])
        .unwrap_or_else(|| order.into_iter().map(|(i, _)| i).collect());
    let mut board = map.clone();
    board.initialize(&[])?;
    let mut ranked = vec![];
    for actor in order {
        if board
            .players
            .get(actor)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
        {
            return Err("Invalid native kick-out selected player".into());
        }
        board.revert(None)?;
        let c = env.attack(&board, actor)?;
        let maximum = crate::native_ai_attack::attack_maximum(&board, &c)?;
        let host = crate::native_ai_menu::PassHost {
            movement: crate::native_ai_menu::MovementHost {
                enable_skill: c.enable_skill,
                age: c.age,
                local: c.local.clone(),
            },
            flight: env.flight(&board)?,
            thrower: Some(source),
            wall: c.wall,
        };
        let plans = crate::native_ai_merge::merge_pass2(
            &board,
            &host,
            crate::native_ai_merge::Context {
                source,
                receiver: actor,
                maximum,
                points,
                projected: None,
                flags: crate::native_ai_merge::Flags {
                    first_move: c.first_move,
                    out_kick: c.out_kick,
                },
            },
            &[],
        )?;
        if plans.is_empty() {
            continue;
        }
        let restart = &env.context.restarts[map.own_team as usize];
        ranked.extend(plan::rank(
            &mut board,
            &plans,
            &env.plan(map, actor, points)?,
            rank::Context {
                category: Category::Kick,
                turn_left: crate::native_ai::time_info(env.context, map.own_team)?.turn_left,
                own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                restart: rank::Restart {
                    corner: restart.corner,
                    breach: restart.free_kick,
                    out: restart.throw_in,
                },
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn designated_thrower_distributes_with_native_throw_candidates() {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_reflect = None;
        for r in &mut c.restarts {
            r.pressing = Some(vec![]);
            r.corner_cover = Some(vec![]);
            r.capture_gk_used = Some(false);
            r.trick_used = Some(0);
        }
        c.restarts[0].ball_slot = 0;
        c.restarts[0].throw_in = true;
        let receiver = s.players.iter_mut().find(|p| p.id == 2).unwrap();
        receiver.x = 1;
        receiver.y = 3;
        let map = Map::from_match(&s, &c, 0).unwrap();
        let before = serde_json::to_value((&c, &s, &map)).unwrap();
        let out = find(
            &map,
            &Environment {
                scene: &s,
                context: &c,
            },
            3.,
            None,
        )
        .unwrap();
        assert!(!out.ranked.is_empty());
        assert!(out.raw.is_empty());
        for row in &out.ranked {
            let Some(Item::AerialPass(item)) = row.steps[0].payload else {
                panic!()
            };
            assert_eq!(item.thrower, Some(0));
        }
        assert_eq!(serde_json::to_value((&c, &s, &map)).unwrap(), before);
    }
}
