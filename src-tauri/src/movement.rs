//! Native action_move.action_flank_capture and action_evade.action_evade2.
//! The primary and campaign generators are cloned; no game memory is modified.
use crate::{discipline, draw_forecast::Snapshot, format::Result, play_calculator::*};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
#[path = "aerial.rs"]
mod aerial;
#[path = "aggressive_tackle.rs"]
mod aggressive_tackle;
#[path = "am_feint.rs"]
mod am_feint;
#[path = "ball_skills.rs"]
mod ball_skills;
#[path = "clearance.rs"]
mod clearance;
#[path = "goalkeeper_capture.rs"]
mod goalkeeper_capture;
#[path = "ground_pass.rs"]
mod ground_pass;
#[path = "kick_away.rs"]
mod kick_away;
#[path = "ordinary_lofted.rs"]
mod ordinary_lofted;
#[path = "ordinary_movement.rs"]
mod ordinary_movement;
#[path = "ordinary_shots.rs"]
mod ordinary_shots;
#[path = "ordinary_shot_matchup.rs"]
mod ordinary_shot_matchup;
pub use ordinary_shot_matchup::{precision_routes,power_routes,PrecisionRoute,PowerRoute,ShotBlocker,finishing_reserves,FinishingReserve};
#[path = "ordinary_pass_matchup.rs"]
mod ordinary_pass_matchup;
pub use ordinary_pass_matchup::{ground_routes,GroundRoute,PassRecipient};
#[path = "passing_skills.rs"]
mod passing_skills;
#[path = "position_swap.rs"]
mod position_swap;
#[path = "special_skills.rs"]
mod special_skills;
#[path="finishing_skill_matchup.rs"]
mod finishing_skill_matchup;
pub use finishing_skill_matchup::{finishing_skill_matchups,FinishingSkillMatchup};
pub use special_skills::{SkillBudget,SkillGate};
#[path = "support_actions.rs"]
mod support_actions;
#[path = "walls.rs"]
mod walls;
pub(crate) use walls::disperse_wall;

#[derive(Debug, Serialize)]
pub struct Stage {
    pub kind: String,
    pub actor: u32,
    pub opponent: Option<u32>,
    pub tile: [i32; 2],
    pub rolls: Option<[u32; 2]>,
    pub potentials: Option<[u32; 2]>,
    pub detail: String,
    pub contact: Option<discipline::Resolution>,
}
#[derive(Serialize)]
pub struct Replay {
    pub native_logic:crate::native_ai_runtime::Resets,
    pub outcome: String,
    pub success: bool,
    pub stages: Vec<Stage>,
    pub players: Vec<Footballer>,
    pub ball_owner: Option<u32>,
    pub ball_position: [i32; 2],
    pub last_touch: u8,
    pub unavailable: BTreeSet<u32>,
    pub snapshot: Snapshot,
    pub contact_context: discipline::Captured,
    pub raw: Vec<u32>,
    pub campaign_raw: Vec<u32>,
    pub changes: Vec<crate::field_match_reload::Processed>,
    pub start_index: u32,
    pub next_index: u32,
    pub warnings: Vec<String>,
}

/// action.trace_block: the native tie direction and intermediate goal-column clamp.
pub fn trace(a: [i32; 2], b: [i32; 2]) -> Vec<[i32; 2]> {
    traced(a, b, true)
}
fn trace_out(a: [i32; 2], b: [i32; 2]) -> Vec<[i32; 2]> {
    traced(a, b, false)
}
fn traced(a: [i32; 2], b: [i32; 2], clamp: bool) -> Vec<[i32; 2]> {
    let mut p = a;
    let d = [(b[0] - a[0]).abs(), (b[1] - a[1]).abs()];
    let sign = [(b[0] - a[0]).signum(), (b[1] - a[1]).signum()];
    let major = usize::from(d[1] > d[0]);
    let minor = 1 - major;
    let mut error = 2 * d[minor] - d[major];
    let mut out = vec![];
    for _ in 0..d[major] {
        if error >= 0 {
            p[minor] += sign[minor];
            error -= 2 * d[major];
        }
        p[major] += sign[major];
        error += 2 * d[minor];
        out.push(p);
    }
    let n = out.len();
    for p in out.iter_mut().take(n.saturating_sub(1)) {
        if clamp {
            p[0] = p[0].clamp(1, 10);
        }
    }
    out
}
pub fn winger_target(a: &Footballer) -> Option<[i32; 2]> {
    let (mut start, mut end) = match a.class.as_str() {
        "RF" => ([10, 6], [10, 4]),
        "LF" => ([10, 0], [10, 2]),
        _ => return None,
    };
    if a.team == 1 {
        start = [11 - start[0], 6 - start[1]];
        end = [11 - end[0], 6 - end[1]];
    }
    (point(a) == start).then_some(end)
}
fn occupant(s: &Scene, tile: [i32; 2]) -> Option<usize> {
    if cfg!(feature="native-opposing-occupancy") {return crate::play_calculator::action_map_occupant(s,tile);}
    s.players.iter().position(|p| !p.wall && point(p) == tile)
}
fn set_pos(s: &mut Scene, i: usize, tile: [i32; 2]) {
    s.players[i].x = tile[0];
    s.players[i].y = tile[1];
}
fn available(c: &discipline::Captured, id: u32) -> bool {
    !c.players
        .get(&id)
        .is_some_and(|p| p.unavailable || p.card == 2)
}

#[derive(Clone)]
struct Group {
    leader: usize,
    tile: [i32; 2],
    defence: f64,
}
fn groups(s: &Scene, a: usize) -> Vec<Group> {
    let p = &s.players[a];
    // gather_df only attacks toward the opposing goal.
    if (s.target[0] - p.x) * if p.team == 0 { 1 } else { -1 } <= 0 {
        return vec![];
    }
    let path = trace(point(p), s.target);
    let inner = &path[1..path.len() - 1];
    let mut used: BTreeSet<usize> = inner
        .iter()
        .filter_map(|t| occupant(s, *t))
        .filter(|&i| s.players[i].team != p.team)
        .collect();
    let mut result = vec![];
    for &tile in inner {
        if occupant(s, tile).is_some() {
            continue;
        }
        let candidates: Vec<_> = s
            .players
            .iter()
            .enumerate()
            .filter(|(i, d)| {
                d.team != p.team
                    && !used.contains(i)
                    && !d.wall
                    && (d.x - tile[0]).abs().max((d.y - tile[1]).abs()) <= 1
            })
            .map(|(i, _)| i)
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let mut leader = candidates[0];
        let mut defence = 0f32;
        for &i in &candidates {
            used.insert(i);
            let d = &s.players[i];
            let l = &s.players[leader];
            let value = (crate::native_math::effective_attribute(
                d.attributes[2],
                d.post_condition_attributes[2],
                d.energy,
                &s.weather,
                2,
            ) / 100.) as f32
                * 0.3;
            if d.energy > l.energy || (d.energy == l.energy && value > defence) {
                leader = i;
            }
            defence += value;
        }
        result.push(Group {
            leader,
            tile,
            defence: defence as f64 * 100.,
        });
    }
    result
}
/// Context-dependent action and destination checks shared by replay and search.
/// Native skill_pass_forward_allocate excludes breach_wall[0].p0.
pub(crate) fn target_restriction(s: &Scene, c: &discipline::Captured) -> Option<&'static str> {
    target_restriction_impl(s, c, false)
}
fn target_restriction_impl(s: &Scene, c: &discipline::Captured, native_control: bool) -> Option<&'static str> {
    let team = s.players.iter().find(|p| p.id == s.actor)?.team as usize;
    let restart = &c.restarts[team];
    if let Some(reason) = crate::turns::opening_skill_reason(&s.action, c, team as u8) {
        return Some(reason);
    }
    if matches!(s.action.as_str(), "hold" | "dribble")
        && !(native_control && s.action == "hold")
        && (c.ball_head || restart.first_move || restart.free_kick || restart.corner)
    {
        return Some(if s.action == "hold" {
            "Holding the ball is unavailable during aerial possession, the opening move or this restart"
        } else {
            "Dribbling is unavailable during aerial possession, the opening move or this restart"
        });
    }
    let player = c.players.get(&s.actor);
    if s.action == "hold"
        && player.is_some_and(|p| {
            p.native_patches
                .as_ref()
                .is_some_and(|p| p.iter().any(|p| p.id == "pressing_target"))
        })
    {
        return Some("Pressing prevents the ball carrier from holding the ball");
    }
    if matches!(s.action.as_str(), "dribble" | "flankrun" | "breakin")
        && player.is_some_and(|p| p.movement_blocked)
    {
        return Some("Aggressive pressing prevents this player from running with the ball");
    }
    if s.action == "layoff" && c.walls[1 - team].first() == Some(&s.target) {
        Some("Layoff Pass cannot move its receiver onto the defending wall square")
    } else {
        None
    }
}
pub(crate) fn ground_clearance_range(c: &discipline::Captured, a: &Footballer) -> i32 {
    clearance::range(c, a)
}
pub(crate) fn ground_clearance_available(s: &Scene, c: &discipline::Captured) -> bool {
    clearance::ground_available(s, c)
}
pub fn calculate(s: &Scene, a: &Footballer) -> Analysis {
    let reason = if s.action == "kickaway" {
        kick_away::reason(s, a)
    } else if s.action == "clearance" {
        clearance::ground_reason(s, a)
    } else if s.action == "header_clearance" {
        clearance::reason(s, a)
    } else if s.action == "am_feint" {
        am_feint::reason(s, a)
    } else if s.action == "hard_tackle" {
        aggressive_tackle::reason(s, a)
    } else if s.action == "swap" {
        position_swap::reason(s, a)
    } else if matches!(s.action.as_str(), "hold" | "pressing" | "end_turn") {
        support_actions::reason(s, a)
    } else if s.action == "move" {
        crate::movement_range::reason(s, a, false)
    } else if s.action == "dribble" {
        ordinary_movement::reason(s, a)
    } else if matches!(s.action.as_str(), "longpass" | "layoff") {
        passing_skills::reason(s, a)
    } else if matches!(s.action.as_str(), "feint" | "nutmeg" | "cannon") {
        ball_skills::reason(s, a)
    } else if s.action == "rollup" {
        let owner = s.players.iter().find(|p| p.id == s.ball).unwrap();
        let beyond = [
            owner.x + (owner.x - a.x).signum(),
            owner.y + (owner.y - a.y).signum(),
        ];
        if a.abilities.get("skill_roll_up").copied().unwrap_or(0) == 0 {
            Some("This player has not learned Slide Tackle")
        } else if aerial::keeper_zone(a) {
            Some("The goalkeeper cannot use Slide Tackle in the protected area")
        } else if s.target != point(owner) && !playable_point(s.target) {
            Some("Extended Slide Tackle must land on a playable field square or the goal")
        } else if s.target != point(owner) && (s.target != beyond || occupant(s, beyond).is_some())
        {
            Some("Target the ball carrier or the empty tile immediately beyond them")
        } else {
            None
        }
    } else if s.action == "throwin" {
        let receiver = s.players.iter().find(|p| point(p) == s.target);
        let d = (a.x - s.target[0]).abs().max((a.y - s.target[1]).abs());
        if ![-1, 0, 6, 7].contains(&a.y) {
            Some("A throw-in starts at the touchline")
        } else if !receiver
            .is_some_and(|p| p.id != a.id && p.team == a.team && !aerial::keeper_zone(p))
        {
            Some("Choose a teammate outside the goalkeeper's protected area")
        } else if d < 1 || d > 1 + a.abilities.get("skill_throw_in").copied().unwrap_or(0) as i32 {
            Some("The throw is beyond this player's Long Throw range")
        } else {
            None
        }
    } else if s.action == "olympic" {
        if a.abilities.get("skill_corner_maple").copied().unwrap_or(0) == 0 {
            Some("This player has not learned Olympic kick")
        } else if point(a)
            != [
                if a.team == 0 { 11 } else { 0 },
                if a.y < 3 { 0 } else { 6 },
            ]
            || s.target != [if a.team == 0 { 11 } else { 0 }, 3]
        {
            Some("An Olympic kick starts from the attacking corner and targets the opposing goal")
        } else {
            None
        }
    } else if s.action == "breakin" {
        if winger_target(a) != Some(s.target) {
            Some("An inside break-in starts from the winger's attacking corner and moves two tiles inward")
        } else if s
            .players
            .iter()
            .any(|p| point(p) == s.target && p.team == a.team)
        {
            Some(FRIENDLY_BREAKIN_DESTINATION)
        } else {
            None
        }
    } else if !crate::movement_range::flank_capture(point(a), s.target) {
        Some("Choose a destination three or four squares along the same flank")
    } else {
        crate::movement_range::reason(s, a, true)
    };
    if let Some(r) = reason {
        return invalid(r);
    }
    // No percentage is claimed for a branching sequence with reroutes and contact checks.
    Analysis{legal:true,reason:"Native action sequence".into(),outcomes:vec![Outcome{label:"See seeded sequence in Draws".into(),probability:0.,player:None}],contests:vec![],route:trace(point(a),s.target),success:0.,notes:vec!["The Draws tab replays the movement sequence, including reroutes, loose balls and contact checks. No independent-roll percentage is supplied for this branching action.".into()],effective_attributes:s.players.iter().map(|p|(p.id,p.attributes)).collect()}
}

const FRIENDLY_BREAKIN_DESTINATION: &str = "The destination cannot contain a teammate";

