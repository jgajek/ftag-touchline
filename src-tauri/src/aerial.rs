//! action_kick_out.action_throw_in delegates to action_lofted_pass(out_mode=1).
use super::*;
fn lofted_struggle_zone(mut draw: f32) -> u8 {
    // Native bounce.lofted_pass_struggle: these checks are independent.
    let mut zone = 0;
    if draw > 50. {
        draw -= 50.;
        zone = 1;
    }
    if draw > 30. {
        zone = 2;
    }
    zone
}
pub(super) fn keeper_zone(p: &Footballer) -> bool {
    if !p.is_goalkeeper() {
        return false;
    }
    let own = if p.team == 0 { 0 } else { 11 };
    let inner = if p.team == 0 { 1 } else { 10 };
    (p.x == own && p.y == 3) || (p.x == inner && (2..=4).contains(&p.y))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, known_turn, player, snapshot};
    use super::*;
    #[test]
    fn native_struggle_zone_checks_are_independent_and_keep_strict_boundaries() {
        for (draw, zone) in [
            (0., 0),
            (30., 0),
            (30.001, 2),
            (36.150215, 2),
            (50., 2),
            (50.001, 1),
            (80., 1),
            (80.001, 2),
            (100., 2),
        ] {
            assert_eq!(lofted_struggle_zone(draw), zone, "draw {draw}");
        }
    }
    fn scene() -> Scene {
        let mut a = player(1, 0, 5, -1, "LM", 1., 1.);
        a.abilities.insert("skill_throw_in".into(), 2);
        Scene {
            players: vec![a, player(2, 0, 5, 2, "M", 1., 1.)],
            actor: 1,
            ball: 1,
            target: [5, 2],
            action: "throwin".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        }
    }
    #[test]
    fn native_throw_deflection_goal_credits_last_touch_and_records_goal_once() {
        use crate::roster::Value;
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_throw_in", 2.);
        c.restarts[0].roster.as_mut().unwrap().players[2]
            .put("placement", Value::Vector(vec![3., 1.]))
            .unwrap();
        crate::field_match_reload::replace(
            &mut c,
            &mut s,
            0,
            crate::field_reload::ReloadRequest {
                time: 0.2,
                remove_keeper: false,
                touch_formation: false,
            },
        )
        .unwrap();
        // Complete the native changes phase: fresh field objects have no
        // turn-start position until process_changes resets both cohorts.
        crate::field_match_reload::process(
            &mut c,
            &mut s,
            crate::field_match_reload::ProcessOptions {
                affected_team: 0,
                card: 0,
                injury: false,
            },
            &mut snapshot(0).generator,
            &mut vec![],
        )
        .unwrap();
        s.actor = 3;
        s.ball = 3;
        s.action = "throwin".into();
        s.target = [1, 3];
        for (id, at) in [(3, [1, 0]), (2, [1, 3]), (103, [2, 3])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        c.restarts[0].ball_slot = 2;
        c.ball_position = [1, 0];
        c.restarts[0].throw_in = true;
        c.game.duration = 43.;
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Goal from aerial deflection");
        assert_eq!(f.ball_position, [0, 3]);
        assert_eq!(f.raw.len(), 5);
        let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
        let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
        assert_eq!((own.score, other.score), (0., 1.));
        assert_eq!(own.active[0].success_count, -1.);
        let scorer = other.active.iter().find(|m| m.manage_id == 1).unwrap();
        assert_eq!((scorer.success_count, scorer.class_exp[6]), (3.5, 5.));
        assert_eq!(
            other.statistics.as_ref().unwrap().players[1]
                .required("goal")
                .unwrap(),
            &Value::Number(1.)
        );
    }
    #[test]
    fn native_throw_progress_preserves_inverted_interception_xp_and_separate_struggle_awards() {
        for kind in [
            "free",
            "intercept_beaten",
            "intercept_wins",
            "struggle_beaten",
            "struggle_wins",
        ] {
            let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_throw_in", 2.);
            s.actor = 2;
            s.ball = 2;
            s.action = "throwin".into();
            s.target = [5, 2];
            let defender = match kind {
                "intercept_beaten" | "intercept_wins" => [5, 1],
                "struggle_beaten" | "struggle_wins" => [6, 2],
                _ => [6, 4],
            };
            for (id, at) in [(2, [5, -1]), (1, [5, 2]), (103, defender)] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            c.ball_position = [5, -1];
            c.restarts[0].throw_in = true;
            let mut r = snapshot(0);
            if matches!(kind, "intercept_wins" | "struggle_wins") {
                r.generator.words[1] = u32::MAX;
            }
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            let actor = &own.active[1];
            let receiver = &own.active[0];
            let defender = other.active.iter().find(|m| m.manage_id == 1).unwrap();
            assert_eq!(
                (actor.class_exp[6], actor.success_count),
                (1., 0.5),
                "{kind}"
            );
            assert_eq!(
                defender.class_exp[6],
                match kind {
                    "intercept_beaten" | "struggle_wins" => 5.,
                    "intercept_wins" => 1.,
                    "struggle_beaten" => 2.,
                    _ => 0.,
                },
                "{kind}"
            );
            assert_eq!(
                defender.success_count,
                match kind {
                    "intercept_wins" => 1.,
                    "struggle_wins" => 0.5,
                    _ => 0.,
                },
                "{kind}"
            );
            assert_eq!(
                receiver.class_exp[0],
                match kind {
                    "struggle_beaten" => 8.,
                    "struggle_wins" => 3.,
                    _ => 0.,
                },
                "{kind}"
            );
            assert_eq!(
                receiver.success_count,
                if kind == "struggle_beaten" { 0.5 } else { 0. },
                "{kind}"
            );
            assert!(own.active.iter().chain(other.active.iter()).all(|m| m
                .runtime
                .as_ref()
                .unwrap()
                .values
                .member("learning")
                .is_none()));
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
        }
    }
    #[test]
    fn long_throw_receiver_can_shoot_immediately_without_a_lofted_reception_penalty() {
        // action_throw_in always delegates with out_mode=1, even at range four.
        // Unlike an ordinary lofted pass, it neither checks offside nor inserts
        // the reception patch that would prohibit a Precision Shot next.
        for team in [0, 1] {
            let mut s = scene();
            let mirror = |p: [i32; 2]| {
                if team == 0 {
                    p
                } else {
                    [11 - p[0], 6 - p[1]]
                }
            };
            for (i, pos) in [[8, -1], [10, 3]].into_iter().enumerate() {
                let pos = mirror(pos);
                s.players[i].team = team;
                s.players[i].x = pos[0];
                s.players[i].y = pos[1];
            }
            s.players[0].abilities.insert("skill_throw_in".into(), 3);
            s.players[1].class = "FW".into();
            s.target = mirror([10, 3]);
            let r = snapshot(0);
            let mut c = context(&s, &r);
            c.restarts[team as usize].throw_in = true;
            c.game.tutorial_offside = 0;
            let input = serde_json::to_value(&c).unwrap();
            let received = forecast(&s, &r, &c).unwrap();
            assert!(received.success);
            assert_eq!(received.ball_owner, Some(2));
            assert!(received.raw.is_empty());
            assert!(!received.contact_context.ball_head);
            assert!(!received.contact_context.ball_hand);
            assert!(!received.contact_context.players[&2]
                .native_patches
                .as_ref()
                .is_some_and(|p| p.iter().any(|p| p.id == "lofted_pass")));
            assert_eq!(serde_json::to_value(&c).unwrap(), input);

            s.players = received.players;
            s.actor = 2;
            s.ball = 2;
            s.action = "precision".into();
            s.target = mirror([11, 3]);
            let shot = forecast(&s, &received.snapshot, &received.contact_context).unwrap();
            assert!(shot.success);
            assert!(shot.outcome.contains("Goal"), "{}", shot.outcome);
        }
    }
    #[test]
    fn throw_in_is_accurate_without_delivery_roll_and_mirrors() {
        let s = scene();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.restarts[0].throw_in = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert!(f.raw.is_empty());
        assert_eq!(f.ball_owner, Some(2));
        assert!(
            !f.contact_context.restarts[0].throw_in,
            "throw-in is consumed before next planning turn"
        );
        assert_eq!(f.contact_context.restarts[0].ball_slot, 1);
        assert_eq!(f.contact_context.restarts[1].ball_slot, -1);
        assert!(c.restarts[0].throw_in, "captured input is immutable");

        assert_eq!(f.players[0].energy, 94.);
        assert_eq!(f.players[1].energy, 100.);
        let mut mirror = s;
        for p in &mut mirror.players {
            p.team = 1 - p.team;
            p.x = 11 - p.x;
            p.y = 6 - p.y;
        }
        mirror.target = [6, 4];
        let mut c = context(&mirror, &r);
        c.restarts[1].throw_in = true;
        let g = forecast(&mirror, &r, &c).unwrap();
        assert_eq!(g.outcome, f.outcome);
        assert_eq!(g.raw, f.raw);
        assert_eq!(g.ball_position, [6, 4]);
    }
    #[test]
    fn throw_in_interception_consumes_pair_and_two_rebound_draws() {
        let mut s = scene();
        let mut d = player(3, 1, 5, 1, "D", 1., 1.);
        d.abilities.insert("skill_head_play".into(), 3);
        s.players.push(d);
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let mut c = context(&s, &r);
        c.restarts[0].throw_in = true;
        for n in c.players.values_mut() {
            n.sporting_anger = Some(crate::sporting_anger::State {
                progress: 0.,
                factor: 1.,
                rate: 1.,
                duration_bonus: 0,
                energy_loss: 0.,
            });
        }
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Throw intercepted");
        assert!(
            !f.contact_context.restarts[0].throw_in,
            "a failed throw also consumes the restart"
        );
        assert_eq!(
            [
                f.contact_context.restarts[0].ball_slot,
                f.contact_context.restarts[1].ball_slot
            ],
            [-1, -1]
        );

        assert_eq!(f.raw.len(), 4);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [5, 0]);
        assert_eq!(f.stages[0].potentials, Some([100, 85]));
        assert_eq!(f.players[2].energy, 95.);
        assert_eq!(
            f.contact_context.players[&1]
                .sporting_anger
                .as_ref()
                .unwrap()
                .progress,
            1.,
            "throw interception uses check_param and counts the losing thrower's Motivation"
        );
        assert_eq!(
            f.contact_context.players[&3]
                .sporting_anger
                .as_ref()
                .unwrap()
                .progress,
            0.
        );
    }
    #[test]
    fn throw_in_aerial_contest_uses_three_rebound_draws_after_failed_pair() {
        let mut s = scene();
        let mut d = player(3, 1, 6, 2, "D", 1., 1.);
        d.abilities.insert("skill_head_play".into(), 3);
        s.players.push(d);
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let mut c = context(&s, &r);
        c.restarts[0].throw_in = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Throw lost in the air");
        assert_eq!(f.raw.len(), 5);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [4, 2]);
        assert_eq!(f.stages[0].potentials, Some([25, 85]));
        assert_eq!(f.players[1].energy, 95.);
        assert_eq!(f.players[2].energy, 95.);
    }
    #[test]
    fn interception_rebound_can_be_caught_by_either_keeper_with_native_point_rules() {
        for own_keeper in [false, true] {
            let x = if own_keeper { 1 } else { 10 };
            let mut s = scene();
            s.players[0].x = x;
            s.players[0].y = 0;
            s.players[0].abilities.insert("skill_throw_in".into(), 3);
            s.players[1].x = x;
            s.players[1].y = 4;
            s.target = [x, 4];
            let mut d = player(3, 1, x, 3, "D", 1., 1.);
            d.abilities.insert("skill_head_play".into(), 3);
            s.players.push(d);
            s.players.push(player(
                4,
                if own_keeper { 0 } else { 1 },
                x,
                2,
                "GK",
                1.,
                1.,
            ));
            let mut r = snapshot(0);
            r.generator.words[1] = u32::MAX;
            let mut c = context(&s, &r);
            known_turn(&mut c, 1.);
            c.restarts[0].throw_in = true;
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.outcome, "Throw intercepted");
            assert_eq!(f.ball_owner, Some(4));
            assert_eq!(f.ball_position, if own_keeper { [1, 2] } else { [11, 3] });
            assert!(f.contact_context.ball_hand);
            assert!(!f.contact_context.ball_head);
            assert_eq!(
                f.contact_context.restarts[0].turns_remaining,
                if own_keeper { 1. } else { 0. }
            );
            assert_eq!(
                f.contact_context.restarts[1].turns_remaining,
                if own_keeper { 0. } else { 3. }
            );
            assert_eq!(f.raw.len(), 4);
            assert!(
                !f.stages.iter().any(|e| e.kind == "acquisition"),
                "catch happens before regular update_team"
            );
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
        }
    }
    #[test]
    fn losing_struggle_rebound_to_keeper_grants_point_but_is_acquired_on_foot() {
        let mut s = scene();
        s.players[0].x = 2;
        s.players[0].y = 0;
        s.players[1].x = 2;
        s.target = [2, 2];
        let mut d = player(3, 1, 3, 2, "D", 1., 1.);
        d.abilities.insert("skill_head_play".into(), 3);
        s.players.push(d);
        s.players.push(player(4, 0, 1, 2, "GK", 1., 1.));
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let mut c = context(&s, &r);
        known_turn(&mut c, 1.);
        c.restarts[0].throw_in = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Throw lost in the air");
        assert_eq!(f.ball_owner, Some(4));
        assert_eq!(f.ball_position, [1, 2]);
        assert!(!f.contact_context.ball_hand);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
        assert_eq!(f.contact_context.restarts[1].turns_remaining, 0.);
        assert_eq!(f.raw.len(), 5);
        assert!(f.stages.iter().any(|e| e.kind == "acquisition"));
    }
    #[test]
    fn losing_struggle_into_goal_scores_even_with_keeper_occupying_goal_tile() {
        let mut s = scene();
        s.players[0].x = 1;
        s.players[0].y = 0;
        s.players[1].x = 1;
        s.players[1].y = 3;
        s.target = [1, 3];
        let mut d = player(3, 1, 2, 3, "D", 1., 1.);
        d.abilities.insert("skill_head_play".into(), 3);
        s.players.push(d);
        s.players.push(player(4, 0, 0, 3, "GK", 1., 1.));
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let mut c = context(&s, &r);
        c.restarts[0].throw_in = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Goal from aerial deflection");
        assert!(!f.success);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [0, 3]);
        assert_eq!(f.raw.len(), 5);
        assert_eq!(f.players[3].energy, 100.);
        assert!(!f.stages.iter().any(|e| e.kind == "acquisition"));
    }
    #[test]
    fn throw_in_restrictions_and_touchline_rebound_filter() {
        let mut s = scene();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.restarts[0].throw_in = true;
        s.players[0].abilities.clear();
        assert!(forecast(&s, &r, &c).is_err());
        s.players[0].abilities.insert("skill_throw_in".into(), 3);
        s.players[1].class = "G".into();
        s.players[1].x = 1;
        s.players[1].y = 3;
        s.target = [1, 3];
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
        // The source outside the field triggers the 70% keep-in filter, but both
        // FloatRnd and IntRnd are consumed even if one destination survives.
        let mut run = Run {
            plan_failed: false,
            logic_reset: false,
            attribute_cache: current_attributes(&scene()),
            stop_reaction: false,
            native_failed: false,
            skill_result: 1,
            offside: false,
            goal: false,
            scored_by: None,
            pending_free_kick: None,
            pending_penalty: None,
            pending_changes: None,
            victim_link_id: None,
            changes: vec![],
            scene: scene(),
            rng: r.clone(),
            context: c,
            stages: vec![],
            raw: vec![],
            campaign_raw: vec![],
            energy: BTreeMap::new(),
            ball: Some(1),
            ball_pos: [5, -1],
            last_touch: 0,
            outcome: String::new(),
            success: true,
        };
        let p = run.aerial_select(0, vec![[5, -1], [5, 0]]).unwrap();
        assert_eq!(p, [5, 0]);
        assert_eq!(run.raw.len(), 2);
    }
}
impl Run {
    pub(super) fn aerial_potential(&self, i: usize, keeper: bool) -> u32 {
        let p = &self.scene.players[i];
        let (level, potential) = if keeper {
            (
                p.abilities.get("skill_out_gk").copied().unwrap_or(0),
                crate::crossing::goalkeeper_skill_potential(&self.scene, p),
            )
        } else {
            (
                crate::crossing::head_level(p),
                crate::crossing::skill_potential(&self.scene, p),
            )
        };
        max_roll(25. + 4. * level as f64 * potential)
    }
    pub(super) fn aerial_offset(&self, mut p: [i32; 2], corner: bool) -> [i32; 2] {
        p[1] = p[1].clamp(-1, 7);
        if corner {
            p[0] = p[0].clamp(0, 11);
        } else if p != [0, 3] && p != [11, 3] {
            p[0] = p[0].clamp(1, 10);
        }
        p
    }
    fn aerial_select(&mut self, a: usize, mut candidates: Vec<[i32; 2]>) -> Result<[i32; 2]> {
        // Native boolean expressions evaluate this FloatRnd even when the
        // source is on the pitch. The following IntRnd also draws for len==1.
        let keep_in = self.rng.float(1., &mut self.raw) < 0.699999988079071;
        if [-1, 7].contains(&self.scene.players[a].y) && keep_in {
            candidates.retain(|p| (0..=6).contains(&p[1]));
        }
        if candidates.is_empty() {
            return Err("Native aerial rebound has no destinations".into());
        }
        let n = self.rng.integer(candidates.len() as u32, &mut self.raw) as usize;
        Ok(candidates[n])
    }
    pub(super) fn aerial_intercept_bounce(
        &mut self,
        a: usize,
        base: [i32; 2],
        at: [i32; 2],
    ) -> Result<[i32; 2]> {
        let candidates = if base[0] != at[0] {
            if base[1] != at[1] {
                vec![base, [base[0], at[1]], [at[0], base[1]]]
            } else {
                vec![base, [base[0], base[1] - 1], [base[0], base[1] + 1]]
            }
        } else {
            let d = if self.scene.players[a].team == 0 {
                -1
            } else {
                1
            };
            vec![base, [base[0] + d, base[1]], [base[0] + d, at[1]]]
        };
        let p = self.aerial_select(a, candidates)?;
        Ok(self.aerial_offset(p, true))
    }
    pub(super) fn aerial_struggle_bounce(&mut self, a: usize) -> Result<[i32; 2]> {
        let p = self.scene.target;
        let d = if self.scene.players[a].team == 0 {
            -1
        } else {
            1
        };
        let r = self.rng.float(100., &mut self.raw);
        // bounce.lofted_pass_struggle runs these as two independent checks,
        // not a conventional cumulative distribution. In particular 30 < r
        // <= 50 selects zone 2 even though the first check never selected 1.
        let zone = lofted_struggle_zone(r);
        let candidates = if zone == 0 {
            vec![[p[0] + d, p[1]]]
        } else if zone == 1 {
            vec![
                [p[0] + 2 * d, p[1]],
                [p[0] + d, p[1] - 1],
                [p[0] + d, p[1] + 1],
            ]
        } else {
            vec![
                [p[0], p[1] - 1],
                [p[0], p[1] + 1],
                [p[0] + d, p[1] - 2],
                [p[0] + d, p[1] + 2],
                [p[0] + 2 * d, p[1] - 1],
                [p[0] + 2 * d, p[1] + 1],
            ]
        };
        let p = self.aerial_select(a, candidates)?;
        Ok(self.aerial_offset(p, false))
    }
    pub(super) fn throwin(&mut self, a: usize) -> Result<()> {
        self.context
            .players
            .get_mut(&self.scene.players[a].id)
            .ok_or("Missing throw-in taker state")?
            .reject_ball = true;
        let origin = point(&self.scene.players[a]);
        let target = self.scene.target;
        let route = trace_out(origin, target);
        let mut landing = target;
        let mut intercept = None;
        let mut struggle_lost = false;
        let mut last = None;
        self.energy.insert(a, vec![6.]);
        let clearing = self.scene.action == "clearance";
        if !clearing {
            self.score_success(a, crate::action_progress::throw_score("throw"))?;
            self.experience(a, "action_throw_in", 1)?;
        }
        let before = route
            .len()
            .checked_sub(2)
            .map(|i| route[i])
            .filter(|p| playable_point(*p));
        if let Some(tile) = before {
            if let Some(d) = occupant(&self.scene, tile)
                .filter(|&i| self.scene.players[i].team != self.scene.players[a].team)
            {
                let v = self.aerial_potential(d, false);
                let r = self.duel(a, d, [100, v], None, tile);
                self.stages.last_mut().unwrap().detail = "Throw versus aerial interception".into();
                self.energy.entry(d).or_default().push(5.);
                // Installed out_mode branch uses !check_param.failed here:
                // its interception XP flag is deliberately opposite its win.
                self.experience(d, "intercept", u8::from(r[0] >= r[1]))?;
                if r[0] < r[1] {
                    let base = if route.len() > 2 {
                        route[route.len() - 3]
                    } else {
                        origin
                    };
                    landing = self.aerial_intercept_bounce(a, base, tile)?;
                    self.score_success(d, crate::action_progress::throw_score("intercept"))?;
                    intercept = Some(d);
                    last = Some(d);
                    self.success = false;
                    self.native_failed = true;
                    self.stage(
                        "rebound",
                        a,
                        Some(d),
                        landing,
                        "Throw intercepted and deflected",
                    );
                }
            }
        }
        if intercept.is_none() {
            if let Some(receiver) = occupant(&self.scene, landing) {
                let p = &self.scene.players[receiver];
                let duel_tile = [p.x + if p.team == 0 { 1 } else { -1 }, p.y];
                if Some(duel_tile) != before && duel_tile != origin {
                    if let Some(d) = occupant(&self.scene, duel_tile).filter(|&i| {
                        self.scene.players[i].team != self.scene.players[receiver].team
                    }) {
                        let v = [
                            self.aerial_potential(receiver, false),
                            self.aerial_potential(d, keeper_zone(&self.scene.players[d])),
                        ];
                        let r = self.duel(receiver, d, v, None, landing);
                        self.stages.last_mut().unwrap().detail =
                            "Receiver contests the ball in the air".into();
                        self.energy.entry(receiver).or_default().push(5.);
                        self.energy.entry(d).or_default().push(5.);
                        self.experience(d, "struggle", u8::from(r[0] < r[1]))?;
                        self.experience(receiver, "struggle", u8::from(r[0] >= r[1]))?;
                        if r[0] < r[1] {
                            struggle_lost = true;
                            last = Some(d);
                            self.success = false;
                            self.native_failed = true;
                            landing = self.aerial_struggle_bounce(a)?;
                            self.score_success(d, crate::action_progress::throw_score("struggle"))?;
                            self.stage(
                                "rebound",
                                receiver,
                                Some(d),
                                landing,
                                "Receiver loses the aerial contest",
                            );
                        } else {
                            self.score_success(
                                receiver,
                                crate::action_progress::throw_score("struggle"),
                            )?;
                        }
                    }
                }
            }
        }
        if !self.native_failed {
            crate::action_progress::remember_pass(
                &mut self.context,
                self.scene.players[a].id,
                if clearing {
                    "kick_out.out"
                } else {
                    "action_throw_in"
                },
            )?;
        }
        self.finish_aerial(a, landing, intercept, struggle_lost, last, true)?;
        self.wall_run(a)
    }
    fn insert_lofted_effect(&mut self, i: usize) -> Result<()> {
        let active = self.context.active_team();
        let p = &mut self.scene.players[i];
        let n = self
            .context
            .players
            .get_mut(&p.id)
            .ok_or("Missing aerial receiver context")?;
        if n.attribute_model.is_none() || n.native_patches.is_none() {
            return Err(
                "Lofted reception requires native attributes and patches; refresh the running game"
                    .into(),
            );
        }
        let mut patches = n.native_patches.clone().unwrap();
        patches.retain(|p| p.id != "lofted_pass");
        patches.push(crate::match_attributes::Patch {
            id: "lofted_pass".into(),
            action_age: Some(2),
            attribute_delta: [0., 0., 0., -10.],
            modeled: true,
            ..Default::default()
        });
        crate::turn_patches::replace(p, n, patches, self.scene.genius_factor)?;
        crate::turn_patches::refresh_player(
            p,
            n,
            &self.scene.weather,
            self.ball,
            active,
            self.context.game.teams[p.team as usize].red_cards,
            self.scene.genius_factor,
        )
    }
    pub(super) fn finish_aerial(
        &mut self,
        a: usize,
        landing: [i32; 2],
        intercept: Option<usize>,
        struggle_lost: bool,
        last: Option<usize>,
        allow_offside: bool,
    ) -> Result<()> {
        self.ball_pos = landing;
        let team = self.scene.players[a].team;
        let map = occupant(&self.scene, landing);
        // The native finalizer clears an interception whose rebound lands
        // back on that interceptor. The failure still happened, but the ball
        // is then known and received immediately rather than acquired later.
        let effective_intercept = intercept.filter(|&i| point(&self.scene.players[i]) != landing);
        self.last_touch = if struggle_lost {
            last
        } else {
            effective_intercept
        }
        .map(|i| self.scene.players[i].team)
        .unwrap_or(team);
        let ball_known = effective_intercept.is_none() && !struggle_lost;
        let hand = map.is_some_and(|i| {
            keeper_zone(&self.scene.players[i])
                && (self.scene.players[i].team == team && self.native_failed
                    || self.scene.players[i].team != team
                        && (effective_intercept.is_some() || struggle_lost))
        });
        self.flush_experience(None)?;
        if !allow_offside {
            if let Some(r) = map.filter(|&r| self.scene.players[r].team == team) {
                if crate::possession::pass_offside(&self.scene, &self.context, a, r) {
                    self.execute_pass_offside(a, r, landing)?;
                    if let Some(d) =
                        effective_intercept.filter(|&d| self.scene.players[d].team == team)
                    {
                        self.score_success(d, -super::ordinary_lofted::score("intercept"))?;
                    }
                    if let Some(d) =
                        last.filter(|&d| self.scene.players[d].team == team && struggle_lost)
                    {
                        self.score_success(d, -super::ordinary_lofted::score("struggle"))?;
                    }
                    return Ok(());
                }
            }
        }
        // action_lofted_pass grants a point before the hand branch. A losing
        // aerial struggle has no OUTER animation.hand field, so it resets
        // the ball despite that grant; acquire_ball later picks it up on foot.
        if hand && self.context.restarts[team as usize].turns_remaining == 0. {
            self.context.restarts[team as usize].turns_remaining = 1.;
        }
        let immediate = map.filter(|_| if hand { !struggle_lost } else { ball_known });
        if let Some(i) = immediate {
            self.set_ball_effects_hand(i, hand)?;
            self.ball = Some(self.scene.players[i].id);
        } else {
            self.reset_ball_effects()?;
            self.ball = None;
        }
        self.outcome = if self.scene.action == "clearance" {
            if intercept.is_some() {
                "Clearance intercepted"
            } else if struggle_lost {
                "Clearance lost in the air"
            } else if self.native_failed {
                "Clearance scattered"
            } else if self.ball.is_some() {
                "Clearance received"
            } else {
                "Ball cleared into space"
            }
        } else if allow_offside {
            if self.success {
                "Throw received"
            } else if intercept.is_some() {
                "Throw intercepted"
            } else {
                "Throw lost in the air"
            }
        } else if self.success {
            "Lofted pass received"
        } else if intercept.is_some() {
            "Lofted pass intercepted"
        } else if struggle_lost {
            "Lofted pass lost in the air"
        } else {
            "Lofted pass scattered"
        }
        .into();
        if [0, 3] == landing || [11, 3] == landing {
            // struggle_fail sets bounce_score at either goal, even when a
            // player occupies it. Interception rebounds instead permit a catch.
            if map.is_none() || struggle_lost {
                let last_player = if struggle_lost {
                    last.unwrap()
                } else {
                    effective_intercept.unwrap_or(a)
                };
                let scoring_side = if landing[0] == 11 { 0 } else { 1 };
                if self.scene.players[last_player].team == scoring_side {
                    self.score_goal(last_player)?;
                } else {
                    crate::action_progress::self_goal(
                        &mut self.context,
                        self.scene.players[last_player].id,
                        true,
                    )?;
                }
                self.outcome = "Goal from aerial deflection".into();
                self.goal = true;
                self.success = landing[0]
                    == if self.scene.players[a].team == 0 {
                        11
                    } else {
                        0
                    };
            }
        } else if landing[1] < 0 || landing[1] > 6 {
            self.outcome = "Ball out for another throw-in".into();
        }
        let out_mode = self.scene.action == "throwin"
            || (self.scene.action == "clearance"
                && self.context.restarts[team as usize].throw_in
                && (self.scene.players[a].x - self.scene.target[0])
                    .abs()
                    .max((self.scene.players[a].y - self.scene.target[1]).abs())
                    == 1);
        if !out_mode && !self.native_failed && !self.goal {
            if let Some(i) = map {
                self.insert_lofted_effect(i)?;
            }
        }
        if let Some(i) = immediate.filter(|_| self.context.ball_hand) {
            self.stage(
                "possession",
                i,
                Some(a),
                landing,
                format!("{} · goalkeeper catches the rebound", self.outcome),
            );
        } else {
            self.stage("possession", a, None, landing, self.outcome.clone());
        }
        Ok(())
    }
}
