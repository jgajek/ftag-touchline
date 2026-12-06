//! action_kick_out.action_kick_away: an intentional touchline exit, no duel.
use super::*;
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    let y = if a.y <= 2 {
        0
    } else if a.y >= 4 {
        6
    } else {
        return Some("Kick away requires the ball within two tiles of a touchline");
    };
    if s.target[1] != y || (s.target[0] - a.x).abs() > 1 || !playable_point(s.target) {
        Some("Choose the nearby touchline square directly ahead, level or behind")
    } else {
        None
    }
}
pub(super) fn validate(s: &Scene, c: &discipline::Captured) -> Result<()> {
    match c.use_wait {
        Some(true) => (),
        Some(false) => return Err("Kick away is disabled in this game mode".into()),
        None => {
            return Err(
                "The game mode's waiting rule was not captured; read the running game again".into(),
            )
        }
    }
    if !c.turn_state.as_ref().is_some_and(|t| t.ball_age > 0) {
        return Err("Kick away is unavailable immediately after possession changes".into());
    }
    let a = s
        .players
        .iter()
        .find(|p| p.id == s.actor)
        .ok_or("Missing kick-away player")?;
    let r = &c.restarts[a.team as usize];
    if r.free_kick || r.corner || r.throw_in {
        return Err("Kick away is unavailable during this restart".into());
    }
    Ok(())
}
impl Run {
    pub(super) fn kick_away(&mut self, a: usize) -> Result<()> {
        let target = self.scene.target;
        let out = [target[0], if target[1] == 0 { -1 } else { 7 }];
        self.energy.insert(a, vec![6.]);
        self.experience(a, "action_kick_away", 1)?;
        self.reset_ball_effects()?;
        self.ball = None;
        self.ball_pos = out;
        self.last_touch = self.scene.players[a].team;
        self.flush_experience(None)?;
        self.outcome = "Ball kicked out".into();
        self.stage(
            "kick-away",
            a,
            None,
            out,
            "Ball deliberately kicked over the touchline; no interception or delivery draw",
        );
        // disable_action_changes only hides the manager during the animation;
        // ui.tactic.load_continue clears it before the next planning input.
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    fn fixture(y: i32) -> (Scene, Snapshot, discipline::Captured) {
        let s = Scene {
            players: vec![
                player(1, 0, 5, y, "M", 1., 10.),
                player(2, 1, 11, 3, "GK", 100., 10.),
            ],
            actor: 1,
            ball: 1,
            target: [5, if y <= 2 { 0 } else { 6 }],
            receiver: None,
            action: "kickaway".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
        };
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.use_wait = Some(true);
        super::super::tests::known_turn(&mut c, 3.);
        c.turn_state.as_mut().unwrap().ball_age = 1;
        (s, r, c)
    }
    #[test]
    fn kick_away_has_no_duel_even_when_the_target_contains_an_opponent() {
        for y in [0, 1, 2, 4, 5, 6] {
            let (mut s, r, mut c) = fixture(y);
            if y == 0 || y == 6 {
                s.target[0] = 6;
            }
            s.players[1].x = s.target[0];
            s.players[1].y = s.target[1];
            c.players.get_mut(&2).unwrap().position = s.target;
            let before = serde_json::to_value((&s, &r, &c)).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.outcome, "Ball kicked out");
            assert!(f.success);
            assert!(f.raw.is_empty());
            assert!(f.campaign_raw.is_empty());
            assert_eq!(f.ball_owner, None);
            assert_eq!(f.ball_position, [s.target[0], if y <= 2 { -1 } else { 7 }]);
            assert_eq!(f.last_touch, 0);
            assert_eq!(f.players[0].energy, 94.);
            assert_eq!(f.players[1].energy, 100.);
            assert_eq!(serde_json::to_value((&s, &r, &c)).unwrap(), before);
        }
    }
    #[test]
    fn mode_age_and_restart_gates_are_required_without_mutating_capture() {
        let (s, r, base) = fixture(2);
        for flag in [None, Some(false)] {
            let mut c = base.clone();
            c.use_wait = flag;
            assert!(forecast(&s, &r, &c).is_err());
        }
        let mut c = base.clone();
        c.turn_state.as_mut().unwrap().ball_age = 0;
        assert!(forecast(&s, &r, &c).is_err());
        for restart in [0, 1, 2] {
            let mut c = base.clone();
            let t = &mut c.restarts[0];
            match restart {
                0 => t.corner = true,
                1 => t.free_kick = true,
                _ => t.throw_in = true,
            };
            assert!(forecast(&s, &r, &c).is_err());
        }
        let mut s = s.clone();
        s.players[0].y = 3;
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
    }
    #[test]
    fn target_geometry_matches_the_native_allocator_at_both_touchlines() {
        for x in 1..=10 {
            for y in 0..=6 {
                let (mut s, _, _) = fixture(y);
                s.players[0].x = x;
                for tx in 0..=11 {
                    for ty in 0..=6 {
                        s.target = [tx, ty];
                        let expected = y != 3
                            && (1..=10).contains(&tx)
                            && (tx - x).abs() <= 1
                            && ty == if y <= 2 { 0 } else { 6 };
                        assert_eq!(
                            crate::play_calculator::calculate(&s).unwrap().legal,
                            expected,
                            "origin {x},{y}, target {tx},{ty}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn full_native_kick_away_reloads_the_cohort_and_awards_the_opponent_a_throw_in() {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        s.actor = 2;
        s.ball = 2;
        s.action = "kickaway".into();
        s.target = [5, 0];
        let p = s.players.iter_mut().find(|p| p.id == 2).unwrap();
        p.x = 5;
        p.y = 2;
        c.players.get_mut(&2).unwrap().position = [5, 2];
        c.players
            .get_mut(&2)
            .unwrap()
            .attribute_model
            .as_mut()
            .unwrap()
            .position = [5, 2];
        c.ball_position = [5, 2];
        c.use_wait = Some(true);
        c.turn_state.as_mut().unwrap().ball_age = 2;
        let mut r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        r.human = [true, false];
        let before = serde_json::to_value((&s, &r, &c)).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        let phase = f.contact_context.restarts[1]
            .phase
            .as_ref()
            .expect("Opponent throw-in setup");
        assert_eq!(phase.kind, "throw_in");
        assert_eq!(phase.kick_team, 1);
        assert_eq!(phase.active_team, 1);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [5, -1]);
        assert_eq!(
            f.contact_context.game.duration,
            c.game.duration + c.game.action_duration
        );
        assert!(f
            .stages
            .iter()
            .any(|s| s.kind == "kick-away" && s.rolls.is_none()));
        assert_eq!(serde_json::to_value((&s, &r, &c)).unwrap(), before);
    }
}