struct Run {
    plan_failed:bool,
    logic_reset:bool,
    attribute_cache: BTreeMap<u32, [f64; 4]>,
    stop_reaction: bool,
    native_failed: bool,
    skill_result: i32,
    offside: bool,
    goal: bool,
    scored_by: Option<u32>,
    pending_free_kick: Option<u8>,
    pending_penalty: Option<u8>,
    pending_changes: Option<crate::field_match_reload::ProcessOptions>,
    victim_link_id: Option<u32>,
    changes: Vec<crate::field_match_reload::Processed>,
    scene: Scene,
    rng: Snapshot,
    context: discipline::Captured,
    stages: Vec<Stage>,
    raw: Vec<u32>,
    campaign_raw: Vec<u32>,
    energy: BTreeMap<usize, Vec<f64>>,
    ball: Option<u32>,
    ball_pos: [i32; 2],
    last_touch: u8,
    outcome: String,
    success: bool,
}
fn current_attributes(s: &Scene) -> BTreeMap<u32, [f64; 4]> {
    s.players
        .iter()
        .map(|p| {
            (
                p.id,
                std::array::from_fn(|a| {
                    crate::native_math::effective_attribute(
                        p.attributes[a],
                        p.post_condition_attributes[a],
                        p.energy,
                        &s.weather,
                        a,
                    )
                }),
            )
        })
        .collect()
}
impl Run {
    fn experience(&mut self, i: usize, title: &str, success: u8) -> Result<()> {
        crate::action_progress::experience(
            &mut self.context,
            self.scene.players[i].id,
            title,
            success,
            None,
        )?;
        Ok(())
    }
    fn flush_experience(&mut self, i: Option<usize>) -> Result<()> {
        crate::action_progress::clear_learning(
            &mut self.context,
            i.map(|i| self.scene.players[i].id),
        )
    }
    fn score_success(&mut self, i: usize, amount: f32) -> Result<()> {
        crate::action_progress::success(&mut self.context, self.scene.players[i].id, amount)
    }
    fn save_score(&mut self, i: usize) -> Result<()> {
        crate::action_progress::save_score(
            &mut self.context,
            self.scene.players[i].id,
            self.scene.target,
        )
    }
    fn save_stat(&mut self, i: usize) -> Result<()> {
        crate::action_progress::save_stat(
            &mut self.context,
            self.scene.players[i].id,
            point(&self.scene.players[i]),
        )
    }
    fn tackle_stat(&mut self, i: usize) -> Result<()> {
        crate::action_progress::tackle(&mut self.context, self.scene.players[i].id)
    }
    fn score_goal(&mut self, i: usize) -> Result<()> {
        let id = self.scene.players[i].id;
        crate::action_progress::goal(&mut self.context, id, true)?;
        self.scored_by = Some(id);
        self.goal = true;
        Ok(())
    }
    fn set_ball_effects(&mut self, target: usize) -> Result<()> {
        self.set_ball_effects_hand(target, true)
    }
    fn set_ball_effects_hand(&mut self, target: usize, hand: bool) -> Result<()> {
        let before: BTreeMap<_, _> = self
            .context
            .players
            .iter()
            .map(|(id, n)| (*id, n.native_patches.as_ref().map(Vec::len)))
            .collect();
        let team = self
            .scene
            .players
            .iter()
            .find(|p| p.id == self.scene.actor)
            .unwrap()
            .team;
        let effects =
            crate::possession::set_ball(&mut self.scene, &mut self.context, target, hand, team)?;
        for e in effects {
            if let Some(i) = e.target {
                let p = &self.scene.players[i];
                if before[&p.id]
                    != self.context.players[&p.id]
                        .native_patches
                        .as_ref()
                        .map(Vec::len)
                {
                    // Only update_man targets may refresh frozen attributes.
                    // Other players retain their pre-passive-energy cache.
                    self.attribute_cache.insert(
                        p.id,
                        std::array::from_fn(|a| {
                            crate::native_math::effective_attribute(
                                p.attributes[a],
                                p.post_condition_attributes[a],
                                p.energy,
                                &self.scene.weather,
                                a,
                            )
                        }),
                    );
                }
            }
            let tile = point(&self.scene.players[e.player]);
            self.stage("action-effect", e.player, e.target, tile, e.detail);
        }
        Ok(())
    }
    fn reset_ball_effects(&mut self) -> Result<()> {
        for e in crate::possession::reset_ball(&self.scene, &mut self.context)? {
            let tile = point(&self.scene.players[e.player]);
            self.stage("action-effect", e.player, e.target, tile, e.detail);
        }
        Ok(())
    }
    fn effective(&self, i: usize, attr: usize) -> f64 {
        let p = &self.scene.players[i];
        if let Some(n) = self
            .context
            .players
            .get(&p.id)
            .filter(|n| n.attribute_additions.iter().any(|v| *v != 0.))
        {
            if let Some(values) = crate::turn_patches::attributes(
                p,
                n,
                &self.scene.weather,
                self.ball,
                self.scene
                    .players
                    .iter()
                    .find(|p| p.id == self.scene.actor)
                    .unwrap()
                    .team,
                self.context.game.teams[p.team as usize].red_cards,
            ) {
                return values[attr];
            }
        }
        let extra = self
            .context
            .players
            .get(&p.id)
            .map(|n| n.attribute_additions[attr])
            .unwrap_or(0.);
        // check_skill changes energy directly; it does not call update_man.
        // Ordinary attribute values stay frozen until deferred use_energy.
        crate::native_math::add_attributes(self.attribute_cache[&p.id][attr], extra)
    }
    fn potential(&self, i: usize, attr: usize, factor: f64) -> u32 {
        crate::native_math::attribute_roll(self.effective(i, attr), factor)
    }
    fn tackle(&mut self, a: usize, callback_actor: Option<usize>) -> Result<()> {
        let d = self
            .scene
            .players
            .iter()
            .position(|p| p.id == self.scene.ball)
            .unwrap();
        let from = point(&self.scene.players[a]);
        let at = point(&self.scene.players[d]);
        let captor = callback_actor.unwrap_or(a);
        let keeper = goalkeeper_capture::is_variant(&self.scene, a);
        let title = if keeper {
            "action_capture_gk"
        } else {
            "action_capture"
        };
        self.energy.insert(
            a,
            vec![if from == at { 0. } else if from[0] != at[0] && from[1] != at[1] {
                6.
            } else {
                8.
            }],
        );
        self.energy.insert(d, vec![3.]);
        let p = &self.scene.players[a];
        let bonus = self
            .context
            .players
            .get(&p.id)
            .map_or(0., |p| p.capture_bonus);
        let v = [
            crate::native_math::attribute_roll(
                crate::native_math::add_attributes(self.effective(a, 2), bonus),
                1.,
            ),
            self.potential(d, 3, 1.),
        ];
        // check_capture_mate uses info.param for v0, but execute's man and
        // make_roll use info.map[p0].param. Keep the selected actor separate.
        let rolls = self.duel(captor, d, v, None, at);
        if rolls[0] >= rolls[1] {
            self.score_success(captor, 1.)?;
            self.tackle_stat(captor)?;
            self.experience(captor, title, 2)?;
            self.experience(d, title, 0)?;
            self.set_ball_effects(captor)?;
            if keeper {
                self.ball_pos = from;
            } else {
                set_pos(&mut self.scene, captor, at);
                set_pos(&mut self.scene, d, from);
                self.ball_pos = at;
            }
            self.ball = Some(self.scene.players[captor].id);
            self.last_touch = self.scene.players[captor].team;
            self.outcome = "Ball won".into();
            self.flush_experience(None)?;
            if keeper {
                let mut moves = vec![];
                let other = 1 - self.scene.players[a].team;
                crate::turns::clear_gate(&mut self.scene, &self.context, other, None, &mut moves)?;
                for m in moves {
                    self.stage(
                        "keeper-clear",
                        m.player,
                        None,
                        m.tile,
                        "Opponent clears the area after the goalkeeper wins possession",
                    );
                }
            }
        } else {
            self.success = false;
            self.outcome = "Tackle failed".into();
            let foul = self.contact(captor, d, title, false, None)?;
            self.native_failed = !foul;
            self.experience(captor, title, 0)?;
            self.experience(d, title, 2)?;
            self.flush_experience(None)?;
        }
        if keeper {
            let team = self.scene.players[a].team;
            self.context.restarts[team as usize].capture_gk_used = Some(true);
            crate::turns::reverse_action(&mut self.context, team)?;
            self.stage(
                "goalkeeper-tackle",
                a,
                Some(d),
                self.ball_pos,
                "Goalkeeper tackle refunds time and action points; the team allowance is now used",
            );
        }
        Ok(())
    }
    fn stage(
        &mut self,
        kind: &str,
        a: usize,
        d: Option<usize>,
        tile: [i32; 2],
        detail: impl Into<String>,
    ) {
        self.stages.push(Stage {
            kind: kind.into(),
            actor: self.scene.players[a].id,
            opponent: d.map(|i| self.scene.players[i].id),
            tile,
            rolls: None,
            potentials: None,
            detail: detail.into(),
            contact: None,
        });
    }
    fn duel(
        &mut self,
        a: usize,
        d: usize,
        v: [u32; 2],
        shared: Option<u32>,
        tile: [i32; 2],
    ) -> [u32; 2] {
        let r = self.duel_rolls(a, d, v, shared, tile);
        crate::sporting_anger::duel(
            &mut self.context,
            [self.scene.players[a].id, self.scene.players[d].id],
            v,
            r,
        );
        r
    }
    fn duel_rolls(
        &mut self,
        a: usize,
        d: usize,
        v: [u32; 2],
        shared: Option<u32>,
        tile: [i32; 2],
    ) -> [u32; 2] {
        let p = &self.scene.players[a];
        let q = &self.scene.players[d];
        let r0 = shared.unwrap_or_else(|| self.rng.roll(v[0], p.giftedness, p.team, &mut self.raw));
        let r1 = self.rng.roll(v[1], q.giftedness, q.team, &mut self.raw);
        self.stage(
            "duel",
            a,
            Some(d),
            tile,
            format!(
                "{} wins the duel",
                self.scene.players[if r0 >= r1 { a } else { d }].name
            ),
        );
        let stage = self.stages.last_mut().unwrap();
        stage.rolls = Some([r0, r1]);
        stage.potentials = Some(v);
        [r0, r1]
    }
    fn contact(
        &mut self,
        off: usize,
        vic: usize,
        title: &str,
        movement: bool,
        gate: Option<f32>,
    ) -> Result<bool> {
        let p = self.scene.players[off].clone();
        let q = self.scene.players[vic].clone();
        let mut offender = self
            .context
            .players
            .get(&p.id)
            .cloned()
            .ok_or("Missing native offender state; refresh the running game")?;
        let mut victim = self
            .context
            .players
            .get(&q.id)
            .cloned()
            .ok_or("Missing native victim state; refresh the running game")?;
        offender.position = point(&p);
        victim.position = point(&q);
        offender.energy = p.energy as f32;
        victim.energy = q.energy as f32;
        let result = if off == vic {
            if title != "action_capture" || movement || gate.is_some() {
                return Err("Unsupported native self-contact callback".into());
            }
            let result = discipline::resolve_self_capture(
                &mut self.context.game, &mut offender, &mut self.rng, &mut self.raw,
                &mut || Ok(self.context.campaign_generator.float(1., &mut self.campaign_raw)),
            )?;
            victim = offender.clone();
            result
        } else { discipline::resolve(
            &mut self.context.game,
            &mut offender,
            &mut victim,
            title,
            movement,
            gate,
            &mut self.rng,
            &mut self.raw,
            &mut || {
                Ok(self
                    .context
                    .campaign_generator
                    .float(1., &mut self.campaign_raw))
            },
        )? };
        // execute_violation awards the restart to !p0.team, even if both
        // callback references alias one player. Injury storage still uses p1.
        let restart_team = 1 - p.team;
        let foul = result.foul;
        if result.injured {
            if let Some(roster) = self.context.restarts[q.team as usize].roster.as_mut() {
                roster.insert_injury(
                    q.id,
                    result
                        .recovery_days
                        .ok_or("Missing native injury recovery")?,
                    result
                        .injury_duration
                        .ok_or("Missing native injury duration")?,
                    result.injury_energy,
                )?;
            }
        }
        if result.card != 0 {
            if let Some(roster) = self.context.restarts[p.team as usize].roster.as_mut() {
                roster.insert_card(p.id, result.card, result.suspension)?;
            }
            crate::match_notification::card(
                &mut self.context.campaign_generator, &mut self.campaign_raw,
            );
        }
        if foul {
            crate::action_progress::violation(&mut self.context, p.team as usize,
                result.restart == "Penalty")?;
            crate::action_progress::team_stat(
                &mut self.context,
                p.team as usize,
                "violation_count",
                1.,
            )?;
            self.stop_reaction = true;
            self.pending_changes = Some(crate::field_match_reload::ProcessOptions {
                affected_team: restart_team,
                card: offender.card,
                injury: result.injured,
            });
            self.victim_link_id = self.context.restarts[q.team as usize]
                .roster
                .as_ref()
                .and_then(|r| r.active.iter().find(|m| m.field_id == q.id))
                .map(|m| m.link_id);
            self.outcome = result.restart.clone();
            self.success = false;
            self.ball = Some(q.id);
            self.ball_pos = point(&q);
            if result.restart == "Penalty" {
                self.pending_penalty = Some(restart_team);
            }
            if result.restart == "Free kick"
                && crate::free_kicks::available(&self.scene, &self.context)
            {
                self.pending_free_kick = Some(restart_team);
                crate::possession::reset_position(
                    &mut self.scene,
                    &self.context,
                    &mut self.rng,
                    &mut self.raw,
                    off,
                    false,
                );
                self.ball = None;
                self.reset_ball_effects()?;
                self.context.ball_hand = false;
                self.context.ball_head = false;
                crate::possession::reset_position(
                    &mut self.scene,
                    &self.context,
                    &mut self.rng,
                    &mut self.raw,
                    vic,
                    true,
                );
                let mut reset_players = vec![(off, point(&p)), (vic, point(&q))];
                // execute_violation also returns the offending team's slot0
                // keeper, even when that keeper did not participate in contact.
                let keeper_id = p.team as u32 * 100 + 1;
                if let Some(gk) = self.scene.players.iter().position(|p| p.id == keeper_id) {
                    if self
                        .context
                        .players
                        .get(&keeper_id)
                        .is_some_and(|n| n.role.as_deref() == Some("gk"))
                    {
                        if gk != off && gk != vic {
                            reset_players.push((gk, point(&self.scene.players[gk])));
                        }
                        crate::possession::reset_position(
                            &mut self.scene,
                            &self.context,
                            &mut self.rng,
                            &mut self.raw,
                            gk,
                            false,
                        );
                    }
                }
                offender.position = point(&self.scene.players[off]);
                victim.position = point(&self.scene.players[vic]);
                for (i, before) in reset_players {
                    let at = point(&self.scene.players[i]);
                    if at != before {
                        self.stage(
                            "restart-move",
                            i,
                            None,
                            at,
                            "Player resets position after the foul",
                        );
                    }
                }
            }
        }
        self.context.players.insert(offender.id, offender);
        self.context.players.insert(victim.id, victim);
        self.stage(
            "contact",
            off,
            Some(vic),
            self.ball_pos,
            if foul {
                self.outcome.clone()
            } else {
                "No foul".into()
            },
        );
        self.stages.last_mut().unwrap().contact = Some(result);
        Ok(foul)
    }
    fn disable(&mut self, i: usize) {
        if let Some(p) = self.context.players.get_mut(&self.scene.players[i].id) {
            p.unavailable = true;
        }
    }
    fn react(&mut self, a: usize, damp: f64, frozen: Option<u32>, gate: Option<f32>) -> Result<()> {
        if self.ball != Some(self.scene.players[a].id) {
            return Ok(());
        }
        let at = point(&self.scene.players[a]);
        // reaction_capture checks action.check_move_point before queuing
        // energy or rolling. Goal columns are excluded even at y == 3.
        if !(1..=10).contains(&at[0]) || !(0..=6).contains(&at[1]) {
            return Ok(());
        }
        let order = [[2, 1, 3], [4, 0, 5], [6, 8, 7]];
        let mut cds: Vec<_> = self
            .scene
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                // check_bonus_map: CD's '0' cells are its automatic-tackle zone.
                let x = if p.team == 0 { 11 - p.x } else { p.x };
                p.team != self.scene.players[a].team
                    && p.class == "CD"
                    && available(&self.context, p.id)
                    && (8..=10).contains(&x)
                    && (2..=4).contains(&p.y)
                    && (p.x - at[0]).abs().max((p.y - at[1]).abs()) == 1
            })
            .map(|(i, p)| {
                let dx = (at[0] - p.x).signum() * if p.team == 1 { -1 } else { 1 };
                let dy = (at[1] - p.y).signum();
                (order[(dx + 1) as usize][(dy + 1) as usize], i)
            })
            .collect();
        cds.sort_by_key(|v| v.0);
        for (_, d) in cds {
            let from = point(&self.scene.players[d]);
            self.energy
                .entry(d)
                .or_default()
                .push(if from[0] != at[0] && from[1] != at[1] {
                    7.
                } else {
                    6.
                });
            let factor = if self.scene.players[a].class == "FW" {
                0.7
            } else {
                damp
            };
            let v = [
                self.potential(d, 2, factor),
                frozen.unwrap_or_else(|| self.potential(a, 3, 1.)),
            ];
            let rolls = self.duel(d, a, v, None, at);
            self.stage(
                "cd-tackle", d, Some(a), at,
                format!("Automatic CD tackle: {} → {} · {} ({}–{})",
                    self.scene.players[d].name, self.scene.players[a].name,
                    if rolls[0] >= rolls[1] { "ball won" } else { "failed" },
                    rolls[0], rolls[1]),
            );
            self.disable(d);
            if rolls[0] >= rolls[1] {
                self.score_success(d, 1.)?;
                self.tackle_stat(d)?;
                self.experience(d, "reaction_capture", 2)?;
                self.experience(a, "reaction_capture", 0)?;
                self.flush_experience(None)?;
                self.set_ball_effects(d)?;
                set_pos(&mut self.scene, d, at);
                set_pos(&mut self.scene, a, from);
                self.ball = Some(self.scene.players[d].id);
                self.ball_pos = at;
                self.last_touch = self.scene.players[d].team;
                self.outcome = "Centre back wins the ball".into();
                self.success = false;
                self.native_failed = true;
                self.disable(a);
                break;
            }
            let foul = self.contact(d, a, "reaction_capture", false, gate)?;
            self.experience(d, "reaction_capture", 0)?;
            self.experience(a, "reaction_capture", 2)?;
            self.flush_experience(None)?;
            if foul {
                self.disable(a);
                break;
            }
        }
        Ok(())
    }
    fn breakin(&mut self, a: usize) -> Result<()> {
        let v0 = self.potential(a, 3, 1.);
        crate::turns::reverse_action(&mut self.context, self.scene.players[a].team)?;
        self.stage(
            "class-ability",
            a,
            None,
            point(&self.scene.players[a]),
            "Inside break-in uses no action point or match time",
        );
        self.energy.insert(a, vec![10.]);
        for tile in trace(point(&self.scene.players[a]), self.scene.target) {
            let old = point(&self.scene.players[a]);
            if let Some(d) = occupant(&self.scene, tile) {
                if self.scene.players[d].team == self.scene.players[a].team {
                    set_pos(&mut self.scene, d, old);
                    set_pos(&mut self.scene, a, tile);
                    self.stage("swap", a, Some(d), tile, "Swaps with teammate");
                    continue;
                }
                let v1 = self.potential(d, 2, 0.5);
                let rolls = self.duel(a, d, [v0, v1], None, tile);
                self.energy.entry(d).or_default().push(2.);
                self.experience(d, "action_evade2", if rolls[0] < rolls[1] { 2 } else { 0 })?;
                self.flush_experience(Some(d))?;
                if rolls[0] < rolls[1] {
                    // stat_save falls through to stat_tackle: a break-in's
                    // starting flank tile can never be the goalkeeper's gate.
                    self.tackle_stat(d)?;
                    self.set_ball_effects(d)?;
                }
                set_pos(&mut self.scene, d, old);
                set_pos(&mut self.scene, a, tile);
                if rolls[0] < rolls[1] {
                    self.ball = Some(self.scene.players[d].id);
                    self.ball_pos = old;
                    self.last_touch = self.scene.players[d].team;
                    self.outcome = "Break-in stopped".into();
                    self.success = false;
                    self.native_failed = true;
                    self.experience(a, "action_evade2", 0)?;
                    self.flush_experience(Some(a))?;
                    return Ok(());
                }
                if matches!(self.scene.players[d].class.as_str(), "CD" | "RD" | "LD") {
                    self.disable(d);
                }
            } else {
                set_pos(&mut self.scene, a, tile);
            }
        }
        self.experience(a, "action_evade2", 2)?;
        self.flush_experience(Some(a))?;
        // action_evade2 0x8a00 skips only the success animation for an
        // empty path. Both branches reach score_success at 0x8b80, before
        // reaction.check_move_ball can take possession away again.
        self.score_success(a, 1.)?;
        self.ball_pos = point(&self.scene.players[a]);
        self.react(a, 0.5, Some(v0), Some(10.))
    }
    fn flank(&mut self, a: usize) -> Result<()> {
        let groups = groups(&self.scene, a);
        let experience_defenders: Vec<_> = groups.iter().map(|g| g.leader).collect();
        let v0 = self.potential(a, 3, 1.);
        let p = &self.scene.players[a];
        let r0 = self.rng.roll(v0, p.giftedness, p.team, &mut self.raw);
        self.energy.insert(a, vec![4.]);
        if let Some(p) = self.context.players.get(&self.scene.players[a].id) {
            if p.pressing_move_energy != 0. {
                self.energy
                    .entry(a)
                    .or_default()
                    .push(p.pressing_move_energy as f64);
            }
        }
        let direction = (self.scene.target[0] - p.x).signum();
        self.experience(a, "action_move_ball", 1)?;
        let mut reroute = false;
        let mut intercepted = false;
        let mut foul = None;
        for g in groups {
            let d = g.leader;
            let old = point(&self.scene.players[d]);
            let tile = g.tile;
            let v1 = max_roll(g.defence);
            let r = self.duel(a, d, [v0, v1], Some(r0), tile);
            self.experience(d, "intercept", u8::from(r[1] > r[0]))?;
            self.energy.entry(d).or_default().push(8.);
            let next = [tile[0] + direction, tile[1]];
            if r[1] > r[0] {
                self.score_success(d, crate::action_progress::flank_score("intercept"))?;
                let partial =
                    ((r[1] - r[0]) as f64) < (r[0] as f64 / 2.) || self.context.game.force_foul;
                if !partial {
                    self.set_ball_effects(d)?;
                }
                set_pos(&mut self.scene, d, tile);
                set_pos(&mut self.scene, a, next);
                intercepted = true;
                if partial {
                    self.reset_ball_effects()?;
                    let edge = [0, 6].contains(&tile[1]);
                    self.ball = None;
                    self.ball_pos = if edge {
                        [next[0], tile[1] + tile[1] - old[1]]
                    } else {
                        [tile[0] * 2 - old[0], tile[1] * 2 - old[1]]
                    };
                    self.last_touch = if edge {
                        self.scene.players[a].team
                    } else {
                        self.scene.players[d].team
                    };
                    if edge {
                        set_pos(&mut self.scene, a, self.ball_pos);
                    }
                    self.outcome = if edge {
                        "Ball out for a throw-in"
                    } else {
                        "Deflection leaves a loose ball"
                    }
                    .into();
                    self.stage(
                        "deflection",
                        a,
                        Some(d),
                        self.ball_pos,
                        self.outcome.clone(),
                    );
                } else {
                    self.ball = Some(self.scene.players[d].id);
                    self.ball_pos = tile;
                    self.last_touch = self.scene.players[d].team;
                    self.outcome = "Flank run intercepted".into();
                }
                break;
            }
            set_pos(&mut self.scene, d, tile);
            set_pos(&mut self.scene, a, tile);
            if matches!(self.scene.players[d].class.as_str(), "CD" | "RD" | "LD") {
                self.disable(d);
            }
            if ((r[0] - r[1]) as f64) < (r[1] as f64 / 2.) || self.context.game.force_foul {
                if [0, 6].contains(&tile[1]) {
                    self.reset_ball_effects()?;
                    self.ball = None;
                    self.ball_pos = [tile[0] * 2 - old[0], tile[1] * 2 - old[1]];
                    self.last_touch = self.scene.players[d].team;
                    set_pos(&mut self.scene, a, next);
                    intercepted = true;
                    self.outcome = "Ball deflected out".into();
                    break;
                }
                let escape = [next[0], tile[1] + tile[1] - old[1]];
                if occupant(&self.scene, escape).is_some() {
                    foul = Some(d);
                    intercepted = true;
                    break;
                }
                set_pos(&mut self.scene, a, escape);
                reroute = true;
                self.score_success(a, crate::action_progress::flank_score("avoid"))?;
                self.stage(
                    "reroute",
                    a,
                    Some(d),
                    escape,
                    "Runner takes the escape tile",
                );
            } else {
                self.score_success(a, crate::action_progress::flank_score("avoid"))?;
            }
        }
        self.plan_failed |= intercepted || reroute;
        if intercepted {
            self.success = false;
            self.native_failed = true;
            self.disable(a);
        } else if reroute {
            self.success = false;
            let current = point(&self.scene.players[a]);
            let end = [self.scene.target[0], current[1]];
            let mut final_tile = current;
            for tile in trace(current, end) {
                if ![0, 6].contains(&tile[1]) {
                    continue;
                }
                if occupant(&self.scene, tile).is_some() {
                    break;
                }
                final_tile = tile;
            }
            set_pos(&mut self.scene, a, final_tile);
            self.outcome = "Run rerouted".into();
        } else {
            let target = self.scene.target;
            set_pos(&mut self.scene, a, target);
        }
        if self.ball == Some(self.scene.players[a].id) {
            self.ball_pos = point(&self.scene.players[a]);
        }
        for d in experience_defenders {
            self.flush_experience(Some(d))?;
        }
        self.flush_experience(Some(a))?;
        if let Some(d) = foul {
            self.contact(d, a, "action_move_ball", true, None)?;
        } else {
            self.react(a, 1., None, None)?;
        }
        if matches!(self.scene.players[a].class.as_str(), "LM" | "RM") {
            crate::action_progress::trace_stat(
                &mut self.context,
                self.scene.players[a].team as usize,
                "flanks",
                1.,
            )?;
        }
        Ok(())
    }
}

