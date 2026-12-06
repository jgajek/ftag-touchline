//! Installed action_kick_out.action_head_kick_out; distinct from ground clearance.
use super::*;
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/clearance.json")).unwrap())
}
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    let d = (a.x - s.target[0]).abs().max((a.y - s.target[1]).abs());
    if s.ball != a.id {
        Some("The ball carrier must perform the header clearance")
    } else if occupant(s, s.target).is_some() || [0, 11].contains(&s.target[0]) {
        Some("Head the ball into an empty tile outside the goal columns")
    } else if d < 1 || d > rules()["head"]["range"].as_f64().unwrap() as i32 {
        Some("Header clearances require an empty tile within two squares")
    } else {
        None
    }
}
pub(super) fn validate(s: &Scene, c: &discipline::Captured) -> Result<()> {
    if !c.ball_head {
        return Err("A header clearance requires aerial possession".into());
    }
    let a = s.players.iter().find(|p| p.id == s.actor).unwrap();
    if let Some(p) = c.ball_reflect {
        if (a.x - p[0]) * (s.target[0] - a.x) + (a.y - p[1]) * (s.target[1] - a.y) > 0 {
            return Err("A reflected ball cannot be headed onward in that direction".into());
        }
    }
    Ok(())
}
impl Run {
    pub(super) fn header_clearance(&mut self, a: usize) -> Result<()> {
        let actor = &self.scene.players[a];
        let p = &rules()["potential"];
        let v = p["base"].as_f64().unwrap() as f32
            + (p["level"].as_f64().unwrap() as f32 * crate::crossing::head_level(actor) as f32)
                * crate::crossing::skill_potential(&self.scene, actor) as f32;
        let v0 = crate::native_math::round(v).max(1.) as u32;
        let r0 = self
            .rng
            .roll(v0, actor.giftedness, actor.team, &mut self.raw);
        self.energy
            .entry(a)
            .or_default()
            .push(rules()["energy"]["d0"].as_f64().unwrap());
        self.stage(
            "header-clearance",
            a,
            None,
            self.scene.target,
            format!("Shared header roll {r0} from potential {v0}"),
        );
        // Only opponents standing on trace_block are tested. There is no gather_df
        // off-route movement, aerial interception or landing-factor draw.
        for tile in trace(point(&self.scene.players[a]), self.scene.target) {
            let Some(d) = occupant(&self.scene, tile)
                .filter(|&d| self.scene.players[d].team != self.scene.players[a].team)
            else {
                continue;
            };
            let v1 = self.potential(d, 2, 1.);
            self.energy
                .entry(d)
                .or_default()
                .push(rules()["defender_energy"].as_f64().unwrap());
            let rolls = self.duel(a, d, [v0, v1], Some(r0), tile);
            if rolls[0] < rolls[1] {
                self.set_ball_effects_hand(d, false)?;
                self.ball = Some(self.scene.players[d].id);
                self.ball_pos = tile;
                self.last_touch = self.scene.players[d].team;
                // Native routine does not mark info.failed or award XP/ratings/stats.
                self.success = false;
                self.outcome = "Header clearance intercepted".into();
                self.stage("possession", d, Some(a), tile, self.outcome.clone());
                return Ok(());
            }
        }
        self.reset_ball_effects()?;
        self.ball = None;
        self.ball_pos = self.scene.target;
        self.last_touch = self.scene.players[a].team;
        self.outcome = "Header cleared into space".into();
        self.stage("loose-ball", a, None, self.ball_pos, self.outcome.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    fn fixture() -> (Scene, Snapshot, discipline::Captured) {
        let s: Scene = serde_json::from_value(serde_json::json!({
         "players":[player(1,0,6,3,"M",1.,10.),player(101,1,9,5,"DF",1.,10.)],
         "actor":1,"ball":1,"target":[8,3],"action":"header_clearance",
         "rng":"normal","weather":"normal","genius_factor":3
        }))
        .unwrap();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.ball_head = true;
        (s, r, c)
    }
    #[test]
    fn empty_landing_uses_one_roll_and_clears_flight_without_scatter_or_rewards() {
        let (s, r, c) = fixture();
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), 1);
        assert_eq!(f.next_index, f.start_index + 1);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [8, 3]);
        assert_eq!(f.outcome, "Header cleared into space");
        assert!(!f.contact_context.ball_head);
        assert!(!f.contact_context.ball_hand);
        assert_eq!(f.players[0].energy, 97.);
        assert_eq!(f.players[1].energy, 100.);
        assert_eq!(f.contact_context.players[&1].position, [6, 3]);
        assert!(f.stages.iter().all(|s| s.rolls.is_none()));
    }
    #[test]
    fn route_defenders_share_the_header_draw_and_ties_favour_clearer() {
        let (mut s, r, _) = fixture();
        s.players[1].x = 7;
        s.players[1].y = 3;
        s.players.push(player(102, 1, 8, 2, "DF", 100., 10.));
        let mut c = context(&s, &r);
        c.ball_head = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.raw.len(), 1); // Def=1 consumes no draw.
        let duel = f.stages.iter().find(|s| s.kind == "duel").unwrap();
        assert_eq!(duel.rolls, Some([1, 1]));
        assert_eq!(f.players[1].energy, 98.);
        assert_eq!(f.players[2].energy, 100.);
        assert_eq!([f.players[2].x, f.players[2].y], [8, 2]); // no off-route DF interception
    }
    #[test]
    fn interception_sets_ground_possession_without_displacing_the_defender() {
        let (mut s, mut r, _) = fixture();
        s.players[1].x = 7;
        s.players[1].y = 3;
        s.players[1].attributes[2] = 100.;
        // MT state word 1 emits a large second draw while the shared header emits zero.
        r.generator.words[1] = u32::MAX;
        let mut c = context(&s, &r);
        c.ball_head = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.ball_owner, Some(101));
        assert_eq!(f.ball_position, [7, 3]);
        assert_eq!(f.last_touch, 1);
        assert!(!f.contact_context.ball_head);
        assert!(!f.contact_context.ball_hand);
        assert_eq!(f.players[0].energy, 97.);
        assert_eq!(f.players[1].energy, 98.);
        assert_eq!(f.outcome, "Header clearance intercepted");
    }
    #[test]
    fn aerial_possession_empty_range_and_reflection_are_required() {
        let (mut s, r, mut c) = fixture();
        c.ball_head = false;
        assert!(forecast(&s, &r, &c)
            .err()
            .unwrap()
            .to_string()
            .contains("aerial"));
        c.ball_head = true;
        c.ball_reflect = Some([5, 3]);
        assert!(forecast(&s, &r, &c)
            .err()
            .unwrap()
            .to_string()
            .contains("reflected"));
        c.ball_reflect = None;
        for target in [[9, 3], [11, 3], [9, 5], [6, 3]] {
            s.target = target;
            assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
        }
        s.target = [4, 3];
        assert!(forecast(&s, &r, &c).is_ok()); // either half, backwards allowed
    }
}

