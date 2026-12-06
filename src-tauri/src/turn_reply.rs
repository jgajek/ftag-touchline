//! One opponent turn using the captured native policy and RNG, unless our
//! turn scores. Legacy sampled-policy diagnostics remain explicitly separate.
use super::{
    advance, play_candidates, play_candidates_for, point, scores, stop, valuation, Breakdown,
    Decision, Node, Priority, Step,
};
use crate::{discipline::Captured, draw_forecast::Generator};
use serde::Serialize;

const CANDIDATES: usize = 8;
const SAMPLES: usize = 8;
const WIDTH: usize = 16;
const DEPTH: usize = 8;
const BUDGET: usize = 160;

#[derive(Clone, Serialize)]
pub struct Ending {
    pub kind: String,
    pub title: String,
    pub detail: String,
}
fn ending(c: &Captured, human: u8) -> Option<Ending> {
    if let Some(t) = c.turn_state.as_ref().filter(|t| t.terminated) {
        let (kind, title, detail) = if t.period == 1 {
            ("half_time", "Half-time", "The first half ends after this sequence.")
        } else {
            ("full_time", "Full-time", "Regulation time ends after this sequence. Any competition-specific extra time or shootout is beyond this reply.")
        };
        return Some(Ending {kind:kind.into(),title:title.into(),detail:detail.into()});
    }
    if let Some(p) = c.restarts.iter().find_map(|r|r.phase.as_ref()) {
        let title = match p.kind.as_str() {
            "corner" => "Corner kick", "free_kick" => "Free kick",
            "penalty" => "Penalty kick", "throw_in" => "Throw-in", _ => return None,
        };
        let team = if p.kick_team == human {"Your team"} else {"Opponent"};
        let choice = if p.active_team == human {"Your setup decision is next."} else {"Opponent setup is next."};
        return Some(Ending {kind:p.kind.clone(),title:format!("{title} · {team}"),detail:choice.into()});
    }
    let side = c.active_team();
    let r = &c.restarts[side as usize];
    let title = if r.first_move {"Kick-off"} else if r.goal_kick {"Goal kick"}
        else if r.corner {"Corner kick"} else if r.free_kick {"Free kick"}
        else if r.throw_in {"Throw-in"} else {return None};
    Some(Ending {kind:"restart".into(),title:format!("{title} · {}",if side==human {"Your team"} else {"Opponent"}),
        detail:"Play resumes from this restart.".into()})
}

/// Native replies are deterministic; sampled-policy diagnostics are identified
/// separately. A human_goal ending completes the horizon without an AI replay.
#[derive(Clone, Serialize)]
pub struct Reply {
    #[serde(skip)] pub human_injury_cost:f64,
    pub native_ai: NativeAiCoverage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ending: Option<Ending>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_goal_delta: Option<[f32;2]>,
    pub valuation: Breakdown,
    pub possession_probability: f64,
    pub opponent_goal_probability: f64,
    pub opponent_goal_probability_upper_bound: f64,
    pub scoring_example: Vec<Step>,
    pub completed_probability: f64,
    pub replays: usize,
    pub policy_samples: usize,
    pub example: Vec<Step>,
    pub example_probability: f64,
    pub warnings: Vec<String>,
    pub positional_xp_gain: f64,
    pub substitution_applied_probability: f64,
}
#[derive(Clone, Serialize)]
pub struct NativeAiCoverage {
    pub available: bool,
    pub reason: String,
    /// None means no native decision-policy forecast, rather than zero risk.
    pub opponent_scores: Option<bool>,
}
impl NativeAiCoverage {
    pub fn unavailable() -> Self {
        Self {
            available: false,
            reason: crate::native_ai::unavailable(),
            opponent_scores: None,
        }
    }
}
impl Reply {
    /// The sampled-policy upper bound is not an upper bound for the actual AI.
    /// Keep the distinction in the public result, not just a UI disclaimer.
    pub fn native_goal_risk_upper_bound(&self) -> f64 {
        // This horizon ends at our goal; no claim about the later kick-off.
        if self.ending.as_ref().is_some_and(|e| e.kind == "human_goal") {
            return 0.;
        }
        match (self.native_ai.available, self.native_ai.opponent_scores) {
            (true, Some(false)) => 0.,
            _ => 1.,
        }
    }
}

