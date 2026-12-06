//! Installed bonus movement denumerator and move_ball_kick origin callbacks.
//! Bonus means extra distance, not an action-point or free-age bonus.
use crate::{
    format::Result,
    native_ai_map::{attributes, position, Map},
    native_ai_movement as movement,
    roster::Value,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    BonusMove,
    BonusCarry,
    CarryKick,
}
#[derive(Clone, Copy)]
pub struct Candidate {
    pub action: Action,
    pub movement: movement::Movement,
    pub chance: f32,
}
fn player(map: &Map, actor: usize) -> Result<&Value> {
    let m = map
        .players
        .get(actor)
        .ok_or("Missing native bonus movement actor")?;
    if m.field_id / 100 != map.own_team as u32 {
        return Err("Invalid native bonus movement side".into());
    }
    Ok(&m.values)
}
fn pressed(m: &Value) -> Result<bool> {
    let rows = match m.required("patch")? {
        Value::Object(v) | Value::Table(v) => v,
        _ => return Err("Invalid native bonus movement patch list".into()),
    };
    Ok(rows
        .iter()
        .any(|(_, p)| p.member("id").and_then(Value::text) == Some("pressing_target")))
}
fn kind(ball: bool) -> movement::BasicAction {
    if ball {
        movement::BasicAction::CarryBall
    } else {
        movement::BasicAction::Move
    }
}
pub fn in_range(map: &Map, actor: usize, to: [i32; 2], ball: bool) -> Result<bool> {
    let m = player(map, actor)?;
    let from = position(m)?;
    let dx = (from[0] - to[0]).abs();
    let dy = (from[1] - to[1]).abs();
    let base = movement::basic_range(map, actor, kind(ball))?;
    if dx.max(dy) <= base {
        return Ok(true);
    }
    if dx.max(dy) > 4 {
        return Ok(false);
    }
    let class = m
        .required("class")?
        .text()
        .ok_or("Invalid native bonus movement class")?;
    let bonus = match class {
        "rm" | "lm" => {
            if dy == 0 {
                3
            } else {
                1
            }
        }
        "rd" | "ld" => {
            if dy == 0 {
                2
            } else {
                1
            }
        }
        "rf" | "lf" => 1,
        "dm" | "cm" if !ball => 1,
        _ => 0,
    };
    if bonus == 0 {
        return Ok(false);
    }
    let path = crate::movement::trace(from, to);
    // Native use_normal starts at zero. Origin and intermediate squares must
    // all be bonus squares; the destination is deliberately not checked.
    Ok(path.len().saturating_sub(1) <= bonus
        && std::iter::once(&from)
            .chain(path.iter().take(path.len().saturating_sub(1)))
            .all(|p| crate::match_attributes::class_zone(class, map.own_team, *p)))
}
/// action_move.gather_capture_block/gather_df, restricted to the empty route
/// accepted by denum_bonus_move. Off-route supporters are reserved once in
/// native opponent-list order and merged at each empty reaction square.
fn flank_chance(map: &Map, actor: usize, to: [i32; 2]) -> Result<f32> {
    let from = position(player(map, actor)?)?;
    let own_goal = if map.own_team == 0 { 0 } else { 11 };
    if (to[0] - from[0]) * (own_goal - from[0]) > 0 {
        return Ok(1.);
    }
    let path = crate::movement::trace(from, to);
    let inner = &path[1..path.len() - 1]; // Native starts at index 1.
    let mut used = vec![false; map.players.len()];
    for p in inner {
        if let Some(i) = map.at(*p) {
            if map.players[i].field_id / 100 != map.own_team as u32 {
                used[i] = true;
            }
        }
    }
    static DAMP: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    let damp = *DAMP.get_or_init(|| {
        let parameters: serde_json::Value =
            serde_json::from_str(include_str!("../data/native-ai-movement.json"))
                .expect("native movement rules");
        parameters["flank_capture"]["df"].as_f64().unwrap() as f32
    });
    let v0 = crate::native_math::round(attributes(player(map, actor)?)?[3] * 100.).max(1.);
    let mut chance = 1.;
    for p in inner {
        if map.at(*p).is_some() {
            continue;
        }
        let mut leader: Option<usize> = None;
        let mut attack = 0.;
        for (i, m) in map.players.iter().enumerate() {
            if m.field_id / 100 == map.own_team as u32 || used[i] {
                continue;
            }
            let at = position(&m.values)?;
            if (at[0] - p[0]).abs().max((at[1] - p[1]).abs()) > 1 {
                continue;
            }
            used[i] = true;
            let v = attributes(&m.values)?[2] * damp;
            // Retain native addition order as the higher-energy/attack leader
            // changes. Tie comparison uses the current merged attack value.
            if let Some(old) = leader {
                let old_energy = map.players[old].values.required("energy")?.number()?;
                let energy = m.values.required("energy")?.number()?;
                if old_energy < energy || old_energy == energy && attack < v {
                    attack = v + attack;
                    leader = Some(i);
                } else {
                    attack += v;
                }
            } else {
                leader = Some(i);
                attack = v;
            }
        }
        if leader.is_some() {
            let v1 = crate::native_math::round(attack * 100.).max(1.);
            chance *= (v0 + 1.) / (v0 + v1);
        }
    }
    Ok(chance)
}
pub fn enumerate_bonus(
    map: &Map,
    actor: usize,
    ball: bool,
    _depth: usize,
) -> Result<Vec<Candidate>> {
    let m = player(map, actor)?;
    // The installed callback overwrites depth=0, even when reach passes >0.
    if pressed(m)? {
        return Ok(vec![]);
    }
    let from = position(m)?;
    let base = movement::basic_range(map, actor, kind(ball))?;
    let mut result = vec![];
    // Unlike ordinary denum_move this callback scans y, then x.
    for y in 0..7 {
        for x in 1..11 {
            let to = [x, y];
            if map.at(to).is_some()
                || (from[0] - x).abs().max((from[1] - y).abs()) <= base
                || !in_range(map, actor, to, ball)?
            {
                continue;
            }
            if ball
                && crate::movement::trace(from, to)
                    .iter()
                    .any(|p| map.at(*p).is_some())
            {
                continue;
            }
            let chance = if ball {
                let flank = if crate::movement_range::flank_capture(from, to) {
                    flank_chance(map, actor, to)?
                } else {
                    1.
                };
                flank * movement::cd_capture_chance(map, actor, to, &[])?
            } else {
                1.
            };
            result.push(Candidate {
                action: if ball {
                    Action::BonusCarry
                } else {
                    Action::BonusMove
                },
                movement: movement::Movement {
                    p0: from,
                    p1: to,
                    carries_ball: ball,
                    checks_path: ball,
                },
                chance,
            });
        }
    }
    Ok(result)
}
pub fn kick_eligible(map: &Map, actor: usize, keeper: usize) -> Result<bool> {
    let m = player(map, actor)?;
    let other = map
        .players
        .get(keeper)
        .ok_or("Missing native running-kick keeper")?;
    if other.field_id / 100 == map.own_team as u32 {
        return Err("Invalid native running-kick context".into());
    }
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    Ok(position(&other.values)? != goal && !pressed(m)?)
}
pub fn kick_origins(map: &Map, actor: usize, keeper: usize, level: u8) -> Result<Vec<[i32; 2]>> {
    if level > 2 {
        return Err("Invalid native running-kick level".into());
    }
    if !kick_eligible(map, actor, keeper)? || level != 0 {
        return Ok(vec![]);
    }
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    let range = movement::basic_range(map, actor, movement::BasicAction::CarryBall)?;
    let mut result = vec![];
    for x in (goal[0] - range).max(1)..=(goal[0] + range).min(10) {
        for y in (goal[1] - range).max(0)..=(goal[1] + range).min(6) {
            let p = [x, y];
            if crate::movement::trace(p, goal)
                .iter()
                .any(|p| map.at(*p).is_some())
            {
                continue;
            }
            result.push(p);
        }
    }
    Ok(result)
}
pub fn kick_candidates(
    map: &Map,
    actor: usize,
    keeper: usize,
    level: u8,
) -> Result<Vec<Candidate>> {
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    Ok(kick_origins(map, actor, keeper, level)?
        .into_iter()
        .map(|p| Candidate {
            action: Action::CarryKick,
            movement: movement::Movement {
                p0: p,
                p1: goal,
                carries_ball: true,
                checks_path: true,
            },
            chance: 1.,
        })
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{native_ai_map::Man, native_ai_plan as plan};
    pub(crate) fn man(team: u8, slot: usize, p: [i32; 2], class: &str) -> Man {
        let mut v = crate::field_player::create(slot, team).unwrap();
        v.put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
            .unwrap();
        v.put("class", Value::Text(class.into())).unwrap();
        v.put(
            "role",
            Value::Text(if class == "gk" { "gk" } else { "mf" }.into()),
        )
        .unwrap();
        v.put("energy", Value::Number(100.)).unwrap();
        v.put("potential", Value::Number(10.)).unwrap();
        v.put("on", Value::Number(1.)).unwrap();
        for key in ["prec", "pass", "atak", "cont"] {
            v.member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
        }
        for (kind, short, _) in crate::field_player::ability_catalog() {
            v.member_mut(kind)
                .unwrap()
                .put(short, Value::Number(0.))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: v.into(),
        }
    }
    pub(crate) fn context(p: [i32; 2]) -> plan::Context {
        plan::Context {
            points: 3.,
            initial_ball: p,
            focal_player: 0,
            flight: Default::default(),
            skill: None,
            capture: None,
        }
    }
    #[test]
    fn bonus_routes_match_class_zone_limits_and_both_side_orientations() {
        for (class, from, to, ball, expected) in [
            ("lm", [4, 0], [8, 0], true, true),
            ("lm", [4, 1], [6, 2], true, false),
            ("lm", [4, 0], [6, 1], true, true),
            ("lm", [4, 2], [8, 2], true, false),
            ("ld", [4, 0], [7, 0], true, true),
            ("ld", [4, 0], [8, 0], true, false),
            ("cm", [5, 3], [7, 3], false, true),
            ("cm", [5, 3], [7, 3], true, false),
            ("rf", [9, 6], [10, 4], true, true),
            ("rf", [9, 6], [10, 3], true, false),
        ] {
            for team in 0..2 {
                let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
                let from = mirror(from);
                let to = mirror(to);
                let map = Map::new(vec![man(team, 0, from, class)], team).unwrap();
                assert_eq!(
                    in_range(&map, 0, to, ball).unwrap(),
                    expected,
                    "{class} {team} {from:?}->{to:?}"
                );
                assert_eq!(
                    enumerate_bonus(&map, 0, ball, 0)
                        .unwrap()
                        .iter()
                        .any(|c| c.movement.p1 == to),
                    expected
                );
            }
        }
    }
    #[test]
    fn bonus_enumerator_uses_y_then_x_order_and_excludes_normal_range() {
        let map = Map::new(vec![man(0, 0, [4, 0], "lm")], 0).unwrap();
        for ball in [false, true] {
            let c = enumerate_bonus(&map, 0, ball, 0).unwrap();
            assert!(c
                .windows(2)
                .all(|c| (c[0].movement.p1[1], c[0].movement.p1[0])
                    < (c[1].movement.p1[1], c[1].movement.p1[0])));
            assert!(c
                .iter()
                .all(|c| (c.movement.p1[0] - 4).abs().max(c.movement.p1[1].abs()) > 1));
        }
    }
    #[test]
    fn bonus_pressing_always_checks_depth_zero_and_only_carry_needs_empty_route() {
        let mut map = Map::new(vec![man(0, 0, [4, 0], "lm"), man(1, 0, [5, 0], "cm")], 0).unwrap();
        assert!(enumerate_bonus(&map, 0, false, 0)
            .unwrap()
            .iter()
            .any(|c| c.movement.p1 == [8, 0]));
        assert!(!enumerate_bonus(&map, 0, true, 0)
            .unwrap()
            .iter()
            .any(|c| c.movement.p1 == [8, 0]));
        map.players[0]
            .values
            .put(
                "patch",
                Value::Object(vec![(
                    String::new(),
                    Value::Object(vec![("id".into(), Value::Text("pressing_target".into()))]),
                )]),
            )
            .unwrap();
        for depth in [0, 1, 2] {
            for ball in [false, true] {
                assert!(enumerate_bonus(&map, 0, ball, depth).unwrap().is_empty());
            }
        }
    }
    #[test]
    fn flank_estimate_reserves_support_once_and_trace_overwrites_it_with_cd_chance() {
        let mut map = Map::new(
            vec![
                man(0, 0, [4, 0], "lm"),
                man(1, 0, [6, 1], "cm"),
                man(1, 1, [7, 1], "cm"),
            ],
            0,
        )
        .unwrap();
        map.players[2]
            .values
            .member_mut("param")
            .unwrap()
            .put("atak", Value::Number(2.))
            .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let candidate = enumerate_bonus(&map, 0, true, 0)
            .unwrap()
            .into_iter()
            .find(|c| c.movement.p1 == [8, 0])
            .unwrap();
        assert_eq!(candidate.chance, 101f32 / 190.);
        let out = plan::evaluate(
            &mut map,
            &[plan::Item::SpecialMove(candidate)],
            &context([4, 0]),
        )
        .unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.chance, 1.); // Native trace_move overwrites preliminary flank probability.
        assert_eq!(out.features.act, 2.); // No bonus point despite the name.
        map.update().unwrap();
        assert_eq!(map.at([8, 0]), Some(0));
        assert_eq!(map.at([6, 1]), Some(1)); // Trace does not move flank support.
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn backward_flank_run_and_support_near_only_the_skipped_first_square_are_uncontested() {
        for target in [[1, 0], [8, 0]] {
            let map = Map::new(vec![man(0, 0, [4, 0], "lm"), man(1, 0, [4, 1], "cm")], 0).unwrap();
            assert_eq!(
                enumerate_bonus(&map, 0, true, 0)
                    .unwrap()
                    .into_iter()
                    .find(|c| c.movement.p1 == target)
                    .unwrap()
                    .chance,
                1.
            );
        }
    }
    #[test]
    fn undefended_goal_origins_keep_occupied_origin_but_trace_route_and_designated_keeper() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let mut map = Map::new(
                vec![
                    man(team, 0, mirror([10, 3]), "mf"),
                    man(1 - team, 0, mirror([9, 0]), "gk"),
                ],
                team,
            )
            .unwrap();
            map.players[0]
                .values
                .put("class_star", Value::Number(2.))
                .unwrap();
            let origins = kick_origins(&map, 0, 1, 0).unwrap();
            assert!(origins.contains(&mirror([10, 3])));
            assert!(!origins.contains(&mirror([9, 3]))); // Its path crosses the actor at 10,3.
            assert!(kick_origins(&map, 0, 1, 1).unwrap().is_empty());
            assert!(kick_origins(&map, 0, 1, 2).unwrap().is_empty());
            let c = kick_candidates(&map, 0, 1, 0)
                .unwrap()
                .into_iter()
                .find(|c| c.movement.p0 == mirror([10, 3]))
                .unwrap();
            let out = plan::evaluate(
                &mut map,
                &[plan::Item::SpecialMove(c)],
                &context(mirror([10, 3])),
            )
            .unwrap();
            assert!(!out.failed);
            assert_eq!((out.features.chance, out.features.kick), (1., 1.));
            map.revert(None).unwrap();
            map.players[1]
                .values
                .put(
                    "p",
                    Value::Vector(mirror([11, 3]).map(|v| v as f32).to_vec()),
                )
                .unwrap();
            // Rebuild cells after changing the synthetic fixture.
            let map = Map::new(map.players, team).unwrap();
            assert!(kick_origins(&map, 0, 1, 0).unwrap().is_empty());
        }
    }
}
