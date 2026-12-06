//! Installed ai/out.setup_defend, setup_defend1 and cover_target.
//! Long-throw cover is tried before the ordinary defensive positioning policy.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_environment::{inverted, Environment},
    native_ai_map::{attributes, Map},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::{self as rank, Ranked},
    native_ai_values::Category,
};
pub struct Found {
    pub ranked: Vec<Ranked<Item>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
fn cover(
    map: &Map,
    env: &Environment,
    at: [i32; 2],
    control: bool,
    points: f32,
) -> Result<Vec<Ranked<Item>>> {
    if !(0..12).contains(&at[0]) || !(0..7).contains(&at[1]) || map.at(at).is_some() {
        return Ok(vec![]);
    }
    let side = map.own_team;
    let mut result = vec![];
    for (actor, man) in map.players.iter().enumerate() {
        if man.field_id / 100 != side as u32
            || !man.values.required("on")?.truthy()
            || man.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let p = crate::native_ai_map::position(&man.values)?;
        let mut score = 100. - ((p[0] - at[0]).abs().max((p[1] - at[1]).abs()) as f32) * 10.;
        if control {
            score += (attributes(&man.values)?[3] * 100.).round();
        } else {
            score += man
                .values
                .required("talent")?
                .required("head_play")?
                .number()?
                * 30.;
        }
        let mut board = map.clone();
        board.initialize(&[])?;
        result.extend(plan::rank(
            &mut board,
            &[vec![Item::Select {
                player: man.field_id,
                at,
                extra: score,
                defense: 0.,
            }]],
            &env.plan(map, actor, points)?,
            rank::Context {
                category: Category::OutDefend,
                turn_left: crate::native_ai::time_info(env.context, side)?.turn_left,
                own_goal: [if side == 0 { 0 } else { 11 }, 3],
                restart: Default::default(),
            },
        )?);
    }
    rank::sort_list4(&mut result);
    Ok(result)
}
pub fn find(map: &Map, env: &Environment, points: f32, rng: &mut Generator) -> Result<Found> {
    let local = env.local(map)?;
    let source = local.ball[1 - map.own_team as usize]
        .ok_or("Native throw-in defense requires the opposing taker")?;
    let throw = map.players[source]
        .values
        .required("talent")?
        .required("throw_in")?
        .number()?;
    let mut raw = vec![];
    if throw > 1. {
        let inverse = inverted(map)?;
        let mut context = env.context.clone();
        context.restarts[inverse.own_team as usize].throw_in = true;
        let inverse_env = Environment {
            scene: env.scene,
            context: &context,
        };
        let actor = inverse_env.local(&inverse)?.ball[inverse.own_team as usize]
            .ok_or("Missing native inverse thrower")?;
        let attack = inverse_env.attack(&inverse, actor)?;
        let flight = inverse_env.flight(&inverse)?;
        let time = crate::native_ai::time_info(&context, inverse.own_team)?;
        let turns = context
            .turn_state
            .as_ref()
            .ok_or("Missing native action quota")?
            .actions_per_turn as f32;
        let found = crate::native_ai_attack::find(
            &inverse,
            &attack,
            crate::native_ai_attack::Finder {
                points: turns,
                ball_position: context.ball_position,
                turn_left: time.turn_left,
                selected: None,
                idea: None,
                invert: true,
                corner: false,
            },
            &flight,
            rng,
        )?;
        raw.extend(found.raw);
        if let Some(best) = found.ranked.first() {
            if let Some(Some(item)) = best.steps.first().map(|s| s.payload) {
                let action = crate::native_ai_adapter::portable_action(best.value, &[item])?;
                if let Some(crate::native_ai_runtime::Command::Play {
                    native_id, target, ..
                }) = action.commands.first()
                {
                    if native_id == "throw_in" {
                        if let Some(recipient) = map.at(*target) {
                            let p = crate::native_ai_map::position(&map.players[recipient].values)?;
                            let d = if map.own_team == 0 { 1 } else { -1 };
                            for (at, control) in
                                [([p[0] - d, p[1]], false), ([p[0] + d, p[1]], true)]
                            {
                                let ranked = cover(map, env, at, control, points)?;
                                if !ranked.is_empty() {
                                    return Ok(Found {
                                        ranked,
                                        raw,
                                        reject: false,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut context = env.context.clone();
    context.restarts[1 - map.own_team as usize].throw_in = true;
    let fallback = crate::native_ai_defense::find(
        map,
        &Environment {
            scene: env.scene,
            context: &context,
        },
        points,
        crate::native_ai::time_info(env.context, map.own_team)?.turn_left,
        None,
        rng,
    )?;
    raw.extend(fallback.raw);
    Ok(Found {
        ranked: fallback.ranked,
        raw,
        reject: fallback.reject,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_uses_native_header_and_control_priorities_without_mutating_board() {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        for r in &mut c.restarts {
            r.pressing = Some(vec![]);
            r.corner_cover = Some(vec![]);
            r.capture_gk_used = Some(false);
            r.trick_used = Some(0);
        }
        let map = Map::from_match(&s, &c, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let env = Environment {
            scene: &s,
            context: &c,
        };
        let at = (1..11)
            .flat_map(|x| (0..7).map(move |y| [x, y]))
            .find(|p| map.at(*p).is_none())
            .unwrap();
        let a = cover(&map, &env, at, false, 2.).unwrap();
        let b = cover(&map, &env, at, true, 2.).unwrap();
        assert!(!a.is_empty());
        assert!(!b.is_empty());
        assert!(a.iter().all(|r| r.steps.len() == 1));
        assert!(b[0].value > a[0].value);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        assert!(cover(&map, &env, [-1, 3], false, 2.).unwrap().is_empty());
    }
}