/// Replay the actual installed policy and both captured random generators.
/// An incomplete execution stays unknown and is never assigned zero goal risk.
pub(super) fn assess_native(
    n: &Node,
    root: &Captured,
    human: u8,
    priority: Priority,
    captured: &crate::native_ai::Snapshot,
) -> Option<Reply> {
    assess_native_bounded(n,root,human,priority,captured,None)
}
pub(super) fn assess_native_bounded(n:&Node,root:&Captured,human:u8,priority:Priority,
    captured:&crate::native_ai::Snapshot,limit:Option<usize>)->Option<Reply> {
    let side = 1 - human;
    if !n.complete {
        return None;
    }
    let mut result = Reply {
        human_injury_cost:valuation::human_injury_cost(root,&n.context,human),
        native_ai: NativeAiCoverage::unavailable(),
        ending: None,
        native_goal_delta: None,
        valuation: valuation::breakdown_for(n, root, human, priority),
        possession_probability: 0.,
        opponent_goal_probability: 0.,
        opponent_goal_probability_upper_bound: 1.,
        scoring_example: vec![],
        completed_probability: 0.,
        replays: 0,
        policy_samples: 0,
        example: vec![],
        example_probability: 0.,
        warnings: vec![],
        positional_xp_gain: valuation::positional_xp_gain(&n.context, root, human),
        substitution_applied_probability: 0.,
    };
    if scores(&n.context)[human as usize] > scores(root)[human as usize] {
        result.ending = Some(Ending {
            kind: "human_goal".into(),
            title: "Goal · forecast complete".into(),
            detail: "The forecast stops at your goal. Recompute from the next live state.".into(),
        });
        result.native_ai.reason = "AI reply not needed: your turn scores a goal".into();
        result.possession_probability = f64::from(n.scene.players.iter()
            .any(|p| Some(p.id) == n.owner && p.team == human));
        result.opponent_goal_probability_upper_bound = 0.;
        result.completed_probability = 1.;
        result.substitution_applied_probability =
            f64::from(super::queued_change_applied(&n.steps, &n.context));
        return Some(result);
    }
    if stop(&n.context, side).is_some() {
        return None;
    }
    // Retaining possession does not skip the opponent's turn.
    let mut ai = captured.clone();
    // input_action.execute_action/execute_skip_turn disarm both teams after
    // every human input. Match action callbacks separately clear idea memory.
    crate::native_ai_runtime::Resets {
        state: !n.steps.is_empty(),
        memory: n.steps.iter().any(|s| s.native_logic.memory),
    }
    .apply(&mut ai);
    let forecast = match limit {
        Some(limit)=>crate::native_ai_forecast::forecast_with_limit(&n.scene,&n.snapshot,&n.context,&ai,side,limit),
        None=>crate::native_ai_forecast::forecast(&n.scene,&n.snapshot,&n.context,&ai,side),
    };
    match forecast {
        Err(error) => {
            result.native_ai.reason =
                format!("Native opponent reply could not be completed: {error}");
            result.warnings.push(result.native_ai.reason.clone());
        }
        Ok(f) => {
            result.ending = ending(&f.contact_context, human);
            let pending_choice = f.stop == "Human restart decision"
                && f.contact_context.restarts.iter().filter_map(|r|r.phase.as_ref())
                    .any(|p|p.kick_team==side);
            let scored =
                scores(&f.contact_context)[side as usize] > scores(&n.context)[side as usize];
            let owner = super::owner(&f.scene, &f.contact_context).ok().flatten();
            let reply_steps=f.steps;
            let mut all_steps=n.steps.clone();
            all_steps.extend(reply_steps.iter().cloned());
            let final_node = Node {
                scene: f.scene,
                context: f.contact_context,
                snapshot: f.draw_snapshot,
                owner,
                steps: all_steps,
                score: 0.,
                stop: Some("Human decision"),
                complete: true,
            };
            result.native_ai = if pending_choice {
                NativeAiCoverage{available:false,
                reason:"Native reply reaches your restart placement; subsequent opponent play depends on your choice".into(),
                opponent_scores:if scored {Some(true)}else{None}}
            } else {
                NativeAiCoverage{available:true,
                reason:"Installed native AI policy and captured AI/match RNG replayed to the next human turn or period end".into(),
                opponent_scores:Some(scored)}
            };
            if !pending_choice {
                let a=scores(&final_node.context);let b=scores(root);
                result.native_goal_delta=Some([a[0]-b[0],a[1]-b[1]]);
            }
            result.valuation = valuation::breakdown_for(&final_node, root, human, priority);
            result.human_injury_cost=valuation::human_injury_cost(root,&final_node.context,human);
            result.possession_probability = f64::from(
                final_node
                    .scene
                    .players
                    .iter()
                    .any(|p| Some(p.id) == owner && p.team == human),
            );
            result.opponent_goal_probability = f64::from(scored);
            result.opponent_goal_probability_upper_bound = if pending_choice {
                1.
            } else {
                f64::from(scored)
            };
            result.completed_probability = f64::from(!pending_choice);
            result.replays = reply_steps.len();
            result.example_probability = 1.;
            result.positional_xp_gain =
                valuation::positional_xp_gain(&final_node.context, root, human);
            result.substitution_applied_probability =
                f64::from(super::queued_change_applied(&n.steps, &final_node.context));
            if scored {
                result.scoring_example = reply_steps.clone();
            }
            result.example = reply_steps;
        }
    }
    Some(result)
}

