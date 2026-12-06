//! Installed action_pass and action_kick.trace_pass/trace_kick/gather_df.
use super::*;
use std::sync::OnceLock;
#[cfg(all(test,feature="native-opposing-occupancy"))]
mod opposing_tests {
    use super::*;
    use super::super::tests::{player,context,snapshot,known_turn};
    #[test]
    fn shared_intermediate_square_uses_later_native_action_map_defender() {
        let s:Scene=serde_json::from_value(serde_json::json!({"players":[player(1,0,2,3,"MF",1.,1.),
            player(2,0,3,3,"MF",1.,1.),player(3,0,5,3,"FW",1.,1.),player(102,1,3,3,"DF",87.,1.),player(103,1,9,6,"D",1.,1.)],
            "actor":1,"ball":1,"action":"pass","target":[5,3],"rng":"normal","weather":"normal"})).unwrap();
        for word in [0,u32::MAX] {
            let r=snapshot(word);let mut c=context(&s,&r);known_turn(&mut c,3.);
            let before=serde_json::to_value((&s,&c,&r)).unwrap();
            let replay=forecast(&s,&r,&c).unwrap();
            assert!(replay.stages.iter().any(|stage|stage.opponent==Some(102) && stage.potentials==Some([10,87])));
            assert!(!replay.stages.iter().any(|stage|stage.opponent==Some(2) && stage.potentials.is_some()));
            assert_eq!(before,serde_json::to_value((&s,&c,&r)).unwrap());
        }
    }
    #[test]
    fn moving_out_of_shared_square_retains_the_other_occupant() {
        let s:Scene=serde_json::from_value(serde_json::json!({"players":[player(1,0,2,3,"MF",1.,1.),
            player(2,0,3,3,"MF",1.,1.),player(102,1,3,3,"DF",87.,1.)],
            "actor":2,"ball":1,"action":"move","target":[3,2],"rng":"normal","weather":"normal"})).unwrap();
        let r=snapshot(0);let mut c=context(&s,&r);known_turn(&mut c,3.);
        let before=serde_json::to_value((&s,&c,&r)).unwrap();let replay=forecast(&s,&r,&c).unwrap();
        assert_eq!(point(replay.players.iter().find(|p|p.id==2).unwrap()),[3,2]);
        assert_eq!(point(replay.players.iter().find(|p|p.id==102).unwrap()),[3,3]);
        assert_eq!(replay.contact_context.players[&102].position,[3,3]);
        assert_eq!(before,serde_json::to_value((&s,&c,&r)).unwrap());
    }
    #[test]
    fn ordinary_pass_executes_action_map_recipient_after_friendly_allocation() {
        let s:Scene=serde_json::from_value(serde_json::json!({"players":[player(1,0,2,3,"MF",1.,1.),
            player(2,0,5,3,"MF",1.,1.),player(102,1,5,3,"DF",87.,1.)],
            "actor":1,"ball":1,"action":"pass","target":[5,3],"rng":"normal","weather":"normal"})).unwrap();
        let r=snapshot(0);let mut c=context(&s,&r);known_turn(&mut c,3.);
        let before=serde_json::to_value((&s,&c,&r)).unwrap();
        assert!(crate::play_calculator::calculate(&s).unwrap().legal);
        let replay=forecast(&s,&r,&c).unwrap();
        assert!(replay.success);assert_eq!(replay.ball_owner,Some(102));
        assert!(replay.stages.iter().any(|step|step.opponent==Some(102) && step.rolls==Some([1,1])));
        assert_eq!(point(replay.players.iter().find(|p|p.id==2).unwrap()),[5,3]);
        assert_eq!(before,serde_json::to_value((&s,&c,&r)).unwrap());
    }
    #[test]
    fn shadowed_shooting_origin_remains_explicitly_unsupported() {
        let s:Scene=serde_json::from_value(serde_json::json!({"players":[player(1,0,8,3,"FW",1.,1.),
            player(102,1,8,3,"DF",87.,1.),player(103,1,11,3,"GK",50.,1.)],
            "actor":1,"ball":1,"action":"precision","target":[11,3],"rng":"normal","weather":"normal"})).unwrap();
        let r=snapshot(0);let mut c=context(&s,&r);known_turn(&mut c,3.);
        let error=forecast(&s,&r,&c).err().expect("Shadowed shooting origin must remain explicitly unsupported");
        assert!(error.contains("unsupported native alias execution"));
    }
    #[test]
    fn cached_native_shot_can_use_shared_physical_ball_without_loosening_manual_ownership() {
        let mut s:Scene=serde_json::from_value(serde_json::json!({"players":[player(1,0,8,3,"FW",1.,1.),
            player(102,1,8,3,"DF",87.,1.),player(103,1,11,3,"GK",50.,1.)],
            "actor":1,"ball":102,"action":"precision","target":[11,3],"rng":"normal","weather":"normal"})).unwrap();
        let mut r=snapshot(0);r.human=[false,true];let mut c=context(&s,&r);known_turn(&mut c,3.);c.ball_position=[8,3];
        let before=serde_json::to_value((&s,&c,&r)).unwrap();
        assert!(forecast(&s,&r,&c).err().unwrap().contains("selected player must have the ball"));
        let replay=super::super::forecast_native_ball_action(&s,&r,&c).unwrap();
        assert!(replay.stages.iter().any(|p|p.actor==1 && p.potentials.is_some()));
        assert_eq!(before,serde_json::to_value((&s,&c,&r)).unwrap());
        s.players[1].x=7;c.players.get_mut(&102).unwrap().position=[7,3];c.ball_position=[7,3];
        assert!(super::super::forecast_native_ball_action(&s,&r,&c).err().unwrap().contains("selected player must have the ball"));
    }
}
pub(super) fn rules() -> &'static serde_json::Value {
    static RULES: OnceLock<serde_json::Value> = OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(include_str!("../data/ground-pass.json")).unwrap())
}
fn number(v: &serde_json::Value, key: &str) -> f32 {
    v[key].as_f64().unwrap_or(0.) as f32
}
#[derive(Debug)]
pub(super) struct Defender {
    pub(super) man: usize,
    pub(super) tile: [i32; 2],
    pub(super) direct: bool,
    pub(super) moves: bool,
    pub(super) defence: f32,
}
pub(super) struct Chain {
    pub(super) defenders: Vec<Defender>,
    pub(super) wall: Option<[i32; 2]>,
}
impl Run {
    pub(super) fn pass_chain(&self, a: usize, head: bool) -> Chain {
        self.kick_chain(
            a,
            &rules()[if head { "head_pass" } else { "pass" }],
            if head { "" } else { "pass" },
        )
    }
    pub(super) fn kick_chain(&self, a: usize, param: &serde_json::Value, kind: &str) -> Chain {
        let side = self.scene.players[a].team;
        let path = trace(point(&self.scene.players[a]), self.scene.target);
        let wall_members = &self.context.wall_members[1 - side as usize];
        let mut used: BTreeSet<usize> = self
            .scene
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.team != side
                    && (path.contains(&point(p)) || wall_members.iter().any(|m| m.player == p.id))
            })
            .map(|(i, _)| i)
            .collect();
        let mut blocks = vec![];
        let mut wall = None;
        // gather_kick_block appends eligible defenders' ORIGINAL positions after
        // each empty flight square. On-route defenders are reserved in advance.
        for tile in path {
            blocks.push(tile);
            if self.context.walls[1 - side as usize].contains(&tile) {
                wall = Some(tile);
                break;
            }
            if occupant(&self.scene, tile).is_some() {
                continue;
            }
            for (i, p) in self
                .scene
                .players
                .iter()
                .enumerate()
                .filter(|(_, p)| p.team != side)
            {
                if used.contains(&i) {
                    continue;
                }
                let key = match p.class.as_str() {
                    "D" => "df0",
                    "DF" => "df",
                    "SW" => "sw",
                    "DM" => "dm",
                    _ => "",
                };
                let mut range = number(&rules()["class_intercept"][key], kind) as i32;
                if matches!(key, "sw" | "dm")
                    && !crate::match_attributes::class_zone(
                        &p.class.to_lowercase(),
                        p.team,
                        point(p),
                    )
                {
                    range = 0;
                }
                if range == 0 {
                    used.insert(i);
                    continue;
                }
                if [0, 11].contains(&tile[0])
                    || (p.x - tile[0]).abs().max((p.y - tile[1]).abs()) > range
                {
                    continue;
                }
                if range > 1
                    && trace(point(p), tile).iter().any(|t| {
                        self.scene
                            .players
                            .iter()
                            .any(|q| !q.wall && q.team == side && point(q) == *t)
                    })
                {
                    continue;
                }
                blocks.push(point(p));
                used.insert(i);
            }
        }
        let original_path = trace(point(&self.scene.players[a]), self.scene.target);
        let source=if cfg!(feature="native-opposing-occupancy") {occupant(&self.scene,point(&self.scene.players[a])).unwrap_or(a)}else{a};
        let am = kind == "pass"
            && self.scene.players[source].class == "AM"
            && crate::match_attributes::class_zone("am", side, point(&self.scene.players[source]));
        let mut defenders: Vec<Defender> = vec![];
        let mut empty = [0, 0];
        let mut leader: Option<usize> = None;
        for tile in blocks {
            let Some(i) = occupant(&self.scene, tile) else {
                empty = tile;
                leader = None;
                continue;
            };
            let p = &self.scene.players[i];
            if p.team == side {
                continue;
            }
            let direct = original_path.contains(&tile);
            let mut value = (self.effective(i, 2) / 100.) as f32;
            let mut df0 = number(param, "df0");
            let mut df1 = number(param, "df1");
            if kind == "pass"
                && p.class == "DM"
                && crate::match_attributes::class_zone("dm", p.team, point(p))
            {
                df0 *= number(&rules()["class_intercept"]["dm"], "df0");
                df1 *= number(&rules()["class_intercept"]["dm"], "df1");
            }
            if p.is_goalkeeper() {
                value *= number(param, "gk");
            }
            if am {
                value *= number(rules(), "am_factor");
            }
            if direct {
                if !p.is_goalkeeper() {
                    value *= df0;
                }
            } else if !p.is_goalkeeper() {
                value = crate::native_math::round((value * df1) * 100.) / 100.;
            }
            let at = if direct { tile } else { empty };
            let mut moving = false;
            if !direct {
                if let Some(l) = leader {
                    let old = &self.scene.players[defenders[l].man];
                    let old_value = defenders[l].defence;
                    if old.energy < p.energy || (old.energy == p.energy && old_value < value) {
                        value += old_value;
                        defenders[l].defence = 0.;
                        defenders[l].moves = false;
                        moving = true;
                        leader = Some(defenders.len());
                    } else {
                        defenders[l].defence += value;
                        value = 0.;
                    }
                } else {
                    moving = true;
                    leader = Some(defenders.len());
                }
            }
            defenders.push(Defender {
                man: i,
                tile: at,
                direct,
                moves: moving,
                defence: value,
            });
        }
        Chain { defenders, wall }
    }
    pub(super) fn ground_pass(&mut self, a: usize, head: bool) -> Result<()> {
        let receiver =
            occupant(&self.scene, self.scene.target).ok_or("Choose a teammate as pass target")?;
        let offside = crate::possession::pass_offside(&self.scene, &self.context, a, receiver);
        let chain = self.pass_chain(a, head);
        let actor = &self.scene.players[a];
        let v0 = if head {
            let p = crate::crossing::skill_potential(&self.scene, actor) as f32;
            crate::native_math::round(
                number(&rules()["head"], "base")
                    + (number(&rules()["head"], "level")
                        * crate::crossing::head_level(actor) as f32)
                        * p,
            )
            .max(1.) as u32
        } else {
            self.potential(a, 1, 1.)
        };
        let r0 = self
            .rng
            .roll(v0, actor.giftedness, actor.team, &mut self.raw);
        self.energy
            .insert(a, vec![number(rules(), "kick_energy") as f64]);
        if let Some(tile) = chain.wall {
            let ids: Vec<_> = self.context.wall_members[1 - self.scene.players[a].team as usize]
                .iter()
                .filter(|m| m.position == tile)
                .map(|m| m.player)
                .collect();
            if ids.is_empty() {
                return Err(
                    "Wall members are missing from the captured state; refresh the running game"
                        .into(),
                );
            }
            let mut sum = 0f32;
            for id in ids {
                let d = self
                    .scene
                    .players
                    .iter()
                    .position(|p| p.id == id)
                    .ok_or("Missing wall defender")?;
                sum += crate::native_math::round(((self.effective(d, 2) / 100.) as f32) * 100.)
                    .max(1.);
            }
            let v1 = sum as u32;
            let r1 = self
                .rng
                .roll(v1, 0, 1 - self.scene.players[a].team, &mut self.raw);
            self.stage(
                "wall",
                a,
                None,
                tile,
                "Pass contests the combined wall defence",
            );
            let step = self.stages.last_mut().unwrap();
            step.rolls = Some([r0, r1]);
            step.potentials = Some([v0, v1]);
            if r0 < r1 {
                crate::sporting_anger::loss(&mut self.context, self.scene.players[a].id, v0, r0);
                let members =
                    self.context.wall_members[1 - self.scene.players[a].team as usize].clone();
                for m in members {
                    let d = self
                        .scene
                        .players
                        .iter()
                        .position(|p| p.id == m.player)
                        .ok_or("Missing wall defender")?;
                    self.tackle_stat(d)?;
                }
                self.experience(a, "action_pass", 0)?;
                self.wall_bounce(a)?;
                self.flush_experience(None)?;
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
        let mut count = usize::from(chain.wall.is_some());
        for d in chain.defenders {
            let at = point(&self.scene.players[d.man]);
            let contests = d.direct || d.defence != 0.;
            let mut stopped = false;
            if contests {
                count += 1;
                let distance = (at[0] - d.tile[0]).abs().max((at[1] - d.tile[1]).abs());
                self.energy
                    .entry(d.man)
                    .or_default()
                    .push(number(&rules()["energy"], &format!("r{distance}")) as f64);
                // Defender values were frozen and combined by gather_df before
                // any movement, rolls or XP. Every contest reuses r0.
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
                    "Defender moves onto the passing route",
                );
            }
            if stopped {
                self.experience(a, "action_pass", 0)?;
                self.tackle_stat(d.man)?;
                self.score_success(d.man, number(&rules()["scores"], "intercept"))?;
                self.set_ball_effects(d.man)?;
                self.ball = Some(self.scene.players[d.man].id);
                self.ball_pos = point(&self.scene.players[d.man]);
                self.last_touch = self.scene.players[d.man].team;
                self.success = false;
                self.native_failed = true;
                self.outcome = "Ground pass intercepted".into();
                self.flush_experience(None)?;
                self.stage(
                    "possession",
                    d.man,
                    Some(a),
                    self.ball_pos,
                    self.outcome.clone(),
                );
                self.wall_run(a)?;
                return Ok(());
            }
        }
        if offside {
            self.experience(a, "action_pass", 0)?;
            self.execute_pass_offside(a, receiver, self.scene.target)?;
            self.flush_experience(None)?;
            self.wall_run(a)?;
            return Ok(());
        }
        self.experience(a, "action_pass", if count > 0 { 2 } else { 1 })?;
        self.score_success(a, number(&rules()["scores"], "kick"))?;
        crate::action_progress::remember_pass(
            &mut self.context,
            self.scene.players[a].id,
            "action_pass",
        )?;
        self.set_ball_effects(receiver)?;
        self.ball = Some(self.scene.players[receiver].id);
        self.ball_pos = point(&self.scene.players[receiver]);
        self.last_touch = self.scene.players[receiver].team;
        self.outcome = if head {
            "Header pass completed"
        } else {
            "Ground pass completed"
        }
        .into();
        self.flush_experience(None)?;
        self.stage(
            "possession",
            receiver,
            Some(a),
            self.ball_pos,
            self.outcome.clone(),
        );
        self.wall_run(a)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    fn scene() -> Scene {
        serde_json::from_value(serde_json::json!({"players":[player(1,0,5,3,"M",1.,1.),player(2,0,8,3,"F",1.,1.),player(101,1,10,0,"D",1.,1.)],"actor":1,"ball":1,"target":[8,3],"action":"pass","rng":"normal","weather":"normal"})).unwrap()
    }
    #[test]
    fn a_pass_move_pass_line_consumes_only_remaining_human_points_and_evolving_rng() {
        let mut s = scene();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.turn_state = Some(discipline::TurnState {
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
        c.restarts[0].turns_remaining = 3.;
        c.restarts[1].turns_remaining = 0.;
        let first = forecast(&s, &r, &c).unwrap();
        assert_eq!(first.raw.len(), 1);
        assert_eq!(first.contact_context.active_team(), 0);
        assert_eq!(first.contact_context.restarts[0].turns_remaining, 2.);
        s.players = first.players;
        s.actor = 2;
        s.ball = 2;
        s.action = "dribble".into();
        s.target = [8, 4];
        let second = forecast(&s, &first.snapshot, &first.contact_context).unwrap();
        assert!(second.raw.is_empty());
        assert_eq!(second.contact_context.active_team(), 0);
        assert_eq!(second.contact_context.restarts[0].turns_remaining, 1.);
        s.players = second.players;
        s.action = "pass".into();
        s.target = [5, 3];
        let last = forecast(&s, &second.snapshot, &second.contact_context).unwrap();
        assert_eq!(last.raw.len(), 1);
        assert_eq!(last.contact_context.active_team(), 1);
        assert_eq!(last.ball_owner, Some(1));
        assert_eq!(last.contact_context.restarts[0].turns_remaining, 0.);
        assert_eq!(last.next_index, r.generator.index + 2);
        assert_eq!(last.contact_context.game.duration, 26.);
        assert_eq!(last.players[0].energy, 94.);
        assert_eq!(last.players[1].energy, 90.);
        assert_eq!(c.restarts[0].turns_remaining, 3.);
        assert_eq!(r.generator.cursor, 0);
    }
    #[test]
    fn uncontested_pass_still_rolls_once_transfers_ball_and_charges_only_passer() {
        let s = scene();
        let r = snapshot(0);
        let c = context(&s, &r);
        let before = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.ball_position, [8, 3]);
        assert_eq!(f.raw.len(), 1);
        assert_eq!(f.next_index, r.generator.index + 1);
        assert_eq!(f.players[0].energy, 94.);
        assert_eq!(f.players[1].energy, 100.);
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn direct_interceptions_reuse_attack_roll_and_leave_receiver_untouched() {
        for stopped in [false, true] {
            let mut s = scene();
            s.players.push(player(3, 1, 6, 3, "D", 20., 1.));
            s.players.push(player(4, 1, 7, 3, "D", 20., 1.));
            let mut r = snapshot(0);
            if stopped {
                r.generator.words[1] = u32::MAX;
            }
            let c = context(&s, &r);
            let f = forecast(&s, &r, &c).unwrap();
            let duels: Vec<_> = f.stages.iter().filter_map(|t| t.rolls).collect();
            assert_eq!(duels.len(), if stopped { 1 } else { 2 });
            assert!(duels.iter().all(|d| d[0] == 1));
            assert_eq!(f.raw.len(), if stopped { 2 } else { 3 });
            assert_eq!(f.ball_owner, Some(if stopped { 3 } else { 2 }));
            assert_eq!(f.players[3].energy, 98.);
            assert_eq!(f.players[4].energy, if stopped { 100. } else { 98. });
            assert_eq!(f.players[1].energy, 100.);
            assert_eq!(f.stages.iter().any(|t| t.contact.is_some()), false);
        }
    }
    #[test]
    fn indirect_support_moves_only_the_source_order_energy_leader_and_uses_combined_defence() {
        for higher_energy in [false, true] {
            let mut s = scene();
            s.players.push(player(3, 1, 6, 2, "DF", 20., 1.));
            s.players.push(player(4, 1, 6, 4, "DF", 30., 1.));
            if higher_energy {
                s.players[4].energy = 90.;
            }
            let r = snapshot(0);
            let c = context(&s, &r);
            let f = forecast(&s, &r, &c).unwrap();
            let duel = f.stages.iter().find(|t| t.rolls.is_some()).unwrap();
            assert_eq!(duel.potentials, Some([10, 25]));
            let leader = if higher_energy { 3 } else { 4 };
            assert_eq!(duel.opponent, Some(leader));
            assert_eq!(
                f.players.iter().find(|p| p.id == leader).map(point),
                Some([6, 3])
            );
            let support = if higher_energy { 4 } else { 3 };
            assert_eq!(
                f.players.iter().find(|p| p.id == support).unwrap().energy,
                if higher_energy { 90. } else { 100. }
            );
            assert_eq!(f.raw.len(), 2);
        }
    }
    #[test]
    fn defensive_midfielder_zone_and_two_square_interception_respect_flight_blockers() {
        for blocked in [false, true] {
            let mut s = scene();
            s.target = [7, 3];
            s.players[1].x = 7;
            s.players.push(player(3, 1, 7, 5, "DM", 20., 1.));
            if blocked {
                s.players.push(player(4, 0, 6, 4, "M", 1., 1.));
            }
            let r = snapshot(0);
            let c = context(&s, &r);
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(
                f.stages.iter().filter(|t| t.rolls.is_some()).count(),
                usize::from(!blocked)
            );
            assert_eq!(
                f.players.iter().find(|p| p.id == 3).unwrap().energy,
                if blocked { 100. } else { 95. }
            );
            if !blocked {
                assert_eq!(f.stages.iter().find_map(|t| t.potentials), Some([10, 20]));
            }
        }
    }
    #[test]
    fn attacking_midfielder_pass_damp_requires_its_bonus_zone_and_dm_direct_bonus_is_zone_dependent(
    ) {
        for in_zone in [false, true] {
            let mut s = scene();
            s.players[0].class = "AM".into();
            s.players[0].x = if in_zone { 9 } else { 5 };
            s.players[1].x = if in_zone { 6 } else { 8 };
            s.target = point(&s.players[1]);
            s.players.push(player(3, 1, 7, 3, "DM", 20., 1.));
            let r = snapshot(0);
            let c = context(&s, &r);
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(
                f.stages.iter().find_map(|t| t.potentials),
                Some([10, if in_zone { 16 } else { 40 }])
            );
        }
    }
    #[test]
    fn header_pass_uses_head_play_short_range_and_reflection_restriction() {
        let mut s = scene();
        s.target = [7, 3];
        s.players[1].x = 7;
        s.players[0].abilities.insert("skill_head_play".into(), 1);
        s.players.push(player(3, 1, 6, 3, "D", 100., 1.));
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.ball_head = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Header pass completed");
        assert_eq!(f.stages.iter().find_map(|t| t.potentials), Some([45, 1]));
        assert_eq!(f.raw.len(), 1);
        s.target = [8, 3];
        s.players[1].x = 8;
        assert!(forecast(&s, &r, &c).is_err());
        s.target = [7, 3];
        s.players[1].x = 7;
        c.ball_reflect = Some([4, 3]);
        assert!(forecast(&s, &r, &c).is_err());
        c.ball_reflect = Some([6, 3]);
        assert!(forecast(&s, &r, &c).is_ok());
    }
    #[test]
    fn wall_pass_uses_summed_defence_ordinary_neutral_roll_and_no_member_xp_or_energy() {
        for blocked in [false, true] {
            let mut s = scene();
            for (id, y, def) in [(3, 2, 20.), (4, 4, 30.)] {
                let mut p = player(id, 1, 6, y, "D", def, 1.);
                p.wall = true;
                s.players.push(p);
            }
            let mut r = snapshot(0);
            if blocked {
                r.generator.words[1] = u32::MAX;
            }
            let mut c = context(&s, &r);
            c.walls[1] = vec![[6, 3], [6, 3]];
            c.wall_members[1] = vec![
                discipline::WallMember {
                    player: 3,
                    position: [6, 3],
                },
                discipline::WallMember {
                    player: 4,
                    position: [6, 3],
                },
            ];
            let f = forecast(&s, &r, &c).unwrap();
            let wall = f.stages.iter().find(|s| s.kind == "wall").unwrap();
            assert_eq!(wall.potentials, Some([10, 50]));
            assert_eq!(f.stages.iter().any(|t| t.kind == "rebound"), blocked);
            assert_eq!(f.success, !blocked);
            for id in [3, 4] {
                assert_eq!(f.players.iter().find(|p| p.id == id).unwrap().energy, 100.);
            }
            assert!(f.contact_context.walls[1].is_empty());
            assert!(f.contact_context.wall_members[1].is_empty());
            assert_eq!(&f.raw[..2], &[0, if blocked { 1876958200 } else { 0 }]);
        }
    }
    #[test]
    fn ordinary_wall_roll_honours_favourable_mode_for_the_defending_human_team() {
        let mut s = scene();
        for (id, y, def) in [(3, 2, 20.), (4, 4, 30.)] {
            let mut p = player(id, 1, 6, y, "D", def, 1.);
            p.wall = true;
            s.players.push(p);
        }
        let mut r = snapshot(0);
        r.low_random = 2;
        r.human = [false, true];
        r.generator.words[2] = u32::MAX;
        let mut c = context(&s, &r);
        c.walls[1] = vec![[6, 3], [6, 3]];
        c.wall_members[1] = vec![
            discipline::WallMember {
                player: 3,
                position: [6, 3],
            },
            discipline::WallMember {
                player: 4,
                position: [6, 3],
            },
        ];
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(
            f.stages.iter().find(|t| t.kind == "wall").unwrap().rolls,
            Some([1, 22])
        );
        assert_eq!(&f.raw[..3], &[0, 0, 1876958200]);
    }
    #[test]
    fn cf_header_bonus_tracks_native_zone_and_captured_bonus_is_not_added_twice() {
        let mut p = player(1, 0, 9, 3, "CF", 1., 1.);
        p.abilities.insert("skill_head_play".into(), 2);
        p.head_class_bonus_included = true;
        assert_eq!(crate::crossing::head_level(&p), 2);
        p.y = 0;
        assert_eq!(crate::crossing::head_level(&p), 1);
        p.x = 2;
        p.team = 1;
        p.y = 3;
        assert_eq!(crate::crossing::head_level(&p), 2);
    }
    #[test]
    fn native_pass_progress_tracks_success_interception_learning_and_last_passer() {
        for mode in 0..3 {
            let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_far_pass", 1.);
            s.actor = 2;
            s.ball = 2;
            s.action = "pass".into();
            s.target = [3, 3];
            c.ball_position = [5, 3];
            c.ball_reflect = None;
            for (id, at) in [
                (2, [5, 3]),
                (1, [3, 3]),
                (103, if mode == 0 { [4, 0] } else { [4, 3] }),
                (102, [9, 3]),
            ] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            let mut r = snapshot(0);
            if mode == 2 {
                r.generator.words[1] = u32::MAX;
            }
            let before = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            let actor = &own.active[1];
            let defender = other.active.iter().find(|m| m.manage_id == 1).unwrap();
            assert_eq!(
                actor.class_exp[6],
                if mode == 0 {
                    1.
                } else if mode == 1 {
                    5.
                } else {
                    2.
                }
            );
            assert_eq!(actor.success_count, if mode == 2 { 0. } else { 1. });
            assert_eq!(
                defender.class_exp[6],
                if mode == 0 {
                    0.
                } else if mode == 1 {
                    2.
                } else {
                    5.
                }
            );
            assert_eq!(defender.success_count, if mode == 2 { 0.5 } else { 0. });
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
            let trace = &own.statistics.as_ref().unwrap().trace;
            if mode != 2 {
                assert_eq!(
                    trace.required("last_action_pass").unwrap().text(),
                    Some("action_pass")
                );
                assert_eq!(
                    trace
                        .required("last_pass")
                        .unwrap()
                        .required("id")
                        .unwrap()
                        .number()
                        .unwrap(),
                    1.
                );
            } else {
                assert!(trace.member("last_action_pass").is_none());
                assert_eq!(
                    f.contact_context.restarts[1]
                        .field_counters
                        .as_ref()
                        .unwrap()
                        .required("capture_count")
                        .unwrap()
                        .number()
                        .unwrap(),
                    1.
                );
            }
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
        }
    }
    #[test]
    fn offside_after_a_successful_flight_overrides_delivery_but_not_a_prior_interception() {
        for intercepted in [false, true] {
            let mut s = scene();
            s.players.retain(|p| p.id != 101);
            if intercepted {
                s.players.push(player(3, 1, 6, 3, "D", 100., 1.));
            }
            let mut r = snapshot(0);
            if intercepted {
                r.generator.words[1] = u32::MAX;
            }
            let c = context(&s, &r);
            let f = forecast(&s, &r, &c).unwrap();
            assert!(!f.success);
            assert!(f.outcome.contains(if intercepted {
                "intercepted"
            } else {
                "Offside"
            }));
            assert!(f.stages.iter().all(|t| t.detail != "Ground pass completed"));
        }
    }
}
