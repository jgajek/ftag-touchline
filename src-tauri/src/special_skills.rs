//! Native check_skill and action_kick.skill_corner_maple.
use super::*;
#[derive(Clone,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum SkillGate {Contest,WeaknessSuccess,MotivationSkip,MotivationStop,NoAttempts,OtherLuckStop}
#[derive(Clone,Debug,Serialize)]
pub struct SkillBudget {pub level:u32,pub counter_level:u32,pub used:u32,pub attempts:u32,pub luck:i32,pub gate:SkillGate}

fn fullback_zone(p: &Footballer) -> bool {
    let x = if p.team == 0 { 11 - p.x } else { p.x };
    let y = if p.team == 0 { p.y } else { 6 - p.y };
    (1..=10).contains(&x)
        && match p.class.as_str() {
            "LD" => y <= 1,
            "RD" => y >= 5,
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, known_turn, player, snapshot};
    use super::*;
    fn scene() -> Scene {
        let mut a = player(1, 0, 11, 0, "M", 1., 1.);
        a.abilities.insert("skill_corner_maple".into(), 3);
        Scene {
            players: vec![
                a,
                player(2, 1, 10, 1, "D", 1., 1.),
                player(3, 1, 10, 2, "D", 1., 1.),
                player(4, 1, 11, 3, "GK", 1., 1.),
            ],
            actor: 1,
            ball: 1,
            target: [11, 3],
            action: "olympic".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        }
    }
    #[test]
    fn native_olympic_progress_rates_the_stopper_but_never_grants_defender_xp() {
        use crate::roster::Value;
        for block in ["none", "keeper", "field"] {
            let (mut c, mut s) =
                super::super::tests::skill_progress_fixture("skill_corner_maple", 1.);
            s.actor = 2;
            s.ball = 2;
            s.action = "olympic".into();
            s.target = [11, 3];
            let actor = s.players.iter_mut().find(|p| p.id == 2).unwrap();
            actor.x = 11;
            actor.y = 0;
            c.players.get_mut(&2).unwrap().position = [11, 0];
            c.ball_position = [11, 0];
            c.game.duration = 43.;
            c.restarts[0].corner = true;
            let counters = c.restarts[0].field_counters.as_mut().unwrap();
            for (key, value) in [
                ("kick_count", 5.),
                ("bonus_kick", 2.),
                ("strong_kick_count", 7.),
            ] {
                counters.put(key, Value::Number(value)).unwrap();
            }
            if block == "field" {
                let p = s.players.iter_mut().find(|p| p.id == 103).unwrap();
                p.x = 10;
                p.y = 1;
                c.players.get_mut(&103).unwrap().position = [10, 1];
                c.players.get_mut(&103).unwrap().luck_bonus = 1;
            } else if block == "keeper" {
                c.players.get_mut(&101).unwrap().luck_bonus = 1;
            }
            let f = forecast(&s, &snapshot(0), &c).unwrap();
            assert_eq!(
                point(f.players.iter().find(|p| p.id == 2).unwrap()),
                if block == "none" { [11, 0] } else { [10, 0] },
                "a non-goal corner taker returns before completion"
            );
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
            assert_eq!(own.score, if block == "none" { 1. } else { 0. });
            assert_eq!(
                own.active[1].class_exp[6],
                if block == "none" { 5. } else { 2. }
            );
            assert_eq!(
                own.active[1].success_count,
                if block == "none" { 3. } else { 0. }
            );
            assert!(other.active.iter().all(|m| m.class_exp == vec![0.; 13]));
            let keeper = &other.active[0];
            assert_eq!(
                keeper.success_count,
                match block {
                    "none" => -1.,
                    "keeper" => 1.5,
                    _ => 0.,
                }
            );
            let field = other.active.iter().find(|m| m.manage_id == 1).unwrap();
            assert_eq!(field.success_count, if block == "field" { 1. } else { 0. });
            assert_eq!(
                f.contact_context.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("capture_count")
                    .unwrap(),
                &Value::Number(if block == "field" { 1. } else { 0. })
            );
            assert!(
                own.active[1]
                    .runtime
                    .as_ref()
                    .unwrap()
                    .values
                    .member("learning")
                    .is_some(),
                "Olympic kick has no exp_list call"
            );
        }
    }
    #[test]
    fn olympic_keeper_deflection_starts_a_replayable_corner_without_inventing_an_opponent_choice() {
        use crate::restart_decisions::{choices, preview_with_snapshot, Choice};
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_corner_maple", 1.);
        s.actor = 2;
        s.ball = 2;
        s.action = "olympic".into();
        s.target = [11, 3];
        for (id, at) in [(2, [11, 0]), (102, [8, 2]), (103, [8, 4])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        c.restarts[0].corner = true;
        c.ball_position = [11, 0];
        c.players.get_mut(&101).unwrap().luck_bonus = 1;
        let mut r = snapshot(0);
        // Untempered word emitting UINT_MAX: IntRnd(9)=8 selects [11,5]
        // in bounce.corner_maple_gk's native seven-plus-two candidate order.
        r.generator.words[0] = 0x12dd9bb3;
        r.human = [true, false];
        let before = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw, vec![u32::MAX]);
        assert!(f
            .stages
            .iter()
            .any(|s| s.kind == "rebound" && s.tile == [11, 5]));
        assert_eq!(f.ball_owner, None);
        let phase = f.contact_context.restarts[0].phase.as_ref().unwrap();
        assert_eq!(phase.kind, "corner");
        assert_eq!(
            (phase.kick_team, phase.active_team, phase.move_count),
            (0, 0, 0)
        );
        assert_eq!(phase.ball, [11, 6]);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 3.);
        assert_eq!(serde_json::to_value(&c).unwrap(), before);

        s.players = f.players;
        let available = choices(&s, &f.contact_context).unwrap();
        let taker = available
            .iter()
            .find(|c| matches!(c, Choice::Place { player: 2, .. }))
            .unwrap();
        let selected =
            preview_with_snapshot(&s, &f.contact_context, taker, Some(&f.snapshot)).unwrap();
        assert_eq!(selected.active_team, 0);
        assert!(!selected.ready_for_play);
        assert!(selected.raw.is_empty());
        let handed_over = preview_with_snapshot(
            &selected.scene,
            &selected.contact_context,
            &Choice::Skip,
            Some(&f.snapshot),
        )
        .unwrap();
        assert_eq!(handed_over.active_team, 1);
        assert!(!handed_over.ready_for_play);
        assert_eq!(
            handed_over.contact_context.game.duration,
            f.contact_context.game.duration
        );
        assert!(handed_over.raw.is_empty());
        assert_eq!(
            serde_json::to_value(&handed_over.contact_context.campaign_generator).unwrap(),
            serde_json::to_value(&f.contact_context.campaign_generator).unwrap()
        );
        let ranked = crate::turn_search::evaluate(
            &s,
            &f.snapshot,
            &f.contact_context,
            crate::turn_search::Options {
                max_actions: 3,
                beam_width: 4,
                replay_budget: 200,
                results: 3,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!ranked.lines.is_empty());
        assert!(ranked.lines.iter().all(|line| line.complete
            && line.stop == "Opponent restart decision"
            && line
                .steps
                .iter()
                .all(|step| step.restart_choice.is_some() && step.draws.is_empty())));
    }
    #[test]
    fn olympic_three_linked_attempts_and_mirror() {
        let r = snapshot(0);
        let s = scene();
        let mut c = context(&s, &r);
        c.restarts[0].corner = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.outcome, "Goal · Olympic kick");
        assert_eq!(f.raw.len(), 6);
        assert_eq!(f.players[0].energy, 91.);
        assert!(f.players[1..].iter().all(|p| p.energy == 98.));
        let mut mirror = s;
        for p in &mut mirror.players {
            p.team = 1 - p.team;
            p.x = 11 - p.x;
            p.y = 6 - p.y;
        }
        mirror.target = [0, 3];
        let mut c = context(&mirror, &r);
        c.restarts[1].corner = true;
        let g = forecast(&mirror, &r, &c).unwrap();
        assert_eq!(g.raw, f.raw);
        assert_eq!(g.outcome, f.outcome);
        assert_eq!(g.ball_position, [0, 6]);
        assert_eq!(g.ball_owner, Some(1));
        assert!(g
            .stages
            .iter()
            .any(|e| e.kind == "goal" && e.tile == [0, 3]));
    }
    #[test]
    fn olympic_duel_results_never_set_action_skip_or_success_bonus() {
        for blocked in [false, true] {
            let s = scene();
            let r = snapshot(0);
            let mut c = context(&s, &r);
            known_turn(&mut c, 2.);
            c.restarts[0].corner = true;
            if blocked {
                c.players.get_mut(&2).unwrap().luck_bonus = 2;
            }
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.success, !blocked);
            assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
            let t = f.contact_context.turn_state.unwrap();
            assert_eq!(t.skip, [false, false]);
            assert_eq!(t.extra_points, [0, 0]);
            if blocked {
                assert!(f.unavailable.contains(&1));
            }
        }
    }
    #[test]
    fn olympic_counter_talent_consumes_budget_before_attempts_and_keeper_rebound() {
        let r = snapshot(0);
        let mut s = scene();
        s.players[1].abilities.insert("skill_out_gk".into(), 1);
        let mut c = context(&s, &r);
        c.restarts[0].corner = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 5);
        assert_eq!(
            f.ball_owner,
            Some(2),
            "the rebound lands on the defender's tile"
        );
        assert_eq!(f.ball_position, [10, 1]);
        assert_eq!(f.outcome, "Goalkeeper deflects Olympic kick");
        assert_eq!(f.stages.iter().filter(|s| s.kind == "skill").count(), 2);
        assert!(f
            .stages
            .iter()
            .any(|s| s.kind == "counter" && s.detail.contains("No attempts")));
    }
    #[test]
    fn olympic_luck_block_and_empty_goal_have_different_draw_counts() {
        let r = snapshot(0);
        let mut s = scene();
        let mut c = context(&s, &r);
        c.restarts[0].corner = true;
        c.players.get_mut(&2).unwrap().luck_bonus = 1;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 0);
        assert_eq!(f.ball_position, [9, 1]);
        s.players.truncate(1);
        let mut c = context(&s, &r);
        c.restarts[0].corner = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert!(f.raw.is_empty());
        c.restarts[0].corner = false;
        assert!(forecast(&s, &r, &c).is_err());
    }
    #[test]
    fn blocked_olympic_rebound_checks_captured_offside_before_awarding_possession() {
        for mirror in [false, true] {
            for flagged in [false, true] {
                let mut s = scene();
                s.players.push(player(5, 0, 9, 1, "F", 1., 1.));
                if mirror {
                    for p in &mut s.players {
                        p.team = 1 - p.team;
                        p.x = 11 - p.x;
                        p.y = 6 - p.y;
                    }
                    s.target = [0, 3];
                }
                let team = u8::from(mirror);
                let r = snapshot(0);
                let mut c = context(&s, &r);
                known_turn(&mut c, 2.);
                c.restarts[team as usize].corner = true;
                c.players.get_mut(&2).unwrap().luck_bonus = 1;
                let receiver = c.players.get_mut(&5).unwrap();
                receiver.offside = flagged;
                let start = if mirror { [6, 5] } else { [5, 1] };
                receiver.start_position = Some(start);
                let before = serde_json::to_value(&c).unwrap();
                let f = forecast(&s, &r, &c).unwrap();
                assert!(
                    f.raw.is_empty(),
                    "collection and clear-start repositioning need no draws"
                );
                if flagged {
                    assert_eq!(f.outcome, "Offside · free kick");
                    assert_eq!(f.ball_owner, None);
                    assert_eq!(point(f.players.iter().find(|p| p.id == 5).unwrap()), start);
                    assert!(f.contact_context.restarts[(1 - team) as usize].free_kick);
                } else {
                    assert_eq!(f.ball_owner, Some(5));
                    assert!(f.stages.iter().any(|s| s.kind == "acquisition"));
                    assert!(!f.contact_context.ball_hand);
                }
                assert_eq!(serde_json::to_value(&c).unwrap(), before);
            }
        }
    }
    #[test]
    fn olympic_native_fullback_pressing_excludes_the_actual_duel_opponent() {
        let r = snapshot(0);
        let mut s = scene();
        s.players[1].class = "RD".into();
        let mut c = context(&s, &r);
        c.restarts[0].corner = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.stages[0].potentials, Some([5, 5]));
        s.players.push(player(5, 1, 10, 0, "RD", 1., 1.));
        let mut c = context(&s, &r);
        c.restarts[0].corner = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.stages[0].potentials, Some([1, 5]));
        // The extra fullback is masked after the first use, rather than penalizing every linked duel.
        assert_eq!(f.stages[1].potentials, Some([5, 5]));
    }
    fn slide() -> Scene {
        let mut a = player(1, 0, 5, 3, "M", 1., 1.);
        a.abilities.insert("skill_roll_up".into(), 1);
        Scene {
            players: vec![a, player(2, 1, 6, 3, "CD", 1., 1.)],
            actor: 1,
            ball: 2,
            target: [6, 3],
            action: "rollup".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        }
    }
    #[test]
    fn slide_tackle_direct_extended_and_failed_position_swaps() {
        let s = slide();
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(point(&f.players[0]), [6, 3]);
        assert_eq!(point(&f.players[1]), [5, 3]);
        assert_eq!(f.players[0].energy, 91.);
        assert_eq!(f.players[1].energy, 98.);
        assert!(f.unavailable.contains(&2));
        let mut extended = s.clone();
        extended.target = [7, 3];
        let f = forecast(&extended, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.players[0].energy, 87.);
        assert_eq!(point(&f.players[0]), [7, 3]);
        assert_eq!(point(&f.players[1]), [6, 3]);
        let mut r = r;
        r.generator.words[1] = u32::MAX;
        let mut c = c;
        c.game.duration = 50.;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.ball_position, [5, 3]);
        assert_eq!(point(&f.players[0]), [6, 3]);
        assert_eq!(point(&f.players[1]), [5, 3]);
    }
    #[test]
    fn extended_slide_tackle_rejects_goal_column_non_goal_squares_without_drawing() {
        for team in [0, 1] {
            for y in [0, 1, 2, 4, 5, 6] {
                let mut s = slide();
                s.players[0].team = team;
                s.players[1].team = 1 - team;
                s.players[0].x = if team == 0 { 9 } else { 2 };
                s.players[1].x = if team == 0 { 10 } else { 1 };
                s.players[0].y = y;
                s.players[1].y = y;
                s.target = [if team == 0 { 11 } else { 0 }, y];
                let r = snapshot(0);
                let c = context(&s, &r);
                let before = serde_json::to_value((&s, &r, &c)).unwrap();
                assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
                assert!(forecast(&s, &r, &c)
                    .err()
                    .unwrap()
                    .contains("playable field square"));
                assert_eq!(serde_json::to_value((&s, &r, &c)).unwrap(), before);
                s.target = point(&s.players[1]);
                assert!(crate::play_calculator::calculate(&s).unwrap().legal);
            }
        }
    }
    #[test]
    fn slide_tackle_geometry_matches_native_direct_and_extended_targets_in_every_direction() {
        for team in [0, 1] {
            for x in 1..=10 {
                for y in 0..=6 {
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let carrier = [x + dx, y + dy];
                            if !playable_point(carrier) {
                                continue;
                            }
                            let mut s = slide();
                            s.players[0].team = team;
                            s.players[1].team = 1 - team;
                            s.players[0].x = x;
                            s.players[0].y = y;
                            s.players[1].x = carrier[0];
                            s.players[1].y = carrier[1];
                            s.target = carrier;
                            assert!(crate::play_calculator::calculate(&s).unwrap().legal);
                            s.target = [carrier[0] + dx, carrier[1] + dy];
                            assert_eq!(
                                crate::play_calculator::calculate(&s).unwrap().legal,
                                playable_point(s.target),
                                "team {team}, origin {x},{y}, direction {dx},{dy}"
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn slide_tackle_into_goal_never_rolls_an_adjacent_cd_reaction() {
        for mirror in [false, true] {
            for extended in [false, true] {
                let mut s = slide();
                s.players[0].x = if extended { 9 } else { 10 };
                s.players[1].x = if extended { 10 } else { 11 };
                s.players[1].class = "D".into();
                s.target = [11, 3];
                s.players.push(player(3, 1, 10, 2, "CD", 100., 1.));
                if mirror {
                    for p in &mut s.players {
                        p.team = 1 - p.team;
                        p.x = 11 - p.x;
                        p.y = 6 - p.y;
                    }
                    s.target = [0, 3];
                }
                let r = snapshot(0);
                let c = context(&s, &r);
                let original = serde_json::to_value(&c).unwrap();
                let f = forecast(&s, &r, &c).unwrap();
                assert!(f.success);
                assert_eq!(f.outcome, "Goal · Slide Tackle");
                assert_eq!(f.ball_owner, Some(1));
                assert_eq!(f.ball_position, s.target);
                assert_eq!(f.raw.len(), 2);
                assert_eq!(f.players[0].energy, if extended { 87. } else { 91. });
                assert_eq!(f.players[2].energy, 100.);
                assert!(!f.stages.iter().any(|e| e.actor == 3 && e.kind == "duel"));
                assert_eq!(serde_json::to_value(&c).unwrap(), original);
            }
        }
    }
    #[test]
    fn slide_tackle_foul_injury_and_red_follow_skill_draws() {
        let s = slide();
        let mut r = snapshot(u32::MAX);
        r.generator.words[0] = 0;
        let mut c = context(&s, &r);
        c.game.force_foul = true;
        c.game.force_injury = true;
        c.game.force_card = 2;
        let f = forecast(&s, &r, &c).unwrap();
        let contact = f.stages.last().unwrap().contact.as_ref().unwrap();
        assert!(contact.foul && contact.injured);
        assert_eq!(contact.card, 2);
        assert_eq!(f.raw.len(), 5);
        assert_eq!(f.campaign_raw.len(), 2); // injury, then card photograph
        assert_eq!(
            f.players[1].energy, 98.,
            "injury resets campaign energy only; field keeps its passive duel cost"
        );
        assert_eq!(contact.injury_energy, Some(60.));
        assert_eq!(point(&f.players[0]), [5, 3]);
        assert_eq!(point(&f.players[1]), [6, 3]);
        assert_eq!(
            contact
                .checks
                .iter()
                .map(|c| c.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["Foul", "Injury", "Red card"]
        );
    }
    #[test]
    fn slide_tackle_retries_stop_at_first_success() {
        let mut s = slide();
        s.players[0].abilities.insert("skill_roll_up".into(), 3);
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.raw.len(), 4);
        assert_eq!(f.stages.iter().filter(|s| s.kind == "skill").count(), 2);
        s.players[0].abilities.clear();
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
    }
}
impl Run {
    pub(super) fn rollup(&mut self, a: usize) -> Result<()> {
        let d = self
            .scene
            .players
            .iter()
            .position(|p| p.id == self.scene.ball)
            .unwrap();
        let origin = point(&self.scene.players[a]);
        let owner_pos = point(&self.scene.players[d]);
        let target = self.scene.target;
        let extended = target != owner_pos;
        self.energy.insert(a, vec![if extended { 13. } else { 9. }]);
        let r = self.skill(a, d, "skill_roll_up", None, None, &mut BTreeSet::new())?;
        if r <= 0 && self.contact(a, d, "skill_roll_up", false, None)? {
            self.experience(a, "skill_roll_up", 0)?;
            self.experience(d, "skill_roll_up", 2)?;
            self.flush_experience(None)?;
            return Ok(());
        }
        self.experience(a, "skill_roll_up", if r > 0 { 2 } else { 0 })?;
        self.experience(d, "skill_roll_up", if r > 0 { 0 } else { 2 })?;
        if r > 0 {
            self.score_success(a, 1.)?;
            self.tackle_stat(a)?;
        }
        let displaced = if extended { owner_pos } else { origin };
        set_pos(&mut self.scene, d, displaced);
        set_pos(&mut self.scene, a, target);
        self.flush_experience(None)?;
        if r > 0 {
            self.set_ball_effects(a)?;
            self.ball = Some(self.scene.players[a].id);
            self.ball_pos = target;
            self.last_touch = self.scene.players[a].team;
            self.outcome = if target
                == [
                    if self.scene.players[a].team == 0 {
                        11
                    } else {
                        0
                    },
                    3,
                ] {
                "Goal · Slide Tackle"
            } else {
                "Slide Tackle wins the ball"
            }
            .into();
            if matches!(self.scene.players[d].class.as_str(), "CD" | "RD" | "LD") {
                self.disable(d);
            }
            self.stage("possession", a, Some(d), target, self.outcome.clone());
            if extended {
                self.react(a, 1., None, None)?;
            }
        } else {
            self.success = false;
            self.native_failed = true;
            self.ball = Some(self.scene.players[d].id);
            self.ball_pos = displaced;
            self.outcome = "Slide Tackle failed".into();
            self.stage("possession", a, Some(d), displaced, self.outcome.clone());
        }
        Ok(())
    }
    /// reaction.local_modify_skill shares its exclusion mask across linked duels.
    pub(super) fn local_skill(
        &self,
        target: usize,
        other: usize,
        value: u32,
        mask: &mut BTreeSet<u32>,
    ) -> u32 {
        self.local_skill_at(target, point(&self.scene.players[other]), value, mask)
    }
    pub(super) fn local_skill_at(
        &self,
        target: usize,
        other_pos: [i32; 2],
        mut value: u32,
        mask: &mut BTreeSet<u32>,
    ) -> u32 {
        if value <= 1 {
            return value;
        }
        let p = &self.scene.players[target];
        let wall_pos = self.context.walls[1 - p.team as usize].first().copied();
        let mut damp = 0.;
        for d in &self.scene.players {
            if d.team == p.team
                || Some(d.id) == self.ball
                || point(d) == other_pos
                || wall_pos == Some(point(d))
                || mask.contains(&d.id)
            {
                continue;
            }
            let native = self.context.players.get(&d.id);
            let double = native.is_some_and(|d| d.is_presser);
            if native.is_some_and(|d| d.unavailable && !double) {
                continue;
            }
            if (d.x - p.x).abs().max((d.y - p.y).abs()) > 1 {
                continue;
            }
            // local_modify_skill explicitly calls pressing_damp_skill(v=0), so
            // only the specialist LD/RD component applies here.
            if !fullback_zone(d) {
                continue;
            }
            let mut penalty = self.scene.genius_factor;
            if !double {
                penalty +=
                    (crate::crossing::goalkeeper_skill_potential(&self.scene, d) / 2.).floor();
            }
            damp += penalty;
            mask.insert(d.id);
        }
        value = (value as f64 - damp).max(1.) as u32;
        value
    }
    /// Native attempt/counter gate before energy, statistics or RNG changes.
    pub(super) fn skill_budget(&self,a:usize,d:usize,ability:&str,counter_ability:Option<&str>,used:u32)->SkillBudget {
        let level=self.scene.players[a].abilities.get(ability).copied().unwrap_or(0) as u32;
        let counter_level=counter_ability.and_then(|key|self.scene.players[d].abilities.get(key)).copied().unwrap_or(0) as u32;
        let attempts=level.saturating_sub(used).saturating_sub(counter_level);
        let luck=self.context.players.get(&self.scene.players[d].id).map(|p|p.luck_bonus-p.weak_skill).unwrap_or(0);
        let gate=if luck== -1 {SkillGate::WeaknessSuccess}else if luck==2 {SkillGate::MotivationSkip}
            else if luck==1 {SkillGate::MotivationStop}else if luck!=0 {SkillGate::OtherLuckStop}
            else if attempts==0 {SkillGate::NoAttempts}else {SkillGate::Contest};
        SkillBudget{level,counter_level,used,attempts,luck,gate}
    }
    pub(super) fn skill_potentials(&self,a:usize,d:usize,mask:&mut BTreeSet<u32>)->[u32;2] {
        let v0=max_roll(crate::crossing::skill_potential(&self.scene,&self.scene.players[a]));
        let v1=max_roll(crate::crossing::goalkeeper_skill_potential(&self.scene,&self.scene.players[d]));
        [self.local_skill(a,d,v0,mask),self.local_skill(d,a,v1,mask)]
    }
    /// Returns native r (-1 skip, 0 fail, 2 success), consuming only available attempts.
    pub(super) fn skill(
        &mut self,
        a: usize,
        d: usize,
        ability: &str,
        counter_ability: Option<&str>,
        counter: Option<&mut u32>,
        mask: &mut BTreeSet<u32>,
    ) -> Result<i32> {
        let used = counter.as_ref().map(|v| **v).unwrap_or(0);
        let budget=self.skill_budget(a,d,ability,counter_ability,used);
        let attempts=budget.attempts;
        let mut counter = counter;
        if let Some(c) = counter.as_deref_mut() {
            *c += budget.counter_level;
        }
        let [v0,v1]=self.skill_potentials(a,d,mask);
        let luck=budget.luck;
        // This deduction is immediate, unlike the action's deferred energy list.
        self.scene.players[d].energy = (self.scene.players[d].energy - 2.).max(0.);
        let tile = point(&self.scene.players[d]);
        if budget.gate==SkillGate::WeaknessSuccess {
            crate::sporting_anger::weak(
                &mut self.context,
                self.scene.players[d].id,
                self.scene.players[d].energy,
            );
            self.stage(
                "skill",
                a,
                Some(d),
                tile,
                "Defender's weakness grants automatic success",
            );
            self.skill_result = 2;
            return Ok(2);
        }
        if budget.gate!=SkillGate::Contest {
            crate::sporting_anger::weak(
                &mut self.context,
                self.scene.players[d].id,
                self.scene.players[d].energy,
            );
            self.stage(
                "counter",
                a,
                Some(d),
                tile,
                if luck == 2 {
                    "Skill is skipped by the defender’s Motivation"
                } else if luck == 1 {
                    "The defender’s Motivation stops the skill"
                } else {
                    "No attempts remain after counter talents"
                },
            );
            self.skill_result = if luck == 2 { -1 } else { 0 };
            return Ok(self.skill_result);
        }
        let mut last_rolls = [0; 2];
        for attempt in 0..attempts {
            if let Some(c) = counter.as_deref_mut() {
                *c += 1;
            }
            let r = self.duel_rolls(a, d, [v0, v1], None, tile);
            last_rolls = r;
            let stage = self.stages.last_mut().unwrap();
            stage.kind = "skill".into();
            stage.detail = format!("Skill attempt {} of {}", attempt + 1, attempts);
            if r[0] >= r[1] {
                crate::sporting_anger::duel(
                    &mut self.context,
                    [self.scene.players[a].id, self.scene.players[d].id],
                    [v0, v1],
                    r,
                );
                crate::sporting_anger::weak(
                    &mut self.context,
                    self.scene.players[d].id,
                    self.scene.players[d].energy,
                );
                self.skill_result = 2;
                return Ok(2);
            }
        }
        crate::sporting_anger::duel(
            &mut self.context,
            [self.scene.players[a].id, self.scene.players[d].id],
            [v0, v1],
            last_rolls,
        );
        crate::sporting_anger::weak(
            &mut self.context,
            self.scene.players[d].id,
            self.scene.players[d].energy,
        );
        self.skill_result = 0;
        Ok(0)
    }
    pub(super) fn olympic(&mut self, a: usize) -> Result<()> {
        crate::action_progress::kick(&mut self.context, self.scene.players[a].team as usize, true)?;
        let from = point(&self.scene.players[a]);
        let goal = self.scene.target;
        let dx = if from[0] == 0 { 1 } else { -1 };
        let ys = if from[1] == 0 { [1, 2] } else { [5, 4] };
        let path = [[from[0] + dx, ys[0]], [from[0] + dx, ys[1]], goal];
        let mut counter = 0;
        let mut mask = BTreeSet::new();
        self.energy.insert(a, vec![9.]);
        for tile in path {
            let Some(d) = occupant(&self.scene, tile) else {
                continue;
            };
            if self.scene.players[d].team == self.scene.players[a].team {
                continue;
            }
            let r = self.skill(
                a,
                d,
                "skill_corner_maple",
                Some("skill_out_gk"),
                Some(&mut counter),
                &mut mask,
            )?;
            mask.insert(self.scene.players[d].id);
            if r <= 0 {
                self.save_score(d)?;
                self.save_stat(d)?;
                self.experience(a, "skill_corner_maple", 0)?;
                self.success = false;
                self.native_failed = true;
                self.ball = None;
                self.last_touch = self.scene.players[d].team;
                self.ball_pos = if tile == goal {
                    let near = [goal[0] + dx, 3];
                    let far = [goal[0] + dx * 2, 3];
                    let candidates = [
                        [near[0], 1],
                        [near[0], 5],
                        far,
                        [far[0], 2],
                        [far[0], 4],
                        [far[0], 1],
                        [far[0], 5],
                        [goal[0], 1],
                        [goal[0], 5],
                    ];
                    candidates[self.rng.integer(9, &mut self.raw) as usize]
                } else {
                    [tile[0] + dx, tile[1]]
                };
                self.outcome = if tile == goal {
                    "Goalkeeper deflects Olympic kick"
                } else {
                    "Defender blocks Olympic kick"
                }
                .into();
                self.stage("rebound", a, Some(d), self.ball_pos, self.outcome.clone());
                self.reset_ball_effects()?;
                return Ok(());
            }
        }
        self.experience(a, "skill_corner_maple", 2)?;
        self.score_goal(a)?;
        self.outcome = "Goal · Olympic kick".into();
        self.goal = true;
        self.ball = None;
        self.ball_pos = goal;
        self.stage("goal", a, None, goal, self.outcome.clone());
        Ok(())
    }
}