fn generator(seed: u32) -> Generator {
    let mut words = vec![seed; 624];
    for i in 1..624 {
        words[i] = 1_812_433_253_u32
            .wrapping_mul(words[i - 1] ^ (words[i - 1] >> 30))
            .wrapping_add(i as u32);
    }
    Generator {
        seed,
        index: 0,
        cursor: 624,
        words,
    }
}
// Geometry/independent odds only. This cheaply bounds policy sampling while
// retaining action diversity instead of filling the shortlist with eight moves
// of the same player to almost identical squares.
fn prior(n: &Node, d: &Decision, side: u8) -> f64 {
    let materialized;
    let s=match d {
        Decision::Play(s)=>s,
        Decision::SharedCross{scene,receiver}=>{
            materialized=super::materialize_cross(std::rc::Rc::clone(scene),*receiver);&materialized
        }
        _=>return 30.,
    };
    let p = s.players.iter().find(|p| p.id == s.actor).unwrap();
    let forward = |x: i32| if side == 0 { x } else { 11 - x };
    let dist = |a: [i32; 2], b: [i32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) as f64;
    let odds = crate::play_calculator::calculate(s)
        .ok()
        .map_or(0., |a| a.success);
    match s.action.as_str() {
        "end_turn" => -30.,
        "precision" | "power" => 1000. * odds,
        "cannon" | "olympic" | "cross" => 100. + forward(p.x) as f64 * 5.,
        "tackle" => 80. + 200. * odds,
        "rollup" | "hard_tackle" => 100.,
        "pass" | "lofted" | "longpass" | "layoff" => {
            30. + forward(s.target[0]) as f64 * 5. + 30. * odds
        }
        "dribble" | "flankrun" | "breakin" | "feint" | "nutmeg" => {
            40. + 6. * (forward(s.target[0]) - forward(p.x)) as f64
        }
        "move" => n
            .scene
            .players
            .iter()
            .find(|b| Some(b.id) == n.owner)
            .map_or(0., |b| 40. - 6. * dist(s.target, point(b))),
        _ => 0.,
    }
}
fn key(d: &Decision) -> &str {
    match d {
        Decision::Play(s) => &s.action,
        Decision::SharedCross{..} => "cross",
        Decision::Restart(_) => "restart",
        Decision::Substitute(_) => "substitute",
    }
}
fn access(n: &Node, side: u8) -> f64 {
    let Some(ball) = n.scene.players.iter().find(|p| Some(p.id) == n.owner) else {
        return 0.;
    };
    n.scene
        .players
        .iter()
        .filter(|p| {
            p.team == side
                && !p.wall
                && Some(p.id) != n.owner
                && n.context
                    .players
                    .get(&p.id)
                    .is_some_and(|p| !p.injured && p.card != 2)
        })
        .map(|p| {
            if ball.team != side {
                let d = (p.x - ball.x).abs().max((p.y - ball.y).abs());
                let strength = crate::play_calculator::effective_attributes(p, &n.scene.weather)[2];
                let control =
                    crate::play_calculator::effective_attributes(ball, &n.scene.weather)[3].max(1.);
                let reach = match d {
                    0 | 1 => 70.,
                    2 => 25.,
                    3 => 8.,
                    _ => 0.,
                };
                reach * (strength / control).sqrt().clamp(0.5, 2.)
            } else {
                let forward = if side == 0 { p.x } else { 11 - p.x };
                (forward - 5).max(0) as f64
                    * (1. - 0.1 * (p.y - 3).abs() as f64)
                    * crate::play_calculator::effective_attributes(p, &n.scene.weather)[0]
                        .sqrt()
                        .min(20.)
            }
        })
        .sum::<f64>()
}
// A cheap RNG-blind attacking value. Native AI kick/reach builds passes and
// carries towards a finish; immediate utility alone rewards idle positioning.
fn shot_chance(scene: &super::Scene, owner: u32) -> f64 {
    let Some(p) = scene.players.iter().find(|p| p.id == owner) else {
        return 0.;
    };
    let goal = [if p.team == 0 { 11 } else { 0 }, 3];
    if (p.x - goal[0]).abs().max((p.y - 3).abs()) > 4 {
        return 0.;
    }
    let mut probe = scene.clone();
    probe.actor = owner;
    probe.ball = owner;
    probe.target = goal;
    probe.receiver = None;
    ["precision", "power", "cannon"]
        .into_iter()
        .filter_map(|action| {
            if action == "cannon" && p.abilities.get("skill_cannon_kick").copied().unwrap_or(0) == 0
            {
                return None;
            }
            probe.action = action.into();
            crate::play_calculator::calculate(&probe)
                .ok()
                .filter(|a| a.legal)
                .map(|a| a.success)
        })
        .fold(0., f64::max)
}
fn finishing_potential(n: &Node, side: u8) -> f64 {
    let Some(p) = n
        .scene
        .players
        .iter()
        .find(|p| Some(p.id) == n.owner && p.team == side)
    else {
        return 0.;
    };
    let points = n.context.restarts[side as usize].turns_remaining;
    if points < 1. || n.context.players.get(&p.id).is_some_and(|p| p.unavailable) {
        return 0.;
    }
    let mut best = shot_chance(&n.scene, p.id);
    if points < 2. || best >= 0.95 {
        return best;
    }
    let goal = if side == 0 { 11 } else { 0 };
    let mut carries = (-1..=1)
        .flat_map(|dx| (-1..=1).map(move |dy| [p.x + dx, p.y + dy]))
        .filter(|t| {
            *t != point(p)
                && (0..12).contains(&t[0])
                && (0..7).contains(&t[1])
                && (t[0] - goal).abs().max((t[1] - 3).abs()) <= 4
        })
        .collect::<Vec<_>>();
    carries.sort_by_key(|t| ((t[0] - goal).abs(), (t[1] - 3).abs()));
    for target in carries.into_iter().take(3) {
        let mut probe = n.scene.clone();
        probe.actor = p.id;
        probe.ball = p.id;
        probe.action = "dribble".into();
        probe.target = target;
        probe.receiver = None;
        let Ok(a) = crate::play_calculator::calculate(&probe) else {
            continue;
        };
        if !a.legal || crate::movement::validate_context(&probe, &n.context).is_err() {
            continue;
        }
        for q in &mut probe.players {
            if q.id == p.id {
                q.x = target[0];
                q.y = target[1];
            } else if point(q) == target {
                q.x = p.x;
                q.y = p.y;
            }
        }
        best = best.max(0.9 * a.success * shot_chance(&probe, p.id));
    }
    let mut mates = n
        .scene
        .players
        .iter()
        .filter(|q| {
            q.team == side
                && q.id != p.id
                && !q.wall
                && (q.x - goal).abs().max((q.y - 3).abs()) <= 4
        })
        .collect::<Vec<_>>();
    mates.sort_by(|a, b| b.attributes[0].total_cmp(&a.attributes[0]));
    for mate in mates.into_iter().take(3) {
        let receiver = n
            .scene
            .players
            .iter()
            .position(|q| q.id == mate.id)
            .unwrap();
        let actor = n.scene.players.iter().position(|q| q.id == p.id).unwrap();
        if n.context
            .players
            .get(&mate.id)
            .is_some_and(|p| p.unavailable)
            || crate::possession::pass_offside(&n.scene, &n.context, actor, receiver)
        {
            continue;
        }
        let mut probe = n.scene.clone();
        probe.actor = p.id;
        probe.ball = p.id;
        probe.action = "pass".into();
        probe.target = point(mate);
        probe.receiver = None;
        if let Ok(a) = crate::play_calculator::calculate(&probe) {
            if a.legal {
                best = best.max(0.9 * a.success * shot_chance(&probe, mate.id));
            }
        }
    }
    best
}
// Search ordering only: retain some defensive candidates before reply reranking.
// This estimate cannot decide an outcome and never reads a random generator.
pub(super) fn exposure(n: &Node, human: u8) -> f64 {
    let side = 1 - human;
    let Some(ball) = n.scene.players.iter().find(|p| Some(p.id) == n.owner) else {
        return 0.5;
    };
    let threat = |p: &crate::play_calculator::Footballer| {
        let distance = (p.x - if side == 0 { 11 } else { 0 })
            .abs()
            .max((p.y - 3).abs());
        let accuracy = crate::play_calculator::effective_attributes(p, &n.scene.weather)[0];
        (7 - distance).max(0) as f64 * accuracy.sqrt()
    };
    if ball.team == side {
        return threat(ball);
    }
    n.scene
        .players
        .iter()
        .filter(|p| {
            p.team == side && !p.wall && (p.x - ball.x).abs().max((p.y - ball.y).abs()) <= 1
        })
        .map(|p| threat(p))
        .fold(0., f64::max)
}
fn policy(n: &Node, side: u8) -> (Vec<(Decision, f64)>, usize, Vec<String>) {
    // Manual manager access was captured for the human. Reusing that gate for
    // the AI would reject the entire action set before any play is offered.
    // Native automatic changes remain part of the shared turn transitions.
    let options = if n.context.restarts.iter().any(|r| r.phase.is_some()) {
        match crate::restart_decisions::choices(&n.scene, &n.context) {
            Ok(v) => v,
            Err(e) => return (vec![], 0, vec![e]),
        }
        .into_iter()
        .map(Decision::Restart)
        .collect()
    } else {
        let tactical = play_candidates_for(n, side, true);
        let plays = if tactical
            .iter()
            .any(|s| !matches!(s.action.as_str(), "hold" | "end_turn"))
        {
            tactical
        } else {
            play_candidates(n, side)
        };
        plays.into_iter().map(Decision::Play).collect::<Vec<_>>()
    };
    let mut ranked = options
        .into_iter()
        .map(|d| {
            let v = prior(n, &d, side);
            (d, v)
        })
        .collect::<Vec<_>>();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut selected = vec![];
    // One per action first; a second pass fills remaining slots with alternatives.
    let mut kinds = std::collections::BTreeSet::new();
    let mut remaining = vec![];
    for (d, _) in ranked {
        if selected.len() < CANDIDATES && kinds.insert(key(&d).to_string()) {
            selected.push(d);
        } else {
            remaining.push(d);
        }
    }
    selected.extend(
        remaining
            .into_iter()
            .take(CANDIDATES.saturating_sub(selected.len())),
    );
    let initial_access = access(n, side);
    let mut utilities = vec![];
    let mut plans = std::collections::BTreeMap::new();
    let mut samples = 0;
    let mut warnings = std::collections::BTreeSet::new();
    for d in selected {
        let mut sum = 0.;
        let mut valid = 0;
        for sample in 0..SAMPLES {
            let mut hypothetical = n.clone();
            // Common independent samples compare choices fairly. Neither seed,
            // words nor cursor of either real stream participates in selection.
            hypothetical.snapshot.generator =
                generator(5489_u32.wrapping_add(sample as u32 * 104729));
            hypothetical.context.campaign_generator =
                generator(7919_u32.wrapping_add(sample as u32 * 65537));
            samples += 1;
            match advance(&hypothetical, d.clone(), side, &n.context) {
                Ok(next) => {
                    let mut utility = valuation::breakdown(&next, &n.context, side);
                    // Human training priorities must not make the AI farm XP.
                    utility.positional_xp = 0.;
                    let potential = if next.owner.is_some_and(|id| {
                        next.scene
                            .players
                            .iter()
                            .any(|p| p.id == id && p.team == side)
                    }) && next.context.restarts[side as usize].turns_remaining
                        >= 1.
                    {
                        let availability = next
                            .context
                            .players
                            .iter()
                            .map(|(id, p)| (*id, p.unavailable))
                            .collect::<Vec<_>>();
                        let plan_key = serde_json::to_vec(&(
                            &next.scene,
                            next.owner,
                            next.context.restarts[side as usize].turns_remaining,
                            next.context.ball_hand,
                            next.context.ball_head,
                            availability,
                        ))
                        .unwrap();
                        *plans
                            .entry(plan_key)
                            .or_insert_with(|| finishing_potential(&next, side))
                    } else {
                        0.
                    };
                    sum +=
                        utility.total() + access(&next, side) - initial_access + 900. * potential;
                    valid += 1;
                }
                Err(e) => {
                    if warnings.len() < 8 {
                        warnings.insert(e);
                    }
                }
            }
        }
        // A failed sample is not silently treated as a successful outcome.
        // The policy omits choices whose probabilistic replay is unsupported.
        if valid == SAMPLES {
            utilities.push((d, sum / SAMPLES as f64));
        }
    }
    if utilities.is_empty() {
        return (vec![], samples, warnings.into_iter().collect());
    }
    // Model four likely alternatives per decision. A normal three-point
    // response then fits in 4 + 16 + 64 conditional replays, rather than
    // truncating most probability mass after its first action.
    utilities.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut finish = vec![];
    let mut other = vec![];
    for item in utilities {
        if matches!(
            key(&item.0),
            "precision" | "power" | "cannon" | "olympic" | "cross"
        ) && finish.len() < 2
        {
            finish.push(item);
        } else {
            other.push(item);
        }
    }
    other.truncate(4 - finish.len());
    finish.extend(other);
    let utilities = finish;
    let max = utilities
        .iter()
        .map(|(_, v)| *v)
        .fold(f64::NEG_INFINITY, f64::max);
    // Smooth noisy preference over expected utility. Native set_action adds
    // decision noise; 120 is a model parameter, NOT the native noise constant.
    let weights = utilities
        .iter()
        .map(|(_, v)| ((v - max) / 120.).exp())
        .collect::<Vec<_>>();
    let total = weights.iter().sum::<f64>();
    (
        utilities
            .into_iter()
            .zip(weights)
            .map(|((d, _), w)| (d, w / total))
            .collect(),
        samples,
        warnings.into_iter().collect(),
    )
}
struct Branch {
    node: Node,
    probability: f64,
}
#[cfg(test)]
pub(super) fn assess(n: &Node, root: &Captured, human: u8) -> Option<Reply> {
    assess_for(n, root, human, Priority::Balanced)
}
pub(super) fn assess_for(
    n: &Node,
    root: &Captured,
    human: u8,
    priority: Priority,
) -> Option<Reply> {
    assess_limited(n, root, human, priority, BUDGET)
}
fn assess_limited(
    n: &Node,
    root: &Captured,
    human: u8,
    priority: Priority,
    budget: usize,
) -> Option<Reply> {
    let side = 1 - human;
    if !n.complete || stop(&n.context, side).is_some() {
        return None;
    }
    let mut start = n.clone();
    start.steps.clear();
    start.stop = None;
    start.complete = false;
    let mut frontier = vec![Branch {
        node: start,
        probability: 1.,
    }];
    let mut leaves = vec![];
    let (mut replays, mut policy_samples) = (0, 0);
    let mut warnings = std::collections::BTreeSet::new();
    for depth in 0..DEPTH {
        let mut next = vec![];
        for b in frontier.drain(..) {
            if replays >= budget {
                leaves.push((b, false));
                continue;
            }
            let (choices, count, problems) = policy(&b.node, side);
            for p in problems {
                if warnings.len() < 8 {
                    warnings.insert(p);
                }
            }
            policy_samples += count;
            if choices.is_empty() {
                leaves.push((b, false));
                continue;
            }
            for (choice, probability) in choices {
                let mass = b.probability * probability;
                if mass == 0. {
                    continue;
                }
                if replays >= budget {
                    leaves.push((
                        Branch {
                            node: b.node.clone(),
                            probability: mass,
                        },
                        false,
                    ));
                    continue;
                }
                replays += 1;
                match advance(&b.node, choice, side, root) {
                    Ok(node) => {
                        let done = stop(&node.context, side).is_some_and(|(_, complete)| complete);
                        let branch = Branch {
                            node,
                            probability: mass,
                        };
                        if done || depth + 1 == DEPTH {
                            leaves.push((branch, done));
                        } else {
                            next.push(branch);
                        }
                    }
                    Err(e) => {
                        if warnings.len() < 8 {
                            warnings.insert(e);
                        }
                        leaves.push((
                            Branch {
                                node: b.node.clone(),
                                probability: mass,
                            },
                            false,
                        ));
                    }
                }
            }
        }
        // Preserve the other branches as explicitly incomplete leaves. This is
        // probability pruning, not perfect-RNG selection of the best AI result.
        next.sort_by(|a, b| b.probability.total_cmp(&a.probability));
        if next.len() > WIDTH {
            leaves.extend(next.drain(WIDTH..).map(|b| (b, false)));
        }
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }
    leaves.extend(frontier.into_iter().map(|b| (b, false)));
    let mut result = Reply {
        human_injury_cost:0.,
        native_ai: NativeAiCoverage::unavailable(),
        ending: None,
        native_goal_delta: None,
        valuation: Breakdown::default(),
        possession_probability: 0.,
        opponent_goal_probability: 0.,
        opponent_goal_probability_upper_bound: 0.,
        scoring_example: vec![],
        completed_probability: 0.,
        replays,
        policy_samples,
        example: vec![],
        example_probability: 0.,
        warnings: warnings.into_iter().collect(),
        positional_xp_gain: 0.,
        substitution_applied_probability: 0.,
    };
    let mut scoring_example_probability = 0.;
    for (b, complete) in leaves {
        result.human_injury_cost+=valuation::human_injury_cost(root,&b.node.context,human)*b.probability;
        result.valuation.add_scaled(
            &valuation::breakdown_for(&b.node, root, human, priority),
            b.probability,
        );
        result.positional_xp_gain +=
            valuation::positional_xp_gain(&b.node.context, root, human) * b.probability;
        if super::queued_change_applied(&n.steps, &b.node.context) {
            result.substitution_applied_probability += b.probability;
        }
        if b.node
            .scene
            .players
            .iter()
            .any(|p| Some(p.id) == b.node.owner && p.team == human)
        {
            result.possession_probability += b.probability;
        }
        if scores(&b.node.context)[side as usize] > scores(&n.context)[side as usize] {
            result.opponent_goal_probability += b.probability;
            result.opponent_goal_probability_upper_bound += b.probability;
            if b.probability > scoring_example_probability {
                result.scoring_example = b.node.steps.clone();
                scoring_example_probability = b.probability;
            }
        } else if !complete {
            result.opponent_goal_probability_upper_bound += b.probability;
        }
        if complete {
            result.completed_probability += b.probability;
        }
        if b.probability > result.example_probability {
            result.example = b.node.steps;
            result.example_probability = b.probability;
        }
    }
    result.opponent_goal_probability = result.opponent_goal_probability.clamp(0., 1.);
    result.opponent_goal_probability_upper_bound = result
        .opponent_goal_probability_upper_bound
        .clamp(result.opponent_goal_probability, 1.);
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn possession_state() -> crate::simulation::State {
        let checkpoint: crate::match_checkpoint::Checkpoint = serde_json::from_str(
            include_str!("../../tests/fixtures/win-goal-preferences-checkpoint.json")).unwrap();
        checkpoint.restore().unwrap()
    }
    #[test]
    fn human_goal_ends_horizon_without_replaying_ai_or_consuming_rng() {
        let state = possession_state();
        let human = state.draw_snapshot.human.iter().position(|v| *v).unwrap() as u8;
        let root = state.contact_context;
        let mut scene = state.scene;
        scene.actor = super::super::owner(&scene, &root).unwrap().unwrap();
        scene.action = "precision".into();
        scene.target = [if human == 0 {11} else {0}, 3];
        scene.receiver = None;
        let start = Node {owner: Some(scene.actor), scene, context: root.clone(),
            snapshot: state.draw_snapshot, steps: vec![], score: 0., stop: None, complete: false};
        let n = advance(&start, Decision::Play(start.scene.clone()), human, &root).unwrap();
        assert_eq!(scores(&n.context)[human as usize], scores(&root)[human as usize] + 1.);
        assert_eq!(n.steps.last().unwrap().goal_delta[human as usize],1.);
        assert_eq!(n.steps.last().unwrap().goal_delta[1-human as usize],0.);
        let mut ai = state.native_ai_snapshot.unwrap();
        // A goal must not require even a usable opponent continuation.
        ai.continuation_complete = false;
        let input = serde_json::to_value((&n.context, &n.snapshot, &ai)).unwrap();
        let r = assess_native(&n, &root, human, Priority::Balanced, &ai).unwrap();
        assert_eq!(r.ending.as_ref().unwrap().kind, "human_goal");
        assert!(!r.native_ai.available);
        assert_eq!(r.native_ai.opponent_scores, None);
        assert_eq!(r.replays, 0);
        assert!(r.example.is_empty());
        assert_eq!(r.completed_probability, 1.);
        assert_eq!(r.native_goal_risk_upper_bound(), 0.);
        assert_eq!(r.valuation.total(), valuation::breakdown_for(&n, &root, human, Priority::Balanced).total());
        assert_eq!(serde_json::to_value((&n.context, &n.snapshot, &ai)).unwrap(), input);
    }
    #[test]
    fn retained_possession_still_replays_the_native_opponent_turn() {
        // Independently recorded: the human keeps the ball when ending the
        // turn, then the AI moves, tackles and scores.
        let i: crate::native_ai_forecast::tests::Input = serde_json::from_str(
            include_str!("../../tests/fixtures/native-scoring-reply-before.json")).unwrap();
        let human = i.draw_snapshot.human.iter().position(|v| *v).unwrap() as u8;
        let root = i.contact_context.clone();
        let (scene, snapshot, context, step) = crate::native_ai_adapter::replay(
            &i.scene, &i.draw_snapshot, &i.contact_context, human,
            &crate::native_ai_runtime::Operation::EndTurn).unwrap();
        let owner = super::super::owner(&scene, &context).unwrap();
        assert!(scene.players.iter().any(|p| Some(p.id) == owner && p.team == human));
        let n = Node {scene, snapshot, context, owner, steps: vec![step],
            score: 0., stop: Some("Opponent turn"), complete: true};
        let ai = i.native_ai_snapshot;
        let input = serde_json::to_value((&n.context, &n.snapshot, &ai)).unwrap();
        let r = assess_native(&n, &root, human, Priority::Balanced, &ai).unwrap();
        assert!(r.native_ai.available, "{}", r.native_ai.reason);
        assert!(r.replays > 0);
        assert_eq!(r.native_ai.opponent_scores, Some(true));
        assert!(r.example.iter().any(|s|s.goal_delta[1-human as usize]>0.),"the actual scoring AI step carries its score change");
        assert_eq!(r.policy_samples, 0);
        assert_ne!(r.ending.as_ref().map(|e| e.kind.as_str()), Some("human_goal"));
        assert_eq!(serde_json::to_value((&n.context, &n.snapshot, &ai)).unwrap(), input);
    }
    fn native_node() -> (Node, crate::native_ai::Snapshot) {
        let i = crate::native_ai_forecast::tests::projected();
        (
            Node {
                owner: super::super::owner(&i.scene, &i.contact_context).unwrap(),
                scene: i.scene,
                snapshot: i.draw_snapshot,
                context: i.contact_context,
                steps: vec![],
                score: 0.,
                stop: Some("Opponent turn"),
                complete: true,
            },
            i.native_ai_snapshot,
        )
    }
    #[test]
    fn human_shot_pressure_survives_reply_ranking_without_entering_opponent_instructions() {
        let (mut n,mut ai)=native_node();
        crate::native_ai_runtime::Resets {state:true,memory:false}.apply(&mut ai);
        let root=n.context.clone();
        let before=assess_native(&n,&root,1,Priority::Balanced,&ai).unwrap();
        // Isolate persistence of a human prefix's already classified shot.
        let mut shot=before.example[0].clone();
        shot.name="Stored human shot".into();shot.saved_shots=[0,1];
        shot.native_logic=Default::default();
        n.steps.push(shot);
        let after=assess_native(&n,&root,1,Priority::Balanced,&ai).unwrap();
        assert_eq!(after.valuation.pressure-before.valuation.pressure,100.);
        assert_eq!(after.example.len(),before.example.len());
        assert!(after.example.iter().all(|s|s.name!="Stored human shot"));
    }
    #[test]
    fn reply_ending_identifies_half_time_full_time_and_restart_owner() {
        let (n, _) = native_node(); let mut c = n.context;
        let t = c.turn_state.as_mut().unwrap(); t.terminated=true; t.period=1;
        assert_eq!(ending(&c,1).unwrap().title,"Half-time");
        c.turn_state.as_mut().unwrap().period=2;
        assert_eq!(ending(&c,1).unwrap().title,"Full-time");
        c.turn_state.as_mut().unwrap().terminated=false;
        for r in &mut c.restarts {r.first_move=false;r.goal_kick=false;r.phase=None;}
        for (kind,title) in [("corner","Corner kick"),("free_kick","Free kick"),("penalty","Penalty kick"),("throw_in","Throw-in")] {
            c.restarts[0].phase=Some(crate::arrangements::Phase {kind:kind.into(),kick_team:0,active_team:1,
                move_count:0,throw_range:None,ball:[0,0],wall_position:None,penalty:None,victim_link_id:None});
            let e=ending(&c,1).unwrap();
            assert_eq!(e.title,format!("{title} · Opponent"));
            assert_eq!(e.detail,"Your setup decision is next.");
        }
        c.restarts[0].phase=None;
        c.restarts[c.active_team() as usize].first_move=true;
        assert!(ending(&c,1).unwrap().title.starts_with("Kick-off"));
    }
    #[test]
    fn native_scoring_reply_drives_goal_risk_and_valuation_without_sampling() {
        let (n, ai) = native_node();
        let root = n.context.clone();
        let r = assess_native(&n, &root, 1, Priority::Balanced, &ai).unwrap();
        assert!(r.native_ai.available);
        assert_eq!(r.native_ai.opponent_scores, Some(true));
        assert_eq!(r.native_goal_risk_upper_bound(), 1.);
        assert_eq!(r.opponent_goal_probability, 1.);
        assert_eq!(r.policy_samples, 0);
        assert_eq!(r.completed_probability, 1.);
        assert_eq!(r.example.len(), 3);
        assert!(r.valuation.goals < 0.);
        let mut missing = ai;
        missing.continuation_complete = false;
        missing.teams[0].armed = true;
        let r = assess_native(&n, &root, 1, Priority::Balanced, &missing).unwrap();
        assert!(!r.native_ai.available);
        assert_eq!(r.native_ai.opponent_scores, None);
        assert_eq!(r.native_goal_risk_upper_bound(), 1.);
        assert_eq!(r.completed_probability, 0.);
        assert!(r.native_ai.reason.contains("not captured completely"));
    }

    fn fixture() -> Node {
        let (scene, context, snapshot) = crate::turn_search::tests::fixture();
        Node {
            scene,
            context,
            snapshot,
            owner: Some(101),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        }
    }
    fn signature(n: &Node) -> Vec<(String, f64)> {
        policy(n, 0)
            .0
            .into_iter()
            .map(|(d, p)| {
                (
                    match d {
                        Decision::Play(s) => {
                            format!("{}:{}:{:?}:{:?}", s.actor, s.action, s.target, s.receiver)
                        }
                        _ => key(&d).into(),
                    },
                    p,
                )
            })
            .collect()
    }
    #[test]
    fn unexpanded_reply_is_unknown_instead_of_a_zero_goal_risk() {
        let mut n = fixture();
        n.complete = true;
        n.context.restarts[0].turns_remaining = 0.;
        n.context.restarts[1].turns_remaining = 3.;
        let r = assess_limited(&n, &n.context, 0, Priority::Balanced, 0).unwrap();
        assert_eq!(r.opponent_goal_probability, 0.);
        assert_eq!(r.opponent_goal_probability_upper_bound, 1.);
        assert_eq!(r.completed_probability, 0.);
    }
    #[test]
    fn reply_retains_a_pass_then_scoring_shot_instead_of_idle_moves() {
        let v: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/keeper-reply-search.json"
        ))
        .unwrap();
        let mut n = Node {
            scene: serde_json::from_value(v["scene"].clone()).unwrap(),
            context: serde_json::from_value(v["context"].clone()).unwrap(),
            snapshot: serde_json::from_value(v["snapshot"].clone()).unwrap(),
            owner: Some(6),
            steps: vec![],
            score: 0.,
            stop: Some("Opponent turn"),
            complete: true,
        };
        let mut edge = 0;
        for p in n
            .scene
            .players
            .iter_mut()
            .filter(|p| p.team == 1 && !p.is_goalkeeper())
        {
            p.x = 10 - edge / 2;
            p.y = if edge % 2 == 0 { 0 } else { 6 };
            edge += 1;
            n.context.players.get_mut(&p.id).unwrap().position = point(p);
        }
        n.scene.ball = 6;
        n.scene.actor = 6;
        n.context.ball_position = [5, 1];
        n.context.restarts[0].ball_slot = 5;
        n.context.restarts[0].turns_remaining = 2.;
        n.context.restarts[1].ball_slot = -1;
        n.context.restarts[1].turns_remaining = 0.;
        n.context.restarts[0].first_move = false;
        n.context.game.tutorial_foul = -1;
        n.context.ball_hand = false;
        n.context.ball_head = false;
        n.context.synchronize_roster(&n.scene).unwrap();
        n.snapshot.balanced = false;
        n.snapshot.low_random = 0;
        n.snapshot.generator.cursor = 0;
        n.snapshot.generator.words.fill(0);
        let root = n.context.clone();
        let before = serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap();
        let r = assess_for(&n, &root, 1, Priority::Balanced).unwrap();
        assert!(
            r.opponent_goal_probability > 0.01,
            "goal path was lost: {} {:?}",
            r.opponent_goal_probability,
            r.warnings
        );
        assert!(r.scoring_example.iter().any(|s| s.action == "pass"));
        assert!(r
            .scoring_example
            .iter()
            .any(|s| matches!(s.action.as_str(), "precision" | "power")));
        assert!(r.opponent_goal_probability_upper_bound >= r.opponent_goal_probability);
        assert_eq!(
            serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap(),
            before
        );
    }
    #[test]
    fn opponent_preferences_cannot_see_either_future_rng_stream() {
        let n = fixture();
        let before = serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap();
        let a = signature(&n);
        assert!(a.len() > 1);
        assert!((a.iter().map(|(_, p)| p).sum::<f64>() - 1.).abs() < 1e-12);
        let mut other = n.clone();
        other.snapshot.generator = generator(12_345);
        other.context.campaign_generator = generator(98_765);
        assert_eq!(signature(&other), a);
        assert_eq!(
            serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap(),
            before
        );
    }
    #[test]
    fn human_manager_access_cannot_block_opponent_play_generation() {
        let mut n = fixture();
        n.context.manual_changes_allowed = Some(true);
        // No native backup manager state exists in this compact fixture.
        assert!(!policy(&n, 0).0.is_empty());
    }
    #[test]
    fn possession_is_discounted_when_the_next_team_can_tackle() {
        let mut n = fixture();
        // Isolate ball retention from campaign foul/restart records, which
        // this compact two-player fixture deliberately does not capture.
        n.context.game.tutorial_foul = -1;
        n.owner = Some(1);
        n.scene.ball = 1;
        n.context.restarts[0].ball_slot = 0;
        n.context.restarts[1].ball_slot = -1;
        n.context.ball_position = point(&n.scene.players[0]);
        let root = n.context.clone();
        let end = play_candidates(&n, 0)
            .into_iter()
            .find(|s| s.action == "end_turn")
            .unwrap();
        let exposed = advance(&n, Decision::Play(end), 0, &root).unwrap();
        let tackle = play_candidates(&exposed, 1)
            .into_iter()
            .find(|s| s.action == "tackle")
            .expect("adjacent opponent has a legal tackle");
        let duel = advance(&exposed, Decision::Play(tackle), 1, &root).unwrap();
        assert_eq!(
            duel.owner,
            Some(101),
            "{:?}",
            duel.steps.last().map(|s| (&s.outcome, &s.draws))
        );
        let risk = assess(&exposed, &root, 0).unwrap();
        assert!(risk.replays > 0);
        assert!(
            risk.possession_probability < 0.999,
            "nearby opponent can win the ball: {} {:?}",
            risk.possession_probability,
            risk.warnings
        );
        let mut protected = exposed.clone();
        let p = protected
            .scene
            .players
            .iter_mut()
            .find(|p| p.id == 101)
            .unwrap();
        p.x = 9;
        p.y = 6;
        let p = protected.context.players.get_mut(&101).unwrap();
        p.position = [9, 6];
        p.attribute_model.as_mut().unwrap().position = [9, 6];
        let safe = assess(&protected, &root, 0).unwrap();
        assert!(safe.possession_probability > risk.possession_probability);
    }
    #[test]
    fn replies_preserve_probability_mass_and_do_not_enter_human_instructions() {
        let n = fixture();
        let root = n.context.clone();
        let end = super::super::play_candidates(&n, 0)
            .into_iter()
            .find(|s| s.action == "end_turn")
            .unwrap();
        let next = advance(&n, Decision::Play(end), 0, &root).unwrap();
        let before = serde_json::to_value((&next.scene, &next.context, &next.snapshot)).unwrap();
        let r = assess(&next, &root, 0).unwrap();
        assert!(r.replays > 0 && r.policy_samples > 0);
        assert!(!r.native_ai.available);
        assert!(r.native_ai.opponent_scores.is_none());
        // Completing a sampled shortlist cannot certify native-AI safety.
        let mut sampled_safe = r.clone();
        sampled_safe.completed_probability = 1.;
        sampled_safe.opponent_goal_probability = 0.;
        sampled_safe.opponent_goal_probability_upper_bound = 0.;
        assert_eq!(sampled_safe.native_goal_risk_upper_bound(), 1.);
        let json = serde_json::to_value(&sampled_safe).unwrap();
        assert!(json["native_ai"]["opponent_scores"].is_null());

        assert!((0. ..=1.000000001).contains(&r.completed_probability));
        assert!((0. ..=1.000000001).contains(&r.possession_probability));
        assert!(r.example.iter().all(|s| s.actor.is_none_or(|id| id == 101)));
        assert!(next.steps.iter().all(|s| s.actor == Some(1)));
        // Goal totals are identical throughout this two-player fixture; a
        // constant component must retain exactly its full probability mass.
        let mut goal_root = root.clone();
        goal_root.restarts[0].roster.as_mut().unwrap().score = -1.;
        let with_goal = assess(&next, &goal_root, 0).unwrap();
        assert!((with_goal.valuation.goals - r.valuation.goals - 1000.).abs() < 1e-8);
        assert_eq!(
            serde_json::to_value((&next.scene, &next.context, &next.snapshot)).unwrap(),
            before
        );
    }
}
