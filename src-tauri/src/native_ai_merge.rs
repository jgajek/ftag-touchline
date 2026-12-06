//! Installed merge.find_pass/find_pass_offset/merge_pass/merge_pass2.
//! Candidate ordering and native action-budget gates are preserved. These
//! joins consume no RNG; reach generation and final noisy selection are separate.
use crate::{
    format::Result,
    native_ai_map::{position, Map},
    native_ai_menu::PassHost,
    native_ai_plan::{self as plan, Item},
};
#[derive(Clone, Copy, Default)]
pub struct Flags {
    pub first_move: bool,
    pub out_kick: bool,
}
fn own(map: &Map, actor: usize) -> Result<()> {
    if map
        .players
        .get(actor)
        .is_none_or(|p| p.field_id / 100 != map.own_team as u32)
    {
        return Err("Invalid native pass-merge player".into());
    }
    Ok(())
}
/// Native fast_pass_list contains only far_pass. It is still subject to the
/// first-move, throw and learned-skill filters; it is not an extra action grant.
pub fn find_pass(
    map: &Map,
    host: &PassHost,
    source: usize,
    target: [i32; 2],
    depth: usize,
    fast: bool,
    flags: Flags,
) -> Result<Vec<Vec<Item>>> {
    own(map, source)?;
    let first = flags.first_move && depth == 0;
    let out = flags.out_kick && depth == 0;
    let mut plans = vec![];
    for action in 0..4 {
        if fast && action != 2 || out != (action == 1) || first && matches!(action, 1 | 2) {
            continue;
        }
        if action == 2 {
            if !host.movement.enable_skill
                || map.players[source]
                    .values
                    .required("skill")?
                    .required("fps")?
                    .number()?
                    == 0.
            {
                continue;
            }
            if host.movement.local.is_none() {
                return Err("Native pass merge requires captured local skill context".into());
            }
        }
        let item = match action {
            0 => crate::native_ai_flight::join_pass(map, source, target, &host.flight)?
                .map(Item::Pass),
            1 => crate::native_ai_pass_extra::join_throw(
                map,
                source,
                host.thrower
                    .ok_or("Native pass merge requires designated thrower")?,
                target,
            )?
            .map(Item::AerialPass),
            2 => crate::native_ai_long_pass::join(
                map,
                source,
                target,
                host.movement.age,
                &host.flight,
                host.movement.local.as_ref(),
            )?
            .map(Item::LongPass),
            _ => crate::native_ai_pass_extra::join_lofted(map, source, target, &host.flight)?
                .map(Item::AerialPass),
        };
        if let Some(item) = item {
            plans.push(vec![item]);
        }
    }
    Ok(plans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_ai_menu::MovementHost, native_ai_movement_extra::tests::man};

    fn fixture() -> (Map, PassHost) {
        let map = Map::new(
            vec![
                man(0, 0, [3, 3], "cm"),
                man(0, 1, [6, 3], "cm"),
                man(0, 2, [5, 1], "cm"),
            ],
            0,
        )
        .unwrap();
        let host = PassHost {
            movement: MovementHost {
                enable_skill: false,
                age: 0.,
                local: None,
            },
            flight: Default::default(),
            thrower: Some(0),
            wall: None,
        };
        (map, host)
    }
    fn ids(plans: &[Vec<Item>]) -> Vec<Vec<String>> {
        plans
            .iter()
            .map(|p| p.iter().map(|i| plan::ranking_step(*i).action).collect())
            .collect()
    }
    #[test]
    fn direct_pass_order_and_restart_gates_match_native_lists() {
        let (map, host) = fixture();
        let direct = find_pass(&map, &host, 0, [6, 3], 0, false, Flags::default()).unwrap();
        assert_eq!(
            ids(&direct),
            vec![
                vec!["action_pass.pass".to_string()],
                vec!["action_pass.lofted_pass".to_string()]
            ]
        );
        assert!(find_pass(&map, &host, 0, [6, 3], 0, true, Flags::default())
            .unwrap()
            .is_empty());
        let flags = Flags {
            first_move: false,
            out_kick: true,
        };
        let out = find_pass(&map, &host, 0, [6, 3], 0, false, flags).unwrap();
        assert!(out
            .iter()
            .flatten()
            .all(|p| matches!(p, Item::AerialPass(c) if c.thrower.is_some())));
        assert_eq!(
            ids(&find_pass(&map, &host, 0, [6, 3], 1, false, flags).unwrap()),
            ids(&direct)
        );
        let first = Flags {
            first_move: true,
            out_kick: false,
        };
        assert!(find_pass(&map, &host, 0, [6, 3], 0, true, first)
            .unwrap()
            .is_empty());
    }
    #[test]
    fn delivery_is_direct_then_relay_and_preserves_board() {
        let (map, host) = fixture();
        let before = serde_json::to_value(&map).unwrap();
        let c = Context {
            source: 0,
            receiver: 1,
            maximum: [11, 3],
            points: 3.,
            projected: Some(2.),
            flags: Flags::default(),
        };
        let all = merge_pass2(&map, &host, c, &[]).unwrap();
        let direct = merge_pass(&map, &host, 0, 1, &[], 0, false, c.flags).unwrap();
        assert!(!direct.is_empty());
        assert_eq!(ids(&all[..direct.len()]), ids(&direct));
        assert!(all[direct.len()..].iter().all(|p| p.len() == 2));
        assert!(all.len() > direct.len());
        // Native inspects suffix budget with physical points, even when the
        // caller supplied a larger projected budget. Each relay suffix here
        // is one pass, so one physical point forces an initial far-pass list.
        let exhausted_suffix = Context { points: 1., ..c };
        assert_eq!(
            ids(&merge_pass2(&map, &host, exhausted_suffix, &[]).unwrap()),
            ids(&direct)
        );
        let mut excluded = c;
        excluded.maximum = [5, 3];
        assert!(merge_pass2(&map, &host, excluded, &[]).unwrap().is_empty());
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        let mut depleted = c;
        depleted.projected = Some(0.);
        assert!(merge_pass2(&map, &host, depleted, &[]).unwrap().is_empty());
        depleted.projected = Some(-1.);
        assert!(!merge_pass2(&map, &host, depleted, &[]).unwrap().is_empty());
    }
    #[test]
    fn layoff_replaces_first_carry_even_at_kickoff_but_not_during_throw() {
        let (mut map, mut host) = fixture();
        map.players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("pfw", crate::roster::Value::Number(1.))
            .unwrap();
        host.movement.enable_skill = true;
        host.movement.local = Some(crate::native_ai_skill::LocalContext {
            genius_factor: 3.,
            ball: [Some(0), None],
            pressing: Default::default(),
            wall: [None, None],
        });
        let carry = crate::native_ai_movement::enumerate_basic(
            &map,
            1,
            crate::native_ai_movement::BasicAction::CarryBall,
            0,
        )
        .unwrap()
        .into_iter()
        .find(|c| c.movement.p1 == [7, 3])
        .unwrap();
        let suffix = vec![vec![Item::Movement(carry)]];
        let first = Flags {
            first_move: true,
            out_kick: false,
        };
        let merged = merge_pass(&map, &host, 0, 1, &suffix, 0, false, first).unwrap();
        assert!(
            matches!(merged.last().unwrap().as_slice(), [Item::ForwardPass(c)] if c.p1 == [7, 3])
        );
        assert!(merged[..merged.len() - 1].iter().all(|p| p.len() == 2));
        let out = Flags {
            first_move: false,
            out_kick: true,
        };
        // The offset helper is called at depth zero even for a relay suffix.
        assert!(find_pass_offset(&map, &host, 0, [7, 3], [6, 3], 0, out)
            .unwrap()
            .is_empty());
        assert!(!find_pass_offset(&map, &host, 0, [7, 3], [6, 3], 1, out)
            .unwrap()
            .is_empty());
        assert!(merge_pass(&map, &host, 0, 1, &suffix, 1, false, out)
            .unwrap()
            .iter()
            .all(|p| !p.iter().any(|i| matches!(i, Item::ForwardPass(_)))));
    }
}
/// Offset replacement deliberately has no first-move/corner filter. The
/// installed helper tests only throw state, learned skill and offset distance.
pub fn find_pass_offset(
    map: &Map,
    host: &PassHost,
    source: usize,
    target: [i32; 2],
    receiver_at: [i32; 2],
    depth: usize,
    flags: Flags,
) -> Result<Vec<Vec<Item>>> {
    own(map, source)?;
    if flags.out_kick && depth == 0
        || !host.movement.enable_skill
        || map.players[source]
            .values
            .required("skill")?
            .required("pfw")?
            .number()?
            == 0.
    {
        return Ok(vec![]);
    }
    let p = crate::native_ai_skill::parameters("pfw")?;
    if (target[0] - receiver_at[0])
        .abs()
        .max((target[1] - receiver_at[1]).abs())
        > p["offset"].as_f64().unwrap() as i32
    {
        return Ok(vec![]);
    }
    if host.movement.local.is_none() {
        return Err("Native offset pass merge requires captured local context".into());
    }
    Ok(crate::native_ai_pass_extra::join_forward(
        map,
        source,
        target,
        receiver_at,
        host.wall,
        host.movement.age,
        &host.flight,
        host.movement.local.as_ref(),
    )?
    .map(|c| vec![vec![Item::ForwardPass(c)]])
    .unwrap_or_default())
}
pub fn combine(prefixes: &[Vec<Item>], suffixes: &[Vec<Item>]) -> Vec<Vec<Item>> {
    let mut plans = vec![];
    for a in prefixes {
        for b in suffixes {
            plans.push(a.iter().chain(b).copied().collect());
        }
    }
    plans
}
pub fn merge_pass(
    map: &Map,
    host: &PassHost,
    source: usize,
    receiver: usize,
    next: &[Vec<Item>],
    depth: usize,
    fast: bool,
    flags: Flags,
) -> Result<Vec<Vec<Item>>> {
    own(map, receiver)?;
    let at = position(&map.players[receiver].values)?;
    let direct = find_pass(map, host, source, at, depth, fast, flags)?;
    if next.is_empty() {
        return Ok(direct);
    }
    let mut plans = combine(&direct, next);
    for suffix in next {
        let Some(first) = suffix.first() else {
            continue;
        };
        // Both ordinary and bonus carries have id move_ball. The optional
        // native link_pass_forward placeholder is not emitted by current menus.
        let target = match first {
            Item::Movement(c) if c.movement.carries_ball => Some(c.movement.p1),
            Item::SpecialMove(c) if c.movement.carries_ball => Some(c.movement.p1),
            _ => None,
        };
        if let Some(target) = target {
            // Native merge_pass does not forward its depth argument to this
            // helper: offset joins always see their default depth zero.
            let offsets = find_pass_offset(map, host, source, target, at, 0, flags)?;
            for offset in offsets {
                plans.push(
                    offset
                        .into_iter()
                        .chain(suffix.iter().skip(1).copied())
                        .collect(),
                );
            }
        }
    }
    Ok(plans)
}
#[derive(Clone, Copy)]
pub struct Context {
    pub source: usize,
    pub receiver: usize,
    pub maximum: [i32; 2],
    pub points: f32,
    pub projected: Option<f32>,
    pub flags: Flags,
}
pub fn merge_pass2(
    map: &Map,
    host: &PassHost,
    c: Context,
    next: &[Vec<Item>],
) -> Result<Vec<Vec<Item>>> {
    own(map, c.source)?;
    own(map, c.receiver)?;
    let projected = c.projected.unwrap_or(c.points);
    if !c.points.is_finite() || !projected.is_finite() {
        return Err("Invalid native pass-merge budget".into());
    }
    let direction = if map.own_team == 0 { 1 } else { -1 };
    let ahead = |p: [i32; 2]| (p[0] - c.maximum[0]) * direction > 0;
    if ahead(position(&map.players[c.receiver].values)?) {
        return Ok(vec![]);
    }
    let mut plans = merge_pass(
        map,
        host,
        c.source,
        c.receiver,
        next,
        0,
        projected == 0.,
        c.flags,
    )?;
    for (relay, man) in map.players.iter().enumerate() {
        if man.field_id / 100 != map.own_team as u32
            || relay == c.receiver
            || relay == c.source
            || ahead(position(&man.values)?)
            || !man.values.required("on")?.truthy()
        {
            continue;
        }
        let onward = merge_pass(
            map,
            host,
            relay,
            c.receiver,
            next,
            1,
            projected == 0.,
            c.flags,
        )?;
        for suffix in onward {
            let first = suffix.first().ok_or("Empty native relay pass plan")?;
            let mut turn = (projected - 1.) + plan::command(first).bonus;
            let commands = suffix.iter().map(plan::command).collect::<Vec<_>>();
            if crate::native_ai_trace::plan_budget(&commands, c.points)?.remaining == 0. {
                turn = 0.;
            }
            let incoming = find_pass(
                map,
                host,
                c.source,
                position(&man.values)?,
                0,
                turn == 0.,
                c.flags,
            )?;
            for prefix in incoming {
                plans.push(prefix.into_iter().chain(suffix.iter().copied()).collect());
            }
        }
    }
    Ok(plans)
}
