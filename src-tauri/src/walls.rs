//! Native check_wall_skill, execute_wall_bounce and execute_wall_run.
use super::*;
#[cfg(test)]
mod tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    fn scene() -> Scene {
        let mut a = player(1, 0, 2, 3, "M", 1., 1.);
        a.abilities.insert("skill_far_pass".into(), 2);
        let mut d = player(3, 1, 4, 3, "D", 1., 1.);
        d.wall = true;
        d.abilities.insert("skill_intercept".into(), 1);
        let mut e = d.clone();
        e.id = 4;
        Scene {
            players: vec![
                a,
                player(2, 0, 7, 3, "M", 1., 1.),
                d,
                e,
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
    fn wall_context(s: &Scene, r: &Snapshot) -> discipline::Captured {
        let mut c = context(s, r);
        c.walls[1] = vec![[4, 3], [4, 3]];
        c.wall_members[1] = vec![
            discipline::WallMember {
                player: 3,
                position: [4, 3],
            },
            discipline::WallMember {
                player: 4,
                position: [4, 3],
            },
        ];
        for id in [3, 4] {
            c.players.get_mut(&id).unwrap().unavailable = true;
            c.players.get_mut(&id).unwrap().wall = true;
        }
        c
    }
    #[test]
    fn wall_skill_uses_wall_tile_for_support_exclusion_not_the_first_members_physical_position() {
        let mut s = scene();
        s.players = vec![
            player(1, 0, 4, 0, "M", 1., 1.),
            player(2, 0, 8, 0, "M", 1., 1.),
            player(3, 1, 4, 1, "RD", 1., 1.),
            player(4, 1, 10, 5, "D", 1., 1.),
        ];
        for p in &mut s.players {
            p.giftedness = 2;
        }
        s.players[0].abilities.insert("skill_far_pass".into(), 1);
        s.players[2].wall = true;
        s.actor = 1;
        s.ball = 1;
        s.target = [8, 0];
        let r = snapshot(u32::MAX);
        let mut c = context(&s, &r);
        c.walls[1] = vec![[6, 0]];
        c.wall_members[1] = vec![discipline::WallMember {
            player: 3,
            position: [6, 0],
        }];
        c.players.get_mut(&3).unwrap().wall = false;
        let f = forecast(&s, &r, &c).unwrap();
        let duel = f
            .stages
            .iter()
            .find(|s| s.kind == "wall" && s.rolls.is_some())
            .unwrap();
        assert_eq!(duel.potentials, Some([3, 11]));
    }
    #[test]
    fn stacked_wall_uses_max_counter_not_sum_and_records_zero_before_display_clamp() {
        let s = scene();
        let r = snapshot(0);
        let c = wall_context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.raw.len(), 49); // 2 wall dice + 47 empty-tile jitters
        assert_eq!(f.snapshot.history.last(), Some(&0));
        assert_eq!(f.stages[0].rolls, Some([1, 1]));
        assert!(f.contact_context.walls[1].is_empty());
        assert!(f.contact_context.wall_members[1].is_empty());
        assert!(!f.players[2].wall && !f.players[3].wall);
        assert_ne!(point(&f.players[2]), point(&f.players[3]));
        assert_eq!(f.players[2].energy, 100.);
        assert_eq!(f.players[3].energy, 100.);
    }
    #[test]
    fn wall_skill_only_awards_final_failed_actor_roll_and_never_wall_members() {
        let mut s = scene();
        s.players[0].abilities.insert("skill_far_pass".into(), 3);
        for (i, p) in s.players.iter_mut().enumerate() {
            p.skill_modifiers = Some(SkillModifiers {
                base: if i == 0 { 4. } else { 10. },
                before_weather: 0.,
                after_weather: 0.,
                initial_only: 0.,
                snow_penalty: None,
            });
        }
        let r = snapshot(u32::MAX);
        let mut c = wall_context(&s, &r);
        for n in c.players.values_mut() {
            n.sporting_anger = Some(crate::sporting_anger::State {
                progress: 0.,
                factor: 1.,
                rate: 100.,
                duration_bonus: 0,
                energy_loss: 0.,
            });
        }
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.stages.iter().filter(|s| s.kind == "wall").count(), 2);
        assert_eq!(
            f.contact_context.players[&1]
                .sporting_anger
                .as_ref()
                .unwrap()
                .progress,
            50.
        );
        for id in [2, 3, 4, 5] {
            assert_eq!(
                f.contact_context.players[&id]
                    .sporting_anger
                    .as_ref()
                    .unwrap()
                    .progress,
                0.
            );
        }
    }
    #[test]
    fn failed_wall_consumes_rebound_and_all_dispersal_jitters() {
        let mut s = scene();
        s.players[0].abilities.insert("skill_far_pass".into(), 1);
        let r = snapshot(0);
        let c = wall_context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.raw.len(), 49); // no skill dice; rebound2 + jitter47
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [2, 1]);
        assert_eq!(f.players[2].energy, 100.);
    }
    #[test]
    fn regular_player_cannot_share_a_wall_cell_and_later_interceptor_uses_remaining_budget() {
        let mut s = scene();
        let r = snapshot(0);
        let mut bad = s.clone();
        bad.players[3].wall = false;
        assert!(crate::play_calculator::calculate(&bad).is_err());
        s.players.push(player(6, 1, 6, 3, "D", 1., 1.));
        s.players
            .last_mut()
            .unwrap()
            .abilities
            .insert("skill_intercept".into(), 1);
        s.players[0].abilities.insert("skill_far_pass".into(), 3);
        let c = wall_context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.ball_owner, Some(6));
        assert_eq!(f.raw.len(), 48); // pair2 +46 jitters
    }
    #[test]
    fn wall_rng_ignores_reduced_floor_and_keeps_zero_in_balanced_history() {
        let mut r = snapshot(0);
        r.low_random = 3;
        let mut raw = vec![];
        assert_eq!(r.wall_roll(1, &mut raw), 1);
        assert_eq!(r.history.last(), Some(&0));
        assert_eq!(raw.len(), 1);
        r.balanced = true;
        r.history = vec![0; 20];
        assert_eq!(r.wall_roll(2, &mut raw), 1);
        assert_eq!(r.history.last(), Some(&1));
    }
}
impl Run {
    pub(super) fn wall_skill(
        &mut self,
        a: usize,
        tile: [i32; 2],
        ability: &str,
        counter_ability: Option<&str>,
        counter: &mut u32,
        mask: &mut BTreeSet<u32>,
    ) -> Result<Option<i32>> {
        let team = 1 - self.scene.players[a].team as usize;
        let members: Vec<_> = self.context.wall_members[team]
            .iter()
            .filter(|m| m.position == tile)
            .map(|m| m.player)
            .collect();
        if members.is_empty() {
            if self.context.walls[team].contains(&tile) {
                return Err(
                    "Wall members are missing from the captured state; refresh the running game"
                        .into(),
                );
            }
            return Ok(None);
        }
        let mut f = -1;
        let mut talent = 0;
        let mut v1 = 1;
        for id in &members {
            let i = self
                .scene
                .players
                .iter()
                .position(|p| p.id == *id)
                .ok_or("Missing wall player")?;
            let p = &self.scene.players[i];
            let state = self
                .context
                .players
                .get(id)
                .ok_or("Missing wall player state")?;
            f = f.max(state.luck_bonus - state.weak_skill);
            talent = talent.max(
                counter_ability
                    .and_then(|key| p.abilities.get(key))
                    .copied()
                    .unwrap_or(0) as u32,
            );
            v1 = v1.max(max_roll(crate::crossing::goalkeeper_skill_potential(
                &self.scene,
                p,
            )));
        }
        let level = self.scene.players[a]
            .abilities
            .get(ability)
            .copied()
            .unwrap_or(0) as u32;
        let attempts = level.saturating_sub(*counter).saturating_sub(talent);
        *counter += talent;
        let potential = max_roll(crate::crossing::skill_potential(
            &self.scene,
            &self.scene.players[a],
        ));
        let v0 = self.local_skill_at(a, tile, potential, mask);
        if f != 0 || attempts == 0 {
            let r = if f == -1 {
                2
            } else if f == 2 {
                -1
            } else {
                0
            };
            self.stage(
                "wall",
                a,
                None,
                tile,
                if r > 0 {
                    "Wall weakness grants automatic success"
                } else {
                    "Motivation or counter talents stop the skill at the wall"
                },
            );
            self.skill_result = r;
            return Ok(Some(r));
        }
        let mut last_roll = 0;
        for attempt in 0..attempts {
            *counter += 1;
            let p = &self.scene.players[a];
            let r0 = self.rng.roll(v0, p.giftedness, p.team, &mut self.raw);
            last_roll = r0;
            let r1 = self.rng.wall_roll(v1, &mut self.raw);
            self.stage(
                "wall",
                a,
                None,
                tile,
                format!(
                    "Wall · {} players · attempt {} of {}",
                    members.len(),
                    attempt + 1,
                    attempts
                ),
            );
            let stage = self.stages.last_mut().unwrap();
            stage.rolls = Some([r0, r1]);
            stage.potentials = Some([v0, v1]);
            if r0 >= r1 {
                self.skill_result = 2;
                return Ok(Some(2));
            }
        }
        crate::sporting_anger::loss(&mut self.context, self.scene.players[a].id, v0, last_roll);
        self.skill_result = 0;
        Ok(Some(0))
    }
    pub(super) fn wall_bounce(&mut self, a: usize) -> Result<()> {
        let other = 1 - self.scene.players[a].team as usize;
        let at = *self.context.walls[other]
            .first()
            .ok_or("Missing wall position")?;
        let mut near = vec![];
        let mut far = vec![];
        for x in (at[0] - 2).max(0)..=(at[0] + 2).min(11) {
            for y in (at[1] - 2).max(0)..=(at[1] + 2).min(6) {
                match (x - at[0]).abs().max((y - at[1]).abs()) {
                    1 => near.push([x, y]),
                    2 => far.push([x, y]),
                    _ => {}
                }
            }
        }
        let candidates = if self.rng.float(1., &mut self.raw) < 0.800000011920929 {
            far
        } else {
            near
        };
        if candidates.is_empty() {
            return Err("Wall rebound has no destinations".into());
        }
        let n = self.rng.integer(candidates.len() as u32, &mut self.raw) as usize;
        self.reset_ball_effects()?;
        self.ball = None;
        self.ball_pos = candidates[n];
        self.last_touch = other as u8;
        self.context.ball_hand = false;
        self.context.ball_head = false;
        self.success = false;
        self.native_failed = true;
        self.outcome = if matches!(self.scene.action.as_str(), "precision" | "power") {
            "Shot blocked by the wall"
        } else {
            "Pass blocked by the wall"
        }
        .into();
        self.stage("rebound", a, None, self.ball_pos, self.outcome.clone());
        Ok(())
    }
    pub(super) fn wall_run(&mut self, a: usize) -> Result<()> {
        let team = self.scene.players[a].team;
        self.logic_reset |= !self.context.wall_members[1-team as usize].is_empty();
        let moves = disperse_wall(
            &mut self.scene,
            &mut self.context,
            &mut self.rng,
            &mut self.raw,
            self.ball_pos,
            team,
        )?;
        for (i, tile) in moves {
            self.stage(
                "wall-run",
                i,
                None,
                tile,
                "Wall player returns to the field",
            );
        }
        Ok(())
    }
}
/// Shared execute_wall_run used after skill passes and crosses.
pub(crate) fn disperse_wall(
    scene: &mut Scene,
    context: &mut discipline::Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    ball_pos: [i32; 2],
    team: u8,
) -> Result<Vec<(usize, [i32; 2])>> {
    let other = 1 - team as usize;
    let Some(&at) = context.walls[other].first() else {
        return Ok(vec![]);
    };
    let members = context.wall_members[other].clone();
    if members.is_empty() {
        return Err("Wall members are missing from the captured state".into());
    }
    let mut movements = vec![];
    let mut candidates = vec![];
    for x in (at[0] - 3).max(1)..=(at[0] + 3).min(10) {
        for y in (at[1] - 3).max(0)..=(at[1] + 3).min(6) {
            let tile = [x, y];
            if occupant(scene, tile).is_some() {
                continue;
            }
            let distance = (x - at[0]).abs().max((y - at[1]).abs());
            let base = if tile == ball_pos && distance < 2 {
                0
            } else {
                distance
            };
            let key = base as f32 + rng.float(0.5, raw);
            candidates.push((key, tile));
        }
    }
    // Native float-key sort (game64 0x1401BD150) swaps only strict greater
    // adjacent keys: preserve enumeration order when f32 jitter keys tie.
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    if candidates.len() < members.len() {
        return Err("Not enough destinations for the wall to disperse".into());
    }
    for (member, (_, tile)) in members.iter().zip(candidates) {
        let i = scene
            .players
            .iter()
            .position(|p| p.id == member.player)
            .ok_or("Missing wall player")?;
        set_pos(scene, i, tile);
        scene.players[i].wall = false;
        if let Some(p) = context.players.get_mut(&member.player) {
            p.wall = false;
        }
        movements.push((i, tile));
    }
    context.walls[other].clear();
    context.wall_members[other].clear();
    Ok(movements)
}
