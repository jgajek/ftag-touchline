//! Ordinary action_move_ball / action_evade, including class-dependent runs.
use super::*;
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    let from = point(a);
    let to = s.target;
    if let Some(d) = occupant(s, to) {
        if (from[0] - to[0]).abs().max((from[1] - to[1]).abs()) != 1 {
            return Some("A dribble into an opponent requires an adjacent target");
        }
        if s.players[d].team == a.team {
            return Some("A dribble cannot target a teammate");
        }
        if (to[0] - from[0]) * if a.team == 0 { 1 } else { -1 } < 0 {
            return Some("A dribble into an opponent cannot move backwards");
        }
        if aerial::keeper_zone(a) {
            return Some("The goalkeeper cannot dribble into an opponent from the protected area");
        }
    } else {
        return crate::movement_range::reason(s, a, true);
    }
    None
}
impl Run {
    pub(super) fn offball(&mut self, a: usize) -> Result<()> {
        let from = point(&self.scene.players[a]);
        let to = self.scene.target;
        let team = self.scene.players[a].team;
        self.energy.insert(
            a,
            vec![crate::action_progress::movement_energy(
                "action_move",
                from[0] != to[0] && from[1] != to[1],
            ) as f64],
        );
        if let Some(n) = self.context.players.get(&self.scene.players[a].id) {
            if n.pressing_move_energy != 0. {
                self.energy
                    .entry(a)
                    .or_default()
                    .push(n.pressing_move_energy as f64);
            }
        }
        if matches!(self.scene.players[a].class.as_str(), "LM" | "RM") {
            crate::action_progress::trace_stat(&mut self.context, team as usize, "flanks", 1.)?;
        }
        self.experience(a, "action_move", 1)?;
        set_pos(&mut self.scene, a, to);
        self.flush_experience(None)?;
        self.outcome = "Move completed".into();
        self.stage(
            "movement",
            a,
            None,
            to,
            "Player repositions without the ball",
        );
        if self.ball.is_none() && self.ball_pos == to {
            if self
                .context
                .players
                .get(&self.scene.players[a].id)
                .is_some_and(|n| n.offside)
            {
                self.execute_pass_offside(a, a, to)?;
                return Ok(());
            }
            self.set_ball_effects_hand(a, false)?;
            self.ball = Some(self.scene.players[a].id);
            self.last_touch = team;
            self.outcome = "Loose ball collected".into();
            self.stage(
                "acquisition",
                a,
                None,
                to,
                "Player collects the loose ball before the action completes",
            );
        }
        if self.context.restarts[team as usize].turns_remaining == 0.
            && self.ball.is_some_and(|id| {
                self.scene
                    .players
                    .iter()
                    .any(|p| p.id == id && p.team != team)
            })
        {
            let effects =
                crate::turn_patches::chain_press(&mut self.scene, &mut self.context, self.ball, a)?;
            if !effects.is_empty() {
                self.energy.entry(a).or_default().push(9.);
            }
            for e in effects {
                self.stage("action-effect", e.player, e.target, to, e.detail);
            }
        }
        Ok(())
    }
    pub(super) fn dribble(&mut self, a: usize) -> Result<()> {
        let from = point(&self.scene.players[a]);
        let to = self.scene.target;
        if to
            == [
                if self.scene.players[a].team == 0 {
                    11
                } else {
                    0
                },
                3,
            ]
        {
            crate::action_progress::kick(
                &mut self.context,
                self.scene.players[a].team as usize,
                false,
            )?;
        }
        if crate::movement_range::flank_capture(from, to) && occupant(&self.scene, to).is_none() {
            return self.flank(a);
        }
        if let Some(d) = occupant(&self.scene, to) {
            self.energy.insert(
                a,
                vec![crate::action_progress::movement_energy(
                    "action_evade",
                    from[0] != to[0] && from[1] != to[1],
                ) as f64],
            );
            self.energy
                .entry(d)
                .or_default()
                .push(crate::action_progress::attribute_energy("atak") as f64);
            let r = self.duel(
                a,
                d,
                [self.potential(a, 3, 1.), self.potential(d, 2, 1.)],
                None,
                to,
            );
            let won = r[0] >= r[1];
            self.experience(a, "action_evade", if won { 2 } else { 0 })?;
            self.experience(d, "action_evade", if won { 0 } else { 2 })?;
            if won {
                set_pos(&mut self.scene, a, to);
                set_pos(&mut self.scene, d, from);
                if matches!(self.scene.players[d].class.as_str(), "CD" | "RD" | "LD") {
                    self.disable(d);
                }
                let goal = [
                    if self.scene.players[a].team == 0 {
                        11
                    } else {
                        0
                    },
                    3,
                ];
                if to != goal {
                    self.score_success(a, 1.)?;
                }
                self.flush_experience(None)?;
                self.ball_pos = to;
                self.outcome = "Dribble completed".into();
                self.stage(
                    "movement",
                    a,
                    Some(d),
                    to,
                    "Dribbler swaps places with the beaten opponent",
                );
                self.react(a, 1., None, None)?;
            } else {
                self.set_ball_effects(d)?;
                self.save_score(d)?;
                self.save_stat(d)?;
                self.flush_experience(None)?;
                let goal = [
                    if self.scene.players[a].team == 0 {
                        11
                    } else {
                        0
                    },
                    3,
                ];
                let inner = goal[0]
                    - if self.scene.players[a].team == 0 {
                        1
                    } else {
                        -1
                    };
                let keeper = self
                    .context
                    .players
                    .get(&self.scene.players[d].id)
                    .and_then(|n| n.role.as_deref())
                    .map(|r| r == "gk")
                    .unwrap_or_else(|| self.scene.players[d].is_goalkeeper());
                let stays = keeper
                    && from[0] == inner
                    && (2..=4).contains(&from[1])
                    && (to == goal || to[0] == inner && (2..=4).contains(&to[1]));
                if !stays {
                    set_pos(&mut self.scene, a, to);
                    set_pos(&mut self.scene, d, from);
                }
                self.ball = Some(self.scene.players[d].id);
                self.ball_pos = point(&self.scene.players[d]);
                self.last_touch = self.scene.players[d].team;
                self.success = false;
                self.native_failed = true;
                self.outcome = if stays {
                    "Goalkeeper stops the dribble"
                } else {
                    "Dribble stopped"
                }
                .into();
                self.stage(
                    "possession",
                    d,
                    Some(a),
                    self.ball_pos,
                    self.outcome.clone(),
                );
            }
        } else {
            self.energy.insert(
                a,
                vec![crate::action_progress::movement_energy(
                    "action_move_ball",
                    from[0] != to[0] && from[1] != to[1],
                ) as f64],
            );
            if let Some(n) = self.context.players.get(&self.scene.players[a].id) {
                if n.pressing_move_energy != 0. {
                    self.energy
                        .entry(a)
                        .or_default()
                        .push(n.pressing_move_energy as f64);
                }
            }
            if matches!(self.scene.players[a].class.as_str(), "LM" | "RM") {
                crate::action_progress::trace_stat(
                    &mut self.context,
                    self.scene.players[a].team as usize,
                    "flanks",
                    1.,
                )?;
            }
            self.experience(a, "action_move_ball", 1)?;
            set_pos(&mut self.scene, a, to);
            self.ball_pos = to;
            self.flush_experience(None)?;
            self.outcome = "Dribble completed".into();
            self.stage(
                "movement",
                a,
                None,
                to,
                "Moves with the ball to an empty square",
            );
            self.react(a, 1., None, None)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    fn scene(to: [i32; 2], occupied: bool) -> Scene {
        serde_json::from_value(serde_json::json!({"players":[player(1,0,5,3,"M",10.,10.),player(2,1,if occupied {to[0]}else{8},if occupied {to[1]}else{0},"D",10.,10.)],"actor":1,"ball":1,"target":to,"action":"dribble","rng":"normal","weather":"normal","genius_factor":3})).unwrap()
    }
    #[test]
    fn generic_run_uses_the_same_contested_flank_kernel() {
        let mut s = scene([8, 1], false);
        s.players[0].x = 4;
        s.players[0].y = 1;
        s.players[0].class = "LM".into();
        s.players[1].x = 6;
        s.players[1].y = 2;
        s.players[1].attributes[2] = 100. / 3.;
        let r = snapshot(0);
        let c = context(&s, &r);
        let generic = forecast(&s, &r, &c).unwrap();
        s.action = "flankrun".into();
        let named = forecast(&s, &r, &c).unwrap();
        assert_eq!(
            serde_json::to_value(generic).unwrap(),
            serde_json::to_value(named).unwrap()
        );
    }
    #[test]
    fn universal_midfielder_runs_two_tiles_for_a_single_movement_charge() {
        let mut s = scene([7, 3], false);
        s.players[0].class = "MF".into();
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.ball_position, [7, 3]);
        assert_eq!(f.players[0].energy, 96.);
        assert!(f.raw.is_empty());
        s.players[0].class = "M".into();
        assert!(forecast(&s, &r, &c).is_err());
    }
    #[test]
    fn offball_movement_preserves_possession_and_aerial_state_and_can_cross_occupied_squares() {
        let mut s = scene([7, 3], true);
        s.players[0].class = "M".into();
        s.players[1].x = 6;
        s.ball = 2;
        s.action = "move".into();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.ball_position = [6, 3];
        c.restarts[0].ball_slot = -1;
        c.restarts[1].ball_slot = 0;
        c.ball_head = true;
        c.players.get_mut(&1).unwrap().offside = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.ball_position, [6, 3]);
        assert!(f.contact_context.ball_head);
        assert!(f.contact_context.players[&1].offside);
        assert_eq!(point(&f.players[0]), [7, 3]);
        assert_eq!(f.players[0].energy, 96.);
        assert!(f.raw.is_empty());
    }
    #[test]
    fn native_move_can_leave_a_loose_ball_at_origin_but_manual_move_cannot() {
        let mut s = scene([6, 3], false);
        s.players[0].class = "CF".into();
        s.action = "move".into();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.ball_position = point(&s.players[0]);
        for team in &mut c.restarts { team.ball_slot = -1; }
        let original = serde_json::to_value((&s, &r, &c)).unwrap();
        assert!(forecast(&s, &r, &c).err().unwrap().contains("Choose running"));
        let f = forecast_native_move(&s, &r, &c).unwrap();
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, c.ball_position);
        assert_eq!(point(&f.players[0]), s.target);
        assert!(f.raw.is_empty());
        assert_eq!(serde_json::to_value((&s, &r, &c)).unwrap(), original);
        c.restarts[0].ball_slot = 0;
        assert!(forecast_native_move(&s, &r, &c).is_err());
    }

    #[test]
    fn native_teammate_move_preserves_goalkeeper_held_possession() {
        let mut s = scene([6, 3], false);
        s.action = "move".into();
        s.players[1].team = 0;
        s.players[1].class = "GK".into();
        s.players[1].x = 0;
        s.players[1].y = 3;
        s.ball = 2;
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.ball_position = [0, 3];
        c.ball_hand = true;
        c.restarts[0].ball_slot = 1;
        assert!(forecast(&s, &r, &c).is_err());
        let f = forecast_native_move(&s, &r, &c).unwrap();
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.ball_position, [0, 3]);
        assert!(f.contact_context.ball_hand);
        assert_eq!(point(&f.players[0]), [6, 3]);
        assert!(f.raw.is_empty());
        c.restarts[0].free_kick = true;
        assert!(forecast_native_move(&s, &r, &c).is_err());
    }

    #[test]
    fn offball_move_collects_a_loose_ball_before_cd_reactions_and_respects_reject_flag() {
        let mut s = scene([7, 3], false);
        s.players[0].class = "M".into();
        s.players[1].x = 8;
        s.players[1].y = 3;
        s.players[1].class = "CD".into();
        s.action = "move".into();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.ball_position = [7, 3];
        for t in &mut c.restarts {
            t.ball_slot = -1;
        }
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Loose ball collected");
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(f.ball_position, [7, 3]);
        assert!(f.raw.is_empty());
        assert!(!f.contact_context.ball_hand);
        assert_eq!(f.players[1].energy, 100.);
        c.players.get_mut(&1).unwrap().reject_ball = true;
        assert!(forecast(&s, &r, &c).is_err());
    }
    #[test]
    fn offball_loose_collection_runs_offside_handler_before_possession_and_rejects_restarts() {
        let mut s = scene([7, 3], false);
        s.players[0].class = "M".into();
        s.action = "move".into();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.ball_position = [7, 3];
        for t in &mut c.restarts {
            t.ball_slot = -1;
        }
        c.players.get_mut(&1).unwrap().offside = true;
        let before = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert!(f.outcome.starts_with("Offside"));
        assert!(f.stages.iter().all(|e| e.kind != "acquisition"));
        assert_ne!(f.ball_owner, Some(1));
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        c.players.get_mut(&1).unwrap().offside = false;
        for mode in 0..3 {
            let mut c = c.clone();
            match mode {
                0 => c.restarts[0].corner = true,
                1 => c.restarts[0].free_kick = true,
                _ => {
                    c.ball_hand = true;
                    c.restarts[0].ball_slot = 1;
                }
            };
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
    #[test]
    fn last_point_offball_move_chains_native_pressing_with_one_global_energy_charge() {
        use crate::roster::Value;
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_avoid_trick", 1.);
        s.actor = 2;
        s.ball = 103;
        s.action = "move".into();
        s.target = [6, 0];
        for (id, at) in [(2, [5, 0]), (103, [7, 0]), (102, [9, 3])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        let a = s.players.iter_mut().find(|p| p.id == 2).unwrap();
        a.class = "LM".into();
        a.energy = 100.;
        let n = c.players.get_mut(&2).unwrap();
        n.attribute_model.as_mut().unwrap().class = "lm".into();
        n.action_energy = Some(3.);
        n.energy_bonus = 0.;
        n.energy = 100.;
        c.restarts[0].roster.as_mut().unwrap().active[1]
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("class", Value::Text("lm".into()))
            .unwrap();
        let own = c.restarts[0].roster.as_mut().unwrap();
        own.players[1].put("class", Value::Number(3.)).unwrap();
        own.players[1]
            .put(
                "class2",
                Value::Object(vec![("a".into(), Value::Text("lm".into()))]),
            )
            .unwrap();
        c.ball_position = [7, 0];
        c.restarts[0].ball_slot = -1;
        c.restarts[1].ball_slot = 2;
        c.restarts[0].turns_remaining = 1.;
        c.restarts[1].turns_remaining = 0.;
        c.turn_state = Some(crate::discipline::TurnState {
            duration_base: 0.,
            max_duration: 45.,
            duration_extra: 0.,
            duration_extra_locked: false,
            period: 0,
            actions_per_turn: 3,
            ball_age: 0,
            skip: [false, false],
            extra_points: [0, 0],
            restart_active: false,
            terminated: false,
        });
        let before = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &snapshot(0), &c).unwrap();
        assert_eq!(f.contact_context.active_team(), 1);
        assert_eq!(f.ball_owner, Some(103));
        assert!(f.raw.is_empty());
        assert_eq!(f.players.iter().find(|p| p.id == 2).unwrap().energy, 84.);
        assert_eq!(
            f.contact_context.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .statistics
                .as_ref()
                .unwrap()
                .trace
                .required("flanks")
                .unwrap()
                .number()
                .unwrap(),
            1.
        );
        let records = f.contact_context.restarts[0].pressing.as_ref().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].source, Some(2));
        assert_eq!(records[0].p0, [6, 0]);
        assert_eq!(records[0].target, 103);
        assert!(f
            .stages
            .iter()
            .any(|p| p.detail.starts_with("Automatic pressing")));
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        c.ball_position = [2, 5];
        let stale = forecast(&s, &snapshot(0), &c).unwrap();
        assert_eq!(
            stale.ball_owner,
            Some(103),
            "native possession slot overrides stale held-ball position"
        );
        assert_eq!(stale.ball_position, [7, 0]);
        assert_eq!(
            stale.contact_context.restarts[0].pressing.as_ref().unwrap()[0].target,
            103
        );
    }
    #[test]
    fn empty_move_is_rng_free_and_applies_pressing_and_heat_energy() {
        let mut s = scene([6, 4], false);
        s.weather = "hot".into();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.players.get_mut(&1).unwrap().pressing_move_energy = 2.;
        let before = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(f.ball_position, [6, 4]);
        assert!(f.raw.is_empty());
        assert_eq!(f.players[0].energy, 91.);
        assert_eq!(f.players[1].energy, 100.);
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn successor_chain_uses_remaining_human_points_and_stops_at_opponent_control() {
        let mut s = scene([6, 3], false);
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.turn_state = Some(crate::discipline::TurnState {
            duration_base: 0.,
            max_duration: 45.,
            duration_extra: 0.,
            duration_extra_locked: false,
            period: 0,
            actions_per_turn: 3,
            ball_age: 0,
            skip: [false, false],
            extra_points: [0, 0],
            restart_active: false,
            terminated: false,
        });
        c.restarts[0].turns_remaining = 2.;
        c.restarts[1].turns_remaining = 0.;
        let first = forecast(&s, &r, &c).unwrap();
        assert_eq!(first.contact_context.active_team(), 0);
        assert_eq!(first.contact_context.restarts[0].turns_remaining, 1.);
        s.players = first.players;
        s.ball = first.ball_owner.unwrap();
        s.target = [7, 3];
        let second = forecast(&s, &first.snapshot, &first.contact_context).unwrap();
        assert_eq!(second.contact_context.active_team(), 1);
        assert_eq!(second.contact_context.restarts[0].turns_remaining, 0.);
        assert_eq!(second.contact_context.game.duration, 24.);
        assert_eq!(
            second.players.iter().find(|p| p.id == 1).unwrap().energy,
            92.
        );
        assert_eq!(second.snapshot.generator.index, r.generator.index);
        assert_eq!(c.restarts[0].turns_remaining, 2.);
        s.players = second.players;
        s.target = [8, 3];
        assert!(forecast(&s, &second.snapshot, &second.contact_context).is_err());
    }
    #[test]
    fn direct_duel_swaps_positions_with_correct_energy_and_no_foul() {
        for diagonal in [false, true] {
            for blocked in [false, true] {
                let to = [6, if diagonal { 4 } else { 3 }];
                let s = scene(to, true);
                let mut r = snapshot(0);
                if blocked {
                    r.generator.words[1] = u32::MAX;
                }
                let mut c = context(&s, &r);
                c.players.get_mut(&1).unwrap().pressing_move_energy = 9.;
                let f = forecast(&s, &r, &c).unwrap();
                assert_eq!(f.success, !blocked);
                assert_eq!(f.ball_owner, Some(if blocked { 2 } else { 1 }));
                assert_eq!(point(&f.players[0]), to);
                assert_eq!(point(&f.players[1]), [5, 3]);
                assert_eq!(f.players[0].energy, if diagonal { 94. } else { 93. });
                assert_eq!(f.players[1].energy, 98.);
                assert!(f.stages.iter().all(|s| s.contact.is_none()));
            }
        }
    }
    #[test]
    fn native_duel_updates_xp_learning_ratings_and_conditional_capture_statistics() {
        for blocked in [false, true] {
            let (mut c, mut s) =
                super::super::tests::skill_progress_fixture("skill_avoid_trick", 1.);
            s.actor = 2;
            s.ball = 2;
            s.action = "dribble".into();
            s.target = [6, 3];
            for (id, at) in [(2, [5, 3]), (103, [6, 3]), (102, [9, 3])] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            c.ball_position = [5, 3];
            let mut r = snapshot(0);
            if blocked {
                r.generator.words[1] = u32::MAX;
            }
            let before = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            let actor = &own.active[1];
            let defender = other.active.iter().find(|p| p.manage_id == 1).unwrap();
            assert_eq!(actor.class_exp[6], if blocked { 2. } else { 5. });
            assert_eq!(defender.class_exp[6], if blocked { 5. } else { 2. });
            assert_eq!(actor.success_count, if blocked { 0. } else { 1. });
            assert!(actor
                .runtime
                .as_ref()
                .unwrap()
                .values
                .member("learning")
                .is_none());
            assert!(defender
                .runtime
                .as_ref()
                .unwrap()
                .values
                .member("learning")
                .is_none());
            assert_eq!(
                f.contact_context.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("capture_count")
                    .unwrap()
                    .number()
                    .unwrap(),
                if blocked { 1. } else { 0. }
            );
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
        }
    }
    #[test]
    fn protected_keeper_remains_in_goal_when_stopping_dribbler() {
        let mut s = scene([11, 3], true);
        s.players[0].x = 10;
        s.players[1].class = "GK".into();
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let mut c = context(&s, &r);
        c.players.get_mut(&2).unwrap().luck_bonus = 1;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(point(&f.players[0]), [10, 3]);
        assert_eq!(point(&f.players[1]), [11, 3]);
        assert!(f.contact_context.ball_hand);
    }
    #[test]
    fn centre_back_reacts_after_empty_move() {
        let mut s = scene([8, 3], false);
        s.players[0].x = 7;
        s.players[1].x = 9;
        s.players[1].y = 3;
        s.players[1].class = "CD".into();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.players.get_mut(&2).unwrap().luck_bonus = 1;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(point(&f.players[1]), [8, 3]);
        assert_eq!(f.players[0].energy, 96.);
        assert_eq!(f.players[1].energy, 94.);
    }
    #[test]
    fn native_restrictions_reject_backward_duel_pressing_and_restart() {
        let s = scene([4, 3], true);
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
        let s = scene([6, 3], true);
        let r = snapshot(0);
        let c = context(&s, &r);
        for mode in 0..5 {
            let mut c = c.clone();
            match mode {
                0 => c.ball_head = true,
                1 => c.restarts[0].first_move = true,
                2 => c.restarts[0].corner = true,
                3 => c.restarts[0].free_kick = true,
                _ => c.players.get_mut(&1).unwrap().movement_blocked = true,
            };
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
}