/// Native eligibility only: no state changes, energy use or random draws.
/// Static scene/target validation must already have succeeded.
pub(crate) fn validate_context(
    scene: &Scene,
    context: &discipline::Captured,
) -> Result<Option<u32>> {
    validate_context_impl(scene,context,false)
}
fn validate_context_impl(scene:&Scene,context:&discipline::Captured,native_execution:bool)->Result<Option<u32>> {
    let a = scene
        .players
        .iter()
        .position(|p| p.id == scene.actor)
        .ok_or("Missing acting player")?;
    if scene.action != "end_turn" && !available(context, scene.actor) {
        return Err("This player is unavailable for another action this turn".into());
    }
    if context.restarts.iter().all(|r|r.roster.is_some() && r.ball_slot == -1
        && r.phase.is_none() && !r.free_kick && !r.corner && !r.throw_in)
        && matches!(scene.action.as_str(),"precision"|"power"|"pass"|"lofted"|"dribble"
            |"flankrun"|"breakin"|"cannon"|"feint"|"nutmeg"|"longpass"|"layoff"
            |"hold"|"am_feint"|"throwin"|"olympic") {
        return Err("The ball is loose; collect it before using this play".into());
    }
    let restriction = if native_execution { target_restriction_impl(scene, context, true) }
        else { target_restriction(scene, context) };
    if let Some(reason) = restriction {
        return Err(reason.into());
    }
    if scene.action == "kickaway" {
        kick_away::validate(scene, context)?;
    }
    let team = scene.players[a].team;
    let restart = &context.restarts[team as usize];
    if let Some(reason) = crate::turns::opening_actor_reason(scene, context) {
        return Err(reason.into());
    }
    if scene.action == "end_turn" && !native_execution && !crate::turns::can_end(context, team) {
        return Err("The turn cannot be ended during aerial possession, held-ball possession, the opening move or an unfinished restart".into());
    }
    if scene.action == "pressing" && (restart.free_kick || restart.corner) {
        return Err("Pressing is unavailable during this restart".into());
    }
    if scene.action == "tackle" {
        goalkeeper_capture::validate(scene, context, a)?;
    }
    if scene.action == "clearance" {
        clearance::validate_ground(scene, context)?;
    }
    if scene.action == "header_clearance" {
        clearance::validate(scene, context)?;
    }
    if scene.action == "am_feint" {
        am_feint::validate(scene, context)?;
    }
    if scene.action == "hard_tackle" {
        aggressive_tackle::validate(scene, context)?;
    }
    if scene.action == "swap" {
        let target = occupant(scene, scene.target).ok_or("Missing swap teammate")?;
        if !available(context, scene.players[target].id) {
            return Err("Both players must be available to swap positions".into());
        }
        if restart.free_kick || restart.corner {
            return Err("Swapping positions is unavailable during this restart".into());
        }
        if [scene.actor, scene.players[target].id]
            .into_iter()
            .any(|id| {
                scene.ball == id && context.players.get(&id).is_some_and(|n| n.movement_blocked)
            })
        {
            return Err(
                "Aggressive pressing prevents the ball carrier from swapping positions".into(),
            );
        }
    }
    if scene.action == "lofted" {
        if context.ball_head {
            return Err("A lofted pass is unavailable during aerial possession".into());
        }
        if occupant(scene, scene.target).is_some_and(|r| aerial::keeper_zone(&scene.players[r])) {
            return Err("Choose a teammate outside the goalkeeper's protected area".into());
        }
    }
    if matches!(scene.action.as_str(), "precision" | "power") {
        if restart.first_move || restart.corner || aerial::keeper_zone(&scene.players[a]) {
            return Err("This shot is unavailable on the opening move, at a corner or from the protected goalkeeper area".into());
        }
        if context.ball_head
            && (scene.players[a].x - scene.target[0])
                .abs()
                .max((scene.players[a].y - scene.target[1]).abs())
                > 2
        {
            return Err("Header shots require the goal within two squares".into());
        }
        if scene.action == "precision"
            && context
                .players
                .get(&scene.actor)
                .and_then(|p| p.native_patches.as_ref())
                .is_some_and(|p| p.iter().any(|p| p.id == "lofted_pass"))
        {
            return Err(
                "Precision Shot is unavailable while the lofted-pass effect is active".into(),
            );
        }
        if let Some(p) = context.ball_reflect {
            let a = &scene.players[a];
            if (a.x - p[0]) * (scene.target[0] - a.x) + (a.y - p[1]) * (scene.target[1] - a.y) > 0 {
                return Err("A reflected ball cannot be shot onward in that direction".into());
            }
        }
    }
    if scene.action == "pass" {
        let from = point(&scene.players[a]);
        if context.ball_head
            && (from[0] - scene.target[0])
                .abs()
                .max((from[1] - scene.target[1]).abs())
                > 2
        {
            return Err("Header passes require a teammate within two squares".into());
        }
        if let Some(reflect) = context.ball_reflect {
            let d0 = [from[0] - reflect[0], from[1] - reflect[1]];
            let d1 = [scene.target[0] - from[0], scene.target[1] - from[1]];
            if d0[0] * d1[0] + d0[1] * d1[1] > 0 {
                return Err("A reflected ball cannot be passed onward in that direction".into());
            }
        }
    }

    if scene.action == "olympic" && !restart.corner {
        return Err("An Olympic kick requires an active corner kick".into());
    }
    if scene.action == "throwin" && !restart.throw_in {
        return Err("A throw-in requires an active touchline restart".into());
    }
    if scene.action == "rollup" && (context.ball_hand || restart.corner || restart.free_kick) {
        return Err("Slide Tackle is unavailable during this possession or restart".into());
    }
    if matches!(scene.action.as_str(), "feint" | "nutmeg")
        && (context.ball_head
            || context.ball_hand
            || restart.first_move
            || restart.corner
            || restart.free_kick)
    {
        return Err("This skill is unavailable during the opening move, aerial possession or current restart".into());
    }
    if scene.action == "cannon" {
        if restart.corner {
            return Err("Cannon Shot is unavailable during a corner kick".into());
        }
        let path = trace(point(&scene.players[a]), scene.target);
        if path
            .iter()
            .take(path.len().saturating_sub(1))
            .any(|tile| context.walls[1 - team as usize].contains(tile))
        {
            return Err("The free-kick wall blocks the Cannon Shot line".into());
        }
    }
    if scene.action == "layoff" && (context.ball_head || restart.corner) {
        return Err("Layoff Pass is unavailable during a corner or aerial possession".into());
    }
    if matches!(scene.action.as_str(), "flankrun" | "breakin")
        && (context.ball_head || context.ball_hand || restart.corner || restart.free_kick)
    {
        return Err(
            "A normal running play is unavailable during this restart or aerial possession".into(),
        );
    }
    let captured_ball = if matches!(scene.action.as_str(), "move" | "swap" | "end_turn") {
        let native_owner = context.restarts.iter().find_map(|r| {
            r.roster
                .as_ref()
                .and_then(|roster| {
                    usize::try_from(r.ball_slot)
                        .ok()
                        .and_then(|slot| roster.active.get(slot))
                })
                .map(|p| p.field_id)
        });
        native_owner.or_else(|| {
            scene
                .players
                .iter()
                .find(|p| {
                    point(p) == context.ball_position
                        && context.restarts[p.team as usize].ball_slot >= 0
                })
                .map(|p| p.id)
        })
    } else {
        Some(scene.ball)
    };
    if scene.action == "move" {
        if captured_ball == Some(scene.actor)
            || !native_execution && captured_ball.is_none() && context.ball_position == point(&scene.players[a])
        {
            return Err("Choose running with the ball for the ball carrier".into());
        }
        if restart.free_kick
            || restart.corner
            || (!native_execution && context.ball_hand && context.restarts[team as usize].ball_slot >= 0)
        {
            return Err(
                "Off-ball movement is unavailable during this possession or restart".into(),
            );
        }
        if context
            .players
            .get(&scene.actor)
            .is_some_and(|n| n.reject_ball)
            && scene.target == context.ball_position
        {
            return Err("This player cannot collect the ball again during this play".into());
        }
    }
    Ok(captured_ball)
}

