//! Installed action_aim_kick/action_strong_kick, including header variants.
use super::*;
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static RULES: OnceLock<serde_json::Value> = OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(include_str!("../data/ordinary-shots.json")).unwrap())
}
fn number(v: &serde_json::Value, key: &str) -> f32 {
    v[key].as_f64().unwrap_or(0.) as f32
}
pub(super) fn precision_parameters()->&'static serde_json::Value {&rules()["precision"]["normal"]}
pub(super) fn power_parameters()->&'static serde_json::Value {&rules()["power"]["normal"]}
impl Run {
    pub(super) fn ordinary_shot_potential(&self,a:usize,head:bool,key:&str)->Result<u32> {
        let param=&rules()[key][if head {"head"} else {"normal"}];
        let from=point(&self.scene.players[a]);
        let distance=(from[0]-self.scene.target[0]).abs().max((from[1]-self.scene.target[1]).abs());
        let mut value=if head {
            number(&rules()["head"],"base")
                +(number(&rules()["head"],"level")*crate::crossing::head_level(&self.scene.players[a]) as f32)
                    *crate::crossing::skill_potential(&self.scene,&self.scene.players[a]) as f32
        }else{self.effective(a,0) as f32};
        let team=self.scene.players[a].team as usize;
        if self.context.restarts[team].free_kick {value*=2.;}
        let mut rate=param["p0%"][distance.saturating_sub(1) as usize].as_f64()
            .ok_or("Missing native shot distance factor")? as f32;
        if self.scene.players[a].class=="AM" {rate=1.-(1.-rate)*0.5;}
        Ok(crate::native_math::round(value*rate).max(1.) as u32)
    }
    fn shot_wall(&mut self, a: usize, tile: [i32; 2], v0: u32, r0: u32) -> Result<bool> {
        let side = 1 - self.scene.players[a].team;
        let members = self.context.wall_members[side as usize].clone();
        let mut sum = 0f32;
        let mut count = 0;
        for m in members.iter().filter(|m| m.position == tile) {
            let d = self
                .scene
                .players
                .iter()
                .position(|p| p.id == m.player)
                .ok_or("Missing wall defender")?;
            sum += crate::native_math::round(((self.effective(d, 2) / 100.) as f32) * 100.).max(1.);
            count += 1;
        }
        if count == 0 {
            return Err(
                "Wall members are missing from the captured state; refresh the running game".into(),
            );
        }
        let v1 = sum as u32;
        let r1 = self.rng.roll(v1, 0, side, &mut self.raw);
        self.stage(
            "wall",
            a,
            None,
            tile,
            "Shot contests the combined wall defence",
        );
        let step = self.stages.last_mut().unwrap();
        step.rolls = Some([r0, r1]);
        step.potentials = Some([v0, v1]);
        if r0 < r1 {
            crate::sporting_anger::loss(&mut self.context, self.scene.players[a].id, v0, r0);
            for m in members {
                let d = self
                    .scene
                    .players
                    .iter()
                    .position(|p| p.id == m.player)
                    .ok_or("Missing wall defender")?;
                self.tackle_stat(d)?;
            }
        }
        Ok(r0 < r1)
    }
    pub(super) fn power_rebound(&mut self, a: usize, d: usize) -> Result<[i32; 2]> {
        let at = point(&self.scene.players[d]);
        let dir = if self.scene.players[a].team == 0 {
            -1
        } else {
            1
        };
        let protected = aerial::keeper_zone(&self.scene.players[d]);
        if !protected {
            let targets = [
                [at[0], at[1] - 1],
                [at[0], at[1] + 1],
                [at[0] + dir, at[1] - 1],
                [at[0] + dir, at[1]],
                [at[0] + dir, at[1] + 1],
            ];
            return Ok(targets[self.rng.integer(targets.len() as u32, &mut self.raw) as usize]);
        }
        let goal = [
            if self.scene.players[a].team == 0 {
                11
            } else {
                0
            },
            3,
        ];
        let g1 = goal[0] + dir;
        let g2 = goal[0] + 2 * dir;
        let dy = at[1] - self.scene.players[a].y;
        let mut targets = vec![];
        if self.rng.float(1., &mut self.raw) < 0.75 {
            if dy == 0 {
                targets.push([g1, 3]);
            }
            if dy <= 0 {
                targets.push([g1, 4]);
            }
            if dy >= 0 {
                targets.push([g1, 2]);
            }
        } else {
            if dy == 0 {
                targets.push([g2, 3]);
            }
            if dy <= 0 {
                targets.extend([[g1, 5], [g2, 4], [g2, 5]]);
            }
            if dy >= 0 {
                targets.extend([[g1, 1], [g2, 2], [g2, 1]]);
            }
        }
        // strong_kick_gk's near branch jumps to the shared goal-line
        // candidates (source line 269), not past them. These can turn either
        // kind of rebound into a corner, in this exact insertion order.
        if dy <= 0 {
            targets.extend([[goal[0], 4], [goal[0], 5]]);
        }
        if dy >= 0 {
            targets.extend([[goal[0], 2], [goal[0], 1]]);
        }
        // Native retries a candidate equal to the goalkeeper's square. Bound
        // malformed synthetic RNG states rather than hanging the WebView.
        for _ in 0..4096 {
            let p = targets[self.rng.integer(targets.len() as u32, &mut self.raw) as usize];
            if p != at {
                return Ok(p);
            }
        }
        Err("Captured generator could not select a distinct goalkeeper rebound".into())
    }
    pub(super) fn ordinary_shot(&mut self, a: usize, head: bool) -> Result<()> {
        let power = self.scene.action == "power";
        let key = if power { "power" } else { "precision" };
        let title = if power {
            "action_strong_kick"
        } else {
            "action_aim_kick"
        };
        let param = &rules()[key][if head { "head" } else { "normal" }];
        let chain = self.kick_chain(a, param, if head { "" } else { "kick" });
        let v0 = self.ordinary_shot_potential(a,head,key)?;
        let team = self.scene.players[a].team as usize;
        let actor = &self.scene.players[a];
        let r0 = self
            .rng
            .roll(v0, actor.giftedness, actor.team, &mut self.raw);
        self.energy
            .insert(a, vec![number(&rules()[key], "energy") as f64]);
        crate::action_progress::kick(&mut self.context, team, true)?;
        if power {
            crate::action_progress::team_stat(&mut self.context, team, "strong_kick_count", 1.)?;
        }
        if let Some(tile) = chain.wall {
            if self.shot_wall(a, tile, v0, r0)? {
                self.experience(a, title, 0)?;
                self.wall_bounce(a)?;
                // These callers never call exp_list on a wall bounce.
                if let Some(r) = occupant(&self.scene, self.ball_pos)
                    .filter(|&r| self.scene.players[r].team == self.scene.players[a].team)
                {
                    if crate::possession::pass_offside(&self.scene, &self.context, a, r) {
                        self.execute_pass_offside(a, r, self.ball_pos)?;
                        return Ok(());
                    }
                }
                self.wall_run(a)?;
                return Ok(());
            }
        }
        for d in chain.defenders {
            let at = point(&self.scene.players[d.man]);
            let mut stopped = false;
            if d.direct || d.defence != 0. {
                let distance = (at[0] - d.tile[0]).abs().max((at[1] - d.tile[1]).abs());
                self.energy
                    .entry(d.man)
                    .or_default()
                    .push(number(&rules()["reaction_energy"], &format!("r{distance}")) as f64);
                let v1 = crate::native_math::round(d.defence * 100.).max(1.) as u32;
                let r = self.duel(a, d.man, [v0, v1], Some(r0), d.tile);
                stopped = r[0] < r[1];
                self.experience(
                    d.man,
                    if d.moves { "intercept" } else { "protect" },
                    u8::from(stopped),
                )?;
            }
            if d.moves {
                self.plan_failed=true;
                set_pos(&mut self.scene, d.man, d.tile);
                self.stage(
                    "interception-move",
                    d.man,
                    None,
                    d.tile,
                    "Defender moves onto the shot route",
                );
            }
            if stopped {
                self.experience(a, title, 0)?;
                self.save_score(d.man)?;
                self.save_stat(d.man)?;
                self.success = false;
                self.native_failed = true;
                self.last_touch = self.scene.players[d.man].team;
                if power {
                    let target = self.power_rebound(a, d.man)?;
                    self.reset_ball_effects()?;
                    self.ball = None;
                    self.ball_pos = target;
                    self.outcome = "Power shot rebounded".into();
                    self.stage("rebound", a, Some(d.man), target, self.outcome.clone());
                } else {
                    self.set_ball_effects(d.man)?;
                    self.ball = Some(self.scene.players[d.man].id);
                    self.ball_pos = point(&self.scene.players[d.man]);
                    self.outcome = "Precision shot saved".into();
                    self.stage(
                        "possession",
                        d.man,
                        Some(a),
                        self.ball_pos,
                        self.outcome.clone(),
                    );
                }
                self.flush_experience(None)?;
                self.wall_run(a)?;
                return Ok(());
            }
        }
        self.experience(a, title, 2)?;
        self.score_goal(a)?;
        self.flush_experience(None)?;
        self.ball = None;
        self.ball_pos = self.scene.target;
        self.outcome = if power {
            "Goal · power shot"
        } else {
            "Goal · precision shot"
        }
        .into();
        self.stage("goal", a, None, self.ball_pos, self.outcome.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    fn scene(action: &str) -> Scene {
        let mut a = player(1, 0, 8, 3, "F", 1., 10.);
        a.attributes[0] = 100.;
        serde_json::from_value(serde_json::json!({"players":[a,player(101,1,11,3,"GK",40.,1.)],"actor":1,"ball":1,"target":[11,3],"action":action,"rng":"normal","weather":"normal"})).unwrap()
    }
    #[test]
    fn successful_foot_shots_apply_distance_energy_duels_and_retain_native_pre_reset_owner() {
        for action in ["precision", "power"] {
            let s = scene(action);
            let r = snapshot(0);
            let c = context(&s, &r);
            let before = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert!(f.success);
            assert!(f.outcome.starts_with("Goal"));
            assert_eq!(
                f.stages.iter().find_map(|t| t.potentials),
                Some([50, if action == "precision" { 26 } else { 40 }])
            );
            assert_eq!(
                f.players[0].energy,
                if action == "precision" { 95. } else { 97. }
            );
            assert_eq!(f.players[1].energy, 98.);
            assert_eq!(f.raw.len(), 2);
            assert_eq!(f.ball_owner, Some(1));
            assert_eq!(f.ball_position, [8, 3]);
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
        }
    }
    #[test]
    fn precision_catches_but_power_uses_two_extra_keeper_rebound_draws_in_both_directions() {
        for action in ["precision", "power"] {
            for side in 0..2 {
                let mut s = scene(action);
                if side == 1 {
                    for p in &mut s.players {
                        p.team = 1 - p.team;
                        p.x = 11 - p.x;
                        p.y = 6 - p.y;
                    }
                    s.target = [0, 3];
                }
                let mut r = snapshot(0);
                r.generator.words[1] = u32::MAX;
                let c = context(&s, &r);
                let f = forecast(&s, &r, &c).unwrap();
                assert!(!f.success);
                assert_eq!(f.raw.len(), if action == "precision" { 2 } else { 4 });
                if action == "precision" {
                    assert_eq!(f.ball_owner, Some(101));
                    assert!(f.contact_context.ball_hand);
                    assert_eq!(f.ball_position, [if side == 0 { 11 } else { 0 }, 3]);
                } else {
                    assert_eq!(f.ball_owner, None);
                    assert!(!f.contact_context.ball_hand);
                    assert_eq!(f.ball_position, [if side == 0 { 10 } else { 1 }, 3]);
                }
            }
        }
    }
    #[test]
    fn direct_shot_chain_reuses_attack_roll_and_basic_defenders_can_move_into_empty_flight() {
        let mut s = scene("precision");
        s.players.push(player(2, 1, 9, 2, "D", 40., 1.));
        s.players.push(player(3, 1, 10, 3, "D", 40., 1.));
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        let duels: Vec<_> = f.stages.iter().filter(|t| t.rolls.is_some()).collect();
        assert_eq!(duels.len(), 3);
        assert_eq!(f.raw.len(), 4);
        assert!(duels.iter().all(|t| t.rolls.unwrap()[0] == 1));
        assert_eq!(duels[0].potentials, Some([50, 22]));
        assert_eq!(duels[1].potentials, Some([50, 26]));
        assert_eq!(point(&f.players[2]), [9, 3]);
        assert_eq!(f.players[2].energy, 98.);
    }
    #[test]
    fn generic_power_blocker_rebound_uses_one_draw_and_no_capture() {
        let mut s = scene("power");
        s.players.push(player(2, 1, 9, 3, "D", 100., 1.));
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 3);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [9, 2]);
        assert_eq!(f.players[1].energy, 100.);
        assert_eq!(f.players[2].energy, 98.);
    }
    #[test]
    fn protected_keeper_retries_its_own_rebound_square_consuming_another_word() {
        let mut s = scene("power");
        s.players[1].x = 10;
        let mut r = snapshot(0);
        r.generator.words[1] = u32::MAX;
        r.generator.words[4] = 0x12dd9bb3;
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 5);
        assert_eq!(f.ball_position, [11, 1]);
        assert_eq!(f.raw[3], 0);
        assert_eq!(f.raw[4], u32::MAX);
    }
    #[test]
    fn power_marks_forward_teammates_and_rebound_offside_preserves_prior_class_availability() {
        for class in ["F", "CF"] {
            let mut s = scene("power");
            s.players[0].class = class.into();
            s.players.push(player(2, 0, 10, 2, "F", 1., 1.));
            let mut r = snapshot(0);
            r.generator.words[1] = u32::MAX;
            // Emits 0x60000000: choose [10,2] from the corrected seven
            // near-rebound candidates so this remains an offside test.
            r.generator.words[3] = 0x68011823;
            let c = context(&s, &r);
            let f = forecast(&s, &r, &c).unwrap();
            assert!(!f.success);
            assert!(f.outcome.contains("Offside"));
            // Basic/universal forwards retain their native shot-failure
            // exception. The later acquisition whistle does not revisit it.
            assert_eq!(f.unavailable.contains(&1), class == "CF");
            assert_eq!(&f.raw[..4], &[0, 1876958200, 0, 0x60000000]);
            assert!(f.stages.iter().any(|s| s.kind == "offside"));
        }
    }
    #[test]
    fn goalkeeper_near_and_wide_rebounds_share_goal_column_candidates_in_both_directions() {
        for side in 0..2 {
            for wide in [false, true] {
                let mut s = scene("power");
                if side == 1 {
                    for p in &mut s.players {
                        p.team = 1 - p.team;
                        p.x = 11 - p.x;
                    }
                    s.target = [0, 3];
                }
                let mut r = snapshot(0);
                r.generator.words[1] = u32::MAX;
                r.generator.words[2] = if wide { 0x12dd9bb3 } else { 0 };
                r.generator.words[3] = 0x12dd9bb3;
                let c = context(&s, &r);
                let f = forecast(&s, &r, &c).unwrap();
                assert!(!f.success);
                assert_eq!(f.raw.len(), 4);
                assert_eq!(f.ball_position, [if side == 0 { 11 } else { 0 }, 1]);
                assert_eq!(f.last_touch, 1 - side);
            }
        }
    }
    #[test]
    fn shot_class_distance_headers_free_kicks_and_native_restrictions() {
        let mut s = scene("precision");
        s.players[0].class = "AM".into();
        s.players[0].x = 10;
        s.players[0].y = 0;
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.stages.iter().find_map(|t| t.potentials), Some([75, 26]));
        let mut s = scene("precision");
        s.players[0].x = 9;
        s.players[0].abilities.insert("skill_head_play".into(), 1);
        let mut c = context(&s, &r);
        c.ball_head = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.stages.iter().find_map(|t| t.potentials), Some([36, 32]));
        c.ball_head = false;
        c.restarts[0].free_kick = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.stages.iter().find_map(|t| t.potentials), Some([160, 26]));
        for mode in 0..5 {
            let mut c = c.clone();
            c.restarts[0].free_kick = false;
            match mode {
                0 => c.restarts[0].first_move = true,
                1 => c.restarts[0].corner = true,
                2 => {
                    c.ball_head = true;
                    s.players[0].x = 8;
                }
                3 => {
                    s.players[0].x = 9;
                    c.ball_reflect = Some([8, 3]);
                }
                _ => {
                    c.players.get_mut(&1).unwrap().native_patches =
                        Some(vec![crate::match_attributes::Patch {
                            id: "lofted_pass".into(),
                            modeled: true,
                            ..Default::default()
                        }]);
                }
            };
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
    #[test]
    fn native_wall_failure_keeps_the_learning_badge_because_the_callers_do_not_flush_xp() {
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_cannon_kick", 1.);
        s.actor = 2;
        s.ball = 2;
        s.action = "precision".into();
        s.target = [11, 3];
        c.turn_state = None;
        c.ball_reflect = None;
        c.ball_position = [9, 3];
        for (id, at) in [(2, [9, 3]), (101, [11, 3]), (102, [9, 5]), (103, [10, 0])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        let d = s.players.iter_mut().find(|p| p.id == 103).unwrap();
        d.wall = true;
        d.attributes[2] = 100.;
        d.post_condition_attributes[2] = 0.;
        c.players.get_mut(&103).unwrap().wall = true;
        c.walls[1] = vec![[10, 3]];
        c.wall_members[1] = vec![discipline::WallMember {
            player: 103,
            position: [10, 3],
        }];
        let mut r = snapshot(0);
        r.generator.words[0] = u32::MAX;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Shot blocked by the wall");
        let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
        assert_eq!(own.active[1].class_exp[6], 2.);
        assert!(own.active[1]
            .runtime
            .as_ref()
            .unwrap()
            .values
            .member("learning")
            .is_some());
    }
    #[test]
    fn native_shot_xp_goals_saves_ratings_learning_and_field_counters_match_both_callers() {
        use crate::roster::Value;
        for action in ["precision", "power"] {
            for blocked in [false, true] {
                let (mut c, mut s) =
                    super::super::tests::skill_progress_fixture("skill_cannon_kick", 1.);
                s.actor = 2;
                s.ball = 2;
                s.action = action.into();
                s.target = [11, 3];
                for (id, at) in [(2, [9, 3]), (101, [11, 3]), (102, [9, 5]), (103, [10, 0])] {
                    let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                    p.x = at[0];
                    p.y = at[1];
                    c.players.get_mut(&id).unwrap().position = at;
                }
                c.ball_position = [9, 3];
                c.ball_reflect = None;
                c.game.duration = 43.;
                let fields = c.restarts[0].field_counters.as_mut().unwrap();
                for key in ["kick_count", "strong_kick_count"] {
                    fields.put(key, Value::Number(0.)).unwrap();
                }
                fields.put("bonus_kick", Value::Number(1.)).unwrap();
                let mut r = snapshot(0);
                if blocked {
                    r.generator.words[0] = u32::MAX;
                }
                let before = serde_json::to_value(&c).unwrap();
                let f = forecast(&s, &r, &c).unwrap();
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
                        .unwrap()
                        .number()
                        .unwrap(),
                    if blocked { 1. } else { 0. }
                );
                assert!(own.active[1]
                    .runtime
                    .as_ref()
                    .unwrap()
                    .values
                    .member("learning")
                    .is_none());
                assert!(other.active[0]
                    .runtime
                    .as_ref()
                    .unwrap()
                    .values
                    .member("learning")
                    .is_none());
                let fields = f.contact_context.restarts[0]
                    .field_counters
                    .as_ref()
                    .unwrap();
                assert_eq!(fields.required("kick_count").unwrap().number().unwrap(), 1.);
                assert_eq!(
                    fields
                        .required("strong_kick_count")
                        .unwrap()
                        .number()
                        .unwrap(),
                    if action == "power" { 1. } else { 0. }
                );
                assert_eq!(fields.required("bonus_kick").unwrap().number().unwrap(), 0.);
                assert_eq!(serde_json::to_value(&c).unwrap(), before);
            }
        }
    }
}
