//! Native setup_advance_action / setup_advance_begin for an ordinary field turn.
use crate::{
    discipline::Captured,
    draw_forecast::Snapshot,
    format::Result,
    play_calculator::{point, Scene},
};

pub(crate) struct Move {
    pub player: usize,
    pub tile: [i32; 2],
    pub reason: &'static str,
}
#[derive(Default)]
pub(crate) struct Advance {
    pub moves: Vec<Move>,
    pub effects: Vec<crate::turn_patches::Effect>,
    pub extra_point: bool,
    pub switched: bool,
    pub period_end: bool,
    pub updated: bool,
}
fn occupant(s: &Scene, tile: [i32; 2]) -> Option<usize> {
    s.players.iter().position(|p| !p.wall && point(p) == tile)
}
fn relocate(s: &mut Scene, i: usize, tile: [i32; 2], reason: &'static str, events: &mut Vec<Move>) {
    s.players[i].x = tile[0];
    s.players[i].y = tile[1];
    events.push(Move {
        player: i,
        tile,
        reason,
    });
}
fn offset(s: &Scene, i: usize, d: i32) -> Result<[i32; 2]> {
    let p = &s.players[i];
    let edge = match p.class.as_str() {
        "LF" => d,
        "RF" => -d,
        _ => 0,
    };
    let mut ys = vec![];
    if edge == 1 {
        if p.y < 6 {
            ys.push(1);
        }
        ys.push(0);
        if p.y == 6 {
            ys.push(-1);
        }
        if p.y < 5 {
            ys.push(2);
        }
    } else if edge == -1 {
        if p.y > 0 {
            ys.push(-1);
        }
        ys.push(0);
        if p.y == 0 {
            ys.push(1);
        }
        if p.y > 1 {
            ys.push(-2);
        }
    } else {
        ys.push(0);
        if p.y > if p.class == "CF" { 2 } else { 0 } {
            ys.push(-1);
        }
        if p.y < if p.class == "CF" { 4 } else { 6 } {
            ys.push(1);
        }
    }
    for step in 1..=10 {
        let x = p.x + d * step;
        if (d > 0 && x > 9) || (d < 0 && x < 2) {
            continue;
        }
        for &dy in &ys {
            let tile = [x, p.y + dy];
            if (0..12).contains(&x) && (0..7).contains(&tile[1]) && occupant(s, tile).is_none() {
                return Ok(tile);
            }
        }
    }
    Err("No native goal-clearance destination is available".into())
}
pub(crate) fn clear_gate(
    s: &mut Scene,
    c: &Captured,
    team: u8,
    only: Option<usize>,
    events: &mut Vec<Move>,
) -> Result<()> {
    let other_goal = if team == 0 { 11 } else { 0 };
    let d = if team == 0 { -1 } else { 1 };
    let mut indices: Vec<_> = s
        .players
        .iter()
        .enumerate()
        .filter(|(i, p)| p.team == team && only.is_none_or(|j| *i == j))
        .map(|(i, _)| i)
        .collect();
    if let Some(roster) = &c.restarts[team as usize].roster {
        indices.sort_by_key(|i| {
            roster
                .active
                .iter()
                .position(|m| m.field_id == s.players[*i].id)
                .unwrap_or(roster.active.len() + *i)
        });
    }
    for i in indices {
        let p = &s.players[i];
        if (p.x - other_goal).abs() > 1 || (p.x - other_goal).abs().max((p.y - 3).abs()) > 5 {
            continue;
        }
        let tile = offset(s, i, d)?;
        relocate(
            s,
            i,
            tile,
            "Player clears the goal area for the next turn",
            events,
        );
    }
    Ok(())
}
// action_move.reaction_move grants positional XP and flushes its learning
// badge as well as charging reaction energy. Its XP uses native turn_p0.
fn cost(s: &mut Scene, c: &mut Captured, i: usize) -> Result<()> {
    let id = s.players[i].id;
    crate::action_progress::experience(c, id, "reaction_move", 1, None)?;
    crate::action_progress::clear_learning(c, Some(id))?;
    let p = &mut s.players[i];
    crate::movement::apply_action_energy(
        p,
        c.players.get(&p.id),
        &s.weather,
        c.game.action_duration as f64,
        &[2.],
    );
    Ok(())
}
/// execute_action applies this after update_team has aged Motivation, but
/// before setup_advance grants extra points or resets availability at turn end.
/// `failed` is the script's info.failed, not the displayed outcome's success.
pub(crate) fn complete_availability(
    s: &Scene,
    c: &mut Captured,
    actor: usize,
    failed: bool,
    other_skip: bool,
) -> bool {
    if other_skip {
        return false;
    }
    let p = &s.players[actor];
    let Some(n) = c.players.get_mut(&p.id) else {
        return false;
    };
    let anger = n
        .native_patches
        .as_ref()
        .map_or(n.luck_bonus > 0, |patches| {
            patches.iter().any(|patch| patch.id == "luck")
        });
    // skill2.extend_action uses native class fw at tiers 1 and 2. Specialized
    // forwards do not inherit this ability. The installed script literally
    // checks action_corner_maple, whereas Olympic kick's title is
    // skill_corner_maple, so that skill does not receive this exception.
    let extend = matches!(p.class.as_str(), "F" | "FW")
        && matches!(
            s.action.as_str(),
            "precision" | "power" | "cannon" | "corner_basic"
        );
    let forced = matches!(s.action.as_str(), "pressing" | "e_pressing" | "ask_pass");
    if forced || failed && !anger && !extend {
        let changed = !n.unavailable;
        n.unavailable = true;
        changed
    } else {
        false
    }
}
/// execute_action clears the acting side's existing restart flags even when
/// the chosen play fails or scores. Newly requested arrangements are separate.
/// set_ball/reset_ball have already updated the real team's local ball slot.
pub(crate) fn complete_action_fields(s: &Scene, c: &mut Captured, ball: Option<u32>, team: u8) {
    let r = &mut c.restarts[team as usize];
    r.corner = false;
    r.throw_in = false;
    r.free_kick = false;
    r.goal_kick = false;
    r.first_move = false;
    sync_ball_slots(s, c, ball);
}
pub(crate) fn sync_ball_slots(s: &Scene, c: &mut Captured, ball: Option<u32>) {
    for side in 0..2u8 {
        c.restarts[side as usize].ball_slot = ball
            .and_then(|id| {
                let p = s.players.iter().find(|p| p.id == id && p.team == side)?;
                // Live IDs encode the native slot and preserve holes from cards.
                if p.id / 100 == side as u32 && (1..=11).contains(&(p.id % 100)) {
                    Some((p.id % 100 - 1) as i32)
                } else {
                    s.players
                        .iter()
                        .filter(|p| p.team == side)
                        .position(|p| p.id == id)
                        .map(|i| i as i32)
                }
            })
            .unwrap_or(-1);
    }
}
/// field_action.enable_skip gates the human End Turn button. Restart input
/// phases have their own finish-placement choices and never use this action.
pub(crate) fn can_end(c: &Captured, team: u8) -> bool {
    let r = &c.restarts[team as usize];
    !c.ball_hand
        && !c.ball_head
        && !r.first_move
        && !r.free_kick
        && !r.corner
        && !r.throw_in
        && !r.goal_kick
        && c.restarts.iter().all(|r| r.phase.is_none())
}
/// setup_advance_action runs before the chosen play and all contact checks.
/// No captured turn state means an independent scenario, with no clock model.
pub(crate) fn validate_begin(c: &Captured, team: u8) -> Result<()> {
    for r in &c.restarts {
        if let Some(p) = &r.phase {
            p.validate()?;
            if p.kind == "penalty" {
                return Err(
                    "Finish the penalty selection in the game, then read the match again".into(),
                );
            }
            return Err(
                "Finish the restart placements in the game, then read the match again".into(),
            );
        }
    }
    let Some(t) = &c.turn_state else {
        return Ok(());
    };
    t.validate()?;
    if team != c.active_team() {
        return Err("The acting player does not belong to the active team".into());
    }
    if t.terminated {
        return Err("The captured period has ended".into());
    }
    for r in &c.restarts {
        if !r.turns_remaining.is_finite()
            || r.turns_remaining.fract() != 0.
            || !(0. ..=1000000.).contains(&r.turns_remaining)
        {
            return Err("Invalid captured action-point counter".into());
        }
    }
    if c.restarts[team as usize].turns_remaining < 1. {
        return Err("The acting team has no action points remaining".into());
    }
    if !c.game.action_duration.is_finite() || !(0. ..=1000.).contains(&c.game.action_duration) {
        return Err("Invalid captured action duration".into());
    }
    Ok(())
}
pub(crate) fn begin(c: &mut Captured, team: u8) -> Result<()> {
    validate_begin(c,team)?;
    let Some(mut t)=c.turn_state.clone() else {return Ok(());};
    c.game.duration += c.game.action_duration;
    if !t.duration_extra_locked && c.game.duration >= 43. {
        t.max_duration = 45. + ((t.duration_extra + 0.9) as i32).min(3) as f32;
        t.duration_extra_locked = true;
    }
    c.restarts[team as usize].turns_remaining -= 1.;
    c.turn_state = Some(t);
    Ok(())
}
/// action_evade2 calls reverse_turn before moving: refund its point and clock,
/// and reverse_action on both teams offsets only Motivation's action age.
pub(crate) fn reverse_action(c: &mut Captured, team: u8) -> Result<()> {
    if c.turn_state.is_some() {
        c.game.duration -= c.game.action_duration;
        c.restarts[team as usize].turns_remaining += 1.;
    }
    for n in c.players.values_mut() {
        if let Some(patches) = &mut n.native_patches {
            for p in patches.iter_mut().filter(|p| p.id == "luck") {
                if let Some(age) = p.action_age {
                    p.action_age = Some(
                        age.checked_add(1)
                            .ok_or("Native patch action age overflow")?,
                    );
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
pub(crate) fn advance(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    ball: Option<u32>,
    ball_pos: &mut [i32; 2],
    team: u8,
    skill_result: i32,
) -> Result<Advance> {
    begin(c, team)?;
    let extra = prepare_advance(c, team, skill_result);
    finish(s, c, rng, raw, ball, ball_pos, team, extra)
}
/// setup_advance consumes skip flags before any goal/restart/ordinary branch.
/// Returns whether the acting side received an extra point. No time, energy,
/// availability or RNG changes occur in this common prefix.
pub(crate) fn prepare_advance(c: &mut Captured, team: u8, skill_result: i32) -> bool {
    let Some(t) = c.turn_state.as_mut() else {
        return false;
    };
    let other = 1 - team;
    if skill_result == -1 {
        t.skip[team as usize] = true;
    }
    if skill_result == 2 {
        t.skip[other as usize] = true;
    }
    if !t.skip[other as usize] {
        return false;
    }
    t.skip[other as usize] = false;
    c.restarts[team as usize].turns_remaining += 1.;
    t.extra_points[team as usize] += 1;
    true
}
/// Called only for a completed ordinary field play, after its deferred energy.
/// Restart/goal/halftime arrangements are separate native branches.
pub(crate) fn finish(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    ball: Option<u32>,
    ball_pos: &mut [i32; 2],
    team: u8,
    extra_point: bool,
) -> Result<Advance> {
    finish_impl(s, c, rng, raw, ball, ball_pos, team, extra_point, false)
}
pub(crate) fn finish_penalty(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    ball: Option<u32>,
    ball_pos: &mut [i32; 2],
    team: u8,
) -> Result<Advance> {
    finish_impl(s, c, rng, raw, ball, ball_pos, team, false, true)
}
fn finish_impl(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    ball: Option<u32>,
    ball_pos: &mut [i32; 2],
    team: u8,
    extra_point: bool,
    from_penalty: bool,
) -> Result<Advance> {
    let Some(mut t) = c.turn_state.clone() else {
        return Ok(Advance::default());
    };
    let other = 1 - team;
    let mut result = Advance {
        updated: true,
        extra_point,
        ..Default::default()
    };
    if c.restarts[team as usize].turns_remaining != 0. {
        c.turn_state = Some(t);
        return Ok(result);
    }
    if !from_penalty && c.game.duration >= t.max_duration {
        c.game.duration = t.max_duration;
        t.terminated = true;
        result.period_end = true;
        c.turn_state = Some(t);
        return Ok(result);
    }
    if !from_penalty {
        result.effects = crate::turn_patches::press(s, c, ball, team)?;
    }
    // setup_advance_begin.check_clear_gate, before point refresh and reactions.
    let own_goal = [if team == 0 { 0 } else { 11 }, 3];
    let invaders: Vec<_> = s
        .players
        .iter()
        .enumerate()
        .filter(|(_, p)| p.team == other && point(p) == own_goal)
        .map(|(i, _)| i)
        .collect();
    for i in invaders {
        clear_gate(s, c, other, Some(i), &mut result.moves)?;
    }
    if let Some(i) = ball.and_then(|id| {
        s.players
            .iter()
            .position(|p| p.id == id && p.team == other && p.is_goalkeeper())
    }) {
        let goal = [if other == 0 { 0 } else { 11 }, 3];
        let inner = if other == 0 { 1 } else { 10 };
        let p = &s.players[i];
        if point(p) == goal || p.x == inner && (2..=4).contains(&p.y) {
            relocate(
                s,
                i,
                goal,
                "Goalkeeper takes possession on the goal tile",
                &mut result.moves,
            );
            clear_gate(s, c, team, None, &mut result.moves)?;
            *ball_pos = goal;
        }
    }
    // field_action.setup_advance_begin calls reset_turn_p0 after goal
    // clearance and before point refresh / automatic reaction movements.
    // Positional XP on the next action must use this boundary position.
    for restart in &mut c.restarts {
        if let Some(roster) = restart.roster.as_mut() {
            for identity in &mut roster.active {
                let Some(player) = s.players.iter().find(|p| p.id == identity.field_id) else {
                    continue;
                };
                // Independent scenarios may retain roster identities without native runtime.
                let Some(runtime) = identity.runtime.as_mut() else { continue; };
                runtime.values.put("turn_p0", crate::roster::Value::Vector(
                    vec![player.x as f32, player.y as f32],
                ))?;
            }
        }
    }
    c.restarts[other as usize].trick_used = Some(0);
    c.restarts[other as usize].capture_gk_used = Some(false);
    c.restarts[other as usize].turns_remaining = t.actions_per_turn as f32;
    c.restarts[team as usize].turns_remaining = 0.;
    c.game.ball_team_turn = ball
        .and_then(|id| s.players.iter().find(|p| p.id == id))
        .map(|p| p.team as i8)
        .unwrap_or(-1);
    t.ball_age += 1;
    t.extra_points = [0, 0];
    for p in c.players.values_mut() {
        p.unavailable = false;
    }
    result
        .effects
        .extend(crate::turn_patches::expire(s, c, ball)?);
    result.switched = true;
    if !t.restart_active && !from_penalty {
        // Native get_attack_pmax excludes actual goalkeeper roles.
        let d = if other == 0 { 1 } else { -1 };
        let front = if other == 0 { 10 } else { 1 };
        let mut pmax = if other == 0 { 0 } else { 11 };
        for p in &s.players {
            if p.team == team && !p.is_goalkeeper() && (p.x - pmax) * d > 0 {
                pmax = p.x;
            }
        }
        let forwards: Vec<_> = s
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.team == other
                    && p.class == "CF"
                    && Some(p.id) != ball
                    && (2..=4).contains(&p.y)
                    && if other == 0 {
                        (7..=10).contains(&p.x)
                    } else {
                        (1..=4).contains(&p.x)
                    }
            })
            .map(|(i, _)| i)
            .collect();
        for i in forwards {
            let p = &s.players[i];
            if p.x == front || (pmax - p.x) * d <= 0 {
                continue;
            }
            let origin = point(p);
            let mut best = 100;
            let mut dest = None;
            for y in rng.generator.random_sequence(&[-1, 0, 1], raw) {
                let path = crate::movement::trace(origin, [front, 3 + y]);
                if let Some(&tile) = path.first() {
                    if path.len() < best && occupant(s, tile).is_none() {
                        best = path.len();
                        dest = Some(tile);
                    }
                }
            }
            if let Some(tile) = dest {
                relocate(
                    s,
                    i,
                    tile,
                    "Centre forward advances before the next turn",
                    &mut result.moves,
                );
                cost(s, c, i)?;
            }
        }
        let keeper_id = c.restarts[team as usize]
            .roster
            .as_ref()
            .and_then(|r| r.active.first())
            .map(|m| m.field_id)
            .or_else(|| {
                s.players
                    .iter()
                    .find(|p| p.team == team && p.is_goalkeeper())
                    .map(|p| p.id)
            });
        if let Some(i) = s.players.iter().position(|p| Some(p.id) == keeper_id) {
            let p = &s.players[i];
            let goal = [if team == 0 { 0 } else { 11 }, 3];
            let inner = if team == 0 { 1 } else { 10 };
            if p.is_goalkeeper()
                && Some(p.id) != ball
                && point(p) != goal
                && p.x == inner
                && (2..=4).contains(&p.y)
                && occupant(s, goal).is_none()
            {
                relocate(
                    s,
                    i,
                    goal,
                    "Goalkeeper returns to the goal tile before the next turn",
                    &mut result.moves,
                );
                cost(s, c, i)?;
            }
        }
    }
    result
        .effects
        .extend(crate::turn_patches::cancel_moved_ball(
            s, c, ball, *ball_pos,
        )?);
    crate::turn_patches::refresh(s, c, ball)?;
    for p in &s.players {
        if let Some(n) = c.players.get_mut(&p.id) {
            n.position = point(p);
            n.energy = p.energy as f32;
        }
    }
    // The penalty completion path changes possession without the ordinary
    // execute_action state.ball_pos write. Its gate-kick reset owns any later
    // coordinate update; a caught penalty retains the pre-penalty tile.
    if !from_penalty { c.ball_position = *ball_pos; }
    c.turn_state = Some(t);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discipline::{Context, Player, TurnState};
    #[test]
    fn automatic_reaction_movement_earns_positional_xp_without_rng_draws() {
        let (mut c, mut scene, _) = crate::field_match_reload::tests::fixture();
        c.game.gain_class_exp = Some(2.);
        let i = scene.players.iter().position(|p| p.id == 1).unwrap();
        let xp = |c: &Captured| c.restarts[0].roster.as_ref().unwrap().active[0].class_exp.iter().sum::<f32>();
        let before = xp(&c);
        let generator = serde_json::to_value(&c.campaign_generator).unwrap();
        cost(&mut scene, &mut c, i).unwrap();
        assert_eq!(xp(&c) - before, 2., "native GK doubles the one-point reaction_move grant");
        let runtime = &c.restarts[0].roster.as_ref().unwrap().active[0].runtime.as_ref().unwrap().values;
        assert!(runtime.member("learning").is_none_or(|v| matches!(v, crate::roster::Value::Null)));
        assert_eq!(serde_json::to_value(&c.campaign_generator).unwrap(), generator);
    }
    #[test]
    fn skip_prefix_applies_before_terminal_branches_without_starting_another_turn() {
        for team in 0..2u8 {
            for skill in [-1, 0, 1, 2] {
                let (_, mut c, _) = fixture();
                c.restarts[team as usize].turns_remaining = 0.;
                c.turn_state.as_mut().unwrap().skip[(1 - team) as usize] = true;
                let before = c.clone();
                assert!(prepare_advance(&mut c, team, skill));
                let t = c.turn_state.as_ref().unwrap();
                assert!(!t.skip[(1 - team) as usize]);
                assert_eq!(t.skip[team as usize], skill == -1);
                assert_eq!(c.restarts[team as usize].turns_remaining, 1.);
                assert_eq!(t.extra_points[team as usize], 1);
                assert_eq!(t.ball_age, before.turn_state.unwrap().ball_age);
                assert_eq!(c.game.duration, before.game.duration);
                assert_eq!(
                    serde_json::to_value(&c.players).unwrap(),
                    serde_json::to_value(&before.players).unwrap()
                );
                assert!(
                    !prepare_advance(&mut c, team, 1),
                    "a consumed opposing skip cannot grant twice"
                );
            }
        }
        let (_, mut c, _) = fixture();
        assert!(
            !prepare_advance(&mut c, 0, 0),
            "ordinary skill failure does not create a skip"
        );
        assert_eq!(c.turn_state.unwrap().skip, [false, false]);
    }
    #[test]
    fn completed_action_consumes_only_actor_restart_flags_and_preserves_native_slot_holes() {
        let (mut s, mut c, _) = fixture();
        s.players[3].id = 106;
        for r in &mut c.restarts {
            r.corner = true;
            r.throw_in = true;
            r.free_kick = true;
            r.goal_kick = true;
            r.first_move = true;
        }
        let points = c.restarts[0].turns_remaining;
        complete_action_fields(&s, &mut c, Some(106), 0);
        let r = &c.restarts[0];
        assert!(!r.corner && !r.throw_in && !r.free_kick && !r.goal_kick && !r.first_move);
        assert_eq!(r.turns_remaining, points);
        assert_eq!(r.ball_slot, -1);
        let other = &c.restarts[1];
        assert!(
            other.corner
                && other.throw_in
                && other.free_kick
                && other.goal_kick
                && other.first_move
        );
        assert_eq!(other.ball_slot, 5);
        complete_action_fields(&s, &mut c, None, 1);
        assert_eq!([c.restarts[0].ball_slot, c.restarts[1].ball_slot], [-1, -1]);
    }
    #[test]
    fn failure_availability_respects_native_classes_anger_and_other_skip() {
        for class in ["?", "F", "FW", "CF", "LF", "RF", "M", "GK"] {
            for action in [
                "tackle",
                "cross",
                "precision",
                "power",
                "cannon",
                "corner_basic",
                "olympic",
            ] {
                let (mut s, mut c, _) = fixture();
                s.players[1].class = class.into();
                s.action = action.into();
                let exempt = matches!(class, "F" | "FW")
                    && matches!(action, "precision" | "power" | "cannon" | "corner_basic");
                assert_eq!(
                    complete_availability(&s, &mut c, 1, true, false),
                    !exempt,
                    "{class} {action}"
                );
                assert_eq!(c.players[&2].unavailable, !exempt);
                c.players.get_mut(&2).unwrap().unavailable = false;
                assert!(!complete_availability(&s, &mut c, 1, true, true));
                assert!(
                    !c.players[&2].unavailable,
                    "other_skip bypasses failure restriction"
                );
                c.players.get_mut(&2).unwrap().native_patches =
                    Some(vec![crate::match_attributes::Patch {
                        id: "luck".into(),
                        action_age: Some(1),
                        modeled: true,
                        ..Default::default()
                    }]);
                assert!(!complete_availability(&s, &mut c, 1, true, false));
                s.action = "ask_pass".into();
                assert!(
                    complete_availability(&s, &mut c, 1, false, false),
                    "forced restriction overrides anger"
                );
            }
        }
    }
    fn player(
        id: u32,
        team: u8,
        x: i32,
        y: i32,
        class: &str,
    ) -> crate::play_calculator::Footballer {
        serde_json::from_value(serde_json::json!({"id":id,"team":team,"x":x,"y":y,"class":class,"name":format!("Player {id}"),"attributes":[1,10,1,10],"giftedness":0})).unwrap()
    }
    fn fixture() -> (Scene, Captured, Snapshot) {
        let s = Scene {
            players: vec![
                player(1, 0, 1, 2, "GK"),
                player(2, 0, 2, 5, "M"),
                player(101, 1, 11, 3, "GK"),
                player(102, 1, 3, 3, "CF"),
            ],
            actor: 2,
            ball: 2,
            target: [3, 5],
            action: "dribble".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        };
        let mut r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        r.balanced = false;
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        let mut c = Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: Some(TurnState {
                duration_base: 0.,
                max_duration: 45.,
                duration_extra: 0.,
                duration_extra_locked: false,
                period: 1,
                actions_per_turn: 3,
                ball_age: 0,
                skip: [false, false],
                extra_points: [0, 0],
                restart_active: false,
                terminated: false,
            }),
            campaign_generator: r.generator.clone(),
            game: Context {
                duration: 20.,
                ..Default::default()
            },
            players: s
                .players
                .iter()
                .map(|p| {
                    (
                        p.id,
                        Player {
                            id: p.id,
                            team: p.team,
                            position: point(p),
                            energy: 100.,
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [2, 5],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        c.restarts[0].turns_remaining = 1.;
        (s, c, r)
    }
    #[test]
    fn normal_boundary_consumes_three_cf_keys_then_returns_the_outgoing_keeper() {
        for mirror in [false, true] {
            let (mut s, mut c, mut r) = fixture();
            let team = u8::from(mirror);
            if mirror {
                for p in &mut s.players {
                    p.team = 1 - p.team;
                    p.x = 11 - p.x;
                }
                c.game.ball_team_turn = 1;
                c.restarts.swap(0, 1);
            }
            c.players.get_mut(&102).unwrap().unavailable = true;
            let mut ball = point(&s.players[1]);
            let mut raw = vec![];
            let history = r.history.clone();
            let f = advance(
                &mut s,
                &mut c,
                &mut r,
                &mut raw,
                Some(2),
                &mut ball,
                team,
                1,
            )
            .unwrap();
            assert!(f.switched);
            assert_eq!(raw.len(), 3);
            assert_eq!(r.history, history);
            assert_eq!(point(&s.players[3]), [if mirror { 9 } else { 2 }, 2]);
            assert_eq!(s.players[3].energy, 98.);
            assert_eq!(point(&s.players[0]), [if mirror { 11 } else { 0 }, 3]);
            assert_eq!(s.players[0].energy, 98.);
            assert!(f.moves[0].reason.starts_with("Centre forward"));
            assert!(f.moves[1].reason.starts_with("Goalkeeper returns"));
            assert_eq!(c.game.duration, 22.);
            assert_eq!(c.game.ball_team_turn, team as i8);
            assert_eq!(c.active_team(), 1 - team);
            assert_eq!(c.restarts[(1 - team) as usize].turns_remaining, 3.);
            assert!(!c.players[&102].unavailable);
            assert_eq!(c.turn_state.unwrap().ball_age, 1);
        }
    }
    #[test]
    fn successful_skill_keeps_the_last_point_and_stoppage_is_locked_before_period_end() {
        let (mut s, mut c, mut r) = fixture();
        let mut raw = vec![];
        let mut ball = [2, 5];
        let f = advance(&mut s, &mut c, &mut r, &mut raw, Some(2), &mut ball, 0, 2).unwrap();
        assert!(f.extra_point && !f.switched);
        assert_eq!(c.restarts[0].turns_remaining, 1.);
        assert_eq!(c.game.duration, 22.);
        assert!(raw.is_empty());
        assert_eq!(c.turn_state.as_ref().unwrap().extra_points, [1, 0]);
        c.game.duration = 42.;
        c.turn_state.as_mut().unwrap().duration_extra = 0.2;
        c.restarts[0].turns_remaining = 2.;
        advance(&mut s, &mut c, &mut r, &mut raw, Some(2), &mut ball, 0, 1).unwrap();
        assert_eq!(c.turn_state.as_ref().unwrap().max_duration, 46.);
        assert!(c.turn_state.as_ref().unwrap().duration_extra_locked);
        let f = advance(&mut s, &mut c, &mut r, &mut raw, Some(2), &mut ball, 0, -1).unwrap();
        assert!(f.period_end && !f.switched);
        assert_eq!(c.game.duration, 46.);
        assert!(c.turn_state.as_ref().unwrap().terminated);
        assert!(c.turn_state.unwrap().skip[0]);
        assert!(raw.is_empty());
    }
    #[test]
    fn blocked_cf_still_draws_all_keys_and_goal_clearance_preserves_winger_preferences() {
        let (mut s, mut c, mut r) = fixture();
        s.players.push(player(3, 0, 2, 2, "D"));
        s.players.push(player(4, 0, 2, 3, "D"));
        s.players.push(player(5, 0, 2, 4, "D"));
        let mut raw = vec![];
        let mut ball = [2, 5];
        advance(&mut s, &mut c, &mut r, &mut raw, Some(2), &mut ball, 0, 1).unwrap();
        assert_eq!(point(&s.players[3]), [3, 3]);
        assert_eq!(s.players[3].energy, 100.);
        assert_eq!(raw.len(), 3);
        let (mut s, mut c, mut r) = fixture();
        s.players[1].x = 10;
        s.players[1].y = 1;
        s.players[1].class = "LF".into();
        s.players[2].x = 10;
        s.ball = 101;
        ball = [10, 3];
        raw.clear();
        let f = advance(&mut s, &mut c, &mut r, &mut raw, Some(101), &mut ball, 0, 1).unwrap();
        assert_eq!(point(&s.players[2]), [11, 3]);
        assert_eq!(ball, [11, 3]);
        assert_eq!(point(&s.players[1]), [9, 0]);
        assert_eq!(s.players[1].energy, 100.);
        assert!(raw.is_empty());
        assert!(f.switched);
    }
}

/// Native enable_skill requires ball_age >= 1: the entire kickoff turn is protected.
/// Keep this shared by recommendation generation and contextual replay legality.
pub(crate) fn opening_skill_reason(action: &str, c: &Captured, team: u8) -> Option<&'static str> {
    ( (c.restarts[team as usize].first_move
        || c.turn_state.as_ref().is_some_and(|t| t.ball_age == 0))
        && matches!(action, "feint" | "nutmeg" | "cannon" | "longpass" | "layoff" | "rollup" | "olympic"))
        .then_some("Skills are unavailable throughout the kickoff turn")
}

/// The native kickoff UI locks selection to the current ball carrier until
/// that player completes the opening action. Apply that UI rule to simulations.
pub(crate) fn opening_actor_reason(
    scene: &crate::play_calculator::Scene,
    c: &Captured,
) -> Option<&'static str> {
    let actor = scene.players.iter().find(|p| p.id == scene.actor)?;
    let restart = &c.restarts[actor.team as usize];
    if !restart.first_move {
        return None;
    }
    let owner = restart
        .roster
        .as_ref()
        .and_then(|r| {
            usize::try_from(restart.ball_slot)
                .ok()
                .and_then(|i| r.active.get(i))
        })
        .map(|p| p.field_id)
        .unwrap_or(scene.ball);
    (scene.actor != owner)
        .then_some("The player with the ball must take the kickoff opening action")
}