pub fn forecast(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &discipline::Captured,
) -> Result<Replay> {
    forecast_impl(scene,snapshot,context,false)
}
/// input_logic invokes execute_skip_turn directly for a native skip action;
/// it does not apply the manual End Turn button's availability predicate.
pub(crate) fn forecast_native_skip(scene:&Scene,snapshot:&Snapshot,context:&discipline::Captured)->Result<Replay>{
    if scene.action!="end_turn"{return Err("Native skip requires an End Turn operation".into());}
    forecast_impl(scene,snapshot,context,true)
}
/// Native selection calls action.allocate/gather/complete without invoking
/// action_move_enable. A reaction_move can leave a CF on a loose ball at turn
/// start; action_move only acquires at its destination, so it can leave it there.
/// Native plans also reposition teammates while their GK holds the ball;
/// action_move_enable hides that manual menu entry too. Keep the owned-ball
/// guard and restart setup validation in this path.
pub(crate) fn forecast_native_move(scene:&Scene,snapshot:&Snapshot,context:&discipline::Captured)->Result<Replay>{
    if scene.action!="move"{return Err("Native move requires an off-ball movement operation".into());}
    forecast_impl(scene,snapshot,context,true)
}
/// Native execute_action runs allocate/gather/complete without checking the
/// manual control-enable predicate or the break-in allocation result. The
/// break-in executor itself swaps with friendly occupants, including the end.
pub(crate) fn forecast_native_ball_action(scene:&Scene,snapshot:&Snapshot,context:&discipline::Captured)->Result<Replay>{
    if !matches!(scene.action.as_str(), "hold" | "breakin")
        && !(cfg!(feature="native-opposing-occupancy") && matches!(scene.action.as_str(),"precision"|"power"|"tackle")) {
        return Err("Native ball-action replay requires control or inside break-in".into());
    }
    forecast_impl(scene,snapshot,context,true)
}
fn forecast_impl(scene:&Scene,snapshot:&Snapshot,context:&discipline::Captured,native_execution:bool)->Result<Replay>{
    #[cfg(feature="search-profile")]
    let mut _phase=crate::search_profile::scope("movement_normalize");
    let input_context=context;
    let mut normalized_context = context.clone();
    crate::pressing::synchronize(&mut normalized_context)?;
    let context = &normalized_context;
    #[cfg(feature="search-profile")]
    _phase.next("movement_validate");
    snapshot.validate()?;
    context.campaign_generator.validate()?;
    crate::sporting_anger::validate(context)?;
    crate::skill_state::validate(context)?;
    let validation = crate::play_calculator::calculate(scene)?;
    // input_logic executes its selected callback without re-running enable.
    // After a shadowed pass, a cached shot may name the other player on the
    // SAME physical ball square. This is not a manual ownership exemption.
    let shared_native_shot=cfg!(feature="native-opposing-occupancy") && native_execution
        && matches!(scene.action.as_str(),"precision"|"power")
        && scene.players.iter().find(|p|p.id==scene.actor).zip(scene.players.iter().find(|p|p.id==scene.ball))
            .is_some_and(|(a,b)|a.team!=b.team && point(a)==point(b)
                && scene.target==[if a.team==0 {11}else{0},3]
                && (1..=4).contains(&(a.x-scene.target[0]).abs().max((a.y-scene.target[1]).abs())));
    let shared_native_capture = cfg!(feature="native-opposing-occupancy") && native_execution
        && scene.action == "tackle"
        && scene.players.iter().find(|p|p.id==scene.actor).zip(scene.players.iter().find(|p|p.id==scene.ball))
            .is_some_and(|(a,b)|!a.wall && !b.wall && a.team!=b.team
                && point(a)==point(b) && scene.target==point(b)
                && crate::play_calculator::search_map_occupant(scene,point(a)).is_some_and(|i|scene.players[i].id==a.id)
                && crate::play_calculator::action_map_occupant(scene,point(a)).is_some_and(|i|scene.players[i].id==b.id));
    if !matches!(
        scene.action.as_str(),
        "flankrun"
            | "kickaway"
            | "hold"
            | "pressing"
            | "end_turn"
            | "swap"
            | "hard_tackle"
            | "am_feint"
            | "header_clearance"
            | "clearance"
            | "dribble"
            | "move"
            | "breakin"
            | "tackle"
            | "olympic"
            | "throwin"
            | "rollup"
            | "feint"
            | "nutmeg"
            | "cannon"
            | "longpass"
            | "layoff"
            | "pass"
            | "lofted"
            | "precision"
            | "power"
    ) || (!validation.legal && !(native_execution && scene.action == "breakin"
        && validation.reason == FRIENDLY_BREAKIN_DESTINATION)
        && !(shared_native_shot && validation.reason=="The selected player must have the ball for this play")
        && !(shared_native_capture && validation.reason=="A tackle needs the opponent on an adjacent tile"))
    {
        return Err(validation.reason);
    }
    let a = scene
        .players
        .iter()
        .position(|p| p.id == scene.actor)
        .unwrap();
    if cfg!(feature="native-opposing-occupancy") {
        let shared=|tile|scene.players.iter().filter(|p|!p.wall && point(p)==tile).count()>1;
        // Do not invent the further native alias effects when a participant
        // itself is shadowed. Background/intermediate map occupancy is modeled.
        if (shared(point(&scene.players[a])) && !matches!(scene.action.as_str(),"move"|"end_turn") && !shared_native_shot && !shared_native_capture)
            || (!matches!(scene.action.as_str(),"end_turn"|"pass") && shared(scene.target) && !shared_native_capture)
            || scene.receiver.is_some_and(|id|scene.players.iter().find(|p|p.id==id).is_some_and(|p|shared(point(p)))) {
            return Err("Overlapping action participant needs unsupported native alias execution".into());
        }
    }
    let captured_ball = if native_execution {validate_context_impl(scene, context, true)?}else{validate_context(scene,context)?};
    let team = scene.players[a].team;
    #[cfg(feature="search-profile")]
    _phase.next("movement_prepare");
    // Pressing normalization changes only pressing caches/patch metadata.
    // Later reads from `context` use the original ball/game/restart flags and
    // Motivation presence, which it leaves unchanged. Transfer the normalized
    // owned context into replay instead of cloning both complete squads again.
    // The caller's context remains untouched, including on a late error.
    let context=input_context;
    let mut prepared_context = normalized_context;
    prepared_context.prepare_ability_refresh()?;
    if matches!(scene.action.as_str(), "move" | "swap" | "end_turn") {
        if let Some(p) = scene.players.iter().find(|p| Some(p.id) == captured_ball) {
            prepared_context.ball_position = point(p);
        }
    }
    if scene.action == "end_turn" {
        // Human End Turn dispatches execute_skip_turn: discard the quota,
        // execute no selected action, and update_team with d=0. It neither
        // spends clock time nor ages action patches like execute_skip does.
        crate::turns::validate_begin(&prepared_context, team)?;
        prepared_context.restarts[team as usize].turns_remaining = 0.;
    } else {
        crate::turns::begin(&mut prepared_context, team)?;
    }
    let mut prepared_scene = scene.clone();
    let mut prepared_rng = snapshot.clone();
    let mut prefix_raw = vec![];
    let corner_events = crate::corner_cover::execute(
        &mut prepared_scene,
        &mut prepared_context,
        &mut prepared_rng,
        &mut prefix_raw,
    )?;
    let scene = &prepared_scene;
    let mut run = Run {
        plan_failed:false,
        logic_reset:false,
        attribute_cache: current_attributes(scene),
        stop_reaction: false,
        native_failed: false,
        skill_result: 1,
        offside: false,
        goal: false,
        scored_by: None,
        pending_free_kick: None,
        pending_penalty: None,
        pending_changes: None,
        victim_link_id: None,
        changes: vec![],
        scene: scene.clone(),
        rng: prepared_rng,
        context: prepared_context,
        stages: vec![],
        raw: prefix_raw,
        campaign_raw: vec![],
        energy: BTreeMap::new(),
        ball: captured_ball,
        ball_pos: if matches!(scene.action.as_str(), "move" | "swap" | "end_turn") {
            captured_ball
                .and_then(|id| scene.players.iter().find(|p| p.id == id))
                .map(point)
                .unwrap_or(context.ball_position)
        } else {
            point(scene.players.iter().find(|p| p.id == scene.ball).unwrap())
        },
        last_touch: captured_ball
            .and_then(|id| scene.players.iter().find(|p| p.id == id))
            .map(|p| p.team)
            .unwrap_or(context.game.ball_team_turn.max(0) as u8),
        outcome: "Run completed".into(),
        success: true,
    };
    #[cfg(feature="search-profile")]
    _phase.next("movement_action");
    for e in corner_events {
        run.stages.push(Stage {
            kind: "corner-cover".into(),
            actor: e.target,
            opponent: Some(e.marker),
            tile: e.tile,
            rolls: e.rolls,
            potentials: e.potentials,
            contact: None,
            detail: if e.rolls.is_none() {
                "Marking cancelled after the attacker was displaced"
            } else if e.moved {
                "Marker displaces the attacker"
            } else {
                "Attacker holds position"
            }
            .into(),
        });
    }
    // The UI's dribble choice dispatches action_evade for an occupied target.
    // Native execute_action preserves assist lineage for action_move_ball,
    // but not action_evade, irrespective of whether the duel succeeds.
    let trace_action=if scene.action=="dribble" && occupant(&run.scene,scene.target).is_some() {"evade"}else{&scene.action};
    let prior_pass =
        crate::action_progress::begin_pass_trace(&mut run.context, team as usize, trace_action)?;
    // field_action.execute_action records slot-zero possession before every
    // play/skip, independently of the tactical role or current hand flag.
    for side in 0..2 {
        if run.context.restarts[side].ball_slot == 0 {
            crate::action_progress::trace_stat(&mut run.context, side, "gk_own_ball", 1.)?;
        }
    }
    if !matches!(
        scene.action.as_str(),
        "dribble" | "move" | "pressing" | "swap" | "hard_tackle" | "am_feint" | "tackle"
    ) {
        run.context.ball_hand = false;
        run.context.ball_head = false;
    }
    if matches!(
        scene.action.as_str(),
        "cannon" | "olympic" | "flankrun" | "power"
    ) || (scene.action == "dribble"
        && crate::movement_range::flank_capture(point(&scene.players[a]), scene.target))
    {
        crate::possession::mark_forward(
            scene,
            &mut run.context,
            team,
            point(&scene.players[a]),
            scene.target,
        );
    }
    if scene.action == "end_turn" {
        run.outcome = "Turn ended early".into();
        run.stage(
            "end-turn",
            a,
            None,
            run.ball_pos,
            "Unused action points discarded without advancing match time",
        );
    } else if scene.action == "swap" {
        run.swap_positions(a)?;
    } else if scene.action == "hold" {
        run.hold(a)?;
    } else if scene.action == "pressing" {
        run.pressing(a)?;
    } else if matches!(scene.action.as_str(), "precision" | "power") {
        run.ordinary_shot(a, context.ball_head)?;
    } else if scene.action == "pass" {
        run.ground_pass(a, context.ball_head)?;
    } else if scene.action == "kickaway" {
        run.kick_away(a)?;
    } else if scene.action == "clearance" {
        run.ground_clearance(a)?;
    } else if scene.action == "header_clearance" {
        run.header_clearance(a)?;
    } else if scene.action == "lofted" {
        run.ordinary_lofted(a)?;
    } else if scene.action == "move" {
        run.offball(a)?;
    } else if scene.action == "dribble" {
        run.dribble(a)?;
    } else if matches!(scene.action.as_str(), "longpass" | "layoff") {
        run.pass_skill(a)?;
    } else if scene.action == "feint" {
        run.feint(a)?;
    } else if scene.action == "nutmeg" {
        run.nutmeg(a)?;
    } else if scene.action == "cannon" {
        run.cannon(a)?;
    } else if scene.action == "rollup" {
        run.rollup(a)?;
    } else if scene.action == "throwin" {
        run.throwin(a)?;
    } else if scene.action == "olympic" {
        run.olympic(a)?;
    } else if scene.action == "am_feint" {
        run.am_feint(a)?;
    } else if scene.action == "hard_tackle" {
        run.aggressive_tackle(a)?;
    } else if scene.action == "tackle" {
        let callback_actor = shared_native_capture.then(|| scene.players.iter().position(|p|p.id==scene.ball).unwrap());
        run.tackle(a, callback_actor)?;
    } else if scene.action == "breakin" {
        run.breakin(a)?;
    } else {
        run.flank(a)?;
    }
    if run.ball.is_some()
        && (run.ball != captured_ball
            || matches!(scene.action.as_str(), "longpass" | "layoff" | "throwin"))
    {
        crate::possession::reset_offside(&mut run.context);
    }
    let boundary = run.ball_pos[1] < 0
        || run.ball_pos[1] > 6
        || ((run.ball_pos[0] == 0 || run.ball_pos[0] == 11) && run.ball_pos[1] != 3);
    let carried_goal = !matches!(scene.action.as_str(), "lofted" | "throwin" | "clearance")
        && run.ball.is_some_and(|id| {
            run.scene
                .players
                .iter()
                .any(|p| p.id == id && point(p) == [if p.team == 0 { 11 } else { 0 }, 3])
        });
    if carried_goal && !run.goal {
        let id = run.ball.unwrap();
        if scene.action == "feint" && run.native_failed {
            // Failed Feint's own-goal branch increments the other team's
            // score directly and never creates info.score.attack.
            let side = run.scene.players.iter().find(|p| p.id == id).unwrap().team as usize;
            crate::action_progress::uncredited_goal(&mut run.context, side)?;
        } else {
            let scorer = run.scene.players.iter().position(|p| p.id == id).unwrap();
            run.score_goal(scorer)?;
        }
    }
    run.goal |= carried_goal;
    crate::action_progress::record_score_lead(&mut run.context)?;
    if let Some(id) = run.scored_by {
        crate::action_progress::goal_stat(&mut run.context, id)?;
        crate::action_progress::record_scorer(&mut run.context, team as usize, id)?;
        if let Some(passer) = &prior_pass {
            crate::action_progress::finish_pass_trace(&mut run.context, team as usize, passer)?;
        }
    }
    // score_goal sets info.reset but does not call set_ball/reset_ball.
    // The ball's animated flight is separate from the retained native owner
    // and info.ball_pos until setup_reset actually restores the formation.
    let retained_goal = run.goal
        && matches!(
            scene.action.as_str(),
            "cannon" | "olympic" | "precision" | "power"
        );
    let completion_owner = if retained_goal {
        Some(scene.ball)
    } else {
        run.ball
    };
    // action_aim_kick's stopped-shot branch calls set_ball, which changes
    // possession/hand flags but never info.ball_pos (action.script 0x1f600).
    // Keep the retained tile separately from the ball's pitch position.
    let retained_save = scene.action == "precision" && run.native_failed && run.ball.is_some();
    let completion_tile = if retained_goal || retained_save {
        context.ball_position
    } else {
        run.ball_pos
    };
    #[cfg(feature="search-profile")]
    _phase.next("movement_reactions");
    if retained_goal {
        run.context.ball_hand = context.ball_hand;
        run.context.ball_head = context.ball_head;
    }
    if !run.stop_reaction && !boundary && !run.goal {
        if let Some((i, tile)) = sweeper_move(&mut run.scene, &run.context, run.ball_pos, team) {
            run.logic_reset=true;
            run.energy.entry(i).or_default().push(2.);
            run.stage(
                "sweeper",
                i,
                None,
                tile,
                "Sweeper shifts toward the ball after the play",
            );
        }
    }
    let active_team = team;
    for (i, entries) in std::mem::take(&mut run.energy) {
        let p = &mut run.scene.players[i];
        apply_action_energy(
            p,
            run.context.players.get(&p.id),
            &scene.weather,
            context.game.action_duration as f64,
            &entries,
        );
        if let Some(n) = run.context.players.get_mut(&p.id) {
            crate::turn_patches::refresh_player(
                p,
                n,
                &scene.weather,
                completion_owner,
                active_team,
                run.context.game.teams[p.team as usize].red_cards,
                scene.genius_factor,
            )?;
        }
    }
    for p in &run.scene.players {
        if let Some(n) = run.context.players.get_mut(&p.id) {
            n.position = point(p);
            n.energy = p.energy as f32;
        }
    }
    if !run.goal
        && (context.restarts[team as usize].corner || context.restarts[team as usize].throw_in)
    {
        let tile = crate::restart_decisions::return_taker(
            &mut run.scene,
            &mut run.context,
            scene.actor,
            point(&scene.players[a]),
            run.ball_pos,
        )?;
        run.stage(
            "restart-move",
            a,
            None,
            tile,
            "Restart taker returns to the pitch",
        );
    }
    crate::turns::complete_action_fields(&run.scene, &mut run.context, completion_owner, team);
    run.context.ball_position = completion_tile;
    for e in crate::turn_patches::update_action(
        &mut run.scene,
        &mut run.context,
        completion_owner,
        if scene.action == "end_turn" { 0 } else { -1 },
        None,
    )? {
        let tile = point(&run.scene.players[e.player]);
        run.stage("action-effect", e.player, e.target, tile, e.detail);
    }
    for e in crate::turn_patches::cancel_moved_ball(
        &mut run.scene,
        &mut run.context,
        completion_owner,
        completion_tile,
    )? {
        let tile = point(&run.scene.players[e.player]);
        run.stage("turn-effect", e.player, e.target, tile, e.detail);
    }
    // check_skill returns a duel result, not an action-point instruction.
    // Only these callers copy it to info.skip/info.other_skip. Skill shots do
    // neither; skill passes grant other_skip only after their offside return.
    let advance_result = match scene.action.as_str() {
        "rollup" | "feint" | "nutmeg" => run.skill_result,
        "longpass" | "layoff" if !run.offside || run.skill_result == -1 => run.skill_result,
        _ => 1,
    };
    if crate::turns::complete_availability(
        &run.scene,
        &mut run.context,
        a,
        run.native_failed,
        advance_result == 2,
    ) {
        run.stage(
            "availability",
            a,
            None,
            point(&run.scene.players[a]),
            "Player cannot act again this turn",
        );
    }
    // execute_action.acquire_ball runs after update_team and availability,
    // before setup_advance. An offside detected here must not retroactively
    // change the availability decision made for the chosen play.
    if run.ball.is_none() && !run.stop_reaction && !boundary && !run.goal {
        if let Some(take) = crate::possession::acquire(
            &mut run.scene,
            &mut run.context,
            &mut run.rng,
            &mut run.raw,
            run.ball_pos,
            team,
        )? {
            for e in take.effects {
                let tile = point(&run.scene.players[e.player]);
                run.stage("action-effect", e.player, e.target, tile, e.detail);
            }
            if let Some(offside) = take.offside {
                for e in offside.effects {
                    let tile = point(&run.scene.players[e.player]);
                    run.stage("action-effect", e.player, e.target, tile, e.detail);
                }
                if offside.reset_ball {
                    run.pending_free_kick = Some(1 - run.scene.players[take.target].team);
                }
                run.offside = true;
                run.stop_reaction = true;
                run.success = false;
                run.outcome = if offside.ended {
                    "Half ends after offside"
                } else {
                    "Offside · free kick"
                }
                .into();
                for (i, tile) in offside.moves {
                    run.stage(
                        "offside-move",
                        i,
                        None,
                        tile,
                        "Player repositions after offside",
                    );
                }
                run.stage(
                    "offside",
                    a,
                    Some(take.target),
                    run.ball_pos,
                    run.outcome.clone(),
                );
            } else {
                run.ball = Some(run.scene.players[take.target].id);
                run.stage(
                    "acquisition",
                    take.target,
                    None,
                    run.ball_pos,
                    "Player collects the loose ball",
                );
            }
            crate::turns::sync_ball_slots(&run.scene, &mut run.context, run.ball);
        }
    }
    crate::action_progress::possession_tick(&mut run.context)?;
    let extra_point = crate::turns::prepare_advance(&mut run.context, team, advance_result);
    if let Some(delay)=crate::match_delay::apply(&mut run.scene,&mut run.context,
        &mut run.rng,&mut run.raw,&mut run.campaign_raw,run.ball,team)? {
        run.ball=delay.owner;run.ball_pos=delay.ball;run.stop_reaction=true;run.logic_reset=true;
        run.outcome=delay.detail.clone();run.success=false;run.changes.extend(delay.changes);
        run.stages.push(Stage{kind:"timewasting".into(),actor:delay.player,opponent:None,
            tile:delay.ball,rolls:None,potentials:None,detail:delay.detail,contact:None});
        for (id,tile) in delay.moves {
            if let Some(i)=run.scene.players.iter().position(|p|p.id==id) {
                run.stage("restart-move",i,None,tile,"Player repositions after timewasting");
            }
        }
    }
    if extra_point && (run.stop_reaction || boundary || run.goal) {
        run.stage(
            "turn",
            a,
            None,
            run.ball_pos,
            "Extra action point granted before the goal or restart arrangement",
        );
    }
    // The native anim.transition changes callback runs after execute_action
    // has completed all calculations, and before either restart dialog/setup.
    // Warmup for a penalty only clears UI input, with no model/RNG mutation.
    #[cfg(feature="search-profile")]
    _phase.next("movement_transitions");
    if let Some(options) = run.pending_changes.take() {
        let captured = run
            .context
            .restarts
            .iter()
            .filter(|r| r.roster.as_ref().and_then(|r| r.reload.as_ref()).is_some())
            .count();
        if captured == 1 {
            return Err("Incomplete native squad-change capture; refresh the running game".into());
        }
        if captured == 2 {
            let processed = crate::field_match_reload::process(
                &mut run.context,
                &mut run.scene,
                options,
                &mut run.rng.generator,
                &mut run.raw,
            )?;
            // Native obj.ball is a slot cache maintained by the cohort loader.
            // A nominal Scene.ball while loose must never create possession.
            run.ball = None;
            for (side, restart) in run.context.restarts.iter().enumerate() {
                if restart.ball_slot >= 0 {
                    run.ball = Some(side as u32 * 100 + restart.ball_slot as u32 + 1);
                }
            }
            let removed: u32 = processed
                .teams
                .iter()
                .map(|t| t.driver.effect.removed_card + t.driver.effect.removed_trauma)
                .sum();
            let changed: u32 = processed
                .teams
                .iter()
                .map(|t| t.driver.effect.changed)
                .sum();
            run.stages.push(Stage {
                kind: "squad-changes".into(), actor: scene.players[a].id,
                opponent: None, tile: run.ball_pos, rolls: None, potentials: None, contact: None,
                detail: format!("Squad changes applied before restart: {changed} replacements, {removed} removals"),
            });
            run.changes.push(processed);
        }
    }
    // Reloads can reorder or shrink the active cohort. Later presentation
    // stages use the current UI actor selection, never an old vector index.
    let a = run
        .scene
        .players
        .iter()
        .position(|p| p.id == run.scene.actor)
        .ok_or("Missing actor selection after native squad changes")?;
    if let Some(kick) = run.pending_penalty {
        if let Some(next) =
            crate::penalties::begin(&run.scene, &mut run.context, kick, run.ball, run.ball_pos)?
        {
            if let Some(phase) = run.context.restarts[kick as usize].phase.as_mut() {
                phase.victim_link_id = run.victim_link_id;
            }
            run.stage("restart", a, None, run.ball_pos, next.detail);
        }
    }
    if let Some(kick) = run.pending_free_kick {
        if let Some(next) = crate::free_kicks::begin(
            &mut run.scene,
            &mut run.context,
            &mut run.rng,
            &mut run.raw,
            kick,
            run.ball_pos,
        )? {
            if let Some(phase) = run.context.restarts[kick as usize].phase.as_mut() {
                phase.victim_link_id = run.victim_link_id;
            }
            run.ball = next.owner;
            run.ball_pos = next.ball;
            for (i, tile) in next.moves {
                run.stage(
                    "restart-move",
                    i,
                    None,
                    tile,
                    "Player repositions for the free kick",
                );
            }
            run.stage("restart", a, None, run.ball_pos, next.detail);
        }
    }
    if run.goal || boundary {
        if let Some(next) = crate::arrangements::complete(
            &mut run.scene,
            &mut run.context,
            run.goal,
            run.ball_pos,
            run.last_touch,
            matches!(scene.action.as_str(), "throwin" | "lofted" | "clearance"),
            Some((&mut run.rng.generator, &mut run.raw)),
        )? {
            run.ball = next.owner;
            run.ball_pos = next.ball;
            for (i, tile) in next.moves {
                run.stage(
                    "restart-move",
                    i,
                    None,
                    tile,
                    "Player returns to the restart formation",
                );
            }
            let actor = run
                .scene
                .players
                .iter()
                .position(|p| p.id == run.scene.actor)
                .ok_or("Missing acting player after restart reload")?;
            run.stage("restart", actor, None, run.ball_pos, next.detail);
        } else if retained_goal {
            // Without formation metadata, expose the actual pre-reset state.
            run.ball = completion_owner;
            run.ball_pos = completion_tile;
        }
    }
    if !run.stop_reaction && !boundary && !run.goal {
        let advance = crate::turns::finish(
            &mut run.scene,
            &mut run.context,
            &mut run.rng,
            &mut run.raw,
            run.ball,
            &mut run.ball_pos,
            team,
            extra_point,
        )?;
        run.logic_reset |= advance.switched || advance.period_end;
        for m in advance.moves {
            run.stage("turn-move", m.player, None, m.tile, m.reason);
        }
        for e in advance.effects {
            let tile = point(&run.scene.players[e.target.unwrap_or(e.player)]);
            run.stage("turn-effect", e.player, e.target, tile, e.detail);
        }
        if advance.updated {
            for e in crate::turn_patches::update_action(
                &mut run.scene,
                &mut run.context,
                run.ball,
                0,
                None,
            )? {
                let tile = point(&run.scene.players[e.player]);
                run.stage("action-effect", e.player, e.target, tile, e.detail);
            }
            let detail = if advance.period_end {
                "Period ends; the next period arrangement is not yet replayed".to_string()
            } else if advance.switched {
                "Turn ends; the other team receives its action points".to_string()
            } else if advance.extra_point {
                "Extra action point granted; the current turn continues".to_string()
            } else {
                format!(
                    "{} action points remain",
                    run.context.restarts[team as usize].turns_remaining
                )
            };
            run.stage("turn", a, None, run.ball_pos, detail);
        }
    }
    // execute_action writes state.ball_pos before setup_reset. A scored goal
    // then restores possession/formation without rewriting that retained tile.
    // Replay.ball_position still describes the ball on the reset pitch.
    run.context.ball_position = if run.goal || retained_save { completion_tile } else { run.ball_pos };
    #[cfg(feature="search-profile")]
    _phase.next("movement_synchronize");
    run.context.synchronize_roster(&run.scene)?;
    #[cfg(feature="search-profile")]
    _phase.next("movement_report");
    let unavailable = run
        .context
        .players
        .iter()
        .filter(|(_, p)| p.unavailable || p.card == 2)
        .map(|(&id, _)| id)
        .collect();
    let mut warnings=vec!["Script-derived action replay includes Motivation accumulation and supported effect expiry. Final restart arrangement, offside bookkeeping and tutorial/debug overrides remain under audit; verify these cases during gameplay.".into()];
    if context.game.gain_class_exp.is_none() {
        warnings.push("The competition's positional-XP mode was not captured; action XP is not replayed for this independent scenario.".into());
    }
    if context.restarts[team as usize].corner
        && context.restarts[1 - team as usize].corner_cover.is_none()
    {
        warnings.push("Corner marking records were not captured; refresh the running game to include pre-kick contests.".into());
    }
    if run
        .stages
        .iter()
        .any(|s| s.contact.as_ref().is_some_and(|c| c.foul))
        && run.changes.is_empty()
    {
        warnings.push("Squad changes after the foul were not replayed: this scenario lacks the native reload state. Read the running game for replacements and removals.".into());
    }
    if scene.players.iter().any(|p| {
        context
            .players
            .get(&p.id)
            .and_then(|n| n.sporting_anger.as_ref())
            .is_none()
    }) {
        warnings.push("Motivation progress was not captured for every player; refresh the running game to include new grants.".into());
    }
    Ok(Replay {
        native_logic:crate::native_ai_runtime::Resets{
            state:run.logic_reset || run.native_failed || run.plan_failed || run.stop_reaction || boundary || run.goal
                || scene.action=="end_turn" || context.restarts[team as usize].corner || context.restarts[team as usize].throw_in,
            memory:scene.action!="end_turn",
        },
        outcome: run.outcome,
        success: run.success,
        stages: run.stages,
        players: run.scene.players,
        ball_owner: run.ball,
        ball_position: run.ball_pos,
        last_touch: run.last_touch,
        unavailable,
        start_index: snapshot.generator.index,
        next_index: run.rng.generator.index,
        snapshot: run.rng,
        contact_context: run.context,
        raw: run.raw,
        campaign_raw: run.campaign_raw,
        changes: run.changes,
        warnings,
    })
}

