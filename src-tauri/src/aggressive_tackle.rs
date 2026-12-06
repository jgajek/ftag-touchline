//! Installed action_hard_tackle. Unlike normal tackling, a failed non-foul
//! attempt still swaps the players. The explicit +20 Defence is applied after
//! rounding and does not use check_capture_mate's nationality bonus.
use super::*;
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/aggressive-tackle.json")).unwrap()
    })
}
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    let Some(owner) = s.players.iter().find(|p| p.id == s.ball) else {
        return Some("Choose the opposing ball carrier");
    };
    if a.team == owner.team
        || s.target != point(owner)
        || (a.x - owner.x).abs().max((a.y - owner.y).abs()) != 1
    {
        return Some("Aggressive Tackle needs the opposing ball carrier on an adjacent square");
    }
    if aerial::keeper_zone(a) {
        return Some("The goalkeeper cannot use Aggressive Tackle in the protected area");
    }
    None
}
pub(super) fn validate(s: &Scene, c: &discipline::Captured) -> Result<()> {
    let a = s.players.iter().find(|p| p.id == s.actor).unwrap();
    let n = c
        .players
        .get(&a.id)
        .ok_or("Missing Aggressive Tackle player context")?;
    if n.luck_bonus == 0 {
        return Err("Aggressive Tackle requires active Motivation".into());
    }
    if c.ball_hand || c.restarts[a.team as usize].free_kick || c.restarts[a.team as usize].corner {
        return Err("Aggressive Tackle is unavailable during this possession or restart".into());
    }
    if c.restarts[1 - a.team as usize]
        .support
        .as_ref()
        .is_some_and(|s| s.help.is_some())
    {
        return Err(
            "Aggressive Tackle is unavailable while the opponent has an active supporting pass"
                .into(),
        );
    }
    Ok(())
}
impl Run {
    pub(super) fn aggressive_tackle(&mut self, a: usize) -> Result<()> {
        let d = self
            .scene
            .players
            .iter()
            .position(|p| p.id == self.scene.ball)
            .unwrap();
        let from = point(&self.scene.players[a]);
        let to = point(&self.scene.players[d]);
        let energy = rules()["action_energy"][if from[0] != to[0] && from[1] != to[1] {
            "d1"
        } else {
            "d0"
        }]
        .as_f64()
        .unwrap();
        self.energy.entry(a).or_default().push(energy);
        let attack = (crate::native_math::round((self.effective(a, 2) / 100.) as f32 * 100.)
            + rules()["action"]["v0"].as_f64().unwrap() as f32)
            .max(1.) as u32;
        let rolls = self.duel(a, d, [attack, self.potential(d, 3, 1.)], None, to);
        if rolls[0] >= rolls[1] {
            self.experience(a, "action_hard_tackle", 2)?;
            self.experience(d, "action_hard_tackle", 0)?;
            self.score_success(a, 1.)?;
            self.tackle_stat(a)?;
            self.set_ball_effects(a)?;
            set_pos(&mut self.scene, a, to);
            set_pos(&mut self.scene, d, from);
            self.ball = Some(self.scene.players[a].id);
            self.ball_pos = to;
            self.last_touch = self.scene.players[a].team;
            self.outcome = "Aggressive Tackle won".into();
            self.flush_experience(None)?;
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
                crate::action_progress::goal(&mut self.context, self.scene.players[a].id, false)?;
                self.goal = true;
                self.scored_by = Some(self.scene.players[a].id);
                self.outcome = "Goal from Aggressive Tackle".into();
            }
        } else {
            let foul = self.contact(a, d, "action_hard_tackle", false, None)?;
            self.experience(a, "action_hard_tackle", 0)?;
            self.experience(d, "action_hard_tackle", 2)?;
            self.flush_experience(None)?;
            if !foul {
                self.success = false;
                self.native_failed = true;
                set_pos(&mut self.scene, a, to);
                set_pos(&mut self.scene, d, from);
                self.ball_pos = from;
                self.outcome = "Aggressive Tackle failed".into();
                self.stage(
                    "tackle-swap",
                    a,
                    Some(d),
                    to,
                    "The failed challenge still exchanges positions; the opponent keeps the ball",
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn anger(c: &mut discipline::Captured, id: u32) {
        let n = c.players.get_mut(&id).unwrap();
        n.luck_bonus = 1;
        n.native_patches
            .as_mut()
            .unwrap()
            .push(crate::match_attributes::Patch {
                id: "luck".into(),
                action_age: Some(3),
                luck_delta: 1,
                modeled: true,
                ..Default::default()
            });
    }
    fn fixture() -> (Scene, discipline::Captured, Snapshot) {
        let (mut s, mut c, mut r) = crate::turn_patches::tests::fixture();
        s.action = "hard_tackle".into();
        s.players[0].class = "M".into();
        c.restarts[0].turns_remaining = 3.;
        c.restarts[1].ball_slot = 0;
        for p in &mut s.players {
            p.energy = 100.;
            c.players.get_mut(&p.id).unwrap().energy = 100.;
        }
        anger(&mut c, 1);
        r.balanced = false;
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        (s, c, r)
    }
    #[test]
    fn winning_challenge_uses_rounded_defence_plus_twenty_and_only_attacker_energy() {
        for diagonal in [false, true] {
            let (mut s, mut c, r) = fixture();
            if !diagonal {
                set_pos(&mut s, 1, [5, 0]);
                s.target = [5, 0];
                c.ball_position = [5, 0];
            }
            c.players.get_mut(&1).unwrap().capture_bonus = 999.;
            let original = serde_json::to_value((&s, &c, &r)).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            let duel = f.stages.iter().find(|s| s.kind == "duel").unwrap();
            assert_eq!(duel.potentials, Some([50, 40]));
            assert_eq!(duel.rolls, Some([1, 1]));
            assert_eq!(f.ball_owner, Some(1));
            assert_eq!(f.outcome, "Aggressive Tackle won");
            assert_eq!(point(&f.players[0]), s.target);
            assert_eq!(point(&f.players[1]), [4, 0]);
            assert_eq!(f.players[0].energy, if diagonal { 92. } else { 90. });
            assert_eq!(f.players[1].energy, 100.);
            assert_eq!(f.raw.len(), 2);
            assert!(f.campaign_raw.is_empty());
            assert_eq!(f.contact_context.restarts[0].turns_remaining, 2.);
            assert!(!f.contact_context.players[&1].unavailable);
            assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
        }
    }
    #[test]
    fn failed_non_foul_challenge_swaps_positions_retains_opponent_ball_and_aerial_state() {
        let (mut s, mut c, mut r) = fixture();
        c.game.tutorial_foul = -1;
        c.ball_head = true;
        s.players[1].attributes[3] = 100.;
        r.generator.words[1] = u32::MAX;
        let f = forecast(&s, &r, &c).unwrap();
        let duel = f.stages.iter().find(|s| s.kind == "duel").unwrap();
        assert!(duel.rolls.unwrap()[0] < duel.rolls.unwrap()[1]);
        assert_eq!(f.outcome, "Aggressive Tackle failed");
        assert_eq!(f.ball_owner, Some(101));
        assert_eq!(f.ball_position, [4, 0]);
        assert_eq!(point(&f.players[0]), [5, 1]);
        assert_eq!(point(&f.players[1]), [4, 0]);
        assert!(f.contact_context.ball_head);
        assert!(!f.contact_context.players[&1].unavailable);
        assert_eq!(f.players[1].energy, 100.);
        assert_eq!(f.raw.len(), 2);
        assert!(f.campaign_raw.is_empty());
    }
    #[test]
    fn a_foul_on_failure_takes_the_contact_restart_path_without_the_failed_swap() {
        let (mut s, mut c, mut r) = fixture();
        c.game.force_foul = true;
        c.game.injuries_enabled = false;
        s.players[1].attributes[3] = 100.;
        r.generator.words[1] = u32::MAX;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f
            .stages
            .iter()
            .any(|s| s.contact.as_ref().is_some_and(|c| c.foul)));
        assert!(!f.stages.iter().any(|s| s.kind == "tackle-swap"));
        assert_eq!(point(&f.players[0]), [4, 0]);
        assert_eq!(point(&f.players[1]), [5, 1]);
        assert_eq!(f.outcome, "Free kick");
    }
    #[test]
    fn native_enable_checks_require_anger_and_reject_keeper_hand_restarts_and_support() {
        let (s, c, r) = fixture();
        for kind in 0..6 {
            let mut s = s.clone();
            let mut c = c.clone();
            match kind {
                0 => c.players.get_mut(&1).unwrap().luck_bonus = 0,
                1 => c.ball_hand = true,
                2 => c.restarts[0].corner = true,
                3 => c.restarts[0].free_kick = true,
                4 => {
                    s.players[0].goalkeeper = Some(true);
                    set_pos(&mut s, 0, [1, 3]);
                    set_pos(&mut s, 1, [2, 3]);
                    s.target = [2, 3];
                }
                _ => {
                    c.restarts[1].support = Some(crate::possession_support::Support {
                        help: Some(crate::possession_support::Help {
                            source: 101,
                            target: 101,
                            p0: [5, 1],
                            p1: [6, 1],
                        }),
                        block_view: vec![],
                    })
                }
            }
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
    #[test]
    fn zero_condition_defence_is_rounded_before_the_flat_bonus_without_early_minimum_clamp() {
        let (mut s, c, r) = fixture();
        s.players[0].energy = 0.;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(
            f.stages
                .iter()
                .find(|s| s.kind == "duel")
                .unwrap()
                .potentials
                .unwrap()[0],
            20
        );
    }

    #[test]
    fn native_rosters_keep_tackle_xp_statistics_and_the_special_no_goal_rating_bonus() {
        for goal in [false, true] {
            let (mut c, mut s) =
                crate::movement::tests::skill_progress_fixture("skill_roll_up", 1.);
            s.action = "hard_tackle".into();
            s.actor = 2;
            s.ball = 102;
            let from = if goal { [10, 3] } else { [4, 2] };
            let target = if goal { [11, 3] } else { [5, 2] };
            let a = s.players.iter().position(|p| p.id == 2).unwrap();
            let d = s.players.iter().position(|p| p.id == 102).unwrap();
            set_pos(&mut s, a, from);
            set_pos(&mut s, d, target);
            if goal {
                let g = s.players.iter().position(|p| p.id == 101).unwrap();
                set_pos(&mut s, g, [10, 2]);
            }
            s.target = target;
            {
                let own = c.restarts[0].roster.as_mut().unwrap();
                let len = own
                    .active
                    .iter()
                    .find(|m| m.field_id == 2)
                    .unwrap()
                    .class_exp
                    .len();
                own.players[1]
                    .put("class_exp", crate::roster::Value::Vector(vec![0.; len]))
                    .unwrap();
            }
            for (side, id, at) in [(0, 2, [5., 3.]), (1, 102, [6., 3.])] {
                c.restarts[side]
                    .roster
                    .as_mut()
                    .unwrap()
                    .active
                    .iter_mut()
                    .find(|m| m.field_id == id)
                    .unwrap()
                    .runtime
                    .as_mut()
                    .unwrap()
                    .values
                    .put("turn_p0", crate::roster::Value::Vector(at.to_vec()))
                    .unwrap();
            }
            c.ball_position = target;
            c.restarts[0].ball_slot = -1;
            c.restarts[1].ball_slot = 1;
            c.restarts[0].turns_remaining = 3.;
            c.restarts[1].turns_remaining = 0.;
            for p in &mut s.players {
                p.energy = 100.;
                c.players.get_mut(&p.id).unwrap().energy = 100.;
            }
            anger(&mut c, 2);
            let mut r: Snapshot =
                serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json"))
                    .unwrap();
            r.balanced = false;
            r.generator.words.fill(0);
            r.generator.cursor = 0;
            let before = c.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .active
                .iter()
                .find(|p| p.field_id == 2)
                .unwrap()
                .class_exp
                .iter()
                .sum::<f32>();
            let f = forecast(&s, &r, &c).unwrap();
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            let player = own.active.iter().find(|p| p.field_id == 2).unwrap();
            assert_eq!(
                player.success_count, 1.,
                "tackle rating, without an additional goal rating"
            );
            let stored = match own.players[1].member("class_exp2") {
                Some(crate::roster::Value::Vector(v)) => v.iter().sum::<f32>(),
                _ => 0.,
            };
            assert_eq!(player.class_exp.iter().sum::<f32>() + stored - before, 5.);
            assert_eq!(
                own.statistics.as_ref().unwrap().players[1]
                    .member("capture")
                    .unwrap()
                    .number()
                    .unwrap(),
                1.
            );
            assert_eq!(own.score, if goal { 1. } else { 0. });
            assert_eq!(
                other
                    .active
                    .iter()
                    .find(|p| p.field_id == 101)
                    .unwrap()
                    .success_count,
                if goal { -1. } else { 0. }
            );
            if goal {
                assert_eq!(
                    own.statistics.as_ref().unwrap().players[1]
                        .member("goal")
                        .unwrap()
                        .number()
                        .unwrap(),
                    1.
                );
            }
        }
    }
}
