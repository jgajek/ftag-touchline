//! Installed AI evasion candidate and trace callbacks. Ordinary feints/dribbles
//! retain their join-time estimates; winger break-ins recompute theirs during
//! tracing. All changes are queued on the native reversible projection map.
use crate::{
    format::Result,
    native_ai_map::{attributes, position, Map, Move},
    native_ai_movement as movement, native_ai_skill as skill,
    roster::Value,
};
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/native-ai-evade.json"))
            .expect("native AI evasion definitions")
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Feint,
    Dribble,
    Winger,
    KickForward,
    FeintKick,
    DribbleKick,
}
impl Action {
    pub fn id(self) -> &'static str {
        match self {
            Self::Feint | Self::FeintKick => "avoid_trick",
            Self::Dribble | Self::DribbleKick => "evade",
            Self::Winger => "evade2",
            Self::KickForward => "kick_forward",
        }
    }
    pub fn is_kick(self) -> bool {
        matches!(self, Self::FeintKick | Self::DribbleKick)
    }
    fn parameters(self) -> Result<&'static serde_json::Value> {
        match self {
            Self::Feint | Self::FeintKick => skill::parameters("atr"),
            Self::KickForward => skill::parameters("kfw"),
            Self::Dribble | Self::DribbleKick => Ok(&rules()["actions"]["action_evade"]),
            Self::Winger => Ok(&rules()["actions"]["action_evade2"]),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub action: Action,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub chance: f32,
    pub bonus: f32,
    pub free: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Estimate {
    pub chance: f32,
    pub extra: f32,
}
fn valid(p: [i32; 2]) -> bool {
    (0..12).contains(&p[0]) && (0..7).contains(&p[1])
}
fn man(map: &Map, i: usize) -> Result<&Value> {
    Ok(&map
        .players
        .get(i)
        .ok_or("Missing native evasion player")?
        .values)
}
fn check_actor(map: &Map, i: usize, stage: &str) -> Result<()> {
    if map
        .players
        .get(i)
        .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
    {
        Err(format!("Invalid native evasion actor during {stage}: slot {i}, field {:?}, own team {}", map.players.get(i).map(|m| m.field_id), map.own_team))
    } else {
        Ok(())
    }
}
fn pressed(v: &Value) -> Result<bool> {
    let rows = match v.required("patch")? {
        Value::Object(v) | Value::Table(v) => v,
        _ => return Err("Invalid native evasion patch list".into()),
    };
    Ok(rows
        .iter()
        .any(|(_, v)| v.member("id").and_then(Value::text) == Some("pressing_target")))
}
fn protected(map: &Map, actor: usize) -> Result<bool> {
    let m = man(map, actor)?;
    let p = position(m)?;
    let goal = if map.own_team == 0 { 0 } else { 11 };
    let front = if map.own_team == 0 { 1 } else { 10 };
    Ok(m.required("role")?.text() == Some("gk")
        && (p == [goal, 3] || p[0] == front && (2..=4).contains(&p[1])))
}
fn attribute_chance(map: &Map, actor: usize, other: usize) -> Result<f32> {
    let v0 = crate::native_math::round(attributes(man(map, actor)?)?[3] * 100.).max(1.);
    let v1 = crate::native_math::round(attributes(man(map, other)?)?[2] * 100.).max(1.);
    Ok((v0 + 1.) / (v0 + v1))
}
fn candidate(action: Action, p0: [i32; 2], p1: [i32; 2], chance: f32, bonus: f32) -> Candidate {
    Candidate {
        action,
        p0,
        p1,
        chance,
        bonus,
        free: f32::from(action == Action::Winger),
    }
}
fn opposite_at(map: &Map, p: [i32; 2]) -> Option<usize> {
    map.at(p)
        .filter(|&i| map.players[i].field_id / 100 != map.own_team as u32)
}
/// enum_avoid_trick_kick; native keeper reference is other_team.list[0].
pub fn kick_origins(
    map: &Map,
    actor: usize,
    keeper: usize,
    action: Action,
    level: u8,
) -> Result<Vec<[i32; 2]>> {
    check_actor(map, actor, "kick_origins")?;
    if !action.is_kick()
        || level > 2
        || map
            .players
            .get(keeper)
            .is_none_or(|m| m.field_id / 100 == map.own_team as u32)
    {
        return Err("Invalid native evasion-kick origins".into());
    }
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    if pressed(man(map, actor)?)? || position(man(map, keeper)?)? != goal {
        return Ok(vec![]);
    }
    let front = [if map.own_team == 0 { 10 } else { 1 }, 3];
    Ok(match level {
        0 => vec![front],
        1 => vec![[front[0], 2], [front[0], 4]],
        _ => vec![],
    })
}
pub fn kick_candidates(
    map: &Map,
    actor: usize,
    keeper: usize,
    action: Action,
    level: u8,
    age: f32,
    local: Option<&skill::LocalContext>,
) -> Result<Vec<Candidate>> {
    let points = kick_origins(map, actor, keeper, action, level)?;
    if points.is_empty() {
        return Ok(vec![]);
    }
    let (chance, bonus) = if action == Action::FeintKick {
        let r = skill::chance(map, actor, keeper, "atr", age, local, &mut vec![])?;
        (r.chance, r.bonus)
    } else {
        (attribute_chance(map, actor, keeper)?, 0.)
    };
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    Ok(points
        .into_iter()
        .map(|p| candidate(action, p, goal, chance, bonus))
        .collect())
}
/// join_avoid_trick and join_kick_forward. These joins intentionally omit CD
/// estimates; their denumerators below include them, matching the native split.
pub fn join(
    map: &Map,
    actor: usize,
    action: Action,
    target: [i32; 2],
    age: f32,
    local: Option<&skill::LocalContext>,
) -> Result<Option<Candidate>> {
    check_actor(map, actor, "join")?;
    if !valid(target) || !matches!(action, Action::Feint | Action::KickForward) {
        return Err("Invalid native evasion join".into());
    }
    let p0 = position(man(map, actor)?)?;
    let dx = target[0] - p0[0];
    let dy = target[1] - p0[1];
    let direction = if map.own_team == 0 { 1 } else { -1 };
    let param = action.parameters()?;
    let other = if action == Action::Feint {
        if dx * direction < 0 {
            return Ok(None);
        }
        let a = dx.abs();
        let b = dy.abs();
        let n = a.max(b);
        if n == 1 {
            opposite_at(map, target)
        } else if n == 2 && (a == b || a == 0 || b == 0) && param["range"].as_f64().unwrap() >= 2. {
            opposite_at(map, [p0[0] + dx.signum(), p0[1] + dy.signum()])
        } else {
            return Ok(None);
        }
    } else {
        let n = dx.abs();
        if dx.signum() != direction
            || dy != 0
            || n < param["min_range"].as_f64().unwrap() as i32
            || n > param["range"].as_f64().unwrap() as i32
            || map.at(target).is_some()
        {
            return Ok(None);
        }
        let middle = [p0[0] + 2 * direction, p0[1]];
        if middle != target && map.at(middle).is_some() {
            return Ok(None);
        }
        opposite_at(map, [p0[0] + direction, p0[1]])
    };
    let Some(other) = other else {
        return Ok(None);
    };
    let r = skill::chance(
        map,
        actor,
        other,
        if action == Action::Feint {
            "atr"
        } else {
            "kfw"
        },
        age,
        local,
        &mut vec![],
    )?;
    Ok((r.chance > 0.2).then(|| candidate(action, p0, target, r.chance, r.bonus)))
}
fn winger_chance(map: &Map, actor: usize, target: [i32; 2]) -> Result<f32> {
    let p0 = position(man(map, actor)?)?;
    let path = crate::movement::trace(p0, target);
    let param = Action::Winger.parameters()?;
    let v0 = crate::native_math::round(
        (attributes(man(map, actor)?)?[3] * param["p0%"].as_f64().unwrap() as f32) * 100.,
    );
    let damp = param["p1%"].as_f64().unwrap() as f32;
    let mut chance = 1.;
    // Native evade2_chance starts at index 1, excluding the first route square.
    for p in path.iter().skip(1) {
        if let Some(i) = map.at(*p) {
            let v1 =
                crate::native_math::round((attributes(man(map, i)?)?[2] * damp) * 100.).max(1.);
            chance *= (v0 + 1.) / (v0 + v1);
        }
    }
    chance *= movement::cd_capture_chance_with_damp(map, actor, target, &path, damp)?;
    Ok(chance)
}
/// Native denum callbacks. Skill enablement, learned level and availability
/// filtering belong to merge.filter_action and the caller's full finder.
pub fn enumerate(
    map: &Map,
    actor: usize,
    action: Action,
    depth: usize,
    age: f32,
    local: Option<&skill::LocalContext>,
) -> Result<Vec<Candidate>> {
    check_actor(map, actor, "enumerate")?;
    if action.is_kick() {
        return Err("Use native evasion-kick origin enumeration".into());
    }
    let p0 = position(man(map, actor)?)?;
    let direction = if map.own_team == 0 { 1 } else { -1 };
    let param = action.parameters()?;
    if action == Action::Winger {
        let class = man(map, actor)?.required("class")?.text();
        if !matches!(class, Some("lf" | "rf")) {
            return Ok(vec![]);
        }
        if depth == 0 && pressed(man(map, actor)?)? {
            return Ok(vec![]);
        }
        let mut start = if class == Some("rf") {
            [10, 6]
        } else {
            [10, 0]
        };
        let mut end = if class == Some("rf") {
            [10, 4]
        } else {
            [10, 2]
        };
        if map.own_team == 1 {
            start = [11 - start[0], 6 - start[1]];
            end = [11 - end[0], 6 - end[1]];
        }
        if p0 != start {
            return Ok(vec![]);
        }
        // evade2_enum compares numeric route-cell teams with info.team, left
        // null by create_map/init. VM opcode132/op768 returns false on different
        // value tags, so this check rejects neither side nor empty (-1) cells.
        // See research/native-vm-comparison-evidence.json. Do not substitute
        // own_team for this scratch member: that changes installed behavior.
        return Ok(vec![candidate(
            action,
            p0,
            end,
            winger_chance(map, actor, end)?,
            1.,
        )]);
    }
    if action == Action::KickForward {
        let far = [
            p0[0] + direction * param["range"].as_f64().unwrap() as i32,
            p0[1],
        ];
        let near = [far[0] - direction, far[1]];
        let at = [near[0] - direction, near[1]];
        if !(0..12).contains(&at[0]) {
            return Ok(vec![]);
        }
        let Some(other) = opposite_at(map, at) else {
            return Ok(vec![]);
        };
        let r = skill::chance(map, actor, other, "kfw", age, local, &mut vec![])?;
        if r.chance == 0. {
            return Ok(vec![]);
        }
        let mut result = vec![];
        for target in [near, far] {
            if !crate::play_calculator::playable_point(target)
                || map.at(target).is_some()
                || target == far && map.at(near).is_some()
            {
                continue;
            }
            let chance = r.chance * movement::cd_capture_chance(map, actor, target, &[at])?;
            result.push(candidate(action, p0, target, chance, r.bonus));
        }
        return Ok(result);
    }
    if action == Action::Dribble && depth == 0 && pressed(man(map, actor)?)? {
        return Ok(vec![]);
    }
    if protected(map, actor)? {
        return Ok(vec![]);
    }
    let range = param["range"].as_f64().unwrap() as i32;
    let mut result = vec![];
    for (other, m) in map.players.iter().enumerate() {
        if m.field_id / 100 == map.own_team as u32 {
            continue;
        }
        let p1 = position(&m.values)?;
        if (p1[0] - p0[0]).abs().max((p1[1] - p0[1]).abs()) > range
            || (p1[0] - p0[0]) * direction < 0
        {
            continue;
        }
        let (chance, bonus) = if action == Action::Feint {
            let r = skill::chance(map, actor, other, "atr", age, local, &mut vec![])?;
            if r.chance == 0. {
                continue;
            }
            (r.chance, r.bonus)
        } else {
            (attribute_chance(map, actor, other)?, 0.)
        };
        let chance = chance * movement::cd_capture_chance(map, actor, p1, &[p1])?;
        result.push(candidate(action, p0, p1, chance, bonus));
    }
    Ok(result)
}
pub fn trace(map: &mut Map, c: Candidate, opposing_wall: bool) -> Result<Estimate> {
    if !valid(c.p0) || !valid(c.p1) || !c.chance.is_finite() {
        return Err("Invalid native evasion trace".into());
    }
    // trace_kick_forward tests destination occupancy before resolving p0.
    if c.action == Action::KickForward && map.at(c.p1).is_some() {
        return Ok(Estimate { chance: c.chance, extra: 0. });
    }
    let actor = map.at(c.p0).ok_or("Missing native evasion trace actor")?;
    // Native trace callbacks resolve the current occupant, without the own-team
    // restriction used by candidate generation. Earlier projected steps can
    // replace that occupant; the callback's blocker/chance rules still apply.
    if c.action == Action::Winger {
        let chance = winger_chance(map, actor, c.p1)?;
        let path = crate::movement::trace(c.p0, c.p1);
        map.queue(Move::new(actor, c.p0, c.p1, true))?;
        let mut previous = c.p0;
        for p in path {
            if let Some(other) = map.at(p) {
                map.queue(Move::new(other, p, previous, false))?;
            }
            previous = p;
        }
        return Ok(Estimate { chance, extra: 15. });
    }
    let mut other = None;
    for p in crate::movement::trace(c.p0, c.p1) {
        if let Some(i) = opposite_at(map, p) {
            other = Some(i);
        }
    }
    let Some(other) = other else {
        if opposing_wall {
            map.queue(Move::new(actor, position(man(map, actor)?)?, c.p1, true))?;
            return Ok(Estimate {
                chance: c.chance,
                extra: 0.,
            });
        }
        return Ok(Estimate {
            chance: -1.,
            extra: 0.,
        });
    };
    map.queue(Move::new(actor, position(man(map, actor)?)?, c.p1, true))?;
    if c.action != Action::KickForward
        && (matches!(c.action, Action::Dribble | Action::DribbleKick)
            || c.p1 == position(man(map, other)?)?)
    {
        map.queue(Move::new(other, position(man(map, other)?)?, c.p0, false))?;
    }
    Ok(Estimate {
        chance: c.chance,
        extra: 0.,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_map::Man;
    fn player(team: u8, slot: usize, p: [i32; 2], class: &str) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text(class.into())).unwrap();
        values
            .put(
                "role",
                Value::Text(if class == "gk" { "gk" } else { "mf" }.into()),
            )
            .unwrap();
        values.put("potential", Value::Number(10.)).unwrap();
        values.put("energy", Value::Number(100.)).unwrap();
        for key in ["prec", "pass", "atak", "cont"] {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
            values
                .member_mut("base")
                .unwrap()
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
        }
        for (kind, short, _) in crate::field_player::ability_catalog() {
            values
                .member_mut(kind)
                .unwrap()
                .put(short, Value::Number(0.))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    fn sample() -> Map {
        Map::new(
            vec![player(0, 0, [7, 3], "cm"), player(1, 0, [8, 3], "cm")],
            0,
        )
        .unwrap()
    }
    fn pressing(map: &mut Map) {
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
    }
    #[test]
    fn displaced_trace_actor_rejects_the_plan_without_aborting_the_finder() {
        let mut map = Map::new(vec![
            player(1, 0, [8, 3], "cm"), player(0, 0, [7, 3], "cm"),
        ], 1).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let c = candidate(Action::Dribble, [7, 3], [8, 3], 0.5, 0.);
        assert_eq!(trace(&mut map, c, false).unwrap().chance, -1.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        assert!(enumerate(&map, 1, Action::Dribble, 0, 0., None).is_err());
    }
    #[test]
    fn occupied_kick_forward_does_not_require_an_actor_at_its_old_origin() {
        let mut map = sample();
        let before = serde_json::to_value(&map).unwrap();
        let c = candidate(Action::KickForward, [6, 3], [8, 3], 0.4, 0.);
        assert_eq!(trace(&mut map, c, false).unwrap().chance, 0.4);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn dribble_swaps_actor_first_and_reverts_exactly() {
        let mut map = sample();
        let before = serde_json::to_value(&map).unwrap();
        let c = enumerate(&map, 0, Action::Dribble, 0, 0., None).unwrap()[0];
        assert_eq!((c.p1, c.chance, c.bonus), ([8, 3], 101f32 / 200., 0.));
        assert_eq!(trace(&mut map, c, false).unwrap().chance, c.chance);
        assert_eq!(
            map.moves.iter().map(|m| m.player).collect::<Vec<_>>(),
            [0, 1]
        );
        map.update().unwrap();
        assert_eq!(map.at([8, 3]), Some(0));
        assert_eq!(map.at([7, 3]), Some(1));
        assert!(map.players[0].values.required("on").unwrap().truthy());
        assert!(!map.players[1].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn pressing_rejects_only_depth_zero_dribble() {
        let mut map = sample();
        pressing(&mut map);
        assert!(enumerate(&map, 0, Action::Dribble, 0, 0., None)
            .unwrap()
            .is_empty());
        assert_eq!(
            enumerate(&map, 0, Action::Dribble, 1, 0., None)
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn skill_joins_preserve_native_forward_geometry_and_denumerator_order() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let mut map = Map::new(
                vec![
                    player(team, 0, mirror([6, 3]), "cm"),
                    player(1 - team, 0, mirror([7, 3]), "cm"),
                ],
                team,
            )
            .unwrap();
            for short in ["atr", "kfw"] {
                map.players[0]
                    .values
                    .member_mut("skill")
                    .unwrap()
                    .put(short, Value::Number(2.))
                    .unwrap();
            }
            let c = join(&map, 0, Action::Feint, mirror([7, 3]), 0., None)
                .unwrap()
                .unwrap();
            assert_eq!(c.bonus, 1.);
            assert!(join(&map, 0, Action::Feint, mirror([5, 3]), 0., None)
                .unwrap()
                .is_none());
            assert!(join(&map, 0, Action::Feint, mirror([8, 4]), 0., None)
                .unwrap()
                .is_none());
            let candidates = enumerate(&map, 0, Action::KickForward, 0, 0., None).unwrap();
            assert_eq!(
                candidates.iter().map(|c| c.p1).collect::<Vec<_>>(),
                [mirror([8, 3]), mirror([9, 3])]
            );
            assert_eq!(
                join(&map, 0, Action::KickForward, mirror([9, 3]), 0., None)
                    .unwrap()
                    .unwrap()
                    .chance,
                candidates[1].chance
            );
            assert!(join(&map, 0, Action::KickForward, mirror([8, 4]), 0., None)
                .unwrap()
                .is_none());
        }
    }
    #[test]
    fn protected_keeper_and_backward_targets_are_excluded_on_both_sides() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let map = Map::new(
                vec![
                    player(team, 0, mirror([1, 3]), "gk"),
                    player(1 - team, 0, mirror([2, 3]), "cm"),
                ],
                team,
            )
            .unwrap();
            assert!(enumerate(&map, 0, Action::Dribble, 0, 0., None)
                .unwrap()
                .is_empty());
            let map = Map::new(
                vec![
                    player(team, 0, mirror([7, 3]), "cm"),
                    player(1 - team, 0, mirror([6, 3]), "cm"),
                    player(1 - team, 1, mirror([7, 4]), "cm"),
                ],
                team,
            )
            .unwrap();
            let candidates = enumerate(&map, 0, Action::Dribble, 0, 0., None).unwrap();
            assert_eq!(candidates.len(), 1);
            assert_eq!(candidates[0].p1, mirror([7, 4]));
        }
    }
    #[test]
    fn feint_jump_leaves_blocker_but_dribble_relocates_last_blocker() {
        for action in [Action::Feint, Action::Dribble, Action::KickForward] {
            let mut map = sample();
            let before = serde_json::to_value(&map).unwrap();
            let c = candidate(action, [7, 3], [9, 3], 0.75, 1.);
            trace(&mut map, c, false).unwrap();
            assert_eq!(
                map.moves.len(),
                if action == Action::Dribble { 2 } else { 1 }
            );
            map.update().unwrap();
            assert_eq!(map.at([9, 3]), Some(0));
            assert_eq!(
                map.at(if action == Action::Dribble {
                    [7, 3]
                } else {
                    [8, 3]
                }),
                Some(1)
            );
            map.revert(None).unwrap();
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        }
    }
    #[test]
    fn missing_blocker_needs_a_wall_and_occupied_kick_forward_is_a_native_noop() {
        let mut map = Map::new(vec![player(0, 0, [7, 3], "cm")], 0).unwrap();
        let c = candidate(Action::Feint, [7, 3], [8, 3], 0.7, 1.);
        assert_eq!(trace(&mut map, c, false).unwrap().chance, -1.);
        assert!(map.moves.is_empty());
        assert_eq!(trace(&mut map, c, true).unwrap().chance, 0.7);
        assert_eq!(map.moves.len(), 1);
        let mut map = sample();
        let c = candidate(Action::KickForward, [7, 3], [8, 3], 0.6, 1.);
        assert_eq!(trace(&mut map, c, false).unwrap().chance, 0.6);
        assert!(map.moves.is_empty());
    }
    #[test]
    fn winger_trace_skips_first_probability_but_displaces_every_route_occupant() {
        let mut map = Map::new(
            vec![
                player(0, 0, [10, 6], "rf"),
                player(1, 0, [10, 5], "cm"),
                player(1, 1, [10, 4], "cm"),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let c = candidate(Action::Winger, [10, 6], [10, 4], 0., 1.);
        let r = trace(&mut map, c, false).unwrap();
        assert_eq!((r.chance, r.extra), (101f32 / 150., 15.));
        assert_eq!(
            map.moves.iter().map(|m| m.player).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        map.update().unwrap();
        assert_eq!(map.at([10, 4]), Some(0));
        assert_eq!(map.at([10, 6]), Some(1));
        assert_eq!(map.at([10, 5]), Some(2));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn winger_enumeration_null_team_does_not_reject_friendly_or_enemy_occupants() {
        for team in 0..2 {
            for class in ["lf", "rf"] {
                for occupant in [None, Some(team), Some(1 - team)] {
                    let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
                    let y = if class == "rf" { 6 } else { 0 };
                    let end_y = if class == "rf" { 4 } else { 2 };
                    let mut players = vec![player(team, 0, mirror([10, y]), class)];
                    if let Some(side) = occupant {
                        players.push(player(side, 1, mirror([10, end_y]), "cm"));
                    }
                    let mut map = Map::new(players, team).unwrap();
                    let c = enumerate(&map, 0, Action::Winger, 0, 0., None).unwrap();
                    assert_eq!(c.len(), 1);
                    assert_eq!(
                        (c[0].p1, c[0].bonus, c[0].free),
                        (mirror([10, end_y]), 1., 1.)
                    );
                    pressing(&mut map);
                    assert!(enumerate(&map, 0, Action::Winger, 0, 0., None)
                        .unwrap()
                        .is_empty());
                    assert_eq!(
                        enumerate(&map, 0, Action::Winger, 1, 0., None)
                            .unwrap()
                            .len(),
                        1
                    );
                }
            }
        }
    }
    #[test]
    fn evasion_kick_requires_designated_keeper_on_goal_and_preserves_origin_order() {
        for team in 0..2 {
            let goal = if team == 0 { 11 } else { 0 };
            let front = if team == 0 { 10 } else { 1 };
            let mut map = Map::new(
                vec![
                    player(team, 0, [5, 3], "cm"),
                    player(1 - team, 0, [goal, 3], "gk"),
                ],
                team,
            )
            .unwrap();
            assert_eq!(
                kick_origins(&map, 0, 1, Action::DribbleKick, 0).unwrap(),
                [[front, 3]]
            );
            assert_eq!(
                kick_origins(&map, 0, 1, Action::FeintKick, 1).unwrap(),
                [[front, 2], [front, 4]]
            );
            assert!(kick_origins(&map, 0, 1, Action::DribbleKick, 2)
                .unwrap()
                .is_empty());
            let c = kick_candidates(&map, 0, 1, Action::DribbleKick, 0, 0., None).unwrap()[0];
            assert_eq!(
                (c.p1, c.chance, c.bonus, c.free),
                ([goal, 3], 101f32 / 200., 0., 0.)
            );
            pressing(&mut map);
            assert!(kick_origins(&map, 0, 1, Action::DribbleKick, 0)
                .unwrap()
                .is_empty());
        }
    }
}