/// action_kick_out_allocate(test=1) deliberately ignores every goalkeeper as
/// a pass recipient; it tests geometry, not whether an interception would win.
pub(super) fn ground_available(s: &Scene, c: &discipline::Captured) -> bool {
    let Some(a) = s.players.iter().find(|p| p.id == s.actor) else {
        return false;
    };
    let r = &c.restarts[a.team as usize];
    if s.ball != a.id || c.ball_head || r.first_move {
        return false;
    }
    let distance = |p: &Footballer| (a.x - p.x).abs().max((a.y - p.y).abs());
    if r.throw_in {
        !s.players.iter().any(|p| {
            p.team == a.team
                && p.id != a.id
                && !aerial::keeper_zone(p)
                && distance(p) <= 1 + a.abilities.get("skill_throw_in").copied().unwrap_or(0) as i32
        })
    } else {
        if !r.corner && (a.x - if a.team == 0 { 0 } else { 11 }).abs() >= 6 {
            return false;
        }
        !s.players.iter().any(|p| {
            if p.team != a.team || p.id == a.id || p.is_goalkeeper() {
                return false;
            }
            let d = distance(p);
            let reflected = c
                .ball_reflect
                .is_some_and(|q| (a.x - q[0]) * (p.x - a.x) + (a.y - q[1]) * (p.y - a.y) > 0);
            (d <= 3 && !reflected) || (2..=5).contains(&d)
        })
    }
}
pub(super) fn parameter(c: &discipline::Captured, team: u8) -> &'static serde_json::Value {
    let r = &c.restarts[team as usize];
    &rules()[if r.throw_in {
        "out"
    } else if r.corner {
        "corner"
    } else {
        "normal"
    }]
}
pub(super) fn ground_reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    let d = (a.x - s.target[0]).abs().max((a.y - s.target[1]).abs());
    if s.ball != a.id {
        Some("The ball carrier must clear the ball")
    } else if !playable_point(s.target)
        || occupant(s, s.target).is_some_and(|i| s.players[i].team == a.team)
    {
        Some("Clear the ball towards a playable empty or opposing tile")
    } else if !(1..=4).contains(&d) {
        Some("Choose a clearance target one to four squares away; the current restart determines the exact range")
    } else {
        None
    }
}
pub(super) fn range(c: &discipline::Captured, a: &Footballer) -> i32 {
    if c.restarts[a.team as usize].throw_in {
        1 + a.abilities.get("skill_throw_in").copied().unwrap_or(0) as i32
    } else {
        parameter(c, a.team)["range"].as_f64().unwrap() as i32
    }
}
pub(super) fn validate_ground(s: &Scene, c: &discipline::Captured) -> Result<()> {
    if !ground_available(s, c) {
        return Err("Clearance is a fallback when no native pass target is available; ordinary clearances also require the defensive half and no opening move or aerial possession".into());
    }
    let a = s.players.iter().find(|p| p.id == s.actor).unwrap();
    let range = range(c, a);
    if (a.x - s.target[0]).abs().max((a.y - s.target[1]).abs()) != range {
        return Err(format!(
            "This clearance must target exactly {range} squares away"
        ));
    }
    Ok(())
}
impl Run {
    pub(super) fn ground_clearance(&mut self, a: usize) -> Result<()> {
        let p = parameter(&self.context, self.scene.players[a].team);
        let range = (self.scene.players[a].x - self.scene.target[0])
            .abs()
            .max((self.scene.players[a].y - self.scene.target[1]).abs());
        if self.context.restarts[self.scene.players[a].team as usize].throw_in {
            self.context
                .players
                .get_mut(&self.scene.players[a].id)
                .ok_or("Missing clearance thrower")?
                .reject_ball = true;
        }
        if p["title"] == "kick_out.out" && range == 1 {
            self.throwin(a)?;
        } else {
            self.ordinary_lofted(a)?;
        }
        Ok(())
    }
    pub(super) fn clearance_scatter(&mut self, a: usize, ratio: f32) -> Result<[i32; 2]> {
        let origin = point(&self.scene.players[a]);
        let choices = ground_scatter_tiles(origin, self.scene.target, ratio);
        if choices.is_empty() {
            return Err("Native ground clearance has no scatter destination".into());
        }
        let i = self.rng.integer(choices.len() as u32, &mut self.raw) as usize;
        Ok(self.aerial_offset(choices[i], true))
    }
}
fn ground_scatter_tiles(origin: [i32; 2], target: [i32; 2], ratio: f32) -> Vec<[i32; 2]> {
    let (inner, outer) = if ratio < 0.4000000059604645f32 {
        (3, 4)
    } else if ratio < 0.800000011920929f32 {
        (2, 2)
    } else {
        (1, 1)
    };
    let d = [
        (target[0] - origin[0]) as f32,
        (target[1] - origin[1]) as f32,
    ];
    let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
    let d = [d[0] / length, d[1] / length];
    let mut out = vec![];
    for x in target[0] - outer..=target[0] + outer {
        for y in target[1] - outer..=target[1] + outer {
            if (x - target[0]).abs().max((y - target[1]).abs()) < inner
                || (x - origin[0]).abs().max((y - origin[1]).abs()) > 3
                || (x - origin[0]) as f32 * d[0] + (y - origin[1]) as f32 * d[1] < 2.
                || !(0..=11).contains(&x)
                || !(-1..=7).contains(&y)
            {
                continue;
            }
            out.push([x, y]);
        }
    }
    out
}