/// Native reaction.check_action; this logical movement never draws random values.
/// Completion callers omit it after termination, a foul/offside or a new restart.
pub(crate) fn sweeper_move(
    scene: &mut Scene,
    context: &discipline::Captured,
    ball: [i32; 2],
    acting_team: u8,
) -> Option<(usize, [i32; 2])> {
    let other = 1 - acting_team;
    let inner = if other == 0 { 1 } else { 10 };
    let sweepers: Vec<_> = scene
        .players
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.team == other
                && p.class == "SW"
                && p.class_active
                && p.x == inner
                && (2..=4).contains(&p.y)
        })
        .map(|(i, _)| i)
        .collect();
    if sweepers.len() != 1 {
        return None;
    }
    let i = sweepers[0];
    let p = &scene.players[i];
    if p.wall
        || context
            .players
            .get(&p.id)
            .is_some_and(|n| n.unavailable || n.card == 2)
    {
        return None;
    }
    let goal = if other == 0 { 0 } else { 11 };
    if (ball[0] - goal).abs() >= 6 {
        return None;
    }
    let dy = (ball[1] - p.y).signum();
    let tile = [p.x, p.y + dy];
    if dy == 0 || !(2..=4).contains(&tile[1]) || occupant(scene, tile).is_some() {
        return None;
    }
    set_pos(scene, i, tile);
    Some((i, tile))
}
/// Deferred native use_energy: one global charge, then a discount per action entry.
pub(crate) fn apply_action_energy(
    p: &mut Footballer,
    native: Option<&discipline::Player>,
    weather: &str,
    duration: f64,
    entries: &[f64],
) {
    let rate = (duration / 2.).min(1.);
    let global = native
        .and_then(|n| n.action_energy)
        .map(f64::from)
        .unwrap_or(if weather == "hot" { 3. } else { 0. });
    let bonus = native.map(|n| n.energy_bonus as f64).unwrap_or(0.);
    p.energy = (p.energy - (global * rate).max(0.)).max(0.);
    for &cost in entries {
        p.energy = (p.energy - (cost * rate - bonus).max(0.)).max(0.);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn skill_progress_fixture(
        ability: &str,
        rank: f32,
    ) -> (discipline::Captured, Scene) {
        use crate::roster::Value;
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        // These are ordinary skill-action scenarios, after the kickoff turn.
        c.turn_state.as_mut().unwrap().ball_age = 1;
        c.game.gain_class_exp = Some(2.);
        c.ball_hand = false;
        c.ball_head = false;
        c.restarts[0].roster.as_mut().unwrap().players[1]
            .put(
                "skill",
                Value::Object(vec![
                    (
                        "".into(),
                        Value::Object(vec![
                            ("id".into(), Value::Text(ability.into())),
                            ("level".into(), Value::Number(rank as f64)),
                        ]),
                    ),
                    ("".into(), Value::Null),
                ]),
            )
            .unwrap();
        c.restarts[1].roster.as_mut().unwrap().players[3]
            .put("placement", Value::Vector(vec![3., 2.]))
            .unwrap();
        for side in 0..2 {
            crate::field_match_reload::replace(
                &mut c,
                &mut s,
                side,
                crate::field_reload::ReloadRequest {
                    time: 0.2,
                    remove_keeper: false,
                    touch_formation: false,
                },
            )
            .unwrap();
            c.restarts[side].field_counters = Some(Value::Object(vec![
                ("capture_count".into(), Value::Number(0.)),
                ("save_count".into(), Value::Number(0.)),
            ]));
            for stat in &mut c.restarts[side]
                .roster
                .as_mut()
                .unwrap()
                .statistics
                .as_mut()
                .unwrap()
                .players
            {
                *stat = Value::Object(vec![]);
            }
        }
        (c, s)
    }
    fn native_contact_fixture(
        penalty: bool,
        card: u8,
        injury: bool,
    ) -> (discipline::Captured, Scene) {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        let target = [if penalty { 10 } else { 0 }, 3];
        s.action = "tackle".into();
        s.actor = 102;
        s.ball = 1;
        s.target = target;
        for (id, at) in [(1, target), (102, [if penalty { 9 } else { 1 }, 3])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        c.ball_position = target;
        c.ball_hand = false;
        c.ball_head = false;
        c.restarts[0].ball_slot = 0;
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 3.;
        c.game.force_foul = true;
        c.game.force_card = card;
        c.game.injuries_enabled = injury;
        c.game.force_injury = injury;
        for team in &mut c.game.teams {
            team.profile = true;
        }
        (c, s)
    }
    #[test]
    fn native_breakin_awards_xp_on_empty_routes_but_success_score_only_when_occupied() {
        use crate::roster::Value;
        for occupied in [false, true] {
            let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
            c.game.gain_class_exp = Some(2.);
            s.actor = 2;
            s.ball = 2;
            s.action = "breakin".into();
            s.target = [10, 4];
            let actor = s.players.iter_mut().find(|p| p.id == 2).unwrap();
            actor.class = "RF".into();
            actor.x = 10;
            actor.y = 6;
            let defender = s.players.iter_mut().find(|p| p.id == 102).unwrap();
            defender.x = if occupied { 10 } else { 9 };
            defender.y = 5;
            c.ball_hand = false;
            c.ball_head = false;
            c.ball_position = [10, 6];
            c.players.get_mut(&2).unwrap().position = [10, 6];
            c.players.get_mut(&102).unwrap().position = point(defender);
            let own = c.restarts[0].roster.as_mut().unwrap();
            let runtime = &mut own.active[1].runtime.as_mut().unwrap().values;
            runtime.put("class", Value::Text("rf".into())).unwrap();
            runtime
                .put("turn_p0", Value::Vector(vec![10., 6.]))
                .unwrap();
            own.players[1].put("class", Value::Number(3.)).unwrap();
            own.players[1]
                .put(
                    "class2",
                    Value::Object(vec![("a".into(), Value::Text("rf".into()))]),
                )
                .unwrap();
            let f = forecast(&s, &snapshot(0), &c).unwrap();
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            assert_eq!(own.active[1].class_exp[12], 5.);
            assert!(own.active[1]
                .runtime
                .as_ref()
                .unwrap()
                .values
                .member("learning")
                .is_none());
            assert_eq!(own.active[1].success_count, 1.);
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            assert_eq!(other.active[1].class_exp[6], if occupied { 2. } else { 0. });
        }
    }
    #[test]
    fn native_rerouted_run_awards_one_initial_xp_and_half_a_success_per_avoided_defender() {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        c.game.gain_class_exp = Some(2.);
        s.actor = 2;
        s.ball = 2;
        s.action = "flankrun".into();
        s.target = [8, 1];
        for (id, at) in [(2, [4, 1]), (102, [6, 2])] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        s.players.iter_mut().find(|p| p.id == 2).unwrap().class = "LM".into();
        let own = c.restarts[0].roster.as_mut().unwrap();
        own.active[1]
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("class", crate::roster::Value::Text("lm".into()))
            .unwrap();
        own.active[1]
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("spec_bonus", crate::roster::Value::Number(2.25))
            .unwrap();
        own.players[1]
            .put(
                "class2",
                crate::roster::Value::Object(vec![(
                    "a".into(),
                    crate::roster::Value::Text("lm".into()),
                )]),
            )
            .unwrap();
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_position = [4, 1];
        let f = forecast(&s, &snapshot(0), &c).unwrap();
        assert_eq!(f.outcome, "Run rerouted");
        let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
        let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
        assert_eq!(own.active[1].class_exp[6], 1.);
        assert_eq!(own.active[1].success_count, 0.5);
        assert_eq!(other.active[1].class_exp[6], 1.);
        assert_eq!(other.active[1].success_count, 0.);
    }
    #[test]
    fn foul_action_experience_is_saved_before_native_red_removal() {
        let (mut c, s) = native_contact_fixture(false, 2, false);
        c.game.gain_class_exp = Some(2.);
        for restart in &mut c.restarts {
            restart.field_counters = Some(crate::roster::Value::Object(vec![(
                "violation_count".into(),
                crate::roster::Value::Number(0.),
            )]));
        }
        let original = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &snapshot(u32::MAX), &c).unwrap();
        let victim = &f.contact_context.restarts[0]
            .roster
            .as_ref()
            .unwrap()
            .players[0];
        let off = &f.contact_context.restarts[1]
            .roster
            .as_ref()
            .unwrap()
            .players[1];
        let crate::roster::Value::Vector(vxp) = victim.required("class_exp2").unwrap() else {
            panic!()
        };
        let crate::roster::Value::Vector(oxp) = off.required("class_exp2").unwrap() else {
            panic!()
        };
        assert_eq!(vxp[0], 8.);
        assert_eq!(oxp[6], 2.);
        assert_eq!(
            f.contact_context.restarts[1]
                .roster
                .as_ref()
                .unwrap()
                .disabled[0]
                .class_exp,
            vec![0.; 13]
        );
        assert_eq!(
            f.contact_context.restarts[1]
                .field_counters
                .as_ref()
                .unwrap()
                .required("violation_count")
                .unwrap()
                .number()
                .unwrap(),
            1.
        );
        assert_eq!(f.changes[0].teams[1].driver.effect.removed_card, 1);
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
    }
    #[test]
    fn native_foul_dispatch_applies_pending_substitution_and_red_before_free_kick() {
        let (mut c, s) = native_contact_fixture(false, 2, false);
        c.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .insert_replacement(1, 2, None, false)
            .unwrap();
        let original = serde_json::to_value(&c).unwrap();
        let r = snapshot(u32::MAX);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Free kick");
        assert_eq!(f.changes.len(), 1);
        let change = &f.changes[0];
        assert_eq!(change.teams[0].driver.effect.changed, 1);
        assert_eq!(change.teams[1].driver.effect.removed_card, 1);
        assert_eq!(f.players.len(), 3);
        assert_eq!(
            f.players.iter().find(|p| p.id == 2).unwrap().name,
            "Incoming"
        );
        assert!(!f.players.iter().any(|p| p.id == 102));
        let apply = f
            .stages
            .iter()
            .position(|s| s.kind == "squad-changes")
            .unwrap();
        let restart = f.stages.iter().position(|s| s.kind == "restart").unwrap();
        assert!(apply < restart);
        assert_eq!(f.contact_context.game.teams[1].red_cards, 1);
        assert!(f.contact_context.restarts[0].free_kick);
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
    }
    #[test]
    fn free_kick_execution_returns_an_uninvolved_advanced_keeper_before_changes() {
        let (mut c, mut s) = native_contact_fixture(false, 0, false);
        let keeper = s.players.iter_mut().find(|p| p.id == 101).unwrap();
        keeper.x = 8;
        keeper.y = 2;
        c.players.get_mut(&101).unwrap().position = [8, 2];
        let f = forecast(&s, &snapshot(u32::MAX), &c).unwrap();
        assert_eq!(
            point(f.players.iter().find(|p| p.id == 101).unwrap()),
            [11, 3]
        );
        let reset = f
            .stages
            .iter()
            .position(|s| s.kind == "restart-move" && s.actor == 101)
            .unwrap();
        let changes = f
            .stages
            .iter()
            .position(|s| s.kind == "squad-changes")
            .unwrap();
        assert!(reset < changes);
        assert_eq!(f.stages[reset].tile, [11, 3]);
    }
    #[test]
    fn native_penalty_selects_after_injury_replacement_and_retains_victim_link() {
        let (mut c, s) = native_contact_fixture(true, 0, true);
        c.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .insert_replacement(0, 3, None, false)
            .unwrap();
        let original = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &snapshot(u32::MAX), &c).unwrap();
        assert_eq!(f.outcome, "Penalty");
        assert_eq!(f.changes.len(), 1);
        assert_eq!(f.changes[0].teams[0].driver.effect.removed_trauma, 1);
        let roster = f.contact_context.restarts[0].roster.as_ref().unwrap();
        // Native incoming players inherit the outgoing player's link, so the
        // victim reference resolves to the replacement at the restart phase.
        let replacement = roster.active.iter().find(|p| p.link_id == 10).unwrap();
        assert_eq!(replacement.manage_id, 3);
        assert!(!replacement.injured);
        let phase = f.contact_context.restarts[0].phase.as_ref().unwrap();
        assert_eq!(phase.victim_link_id, Some(10));
        let participants = phase.penalty.as_ref().unwrap();
        assert!(!participants.continue_mode);
        assert_eq!(participants.keeper, 101);
        assert!(
            f.stages
                .iter()
                .position(|s| s.kind == "squad-changes")
                .unwrap()
                < f.stages.iter().position(|s| s.kind == "restart").unwrap()
        );
        assert_eq!(f.campaign_raw.len(), 2); // injury, then card photograph
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
    }
    #[test]
    fn incomplete_native_foul_reload_metadata_is_rejected_without_mutating_input() {
        let (mut c, s) = native_contact_fixture(false, 0, false);
        c.restarts[1].roster.as_mut().unwrap().reload = None;
        let before = serde_json::to_value(&c).unwrap();
        let error = forecast(&s, &snapshot(u32::MAX), &c).err().unwrap();
        assert!(
            error.contains("Incomplete native squad-change capture"),
            "{error}"
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn scored_skills_keep_native_possession_and_effects_until_actual_kickoff_reset() {
        for action in ["cannon", "olympic"] {
            for period_end in [false, true] {
                let (mut s, mut c) = crate::arrangements::tests::fixture();
                s.action = action.into();
                let origin = if action == "cannon" { [7, 3] } else { [11, 0] };
                set_pos(&mut s, 1, origin);
                set_pos(&mut s, 2, [11, 5]);
                set_pos(&mut s, 3, [9, 6]);
                s.players[1].abilities.insert(
                    if action == "cannon" {
                        "skill_cannon_kick"
                    } else {
                        "skill_corner_maple"
                    }
                    .into(),
                    1,
                );
                for p in &s.players {
                    let n = c.players.get_mut(&p.id).unwrap();
                    n.position = point(p);
                    n.unavailable = false;
                    n.offside = false;
                    n.reject_ball = false;
                    n.native_patches = Some(vec![]);
                }
                c.ball_position = origin;
                c.ball_reflect = Some([7, 2]);
                c.game.duration = if period_end { 43. } else { 20. };
                c.restarts[0].turns_remaining = 2.;
                c.restarts[1].turns_remaining = 0.;
                c.restarts[0].corner = action == "olympic";
                c.restarts[0].support = Some(crate::possession_support::Support {
                    help: Some(crate::possession_support::Help {
                        source: 2,
                        target: 1,
                        p0: [1, 3],
                        p1: [2, 2],
                    }),
                    block_view: vec![crate::possession_support::View {
                        source: 2,
                        target: 101,
                        p0: origin,
                        p1: [11, 5],
                        ball: origin,
                    }],
                });
                c.players.get_mut(&2).unwrap().native_patches =
                    Some(vec![crate::match_attributes::Patch {
                        id: "control".into(),
                        attribute_delta: [0., 0., 0., 10.],
                        modeled: true,
                        ..Default::default()
                    }]);
                c.players.get_mut(&101).unwrap().native_patches =
                    Some(vec![crate::match_attributes::Patch {
                        id: "block_view".into(),
                        source: Some(2),
                        boost_param: -0.5,
                        modeled: true,
                        ..Default::default()
                    }]);
                crate::turn_patches::refresh(&mut s, &mut c, Some(2)).unwrap();
                let original = serde_json::to_value(&c).unwrap();
                let f = forecast(&s, &snapshot(0), &c).unwrap();
                assert!(f.success, "{action} {period_end}: {}", f.outcome);
                assert!(f.raw.is_empty());
                let out = &f.contact_context;
                let support = out.restarts[0].support.as_ref().unwrap();
                if period_end {
                    assert_eq!(out.ball_reflect, Some([7, 2]));
                    assert!(out.turn_state.as_ref().unwrap().terminated);
                    assert_eq!(f.ball_owner, Some(2));
                    assert_eq!(f.ball_position, origin);
                    assert_eq!(out.restarts[0].ball_slot, 1);
                    assert!(support.help.is_some());
                    assert_eq!(support.block_view.len(), 1);
                    assert!(out.players[&2]
                        .native_patches
                        .as_ref()
                        .unwrap()
                        .iter()
                        .any(|p| p.id == "control"));
                    assert!(out.players[&101]
                        .native_patches
                        .as_ref()
                        .unwrap()
                        .iter()
                        .any(|p| p.id == "block_view"));
                } else {
                    assert_eq!(out.ball_reflect, None);
                    assert_eq!(f.ball_owner, Some(102));
                    assert_eq!(f.ball_position, [7, 3]);
                    assert!(support.help.is_none());
                    assert!(support.block_view.is_empty());
                    assert!(out.players[&2]
                        .native_patches
                        .as_ref()
                        .unwrap()
                        .iter()
                        .all(|p| p.id != "control"));
                }
                assert_eq!(serde_json::to_value(&c).unwrap(), original);
            }
        }
    }
    #[test]
    fn immediate_set_refreshes_only_native_update_man_targets_not_all_passive_energy() {
        let (mut s, mut c) = crate::arrangements::tests::fixture();
        for n in c.players.values_mut() {
            n.native_patches = Some(vec![]);
        }
        c.restarts[0].support = Some(crate::possession_support::Support {
            help: None,
            block_view: vec![crate::possession_support::View {
                source: 2,
                target: 101,
                p0: [6, 3],
                p1: [10, 3],
                ball: [6, 3],
            }],
        });
        c.players.get_mut(&101).unwrap().native_patches =
            Some(vec![crate::match_attributes::Patch {
                id: "block_view".into(),
                source: Some(2),
                boost_param: -0.5,
                modeled: true,
                ..Default::default()
            }]);
        crate::turn_patches::refresh(&mut s, &mut c, Some(2)).unwrap();
        let cache = current_attributes(&s);
        let untouched = cache[&102];
        let old_flags = c.players[&101]
            .attribute_model
            .as_ref()
            .map(|m| (m.has_ball, m.team_turn));
        s.players[2].energy -= 2.;
        s.players[3].energy -= 2.;
        let mut run = Run {
        plan_failed:false,
        logic_reset:false,
            attribute_cache: cache,
            stop_reaction: false,
            native_failed: false,
            skill_result: 1,
            offside: false,
            goal: false,
            scored_by: None,
            pending_free_kick: None,
            pending_penalty: None,
            pending_changes: None,
            victim_link_id: None,
            changes: vec![],
            scene: s,
            rng: snapshot(0),
            context: c,
            stages: vec![],
            raw: vec![],
            campaign_raw: vec![],
            energy: BTreeMap::new(),
            ball: Some(2),
            ball_pos: [6, 3],
            last_touch: 0,
            outcome: String::new(),
            success: true,
        };
        run.set_ball_effects(1).unwrap();
        assert_eq!(run.attribute_cache[&102], untouched);
        assert_eq!(run.potential(2, 2, 1.), 21);
        assert_eq!(
            run.context.players[&101]
                .attribute_model
                .as_ref()
                .map(|m| (m.has_ball, m.team_turn)),
            old_flags
        );
        assert!(run.raw.is_empty());
        assert!(run.campaign_raw.is_empty());
    }
    #[test]
    fn sporting_anger_counts_only_last_skill_attempt_not_each_failed_roll() {
        let s = Scene {
            players: vec![
                player(1, 0, 5, 3, "M", 1., 10.),
                player(2, 1, 6, 3, "D", 1., 1.),
            ],
            actor: 1,
            ball: 1,
            target: [6, 3],
            action: "feint".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        };
        let mut s = s;
        s.players[0].abilities.insert("skill_avoid_trick".into(), 3);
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
        let mut c = context(&s, &r);
        for n in c.players.values_mut() {
            n.sporting_anger = Some(crate::sporting_anger::State {
                progress: 0.,
                factor: 1.,
                rate: 100.,
                duration_bonus: 0,
                energy_loss: 0.,
            });
        }
        let original = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert!(!f.success);
        assert_eq!(f.stages.iter().filter(|s| s.kind == "skill").count(), 3);
        assert!(f
            .stages
            .iter()
            .filter(|s| s.kind == "skill")
            .all(|s| s.rolls == Some([2, 4])));
        assert_eq!(
            f.contact_context.players[&1]
                .sporting_anger
                .as_ref()
                .unwrap()
                .progress,
            50.
        );
        assert_eq!(
            f.contact_context.players[&2]
                .sporting_anger
                .as_ref()
                .unwrap()
                .progress,
            0.
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
    }
    #[test]
    fn passive_skill_energy_does_not_rebuild_ordinary_counter_attributes() {
        let mut s = Scene {
            players: vec![
                player(1, 0, 5, 3, "F", 1., 10.),
                player(2, 1, 6, 3, "D", 50., 10.),
            ],
            actor: 1,
            ball: 1,
            target: [6, 3],
            action: "feint".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        };
        s.players[1].energy = 49.;
        s.players[0].abilities.insert("skill_avoid_trick".into(), 1);
        let r = snapshot(0);
        let c = context(&s, &r);
        let mut run = Run {
        plan_failed:false,
        logic_reset:false,
            attribute_cache: current_attributes(&s),
            stop_reaction: false,
            native_failed: false,
            skill_result: 1,
            offside: false,
            goal: false,
            scored_by: None,
            pending_free_kick: None,
            pending_penalty: None,
            pending_changes: None,
            victim_link_id: None,
            changes: vec![],
            scene: s,
            rng: r,
            context: c,
            stages: vec![],
            raw: vec![],
            campaign_raw: vec![],
            energy: BTreeMap::new(),
            ball: Some(1),
            ball_pos: [5, 3],
            last_touch: 0,
            outcome: String::new(),
            success: true,
        };
        run.skill(0, 1, "skill_avoid_trick", None, None, &mut BTreeSet::new())
            .unwrap();
        assert_eq!(run.scene.players[1].energy, 47.);
        // Native check_skill writes energy without update_man. A later check
        // still sees 50*(49/50), rather than prematurely recomputing 47.
        assert_eq!(run.potential(1, 2, 1.), 49);
    }
    pub(crate) fn player(
        id: u32,
        team: u8,
        x: i32,
        y: i32,
        class: &str,
        def: f64,
        ctr: f64,
    ) -> Footballer {
        serde_json::from_value(serde_json::json!({"id":id,"team":team,"x":x,"y":y,"class":class,"name":format!("Player {id}"),"attributes":[1,10,def,ctr],"giftedness":0})).unwrap()
    }
    pub(crate) fn snapshot(word: u32) -> Snapshot {
        let mut s: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        s.balanced = false;
        s.low_random = 0;
        s.generator.words = vec![word; 624];
        s.generator.cursor = 0;
        s
    }
    pub(crate) fn context(s: &Scene, rng: &Snapshot) -> discipline::Captured {
        discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: None,
            campaign_generator: rng.generator.clone(),
            game: discipline::Context {
                duration: 20.,
                ball_team_turn: s.players[0].team as i8,
                ..Default::default()
            },
            players: s
                .players
                .iter()
                .map(|p| {
                    (
                        p.id,
                        discipline::Player {
                            id: p.id,
                            team: p.team,
                            position: point(p),
                            energy: p.energy as f32,
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: point(&s.players[0]),
            walls: Default::default(),
            wall_members: Default::default(),
        }
    }
    fn flank() -> Scene {
        Scene {
            players: vec![
                player(1, 0, 4, 1, "LM", 1., 10.),
                player(2, 1, 6, 2, "D", 100. / 3., 1.),
            ],
            actor: 1,
            ball: 1,
            target: [8, 1],
            action: "flankrun".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        }
    }
    #[test]
    fn native_shared_square_capture_separates_selected_strength_from_roll_identity() {
        let mut s=flank();
        s.action="tackle".into();s.actor=1;s.ball=102;s.target=[6,3];
        s.players=vec![player(1,0,6,3,"M",10.,1.),player(102,1,6,3,"M",99.,20.)];
        for win in [true,false] {
            let mut r=snapshot(0);
            r.generator.words[0]=if win {u32::MAX}else{0};
            r.generator.words[1]=if win {0}else{u32::MAX};
            let mut c=context(&s,&r);c.game.tutorial_foul=-1;
            known_turn(&mut c,2.);
            c.players.get_mut(&1).unwrap().action_energy=Some(2.);
            c.players.get_mut(&102).unwrap().action_energy=Some(1.);
            let before=serde_json::to_value((&s,&r,&c)).unwrap();
            assert!(forecast(&s,&r,&c).is_err());
            let result=forecast_native_ball_action(&s,&r,&c);
            if cfg!(feature="native-opposing-occupancy") {
                let f=result.unwrap();
                assert_eq!(f.success,win);
                let duel=f.stages.iter().find(|v|v.kind=="duel").unwrap();
                assert_eq!((duel.actor,duel.opponent),(102,Some(102)));
                assert_eq!(duel.potentials,Some([10,20]));
                assert_eq!(f.raw.len(),2);
                assert_eq!(f.ball_owner,Some(102));
                assert_eq!(f.players[0].energy,98.); // zero path + one global charge
                assert_eq!(f.players[1].energy,96.); // target 3 + one global charge
                assert_eq!(f.contact_context.restarts[0].turns_remaining,1.);
                assert_eq!(f.contact_context.players[&1].unavailable,!win);
                assert!(!f.contact_context.players[&102].unavailable);
                assert_eq!(point(&f.players[0]),s.target);
                assert_eq!(point(&f.players[1]),s.target);
            } else {assert!(result.is_err());}
            assert_eq!(serde_json::to_value((&s,&r,&c)).unwrap(),before);
        }
    }
    #[cfg(feature="native-opposing-occupancy")]
    #[test]
    fn native_self_capture_awards_both_experience_roles_and_tackle_to_the_aliased_player() {
        use crate::roster::Value;
        let (mut c,mut s,_)=crate::field_match_reload::tests::fixture();
        s.action="tackle".into();s.actor=2;s.ball=102;s.target=[6,3];
        for id in [2,102] {
            let p=s.players.iter_mut().find(|p|p.id==id).unwrap();p.x=6;p.y=3;
            c.players.get_mut(&id).unwrap().position=s.target;
        }
        c.game.gain_class_exp=Some(2.);c.ball_hand=false;c.ball_head=false;c.ball_reflect=None;c.ball_position=s.target;
        c.restarts[0].ball_slot=-1;c.restarts[1].ball_slot=1;
        c.restarts[0].turns_remaining=2.;
        for r in &mut c.restarts {
            r.field_counters=Some(Value::Object(vec![]));
            r.roster.as_mut().unwrap().statistics.as_mut().unwrap().players[1]=Value::Object(vec![]);
        }
        let before=serde_json::to_value((&s,&c)).unwrap();
        let f=forecast_native_ball_action(&s,&snapshot(0),&c).unwrap();
        assert!(f.success);
        let own=f.contact_context.restarts[0].roster.as_ref().unwrap();
        let enemy=f.contact_context.restarts[1].roster.as_ref().unwrap();
        assert_eq!(own.active[1].class_exp.iter().sum::<f32>(),0.);
        assert_eq!(enemy.active[1].class_exp.iter().sum::<f32>(),7.);
        assert_eq!(enemy.statistics.as_ref().unwrap().players[1].required("capture").unwrap().number().unwrap(),1.);
        assert!(own.statistics.as_ref().unwrap().players[1].member("capture").is_none());
        assert_eq!(f.contact_context.restarts[1].field_counters.as_ref().unwrap().required("capture_count").unwrap().number().unwrap(),1.);
        assert_eq!(f.ball_owner,Some(102));
        assert_eq!(serde_json::to_value((&s,&c)).unwrap(),before);
    }
    pub(super) fn known_turn(c: &mut discipline::Captured, points: f32) {
        c.restarts[c.game.ball_team_turn as usize].turns_remaining = points;
        c.turn_state = Some(discipline::TurnState {
            duration_base: 0.,
            max_duration: 45.,
            duration_extra: 0.,
            duration_extra_locked: false,
            period: 1,
            actions_per_turn: 3,
            ball_age: 1,
            skip: [false, false],
            extra_points: [0, 0],
            restart_active: false,
            terminated: false,
        });
    }
    #[test]
    fn full_run_replay_includes_the_end_turn_cf_draws_without_mutating_capture() {
        let mut s = flank();
        s.players.retain(|p| p.id == 1);
        s.players.push(player(3, 0, 2, 5, "D", 1., 1.));
        s.players.push(player(102, 1, 3, 3, "CF", 1., 1.));
        let r = snapshot(0);
        let mut c = context(&s, &r);
        let baseline = forecast(&s, &r, &c).unwrap();
        known_turn(&mut c, 1.);
        c.players.get_mut(&102).unwrap().unavailable = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), baseline.raw.len() + 3);
        assert_eq!(f.snapshot.history, baseline.snapshot.history);
        assert_eq!(point(&f.players[2]), [2, 2]);
        assert_eq!(f.players[2].energy, 98.);
        assert_eq!(f.contact_context.game.duration, 22.);
        assert_eq!(f.contact_context.game.ball_team_turn, 0);
        assert_eq!(f.contact_context.active_team(), 1);
        assert!(f.stages.iter().any(|s| s.kind == "turn-move"));
        assert_eq!(c.game.duration, 20.);
        assert_eq!(c.restarts[0].turns_remaining, 1.);
        assert_eq!(point(&s.players[2]), [3, 3]);
    }
    #[test]
    fn goal_from_feint_keeps_common_extra_point_but_skips_ordinary_sweeper_and_turn_movement() {
        for mirror in [false, true] {
            let mut s = flank();
            s.players = vec![
                player(1, 0, 10, 3, "M", 1., 1.),
                player(2, 1, 11, 3, "D", 1., 1.),
                player(3, 1, 10, 2, "SW", 1., 1.),
                player(4, 1, 8, 3, "CF", 1., 1.),
            ];
            s.players[0].abilities.insert("skill_avoid_trick".into(), 1);
            s.action = "feint".into();
            s.target = [11, 3];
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
            known_turn(&mut c, 1.);
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.outcome, "Goal · Rainbow Feint");
            assert_eq!(f.raw.len(), 2);
            assert_eq!(
                f.contact_context.restarts[team as usize].turns_remaining,
                1.
            );
            assert_eq!(
                f.contact_context.turn_state.as_ref().unwrap().extra_points[team as usize],
                1
            );
            assert_eq!(point(&f.players[2]), point(&s.players[2]));
            assert_eq!(f.players[2].energy, 100.);
            assert!(!f
                .stages
                .iter()
                .any(|s| matches!(s.kind.as_str(), "sweeper" | "turn-move")));
            assert!(f
                .stages
                .iter()
                .any(|s| s.detail.contains("before the goal or restart")));
            assert_eq!(c.restarts[team as usize].turns_remaining, 1.);
        }
    }
    #[test]
    fn skill_success_retains_last_point_but_native_skip_defers_bonus_to_the_other_team() {
        let mut s = flank();
        s.players = vec![
            player(1, 0, 8, 3, "M", 1., 1.),
            player(2, 1, 9, 3, "D", 1., 1.),
            player(3, 0, 2, 5, "D", 1., 1.),
            player(102, 1, 3, 3, "CF", 1., 1.),
        ];
        s.players[0].abilities.insert("skill_avoid_trick".into(), 1);
        s.action = "feint".into();
        s.target = [9, 3];
        let r = snapshot(0);
        let mut c = context(&s, &r);
        known_turn(&mut c, 1.);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
        assert_eq!(f.contact_context.game.ball_team_turn, 0);
        assert_eq!(
            f.contact_context.turn_state.as_ref().unwrap().extra_points,
            [1, 0]
        );
        assert!(f
            .stages
            .iter()
            .any(|s| s.detail.contains("Extra action point")));
        c.players.get_mut(&2).unwrap().luck_bonus = 2;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), 3);
        assert_eq!(f.contact_context.game.ball_team_turn, 1);
        assert!(f.contact_context.turn_state.as_ref().unwrap().skip[0]);
    }
    #[test]
    fn completion_sweeper_moves_in_both_directions_without_an_extra_draw() {
        for mirror in [false, true] {
            let mut s = flank();
            s.players.retain(|p| p.id == 1);
            if mirror {
                for p in &mut s.players {
                    p.team = 1 - p.team;
                    p.x = 11 - p.x;
                    p.y = 6 - p.y;
                }
                s.target = [3, 5];
            }
            let r = snapshot(0);
            let base = forecast(&s, &r, &context(&s, &r)).unwrap();
            s.players.push(player(
                3,
                if mirror { 0 } else { 1 },
                if mirror { 1 } else { 10 },
                3,
                "SW",
                1.,
                1.,
            ));
            let c = context(&s, &r);
            let f = forecast(&s, &r, &c).unwrap();
            let p = &f.players[1];
            assert_eq!(
                point(p),
                [if mirror { 1 } else { 10 }, if mirror { 4 } else { 2 }]
            );
            assert_eq!(p.energy, 98.);
            assert_eq!(f.raw, base.raw);
            assert_eq!(f.snapshot.history, base.snapshot.history);
            assert!(f.stages.iter().any(|s| s.kind == "sweeper"));
            assert_eq!(f.contact_context.players[&3].position, point(p));
            assert_eq!(point(&s.players[1]), [if mirror { 1 } else { 10 }, 3]);
        }
    }
    #[test]
    fn sweeper_completion_requires_one_available_sweeper_a_free_zone_and_no_foul() {
        let mut s = flank();
        s.players.push(player(3, 1, 10, 3, "SW", 1., 1.));
        let r = snapshot(0);
        let mut c = context(&s, &r);
        assert!(
            sweeper_move(&mut s.clone(), &c, [5, 1], 0).is_none(),
            "six tiles from own goal is outside the reaction range"
        );
        c.players.get_mut(&3).unwrap().unavailable = true;
        assert!(sweeper_move(&mut s.clone(), &c, [8, 1], 0).is_none());
        c.players.get_mut(&3).unwrap().unavailable = false;
        s.players.push(player(4, 1, 10, 4, "SW", 1., 1.));
        assert!(
            sweeper_move(&mut s.clone(), &c, [8, 1], 0).is_none(),
            "two sweepers suppress the reaction"
        );
        s.players.pop();
        s.players.push(player(4, 0, 10, 2, "M", 1., 1.));
        assert!(sweeper_move(&mut s.clone(), &c, [8, 1], 0).is_none());
        s.players.pop();
        s.players[2].y = 2;
        assert!(
            sweeper_move(&mut s.clone(), &c, [8, 0], 0).is_none(),
            "destination must stay in the SW zone"
        );
        s.players[2].y = 3;
        s.players.push(player(4, 0, 7, 0, "M", 1., 1.));
        let f = forecast(&s, &r, &context(&s, &r)).unwrap();
        assert!(f
            .stages
            .iter()
            .any(|s| s.contact.as_ref().is_some_and(|c| c.foul)));
        assert_eq!(point(&f.players[2]), [10, 3]);
        assert_eq!(f.players[2].energy, 100.);
        assert!(!f.stages.iter().any(|s| s.kind == "sweeper"));
    }
    #[test]
    fn native_trace_ties_and_winger_mirrors() {
        assert_eq!(trace([2, 2], [4, 3]), vec![[3, 3], [4, 3]]);
        assert_eq!(trace([0, 1], [0, 4]), vec![[1, 2], [1, 3], [0, 4]]);
        for (class, start, end) in [("RF", [10, 6], [10, 4]), ("LF", [10, 0], [10, 2])] {
            let p = player(1, 0, start[0], start[1], class, 1., 1.);
            assert_eq!(winger_target(&p), Some(end));
            let mut q = p;
            q.team = 1;
            q.x = 11 - q.x;
            q.y = 6 - q.y;
            assert_eq!(winger_target(&q), Some([11 - end[0], 6 - end[1]]));
        }
    }
    #[test]
    fn close_flank_win_reroutes_and_does_not_mutate_capture() {
        let s = flank();
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Run rerouted");
        assert!(!f.success);
        assert_eq!(point(&f.players[0]), [8, 0]);
        assert!(
            !f.unavailable.contains(&1),
            "native reroute only fails the movement plan"
        );
        assert_eq!(point(&f.players[1]), [6, 1]);
        assert_eq!(f.stages[0].rolls, Some([1, 1]));
        assert_eq!(f.stages[1].kind, "reroute");
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(s.players[0].x, 4);
        assert_eq!(c.players[&1].position, [4, 1]);
        assert_eq!(r.generator.index, 5);
    }
    #[test]
    fn blocked_escape_is_foul_without_an_extra_foul_draw() {
        let mut s = flank();
        s.players.push(player(3, 0, 7, 0, "M", 1., 1.));
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Free kick");
        assert_eq!(f.raw.len(), 2);
        assert_eq!(f.campaign_raw.len(), 0);
        assert!(f.stages.last().unwrap().contact.as_ref().unwrap().foul);
        assert!(f
            .stages
            .last()
            .unwrap()
            .contact
            .as_ref()
            .unwrap()
            .checks
            .is_empty());
    }
    #[test]
    fn shared_flank_attack_and_group_leader() {
        let mut s = flank();
        s.players[0].attributes[3] = 1000.;
        s.players[1].attributes[2] = 1.;
        s.players.push(player(3, 1, 6, 0, "D", 1., 1.));
        s.players[1].energy = 40.;
        let g = groups(&s, 0);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].leader, 2);
        s.players.push(player(4, 1, 8, 2, "D", 1., 1.));
        let r = snapshot(u32::MAX);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        let duels: Vec<_> = f.stages.iter().filter_map(|s| s.rolls).collect();
        assert_eq!(duels.len(), 2);
        assert_eq!(duels[0][0], duels[1][0]);
        // Potentials 1 are fixed and consume no draw: just the one attacking roll.
        assert_eq!(f.raw.len(), 1);
        assert!(f.success);
    }
    #[test]
    fn inside_breakin_mixed_occupants_follow_native_swap_order_and_stop_at_the_losing_duel() {
        // action_evade2 traverses the two captured route squares in order.
        // Friendly occupants swap without a roll; each enemy gets a fresh
        // check_param pair. A failed pair still swaps, then stops traversal.
        for (friend_first, friend_last, loss) in [
            (true, false, None),
            (false, true, None),
            (false, false, None),
            (false, false, Some(1)),
            (false, false, Some(3)),
        ] {
            for mirror in [false, true] {
                let transform = |p: [i32; 2]| if mirror { [11 - p[0], 6 - p[1]] } else { p };
                let mut s = flank();
                s.action = "breakin".into();
                s.target = transform([10, 4]);
                s.players = vec![
                    player(1, 0, 10, 6, "RF", 1., 10.),
                    player(
                        2,
                        u8::from(!friend_first),
                        10,
                        5,
                        if friend_first { "M" } else { "CD" },
                        100.,
                        1.,
                    ),
                    player(
                        3,
                        u8::from(!friend_last),
                        10,
                        4,
                        if friend_last { "M" } else { "CD" },
                        100.,
                        1.,
                    ),
                ];
                if mirror {
                    for p in &mut s.players {
                        p.team = 1 - p.team;
                        let at = transform(point(p));
                        p.x = at[0];
                        p.y = at[1];
                    }
                }
                let mut r = snapshot(0);
                if let Some(word) = loss {
                    r.generator.words[word] = u32::MAX;
                }
                let mut c = context(&s, &r);
                known_turn(&mut c, 2.);
                if friend_first {
                    c.players.get_mut(&2).unwrap().unavailable = true;
                }
                if friend_last {
                    c.players.get_mut(&3).unwrap().unavailable = true;
                }
                let original = serde_json::to_value((&s, &c, &r)).unwrap();
                if friend_last {
                    // evade2_enum rejects a teammate on route index 1 (the
                    // destination), while allowing one on its first square.
                    assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
                    assert!(forecast(&s, &r, &c).err().unwrap().contains("teammate"));
                    assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
                    continue;
                }
                let f = forecast(&s, &r, &c).unwrap();
                assert_eq!(f.success, loss.is_none());
                assert_eq!(
                    f.raw.len(),
                    if friend_first || friend_last || loss == Some(1) {
                        2
                    } else {
                        4
                    }
                );
                assert_eq!(
                    f.ball_owner,
                    Some(if loss == Some(1) {
                        2
                    } else if loss == Some(3) {
                        3
                    } else {
                        1
                    })
                );
                assert_eq!(
                    point(&f.players[0]),
                    transform(if loss == Some(1) { [10, 5] } else { [10, 4] })
                );
                assert_eq!(point(&f.players[1]), transform([10, 6]));
                assert_eq!(
                    point(&f.players[2]),
                    transform(if loss == Some(1) { [10, 4] } else { [10, 5] })
                );
                assert_eq!(f.players[0].energy, 90.);
                assert_eq!(f.players[1].energy, if friend_first { 100. } else { 98. });
                assert_eq!(
                    f.players[2].energy,
                    if friend_last || loss == Some(1) {
                        100.
                    } else {
                        98.
                    }
                );
                assert_eq!(f.contact_context.game.duration, c.game.duration);
                if loss.is_none() {
                    assert_eq!(
                        f.contact_context.restarts[u8::from(mirror) as usize].turns_remaining,
                        2.
                    );
                    assert_eq!(f.unavailable.contains(&2), true);
                    assert_eq!(f.unavailable.contains(&3), true);
                    assert!(!f.unavailable.contains(&1));
                }
                assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
            }
        }
    }
    #[test]
    fn failed_breakin_swaps_positions_and_changes_possession() {
        let mut s = flank();
        s.action = "breakin".into();
        s.target = [10, 4];
        s.players = vec![
            player(1, 0, 10, 6, "RF", 1., 1.),
            player(2, 1, 10, 5, "D", 100., 1.),
        ];
        let r = snapshot(u32::MAX);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Break-in stopped");
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(f.ball_position, [10, 6]);
        assert_eq!(point(&f.players[0]), [10, 5]);
        assert_eq!(point(&f.players[1]), [10, 6]);
        assert_eq!(f.players[0].energy, 90.);
        assert_eq!(f.players[1].energy, 98.);
    }
    #[test]
    fn inside_breakin_refunds_point_clock_and_only_sporting_anger_age_on_both_teams() {
        for mirror in [false, true] {
            let mut s = flank();
            s.action = "breakin".into();
            s.target = [10, 4];
            s.players = vec![
                player(1, 0, 10, 6, "RF", 1., 10.),
                player(2, 1, 4, 3, "M", 1., 1.),
            ];
            if mirror {
                for p in &mut s.players {
                    p.team = 1 - p.team;
                    p.x = 11 - p.x;
                    p.y = 6 - p.y;
                }
                s.target = [1, 2];
            }
            let r = snapshot(0);
            let mut c = context(&s, &r);
            c.game.duration = 42.;
            let team = s.players[0].team as usize;
            c.restarts[team].turns_remaining = 1.;
            c.turn_state = Some(discipline::TurnState {
                duration_base: 0.,
                max_duration: 45.,
                duration_extra: 1.2,
                duration_extra_locked: false,
                period: 1,
                actions_per_turn: 3,
                ball_age: 0,
                skip: [false; 2],
                extra_points: [0; 2],
                restart_active: false,
                terminated: false,
            });
            for n in c.players.values_mut() {
                n.native_patches = Some(
                    ["luck", "kick_forward"]
                        .into_iter()
                        .map(|id| crate::match_attributes::Patch {
                            id: id.into(),
                            action_age: Some(2),
                            modeled: true,
                            ..Default::default()
                        })
                        .collect(),
                );
            }
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert!(f.success && f.raw.is_empty());
            assert_eq!(f.contact_context.game.duration, 42.);
            assert_eq!(f.contact_context.restarts[team].turns_remaining, 1.);
            assert_eq!(f.contact_context.restarts[1 - team].turns_remaining, 0.);
            let t = f.contact_context.turn_state.as_ref().unwrap();
            assert!(
                t.duration_extra_locked,
                "pre-action clock crossed43 before reverse_turn"
            );
            assert_eq!(t.max_duration, 47.);
            for n in f.contact_context.players.values() {
                let patches = n.native_patches.as_ref().unwrap();
                assert_eq!(patches[0].action_age, Some(2));
                assert_eq!(patches[1].action_age, Some(1));
            }
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
            // A standalone scenario has no pre-spent clock to refund.
            c.turn_state = None;
            assert_eq!(
                forecast(&s, &r, &c).unwrap().contact_context.game.duration,
                42.
            );
        }
    }
    #[test]
    fn native_selected_breakin_swaps_with_friendly_destination() {
        let mut s = flank();
        s.action = "breakin".into();
        s.target = [10, 4];
        s.players = vec![player(1, 0, 10, 6, "RF", 1., 100.),
            player(2, 0, 10, 4, "D", 1., 1.)];
        let r = snapshot(u32::MAX);
        let c = context(&s, &r);
        let before = serde_json::to_value((&s, &r, &c)).unwrap();
        assert_eq!(forecast(&s, &r, &c).err().unwrap(), FRIENDLY_BREAKIN_DESTINATION);
        let native = forecast_native_ball_action(&s, &r, &c).unwrap();
        assert!(native.success);
        assert_eq!(point(&native.players[0]), [10, 4]);
        assert_eq!(point(&native.players[1]), [10, 5]);
        assert!(native.raw.is_empty());
        assert_eq!(native.ball_owner, Some(1));
        assert_eq!(serde_json::to_value((&s, &r, &c)).unwrap(), before);
        s.weather = "invalid".into();
        assert_eq!(forecast_native_ball_action(&s, &r, &c).err().unwrap(), "Unknown weather condition");
    }
    #[test]
    fn breakin_fresh_duels_and_friendly_intermediate_swap() {
        let mut s = flank();
        s.action = "breakin".into();
        s.target = [10, 4];
        s.players = vec![
            player(1, 0, 10, 6, "RF", 1., 100.),
            player(2, 1, 10, 5, "LD", 1., 1.),
            player(3, 1, 10, 4, "D", 1., 1.),
        ];
        let r = snapshot(u32::MAX);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.raw.len(), 2);
        assert!(f.unavailable.contains(&2));
        assert!(f.success);
        s.players[1].team = 0;
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(
            f.stages.iter().find(|s| s.kind == "swap").unwrap().tile,
            [10, 5]
        );
        assert_eq!(point(&f.players[1]), [10, 6]);
        assert_eq!(f.raw.len(), 1);
    }
    #[test]
    fn failed_tackle_consumes_foul_injury_campaign_then_card_draws() {
        let mut s = flank();
        s.action = "tackle".into();
        s.actor = 2;
        s.target = [4, 1];
        s.players[1].x = 5;
        s.players[1].y = 1;
        s.players[1].attributes[2] = 1.;
        s.players[0].attributes[3] = 100.;
        let r = snapshot(u32::MAX);
        let mut c = context(&s, &r);
        c.game.force_foul = true;
        c.game.force_injury = true;
        c.game.force_card = 2;
        for (side, field_id) in [(0, 1), (1, 2)] {
            let mut roster = crate::roster::tests::contact_fixture();
            roster.active.retain(|p| p.field_id == field_id);
            c.restarts[side].roster = Some(roster);
        }
        let captured = serde_json::to_value(&c).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        let contact = f.stages.iter().find_map(|s| s.contact.as_ref()).unwrap();
        assert!(contact.foul && contact.injured);
        assert_eq!(contact.card, 2);
        assert_eq!(
            contact
                .checks
                .iter()
                .map(|c| c.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["Foul", "Injury", "Red card"]
        );
        assert_eq!(f.raw.len(), 4);
        assert_eq!(f.campaign_raw.len(), 2);
        assert!(f.unavailable.contains(&2));
        assert_eq!(
            f.contact_context.campaign_generator.index,
            c.campaign_generator.index + 2
        );
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(
            f.players[0].energy, 97.,
            "field energy keeps its native pre-reload value, less deferred action cost"
        );
        assert_eq!(contact.injury_energy, Some(60.));
        let victim = f.contact_context.restarts[0].roster.as_ref().unwrap();
        assert_eq!(victim.active[0].energy as f64, f.players[0].energy);
        assert_eq!(victim.active[0].position, point(&f.players[0]));
        assert_eq!(
            victim.players[0].member("energy"),
            Some(&crate::roster::Value::Number(60.))
        );
        let offender = f.contact_context.restarts[1].roster.as_ref().unwrap();
        assert!(
            crate::roster::card_status(&offender.players[1], "premier")
                .unwrap()
                .banned
        );
        assert_eq!(offender.active[0].card, 2);
        assert_eq!(
            serde_json::to_value(&c).unwrap(),
            captured,
            "forecast campaign edits never alter captured input"
        );
    }
    #[test]
    fn failed_automatic_cd_tackle_is_named_in_recommendation_events() {
        let mut s = flank(); s.action = "breakin".into(); s.target = [10,4];
        s.players = vec![player(1,0,10,6,"RF",1.,1000.),player(2,1,9,3,"CD",1.,1.)];
        let r = snapshot(u32::MAX); let c = context(&s,&r);
        let f = forecast(&s,&r,&c).unwrap();
        let reaction = f.stages.iter().find(|s| s.kind=="cd-tackle").unwrap();
        assert!(reaction.detail.contains("Automatic CD tackle: Player 2 → Player 1 · failed"));
        assert_eq!(reaction.actor,2);
        assert_eq!(reaction.opponent,Some(1));
        assert!(f.success,"a failed automatic tackle must leave the run successful");
        assert_eq!(f.ball_owner,Some(1));
    }
    #[test]
    fn native_cd_zone_and_unavailable_players_are_distinct_from_occupancy() {
        let mut s = flank();
        s.action = "breakin".into();
        s.target = [10, 4];
        s.players = vec![
            player(1, 0, 10, 6, "RF", 1., 10.),
            player(2, 1, 9, 3, "CD", 1000., 1.),
        ];
        let r = snapshot(0);
        let c = context(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Centre back wins the ball");
        assert_eq!(f.ball_owner, Some(2));
        assert_eq!(point(&f.players[0]), [9, 3]);
        assert_eq!(point(&f.players[1]), [10, 4]);
        assert_eq!(f.players[1].energy, 93.);
        assert!(f.unavailable.contains(&1));
        assert!(f.unavailable.contains(&2));
        let mut c = c;
        c.players.get_mut(&2).unwrap().unavailable = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.success);
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(f.players.len(), 2);
        assert_eq!(point(&f.players[1]), [9, 3]);
    }
    #[test]
    fn roster_synchronization_validates_both_teams_before_any_update() {
        let mut s = flank();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        for (side, field_id) in [(0, 1), (1, 2)] {
            let mut roster = crate::roster::tests::contact_fixture();
            roster.active.retain(|p| p.field_id == field_id);
            c.restarts[side].roster = Some(roster);
        }
        s.players[0].energy = 37.25;
        s.players[0].x = 6;
        c.restarts[1].roster.as_mut().unwrap().active[0].field_id = 999;
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.synchronize_roster(&s).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        c.restarts[1].roster.as_mut().unwrap().active[0].field_id = 2;
        let old = c.restarts[0].roster.as_ref().unwrap().active[0].clone();
        c.synchronize_roster(&s).unwrap();
        let synced = &c.restarts[0].roster.as_ref().unwrap().active[0];
        assert_eq!(synced.energy, 37.25);
        assert_eq!(synced.position, point(&s.players[0]));
        assert_eq!(
            (synced.manage_id, synced.link_id),
            (old.manage_id, old.link_id)
        );
        assert_eq!(synced.class_exp, old.class_exp);
        assert_eq!(c.players[&1].position, synced.position);
    }
    #[test]
    fn native_energy_discount_follows_duration_scaling() {
        let s = flank();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.game.action_duration = 1.;
        for p in c.players.values_mut() {
            p.action_energy = Some(5.);
            p.energy_bonus = 1.5;
        }
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.players[0].energy, 97.); // global 2.5 + max(4*.5-1.5,0)
        assert_eq!(f.players[1].energy, 95.); // global 2.5 + max(8*.5-1.5,0)
    }
    #[test]
    fn pressing_blocks_movement_and_strong_capture_adds_native_base_bonus() {
        let mut s = flank();
        let r = snapshot(0);
        let mut c = context(&s, &r);
        c.players.get_mut(&1).unwrap().movement_blocked = true;
        assert!(forecast(&s, &r, &c).err().unwrap().contains("pressing"));
        s.action = "tackle".into();
        s.actor = 2;
        s.target = [4, 1];
        s.players[1].x = 5;
        s.players[1].y = 1;
        s.players[1].energy = 25.;
        s.players[1].attributes[2] = 10.;
        let mut c = context(&s, &r);
        c.players.get_mut(&2).unwrap().capture_bonus = 3.;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.stages[0].potentials.unwrap()[0], 8);
    }
}
