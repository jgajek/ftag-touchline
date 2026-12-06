//! Native set_team_offside / acquire_ball and their common offside handler.
use crate::{
    discipline::Captured,
    draw_forecast::Snapshot,
    format::Result,
    play_calculator::{point, Scene},
};

pub(crate) fn reset_offside(c: &mut Captured) {
    for n in c.players.values_mut() {
        n.offside = false;
        n.reject_ball = false;
    }
}
/// action.check_offside compares the live players, independently of the
/// forward-flight offside flags used by later loose-ball acquisition.
pub(crate) fn pass_offside(s: &Scene, c: &Captured, actor: usize, receiver: usize) -> bool {
    if c.game.tutorial_offside == -1 {
        return false;
    }
    let p = &s.players[actor];
    let r = &s.players[receiver];
    let dir = if r.team == 0 { 1 } else { -1 };
    (r.x - p.x) * dir > 0
        && !s.players.iter().any(|d| {
            d.team != r.team && !d.is_goalkeeper() && (d.x - r.x) * dir >= 0 && !c.game.force_foul
        })
}
/// action.set_ball: cancellation precedes ownership/hand changes. This does
/// not assign info.ball_pos; adjust_align/get_ball_pos does that separately.
pub(crate) fn set_ball(
    s: &mut Scene,
    c: &mut Captured,
    target: usize,
    hand: bool,
    acting_team: u8,
) -> Result<Vec<crate::turn_patches::Effect>> {
    reset_offside(c);
    let effects = crate::possession_support::cancel_for_set(s, c, target)?;
    let p = &s.players[target];
    let gate = if p.team == 0 { 0 } else { 11 };
    let inner = if p.team == 0 { 1 } else { 10 };
    let keeper = c
        .players
        .get(&p.id)
        .and_then(|n| n.role.as_deref())
        .map_or(p.is_goalkeeper(), |r| r == "gk");
    let caught =
        hand && keeper && (point(p) == [gate, 3] || p.x == inner && (2..=4).contains(&p.y));
    crate::turns::sync_ball_slots(s, c, Some(p.id));
    if caught && p.team != acting_team {
        c.restarts[acting_team as usize].turns_remaining = 0.;
    }
    c.ball_hand = caught;
    c.ball_head = false;
    c.ball_reflect = None;
    Ok(effects)
}
/// Native reset_ball clears ownership and flight state without clearing
/// offside/reject flags. Boundary requests and ball position follow at caller.
pub(crate) fn reset_ball(s: &Scene, c: &mut Captured) -> Result<Vec<crate::turn_patches::Effect>> {
    let effects = crate::possession_support::cancel_for_reset(s, c)?;
    crate::turns::sync_ball_slots(s, c, None);
    c.ball_hand = false;
    c.ball_head = false;
    c.ball_reflect = None;
    Ok(effects)
}
pub(crate) fn mark_forward(s: &Scene, c: &mut Captured, team: u8, from: [i32; 2], to: [i32; 2]) {
    let d = if team == 0 { 1 } else { -1 };
    if (to[0] - from[0]) * d <= 0 {
        return;
    }
    let mut front = from[0];
    for p in &s.players {
        if p.team != team && !p.is_goalkeeper() && (p.x - front) * d > 0 {
            front = p.x;
        }
    }
    for p in &s.players {
        if p.team == team && (p.x - front) * d > 0 {
            if let Some(n) = c.players.get_mut(&p.id) {
                n.offside = true;
            }
        }
    }
}
fn occupant(s: &Scene, tile: [i32; 2]) -> Option<usize> {
    if cfg!(feature="native-opposing-occupancy") {return crate::play_calculator::action_map_occupant(s,tile);}
    s.players.iter().position(|p| !p.wall && point(p) == tile)
}
pub(crate) struct Offside {
    pub effects: Vec<crate::turn_patches::Effect>,
    pub moves: Vec<(usize, [i32; 2])>,
    pub ended: bool,
    pub reset_ball: bool,
}
pub(crate) fn reset_position(
    s: &mut Scene,
    c: &Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    i: usize,
    remove: bool,
) {
    let p = &s.players[i];
    let start = c
        .players
        .get(&p.id)
        .and_then(|n| n.start_position)
        .unwrap_or(point(p));
    if point(p) == start && !remove {
        return;
    }
    let mut destination = None;
    if occupant(s, start).is_none() {
        destination = Some(start);
    } else {
        'search: for offset in [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5] {
            let x = start[0] + offset;
            if !(1..=10).contains(&x) {
                continue;
            }
            for _ in 0..2 {
                let y = start[1] + rng.integer(3, raw) as i32 - 1;
                if (0..=6).contains(&y) && occupant(s, [x, y]).is_none() {
                    destination = Some([x, y]);
                    break 'search;
                }
            }
        }
    }
    if let Some([x, y]) = destination {
        s.players[i].x = x;
        s.players[i].y = y;
    }
}
pub(crate) fn execute_offside(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    target: usize,
    ball: [i32; 2],
    team: u8,
) -> Result<Offside> {
    // execute_offside increments the captured offending team_list before
    // wall dispersal and every early return, including period end/tutorial.
    crate::action_progress::team_stat(c, s.players[target].team as usize, "violation_count", 1.)?;
    let mut moves = crate::movement::disperse_wall(s, c, rng, raw, ball, team)?;
    let ended = c.game.tutorial_offside != 1 && c.game.duration >= 43.;
    if ended {
        if let Some(t) = c.turn_state.as_mut() {
            t.terminated = true;
        }
    }
    let reset_ball = c.game.tutorial_offside != 1 && !ended;
    let mut effects = vec![];
    if reset_ball {
        let before: Vec<_> = s.players.iter().map(point).collect();
        let at = occupant(s, ball);
        if let Some(i) = at {
            reset_position(s, c, rng, raw, i, true);
        }
        effects = self::reset_ball(s, c)?;
        if at != Some(target) {
            reset_position(s, c, rng, raw, target, true);
        }
        let side = s.players[target].team;
        if let Some(i) = s.players.iter().position(|p| p.team == side) {
            if s.players[i].is_goalkeeper() {
                reset_position(s, c, rng, raw, i, false);
            }
        }
        if !crate::free_kicks::available(s, c) {
            c.restarts[1 - side as usize].free_kick = true;
        }
        c.ball_hand = false;
        c.ball_head = false;
        for (i, p) in s.players.iter().enumerate() {
            if before[i] != point(p) {
                moves.push((i, point(p)));
            }
        }
    }
    for p in &s.players {
        if let Some(n) = c.players.get_mut(&p.id) {
            n.position = point(p);
        }
    }
    Ok(Offside {
        effects,
        moves,
        ended,
        reset_ball,
    })
}
pub(crate) struct Acquisition {
    pub target: usize,
    pub offside: Option<Offside>,
    pub effects: Vec<crate::turn_patches::Effect>,
}
pub(crate) fn acquire(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    ball: [i32; 2],
    team: u8,
) -> Result<Option<Acquisition>> {
    // The second native loop can replace the acting side's first match.
    let mut target = None;
    for side in [team, 1 - team] {
        if let Some(i) = s
            .players
            .iter()
            .position(|p| p.team == side && point(p) == ball)
        {
            target = Some(i);
        }
    }
    let Some(target) = target else {
        return Ok(None);
    };
    let mut effects = vec![];
    let offside = if c
        .players
        .get(&s.players[target].id)
        .is_some_and(|n| n.offside)
    {
        Some(execute_offside(s, c, rng, raw, target, ball, team)?)
    } else {
        effects = set_ball(s, c, target, false, team)?;
        None
    };
    Ok(Some(Acquisition {
        target,
        offside,
        effects,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn set_ball_hands_require_native_keeper_role_own_area_and_requested_hand_mode() {
        for side in [0, 1] {
            for tile in [[11, 3], [10, 2], [10, 3], [10, 4], [10, 1], [9, 3]] {
                for hand in [false, true] {
                    for opponent in [false, true] {
                        let (mut s, mut c, _) = fixture();
                        if side == 0 {
                            for p in &mut s.players {
                                p.team = 1 - p.team;
                                p.x = 11 - p.x;
                                p.y = 6 - p.y;
                            }
                            for n in c.players.values_mut() {
                                n.team = 1 - n.team;
                            }
                        }
                        s.players[2].x = if side == 0 { 11 - tile[0] } else { tile[0] };
                        s.players[2].y = if side == 0 { 6 - tile[1] } else { tile[1] };
                        c.players.get_mut(&101).unwrap().role = Some("gk".into());
                        c.restarts[0].turns_remaining = 2.;
                        c.restarts[1].turns_remaining = 2.;
                        for n in c.players.values_mut() {
                            n.offside = true;
                            n.reject_ball = true;
                        }
                        c.ball_head = true;
                        c.ball_reflect = Some([3, 3]);
                        let before = c.ball_position;
                        let rng = serde_json::to_value(&c.campaign_generator).unwrap();
                        let actor = if opponent { 1 - side } else { side };
                        set_ball(&mut s, &mut c, 2, hand, actor).unwrap();
                        let caught = hand
                            && (tile == [11, 3] || tile[0] == 10 && (2..=4).contains(&tile[1]));
                        assert_eq!(c.ball_hand, caught);
                        assert!(!c.ball_head);
                        assert_eq!(c.ball_reflect, None);
                        assert_eq!(
                            c.restarts[actor as usize].turns_remaining,
                            if caught && opponent { 0. } else { 2. }
                        );
                        assert_eq!(c.restarts[side as usize].ball_slot, 0);
                        assert_eq!(c.restarts[1 - side as usize].ball_slot, -1);
                        assert_eq!(
                            c.ball_position, before,
                            "set_ball does not assign the position"
                        );
                        assert!(c.players.values().all(|n| !n.offside && !n.reject_ball));
                        assert_eq!(serde_json::to_value(&c.campaign_generator).unwrap(), rng);
                    }
                }
            }
        }
        let (mut s, mut c, _) = fixture();
        c.players.get_mut(&101).unwrap().role = Some("df".into());
        set_ball(&mut s, &mut c, 2, true, 0).unwrap();
        assert!(
            !c.ball_hand,
            "learned GK class cannot override a different native role"
        );
        s.players[2].class = "M".into();
        s.players[2].goalkeeper = Some(false);
        c.players.get_mut(&101).unwrap().role = Some("gk".into());
        set_ball(&mut s, &mut c, 2, true, 0).unwrap();
        assert!(
            c.ball_hand,
            "native keeper role governs catches rather than learned class"
        );
    }
    #[test]
    fn reset_ball_clears_flight_and_slots_but_preserves_offside_flags_until_acquisition() {
        let (s, mut c, _) = fixture();
        c.ball_hand = true;
        c.ball_head = true;
        c.ball_reflect = Some([4, 2]);
        c.restarts[0].ball_slot = 0;
        c.restarts[1].ball_slot = -1;
        for n in c.players.values_mut() {
            n.offside = true;
            n.reject_ball = true;
        }
        let rng = serde_json::to_value(&c.campaign_generator).unwrap();
        let tile = c.ball_position;
        reset_ball(&s, &mut c).unwrap();
        assert!(!c.ball_hand && !c.ball_head);
        assert_eq!(c.ball_reflect, None);
        assert!(c.restarts.iter().all(|r| r.ball_slot == -1));
        assert!(c.players.values().all(|n| n.offside && n.reject_ball));
        assert_eq!(c.ball_position, tile);
        assert_eq!(serde_json::to_value(&c.campaign_generator).unwrap(), rng);
    }
    fn fixture() -> (Scene, Captured, Snapshot) {
        let s:Scene=serde_json::from_value(serde_json::json!({
            "players":[
                {"id":1,"name":"Kicker","team":0,"class":"M","x":4,"y":3,"attributes":[1,1,1,1],"giftedness":0},
                {"id":2,"name":"Receiver","team":0,"class":"F","x":8,"y":3,"attributes":[1,1,1,1],"giftedness":0},
                {"id":101,"name":"Keeper","team":1,"class":"GK","x":11,"y":3,"attributes":[1,1,1,1],"giftedness":0},
                {"id":102,"name":"Defender","team":1,"class":"D","x":7,"y":3,"attributes":[1,1,1,1],"giftedness":0}],
            "actor":1,"ball":1,"target":[9,3],"action":"cannon","rng":"normal","weather":"normal"})).unwrap();
        let r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        let c = Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: None,
            campaign_generator: r.generator.clone(),
            game: Default::default(),
            players: s
                .players
                .iter()
                .map(|p| {
                    (
                        p.id,
                        crate::discipline::Player {
                            id: p.id,
                            team: p.team,
                            position: point(p),
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [8, 3],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        (s, c, r)
    }
    #[test]
    fn forward_offside_line_uses_ball_and_actual_outfield_roles_in_both_directions() {
        for mirror in [false, true] {
            let (mut s, mut c, _) = fixture();
            if mirror {
                for p in &mut s.players {
                    p.team = 1 - p.team;
                    p.x = 11 - p.x;
                    p.y = 6 - p.y;
                }
            }
            let team = u8::from(mirror);
            let from = point(&s.players[0]);
            let to = [if mirror { 2 } else { 9 }, 3];
            mark_forward(&s, &mut c, team, from, to);
            assert!(
                c.players[&2].offside,
                "goalkeeper alone does not keep receiver onside"
            );
            reset_offside(&mut c);
            s.players[2].goalkeeper = Some(false);
            mark_forward(&s, &mut c, team, from, to);
            assert!(
                !c.players[&2].offside,
                "learned GK playing outfield counts as a defender"
            );
            c.players.get_mut(&2).unwrap().offside = true;
            mark_forward(&s, &mut c, team, to, from);
            assert!(
                c.players[&2].offside,
                "a backward play does not clear an old flag"
            );
        }
    }
    #[test]
    fn pickup_is_draw_free_and_clears_both_sides_offside_and_reject_flags() {
        let (mut s, mut c, mut r) = fixture();
        let mut raw = vec![];
        for p in c.players.values_mut() {
            p.offside = true;
            p.reject_ball = true;
        }
        c.players.get_mut(&102).unwrap().offside = false;
        c.ball_hand = true;
        c.ball_head = true;
        let take = acquire(&mut s, &mut c, &mut r, &mut raw, [7, 3], 0)
            .unwrap()
            .unwrap();
        assert_eq!(s.players[take.target].id, 102);
        assert!(take.offside.is_none());
        assert!(raw.is_empty());
        assert!(!c.ball_hand && !c.ball_head);
        assert!(c.players.values().all(|n| !n.offside && !n.reject_ball));
        assert!(acquire(&mut s, &mut c, &mut r, &mut raw, [5, 5], 0)
            .unwrap()
            .is_none());
        let take = acquire(&mut s, &mut c, &mut r, &mut raw, [11, 3], 0)
            .unwrap()
            .unwrap();
        assert_eq!(s.players[take.target].id, 101);
        assert!(
            !c.ball_hand,
            "acquire_ball passes hand=0 even on the keeper's goal tile"
        );
        assert!(raw.is_empty());
    }
    #[test]
    fn opposing_list_overrides_the_acting_list_when_both_have_an_occupant() {
        let (mut s, mut c, mut r) = fixture();
        s.players[3].x = 8;
        let take = acquire(&mut s, &mut c, &mut r, &mut vec![], [8, 3], 0)
            .unwrap()
            .unwrap();
        assert_eq!(s.players[take.target].id, 102);
    }
    #[test]
    fn offside_counts_the_receiving_team_once_before_each_native_return() {
        use crate::roster::Value;
        for mirror in [false, true] {
            for (duration, tutorial, reset, ended) in [
                (20., 0, true, false),
                (45., 0, false, true),
                (45., 1, false, false),
            ] {
                let (mut s, mut c, mut r) = fixture();
                let transform = |p: [i32; 2]| if mirror { [11 - p[0], 6 - p[1]] } else { p };
                if mirror {
                    for p in &mut s.players {
                        p.team = 1 - p.team;
                        let at = transform(point(p));
                        p.x = at[0];
                        p.y = at[1];
                    }
                    for n in c.players.values_mut() {
                        n.team = 1 - n.team;
                        n.position = transform(n.position);
                    }
                }
                c.game.duration = duration;
                c.game.tutorial_offside = tutorial;
                c.players.get_mut(&2).unwrap().start_position = Some(transform([5, 2]));
                for (side, initial) in [3., 7.].into_iter().enumerate() {
                    c.restarts[side].field_counters = Some(Value::Object(vec![(
                        "violation_count".into(),
                        Value::Number(initial),
                    )]));
                }
                let snapshot = serde_json::to_value(&r).unwrap();
                let mut raw = vec![];
                // The action/flight can originate from the other team; the
                // offending receiver's team owns this counter, not the actor.
                let off = execute_offside(
                    &mut s,
                    &mut c,
                    &mut r,
                    &mut raw,
                    1,
                    transform([8, 3]),
                    1 - u8::from(mirror),
                )
                .unwrap();
                assert_eq!((off.reset_ball, off.ended), (reset, ended));
                for (side, initial) in [3., 7.].into_iter().enumerate() {
                    assert_eq!(
                        c.restarts[side]
                            .field_counters
                            .as_ref()
                            .unwrap()
                            .required("violation_count")
                            .unwrap(),
                        &Value::Number(initial + if side == usize::from(mirror) { 1. } else { 0. })
                    );
                }
                assert!(raw.is_empty());
                assert_eq!(serde_json::to_value(&r).unwrap(), snapshot);
                assert_eq!(c.game.duration, duration);
            }
        }
    }
    #[test]
    fn offside_pickup_repositions_without_a_duel_or_energy_cost_and_tutorial_return_wins() {
        let (mut s, mut c, mut r) = fixture();
        c.players.get_mut(&2).unwrap().offside = true;
        c.players.get_mut(&2).unwrap().start_position = Some([5, 2]);
        let mut raw = vec![];
        let before = s.players[1].energy;
        let take = acquire(&mut s, &mut c, &mut r, &mut raw, [8, 3], 0)
            .unwrap()
            .unwrap();
        let off = take.offside.unwrap();
        assert!(off.reset_ball && !off.ended);
        assert_eq!(point(&s.players[1]), [5, 2]);
        assert_eq!(s.players[1].energy, before);
        assert!(c.restarts[1].free_kick);
        assert!(raw.is_empty());
        let (mut s, mut c, mut r) = fixture();
        c.game.duration = 45.;
        c.game.tutorial_offside = 1;
        c.players.get_mut(&2).unwrap().offside = true;
        let off = acquire(&mut s, &mut c, &mut r, &mut vec![], [8, 3], 0)
            .unwrap()
            .unwrap()
            .offside
            .unwrap();
        assert!(!off.reset_ball && !off.ended);
        assert_eq!(point(&s.players[1]), [8, 3]);
    }
}