#[cfg(test)]
mod ground_tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    fn fixture() -> (Scene, Snapshot, discipline::Captured) {
        let s:Scene=serde_json::from_value(serde_json::json!({
   "players":[player(1,0,3,3,"M",1.,10.),player(101,1,9,5,"DF",1.,10.)],
   "actor":1,"ball":1,"target":[6,3],"action":"clearance","rng":"normal","weather":"normal","genius_factor":3
  })).unwrap();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.game.tutorial_offside = -1;
        for p in &s.players {
            let n = c.players.get_mut(&p.id).unwrap();
            n.native_patches = Some(vec![]);
            n.attribute_model = Some(crate::match_attributes::NativeAttributes {
                base: p.attributes,
                class: p.class.to_lowercase(),
                tier: 1,
                goalkeeper: p.is_goalkeeper(),
                team: p.team,
                position: point(p),
                team_turn: p.team == 0,
                has_ball: p.id == s.ball,
                ..Default::default()
            });
        }
        (s, r, c)
    }
    #[test]
    fn directional_scatter_rings_keep_native_order_and_thresholds() {
        assert_eq!(
            ground_scatter_tiles([3, 3], [6, 3], 0.9),
            vec![[5, 2], [5, 3], [5, 4], [6, 2], [6, 4]]
        );
        assert_eq!(
            ground_scatter_tiles([3, 3], [6, 3], 0.4),
            vec![[5, 1], [5, 5], [6, 1], [6, 5]]
        );
        assert_eq!(
            ground_scatter_tiles([3, 3], [6, 3], 0.2),
            vec![[5, 0], [5, 6], [6, 0], [6, 6]]
        );
        assert_eq!(
            ground_scatter_tiles([3, 3], [6, 3], 0.8),
            ground_scatter_tiles([3, 3], [6, 3], 0.9)
        );
    }
    #[test]
    fn normal_clearance_rolls_passing_against_150_and_uses_six_energy() {
        let (s, r, c) = fixture();
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [6, 3]);
        assert_eq!(f.players[0].energy, 94.);
        assert_eq!(f.outcome, "Ball cleared into space");
        let d = f.stages.iter().find(|s| s.kind == "delivery").unwrap();
        assert_eq!(d.potentials, Some([10, 150]));
    }
    #[test]
    fn miss_uses_directional_scatter_instead_of_normal_lofted_offsets() {
        let (s, mut r, c) = fixture();
        r.generator.words[1] = u32::MAX;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), 3);
        assert_eq!(f.ball_position, [5, 0]);
        assert!(!f.success);
        assert!(f
            .stages
            .iter()
            .any(|s| s.kind == "scatter" && s.tile == [5, 0]));
    }
    #[test]
    fn fallback_ignores_goalkeepers_but_respects_outfield_passes_and_reflection() {
        let (mut s, r, mut c) = fixture();
        let mut mate = player(2, 0, 4, 3, "GK", 1., 1.);
        s.players.push(mate.clone());
        assert!(ground_available(&s, &c));
        mate.class = "M".into();
        s.players[2] = mate;
        assert!(!ground_available(&s, &c));
        c.ball_reflect = Some([2, 3]);
        assert!(ground_available(&s, &c)); // ground pass points onward; lofted min range is 2
        s.players[2].x = 5;
        assert!(!ground_available(&s, &c)); // lofted allocator doesn't check reflection
        s.players.pop();
        c.ball_reflect = None;
        c.restarts[0].first_move = true;
        assert!(forecast(&s, &r, &c).is_err());
        c.restarts[0].first_move = false;
        c.ball_head = true;
        assert!(forecast(&s, &r, &c).is_err());
        c.ball_head = false;
        s.players[0].x = 6;
        assert!(!ground_available(&s, &c));
    }
    #[test]
    fn range_is_exact_and_corner_clearance_uses_70_without_the_defensive_half_limit() {
        let (mut s, r, mut c) = fixture();
        s.target = [5, 3];
        assert!(forecast(&s, &r, &c).is_err());
        s.players[0].x = 11;
        s.players[0].y = 0;
        s.target = [7, 0];
        c.restarts[0].corner = true;
        c.players.get_mut(&1).unwrap().position = [11, 0];
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(
            f.stages
                .iter()
                .find(|s| s.kind == "delivery")
                .unwrap()
                .potentials,
            Some([10, 70])
        );
    }
    #[test]
    fn throw_fallback_uses_long_throw_range_and_returns_the_taker_without_a_short_delivery_draw() {
        for rank in [0, 2] {
            let (mut s, r, mut c) = fixture();
            s.players[0].x = 3;
            s.players[0].y = -1;
            s.players[0].abilities.insert("skill_throw_in".into(), rank);
            s.target = [3, rank as i32];
            c.restarts[0].throw_in = true;
            c.players.get_mut(&1).unwrap().position = [3, -1];
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.raw.len(), if rank == 0 { 0 } else { 2 });
            assert_eq!(f.players[0].energy, 94.);
            assert_eq!(
                [f.players[0].x, f.players[0].y],
                if rank == 0 { [2, 0] } else { [3, 0] }
            );
            assert_eq!(f.ball_position, s.target);
            assert_eq!(f.ball_owner, None);
            s.players[1].team = 0;
            s.players[1].x = 3;
            s.players[1].y = 0;
            assert!(!ground_available(&s, &c));
        }
    }
    #[test]
    fn clearance_delivery_uses_default_xp_and_throw_rating_not_the_lofted_award() {
        for mode in ["normal", "short", "long", "corner"] {
            let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_head_play", 1.);
            s.action = "clearance".into();
            s.actor = 2;
            s.ball = 2;
            let origin = match mode {
                "short" | "long" => [3, -1],
                "corner" => [11, 0],
                _ => [3, 3],
            };
            s.target = match mode {
                "short" => [3, 0],
                "long" => [3, 2],
                "corner" => [7, 0],
                _ => [6, 3],
            };
            c.restarts[0].ball_slot = 1;
            c.restarts[1].ball_slot = -1;
            c.ball_position = origin;
            c.game.tutorial_offside = -1;
            c.restarts[0].throw_in = matches!(mode, "short" | "long");
            c.restarts[0].corner = mode == "corner";
            for p in &mut s.players {
                let pos = if p.id == 2 {
                    origin
                } else if p.id == 1 {
                    [0, 3]
                } else if p.id == 3 {
                    [if mode == "corner" { 1 } else { 10 }, 0]
                } else if p.id == 4 {
                    [if mode == "corner" { 1 } else { 10 }, 6]
                } else {
                    [9, (p.id - 101) as i32]
                };
                p.x = pos[0];
                p.y = pos[1];
                c.players.get_mut(&p.id).unwrap().position = pos;
                if p.id == 2 {
                    p.abilities
                        .insert("skill_throw_in".into(), if mode == "long" { 2 } else { 0 });
                }
            }
            let before = c.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .active
                .iter()
                .find(|p| p.field_id == 2)
                .unwrap()
                .clone();
            let f = forecast(&s, &snapshot(0), &c).unwrap();
            let after = f.contact_context.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .active
                .iter()
                .find(|p| p.field_id == 2)
                .unwrap();
            assert_eq!(
                after.class_exp.iter().sum::<f32>() - before.class_exp.iter().sum::<f32>(),
                if mode == "short" { 0. } else { 1. },
                "{mode}"
            );
            assert_eq!(
                after.success_count - before.success_count,
                if mode == "short" { 0. } else { 0.5 },
                "{mode}"
            );
        }
    }
    #[test]
    fn intercepted_clearance_keeps_delivery_reward_and_uses_throw_interception_rating() {
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_head_play", 1.);
        s.action = "clearance".into();
        s.actor = 2;
        s.ball = 2;
        s.target = [6, 3];
        c.restarts[0].ball_slot = 1;
        c.restarts[1].ball_slot = -1;
        c.ball_position = [3, 3];
        c.game.tutorial_offside = -1;
        for p in &mut s.players {
            let pos = match p.id {
                2 => [3, 3],
                1 => [0, 3],
                3 => [10, 0],
                4 => [10, 6],
                103 => [5, 3],
                _ => [9, (p.id - 101) as i32],
            };
            p.x = pos[0];
            p.y = pos[1];
            c.players.get_mut(&p.id).unwrap().position = pos;
        }
        let initial = |side: usize, id| {
            c.restarts[side]
                .roster
                .as_ref()
                .unwrap()
                .active
                .iter()
                .find(|p| p.field_id == id)
                .unwrap()
                .clone()
        };
        let a = initial(0, 2);
        let d = initial(1, 103);
        let f = forecast(&s, &snapshot(0), &c).unwrap();
        assert_eq!(f.raw.len(), 5);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.ball_position, [4, 3]);
        assert!(!f.success);
        let player = |side: usize, id| {
            f.contact_context.restarts[side]
                .roster
                .as_ref()
                .unwrap()
                .active
                .iter()
                .find(|p| p.field_id == id)
                .unwrap()
        };
        assert_eq!(
            player(0, 2).class_exp.iter().sum::<f32>() - a.class_exp.iter().sum::<f32>(),
            1.
        );
        assert_eq!(player(0, 2).success_count - a.success_count, 0.5);
        assert_eq!(
            player(1, 103).class_exp.iter().sum::<f32>() - d.class_exp.iter().sum::<f32>(),
            5.
        );
        assert_eq!(player(1, 103).success_count - d.success_count, 1.);
    }
    #[test]
    fn throw_clearance_range_selects_native_reception_effect_and_followup_restriction() {
        // action_kick_out sets out_mode=(range==1), independently of its
        // allow_offside=1 argument. A longer throw clearance uses the normal
        // aerial delivery and penalizes even an opposing player receiving it.
        for rank in [0, 2] {
            let (mut s, r, mut c) = fixture();
            s.players[0].x = 3;
            s.players[0].y = -1;
            s.players[0].abilities.insert("skill_throw_in".into(), rank);
            s.target = [3, rank as i32];
            s.players[1].x = s.target[0];
            s.players[1].y = s.target[1];
            c.restarts[0].throw_in = true;
            c.ball_position = [3, -1];
            for p in &s.players {
                let n = c.players.get_mut(&p.id).unwrap();
                n.position = point(p);
                n.attribute_model.as_mut().unwrap().position = point(p);
            }
            let before = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.ball_owner, Some(101));
            assert_eq!(f.raw.len(), if rank == 0 { 0 } else { 2 });
            assert!(!f.contact_context.ball_head);
            assert!(!f.contact_context.ball_hand);
            let patch = f.contact_context.players[&101]
                .native_patches
                .as_ref()
                .unwrap()
                .iter()
                .find(|p| p.id == "lofted_pass");
            if rank == 0 {
                assert!(patch.is_none());
            } else {
                let patch = patch.unwrap();
                assert_eq!(patch.attribute_delta, [0., 0., 0., -10.]);
                assert_eq!(patch.action_age, Some(1));
                s.players = f.players;
                s.actor = 101;
                s.ball = 101;
                s.action = "precision".into();
                s.target = [0, 3];
                let error = forecast(&s, &f.snapshot, &f.contact_context).err().unwrap();
                assert!(error.contains("lofted-pass effect"), "{error}");
            }
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
        }
    }
    #[test]
    fn receiving_an_accurate_clearance_inserts_native_control_effect_even_though_offside_is_allowed(
    ) {
        let (mut s, r, mut c) = fixture();
        s.players[1].x = 6;
        s.players[1].y = 3;
        c.players.get_mut(&101).unwrap().position = [6, 3];
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.ball_owner, Some(101));
        assert!(!f.contact_context.ball_head);
        assert!(f.contact_context.players[&101]
            .native_patches
            .as_ref()
            .unwrap()
            .iter()
            .any(|p| p.id == "lofted_pass"));
    }
}
