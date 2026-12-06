//! Native action_pass.skill_far_pass and action_pass_forward.skill_pass_forward.
use super::*;
#[cfg(test)]
mod tests {
    use super::super::tests::{context, known_turn, player, snapshot};
    use super::*;
    fn long() -> Scene {
        let mut a = player(1, 0, 2, 3, "M", 1., 1.);
        a.abilities.insert("skill_far_pass".into(), 2);
        Scene {
            players: vec![
                a,
                player(2, 0, 7, 3, "M", 1., 1.),
                player(3, 1, 4, 3, "CD", 1., 1.),
                player(4, 1, 6, 3, "D", 1., 1.),
                player(5, 1, 10, 5, "D", 1., 1.),
            ],
            actor: 1,
            ball: 1,
            target: [7, 3],
            action: "longpass".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        }
    }
    #[test]
    fn native_pass_progress_distinguishes_uncontested_win_interception_and_offside() {
        use crate::roster::Value;
        for kind in ["free", "win", "intercept", "offside"] {
            let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_far_pass", 2.);
            s.actor = 2;
            s.ball = 2;
            s.action = "longpass".into();
            s.target = [7, 3];
            for (id, at) in [
                (2, [2, 3]),
                (1, [7, 3]),
                (103, if kind == "free" { [5, 2] } else { [4, 3] }),
                (102, if kind == "offside" { [1, 2] } else { [9, 3] }),
            ] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            c.ball_position = [2, 3];
            if kind == "intercept" {
                s.players
                    .iter_mut()
                    .find(|p| p.id == 103)
                    .unwrap()
                    .abilities
                    .insert("skill_intercept".into(), 2);
            }
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &snapshot(0), &c).unwrap();
            let actor = &f.contact_context.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .active[1];
            let defender = f.contact_context.restarts[1]
                .roster
                .as_ref()
                .unwrap()
                .active
                .iter()
                .find(|m| m.manage_id == 1)
                .unwrap();
            assert_eq!(
                actor.class_exp[6],
                match kind {
                    "free" => 1.,
                    "win" => 5.,
                    _ => 2.,
                },
                "{kind}"
            );
            assert_eq!(
                defender.class_exp[6],
                match kind {
                    "free" => 0.,
                    "intercept" => 5.,
                    _ => 2.,
                },
                "{kind}"
            );
            assert_eq!(
                actor.success_count,
                if matches!(kind, "free" | "win") {
                    1.
                } else {
                    0.
                },
                "{kind}"
            );
            assert_eq!(
                defender.success_count,
                if kind == "intercept" { 1. } else { 0. },
                "{kind}"
            );
            assert!(actor
                .runtime
                .as_ref()
                .unwrap()
                .values
                .member("learning")
                .is_none());
            let counters = f.contact_context.restarts[1]
                .field_counters
                .as_ref()
                .unwrap();
            assert_eq!(
                counters.required("capture_count").unwrap(),
                &Value::Number(0.)
            );
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
        }
    }
    #[test]
    fn native_layoff_progress_rewards_protect_but_not_an_ordinary_interception_score() {
        for blocked in [false, true] {
            let (mut c, mut s) =
                super::super::tests::skill_progress_fixture("skill_pass_forward", 1.);
            s.actor = 2;
            s.ball = 2;
            s.action = "layoff".into();
            s.target = [6, 3];
            s.receiver = Some(1);
            for (id, at) in [(2, [3, 3]), (1, [6, 2]), (103, [4, 3]), (102, [9, 3])] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            c.ball_position = [3, 3];
            if blocked {
                c.players.get_mut(&103).unwrap().luck_bonus = 1;
            }
            let f = forecast(&s, &snapshot(0), &c).unwrap();
            let actor = &f.contact_context.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .active[1];
            let defender = f.contact_context.restarts[1]
                .roster
                .as_ref()
                .unwrap()
                .active
                .iter()
                .find(|m| m.manage_id == 1)
                .unwrap();
            assert_eq!(actor.class_exp[6], if blocked { 2. } else { 5. });
            assert_eq!(defender.class_exp[6], if blocked { 5. } else { 2. });
            assert_eq!(actor.success_count, if blocked { 0. } else { 1. });
            assert_eq!(defender.success_count, 0.);
            assert_eq!(point(f.players.iter().find(|p| p.id == 1).unwrap()), [6, 3]);
        }
    }
    #[test]
    fn long_pass_rank_and_counter_budget_carries_across_defenders_and_retries() {
        // Native check_skill subtracts the running counter, adds the current
        // defensive talent, then increments the same counter for each retry.
        // Expected owner and RNG counts below are source-derived fixed cases.
        for (rank, first_counter, second_counter, retry, owner, draws) in [
            (1, 0, 0, false, 4, 2),
            (1, 1, 0, false, 3, 0),
            (2, 0, 0, false, 2, 4),
            (2, 1, 0, false, 4, 2),
            (2, 0, 1, false, 4, 2),
            (2, 2, 0, false, 3, 0),
            (3, 0, 0, false, 2, 4),
            (3, 1, 0, false, 2, 4),
            (3, 0, 1, false, 2, 4),
            (3, 1, 1, false, 4, 2),
            (3, 2, 0, false, 4, 2),
            (3, 0, 2, false, 4, 2),
            (3, 3, 0, false, 3, 0),
            (2, 0, 0, true, 4, 4),
            (3, 0, 0, true, 2, 6),
            (3, 1, 0, true, 4, 4),
        ] {
            for mirror in [false, true] {
                let mut s = long();
                s.players[0].abilities.insert("skill_far_pass".into(), rank);
                s.players[2]
                    .abilities
                    .insert("skill_intercept".into(), first_counter);
                s.players[3]
                    .abilities
                    .insert("skill_intercept".into(), second_counter);
                s.players[3].class = "DF".into();
                if mirror {
                    for p in &mut s.players {
                        p.team = 1 - p.team;
                        p.x = 11 - p.x;
                        p.y = 6 - p.y;
                    }
                    s.target = [4, 3];
                }
                let mut r = snapshot(0);
                if retry {
                    r.generator.words[1] = u32::MAX;
                }
                let mut c = context(&s, &r);
                c.game.tutorial_offside = -1;
                let original = serde_json::to_value((&s, &c, &r)).unwrap();
                let f = forecast(&s, &r, &c).unwrap();
                assert_eq!(
                    f.ball_owner,
                    Some(owner),
                    "rank={rank}, counters={first_counter}/{second_counter}, retry={retry}"
                );
                assert_eq!(f.raw.len(), draws);
                assert_eq!(f.success, owner == 2);
                assert_eq!(f.players[0].energy, 89.);
                assert_eq!(f.players[2].energy, 98.);
                assert_eq!(f.players[3].energy, if owner == 3 { 100. } else { 98. });
                assert_eq!(f.unavailable.contains(&3), owner != 3);
                assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
            }
        }
    }
    #[test]
    fn long_pass_links_budget_across_interceptors_and_disables_beaten_defenders() {
        let mut s = long();
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.raw.len(), 4);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.players[0].energy, 89.);
        assert!(f.unavailable.contains(&3));
        s.players[2].abilities.insert("skill_intercept".into(), 1);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.ball_owner, Some(4));
        assert_eq!(f.ball_position, [6, 3]);
    }
    #[test]
    fn long_pass_cancels_receivers_view_before_possession_stage_without_extra_draws() {
        let s = long();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        let baseline = forecast(&s, &r, &c).unwrap();
        c.restarts[0].support = Some(crate::possession_support::Support {
            help: Some(crate::possession_support::Help {
                source: 1,
                target: 2,
                p0: [7, 3],
                p1: [8, 2],
            }),
            block_view: vec![crate::possession_support::View {
                source: 2,
                target: 4,
                p0: [7, 3],
                p1: [6, 3],
                ball: [7, 3],
            }],
        });
        c.players.get_mut(&4).unwrap().native_patches =
            Some(vec![crate::match_attributes::Patch {
                id: "block_view".into(),
                source: Some(2),
                boost_param: -0.5,
                modeled: true,
                ..Default::default()
            }]);
        let original = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw, baseline.raw);
        assert_eq!(f.ball_owner, Some(2));
        let support = f.contact_context.restarts[0].support.as_ref().unwrap();
        assert!(support.help.is_none());
        assert!(support.block_view.is_empty());
        assert!(f.contact_context.players[&4]
            .native_patches
            .as_ref()
            .unwrap()
            .is_empty());
        let effect = f
            .stages
            .iter()
            .position(|e| e.detail == "Goalkeeper-view effect ends")
            .unwrap();
        let receive = f
            .stages
            .iter()
            .position(|e| e.detail == "Long Pass received")
            .unwrap();
        assert!(effect < receive);
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
    }
    #[test]
    fn long_pass_offside_is_checked_at_delivery_after_the_interception_sequence() {
        let mut s = long();
        s.players.retain(|p| p.id <= 2 || p.id == 4);
        s.players[2].x = 6;
        s.players[2].y = 2;
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.players.get_mut(&2).unwrap().start_position = Some([5, 2]);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Offside · free kick");
        assert!(f.raw.is_empty());
        assert_eq!(f.ball_owner, None);
        assert_eq!(point(&f.players[1]), [5, 2]);
        assert!(f.contact_context.restarts[1].free_kick);
        c.game.duration = 43.;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Half ends after offside");
        c.game.tutorial_offside = -1;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.ball_owner, Some(2));
    }
    #[test]
    fn offside_after_a_won_interception_disables_actor_without_granting_the_pass_bonus() {
        let mut s = long();
        s.players.retain(|p| p.id <= 2 || p.id == 4);
        let r = snapshot(0);
        let mut c = context(&s, &r);
        known_turn(&mut c, 2.);
        c.players.get_mut(&2).unwrap().start_position = Some([5, 2]);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Offside · free kick");
        assert_eq!(f.raw.len(), 2);
        assert!(f.unavailable.contains(&1));
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
        let t = f.contact_context.turn_state.unwrap();
        assert_eq!(t.extra_points, [0, 0]);
        assert_eq!(t.skip, [false, false]);
        assert_eq!(c.restarts[0].turns_remaining, 2.);
    }
    fn layoff() -> Scene {
        let mut a = player(1, 0, 3, 3, "M", 1., 1.);
        a.abilities.insert("skill_pass_forward".into(), 1);
        Scene {
            players: vec![
                a,
                player(2, 0, 6, 2, "M", 1., 1.),
                player(3, 1, 4, 3, "D", 1., 1.),
                player(4, 1, 10, 5, "D", 1., 1.),
            ],
            actor: 1,
            ball: 1,
            target: [6, 3],
            action: "layoff".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: Some(2),
        }
    }
    #[test]
    fn kickoff_blocks_learned_passes_without_consuming_rng_on_either_side() {
        for make in [long as fn() -> Scene, layoff as fn() -> Scene] {
            for mirror in [false, true] {
                let mut s = make();
                if mirror {
                    for p in &mut s.players { p.team = 1-p.team;p.x = 11-p.x;p.y = 6-p.y; }
                    s.target = [11-s.target[0], 6-s.target[1]];
                }
                let r = snapshot(0);let mut c = context(&s, &r);
                known_turn(&mut c, 3.);
                let team = usize::from(mirror);c.restarts[team].first_move = true;c.turn_state.as_mut().unwrap().ball_age = 0;
                assert!(crate::play_calculator::calculate(&s).unwrap().legal);
                let before = serde_json::to_value((&s, &c, &r)).unwrap();
                let error = forecast(&s, &r, &c).err().expect("kickoff must reject a learned pass");
                assert!(error.contains("kickoff"), "{error}");
                assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
                c.restarts[team].first_move = false;
                assert!(forecast(&s, &r, &c).err().unwrap().contains("kickoff"), "the rest of the kickoff turn is still protected");
                c.turn_state.as_mut().unwrap().ball_age = 1;
                forecast(&s, &r, &c).expect("the same learned pass is legal after the kickoff turn");
            }
        }
    }
    #[test]
    fn layoff_shares_retry_budget_but_interception_talent_only_counters_long_pass() {
        // The installed talent table maps Interception's p1 to fps, not pfw.
        for (rank, retry, owner, draws) in [
            (1, false, 4, 2),
            (2, false, 2, 4),
            (3, false, 2, 4),
            (2, true, 4, 4),
            (3, true, 2, 6),
        ] {
            let mut s = layoff();
            s.players[0]
                .abilities
                .insert("skill_pass_forward".into(), rank);
            s.players[2].class = "DF".into();
            s.players[3].class = "DF".into();
            s.players[3].x = 5;
            s.players[3].y = 3;
            let mut r = snapshot(0);
            if retry {
                r.generator.words[1] = u32::MAX;
            }
            let mut c = context(&s, &r);
            c.game.tutorial_offside = -1;
            let baseline = forecast(&s, &r, &c).unwrap();
            for p in &mut s.players[2..] {
                p.abilities.insert("skill_intercept".into(), 3);
            }
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.ball_owner, Some(owner));
            assert_eq!(f.raw.len(), draws);
            assert_eq!(f.success, owner == 2);
            assert_eq!(f.raw, baseline.raw);
            assert_eq!(
                serde_json::to_value(&f.snapshot).unwrap(),
                serde_json::to_value(&baseline.snapshot).unwrap()
            );
            assert_eq!(f.players[0].energy, 92.);
            assert_eq!(f.players[1].energy, 95.);
            assert_eq!(point(&f.players[1]), [6, 3]);
            assert_eq!(f.players[2].energy, 98.);
            assert_eq!(f.players[3].energy, 98.);
        }
    }
    #[test]
    fn layoff_moves_selected_receiver_even_when_intercepted_and_charges_movement() {
        let s = layoff();
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(point(&f.players[1]), [6, 3]);
        assert_eq!(f.players[0].energy, 92.);
        assert_eq!(f.players[1].energy, 95.);
        let mut c = c;
        c.players.get_mut(&3).unwrap().luck_bonus = 1;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 0);
        assert_eq!(f.ball_owner, Some(3));
        assert_eq!(point(&f.players[1]), [6, 3]);
        assert_eq!(f.players[1].energy, 95.);
    }
    #[test]
    fn layoff_requires_explicit_receiver_and_checks_cd_after_the_receive() {
        let mut s = layoff();
        s.receiver = None;
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
        s.receiver = Some(2);
        s.players[0].x = 4;
        s.players[1].x = 7;
        s.players[2].x = 5;
        s.players[2].class = "CD".into();
        s.players[3].x = 9;
        s.players[3].y = 3;
        s.players[3].class = "CD".into();
        s.target = [8, 3];
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Centre back wins the ball");
        assert_eq!(f.ball_owner, Some(4));
        assert!(f.unavailable.contains(&3));
        assert_eq!(point(&f.players[1]), [9, 3]);
    }

    #[test]
    fn layoff_cannot_land_on_the_designated_wall_but_adjacent_destinations_remain_legal() {
        let mut s = layoff();
        s.players[2].wall = true;
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.walls[1] = vec![s.target];
        c.wall_members[1] = vec![discipline::WallMember {
            player: 3,
            position: s.target,
        }];
        c.players.get_mut(&3).unwrap().wall = true;
        let before = serde_json::to_value((&s, &r, &c)).unwrap();
        assert!(
            crate::play_calculator::calculate(&s).unwrap().legal,
            "Independent geometry cannot know the captured wall"
        );
        let error = forecast(&s, &r, &c)
            .err()
            .expect("Native wall target must be rejected");
        assert!(error.contains("defending wall square"));
        assert_eq!(
            serde_json::to_value((&s, &r, &c)).unwrap(),
            before,
            "Rejection must not consume RNG or move the receiver"
        );
        s.target = [5, 2];
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(point(f.players.iter().find(|p| p.id == 2).unwrap()), [5, 2]);
    }
}
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    if s.action == "longpass" {
        if a.abilities.get("skill_far_pass").copied().unwrap_or(0) == 0 {
            return Some("This player has not learned Long Pass");
        }
        let d = (s.target[0] - a.x).abs().max((s.target[1] - a.y).abs());
        if !(4..=5).contains(&d) {
            return Some("Long Pass requires a teammate four or five tiles away");
        }
        if !occupant(s, s.target)
            .is_some_and(|i| s.players[i].team == a.team && !aerial::keeper_zone(&s.players[i]))
        {
            return Some("Choose a teammate outside the goalkeeper's protected area");
        }
    } else {
        if a.abilities.get("skill_pass_forward").copied().unwrap_or(0) == 0 {
            return Some("This player has not learned Layoff Pass");
        }
        let Some(receiver) = s.receiver.and_then(|id| {
            s.players
                .iter()
                .find(|p| p.id == id && p.team == a.team && p.id != a.id && !p.wall)
        }) else {
            return Some("Choose the Layoff Pass receiver");
        };
        if (receiver.x - a.x).abs().max((receiver.y - a.y).abs()) > 3 {
            return Some("The receiver must be within three tiles of the passer");
        }
        if (receiver.x - s.target[0])
            .abs()
            .max((receiver.y - s.target[1]).abs())
            != 1
            || occupant(s, s.target).is_some()
        {
            return Some("Choose an empty destination adjacent to the receiver");
        }
        if (s.target[0] == 0 || s.target[0] == 11)
            && s.target != [if a.team == 0 { 11 } else { 0 }, 3]
        {
            return Some("The receiver cannot move outside the playable field");
        }
    }
    None
}
impl Run {
    pub(super) fn pass_skill(&mut self, a: usize) -> Result<()> {
        let layoff = self.scene.action == "layoff";
        let receiver = if layoff {
            self.scene
                .players
                .iter()
                .position(|p| Some(p.id) == self.scene.receiver)
                .unwrap()
        } else {
            occupant(&self.scene, self.scene.target).unwrap()
        };
        let dest = self.scene.target;
        let origin = point(&self.scene.players[receiver]);
        self.energy.insert(a, vec![if layoff { 8. } else { 11. }]);
        if layoff {
            let dx = (origin[0] - dest[0]).abs();
            let dy = (origin[1] - dest[1]).abs();
            self.energy.insert(
                receiver,
                vec![(dx - dy).abs() as f64 + 2. * dx.min(dy) as f64 + 4.],
            );
        }
        let offside = self.pass_offside(a, receiver);
        let ability = if layoff {
            "skill_pass_forward"
        } else {
            "skill_far_pass"
        };
        let counter_ability = if layoff {
            None
        } else {
            Some("skill_intercept")
        };
        let mut attack_count = 0;
        let mut counter = 0;
        let mut mask = BTreeSet::from([self.scene.players[receiver].id]);
        for tile in trace(point(&self.scene.players[a]), dest) {
            if let Some(d) = occupant(&self.scene, tile)
                .filter(|&d| self.scene.players[d].team != self.scene.players[a].team)
            {
                attack_count += 1;
                let r = self.skill(
                    a,
                    d,
                    ability,
                    counter_ability,
                    Some(&mut counter),
                    &mut mask,
                )?;
                self.experience(d, "protect", u8::from(r <= 0))?;
                if r <= 0 {
                    self.experience(a, ability, 0)?;
                    if layoff {
                        self.save_score(d)?;
                    } else {
                        self.score_success(
                            d,
                            crate::action_progress::long_pass_score("intercept"),
                        )?;
                    }
                    self.flush_experience(None)?;
                    self.set_ball_effects(d)?;
                    self.success = false;
                    self.native_failed = true;
                    self.ball = Some(self.scene.players[d].id);
                    self.ball_pos = tile;
                    self.last_touch = self.scene.players[d].team;
                    self.outcome = "Skill pass intercepted".into();
                    if layoff {
                        set_pos(&mut self.scene, receiver, dest);
                        if dest
                            == [
                                if self.scene.players[a].team == 0 {
                                    11
                                } else {
                                    0
                                },
                                3,
                            ]
                        {
                            set_pos(&mut self.scene, receiver, origin);
                        }
                    }
                    self.stage("possession", a, Some(d), tile, self.outcome.clone());
                    self.wall_run(a)?;
                    return Ok(());
                }
                if matches!(self.scene.players[d].class.as_str(), "CD" | "LD" | "RD") {
                    self.disable(d);
                }
            }
            if let Some(r) =
                self.wall_skill(a, tile, ability, counter_ability, &mut counter, &mut mask)?
            {
                attack_count += 1;
                if r <= 0 {
                    self.experience(a, ability, 0)?;
                    self.wall_bounce(a)?;
                    self.flush_experience(None)?;
                    if layoff {
                        set_pos(&mut self.scene, receiver, dest);
                        if dest
                            == [
                                if self.scene.players[a].team == 0 {
                                    11
                                } else {
                                    0
                                },
                                3,
                            ]
                        {
                            set_pos(&mut self.scene, receiver, origin);
                        }
                    }
                    if let Some(d) = occupant(&self.scene, self.ball_pos).filter(|&d| {
                        self.scene.players[d].team == self.scene.players[a].team
                            && self.pass_offside(a, d)
                    }) {
                        self.execute_pass_offside(a, d, self.ball_pos)?;
                    } else {
                        self.wall_run(a)?;
                    }
                    return Ok(());
                }
            }
        }
        if layoff {
            set_pos(&mut self.scene, receiver, dest);
        }
        if offside {
            self.experience(a, ability, 0)?;
            self.flush_experience(None)?;
            self.execute_pass_offside(a, receiver, dest)?;
            return Ok(());
        }
        self.ball = Some(self.scene.players[receiver].id);
        self.set_ball_effects_hand(receiver, false)?;
        self.ball_pos = dest;
        self.last_touch = self.scene.players[a].team;
        self.experience(a, ability, if attack_count > 0 { 2 } else { 1 })?;
        self.flush_experience(None)?;
        self.score_success(
            a,
            if layoff {
                1.
            } else {
                crate::action_progress::long_pass_score("kick")
            },
        )?;
        self.outcome = if layoff {
            "Layoff Pass received"
        } else {
            "Long Pass received"
        }
        .into();
        self.stage("possession", a, Some(receiver), dest, self.outcome.clone());
        self.wall_run(a)?;
        if layoff {
            self.react(receiver, 1., None, None)?;
        }
        Ok(())
    }
    fn pass_offside(&self, a: usize, receiver: usize) -> bool {
        crate::possession::pass_offside(&self.scene, &self.context, a, receiver)
    }
    pub(super) fn execute_pass_offside(
        &mut self,
        a: usize,
        receiver: usize,
        ball: [i32; 2],
    ) -> Result<()> {
        self.offside = true;
        self.native_failed = true;
        self.stop_reaction = true;
        self.success = false;
        let team = self.scene.players[a].team;
        let change = crate::possession::execute_offside(
            &mut self.scene,
            &mut self.context,
            &mut self.rng,
            &mut self.raw,
            receiver,
            ball,
            team,
        )?;
        self.outcome = if change.ended {
            "Half ends after offside"
        } else {
            "Offside · free kick"
        }
        .into();
        for e in change.effects {
            let tile = point(&self.scene.players[e.player]);
            self.stage("action-effect", e.player, e.target, tile, e.detail);
        }
        if change.reset_ball {
            self.pending_free_kick = Some(1 - self.scene.players[receiver].team);
            self.ball = None;
            self.ball_pos = ball;
        }
        for (i, tile) in change.moves {
            self.stage(
                "offside-move",
                i,
                None,
                tile,
                "Player repositions after offside",
            );
        }
        self.stage("offside", a, Some(receiver), ball, self.outcome.clone());
        Ok(())
    }
}
