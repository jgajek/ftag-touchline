//! Installed action_avoid_trick, action_kick_forward and action_kick scripts.
use super::*;
fn direction(p: &Footballer) -> i32 {
    if p.team == 0 {
        1
    } else {
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, known_turn, player, snapshot};
    use super::*;
    fn scene(action: &str, ability: &str) -> Scene {
        let mut a = player(1, 0, 5, 3, "M", 1., 10.);
        a.abilities.insert(ability.into(), 1);
        Scene {
            players: vec![a, player(2, 1, 6, 3, "D", 1., 1.)],
            actor: 1,
            ball: 1,
            target: [6, 3],
            action: action.into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        }
    }
    #[test]
    fn goal_entry_dribbles_and_feints_log_shots_before_success_or_failure_without_spending_bonus() {
        use crate::roster::Value;
        for action in ["dribble", "feint"] {
            for goal in [false, true] {
                for blocked in [false, true] {
                    for mirror in [false, true] {
                        let mut s = scene(action, "skill_avoid_trick");
                        if goal {
                            s.players[0].x = 10;
                            s.players[1].x = 11;
                            s.players[1].class = "GK".into();
                            s.target = [11, 3];
                        }
                        s.players[1].attributes[2] = 100.;
                        if mirror {
                            for p in &mut s.players {
                                p.team = 1 - p.team;
                                p.x = 11 - p.x;
                                p.y = 6 - p.y;
                            }
                            s.target = [11 - s.target[0], 6 - s.target[1]];
                        }
                        let side = usize::from(mirror);
                        let mut r = snapshot(0);
                        let mut c = context(&s, &r);
                        c.restarts[side].field_counters = Some(Value::Object(vec![
                            ("kick_count".into(), Value::Number(5.)),
                            ("bonus_kick".into(), Value::Number(2.)),
                            ("strong_kick_count".into(), Value::Number(7.)),
                        ]));
                        if blocked {
                            if action == "feint" {
                                c.players.get_mut(&2).unwrap().luck_bonus = 1;
                            } else {
                                r.generator.words[1] = u32::MAX;
                            }
                        }
                        let before = serde_json::to_value((&s, &c, &r)).unwrap();
                        let f = forecast(&s, &r, &c).unwrap();
                        assert_eq!(f.success, !blocked);
                        let counters = f.contact_context.restarts[side]
                            .field_counters
                            .as_ref()
                            .unwrap();
                        assert_eq!(
                            counters.required("kick_count").unwrap(),
                            &Value::Number(if goal { 6. } else { 5. })
                        );
                        assert_eq!(counters.required("bonus_kick").unwrap(), &Value::Number(2.));
                        assert_eq!(
                            counters.required("strong_kick_count").unwrap(),
                            &Value::Number(7.)
                        );
                        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
                    }
                }
            }
        }
    }
    #[test]
    fn native_goal_reset_reloads_cohorts_retains_scorer_and_initializes_new_turn_positions() {
        use crate::roster::Value;
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_cannon_kick", 1.);
        s.actor = 2;
        s.ball = 2;
        s.action = "cannon".into();
        s.target = [11, 3];
        for (id, at) in [(2, [9, 3]), (102, [9, 5])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        c.ball_position = [9, 3];
        c.game.duration = 20.;
        let own = c.restarts[0].roster.as_mut().unwrap();
        own.players[2]
            .put("placement", Value::Vector(vec![3., 1.]))
            .unwrap();
        own.replacement.put("required", Value::Number(1.)).unwrap();
        for restart in &mut c.restarts {
            let trace = &mut restart
                .roster
                .as_mut()
                .unwrap()
                .statistics
                .as_mut()
                .unwrap()
                .trace;
            trace.put("last_pass", Value::Number(31.)).unwrap();
            trace
                .put("last_action_pass", Value::Text("action_crossing".into()))
                .unwrap();
        }
        let before = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &snapshot(0), &c).unwrap();
        assert!(f.success);
        let out = &f.contact_context;
        let own = out.restarts[0].roster.as_ref().unwrap();
        assert_eq!(
            own.active.len(),
            3,
            "setup_reset must invoke real load_changes"
        );
        let scorer = own.active.iter().find(|p| p.manage_id == 1).unwrap();
        assert_eq!(
            scorer.field_id, 3,
            "the retained scorer moved to another field slot"
        );
        assert_eq!((scorer.class_exp[6], scorer.success_count), (0., 3.));
        let Value::Vector(accumulated) = own.players[1].required("class_exp2").unwrap() else {
            panic!("missing saved XP")
        };
        assert_eq!(
            accumulated[6], 5.,
            "reload saves and clears action XP exactly once"
        );
        assert_eq!(
            own.statistics.as_ref().unwrap().players[1]
                .required("goal")
                .unwrap(),
            &Value::Number(1.)
        );
        assert_eq!(
            own.replacement.required("loaded").unwrap(),
            &Value::Number(1.)
        );
        assert_eq!(out.game.ball_team_turn, 1);
        assert!(f.ball_owner.is_some_and(|id| out.players[&id].team == 1));
        assert!(out.restarts[1].first_move);
        for restart in &out.restarts {
            let roster = restart.roster.as_ref().unwrap();
            assert!(roster
                .statistics
                .as_ref()
                .unwrap()
                .trace
                .member("last_pass")
                .is_none());
            assert!(roster
                .statistics
                .as_ref()
                .unwrap()
                .trace
                .member("last_action_pass")
                .is_none());
            for man in &roster.active {
                let runtime = &man.runtime.as_ref().unwrap().values;
                assert_eq!(
                    runtime.required("turn_p0").unwrap(),
                    runtime.required("p").unwrap()
                );
                assert_eq!(man.position, man.start_position.unwrap());
            }
        }
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn native_cannon_progress_updates_protect_goal_save_and_performance_without_consuming_learning()
    {
        use crate::roster::Value;
        for blocked in [false, true] {
            let (mut c, mut s) =
                super::super::tests::skill_progress_fixture("skill_cannon_kick", 1.);
            s.actor = 2;
            s.ball = 2;
            s.action = "cannon".into();
            s.target = [11, 3];
            for (id, at) in [(2, [9, 3]), (102, [9, 5])] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            c.ball_position = [9, 3];
            c.game.duration = 43.;
            let counters = c.restarts[0].field_counters.as_mut().unwrap();
            for (key, value) in [
                ("kick_count", 5.),
                ("bonus_kick", 2.),
                ("strong_kick_count", 7.),
            ] {
                counters.put(key, Value::Number(value)).unwrap();
            }
            if blocked {
                c.players.get_mut(&101).unwrap().luck_bonus = 1;
            }
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &snapshot(0), &c).unwrap();
            let counters = f.contact_context.restarts[0]
                .field_counters
                .as_ref()
                .unwrap();
            for (key, value) in [
                ("kick_count", 6.),
                ("bonus_kick", 1.),
                ("strong_kick_count", 7.),
            ] {
                assert_eq!(counters.required(key).unwrap(), &Value::Number(value));
            }
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            assert_eq!(own.score, if blocked { 0. } else { 1. });
            assert_eq!(own.active[1].class_exp[6], if blocked { 2. } else { 5. });
            assert_eq!(own.active[1].success_count, if blocked { 0. } else { 3. });
            assert_eq!(other.active[0].class_exp[0], if blocked { 8. } else { 3. });
            assert_eq!(
                other.active[0].success_count,
                if blocked { 1.5 } else { -1. }
            );
            assert_eq!(
                own.statistics.as_ref().unwrap().players[1].member("goal"),
                if blocked {
                    None
                } else {
                    Some(&Value::Number(1.))
                }
            );
            assert_eq!(
                f.contact_context.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("save_count")
                    .unwrap(),
                &Value::Number(if blocked { 1. } else { 0. })
            );
            assert!(
                own.active[1]
                    .runtime
                    .as_ref()
                    .unwrap()
                    .values
                    .member("learning")
                    .is_some(),
                "Cannon has no exp_list call"
            );
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
        }
    }
    #[test]
    fn failed_feint_own_goal_is_uncredited_and_does_not_apply_goal_or_keeper_ratings() {
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_avoid_trick", 1.);
        s.actor = 2;
        s.ball = 2;
        s.action = "feint".into();
        s.target = [1, 3];
        for (id, at) in [(1, [1, 2]), (2, [0, 3]), (103, [1, 3])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        c.ball_position = [0, 3];
        c.game.duration = 43.;
        c.players.get_mut(&103).unwrap().luck_bonus = 1;
        let f = forecast(&s, &snapshot(0), &c).unwrap();
        assert_eq!(f.outcome, "Goal conceded after failed Rainbow Feint");
        let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
        let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
        assert_eq!((own.score, other.score), (0., 1.));
        assert!(own.active.iter().all(|p| p.success_count == 0.));
        assert!(other.active.iter().all(|p| p.success_count == 0.));
        assert!(other
            .statistics
            .as_ref()
            .unwrap()
            .players
            .iter()
            .all(|p| p.member("goal").is_none()));
    }
    #[test]
    fn failed_feint_cannot_displace_an_outfield_player_assigned_the_goalkeeper_role() {
        use crate::roster::Value;
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_avoid_trick", 1.);
        let opponent = c.restarts[1].roster.as_mut().unwrap();
        opponent.players[0]
            .put("placement", Value::Vector(vec![3., 5.]))
            .unwrap();
        opponent.players[1]
            .put("placement", Value::Vector(vec![3., 0.]))
            .unwrap();
        crate::field_match_reload::replace(
            &mut c,
            &mut s,
            1,
            crate::field_reload::ReloadRequest {
                time: 0.2,
                remove_keeper: false,
                touch_formation: false,
            },
        )
        .unwrap();
        let keeper = s.players.iter().find(|p| p.id == 101).unwrap();
        assert_eq!(keeper.class, "MF");
        let native = c.restarts[1]
            .roster
            .as_ref()
            .unwrap()
            .active
            .iter()
            .find(|m| m.field_id == 101)
            .unwrap();
        assert!(!native
            .runtime
            .as_ref()
            .unwrap()
            .values
            .required("skill2")
            .unwrap()
            .member("gk")
            .is_some_and(Value::truthy));
        assert_eq!(c.players[&101].role.as_deref(), Some("gk"));
        let actor = s.players.iter_mut().find(|p| p.id == 2).unwrap();
        actor.x = 10;
        actor.y = 3;
        c.players.get_mut(&2).unwrap().position = [10, 3];
        c.players.get_mut(&101).unwrap().luck_bonus = 1;
        s.actor = 2;
        s.ball = 2;
        s.action = "feint".into();
        s.target = [11, 3];
        c.ball_position = [10, 3];
        let f = forecast(&s, &snapshot(0), &c).unwrap();
        assert_eq!(f.outcome, "Goalkeeper stops Rainbow Feint");
        // The subsequent possession/turn phase may clear the actor out of
        // the goal area, but the failed skill cannot swap him into the gate.
        assert_ne!(
            point(f.players.iter().find(|p| p.id == 2).unwrap()),
            [11, 3]
        );
        assert_eq!(
            point(f.players.iter().find(|p| p.id == 101).unwrap()),
            [11, 3]
        );
        let side = &f.contact_context.restarts[1];
        let keeper = side
            .roster
            .as_ref()
            .unwrap()
            .active
            .iter()
            .find(|m| m.manage_id == 1)
            .unwrap();
        assert_eq!(keeper.class_exp[6], 8.);
        assert_eq!(keeper.success_count, 1.);
        assert_eq!(
            side.field_counters
                .as_ref()
                .unwrap()
                .required("save_count")
                .unwrap(),
            &Value::Number(1.)
        );
    }
    #[test]
    fn native_feint_and_nutmeg_progress_update_both_players_and_count_only_failed_defensive_tackles(
    ) {
        for (action, ability) in [
            ("feint", "skill_avoid_trick"),
            ("nutmeg", "skill_kick_forward"),
        ] {
            for blocked in [false, true] {
                let (mut c, mut s) = super::super::tests::skill_progress_fixture(ability, 1.);
                s.actor = 2;
                s.ball = 2;
                s.action = action.into();
                s.target = if action == "feint" { [6, 3] } else { [8, 3] };
                for (id, at) in [(2, [5, 3]), (103, [6, 3]), (102, [9, 3])] {
                    let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                    p.x = at[0];
                    p.y = at[1];
                    c.players.get_mut(&id).unwrap().position = at;
                }
                c.ball_position = [5, 3];
                if blocked {
                    c.players.get_mut(&103).unwrap().luck_bonus = 1;
                }
                let original = serde_json::to_value(&c).unwrap();
                let f = forecast(&s, &snapshot(0), &c).unwrap();
                let actor = &f.contact_context.restarts[0]
                    .roster
                    .as_ref()
                    .unwrap()
                    .active[1];
                let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
                let defender = other.active.iter().find(|m| m.manage_id == 1).unwrap();
                assert_eq!(
                    actor.class_exp[6],
                    if blocked { 2. } else { 5. },
                    "{action}"
                );
                assert_eq!(
                    defender.class_exp[6],
                    if blocked { 5. } else { 2. },
                    "{action}"
                );
                assert_eq!(
                    actor.success_count,
                    if blocked { 0. } else { 1. },
                    "{action}"
                );
                assert_eq!(defender.success_count, 0., "{action}");
                let counter = f.contact_context.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("capture_count")
                    .unwrap()
                    .number()
                    .unwrap();
                assert_eq!(counter, if blocked { 1. } else { 0. }, "{action}");
                assert_eq!(
                    other.statistics.as_ref().unwrap().players[1]
                        .member("capture")
                        .map(|v| v.number().unwrap())
                        .unwrap_or(0.),
                    counter
                );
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
                assert_eq!(f.raw.len(), if blocked { 0 } else { 2 });
                assert_eq!(serde_json::to_value(&c).unwrap(), original);
            }
        }
    }
    #[test]
    fn rainbow_feint_counter_and_failed_swap_are_not_a_foul() {
        let mut s = scene("feint", "skill_avoid_trick");
        s.players[1].abilities.insert("skill_reaction".into(), 1);
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.ball_position, [5, 3]);
        assert!(f.raw.is_empty());
        assert_eq!(point(&f.players[0]), [6, 3]);
        assert_eq!(point(&f.players[1]), [5, 3]);
        assert_eq!(f.players[0].energy, 90.);
        assert_eq!(f.players[1].energy, 98.);
        assert!(f.stages.iter().all(|s| s.contact.is_none()));
        s.target = [7, 3];
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
    }
    #[test]
    fn successful_nutmeg_retains_help_because_native_action_never_sets_ball() {
        let mut s = scene("nutmeg", "skill_kick_forward");
        s.target = [8, 3];
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.restarts[0].support = Some(crate::possession_support::Support {
            help: Some(crate::possession_support::Help {
                source: 1,
                target: 1,
                p0: [5, 3],
                p1: [5, 2],
            }),
            block_view: vec![],
        });
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert!(f.contact_context.restarts[0]
            .support
            .as_ref()
            .unwrap()
            .help
            .is_some());
        assert!(!f
            .stages
            .iter()
            .any(|e| e.detail.contains("Supporting run cancelled")));
    }
    #[test]
    fn rainbow_feint_cannot_displace_a_protected_goalkeeper_on_failure() {
        let mut s = scene("feint", "skill_avoid_trick");
        s.players[0].x = 10;
        s.players[1].x = 11;
        s.target = [11, 3];
        s.players[1].goalkeeper = Some(true);
        s.players[1].abilities.insert("skill_reaction".into(), 1);
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Goalkeeper stops Rainbow Feint");
        assert_eq!(point(&f.players[0]), [10, 3]);
        assert_eq!(f.ball_position, [11, 3]);
        let mut c = c;
        c.restarts[0].first_move = true;
        assert!(forecast(&s, &r, &c).is_err());
    }
    #[test]
    fn failed_feint_catch_uses_keeper_position_before_displacement_and_ends_turn() {
        let mut s = scene("feint", "skill_avoid_trick");
        s.players[0].x = 9;
        s.players[1].x = 10;
        s.players[1].goalkeeper = Some(true);
        s.players[1].abilities.insert("skill_reaction".into(), 1);
        s.target = [10, 3];
        let r = snapshot(0);
        let mut c = context(&s, &r);
        known_turn(&mut c, 3.);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(point(&f.players[1]), [9, 3]);
        assert!(f.contact_context.ball_hand);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 0.);
        assert_eq!(f.contact_context.restarts[1].turns_remaining, 3.);
        assert_eq!(f.raw.len(), 0);
    }
    #[test]
    fn nutmeg_success_applies_base_bonus_even_at_zero_energy_before_cd_reaction() {
        let mut s = scene("nutmeg", "skill_kick_forward");
        s.players[0].x = 7;
        s.players[0].energy = 0.;
        s.players[1].x = 8;
        s.target = [9, 3];
        s.players.push(player(3, 1, 10, 3, "CD", 1., 1.));
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        r.generator.words[2] = u32::MAX;
        let mut c = context(&s, &r);
        c.players.get_mut(&1).unwrap().base_attributes = Some([10., 20., 1., 20.]);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Free kick");
        assert_eq!(
            f.contact_context.players[&1].attribute_additions,
            [5., 10., 0., 10.]
        );
        assert_eq!(f.contact_context.players[&1].nutmeg_actions, 1);
        let cd = f
            .stages
            .iter()
            .find(|s| s.actor == 3 && s.kind == "duel")
            .unwrap();
        assert_eq!(cd.potentials, Some([1, 10]));
        assert_eq!(point(&f.players[0]), [9, 3]);
        assert_eq!(f.ball_owner, Some(1));
    }
    #[test]
    fn nutmeg_failure_moves_runner_but_defender_retains_ball() {
        let mut s = scene("nutmeg", "skill_kick_forward");
        s.target = [8, 3];
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 2);
        assert_eq!(point(&f.players[0]), [8, 3]);
        assert_eq!(point(&f.players[1]), [6, 3]);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.contact_context.players[&1].attribute_additions, [0.; 4]);
    }
    #[test]
    fn cannon_requires_clear_straight_or_diagonal_line_and_respects_native_role() {
        let mut s = scene("cannon", "skill_cannon_kick");
        s.players[0].x = 8;
        s.players[1].x = 9;
        s.target = [11, 3];
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
        s.players[1].goalkeeper = Some(true);
        assert!(crate::play_calculator::calculate(&s).unwrap().legal);
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.raw.len(), 2);
        s.players[0].y = 2;
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
        s.players[0].y = 0;
        s.players[1].x = 11;
        assert!(crate::play_calculator::calculate(&s).unwrap().legal);
        let mut c = context(&s, &r);
        c.walls[1].push([9, 1]);
        assert!(forecast(&s, &r, &c).is_err());
    }
    #[test]
    fn cannon_counter_save_uses_one_rebound_draw_and_no_skill_pair() {
        let mut s = scene("cannon", "skill_cannon_kick");
        s.players[0].class = "F".into();
        s.players[0].x = 8;
        s.players[1].x = 11;
        s.players[1].goalkeeper = Some(true);
        s.target = [11, 3];
        s.players[1].abilities.insert("skill_strong_gk".into(), 1);
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 1);
        assert_eq!(f.ball_position, [10, 3]);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.players[0].energy, 90.);
        assert_eq!(f.players[1].energy, 98.);
        assert!(
            !f.unavailable.contains(&1),
            "basic F may act after a saved Cannon Shot"
        );
        let mut specialist = s.clone();
        specialist.players[0].class = "CF".into();
        let g = forecast(&specialist, &r, &context(&specialist, &r)).unwrap();
        assert!(
            g.unavailable.contains(&1),
            "specialized forward does not inherit F/FW shooting extension"
        );
        let mut mirror = s;
        for p in &mut mirror.players {
            p.team = 1 - p.team;
            p.x = 11 - p.x;
            p.y = 6 - p.y;
        }
        mirror.target = [0, 3];
        let c = context(&mirror, &r);
        let f = forecast(&mirror, &r, &c).unwrap();
        assert_eq!(f.ball_position, [1, 3]);
        assert_eq!(f.raw.len(), 1);
    }
    #[test]
    fn cannon_duel_results_do_not_grant_extra_points_or_create_a_skip() {
        for blocked in [false, true] {
            let mut s = scene("cannon", "skill_cannon_kick");
            s.players[0].x = 8;
            s.players[1].x = 11;
            s.players[1].goalkeeper = Some(true);
            s.target = [11, 3];
            let r = snapshot(0);
            let mut c = context(&s, &r);
            known_turn(&mut c, 2.);
            if blocked {
                c.players.get_mut(&2).unwrap().luck_bonus = 2;
            }
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.success, !blocked);
            assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
            let t = f.contact_context.turn_state.unwrap();
            assert_eq!(t.skip, [false, false]);
            assert_eq!(t.extra_points, [0, 0]);
        }
    }
}
fn interior_or_goal(p: [i32; 2], a: &Footballer) -> bool {
    ((1..=10).contains(&p[0]) && (0..=6).contains(&p[1]))
        || p == [if a.team == 0 { 11 } else { 0 }, 3]
}
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    let ability = match s.action.as_str() {
        "feint" => "skill_avoid_trick",
        "nutmeg" => "skill_kick_forward",
        "cannon" => "skill_cannon_kick",
        _ => return None,
    };
    if a.abilities.get(ability).copied().unwrap_or(0) == 0 {
        return Some("The selected player has not learned this skill");
    }
    let dx = s.target[0] - a.x;
    let dy = s.target[1] - a.y;
    let distance = dx.abs().max(dy.abs());
    match s.action.as_str() {
        "feint" => {
            if distance != 1 || dx * direction(a) < 0 {
                return Some("Rainbow Feint targets an adjacent opponent ahead or sideways");
            }
            if !s
                .players
                .iter()
                .any(|p| point(p) == s.target && p.team != a.team)
            {
                return Some("Rainbow Feint needs an opposing player on the destination");
            }
        }
        "nutmeg" => {
            if dy != 0 || ![2, 3].contains(&(dx * direction(a))) || !interior_or_goal(s.target, a) {
                return Some("Nutmeg moves two or three tiles directly toward the opposing goal");
            }
            let first = [a.x + direction(a), a.y];
            if !s
                .players
                .iter()
                .any(|p| point(p) == first && p.team != a.team)
            {
                return Some("Nutmeg needs an opponent immediately ahead of the ball carrier");
            }
            for tile in trace(point(a), s.target).into_iter().skip(1) {
                if occupant(s, tile).is_some() {
                    return Some("Both the second tile and the Nutmeg destination must be empty");
                }
            }
        }
        "cannon" => {
            if s.target != [if a.team == 0 { 11 } else { 0 }, 3]
                || !(1..=4).contains(&distance)
                || (dy != 0 && dx.abs() != dy.abs())
            {
                return Some(
                    "Cannon Shot requires a straight or diagonal line to goal within four tiles",
                );
            }
            let route = trace(point(a), s.target);
            for tile in route.iter().take(route.len().saturating_sub(1)) {
                if s.players
                    .iter()
                    .any(|p| point(p) == *tile && p.team != a.team && !p.is_goalkeeper())
                {
                    return Some("An opposing field player blocks the Cannon Shot line");
                }
            }
        }
        _ => {}
    }
    None
}
impl Run {
    pub(super) fn feint(&mut self, a: usize) -> Result<()> {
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
        let d = occupant(&self.scene, to).unwrap();
        self.energy.insert(a, vec![10.]);
        let r = self.skill(
            a,
            d,
            "skill_avoid_trick",
            Some("skill_reaction"),
            None,
            &mut BTreeSet::new(),
        )?;
        self.experience(a, "skill_avoid_trick", if r > 0 { 2 } else { 0 })?;
        self.experience(d, "skill_avoid_trick", if r > 0 { 0 } else { 2 })?;
        let goal = [
            if self.scene.players[a].team == 0 {
                11
            } else {
                0
            },
            3,
        ];
        let inner = goal[0] - direction(&self.scene.players[a]);
        let origin_in_area = from[0] == inner && (2..=4).contains(&from[1]);
        let keeper_role = self
            .context
            .players
            .get(&self.scene.players[d].id)
            .and_then(|n| n.role.as_deref())
            .map(|r| r == "gk")
            .unwrap_or_else(|| self.scene.players[d].is_goalkeeper());
        let keeper_stays = keeper_role
            && origin_in_area
            && (to == goal || to[0] == inner && (2..=4).contains(&to[1]));
        if r <= 0 {
            self.set_ball_effects(d)?;
            self.save_score(d)?;
            self.save_stat(d)?;
            self.flush_experience(None)?;
        }
        if r > 0 || !keeper_stays {
            set_pos(&mut self.scene, a, to);
            set_pos(&mut self.scene, d, from);
        }
        if r > 0 {
            self.ball = Some(self.scene.players[a].id);
            self.ball_pos = to;
            self.last_touch = self.scene.players[a].team;
            self.outcome = if to == goal {
                "Goal · Rainbow Feint"
            } else {
                "Rainbow Feint completed"
            }
            .into();
            if matches!(self.scene.players[d].class.as_str(), "CD" | "LD" | "RD") {
                self.disable(d);
            }
            self.flush_experience(None)?;
            if to != goal {
                self.score_success(a, 1.)?;
            }
            self.stage("possession", a, Some(d), to, self.outcome.clone());
            if to != goal {
                self.react(a, 1., None, None)?;
            }
        } else {
            self.success = false;
            self.native_failed = true;
            self.ball = Some(self.scene.players[d].id);
            self.ball_pos = point(&self.scene.players[d]);
            self.last_touch = self.scene.players[d].team;
            self.outcome = if keeper_stays {
                "Goalkeeper stops Rainbow Feint"
            } else if from
                == [
                    if self.scene.players[a].team == 0 {
                        0
                    } else {
                        11
                    },
                    3,
                ]
            {
                "Goal conceded after failed Rainbow Feint"
            } else {
                "Rainbow Feint failed"
            }
            .into();
            self.stage(
                "possession",
                a,
                Some(d),
                self.ball_pos,
                self.outcome.clone(),
            );
        }
        Ok(())
    }
    pub(super) fn nutmeg(&mut self, a: usize) -> Result<()> {
        let origin = point(&self.scene.players[a]);
        let to = self.scene.target;
        let first = [origin[0] + direction(&self.scene.players[a]), origin[1]];
        let d = occupant(&self.scene, first).unwrap();
        self.energy.insert(a, vec![6.]);
        let r = self.skill(a, d, "skill_kick_forward", None, None, &mut BTreeSet::new())?;
        self.experience(d, "protect", u8::from(r <= 0))?;
        self.experience(a, "skill_kick_forward", if r > 0 { 2 } else { 0 })?;
        set_pos(&mut self.scene, a, to);
        if r > 0 {
            if matches!(self.scene.players[d].class.as_str(), "CD" | "LD" | "RD") {
                self.disable(d);
            }
            let id = self.scene.players[a].id;
            let base = self
                .context
                .players
                .get(&id)
                .and_then(|p| p.base_attributes)
                .unwrap_or(self.scene.players[a].attributes);
            if let Some(p) = self.context.players.get_mut(&id) {
                if let Some(patches) = &mut p.native_patches {
                    patches.push(crate::match_attributes::Patch {
                        id: "kick_forward".into(),
                        action_age: Some(2),
                        attribute_delta: [base[0] * 0.5, base[1] * 0.5, 0., base[3] * 0.5],
                        modeled: true,
                        ..Default::default()
                    });
                } else {
                    for attr in [0, 1, 3] {
                        p.attribute_additions[attr] += base[attr] * 0.5;
                    }
                }
                p.nutmeg_actions = 2;
            }
            self.ball = Some(id);
            self.ball_pos = to;
            if let Some(n) = self.context.players.get(&id) {
                if let Some(values) = crate::turn_patches::attributes(
                    &self.scene.players[a],
                    n,
                    &self.scene.weather,
                    self.ball,
                    self.scene.players[a].team,
                    self.context.game.teams[self.scene.players[a].team as usize].red_cards,
                ) {
                    self.attribute_cache.insert(id, values);
                }
            }
            self.last_touch = self.scene.players[a].team;
            self.outcome = "Nutmeg completed".into();
            self.score_success(a, 1.)?;
            self.flush_experience(None)?;
            self.stage(
                "boost",
                a,
                Some(d),
                to,
                "Accuracy, Passing and Control gain 50% of base values through the next action",
            );
            self.react(a, 1., None, None)?;
        } else {
            self.success = false;
            self.native_failed = true;
            self.ball = Some(self.scene.players[d].id);
            self.ball_pos = first;
            self.last_touch = self.scene.players[d].team;
            self.outcome = "Nutmeg failed".into();
            self.set_ball_effects(d)?;
            self.save_score(d)?;
            self.tackle_stat(d)?;
            self.flush_experience(None)?;
            self.stage("possession", a, Some(d), first, self.outcome.clone());
        }
        Ok(())
    }
    pub(super) fn cannon(&mut self, a: usize) -> Result<()> {
        crate::action_progress::kick(&mut self.context, self.scene.players[a].team as usize, true)?;
        self.energy.insert(a, vec![10.]);
        let goal = self.scene.target;
        let route = trace(point(&self.scene.players[a]), goal);
        let ownward = -direction(&self.scene.players[a]);
        let keeper = self
            .scene
            .players
            .iter()
            .position(|p| p.team != self.scene.players[a].team && p.is_goalkeeper());
        for tile in route {
            let Some(d) = occupant(&self.scene, tile).filter(|&i| Some(i) == keeper) else {
                continue;
            };
            let r = self.skill(
                a,
                d,
                "skill_cannon_kick",
                Some("skill_strong_gk"),
                None,
                &mut BTreeSet::new(),
            )?;
            if r <= 0 {
                self.experience(a, "skill_cannon_kick", 0)?;
                self.experience(d, "protect", 1)?;
                self.save_score(d)?;
                self.save_stat(d)?;
                let dy = goal[1] - self.scene.players[a].y;
                let mut candidates = vec![];
                if dy == 0 {
                    candidates.push([goal[0] + ownward, 3]);
                }
                if dy <= 0 {
                    candidates.push([goal[0] + ownward, 4]);
                }
                if dy >= 0 {
                    candidates.push([goal[0] + ownward, 2]);
                }
                if dy <= 0 {
                    candidates.extend([[goal[0], 4], [goal[0], 5]]);
                }
                if dy >= 0 {
                    candidates.extend([[goal[0], 2], [goal[0], 1]]);
                }
                let index = self.rng.integer(candidates.len() as u32, &mut self.raw) as usize;
                self.reset_ball_effects()?;
                self.ball_pos = candidates[index];
                self.ball = None;
                self.last_touch = self.scene.players[d].team;
                self.success = false;
                self.native_failed = true;
                self.outcome = "Goalkeeper deflects Cannon Shot".into();
                self.stage("rebound", a, Some(d), self.ball_pos, self.outcome.clone());
                return Ok(());
            }
            self.experience(a, "skill_cannon_kick", 2)?;
            self.experience(d, "protect", 0)?;
            self.score_goal(a)?;
            self.ball = None;
            self.ball_pos = goal;
            self.outcome = "Goal · Cannon Shot".into();
            self.stage("goal", a, None, goal, self.outcome.clone());
            return Ok(());
        }
        self.experience(a, "skill_cannon_kick", 2)?;
        self.score_goal(a)?;
        self.ball = None;
        self.ball_pos = goal;
        self.outcome = "Goal · Cannon Shot".into();
        self.goal = true;
        self.stage("goal", a, None, goal, self.outcome.clone());
        Ok(())
    }
}
