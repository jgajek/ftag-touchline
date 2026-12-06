//! Installed action_control and explicit action_pressing. Completion remains
//! in the shared action pipeline, including patches, points, clock and energy.
use super::*;
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/support-actions.json")).unwrap())
}
pub(super) fn energy(title: &str) -> f64 {
    rules()["energy"][title]["d0"].as_f64().unwrap()
}
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    if s.action == "end_turn" {
        return None;
    }
    if s.action == "hold" {
        if s.ball != a.id {
            Some("Only the ball carrier can hold the ball")
        } else if point(a) != s.target {
            Some("Select the ball carrier's current square to hold the ball")
        } else if aerial::keeper_zone(a) {
            Some("The goalkeeper cannot hold the ball in the protected area")
        } else {
            None
        }
    } else {
        let owner = s.players.iter().find(|p| p.id == s.ball)?;
        if owner.team == a.team {
            Some("Press the opposing ball carrier")
        } else if s.target != point(owner) || (a.x - owner.x).abs().max((a.y - owner.y).abs()) != 1
        {
            Some("Pressing requires the opposing ball carrier on an adjacent square")
        } else {
            None
        }
    }
}
impl Run {
    pub(super) fn hold(&mut self, a: usize) -> Result<()> {
        let id = self.scene.players[a].id;
        let team = self.scene.players[a].team;
        let strong = self.context.players[&id].enhanced_control;
        self.disable(a);
        self.experience(a, "action_control", 1)?;
        let effect = &rules()["control"][if strong { "effect_plus" } else { "effect" }];
        let v = effect["v0"].as_f64().unwrap() as f32 / 100.;
        let skill = effect["skill"].as_f64().unwrap_or(0.) as f32 * self.scene.genius_factor as f32;
        let n = self.context.players.get_mut(&id).unwrap();
        let mut patches = n
            .native_patches
            .clone()
            .ok_or("Holding requires the captured native patch state")?;
        patches.push(crate::match_attributes::Patch {
            id: if strong { "strong_control" } else { "control" }.into(),
            turn_age: Some(1),
            attribute_delta: [0., 0., 0., v as f64 * 100.],
            initial_skill_delta: skill as f64,
            passive_skill_delta: skill as f64,
            modeled: true,
            ..Default::default()
        });
        crate::turn_patches::replace(
            &mut self.scene.players[a],
            n,
            patches,
            self.scene.genius_factor,
        )?;
        crate::turn_patches::refresh_player(
            &mut self.scene.players[a],
            n,
            &self.scene.weather,
            self.ball,
            team,
            self.context.game.teams[n.team as usize].red_cards,
            self.scene.genius_factor,
        )?;
        self.energy
            .entry(a)
            .or_default()
            .push(rules()["energy"]["action_control"]["d0"].as_f64().unwrap());
        self.flush_experience(None)?;
        self.outcome = "Ball held".into();
        self.stage(
            "hold",
            a,
            None,
            point(&self.scene.players[a]),
            format!(
                "Hold ball: +{} Control{}",
                if strong { 35 } else { 20 },
                if strong {
                    " and enhanced skill potential"
                } else {
                    ""
                }
            ),
        );
        Ok(())
    }
    pub(super) fn pressing(&mut self, a: usize) -> Result<()> {
        let p = &self.scene.players[a];
        if matches!(p.class.as_str(), "LM" | "RM" | "CM")
            && crate::match_attributes::class_zone(&p.class.to_ascii_lowercase(), p.team, point(p))
        {
            crate::turns::reverse_action(&mut self.context, p.team)?;
        }
        let effects =
            crate::turn_patches::manual_press(&mut self.scene, &mut self.context, self.ball, a)?;
        if effects.is_empty() {
            return Err("No legal pressing target is available".into());
        }
        self.energy
            .entry(a)
            .or_default()
            .push(rules()["energy"]["action_pressing"]["d0"].as_f64().unwrap());
        for e in effects {
            self.stage(
                "pressing",
                e.player,
                e.target,
                self.ball_pos,
                e.detail.replace("Automatic pressing", "Pressing"),
            );
        }
        self.outcome = "Opponent pressed".into();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Scene, discipline::Captured, Snapshot) {
        let (mut s, mut c, mut r) = crate::turn_patches::tests::fixture();
        r.balanced = false;
        c.restarts[0].turns_remaining = 2.;
        c.restarts[1].ball_slot = 0;
        for p in &mut s.players {
            p.energy = 100.;
            c.players.get_mut(&p.id).unwrap().energy = 100.;
        }
        (s, c, r)
    }
    #[test]
    fn hold_and_nationality_bonus_use_native_patch_energy_availability_and_no_draws() {
        for strong in [false, true] {
            let (mut s, mut c, r) = fixture();
            s.actor = 101;
            s.action = "hold".into();
            s.target = point(&s.players[1]);
            c.restarts[0].turns_remaining = 0.;
            c.restarts[1].turns_remaining = 2.;
            c.players.get_mut(&101).unwrap().enhanced_control = strong;
            let before = serde_json::to_value((&s, &c, &r)).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.outcome, "Ball held");
            assert!(f.raw.is_empty());
            assert!(f.campaign_raw.is_empty());
            assert_eq!(f.contact_context.game.duration, 22.);
            assert_eq!(f.contact_context.restarts[1].turns_remaining, 1.);
            assert_eq!(f.players[1].energy, 92.);
            assert_eq!(f.ball_owner, Some(101));
            assert!(f.contact_context.players[&101].unavailable);
            assert!(f.contact_context.players[&101].control_patch);
            let patch = &f.contact_context.players[&101]
                .native_patches
                .as_ref()
                .unwrap()[0];
            assert_eq!(patch.id, if strong { "strong_control" } else { "control" });
            assert_eq!(patch.turn_age, Some(1));
            assert!((patch.attribute_delta[3] - if strong { 35. } else { 20. }).abs() < 0.00001);
            assert_eq!(patch.passive_skill_delta, if strong { 3. } else { 0. });
            assert_eq!(
                serde_json::to_value(&f.snapshot).unwrap(),
                serde_json::to_value(&r).unwrap()
            );
            assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
        }
    }
    #[test]
    fn native_selected_control_after_corner_retains_manual_restriction() {
        let (mut s, mut c, r) = fixture();
        s.actor = 101;
        s.action = "hold".into();
        s.target = point(&s.players[1]);
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 2.;
        c.restarts[1].corner = true;
        c.restarts[1].corner_cover = Some(vec![]);
        let before = serde_json::to_value((&s, &c, &r)).unwrap();
        assert!(forecast(&s, &r, &c).err().unwrap().contains("Holding the ball is unavailable"));
        let native = crate::movement::forecast_native_ball_action(&s, &r, &c).unwrap();
        assert_eq!(native.outcome, "Ball held");
        assert_eq!(native.ball_owner, Some(101));
        assert!(native.contact_context.players[&101].control_patch);
        assert!(!native.contact_context.restarts[1].corner);
        assert_eq!(native.contact_context.game.duration, 22.);
        assert_eq!(native.players[1].energy, 92.);
        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
    }
    #[test]
    fn holding_rejects_native_possession_restart_and_pressing_restrictions() {
        let (mut s, mut c, r) = fixture();
        s.actor = 101;
        s.action = "hold".into();
        s.target = point(&s.players[1]);
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 2.;
        for kind in 0..5 {
            let mut c = c.clone();
            match kind {
                0 => c.ball_head = true,
                1 => c.restarts[1].first_move = true,
                2 => c.restarts[1].corner = true,
                3 => c.restarts[1].free_kick = true,
                _ => c
                    .players
                    .get_mut(&101)
                    .unwrap()
                    .native_patches
                    .as_mut()
                    .unwrap()
                    .push(crate::match_attributes::Patch {
                        id: "pressing_target".into(),
                        modeled: true,
                        ..Default::default()
                    }),
            }
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
    #[test]
    fn explicit_pressing_is_available_outside_midfield_class_zones() {
        let (mut s, c, r) = fixture();
        s.action = "pressing".into();
        s.players[0].class = "M".into();
        let before = serde_json::to_value((&s, &c, &r)).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Opponent pressed");
        assert!(f.raw.is_empty());
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
        assert_eq!(f.contact_context.game.duration, 22.);
        assert_eq!(f.players[0].energy, 91.);
        assert!(f.contact_context.players[&1].unavailable);
        let patch = &f.contact_context.players[&101]
            .native_patches
            .as_ref()
            .unwrap()[0];
        assert_eq!(patch.attribute_delta, [-15., -15., 0., -15.]);
        assert_eq!(patch.passive_skill_delta, -3.);
        let records = f.contact_context.restarts[0].pressing.as_ref().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].source, Some(1));
        assert_eq!(records[0].target, 101);
        assert_eq!(records[0].ball, [5, 1]);
        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
    }
    #[test]
    fn midfielder_pressing_refunds_point_and_clock_but_still_costs_energy_and_blocks_repeat() {
        let (mut s, mut c, r) = fixture();
        s.action = "pressing".into();
        let tile = (1..10)
            .flat_map(|x| (0..7).map(move |y| [x, y]))
            .find(|p| crate::match_attributes::class_zone("lm", 0, *p))
            .unwrap();
        set_pos(&mut s, 0, tile);
        set_pos(&mut s, 1, [tile[0] + 1, tile[1]]);
        s.target = point(&s.players[1]);
        c.ball_position = s.target;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 2.);
        assert_eq!(f.contact_context.game.duration, 20.);
        assert_eq!(f.players[0].energy, 91.);
        assert!(f.contact_context.players[&1].unavailable);
        assert!(f.raw.is_empty());
        let mut next = s.clone();
        next.players = f.players;
        next.action = "tackle".into();
        assert!(forecast(&next, &f.snapshot, &f.contact_context)
            .err()
            .unwrap()
            .contains("unavailable"));
    }
    #[test]
    fn fullback_and_nationality_pressing_bonuses_stack_from_passive_skill_potential() {
        let (mut s, mut c, r) = fixture();
        s.action = "pressing".into();
        s.players[0].class = "RD".into();
        c.players.get_mut(&1).unwrap().enhanced_pressing = true;
        let tile = (1..10)
            .flat_map(|x| (0..7).map(move |y| [x, y]))
            .find(|p| crate::match_attributes::class_zone("rd", 0, *p))
            .unwrap();
        set_pos(&mut s, 0, tile);
        set_pos(&mut s, 1, [tile[0] + 1, tile[1]]);
        s.target = point(&s.players[1]);
        c.ball_position = s.target;
        let f = forecast(&s, &r, &c).unwrap();
        let patch = &f.contact_context.players[&101]
            .native_patches
            .as_ref()
            .unwrap()[0];
        assert_eq!(patch.attribute_delta, [-30., -30., 0., -30.]);
        assert_eq!(patch.passive_skill_delta, -14.);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
    }
    #[test]
    fn human_end_turn_discards_quota_without_aging_action_patches_or_spending_time_and_energy() {
        let (mut s, mut c, r) = fixture();
        s.action = "end_turn".into();
        s.players[0].class = "M".into();
        c.restarts[0].turns_remaining = 3.;
        c.players.get_mut(&1).unwrap().unavailable = true;
        c.players
            .get_mut(&101)
            .unwrap()
            .native_patches
            .as_mut()
            .unwrap()
            .push(crate::match_attributes::Patch {
                id: "luck".into(),
                action_age: Some(3),
                modeled: true,
                ..Default::default()
            });
        let before = serde_json::to_value((&s, &c, &r)).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Turn ended early");
        assert!(f.raw.is_empty());
        assert!(f.campaign_raw.is_empty());
        assert_eq!(f.contact_context.game.duration, 20.);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 0.);
        assert_eq!(f.contact_context.restarts[1].turns_remaining, 3.);
        assert_eq!(
            f.contact_context.players[&101]
                .native_patches
                .as_ref()
                .unwrap()[0]
                .action_age,
            Some(3)
        );
        assert!(f.players.iter().all(|p| p.energy == 100.));
        assert_eq!(f.ball_owner, Some(101));
        assert!(!f.contact_context.players[&1].unavailable);
        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
    }
    #[test]
    fn human_end_turn_obeys_native_enable_skip_restrictions() {
        let (mut s, c, r) = fixture();
        s.action = "end_turn".into();
        for kind in 0..7 {
            let mut c = c.clone();
            match kind {
                0 => c.ball_head = true,
                1 => c.ball_hand = true,
                2 => c.restarts[0].first_move = true,
                3 => c.restarts[0].corner = true,
                4 => c.restarts[0].free_kick = true,
                5 => c.restarts[0].throw_in = true,
                _ => c.restarts[0].goal_kick = true,
            }
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
}
