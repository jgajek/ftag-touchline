//! Native field_action.begin_breach, breach_mode_escape and select_free_kick.
use crate::{
    arrangements::{Phase, Transition},
    discipline::Captured,
    draw_forecast::Snapshot,
    format::Result,
    play_calculator::{effective_attributes, point, Scene},
};
pub(crate) fn available(s: &Scene, c: &Captured) -> bool {
    crate::arrangements::available(s, c)
        && s.players
            .iter()
            .all(|p| c.players.get(&p.id).is_some_and(|n| n.role.is_some()))
}
fn occupant(s: &Scene, p: [i32; 2]) -> Option<usize> {
    s.players.iter().position(|v| !v.wall && point(v) == p)
}
fn playable([x, y]: [i32; 2]) -> bool {
    (0..=6).contains(&y) && ((1..=10).contains(&x) || [0, 11].contains(&x) && y == 3)
}
fn escape(s: &mut Scene, at: [i32; 2], ball: [i32; 2]) {
    let Some(i) = occupant(s, at) else {
        return;
    };
    let d = if s.players[i].team == 0 { 1 } else { -1 };
    // Opcode36 is a tail call: the first legal empty destination ends search.
    for radius in [1, 2] {
        for [dx, dy] in [
            [-1, 0],
            [-1, -1],
            [-1, 1],
            [0, -1],
            [0, 1],
            [1, 0],
            [1, -1],
            [1, 1],
        ] {
            let p = [at[0] + radius * d * dx, at[1] + radius * dy];
            if p != ball && playable(p) && occupant(s, p).is_none() {
                s.players[i].x = p[0];
                s.players[i].y = p[1];
                return;
            }
        }
    }
}
fn taker(s: &Scene, c: &Captured, team: u8, ball: [i32; 2]) -> Result<usize> {
    let mut candidates: Vec<_> = s
        .players
        .iter()
        .enumerate()
        .filter(|(_, p)| p.team == team)
        .filter(|(_, p)| matches!(c.players[&p.id].role.as_deref(), Some("mf" | "df")))
        .map(|(i, p)| {
            let from = c.players[&p.id].start_position.unwrap();
            (i, (from[0] - ball[0]).abs().max((from[1] - ball[1]).abs()))
        })
        .collect();
    let nearest = candidates
        .iter()
        .map(|p| p.1)
        .min()
        .ok_or("No native midfield/defence free-kick taker is available")?;
    candidates.retain(|p| p.1 == nearest);
    let midfield = candidates
        .iter()
        .any(|(i, _)| c.players[&s.players[*i].id].role.as_deref() == Some("mf"));
    if midfield {
        candidates.retain(|(i, _)| c.players[&s.players[*i].id].role.as_deref() == Some("mf"));
    }
    let score = |i: usize| {
        let p = &s.players[i];
        let pass = (effective_attributes(p, &s.weather)[1] / 100.) as f32;
        let long = p.abilities.get("skill_far_pass").copied().unwrap_or(0) as f32;
        let layoff = p.abilities.get("skill_pass_forward").copied().unwrap_or(0) as f32;
        (pass + long) + layoff
    };
    // Native float-key sort uses strict comparisons and retains list order on ties.
    candidates.sort_by(|a, b| score(b.0).total_cmp(&score(a.0)));
    Ok(candidates[0].0)
}
pub(crate) fn begin(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    team: u8,
    mut ball: [i32; 2],
) -> Result<Option<Transition>> {
    if !available(s, c) {
        return Ok(None);
    }
    if team > 1 {
        return Err("Invalid free-kick team".into());
    }
    let before: Vec<_> = s.players.iter().map(point).collect();
    let goal = [if team == 0 { 11 } else { 0 }, 3];
    let near = (ball[0] - goal[0]).abs() < 6;
    for (side, r) in c.restarts.iter_mut().enumerate() {
        r.turns_remaining = if side == 1 - team as usize { 4. } else { 0. };
        r.phase = None;
    }
    for n in c.players.values_mut() {
        n.unavailable = false;
    }
    crate::turns::sync_ball_slots(s, c, None);
    c.ball_hand = false;
    c.ball_head = false;
    c.ball_reflect = None;
    c.ball_position = ball;
    c.game.ball_team_turn = -1;
    let owner;
    let detail;
    if near {
        let wall = *crate::movement::trace(ball, goal)
            .first()
            .ok_or("Free-kick wall has no direction")?;
        if wall == goal {
            return Err(
                "The native free-kick wall would occupy the goal; a penalty is required".into(),
            );
        }
        escape(s, wall, ball);
        c.restarts[team as usize].phase = Some(Phase {
            kind: "free_kick".into(),
            kick_team: team,
            active_team: 1 - team,
            move_count: 0,
            throw_range: None,
            ball,
            wall_position: Some(wall),
            penalty: None,
            victim_link_id: None,
        });
        if let Some(t) = c.turn_state.as_mut() {
            t.restart_active = true;
            t.ball_age += 1;
        }
        owner = None;
        detail = "Free-kick setup: defending side chooses its wall and placements";
    } else {
        let i = taker(s, c, team, ball)?;
        if c.players[&s.players[i].id].role.as_deref() == Some("gk") {
            crate::possession::reset_position(s, c, rng, raw, i, false);
            ball = point(&s.players[i]);
        } else {
            escape(s, ball, ball);
            s.players[i].x = ball[0];
            s.players[i].y = ball[1];
        }
        owner = Some(s.players[i].id);
        for (side, r) in c.restarts.iter_mut().enumerate() {
            r.turns_remaining = if side == team as usize { 3. } else { 0. };
        }
        c.restarts[team as usize].free_kick = true;
        crate::turns::sync_ball_slots(s, c, owner);
        c.game.ball_team_turn = team as i8;
        c.ball_position = ball;
        if let Some(t) = c.turn_state.as_mut() {
            t.restart_active = false;
            t.ball_age += 1;
        }
        detail = "Free-kick taker selected; three actions available";
    }
    for p in &s.players {
        if let Some(n) = c.players.get_mut(&p.id) {
            n.position = point(p);
        }
    }
    crate::turn_patches::update_action(s, c, owner, 0, None)?;
    let moves = s
        .players
        .iter()
        .enumerate()
        .filter(|(i, p)| point(p) != before[*i])
        .map(|(i, p)| (i, point(p)))
        .collect();
    Ok(Some(Transition {
        owner,
        ball,
        moves,
        detail: detail.into(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Scene, Captured, Snapshot) {
        let (mut s, mut c) = crate::arrangements::tests::fixture();
        for p in &mut s.players {
            p.energy = 100.;
            let n = c.players.get_mut(&p.id).unwrap();
            n.energy = 100.;
            n.native_patches = Some(vec![]);
        }
        c.restarts[0].turns_remaining = 1.;
        crate::turn_patches::refresh(&mut s, &mut c, Some(2)).unwrap();
        let r =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        (s, c, r)
    }
    #[test]
    fn setup_wall_skip_and_mandatory_taker_preserve_rng_clock_and_energy() {
        use crate::restart_decisions::{choices, preview, Choice};
        let (mut s, mut c, mut r) = fixture();
        let transition = begin(&mut s, &mut c, &mut r, &mut vec![], 0, [6, 3])
            .unwrap()
            .unwrap();
        s.ball = transition.owner.unwrap_or(0);
        let before = serde_json::to_value((&s, &c, &r)).unwrap();
        let wall = c.restarts[0].phase.as_ref().unwrap().wall_position.unwrap();
        let defender = s
            .players
            .iter()
            .find(|p| p.team == 1 && !p.is_goalkeeper())
            .unwrap()
            .id;
        let choice = Choice::Place {
            player: defender,
            position: wall,
        };
        assert!(choices(&s, &c).unwrap().contains(&choice));
        let a = preview(&s, &c, &choice).unwrap();
        assert!(
            a.scene
                .players
                .iter()
                .find(|p| p.id == defender)
                .unwrap()
                .wall
        );
        assert_eq!(a.contact_context.wall_members[1][0].player, defender);
        let b = preview(&a.scene, &a.contact_context, &Choice::Skip).unwrap();
        assert_eq!(b.active_team, 0);
        assert_eq!(
            b.contact_context.restarts[0]
                .phase
                .as_ref()
                .unwrap()
                .move_count,
            4
        );
        assert!(preview(&b.scene, &b.contact_context, &Choice::Skip).is_err());
        let taker = b
            .scene
            .players
            .iter()
            .find(|p| p.team == 0 && !p.is_goalkeeper())
            .unwrap()
            .id;
        let d = preview(
            &b.scene,
            &b.contact_context,
            &Choice::Place {
                player: taker,
                position: [6, 3],
            },
        )
        .unwrap();
        let end = preview(&d.scene, &d.contact_context, &Choice::Skip).unwrap();
        assert!(end.ready_for_play);
        assert_eq!(end.scene.ball, taker);
        assert!(end.contact_context.restarts[0].free_kick);
        assert_eq!(end.contact_context.restarts[0].turns_remaining, 2.);
        assert!(end
            .contact_context
            .restarts
            .iter()
            .all(|v| v.phase.is_none()));
        assert_eq!(end.contact_context.game.duration, c.game.duration);
        assert_eq!(
            serde_json::to_value(&end.contact_context.campaign_generator).unwrap(),
            serde_json::to_value(&c.campaign_generator).unwrap()
        );
        for p in &s.players {
            assert_eq!(
                end.scene
                    .players
                    .iter()
                    .find(|n| n.id == p.id)
                    .unwrap()
                    .energy,
                p.energy
            );
        }
        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
    }
    fn add(
        s: &mut Scene,
        c: &mut Captured,
        id: u32,
        role: &str,
        from: [i32; 2],
        pass: f64,
        long: u8,
    ) {
        let mut p = s.players[1].clone();
        p.id = id;
        p.name = format!("Candidate{id}");
        p.x = from[0];
        p.y = from[1];
        p.attributes[1] = pass;
        p.abilities.insert("skill_far_pass".into(), long);
        let mut n = c.players[&2].clone();
        n.id = id;
        n.role = Some(role.into());
        n.start_position = Some(from);
        n.attribute_model.as_mut().unwrap().base[1] = pass;
        c.players.insert(id, n);
        s.players.push(p);
        crate::turn_patches::refresh(s, c, Some(2)).unwrap();
    }
    #[test]
    fn distant_kick_uses_formation_distance_then_role_then_normalized_pass_plus_skills() {
        let (mut s, mut c, mut r) = fixture();
        add(&mut s, &mut c, 3, "df", [3, 2], 300., 3);
        add(&mut s, &mut c, 4, "mf", [2, 3], 100., 0);
        s.players[1].abilities.insert("skill_far_pass".into(), 1);
        // Native uses p0, so moving candidate3 next to the live ball cannot
        // override candidate2's midfield preference at equal formation distance.
        s.players.iter_mut().find(|p| p.id == 3).unwrap().x = 3;
        let mut raw = vec![];
        let before = serde_json::to_value(&r).unwrap();
        let next = begin(&mut s, &mut c, &mut r, &mut raw, 0, [3, 3])
            .unwrap()
            .unwrap();
        assert_eq!(next.owner, Some(2));
        assert_eq!(next.ball, [3, 3]);
        assert!(c.restarts[0].free_kick);
        assert_eq!(c.restarts[0].turns_remaining, 3.);
        assert!(c.restarts.iter().all(|r| r.phase.is_none()));
        assert_eq!(c.game.ball_team_turn, 0);
        assert_eq!(c.turn_state.unwrap().ball_age, 9);
        assert!(raw.is_empty());
        assert_eq!(serde_json::to_value(&r).unwrap(), before);
    }
    #[test]
    fn nearest_defender_beats_more_distant_midfielder_and_score_ties_keep_native_order() {
        let (mut s, mut c, _) = fixture();
        add(&mut s, &mut c, 3, "df", [3, 3], 1., 0);
        assert_eq!(s.players[taker(&s, &c, 0, [3, 3]).unwrap()].id, 3);
        c.players.get_mut(&3).unwrap().start_position = Some([3, 2]);
        add(&mut s, &mut c, 4, "mf", [2, 3], 20., 0);
        assert_eq!(s.players[taker(&s, &c, 0, [3, 3]).unwrap()].id, 2);
        // Current distance is deliberately different; formation distance stays tied.
        s.players[1].x = 9;
        s.players[1].y = 6;
        assert_eq!(s.players[taker(&s, &c, 0, [3, 3]).unwrap()].id, 2);
    }
    #[test]
    fn nearby_kick_clears_first_empty_wall_square_and_gives_defender_four_placement_actions() {
        for mirror in [false, true] {
            let (mut s, mut c, mut r) = fixture();
            s.players[1].x = 4;
            s.players[3].x = 7;
            if mirror {
                for p in &mut s.players {
                    p.team = 1 - p.team;
                    p.x = 11 - p.x;
                    p.y = 6 - p.y;
                }
                for p in c.players.values_mut() {
                    p.team = 1 - p.team;
                    p.position = [11 - p.position[0], 6 - p.position[1]];
                    p.start_position = p.start_position.map(|[x, y]| [11 - x, 6 - y]);
                    if let Some(m) = p.attribute_model.as_mut() {
                        m.team = 1 - m.team;
                        m.position = [11 - m.position[0], 6 - m.position[1]];
                    }
                }
            }
            let team = u8::from(mirror);
            let ball = if mirror { [5, 3] } else { [6, 3] };
            let mut raw = vec![];
            let f = begin(&mut s, &mut c, &mut r, &mut raw, team, ball)
                .unwrap()
                .unwrap();
            let phase = c.restarts[team as usize].phase.as_ref().unwrap();
            assert_eq!(
                phase.wall_position,
                Some(if mirror { [4, 3] } else { [7, 3] })
            );
            assert_eq!(phase.active_team, 1 - team);
            assert_eq!(phase.move_count, 0);
            assert_eq!(point(&s.players[3]), if mirror { [3, 3] } else { [8, 3] });
            assert_eq!(f.owner, None);
            assert_eq!(c.game.ball_team_turn, -1);
            assert_eq!(c.restarts[(1 - team) as usize].turns_remaining, 4.);
            assert!(!c.restarts[team as usize].free_kick);
            assert!(c.players.values().all(|n| !n.unavailable));
            assert!(raw.is_empty());
        }
    }
    #[test]
    fn escape_respects_goal_column_edges_and_never_uses_the_ball_tile() {
        let (mut s, _, _) = fixture();
        s.players[1].x = 1;
        s.players[1].y = 0;
        escape(&mut s, [1, 0], [2, 0]);
        assert_eq!(point(&s.players[1]), [1, 1]);
        s.players[1].x = 4;
        s.players[1].y = 3;
        escape(&mut s, [4, 3], [3, 3]);
        assert_eq!(point(&s.players[1]), [3, 2]);
    }
}
