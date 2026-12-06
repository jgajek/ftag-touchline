//! Bounded deterministic search of the current human team turn.
//! Choices branch; random generators are copied from each resulting state.
//! Human lines are reranked with a bounded, RNG-blind opponent policy.
use crate::{
    discipline::Captured,
    draw_forecast::Snapshot,
    format::Result,
    play_calculator::{point, Scene},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[path = "corner_attack.rs"]
mod corner_attack;
#[path = "turn_continue.rs"]
mod continuation;
#[path="turn_defensive_cover.rs"]
mod defensive_cover;
#[path = "turn_reply.rs"]
mod reply;
#[path = "turn_simplify.rs"]
mod simplify;
#[path = "turn_value.rs"]
mod valuation;
pub(crate) fn positional_xp_gains(before:&Captured,after:&Captured)->[f64;2] {
    [0,1].map(|side|valuation::positional_xp_gain(after,before,side))
}
pub(crate) use valuation::development_weights;
pub(crate) use valuation::is_loan;
pub(crate) use valuation::human_injury_cost;
pub(crate) fn development_xp_gain(before:&Captured,after:&Captured,side:u8,weights:&[f64])->f64 {
    valuation::development_xp_gain(after,before,side,weights)
}
#[path="turn_native_review.rs"]
mod native_review;
#[cfg(feature="refunded-outlet-prior")]
#[path="turn_refunded_outlet.rs"]
mod refunded_outlet;
#[cfg(test)]
#[path="turn_heading_research.rs"]
mod heading_research;
#[cfg(test)]
#[path="turn_cross_research.rs"]
mod cross_research;
#[cfg(any(feature="heading-support-review",feature="crossing-audit"))]
#[path="turn_heading_review.rs"]
mod heading_review;
#[cfg(feature="crossing-audit")]
#[path="turn_crossing_audit.rs"]
pub mod crossing_audit;
#[path="turn_setpiece_review.rs"]
mod setpiece_review;
#[path="turn_corner_routes.rs"]
mod corner_routes;
#[cfg(feature="native-reply-review")]
pub fn native_review_stats()->serde_json::Value {native_review::stats()}
#[cfg(feature="possession-exit-review")]
pub fn possession_exit_stats()->serde_json::Value {native_review::stats()}
#[cfg(feature="native-reply-review")]
pub fn reset_native_review_stats(){native_review::reset();}
#[path = "corner_defense.rs"]
mod corner_defense;
pub use reply::Reply;
pub use valuation::{Breakdown, Priority};

/// How full-match search values immediate, zero-clock squad changes.
/// Both modes share candidate generation, forecasts and native legality.
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all="snake_case")]
pub enum ImmediateChanges {
    #[default]
    Continuation,
    SetupValue,
}
fn continuation_changes(value:&ImmediateChanges)->bool {*value==ImmediateChanges::Continuation}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    pub beam_width: usize,
    pub max_actions: usize,
    pub replay_budget: usize,
    pub results: usize,
    pub priority: Priority,
    #[serde(skip_serializing_if="Option::is_none")]
    pub score_tactics:Option<crate::score_tactics::ScoreTactics>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub conditional_search:Option<crate::conditional_search::ConditionalSearch>,
    #[serde(skip_serializing_if="continuation_changes")]
    pub immediate_changes:ImmediateChanges,
    /// Optional bounded native goal-veto review in full-match simulation.
    #[serde(skip_serializing_if="no_native_reply_review")]
    pub native_reply_review: bool,
    /// Explicit human health-aware reply experiment; requires reply review.
    #[serde(skip_serializing_if="no_native_reply_review")]
    pub native_health_review: bool,
    /// Exact bounded free-kick route search, selected by complete-match review.
    #[serde(skip_serializing_if="no_native_reply_review")]
    pub setpiece_route_review: bool,
    /// Compound defensive heading lanes, selected by a complete-match comparison.
    #[serde(skip_serializing_if="no_native_reply_review")]
    pub corner_route_review: bool,
    /// Bounded exposed-carrier shot exits; evaluated as a whole-match tactic.
    #[serde(skip_serializing_if="no_native_reply_review")]
    pub possession_exit_review: bool,
}
fn no_native_reply_review(value:&bool)->bool {!*value}
impl Default for Options {
    fn default() -> Self {
        Self {
            beam_width: 12,
            max_actions: 8,
            replay_budget: 1500,
            results: 3,
            priority: Priority::Balanced,
            score_tactics:None,conditional_search:None,
            immediate_changes:ImmediateChanges::Continuation,
            native_reply_review: false,
            native_health_review: false,
            setpiece_route_review: false,
            corner_route_review: false,
            possession_exit_review: false,
        }
    }
}
#[derive(Clone, Serialize)]
pub struct ContactEvent {
    pub offender: u32,
    pub offender_name: String,
    pub victim: u32,
    pub victim_name: String,
    pub resolution: crate::discipline::Resolution,
}
#[derive(Clone, Serialize)]
pub struct AutomaticMove {
    pub player: u32,
    pub name: String,
    pub from: [i32; 2],
    pub to: [i32; 2],
    pub reason: String,
}
fn no_goals(v:&[f32;2])->bool {v.iter().all(|g|*g==0.)}
#[derive(Clone, Serialize)]
pub struct Step {
    #[serde(skip)]
    pub(crate) setpiece_opportunity:bool,
    #[serde(skip)]
    pub native_logic: crate::native_ai_runtime::Resets,
    pub actor: Option<u32>,
    pub name: String,
    pub action: String,
    pub target: [i32; 2],
    pub receiver: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receiver_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_player_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_player_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_player_position: Option<[i32; 2]>,
    pub outcome: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<String>,
    #[serde(skip)]
    pub saved_shots: [u32;2],
    #[serde(skip_serializing_if="no_goals")]
    pub goal_delta:[f32;2],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<ContactEvent>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub automatic_moves: Vec<AutomaticMove>,
    pub draws: Vec<[u32; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub draw_labels: Vec<String>,
    pub points_remaining: f32,
    pub positional_xp_gain: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ball_owner_name: Option<String>,
    pub predicted_ball_position: [i32; 2],
    pub projected_positions: Vec<(u32, [i32; 2])>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restart_choice: Option<crate::restart_decisions::Choice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub substitution_choice: Option<crate::substitution_decisions::Choice>,
}
#[derive(Clone, Serialize)]
pub struct Line {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corner_attack: Option<corner_attack::Analysis>,
    pub steps: Vec<Step>,
    pub score: f64,
    pub goals: [f32; 2],
    pub ball_owner: Option<u32>,
    pub stop: String,
    pub complete: bool,
    pub valuation: Breakdown,
    pub opponent_reply: Option<Reply>,
    pub positional_xp_gain: f64,
    pub defensive_priority: bool,
    pub reply_goal_risk_upper_bound: f64,
}
#[derive(Clone, Serialize)]
pub struct Evaluation {
    pub cache_hit: bool,
    pub elapsed_ms: u64,
    pub priority: Priority,
    pub human_team: u8,
    pub initial_points: f32,
    pub initial_phase: Option<String>,
    pub lines: Vec<Line>,
    pub replays: usize,
    pub tactical_replays: usize,
    pub positioning_replays: usize,
    pub simplification_replays: usize,
    pub finishing_replays: usize,
    pub continuation_replays: usize,
    pub continuation_reviews: usize,
    pub rejected_replays: usize,
    pub red_card_exclusions: usize,
    pub rejected_reasons: Vec<String>,
    pub pruned: usize,
    pub budget_exhausted: bool,
    pub warnings: Vec<String>,
}
#[derive(Clone)]
struct Node {
    scene: Scene,
    snapshot: Snapshot,
    context: Captured,
    owner: Option<u32>,
    steps: Vec<Step>,
    score: f64,
    stop: Option<&'static str>,
    complete: bool,
}
#[derive(Clone)]
enum Decision {
    Play(Scene),
    SharedCross {scene:std::rc::Rc<Scene>,receiver:Option<u32>},
    Restart(crate::restart_decisions::Choice),
    Substitute(crate::substitution_decisions::Choice),
}

fn materialize_cross(scene:std::rc::Rc<Scene>,receiver:Option<u32>)->Scene {
    let mut scene=std::rc::Rc::try_unwrap(scene).unwrap_or_else(|s|(*s).clone());
    scene.receiver=receiver;scene
}
impl Decision {
    fn into_play(self)->Scene {
        match self {
            Self::Play(s)=>s,
            Self::SharedCross{scene,receiver}=>materialize_cross(scene,receiver),
            _=>unreachable!("Only generated play choices are materialized here"),
        }
    }
}

#[cfg(test)]
mod linked_special_tests {
    use super::*;
    #[test]
    fn rerouted_flank_run_keeps_a_fatigued_followup_pass_in_the_candidate_set() {
        use crate::roster::Value;
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        let own = c.restarts[0].roster.as_mut().unwrap();
        own.players[1].put("class", Value::Number(2.)).unwrap();
        own.players[1].put("class_star", Value::Number(2.)).unwrap();
        own.players[1]
            .put(
                "class2",
                Value::Object(vec![("a".into(), Value::Text("lm".into()))]),
            )
            .unwrap();
        own.players[2]
            .put("placement", Value::Vector(vec![3., 1.]))
            .unwrap();
        own.players[3]
            .put("placement", Value::Vector(vec![3., 2.]))
            .unwrap();
        let other = c.restarts[1].roster.as_mut().unwrap();
        other.players[2]
            .put("placement", Value::Vector(vec![3., 1.]))
            .unwrap();
        other.players[3]
            .put("placement", Value::Vector(vec![3., 2.]))
            .unwrap();
        crate::field_match_reload::replace(
            &mut c,
            &mut s,
            0,
            crate::field_reload::ReloadRequest {
                time: 0.2,
                remove_keeper: false,
                touch_formation: false,
            },
        )
        .unwrap();
        crate::field_match_reload::replace(
            &mut c,
            &mut s,
            1,
            crate::field_reload::ReloadRequest {
                time: 0.2,
                remove_keeper: false,
                touch_formation: false,
            },
        )
        .unwrap();
        let own = c.restarts[0].roster.as_ref().unwrap();
        let runner_id = own
            .active
            .iter()
            .find(|m| m.manage_id == 1)
            .unwrap()
            .field_id;
        let receiver_id = own
            .active
            .iter()
            .find(|m| m.manage_id == 2)
            .unwrap()
            .field_id;
        let spare_id = own
            .active
            .iter()
            .find(|m| m.manage_id == 3)
            .unwrap()
            .field_id;
        s.actor = runner_id;
        s.ball = runner_id;
        s.action = "flankrun".into();
        s.target = [8, 1];
        assert_eq!(
            s.players.iter().find(|p| p.id == runner_id).unwrap().class,
            "LM"
        );
        for (id, pos) in [
            (runner_id, [4, 1]),
            (receiver_id, [7, 3]),
            (spare_id, [3, 6]),
            (102, [6, 2]),
            (103, [7, 2]),
        ] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = pos[0];
            p.y = pos[1];
            let n = c.players.get_mut(&id).unwrap();
            n.position = pos;
            n.attribute_model.as_mut().unwrap().position = pos;
        }
        s.players
            .iter_mut()
            .find(|p| p.id == runner_id)
            .unwrap()
            .energy = 46.;
        c.players.get_mut(&runner_id).unwrap().energy = 46.;
        c.ball_position = [4, 1];
        c.ball_head = false;
        c.ball_hand = false;
        c.restarts[0].turns_remaining = 2.;
        c.restarts[1].turns_remaining = 0.;
        c.game.tutorial_offside = -1;
        c.synchronize_roster(&s).unwrap();
        let mut r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        r.human = [true, false];
        r.balanced = false;
        r.low_random = 0;
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        let original = serde_json::to_value((&s, &c, &r)).unwrap();
        let root = c.clone();
        let n = Node {
            scene: s.clone(),
            context: c.clone(),
            snapshot: r,
            owner: Some(runner_id),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let first = advance(&n, Decision::Play(s.clone()), 0, &root).unwrap();
        assert_eq!(first.steps[0].outcome, "Run rerouted");
        assert_eq!(first.steps[0].draws, vec![[1, 1]]);
        assert_eq!(first.owner, Some(runner_id));
        assert!(!first.complete);
        assert_eq!(first.context.restarts[0].turns_remaining, 1.);
        let runner = first
            .scene
            .players
            .iter()
            .find(|p| p.id == runner_id)
            .unwrap();
        assert_eq!(point(runner), [8, 0]);
        assert_eq!(runner.energy, 42.);
        assert!(!first.context.players[&runner_id].unavailable);
        let pass = play_candidates(&first, 0)
            .into_iter()
            .find(|p| p.actor == runner_id && p.action == "pass" && p.target == [7, 3])
            .expect("a reroute does not disable the carrier's next pass");
        let replay = crate::movement::forecast(&pass, &first.snapshot, &first.context).unwrap();
        let passing = replay
            .stages
            .iter()
            .find(|s| s.potentials.is_some())
            .unwrap();
        let expected = crate::native_math::attribute_roll(
            crate::native_math::effective_attribute(
                runner.attributes[1],
                runner.post_condition_attributes[1],
                runner.energy,
                &first.scene.weather,
                1,
            ),
            1.,
        );
        assert_eq!(passing.potentials.unwrap()[0], expected);
        let before_run = crate::native_math::attribute_roll(
            crate::native_math::effective_attribute(
                runner.attributes[1],
                runner.post_condition_attributes[1],
                46.,
                &first.scene.weather,
                1,
            ),
            1.,
        );
        assert!(
            expected < before_run,
            "the second play must use the fatigue caused by the run"
        );
        let end = advance(&first, Decision::Play(pass), 0, &root).unwrap();
        assert!(
            end.steps.last().unwrap().receiver.is_none(),
            "display metadata must not change replay input"
        );
        assert_eq!(
            end.steps.last().unwrap().receiver_name.as_deref(),
            first
                .scene
                .players
                .iter()
                .find(|p| p.id == receiver_id)
                .map(|p| p.name.as_str())
        );
        assert_eq!(end.owner, Some(receiver_id));
        assert!(end.complete);
        assert_eq!(end.stop, Some("Opponent turn"));
        assert_eq!(
            serde_json::to_value(&end.snapshot).unwrap(),
            serde_json::to_value(&replay.snapshot).unwrap()
        );
        assert_eq!(
            serde_json::to_value((&s, &c, &n.snapshot)).unwrap(),
            original
        );
    }
    #[test]
    fn cross_sequence_reports_the_prospectively_verified_delivery_header_and_keeper_rolls() {
        let capture: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/cross-live-header.json"))
                .unwrap();
        let s: Scene = serde_json::from_value(capture["scene"].clone()).unwrap();
        let r: Snapshot = serde_json::from_value(capture["snapshot"].clone()).unwrap();
        let (mut c, _, _) = crate::field_match_reload::tests::fixture();
        c.players = s
            .players
            .iter()
            .map(|p| {
                (
                    p.id,
                    crate::discipline::Player {
                        id: p.id,
                        team: p.team,
                        position: point(p),
                        energy: p.energy as f32,
                        ..Default::default()
                    },
                )
            })
            .collect();
        c.restarts = Default::default();
        c.turn_state = None;
        c.game = Default::default();
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_reflect = None;
        c.ball_position = point(s.players.iter().find(|p| p.id == s.ball).unwrap());
        let human = s.players.iter().find(|p| p.id == s.actor).unwrap().team;
        let root = c.clone();
        let n = Node {
            scene: s.clone(),
            context: c,
            snapshot: r,
            owner: Some(s.ball),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let end = advance_play(&n, s, human, &root).unwrap();
        let step = &end.steps[0];
        assert_eq!(step.draws, vec![[12, 4], [15, 4], [6, 15]]);
        assert_eq!(step.draw_labels.len(), 3);
        assert!(step.draw_labels[0].contains("delivery"));
        assert!(step.draw_labels[1].contains("header"));
        assert!(step.draw_labels[2].contains("goalkeeper"));
        assert_eq!(
            end.snapshot.generator.index,
            capture["observed"]["next_index"].as_u64().unwrap() as u32
        );
        assert_eq!(
            step.outcome,
            capture["observed"]["outcome"].as_str().unwrap()
        );
    }
    #[test]
    fn free_winger_breakin_keeps_the_last_point_and_chains_a_seeded_cannon_goal() {
        use crate::roster::Value;
        let (mut c, mut s) =
            crate::movement::tests::skill_progress_fixture("skill_cannon_kick", 1.);
        let own = c.restarts[0].roster.as_mut().unwrap();
        own.players[1].put("class", Value::Number(3.)).unwrap();
        own.players[1].put("class_star", Value::Number(2.)).unwrap();
        own.players[1]
            .put(
                "class2",
                Value::Object(vec![("a".into(), Value::Text("rf".into()))]),
            )
            .unwrap();
        crate::field_match_reload::replace(
            &mut c,
            &mut s,
            0,
            crate::field_reload::ReloadRequest {
                time: 0.2,
                remove_keeper: false,
                touch_formation: false,
            },
        )
        .unwrap();
        assert_eq!(s.players.iter().find(|p| p.id == 2).unwrap().class, "RF");
        s.actor = 2;
        s.ball = 2;
        s.action = "breakin".into();
        s.target = [10, 4];
        let mut offset = 0;
        for p in &mut s.players {
            let pos = if p.id == 2 {
                [10, 6]
            } else if p.team == 1 && !p.is_goalkeeper() {
                let t = [2, offset];
                offset += 1;
                t
            } else {
                point(p)
            };
            p.x = pos[0];
            p.y = pos[1];
            let n = c.players.get_mut(&p.id).unwrap();
            n.position = pos;
            n.attribute_model.as_mut().unwrap().position = pos;
        }
        c.ball_position = [10, 6];
        c.restarts[0].turns_remaining = 1.;
        c.restarts[1].turns_remaining = 0.;
        c.ball_hand = false;
        c.ball_head = false;
        c.synchronize_roster(&s).unwrap();
        let mut r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        r.human = [true, false];
        r.balanced = false;
        r.low_random = 0;
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        let root = c.clone();
        let original = serde_json::to_value((&s, &c, &r)).unwrap();
        let initial_energy = s.players.iter().find(|p| p.id == 2).unwrap().energy;
        let n = Node {
            scene: s.clone(),
            context: c.clone(),
            snapshot: r.clone(),
            owner: Some(2),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let first = advance(&n, Decision::Play(s.clone()), 0, &root).unwrap();
        assert_eq!(first.context.restarts[0].turns_remaining, 1.);
        assert_eq!(first.context.game.duration, c.game.duration);
        assert_eq!(first.owner, Some(2));
        assert!(!first.complete);
        assert_eq!(
            point(first.scene.players.iter().find(|p| p.id == 2).unwrap()),
            [10, 4]
        );
        assert_eq!(
            first
                .scene
                .players
                .iter()
                .find(|p| p.id == 2)
                .unwrap()
                .energy,
            initial_energy - 10.
        );
        assert_eq!(
            serde_json::to_value(&first.snapshot).unwrap(),
            serde_json::to_value(&r).unwrap()
        );
        let shot = play_candidates(&first, 0)
            .into_iter()
            .find(|s| s.actor == 2 && s.action == "cannon")
            .expect("Cannon Shot remains available after the free class action");
        let end = advance(&first, Decision::Play(shot), 0, &root).unwrap();
        assert_eq!(end.steps.len(), 2);
        assert_eq!(end.steps[0].action, "breakin");
        assert_eq!(end.steps[1].action, "cannon");
        assert_eq!(end.steps[1].draws, vec![[1, 1]]);
        assert_eq!(scores(&end.context)[0] - scores(&root)[0], 1.);
        assert!(end.complete);
        assert_eq!(end.stop, Some("Opponent turn"));
        assert!(end.snapshot.generator.index > first.snapshot.generator.index);
        // The first random word beats a one-point ordinary shot at the keeper,
        // but becomes the attacker's winning skill draw after the free break-in.
        let mut search_rng = r.clone();
        search_rng.generator.words[0] = u32::MAX;
        let ranked = evaluate(
            &s,
            &search_rng,
            &c,
            Options {
                max_actions: 2,
                beam_width: 12,
                replay_budget: 1500,
                results: 3,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            ranked.lines.iter().any(|line| line.complete
                && line.goals[0] == 1.
                && line.steps.len() == 2
                && line.steps[0].action == "breakin"
                && line.steps[1].action == "cannon"),
            "The recommender must discover the seeded two-play scoring sequence"
        );
        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
    }
}

#[cfg(test)]
mod kick_away_tests {
    use super::*;
    #[test]
    fn search_enumerates_exact_native_targets_only_in_an_enabled_waiting_mode() {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        s.actor = 2;
        s.ball = 2;
        let p = s.players.iter_mut().find(|p| p.id == 2).unwrap();
        p.x = 5;
        p.y = 2;
        c.players.get_mut(&2).unwrap().position = [5, 2];
        c.players
            .get_mut(&2)
            .unwrap()
            .attribute_model
            .as_mut()
            .unwrap()
            .position = [5, 2];
        c.ball_position = [5, 2];
        c.ball_head = false;
        c.ball_hand = false;
        c.use_wait = Some(true);
        c.turn_state.as_mut().unwrap().ball_age = 2;
        let mut r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        r.human = [true, false];
        let root = c.clone();
        let mut n = Node {
            scene: s,
            snapshot: r,
            context: c,
            owner: Some(2),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let plays = play_candidates(&n, 0);
        let kicks: Vec<_> = plays
            .into_iter()
            .filter(|s| s.action == "kickaway")
            .collect();
        assert_eq!(
            kicks.iter().map(|s| s.target).collect::<Vec<_>>(),
            vec![[4, 0], [5, 0], [6, 0]]
        );
        let child = advance(&n, Decision::Play(kicks[0].clone()), 0, &root).unwrap();
        assert_eq!(child.steps[0].action, "kickaway");
        assert_eq!(
            stop(&child.context, 0),
            Some(("Opponent restart decision", true))
        );
        for flag in [None, Some(false)] {
            n.context.use_wait = flag;
            assert!(play_candidates(&n, 0)
                .iter()
                .all(|s| s.action != "kickaway"));
        }
        n.context.use_wait = Some(true);
        n.context.turn_state.as_mut().unwrap().ball_age = 0;
        assert!(play_candidates(&n, 0)
            .iter()
            .all(|s| s.action != "kickaway"));
    }
}

#[cfg(test)]
mod penalty_manager_tests {
    use super::*;
    #[test]
    fn early_pending_change_does_not_displace_actual_play() {
        let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/live-early-pending-substitution.json")).unwrap();
        let scene:Scene=serde_json::from_value(v["scene"].clone()).unwrap();
        let draws:Snapshot=serde_json::from_value(v["draw_snapshot"].clone()).unwrap();
        let public:Captured=serde_json::from_value(v["contact_context"].clone()).unwrap();
        let packet:crate::match_execution::Snapshot=serde_json::from_value(v["execution_snapshot"].clone()).unwrap();
        let context=packet.restore(&public).unwrap();
        let original=serde_json::to_vec(&(&scene,&draws,&context)).unwrap();
        let options=Options{beam_width:2,max_actions:3,replay_budget:72,results:1,priority:Priority::Win,..Default::default()};
        let management=crate::simulation_manager::Policy::TacticalRest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()};
        let (_,_,after,step,used)=simulation_decision(&scene,&draws,&context,&options,&Default::default(),true,management).unwrap();
        assert!(step.substitution_choice.is_none(),"A queued replacement with no demonstrated field effect displaced play: {}",step.name);
        assert!(used<=options.replay_budget);
        assert_eq!(after.restarts[1].roster.as_ref().unwrap().replacement,context.restarts[1].roster.as_ref().unwrap().replacement);
        assert_eq!(serde_json::to_vec(&(&scene,&draws,&context)).unwrap(),original);
    }

    #[test]
    fn immediate_change_policy_roundtrips_without_changing_legacy_defaults() {
        let old:Options=serde_json::from_str("{}").unwrap();
        assert!(old.immediate_changes==ImmediateChanges::Continuation);
        assert!(serde_json::to_value(&old).unwrap().get("immediate_changes").is_none());
        let options:Options=serde_json::from_str(r#"{"immediate_changes":"setup_value"}"#).unwrap();
        assert!(options.immediate_changes==ImmediateChanges::SetupValue);
        assert_eq!(serde_json::to_value(&options).unwrap()["immediate_changes"],"setup_value");
        assert!(serde_json::from_str::<Options>(r#"{"immediate_changes":"unknown"}"#).is_err());
    }
    #[test]
    fn setup_value_policy_retains_the_old_legal_manager_choice_with_the_same_work() {
        let s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/simulated-immediate-substitution-chain.json")).unwrap();
        let before=crate::match_checkpoint::state_digest(&s).unwrap();
        let mut options=Options{beam_width:2,max_actions:3,replay_budget:72,results:1,..Default::default()};
        let opportunity=crate::manager_change_opportunity::Scope::enter();
        let (_,_,_,play,continuation_work)=simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,&options,&Default::default(),true,Default::default()).unwrap();
        assert!(opportunity.seen());drop(opportunity);
        options.immediate_changes=ImmediateChanges::SetupValue;
        let opportunity=crate::manager_change_opportunity::Scope::enter();
        let (_,draws,_,change,setup_work)=simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,&options,&Default::default(),true,Default::default()).unwrap();
        assert!(opportunity.seen());
        assert!(play.substitution_choice.is_none());
        assert_eq!(change.action,"substitute_now");
        assert_eq!(change.substitution_choice,Some(crate::substitution_decisions::Choice{team:0,outgoing:6,incoming:7}));
        assert_eq!(continuation_work,setup_work);
        assert_eq!(serde_json::to_vec(&draws).unwrap(),serde_json::to_vec(&s.draw_snapshot).unwrap());
        assert_eq!(crate::match_checkpoint::state_digest(&s).unwrap(),before);
    }
    #[test]
    fn simulation_preserves_manager_choice_when_the_taker_cannot_play() {
        let (c,s)=crate::substitution_decisions::penalty_tests::fixture(1);
        let mut snapshot:Snapshot=serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.human=[true,false];
        let before=serde_json::to_vec(&(&c,&s,&snapshot)).unwrap();
        let options=Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        let (_,after_draws,after,step,used)=simulation_decision(&s,&snapshot,&c,&options,&Default::default(),true,Default::default()).unwrap();
        assert_eq!(step.action,"save_substitution");
        assert!(step.substitution_choice.is_some());
        assert_eq!(used,1);
        assert_eq!(serde_json::to_vec(&after_draws).unwrap(),serde_json::to_vec(&snapshot).unwrap());
        assert_eq!(serde_json::to_vec(&after.restarts[0].roster.as_ref().unwrap().active).unwrap(),serde_json::to_vec(&c.restarts[0].roster.as_ref().unwrap().active).unwrap());
        assert_eq!(serde_json::to_vec(&(&c,&s,&snapshot)).unwrap(),before);
    }
    #[test]
    fn immediate_manager_fallback_remains_when_no_play_is_available() {
        let mut s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/simulated-immediate-substitution-chain.json")).unwrap();
        s.contact_context.restarts[0].first_move=true;
        for p in s.contact_context.players.values_mut().filter(|p|p.team==0) {p.unavailable=true;}
        let root=Node{scene:s.scene.clone(),snapshot:s.draw_snapshot.clone(),context:s.contact_context.clone(),owner:owner(&s.scene,&s.contact_context).unwrap(),steps:vec![],score:0.,stop:None,complete:false};
        assert!(play_candidates(&root,0).is_empty());
        let options=Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        let (_,draws,_,step,used)=simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,&options,&Default::default(),true,Default::default()).unwrap();
        assert_eq!(step.action,"substitute_now");
        assert_eq!(used,1);
        assert_eq!(serde_json::to_vec(&draws).unwrap(),serde_json::to_vec(&s.draw_snapshot).unwrap());
    }
    #[test]
    fn queued_keeper_without_field_entry_does_not_displace_kickoff_play() {
        let s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/simulated-pending-keeper-kickoff.json")).unwrap();
        let before=crate::match_checkpoint::state_digest(&s).unwrap();
        let options=Options{beam_width:2,max_actions:3,replay_budget:72,results:1,..Default::default()};
        let opportunity=crate::manager_change_opportunity::Scope::enter();
        let (_,_,_,step,used)=simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,&options,&Default::default(),true,Default::default()).unwrap();
        assert!(opportunity.seen());
        assert!(step.substitution_choice.is_none());
        // The previous ranking chose this unchanged-field bookkeeping step.
        let legacy=Options{immediate_changes:ImmediateChanges::SetupValue,..options.clone()};
        let (field,draws,after,old,_)=simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,&legacy,&Default::default(),true,Default::default()).unwrap();
        assert_eq!(old.action,"substitute");
        assert_eq!(old.substitution_choice,Some(crate::substitution_decisions::Choice{team:0,outgoing:7,incoming:0}));
        assert!(!queued_change_applied(&[old],&after));
        assert_eq!(serde_json::to_vec(&field).unwrap(),serde_json::to_vec(&s.scene).unwrap());
        assert_eq!(serde_json::to_vec(&draws).unwrap(),serde_json::to_vec(&s.draw_snapshot).unwrap());
        assert!(used<=options.replay_budget);
        assert_eq!(crate::match_checkpoint::state_digest(&s).unwrap(),before);
    }
    #[test]
    fn untaken_restart_does_not_spend_the_bench_on_a_substitution_only_prefix() {
        let s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/simulated-immediate-substitution-chain.json")).unwrap();
        let before=crate::match_checkpoint::state_digest(&s).unwrap();
        let options=Options{beam_width:2,max_actions:3,replay_budget:72,results:1,..Default::default()};
        let (_,_,after,step,used)=simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,&options,&Default::default(),true,Default::default()).unwrap();
        assert!(step.substitution_choice.is_none(),"The known healthy keeper chain must give way to evaluated play: {}",step.name);
        assert_eq!(after.restarts[0].roster.as_ref().unwrap().replacement.member("change_left"),s.contact_context.restarts[0].roster.as_ref().unwrap().replacement.member("change_left"));
        assert!(used<=options.replay_budget);
        assert_eq!(crate::match_checkpoint::state_digest(&s).unwrap(),before);
    }
    #[test]
    fn injured_penalty_search_can_save_a_manager_backup_without_inventing_a_replacement() {
        let (c, s) = crate::substitution_decisions::penalty_tests::fixture(1);
        let mut snapshot: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.human = [true, false];
        let root = c.clone();
        let n = Node {
            scene: s,
            snapshot: snapshot.clone(),
            context: c,
            owner: Some(2),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        assert!(stop(&n.context, 0).is_none());
        let choices = candidates(&n, 0).unwrap();
        assert!(!choices.is_empty());
        assert!(choices.iter().all(|d| matches!(d, Decision::Substitute(_))));
        let child = advance(
            &n,
            Decision::Substitute(crate::substitution_decisions::Choice {
                team: 0,
                outgoing: 1,
                incoming: 2,
            }),
            0,
            &root,
        )
        .unwrap();
        assert_eq!(child.steps[0].action, "save_substitution");
        assert_eq!(
            child.steps[0].points_remaining,
            n.context.restarts[0].turns_remaining
        );
        assert!(child.steps[0].draws.is_empty());
        assert_eq!(child.owner, n.owner);
        assert_eq!(
            serde_json::to_value(&child.snapshot).unwrap(),
            serde_json::to_value(snapshot).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&child.scene).unwrap(),
            serde_json::to_value(&n.scene).unwrap()
        );
        assert!(child.context.players[&2].injured);
        assert_eq!(
            child.context.restarts[0]
                .phase
                .as_ref()
                .unwrap()
                .penalty
                .as_ref()
                .unwrap()
                .taker,
            2
        );
        assert!(!crate::penalties::choice_ready(&child.context));
    }
}
fn trim(nodes: &mut Vec<Node>, limit: usize, completed_first: bool) -> usize {
    let original_len = nodes.len();
    nodes.sort_by(|a, b| {
        (if completed_first {
            b.complete.cmp(&a.complete)
        } else {
            std::cmp::Ordering::Equal
        })
        .then_with(|| {
            let score = |n: &Node| {
                n.score
                    + if completed_first {
                        0.
                    } else {
                        attacking_opportunity(n)
                    }
            };
            score(b).total_cmp(&score(a))
        })
        .then_with(|| complexity(a).cmp(&complexity(b)))
    });
    let mut seen = BTreeSet::new();
    nodes.retain(|n| seen.insert(simplify::key(&n.steps)));
    if !completed_first {
        // Zero-point manager plans must not crowd every real play out of an
        // energy-conservation frontier. Preserve a no-manager backbone and
        // expand it first, so it also supplies the counterfactual for ranking
        // substitutions. The other slots still explore useful manager choices.
        let reserve = if limit == 0 { 0 } else { (limit / 2).max(1) };
        let mut plain = Vec::new();
        let mut other = Vec::new();
        for n in nodes.drain(..) {
            if complexity(&n).0 == 0 && plain.len() < reserve {
                plain.push(n)
            } else {
                other.push(n)
            }
        }
        other.truncate(limit.saturating_sub(plain.len()));
        plain.extend(other);
        *nodes = plain;
    } else {
        let human = nodes
            .first()
            .and_then(|n| n.snapshot.human.iter().position(|v| *v))
            .unwrap_or(0) as u8;
        let mut safe = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.complete && complexity(n).0 == 0)
            .map(|(i, n)| (i, reply::exposure(n, human)))
            .collect::<Vec<_>>();
        safe.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut selected = safe
            .into_iter()
            .take(limit / 3)
            .map(|(i, _)| i)
            .collect::<BTreeSet<_>>();
        for i in 0..nodes.len() {
            if selected.len() >= limit {
                break;
            }
            selected.insert(i);
        }
        *nodes = nodes
            .drain(..)
            .enumerate()
            .filter(|(i, _)| selected.contains(i))
            .map(|(_, n)| n)
            .collect();
    }
    original_len - nodes.len()
}
// Like native kick.process_man/reach.find_pass, preserve a route towards a
// finish instead of pruning it for an immediately rewarding training move.
// This ordering estimate is never added to a displayed utility score.
fn attacking_opportunity(n: &Node) -> f64 {
    let Some(p) = n.scene.players.iter().find(|p| Some(p.id) == n.owner) else {
        return 0.;
    };
    if !n.snapshot.human[p.team as usize] {
        return 0.;
    }
    let distance = (p.x - if p.team == 0 { 11 } else { 0 }).abs();
    let accuracy = crate::play_calculator::effective_attributes(p, &n.scene.weather)[0];
    (12 - distance) as f64 * 5. + accuracy.min(100.) * 2. - (p.y - 3).abs() as f64 * 2.
}
fn complexity(n: &Node) -> (usize, usize, usize) {
    (
        n.steps
            .iter()
            .filter(|s| s.substitution_choice.is_some())
            .count(),
        n.steps.iter().filter(|s| s.action == "swap").count(),
        n.steps.len(),
    )
}
fn tactical_key(n: &Node) -> String {
    serde_json::to_string(
        &n.steps
            .iter()
            .filter(|s| s.substitution_choice.is_none())
            .map(simplify::step_key)
            .collect::<Vec<_>>(),
    )
    .unwrap()
}

type Ranked = (Node, Breakdown, Option<Reply>);
// When neither human sequence scores, defensive safety precedes training
// utility. Unknown reply mass is an upper risk bound, never a false zero.
fn sort_ranked(ranked: &mut Vec<Ranked>, root: &Captured, human: u8) {
    let utility = |a: &Ranked, b: &Ranked| {
        b.0.complete
            .cmp(&a.0.complete)
            .then_with(|| b.1.total().total_cmp(&a.1.total()))
            .then_with(|| complexity(&a.0).cmp(&complexity(&b.0)))
    };
    let (mut scoring, mut defending): (Vec<_>, Vec<_>) = ranked
        .drain(..)
        .partition(|r| scores(&r.0.context)[human as usize] > scores(root)[human as usize]);
    scoring.sort_by(utility);
    defending.sort_by(|a, b| {
        b.0.complete
            .cmp(&a.0.complete)
            .then_with(|| {
                // Keep goal-risk protection, but never put a long own injury
                // ahead of conceding solely because its reply has no goal.
                let cost=|r:&Ranked|reply_risk(&r.0,r.2.as_ref())*1000.
                    +r.2.as_ref().map_or_else(||valuation::human_injury_cost(root,&r.0.context,human),|r|r.human_injury_cost);
                cost(a).total_cmp(&cost(b))
            })
            .then_with(|| utility(a, b))
    });
    // Merge two internally ordered queues. A pairwise conditional comparator
    // would be non-transitive when scoring and non-scoring lines are mixed.
    let mut scoring = std::collections::VecDeque::from(scoring);
    let mut defending = std::collections::VecDeque::from(defending);
    while !scoring.is_empty() || !defending.is_empty() {
        let choose_score = match (scoring.front(), defending.front()) {
            (Some(a), Some(b)) => utility(a, b) != std::cmp::Ordering::Greater,
            (Some(_), None) => true,
            _ => false,
        };
        ranked.push(if choose_score {
            scoring.pop_front().unwrap()
        } else {
            defending.pop_front().unwrap()
        });
    }
}
fn reply_risk(n: &Node, reply: Option<&Reply>) -> f64 {
    reply.map_or_else(
        || {
            if n.context.turn_state.as_ref().is_some_and(|t| t.terminated) {
                0.
            } else {
                1.
            }
        },
        |r| r.opponent_goal_probability_upper_bound,
    )
}
// Finalists are independent cloned worlds. Parallelize only this stage, so
// beam budgets, candidate traversal and floating-point aggregation stay fixed.
#[cfg(test)]
fn assess_finalists(
    leaves: Vec<Node>,
    baseline: &Captured,
    human: u8,
    priority: Priority,
    workers: usize,
) -> Vec<Ranked> { assess_finalists_with_ai(leaves,baseline,human,priority,workers,None) }
fn assess_finalists_with_ai(leaves:Vec<Node>,baseline:&Captured,human:u8,priority:Priority,
    workers:usize,ai:Option<&crate::native_ai::Snapshot>)->Vec<Ranked> {
    let workers = workers.max(1).min(leaves.len());
    if workers <= 1 {
        return leaves
            .into_iter()
            .map(|n| simplify::assess_with_ai(n, baseline, human, priority,ai))
            .collect();
    }
    let queue = std::sync::Mutex::new(
        leaves
            .into_iter()
            .enumerate()
            .collect::<std::collections::VecDeque<_>>(),
    );
    let mut collected = std::thread::scope(|scope| {
        let handles = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut result = vec![];
                    loop {
                        let next = queue.lock().unwrap().pop_front();
                        let Some((index, node)) = next else {
                            break;
                        };
                        result.push((index, simplify::assess_with_ai(node, baseline, human, priority,ai)));
                    }
                    result
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("Finalist worker panicked"))
            .collect::<Vec<_>>()
    });
    collected.sort_by_key(|(index, _)| *index);
    collected.into_iter().map(|(_, r)| r).collect()
}

fn prune_manager_lines(ranked: &mut Vec<Ranked>) {
    let keys = ranked
        .iter()
        .map(|(n, _, _)| tactical_key(n))
        .collect::<Vec<_>>();
    let redundant = ranked
        .iter()
        .enumerate()
        .map(|(i, (n, v, reply))| {
            complexity(n).0 > 0
                && ranked
                    .iter()
                    .enumerate()
                    .any(|(j, (other, score, other_reply))| {
                        i != j
                            && keys[i] == keys[j]
                            && n.complete == other.complete
                            && complexity(other).0 < complexity(n).0
                            && reply_risk(other, other_reply.as_ref())
                                <= reply_risk(n, reply.as_ref()) + 0.0001
                            && score.total() + 1. >= v.total()
                    })
        })
        .collect::<Vec<_>>();
    let mut index = 0;
    ranked.retain(|_| {
        let keep = !redundant[index];
        index += 1;
        keep
    });
    // A backup/pending plan that never enters the modeled field has no
    // demonstrated benefit. Keep manual controls; omit it from complete
    // recommendations instead of presenting a free manager operation as useful.
    ranked.retain(|(n, _, r)| {
        !n.complete
            || !n
                .steps
                .iter()
                .any(|s| matches!(s.action.as_str(), "substitute" | "save_substitution"))
            || queued_change_applied(&n.steps, &n.context)
            || r.as_ref()
                .is_some_and(|r| r.substitution_applied_probability > 0.)
    });
}
fn queued_change_applied(steps: &[Step], c: &Captured) -> bool {
    steps
        .iter()
        .filter(|s| s.action == "substitute")
        .filter_map(|s| s.substitution_choice.as_ref())
        .any(|choice| {
            c.restarts[choice.team as usize]
                .roster
                .as_ref()
                .is_some_and(|r| {
                    r.active
                        .iter()
                        .any(|m| m.manage_id as usize == choice.incoming)
                        && !r
                            .active
                            .iter()
                            .any(|m| m.manage_id as usize == choice.outgoing)
                })
        })
}
fn stop(c: &Captured, human: u8) -> Option<(&'static str, bool)> {
    if c.turn_state.as_ref().is_some_and(|t| t.terminated) {
        return Some(("Period ended", true));
    }
    if let Some(p) = c.restarts.iter().find_map(|r| r.phase.as_ref()) {
        if p.active_team != human {
            return Some(("Opponent restart decision", true));
        }
        return if matches!(p.kind.as_str(), "throw_in" | "corner" | "free_kick")
            || (p.kind == "penalty"
                && (crate::penalties::choice_ready(c)
                    || (c.manual_changes_allowed == Some(true)
                        && crate::substitution_decisions::choices(c, human)
                            .is_ok_and(|v| !v.is_empty()))))
        {
            None
        } else {
            Some(("This human restart choice is not yet modeled", false))
        };
    }
    if c.active_team() != human {
        return Some(("Opponent turn", true));
    }
    if c.restarts[human as usize].turns_remaining <= 0. {
        return Some(("No human action points remain", true));
    }
    None
}
fn scores(c: &Captured) -> [f32; 2] {
    std::array::from_fn(|s| c.restarts[s].roster.as_ref().map_or(0., |r| r.score))
}
// These weights evaluate the setup left at the opponent-decision boundary.
// They are explicit heuristics, not forecasts of which reply the AI chooses.
fn restart_value(n: &Node, human: u8) -> f64 {
    use crate::play_calculator::effective_attributes;
    let phase = n.context.restarts.iter().find_map(|r| r.phase.as_ref());
    let restart = phase
        .map(|p| (p.kind.as_str(), p.kick_team, p.ball))
        .or_else(|| {
            n.context.restarts.iter().enumerate().find_map(|(side, r)| {
                if r.corner {
                    Some(("corner", side as u8, n.context.ball_position))
                } else if r.free_kick {
                    Some(("free_kick", side as u8, n.context.ball_position))
                } else if r.throw_in {
                    Some(("throw_in", side as u8, n.context.ball_position))
                } else {
                    None
                }
            })
        });
    let Some((kind, kick_team, ball)) = restart else {
        return 0.;
    };
    if !matches!(kind, "throw_in" | "corner" | "free_kick" | "penalty") {
        return 0.;
    }
    let head = |p: &crate::play_calculator::Footballer| {
        25. + 4.
            * crate::crossing::head_level(p) as f64
            * crate::crossing::skill_potential(&n.scene, p)
    };
    let forward=if kick_team==0 {ball[0]}else{11-ball[0]};
    let base=match kind {"corner"=>120.,"free_kick"=>40.+10.*forward.clamp(0,11) as f64,"penalty"=>400.,_=>8.+forward.clamp(0,11) as f64};
    let mut value = if human==kick_team {base}else{-base};
    if kind=="penalty" {return value;}
    if human == kick_team {
        if let Some(taker) = n.scene.players.iter().find(|p| Some(p.id) == n.owner) {
            value += if kind == "throw_in" {
                6. * taker.abilities.get("skill_throw_in").copied().unwrap_or(0) as f64
            } else if kind == "free_kick" {
                effective_attributes(taker, &n.scene.weather)[0].min(300.) * 0.06
                    + effective_attributes(taker, &n.scene.weather)[1].min(300.) * 0.015
                    + 6. * taker
                        .abilities
                        .get("skill_cannon_kick")
                        .copied()
                        .unwrap_or(0) as f64
            } else {
                effective_attributes(taker, &n.scene.weather)[1].min(300.) * 0.03
                    + 6. * taker
                        .abilities
                        .get("skill_corner_maple")
                        .copied()
                        .unwrap_or(0) as f64
            };
            value += taker.energy * 0.01;
        }
        let mut threats: Vec<f64> = n
            .scene
            .players
            .iter()
            .filter(|p| p.team == human && !p.wall && !p.is_goalkeeper() && Some(p.id) != n.owner)
            .map(|p| {
                let forward = if human == 0 { p.x } else { 11 - p.x };
                let central = 1. - 0.1 * (p.y - 3).abs() as f64;
                ((forward - 6).max(0) as f64 / 5.)
                    * central
                    * (head(p).min(500.) * 0.03
                        + effective_attributes(p, &n.scene.weather)[0].min(300.) * 0.01)
            })
            .collect();
        threats.sort_by(|a, b| b.total_cmp(a));
        value += threats.iter().take(2).sum::<f64>();
    } else if kind == "free_kick" {
        value += n.context.wall_members[human as usize]
            .iter()
            .filter_map(|m| n.scene.players.iter().find(|p| p.id == m.player))
            .map(|p| effective_attributes(p, &n.scene.weather)[2].min(500.) * 0.03)
            .sum::<f64>();
    } else if kind == "corner" {
        if let Some(records) = &n.context.restarts[human as usize].corner_cover {
            for r in records {
                let marker = n.scene.players.iter().find(|p| p.id == r.source);
                let target = n.scene.players.iter().find(|p| p.id == r.target);
                if let (Some(marker), Some(target)) = (marker, target) {
                    let m = effective_attributes(marker, &n.scene.weather)[3];
                    let t = effective_attributes(target, &n.scene.weather)[3].max(1.);
                    value += (m / t).min(2.) * head(target).min(500.) * 0.03;
                }
            }
        }
    } else {
        let range = phase.and_then(|p| p.throw_range).unwrap_or(1.) as f64;
        let mut coverage: Vec<_> = n
            .scene
            .players
            .iter()
            .filter(|p| p.team == human && !p.wall && !p.is_goalkeeper())
            .map(|p| {
                let d = (p.x - ball[0]).abs().max((p.y - ball[1]).abs()) as f64;
                ((range + 1. - d) / (range + 1.)).max(0.) * head(p).min(500.) * 0.03
            })
            .collect();
        coverage.sort_by(|a, b| b.total_cmp(a));
        value += coverage.iter().take(2).sum::<f64>();
    }
    if human!=kick_team {value=value.min(-base*0.25);}
    value
}
fn value(n: &Node, root: &Captured, human: u8) -> f64 {
    valuation::breakdown(n, root, human).total()
}
fn play_candidates(n: &Node, human: u8) -> Vec<Scene> {
    play_candidates_for(n, human, false)
}
fn play_candidates_for(n: &Node, human: u8, tactical: bool) -> Vec<Scene> {
    play_candidates_with_cross_policy::<true, {cfg!(feature="canonical-crosses")}>(n,human,tactical)
}
fn play_candidates_with_cross_policy<const CACHE_CROSS:bool,const CANONICAL_CROSS:bool>(n:&Node,human:u8,tactical:bool)->Vec<Scene> {
    play_choices_with_cross_policy::<CACHE_CROSS,CANONICAL_CROSS,false>(n,human,tactical).into_iter().map(Decision::into_play).collect()
}
fn play_choices_with_cross_policy<const CACHE_CROSS:bool,const CANONICAL_CROSS:bool,const SHARED_CROSS:bool>(n:&Node,human:u8,tactical:bool)->Vec<Decision> {
    let mut out = vec![];
    let mut swap_pairs = BTreeSet::new();
    if let Some(a) = n
        .scene
        .players
        .iter()
        .find(|p| p.team == human && !p.wall)
        .filter(|_| crate::turns::can_end(&n.context, human))
    {
        let mut end = n.scene.clone();
        end.actor = a.id;
        end.action = "end_turn".into();
        end.target = point(a);
        end.receiver = None;
        out.push(Decision::Play(end));
    }
    for a in n
        .scene
        .players
        .iter()
        .filter(|p| p.team == human && !p.wall)
    {
        if n.context.restarts[human as usize].first_move && n.owner != Some(a.id) {
            continue;
        }
        if n.context
            .players
            .get(&a.id)
            .is_none_or(|p| p.unavailable || p.injured || p.card == 2)
        {
            continue;
        }
        let mut candidate = n.scene.clone();
        candidate.actor = a.id;
        // This actor has one cross delivery tile. Native aerial legality ignores
        // receiver tags, so reuse its result only within this immutable node and
        // actor. Keep every tag in its original position in the candidate stream.
        let mut cross_legal:Option<bool>=None;
        let mut shared_cross:Option<std::rc::Rc<Scene>>=None;
        let mut offer = |action: &str, target: [i32; 2], receiver: Option<u32>| {
            if crate::turns::opening_skill_reason(action, &n.context, human).is_some() {
                return;
            }
            if tactical
                && (action == "swap"
                    || action == "pressing"
                    || action == "move" && (n.owner.is_some() || target != n.context.ball_position))
            {
                return;
            }
            // Necessary native prerequisites only. Full shared validation still
            // runs for survivors; these rejects spend no scene/probability work.
            if action == "move"
                && (!crate::movement_range::in_range(a, target, false)
                    || n.scene
                        .players
                        .iter()
                        .any(|p| !p.wall && point(p) == target))
            {
                return;
            }
            if action == "swap"
                && (a.is_goalkeeper() || (a.x - target[0]).abs().max((a.y - target[1]).abs()) != 1)
            {
                return;
            }
            if action == "cross" && crate::crossing::flank(a).map(|(tile, _)| tile) != Some(target)
            {
                return;
            }
            let skill = match action {
                "feint" => Some("skill_avoid_trick"),
                "nutmeg" => Some("skill_kick_forward"),
                "cannon" => Some("skill_cannon_kick"),
                "longpass" => Some("skill_far_pass"),
                "layoff" => Some("skill_pass_forward"),
                "rollup" => Some("skill_roll_up"),
                "olympic" => Some("skill_corner_maple"),
                _ => None,
            };
            if skill.is_some_and(|id| a.abilities.get(id).copied().unwrap_or(0) == 0) {
                return;
            }
            let s = &mut candidate;
            s.action.clear();
            s.action.push_str(action);
            s.target = target;
            s.receiver = receiver;
            let validate=|| crate::play_calculator::legal(&s).unwrap_or(false)
                && (if action == "cross" {
                    crate::crossing::validate_context(&s, &n.context)
                } else {
                    crate::movement::validate_context(&s, &n.context).map(|_| ())
                }).is_ok();
            let legal=if CACHE_CROSS && action=="cross" {
                *cross_legal.get_or_insert_with(validate)
            } else {validate()};
            if legal {
                if action == "swap" {
                    let Some(mate) = s
                        .players
                        .iter()
                        .find(|p| !p.wall && p.id != a.id && point(p) == target)
                    else {
                        return;
                    };
                    let pair = [a.id.min(mate.id), a.id.max(mate.id)];
                    // Deduplicate only after validating this orientation, so
                    // the first legal representative survives asymmetric gates.
                    if !swap_pairs.insert(pair) {
                        return;
                    }
                }
                if SHARED_CROSS && action=="cross" {
                    let base=shared_cross.get_or_insert_with(|| {
                        let mut base=s.clone();base.receiver=None;std::rc::Rc::new(base)
                    });
                    out.push(Decision::SharedCross{scene:std::rc::Rc::clone(base),receiver});
                } else {out.push(Decision::Play(s.clone()));}
            }
        };
        for mate in n
            .scene
            .players
            .iter()
            .filter(|p| p.team == human && p.id != a.id && !p.wall)
        {
            offer("swap", point(mate), None);
        }
        let ground_clearance = if n.owner == Some(a.id) {
            let mut test = n.scene.clone();
            test.actor = a.id;
            crate::movement::ground_clearance_available(&test, &n.context)
        } else {
            false
        };
        if n.owner == Some(a.id) {
            if n.context.restarts[human as usize].trick_used == Some(0) {
                for target in n.scene.players.iter().filter(|p| p.team != human) {
                    offer("am_feint", point(target), None);
                }
            }
            offer("hold", point(a), None);
            let goal = [if human == 0 { 11 } else { 0 }, 3];
            for action in ["precision", "power", "cannon", "olympic"] {
                offer(action, goal, None);
            }
            for p in n
                .scene
                .players
                .iter()
                .filter(|p| p.team == human && p.id != a.id && !p.wall)
            {
                for action in ["pass", "lofted", "longpass"] {
                    offer(action, point(p), None);
                }
            }
            for x in 0..12 {
                for y in 0..7 {
                    let t = [x, y];
                    if n.context.use_wait == Some(true)
                        && n.context
                            .turn_state
                            .as_ref()
                            .is_some_and(|t| t.ball_age > 0)
                        && !n.context.restarts[human as usize].free_kick
                        && !n.context.restarts[human as usize].corner
                        && !n.context.restarts[human as usize].throw_in
                    {
                        offer("kickaway", t, None);
                    }
                    for action in ["dribble", "flankrun", "breakin", "feint", "nutmeg"] {
                        offer(action, t, None);
                    }
                    if ground_clearance
                        && (a.x - t[0]).abs().max((a.y - t[1]).abs())
                            == crate::movement::ground_clearance_range(&n.context, a)
                    {
                        offer("clearance", t, None);
                    }
                    if n.context.ball_head {
                        offer("header_clearance", t, None);
                    }
                    // Native aerial recipients are automatic; layoff receivers are explicit.
                    offer("cross", t, None);
                    for r in n
                        .scene
                        .players
                        .iter()
                        .filter(|r| r.team == human && r.id != a.id && !r.wall)
                    {
                        if !CANONICAL_CROSS {offer("cross", t, Some(r.id));}
                        offer("layoff", t, Some(r.id));
                    }
                    if n.context.restarts[human as usize].throw_in {
                        offer("throwin", t, None);
                    }
                }
            }
        } else if let Some(b) = n.scene.players.iter().find(|b| Some(b.id) == n.owner) {
            if n.context.players[&a.id].luck_bonus != 0 {
                offer("hard_tackle", point(b), None);
            }
            for action in ["tackle", "rollup", "pressing"] {
                offer(action, point(b), None);
            }
            offer(
                "rollup",
                [b.x + (b.x - a.x).signum(), b.y + (b.y - a.y).signum()],
                None,
            );
        }
        if n.owner != Some(a.id) {
            for x in 0..12 {
                for y in 0..7 {
                    offer("move", [x, y], None);
                }
            }
        }
    }
    out
}
#[cfg(test)]
fn candidates(n: &Node, human: u8) -> Result<Vec<Decision>> {
    candidates_for(n, human, false)
}
fn candidates_for(n: &Node, human: u8, tactical: bool) -> Result<Vec<Decision>> {
    let phase = n.context.restarts.iter().find_map(|r| r.phase.as_ref());
    let mut result = vec![];
    if !tactical
        && n.context.manual_changes_allowed == Some(true)
        && phase.is_none_or(|p| {
            p.kind != "penalty" || crate::substitution_decisions::saved_only(&n.context).is_ok()
        })
    {
        result.extend(
            crate::substitution_decisions::choices(&n.context, human)?
                .into_iter()
                .map(Decision::Substitute),
        );
    }
    if phase.is_some_and(|p| p.kind != "penalty" || crate::penalties::choice_ready(&n.context)) {
        result.extend(
            crate::restart_decisions::choices(&n.scene, &n.context)?
                .into_iter()
                .map(Decision::Restart),
        );
    } else if phase.is_none() {
        result.extend(
            play_choices_with_cross_policy::<true,{cfg!(feature="canonical-crosses")},{cfg!(feature="shared-cross-candidates")}>(n,human,tactical),
        );
    }
    result.sort_by_key(|d| match d {
        Decision::Play(s) => match s.action.as_str() {
            "precision" | "power" | "cannon" | "olympic" | "cross" => 0,
            "tackle" | "hard_tackle" | "rollup" => 1,
            "pass" | "lofted" | "longpass" | "layoff" | "throwin" => 2,
            "dribble" | "flankrun" | "breakin" | "feint" | "nutmeg" | "am_feint" => 3,
            "hold" | "end_turn" => 4,
            "swap" | "move" | "pressing" => 6,
            _ => 5,
        },
        Decision::SharedCross{..} => 0,
        Decision::Restart(_) => 0,
        Decision::Substitute(_) => 7,
    });
    #[cfg(feature="refunded-outlet-prior")]
    refunded_outlet::order(n,human,&mut result);
    Ok(result)
}

// ai/breach.setup_defend concentrates on the three inner goal-area
// squares and the wall. Avoid reopening the entire pitch after each foul.
// Keep leading available defenders for those destinations, plus Skip and any other
// action family. Candidate generation and replay still enforce native rules.
fn shortlist_restart(n: &Node, choices: Vec<Decision>) -> (Vec<Decision>, usize) {
    let phase=n.context.restarts.iter().find_map(|r|r.phase.as_ref());
    let Some(p)=phase.filter(|p|p.kind=="free_kick" && p.active_team!=p.kick_team) else {return (choices,0)};
    let inner=if p.active_team==0 {1}else{10};
    let before=choices.len();
    let mut groups=std::collections::BTreeMap::<[i32;2],Vec<(usize,f64)>>::new();
    let mut keep=BTreeSet::new();
    for (i,d) in choices.iter().enumerate() {
        if let Decision::Restart(crate::restart_decisions::Choice::Place{player,position})=d {
            if Some(*position)!=p.wall_position && !(position[0]==inner && (2..=4).contains(&position[1])) {continue;}
            if let Some(player)=n.scene.players.iter().find(|v|v.id==*player) {
                groups.entry(*position).or_default().push((i,crate::play_calculator::effective_attributes(player,&n.scene.weather)[2]));
            }
        } else {keep.insert(i);}
    }
    // Native setup_defend orders available outfield players by Defence.
    // Retain three alternatives per square; later placements reconsider the
    // remaining players rather than permuting every weak defender first.
    for candidates in groups.values_mut() {
        candidates.sort_by(|a,b|b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (i,_) in candidates.iter().take(3) {keep.insert(*i);}
    }
    let result=choices.into_iter().enumerate().filter_map(|(i,d)|keep.contains(&i).then_some(d)).collect::<Vec<_>>();
    let skipped=before-result.len();(result,skipped)
}

// Positioning is a selective fallback, not another exhaustive board scan.
// Retain destinations for every player: cheap movement, ball support, forward
// support and goal-side coverage. All tactical actions remain eligible.
fn shortlist_support(n: &Node, choices: Vec<Decision>) -> (Vec<Decision>, usize) {
    let mut keep = BTreeSet::new();
    let mut actors = BTreeSet::new();
    for d in &choices { if let Decision::Play(s)=d {if s.action=="move" {actors.insert(s.actor);}} }
    let distance=|a:[i32;2],b:[i32;2]| (a[0]-b[0]).abs().max((a[1]-b[1]).abs());
    for actor in actors {
        let Some(p)=n.scene.players.iter().find(|p|p.id==actor) else {continue};
        let moves=choices.iter().enumerate().filter_map(|(i,d)|match d {
            Decision::Play(s) if s.action=="move" && s.actor==actor=>Some((i,s)),_=>None}).collect::<Vec<_>>();
        let ball=n.context.ball_position;
        let goal=[if p.team==0 {0}else{11},3];
        // Distinct selectors preserve a useful positional spread without
        // replaying every empty tile. Ties retain deterministic native order.
        for mode in 0..4 {
            if let Some((i,_))=moves.iter().min_by_key(|(_,s)| {
                let t=s.target;
                let diagonal=i32::from(t[0]!=p.x && t[1]!=p.y);
                match mode {
                    0=>(diagonal,distance(point(p),t),distance(t,ball)),
                    1=>(distance(t,ball),diagonal,distance(t,goal)),
                    2=>(if p.team==0 {11-t[0]}else{t[0]},distance(t,ball),diagonal),
                    _=>(distance(t,goal),distance(t,ball),diagonal),
                }
            }) {keep.insert(*i);}
        }
        // Both sides of a displaced keeper can produce different native
        // replies even though the keeper returns at the turn boundary.
        if p.is_goalkeeper() {
            for (i,s) in &moves {if (s.target[0]-goal[0]).abs()==1 && (2..=4).contains(&s.target[1]) {keep.insert(*i);}}
        }
    }
    let mut substitutions=choices.iter().enumerate().filter_map(|(i,d)| {
        let Decision::Substitute(choice)=d else {return None};
        if crate::substitution_decisions::immediate(&n.context,choice.team).unwrap_or(false) {keep.insert(i);return None;}
        if n.steps.iter().any(|s|matches!(s.action.as_str(),"substitute"|"save_substitution")) {return None;}
        let roster=n.context.restarts[choice.team as usize].roster.as_ref()?;
        let out=roster.players.get(choice.outgoing)?;let incoming=roster.players.get(choice.incoming)?;
        let number=|v:&crate::roster::Value,key:&str|v.member(key).and_then(|v|v.number().ok()).unwrap_or(0.);
        let identity=roster.active.iter().find(|p|p.manage_id as usize==choice.outgoing)?;
        let field=n.context.players.get(&identity.field_id)?;
        let fit=number(out,"class")==number(incoming,"class");
        let rating=if field.injured {1000.}else{0.}
            + (number(incoming,"energy").min(50.)-field.energy.min(50.))*0.2
            + (number(incoming,"level")-number(out,"level"))*4.
            - if fit {0.}else{100.};
        (rating > 0.).then_some((i,rating))
    }).collect::<Vec<_>>();
    substitutions.sort_by(|a,b|b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    for (i,_) in substitutions.into_iter().take(4) {keep.insert(i);}
    let before=choices.len();
    let result=choices.into_iter().enumerate().filter_map(|(i,d)| {
        if (matches!(&d,Decision::Play(s) if s.action=="move") || matches!(&d,Decision::Substitute(_))) && !keep.contains(&i) {None}else{Some(d)}
    }).collect::<Vec<_>>();
    let skipped=before-result.len();
    (result,skipped)
}

fn owner(scene: &Scene, context: &Captured) -> Result<Option<u32>> {
    let mut owner = None;
    for (side, r) in context.restarts.iter().enumerate() {
        if r.ball_slot < 0 {
            continue;
        }
        if owner.is_some() {
            return Err("Both teams claim possession; refresh the running game".into());
        }
        let id = r
            .roster
            .as_ref()
            .ok_or("Missing native possession roster")?
            .active
            .get(r.ball_slot as usize)
            .ok_or("Captured ball slot is outside the active roster")?
            .field_id;
        if !scene
            .players
            .iter()
            .any(|p| p.id == id && p.team as usize == side)
        {
            return Err("Captured ball owner is missing from its team on the board".into());
        }
        owner = Some(id);
    }
    Ok(owner)
}
fn successor(
    n: &Node,
    scene: Scene,
    context: Captured,
    snapshot: Snapshot,
    owner: Option<u32>,
    mut step: Step,
    human: u8,
    root: &Captured,
) -> Node {
    step.ball_owner_name = owner
        .and_then(|id| scene.players.iter().find(|p| p.id == id))
        .map(|p| p.name.clone());
    step.predicted_ball_position = owner.and_then(|id|scene.players.iter().find(|p|p.id==id))
        .map(point).unwrap_or(context.ball_position);
    step.projected_positions = scene.players.iter().map(|p|(p.id,point(p))).collect();
    step.positional_xp_gain = valuation::positional_xp_gain(&context, &n.context, human);
    step.saved_shots = valuation::saved_shot_delta(&context,&n.context);
    if step.saved_shots.iter().any(|&n|n>0) {step.events.push("Shot on target · goalkeeper save".into());}
    let mut steps = n.steps.clone();
    steps.push(step);
    let terminal = stop(&context, human);
    let mut next = Node {
        scene,
        context,
        snapshot,
        owner,
        steps,
        score: 0.,
        stop: terminal.map(|x| x.0),
        complete: terminal.is_some_and(|x| x.1),
    };
    next.score = value(&next, root, human);
    next
}
fn advance(n: &Node, decision: Decision, human: u8, root: &Captured) -> Result<Node> {
    advance_with_restart_mode(n, decision, human, root, false)
}
fn advance_with_restart_mode(n: &Node, decision: Decision, human: u8, root: &Captured, native: bool) -> Result<Node> {
    let mut next = advance_with_restart_mode_inner(n, decision, human, root, native)?;
    if next.owner.is_none() && !next.context.turn_state.as_ref().is_some_and(|t|t.terminated) {
        // Scene.ball is an input placeholder while the ball is loose. Use the
        // same source-audited selection as live_match, not the last actor.
        next.scene.ball = if next.context.restarts.iter().any(|r|r.phase.is_some()) {
            crate::play_calculator::restart_setup_actor(&next.scene.players,&next.context)?
        } else {crate::play_calculator::loose_ball_actor(&next.scene.players,&next.context)?};
    }
    // A terminated half has no next planning player. Scene.ball is only a
    // schema marker here; retain it without inventing possession or a turn.
    // Halftime reload will supply the next kickoff owner.
    if n.context.turn_state.as_ref().is_some_and(|t| !t.terminated)
        && next.context.turn_state.as_ref().is_some_and(|t| t.terminated && t.period == 1)
        && next.context.restarts.iter().all(|r| r.roster.is_some()) {
        crate::simulation::first_half_summary(&mut next.scene, &mut next.context,
            &mut next.snapshot.generator)?;
    }
    let before=scores(&n.context);let after=scores(&next.context);
    if let Some(step)=next.steps.last_mut() {step.goal_delta=[after[0]-before[0],after[1]-before[1]];}
    Ok(next)
}
fn advance_with_restart_mode_inner(n: &Node, decision: Decision, human: u8, root: &Captured, native: bool) -> Result<Node> {
    match decision {
        Decision::Play(scene) => advance_play_mode(n, scene, human, root, native),
        Decision::SharedCross{scene,receiver} => advance_play_mode(n,materialize_cross(scene,receiver),human,root,native),
        Decision::Substitute(choice) => {
            if choice.team != human {
                return Err("Cannot choose an opponent substitution".into());
            }
            let actor = n.context.restarts[human as usize]
                .roster
                .as_ref()
                .and_then(|r| {
                    r.active
                        .iter()
                        .find(|m| m.manage_id as usize == choice.outgoing)
                })
                .and_then(|m| n.scene.players.iter().find(|p| p.id == m.field_id))
                .ok_or("Missing outgoing substitution field player")?;
            let preview = crate::substitution_decisions::preview(&n.scene, &n.context, &choice)?;
            let step = Step {
                setpiece_opportunity:false,
                native_logic: crate::native_ai_runtime::Resets { state: true, memory: false },
                actor: Some(actor.id),
                name: format!("{} → {}", preview.outgoing_name, preview.incoming_name),
                action: if preview.saved_only {
                    "save_substitution"
                } else if preview.immediate {
                    "substitute_now"
                } else {
                    "substitute"
                }
                .into(),
                target: point(actor),
                receiver: None,
                receiver_name: None,
                target_player_name: None,
                target_player_id: None,
                target_player_position: None,
                outcome: preview.detail,
                events: vec![],
                saved_shots: [0;2],
                goal_delta:[0.;2],
                contacts: vec![],
                automatic_moves: vec![],
                draws: vec![],
                draw_labels: vec![],
                points_remaining: preview.contact_context.restarts[human as usize].turns_remaining,
                positional_xp_gain: 0.,
                ball_owner_name: None,
                predicted_ball_position: [0, 0],
                projected_positions: vec![],
                restart_choice: None,
                substitution_choice: Some(choice),
            };
            let owner = owner(&preview.scene, &preview.contact_context)?;
            Ok(successor(
                n,
                preview.scene,
                preview.contact_context,
                n.snapshot.clone(),
                owner,
                step,
                human,
                root,
            ))
        }
        Decision::Restart(choice) => {
            use crate::restart_decisions::Choice;
            let phase = n
                .context
                .restarts
                .iter()
                .find_map(|r| r.phase.as_ref())
                .ok_or("Missing restart phase")?;
            if phase.active_team != human {
                return Err("Cannot choose an opponent placement".into());
            }
            let (actor, action, target, receiver, detail) = match &choice {
                Choice::PenaltyCell { .. } => (
                    Some(if phase.move_count == 2 {
                        phase.penalty.as_ref().unwrap().keeper
                    } else {
                        phase.penalty.as_ref().unwrap().taker
                    }),
                    if phase.move_count == 2 {
                        "penalty_defend"
                    } else {
                        "penalty_aim"
                    },
                    phase.penalty.as_ref().unwrap().keeper_position,
                    None,
                    "Penalty cell selected; opponent chooses the goalkeeper cell",
                ),
                Choice::Place { player, position } => (
                    Some(*player),
                    if (phase.kind == "free_kick" && phase.move_count == 4)
                        || (phase.kind != "free_kick" && phase.move_count == 0)
                    {
                        "restart_taker"
                    } else {
                        if phase.kind == "free_kick"
                            && phase.move_count < 4
                            && phase.wall_position == Some(*position)
                        {
                            "restart_wall"
                        } else {
                            "restart_place"
                        }
                    },
                    *position,
                    None,
                    if (phase.kind == "free_kick" && phase.move_count == 4)
                        || (phase.kind != "free_kick" && phase.move_count == 0)
                    {
                        "Restart taker selected"
                    } else {
                        "Player placed"
                    },
                ),
                Choice::Cover {
                    player,
                    position,
                    target,
                } => (
                    Some(*player),
                    "restart_mark",
                    *position,
                    Some(*target),
                    "Corner marking assigned",
                ),
                Choice::Skip => (
                    None,
                    "restart_finish",
                    phase.ball,
                    None,
                    "Remaining placements skipped",
                ),
            };
            let preview = if native {crate::restart_decisions::preview_native_with_snapshot}
                else {crate::restart_decisions::preview_with_snapshot};
            let next = preview(
                &n.scene,
                &n.context,
                &choice,
                Some(&n.snapshot),
            )?;
            let snapshot = next
                .draw_snapshot
                .clone()
                .unwrap_or_else(|| n.snapshot.clone());
            let owner = owner(&next.scene, &next.contact_context)?;
            let step = Step {
                setpiece_opportunity:false,
                native_logic: crate::native_ai_runtime::Resets { state: true, memory: false },
                actor,
                name: actor
                    .and_then(|id| n.scene.players.iter().find(|p| p.id == id))
                    .map_or("Team".into(), |p| p.name.clone()),
                action: action.into(),
                target,
                receiver,
                receiver_name: receiver
                    .and_then(|id| n.scene.players.iter().find(|p| p.id == id))
                    .map(|p| p.name.clone()),
                target_player_id: receiver,
                target_player_name: receiver
                    .and_then(|id| n.scene.players.iter().find(|p| p.id == id))
                    .map(|p| p.name.clone()),
                target_player_position: receiver
                    .and_then(|id| n.scene.players.iter().find(|p| p.id == id))
                    .map(point),
                outcome: if let Some(p) = &next.penalty_result {
                    format!(
                        "{} · keeper {} · accuracy {} against {}",
                        p.outcome,
                        crate::penalties::cell_label(p.goalkeeper_cell),
                        p.accuracy_roll,
                        p.accuracy_threshold
                    )
                } else {
                    match &choice {
                        Choice::PenaltyCell { cell } => format!(
                            "Penalty target {} selected; opponent chooses the goalkeeper cell",
                            crate::penalties::cell_label(*cell)
                        ),
                        _ => detail.into(),
                    }
                },
                events: vec![],
                saved_shots: [0;2],
                goal_delta:[0.;2],
                draw_labels: vec![],
                draws: next
                    .penalty_result
                    .as_ref()
                    .map(|p| vec![[p.accuracy_roll, p.accuracy_threshold as u32]])
                    .unwrap_or_default(),
                points_remaining: next.contact_context.restarts[human as usize].turns_remaining,
                positional_xp_gain: 0.,
                ball_owner_name: None,
                predicted_ball_position: [0, 0],
                projected_positions: vec![],
                contacts: vec![],
                automatic_moves: vec![],
                restart_choice: Some(choice),
                substitution_choice: None,
            };
            Ok(successor(
                n,
                next.scene,
                next.contact_context,
                snapshot,
                owner,
                step,
                human,
                root,
            ))
        }
    }
}
// Resolve semantic player targets in the current projected state. Execution
// inputs stay untouched: slide tackles and nutmegs may target a landing tile
// beyond their opponent, while crosses/layoffs have a separate receiver.
fn named_target<'a>(n: &Node, scene: &'a Scene) -> Option<&'a crate::play_calculator::Footballer> {
    let actor = scene.players.iter().find(|p| p.id == scene.actor)?;
    let player = match scene.action.as_str() {
        "tackle" | "hard_tackle" | "rollup" | "pressing" => {
            scene.players.iter().find(|p| Some(p.id) == n.owner)
        }
        "nutmeg" => {
            let first = [actor.x + if actor.team == 0 { 1 } else { -1 }, actor.y];
            scene
                .players
                .iter()
                .find(|p| point(p) == first && p.team != actor.team)
        }
        "cross" | "layoff" => scene
            .receiver
            .and_then(|id| scene.players.iter().find(|p| p.id == id))
            .or_else(|| {
                scene
                    .players
                    .iter()
                    .find(|p| point(p) == scene.target && p.team == actor.team)
            }),
        "pass" | "lofted" | "longpass" | "swap" | "dribble" | "feint" | "am_feint" | "throwin"
        | "breakin" | "flankrun" => scene.players.iter().find(|p| point(p) == scene.target),
        _ => None,
    }?;
    (player.id != actor.id && !player.wall).then_some(player)
}
#[cfg(test)]
fn advance_play(n: &Node, scene: Scene, human: u8, root: &Captured) -> Result<Node> {
    advance_play_mode(n,scene,human,root,false)
}
fn advance_play_mode(n:&Node,scene:Scene,human:u8,root:&Captured,native:bool)->Result<Node>{
    let actor = scene.players.iter().find(|p| p.id == scene.actor).unwrap();
    // Ordinary passes and swaps identify their teammate by tile, not Scene.receiver
    // (which carries a distinct choice for crosses/layoffs). Resolve the name
    // in this projected step, after earlier moves, without changing its input.
    let receiver = if matches!(
        scene.action.as_str(),
        "pass" | "lofted" | "longpass" | "swap"
    ) {
        scene.players.iter().find(|p| {
            !p.wall && p.team == actor.team && p.id != actor.id && point(p) == scene.target
        })
    } else {
        scene
            .receiver
            .and_then(|id| scene.players.iter().find(|p| p.id == id))
    };
    let target_player = named_target(n, &scene);
    let mut step = Step {
        setpiece_opportunity:false,
        native_logic: Default::default(),
        actor: Some(actor.id),
        name: actor.name.clone(),
        action: scene.action.clone(),
        target: scene.target,
        receiver: scene.receiver,
        receiver_name: receiver.map(|p| p.name.clone()),
        target_player_name: target_player.map(|p| p.name.clone()),
        target_player_id: target_player.map(|p| p.id),
        target_player_position: target_player.map(point),
        outcome: String::new(),
        events: vec![],
                saved_shots: [0;2],
                goal_delta:[0.;2],
        contacts: vec![],
        automatic_moves: vec![],
        draws: vec![],
        draw_labels: vec![],
        points_remaining: 0.,
        positional_xp_gain: 0.,
        ball_owner_name: None,
                predicted_ball_position: [0, 0],
                projected_positions: vec![],
        restart_choice: None,
        substitution_choice: None,
    };
    let (players, owner, context, snapshot) = if scene.action == "cross" {
        let r = crate::crossing::forecast_with_context(&scene, &n.snapshot, Some(&n.context))?;
        step.events=r.stages.iter().filter(|s|s.label.starts_with("Yellow card for timewasting:"))
            .map(|s|s.label.clone()).collect();
        step.draw_labels = r
            .stages
            .iter()
            .filter(|s| s.against.is_some())
            .map(|s| s.label.clone())
            .collect();
        step.draws = r
            .stages
            .iter()
            .filter_map(|s| s.against.map(|d| [s.roll as u32, d]))
            .collect();
        step.native_logic = r.native_logic;
        step.outcome = r.outcome;
        if r.contact_context.as_ref().is_some_and(|c| c.ball_hand) {
            for before in &scene.players {
                if let Some(after) = r
                    .players
                    .iter()
                    .find(|p| p.id == before.id && point(p) != point(before))
                {
                    step.automatic_moves.push(AutomaticMove {
                        player: before.id,
                        name: before.name.clone(),
                        from: point(before),
                        to: point(after),
                        reason: "Automatic reposition after goalkeeper possession".into(),
                    });
                }
            }
        }
        (
            r.players,
            r.ball_owner,
            r.contact_context.ok_or("Missing cross continuation")?,
            r.snapshot,
        )
    } else {
        let replay = if native && scene.action=="end_turn" {crate::movement::forecast_native_skip}
            else if native && scene.action=="move" {crate::movement::forecast_native_move}
            else if native && (matches!(scene.action.as_str(), "hold" | "breakin")
                || cfg!(feature="native-opposing-occupancy") && matches!(scene.action.as_str(),"precision"|"power"|"tackle")) {crate::movement::forecast_native_ball_action}
            else {crate::movement::forecast};
        let r = replay(&scene, &n.snapshot, &n.context)?;
        step.native_logic = r.native_logic;
        step.outcome = r.outcome;
        let mut positions = scene
            .players
            .iter()
            .map(|p| (p.id, point(p)))
            .collect::<std::collections::BTreeMap<_, _>>();
        for stage in &r.stages {
            // Track the requested movement before boundary reactions. A keeper
            // can move out and return in this same action, with no net change
            // from the captured position; that return still needs displaying.
            if stage.kind == "movement" {
                positions.insert(stage.actor, stage.tile);
                continue;
            }
            if !matches!(stage.kind.as_str(), "turn-move" | "keeper-clear") {
                continue;
            }
            let Some(p) = scene.players.iter().find(|p| p.id == stage.actor) else {
                continue;
            };
            let from = *positions.get(&p.id).unwrap();
            if from != stage.tile {
                step.automatic_moves.push(AutomaticMove {
                    player: p.id,
                    name: p.name.clone(),
                    from,
                    to: stage.tile,
                    reason: stage.detail.clone(),
                });
                positions.insert(p.id, stage.tile);
            }
        }
        step.contacts = r
            .stages
            .iter()
            .filter_map(|stage| {
                let resolution = stage.contact.as_ref().filter(|r| r.foul)?;
                let victim = stage.opponent?;
                let name = |id| {
                    scene
                        .players
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| format!("Player {id}"))
                };
                Some(ContactEvent {
                    offender: stage.actor,
                    offender_name: name(stage.actor),
                    victim,
                    victim_name: name(victim),
                    resolution: resolution.clone(),
                })
            })
            .collect();
        step.events = r.stages.iter().filter(|s| matches!(s.kind.as_str(),"cd-tackle"|"timewasting")).map(|s| s.detail.clone()).collect();
        step.draws = r.stages.iter().filter_map(|s| s.rolls).collect();
        (r.players, r.ball_owner, r.contact_context, r.snapshot)
    };
    step.points_remaining = context.restarts[human as usize].turns_remaining;
    let mut next_scene = scene;
    next_scene.players = players;
    // Scene.ball is nominal for loose-ball scenes; the context slots retain
    // the actual None owner and off-ball replay reads them directly.
    next_scene.ball = owner.unwrap_or(next_scene.actor);
    Ok(successor(
        n, next_scene, context, snapshot, owner, step, human, root,
    ))
}
pub fn evaluate(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &Captured,
    options: Options,
) -> Result<Evaluation> {
    evaluate_inner(scene, snapshot, context, options, true)
}

/// Execute a caller-supplied human command with ordinary manual validation.
pub(crate) fn replay_human_decision(scene:&Scene,snapshot:&Snapshot,context:&Captured,human:u8,
    choice:&crate::simulation::FirstDecision)->Result<(Scene,Snapshot,Captured,Step)> {
    let root=Node {scene:scene.clone(),snapshot:snapshot.clone(),context:context.clone(),
        owner:owner(scene,context)?,steps:vec![],score:0.,stop:None,complete:false};
    let decision=match choice {
        crate::simulation::FirstDecision::Play{actor,action,target,receiver}=>{
            if target.iter().any(|v| !(-1000..=1000).contains(v)) {
                return Err("Requested human target exceeds safe native coordinate limits".into());
            }
            if !scene.players.iter().any(|p|p.id==*actor && p.team==human && !p.wall) {
                return Err("Requested actor is not a human field teammate".into());
            }
            if let Some(receiver)=receiver {
                if !matches!(action.as_str(),"cross"|"layoff") || !scene.players.iter().any(|p|
                    p.id==*receiver && p.id!=*actor && p.team==human && !p.wall) {
                    return Err("Invalid requested human receiver".into());
                }
            }
            let mut play=scene.clone();play.actor=*actor;play.action=action.clone();play.target=*target;play.receiver=*receiver;
            Decision::Play(play)
        }
        crate::simulation::FirstDecision::Restart{choice}=>Decision::Restart(choice.clone()),
        crate::simulation::FirstDecision::Substitute{choice}=>Decision::Substitute(choice.clone()),
    };
    let mut next=advance(&root,decision,human,context)?;
    let step=next.steps.pop().ok_or("Requested human decision produced no operation")?;
    Ok((next.scene,next.snapshot,next.context,step))
}

/// Execute a caller-supplied native command using the same action transitions
/// as human-line replay, without searching, ranking or filtering red cards.
pub(crate) fn replay_native_operation(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &Captured,
    side: u8,
    decision: crate::native_ai_adapter::Decision,
) -> Result<(Scene, Snapshot, Captured, Step)> {
    let root = Node { scene: scene.clone(), snapshot: snapshot.clone(), context: context.clone(),
        owner: owner(scene,context)?, steps: vec![], score:0., stop:None, complete:false };
    let decision=match decision {
        crate::native_ai_adapter::Decision::Play(s)=>Decision::Play(s),
        crate::native_ai_adapter::Decision::Restart(c)=>Decision::Restart(c),
    };
    let mut next=advance_with_restart_mode(&root,decision,side,context,true)?;
    let step=next.steps.pop().ok_or("Native AI operation produced no replay step")?;
    // The live reader reports current param values divided by energy/weather,
    // with any rounding residual separate. Retained roster values already
    // contain the completed action's patches; keep this public projection in
    // the same representation, without changing the contact model's base.
    let mut override_warnings = vec![];
    for restart in &next.context.restarts {
        let Some(roster) = &restart.roster else { continue; };
        for man in &roster.active {
            let Some(runtime) = &man.runtime else { continue; };
            if let Some(p) = next.scene.players.iter_mut().find(|p| p.id == man.field_id) {
                let (attributes, correction) = crate::field_projection::attribute_projection(
                    &runtime.values, p.energy, &next.scene.weather)?;
                p.attributes = attributes;
                p.post_condition_attributes = correction;
            }
            // Raw patch entries are decoded separately in portable captures;
            // values.patch is deliberately empty to avoid duplicate models.
            if !runtime.patches.is_empty() {
                let name = runtime.values.required("name")?.text().ok_or("Invalid native player name")?;
                override_warnings.push(format!("{name} has play-specific overrides; displayed draws can differ from the generator replay."));
            }
        }
    }
    next.snapshot.warnings.retain(|s| !s.ends_with(" has play-specific overrides; displayed draws can differ from the generator replay."));
    next.snapshot.warnings.extend(override_warnings);
    Ok((next.scene,next.snapshot,next.context,step))
}
/// Identical preference arithmetic for human leaves and native reply endings.
fn simulation_score(n:&Node,root:&Captured,human:u8,priority:Priority,objectives:&crate::simulation::Objectives)->f64 {
    let v = valuation::simulation_breakdown(n, root, human, priority);
    simulation_score_from_breakdown(n,root,human,objectives,&v)
}
// Win and Balanced differ only in these three valued components. A scoring
// Win leaf needs both values, so reuse one native squad scan and preserve the
// original arithmetic order rather than deriving one score by subtraction.
fn simulation_goal_scores(n:&Node,root:&Captured,human:u8,objectives:&crate::simulation::Objectives)->(f64,f64) {
    let balanced=valuation::simulation_breakdown(n,root,human,Priority::Balanced);
    let mut win=balanced.clone();win.energy=0.;win.cards=0.;win.positional_xp=0.;
    (simulation_score_from_breakdown(n,root,human,objectives,&win),
        simulation_score_from_breakdown(n,root,human,objectives,&balanced))
}
fn simulation_score_from_breakdown(n:&Node,root:&Captured,human:u8,objectives:&crate::simulation::Objectives,v:&Breakdown)->f64 {
    let threat = n
        .owner
        .and_then(|id| n.scene.players.iter().find(|p| p.id == id))
        .filter(|p| p.team != human)
        .map_or(0., |p| {
            let distance = if p.team == 0 { 11 - p.x } else { p.x };
            (6 - distance).max(0) as f64 * 3.
        });
    let mut score = v.goals * objectives.winning
        + v.positional_xp * objectives.positional_xp
        + v.cards * objectives.cards
        + v.injuries * objectives.injuries
        + v.energy * objectives.energy
        + (v.possession + v.restarts - threat) * objectives.opponent_opportunities;
    let gains = |key| {
        crate::simulation_metrics::stat(&n.context, human as usize, key)
            - crate::simulation_metrics::stat(root, human as usize, key)
    };
    score += (scores(&n.context)[human as usize]
        - scores(root)[human as usize]) as f64
        * 10.
        * objectives.goals_scored
        + gains("pass") * 8. * objectives.assists
        + gains("save") * 3. * objectives.saves
        + gains("capture") * 2. * objectives.tackles;
    score
}
/// Unlike the live adviser this does not sample an RNG-blind opponent reply.
/// Candidate replays use isolated RNG copies; only the selected first decision
/// commits. Bounded native response review is an explicitly selected policy.
pub(crate) fn simulation_decision(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &Captured,
    options: &Options,
    objectives: &crate::simulation::Objectives,
    allow_end_turn: bool,
    management: crate::simulation_manager::Policy,
 ) -> Result<(Scene, Snapshot, Captured, Step, usize)> {
    simulation_decision_inner(scene,snapshot,context,options,objectives,allow_end_turn,management,None)
}
pub(crate) fn simulation_decision_with_ai(scene:&Scene,snapshot:&Snapshot,context:&Captured,options:&Options,
    objectives:&crate::simulation::Objectives,allow_end_turn:bool,management:crate::simulation_manager::Policy,
    ai:&crate::native_ai::Snapshot)->Result<(Scene,Snapshot,Captured,Step,usize)> {
    simulation_decision_inner(scene,snapshot,context,options,objectives,allow_end_turn,management,Some(ai))
}
/// Same next choice as a simulated human turn, without live-adviser reply
/// reranking, simplification or an implicit change of the search budget.
pub(crate) fn match_policy_decision(scene:&Scene,snapshot:&Snapshot,context:&Captured,options:&Options,
    objectives:&crate::simulation::Objectives,allow_end_turn:bool,management:crate::simulation_manager::Policy,
    ai:&crate::native_ai::Snapshot)->Result<(Line,usize)> {
    let human=context.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||context.active_team(),|p|p.active_team);
    let effective=options.effective(context,human)?;let options=effective.as_ref();
    let (scene,snapshot,context_after,step,replays)=if options.native_reply_review || options.corner_route_review || options.possession_exit_review {
        simulation_decision_with_ai(scene,snapshot,context,options,objectives,allow_end_turn,management,ai)?
    }else{simulation_decision(scene,snapshot,context,options,objectives,allow_end_turn,management)?};
    let n=Node {owner:owner(&scene,&context_after)?,scene,snapshot,context:context_after,steps:vec![step],score:0.,stop:None,complete:true};
    Ok((Line {corner_attack:None,score:simulation_score(&n,context,human,options.priority,objectives),
        goals:{let a=scores(&n.context);let b=scores(context);[a[0]-b[0],a[1]-b[1]]},ball_owner:n.owner,
        stop:"Refresh after this decision".into(),complete:true,
        valuation:valuation::breakdown_for(&n,context,human,options.priority),opponent_reply:None,
        positional_xp_gain:valuation::positional_xp_gain(&n.context,context,human),
        defensive_priority:false,reply_goal_risk_upper_bound:1.,steps:n.steps},replays))
}
/// Display one validated intervention using the same local valuation as Follow.
/// Full-match utility belongs in the separate review, never in this turn score.
pub(crate) fn intervention_line(before:&crate::simulation::State,after:&crate::simulation::State,
    step:Step,plan:&crate::match_policy::Policy)->Result<Line> {
    let human=if before.draw_snapshot.human[0] {0}else{1};
    let options=plan.policy.effective(&before.contact_context,human)?;
    let n=Node{owner:owner(&after.scene,&after.contact_context)?,scene:after.scene.clone(),
        snapshot:after.draw_snapshot.clone(),context:after.contact_context.clone(),steps:vec![step],score:0.,stop:None,complete:true};
    let a=scores(&n.context);let b=scores(&before.contact_context);
    Ok(Line{corner_attack:None,score:simulation_score(&n,&before.contact_context,human,options.priority,&plan.objectives),
        goals:[a[0]-b[0],a[1]-b[1]],ball_owner:n.owner,stop:"Refresh after this decision".into(),complete:true,
        valuation:valuation::breakdown_for(&n,&before.contact_context,human,options.priority),opponent_reply:None,
        positional_xp_gain:valuation::positional_xp_gain(&n.context,&before.contact_context,human),
        defensive_priority:false,reply_goal_risk_upper_bound:1.,steps:n.steps})
}
fn simulation_decision_inner(scene:&Scene,snapshot:&Snapshot,context:&Captured,options:&Options,
    objectives:&crate::simulation::Objectives,allow_end_turn:bool,management:crate::simulation_manager::Policy,
    _review_ai:Option<&crate::native_ai::Snapshot>)->Result<(Scene,Snapshot,Captured,Step,usize)> {
    let human = context
        .restarts
        .iter()
        .find_map(|r| r.phase.as_ref())
        .map_or_else(|| context.active_team(), |p| p.active_team);
    let effective=options.effective(context,human)?;let options=effective.as_ref();
    let reply_ai=_review_ai.filter(|_|options.native_reply_review);
    if let Some((why, _)) = stop(context, human) {
        return Err(why.into());
    }
    let root = Node {
        scene: scene.clone(),
        snapshot: snapshot.clone(),
        context: context.clone(),
        owner: owner(scene, context)?,
        steps: vec![],
        score: 0.,
        stop: None,
        complete: false,
    };
    if let Some(choice) = management.request(scene, context, snapshot, human)? {
        let mut next = advance(&root, Decision::Substitute(choice), human, context)?;
        let step = next.steps.pop().ok_or("Manager request produced no replay step")?;
        return Ok((next.scene, next.snapshot, next.context, step, 1));
    }
    // Beam states and the retained first decision are immutable. Sharing them
    // avoids copying both complete squads and RNG states for every descendant.
    use std::rc::Rc;
    let root=Rc::new(root);
    let setpiece_root=Rc::clone(&root);
    #[cfg(feature="possession-exit-review")]
    let exit_eligible=allow_end_turn && native_review::exit_eligible(&root,human);
    #[cfg(feature="possession-exit-review")]
    let mut exit_shots=Vec::<Rc<Node>>::new();
    let setpiece_eligible=setpiece_review::eligible(&root,human);
    let mut setpiece_prefixes=vec![];
    let mut setpiece_placement:Option<(f64,crate::restart_decisions::Choice)>=None;
    let mut setpiece_goal_seen=false;
    #[cfg(feature="heading-support-review")]
    let heading_root=Rc::clone(&root);
    #[cfg(feature="heading-support-review")]
    let mut heading_moves=vec![];
    #[cfg(feature="heading-support-review")]
    let mut best_scored=false;
    let mut beam = vec![(root, None::<Rc<Node>>)];
    let mut best: Option<(f64, Rc<Node>)> = None;
    let mut best_goal_preference:Option<f64>=None;
    let mut setup_best: Option<(f64, Rc<Node>)> = None;
    let mut setup_goal_preference:Option<f64>=None;
    // Manager bookkeeping preserves the current field's static value. Require
    // evaluated play after an immediate change, and an actual field entry for
    // queued changes. Retain a fallback when no playable decision is available.
    let mut manager_fallback: Option<(f64, Rc<Node>)> = None;
    let mut replays = 0;
    let mut review_leaves=vec![];
    let per_node = (options.replay_budget
        / (1 + options.max_actions.saturating_sub(1) * options.beam_width))
        .max(1);
    for _ in 0..options.max_actions {
        let mut next = vec![];
        for (node, first) in &beam {
            // Round-robin action families so hundreds of moves or passes cannot
            // consume the entire budget before holds, set pieces or changes.
            let mut groups: Vec<(String, std::collections::VecDeque<Decision>)> = vec![];
            let candidates={
                #[cfg(feature="search-profile")]
                let _timing=crate::search_profile::scope("search_generate");
                candidates_for(node,human,false)?
            };
            #[cfg(feature="heading-support-review")]
            if node.steps.is_empty() && options.max_actions>=2 {
                heading_moves=heading_review::proposals(node,&candidates,human);
            }
            for choice in candidates {
                if matches!(&choice, Decision::Substitute(c) if !management.allows(&node.context, c)) {
                    continue;
                }
                if !allow_end_turn
                    && node.steps.is_empty()
                    && matches!(&choice, Decision::Play(s) if s.action == "end_turn")
                {
                    continue;
                }
                let key = match &choice {
                    Decision::Play(s) => s.action.clone(),
                    Decision::SharedCross{..} => "cross".into(),
                    Decision::Restart(_) => "restart".into(),
                    Decision::Substitute(_) => "substitute".into(),
                };
                if let Some((_, values)) = groups.iter_mut().find(|(k, _)| *k == key) {
                    values.push_back(choice);
                } else {
                    groups.push((key, std::collections::VecDeque::from([choice])));
                }
            }
            let mut choices = vec![];
            while choices.len() < per_node {
                let before = choices.len();
                for (_, group) in &mut groups {
                    if choices.len() >= per_node {
                        break;
                    }
                    if let Some(choice) = group.pop_front() {
                        choices.push(choice);
                    }
                }
                if before == choices.len() {
                    break;
                }
            }
            for choice in choices {
                if replays >= options.replay_budget {
                    break;
                }
                replays += 1;
                let advanced={
                    #[cfg(feature="search-profile")]
                    let _timing=crate::search_profile::scope("search_replay");
                    advance(node,choice,human,context)
                };
                let Ok(mut child) = advanced else {
                    continue;
                };
                let manager_only = child.steps.iter().all(|s|
                    matches!(s.action.as_str(), "substitute_now" | "substitute" | "save_substitution"));
                let unapplied_change = child.steps.iter().any(|s|
                    matches!(s.action.as_str(), "substitute" | "save_substitution"))
                    && !queued_change_applied(&child.steps, &child.context);
                let manager_fallback_only = manager_only || unapplied_change;
                let goal_preference;
                {
                #[cfg(feature="search-profile")]
                let _timing=crate::search_profile::scope("search_value");
                if !manager_only && options.priority==Priority::Win
                    && scores(&child.context)[human as usize]>scores(context)[human as usize] {
                    let (primary,secondary)=simulation_goal_scores(&child,context,human,objectives);
                    child.score=primary;goal_preference=Some(secondary);
                }else{
                    child.score=simulation_score(&child,context,human,options.priority,objectives);goal_preference=None;
                }
                }
                let child = Rc::new(child);
                #[cfg(feature="possession-exit-review")]
                if exit_eligible && node.steps.is_empty() && child.steps.first().is_some_and(|s|matches!(s.action.as_str(),"precision"|"power")) {
                    let action=&child.steps[0].action;
                    if let Some(old)=exit_shots.iter_mut().find(|n|n.steps[0].action==*action) {
                        if child.score>old.score {*old=Rc::clone(&child);}
                    }else if exit_shots.len()<2 {exit_shots.push(Rc::clone(&child));}
                }
                if setpiece_eligible && scores(&child.context)[human as usize]>scores(context)[human as usize] {setpiece_goal_seen=true;}
                if options.setpiece_route_review && setpiece_eligible && node.steps.len()==1 && setpiece_root.context.restarts.iter().any(|r|r.phase.as_ref().is_some_and(|p|p.kind=="free_kick" && p.move_count==4))
                    && node.context.restarts.iter().any(|r|r.phase.as_ref().is_some_and(|p|p.kind=="free_kick" && p.move_count==5)) {
                    if let Some(choice @ crate::restart_decisions::Choice::Place{..})=child.steps.last().and_then(|s|s.restart_choice.as_ref()) {
                        if setpiece_placement.as_ref().is_none_or(|(score,_)|child.score>*score) {setpiece_placement=Some((child.score,choice.clone()));}
                    }
                }
                if options.setpiece_route_review && setpiece_eligible && node.steps.is_empty()
                    && setpiece_review::retain(&setpiece_root,&child) {setpiece_prefixes.push(Rc::clone(&child));}
                let first = first.clone().unwrap_or_else(|| Rc::clone(&child));
                if reply_ai.is_some() && !manager_fallback_only {native_review::remember(&mut review_leaves,&child,&first,human);}
                // Both views must use the same tie rule: an ordinary scoring
                // shot tie is not evidence for a substitution-policy review.
                let goal_tie=|previous:&Option<(f64,Rc<Node>)>,preference:Option<f64>|
                    previous.as_ref().is_some_and(|(score,_)|child.score==*score)
                    && goal_preference.zip(preference).is_some_and(|(new,old)|new>old);
                let setup_improved=setup_best.as_ref().is_none_or(|(score,_)|child.score>*score);
                let setup_improved=setup_improved || goal_tie(&setup_best,setup_goal_preference);
                if setup_improved {
                    {setup_goal_preference=goal_preference;}
                    setup_best=Some((child.score,Rc::clone(&first)));
                }
                let selected = if manager_fallback_only { &mut manager_fallback } else { &mut best };
                let preferred=selected.as_ref().is_none_or(|(score,_)|child.score>*score);
                let preferred=preferred || goal_tie(selected,best_goal_preference);
                if preferred {
                    if !manager_fallback_only {best_goal_preference=goal_preference;}
                    #[cfg(feature="heading-support-review")]
                    if options.immediate_changes==ImmediateChanges::Continuation {best_scored=scores(&child.context)[human as usize]>scores(context)[human as usize];}
                    *selected = Some((child.score, Rc::clone(&first)));
                }
                #[cfg(feature="heading-support-review")]
                if options.immediate_changes==ImmediateChanges::SetupValue && setup_improved {best_scored=scores(&child.context)[human as usize]>scores(context)[human as usize];}
                if child.stop.is_none() {
                    next.push((child, Some(first)));
                }
            }
        }
        next.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
        next.truncate(options.beam_width);
        beam = next;
        if beam.is_empty() || replays >= options.replay_budget {
            break;
        }
    }
    #[cfg(feature="heading-support-review")]
    if !best_scored && options.max_actions>=2 {
        let remaining=options.replay_budget.saturating_sub(replays);
        let (routes,used)=heading_review::review(&heading_root,heading_moves,human,remaining);
        replays+=used;
        for (first,mut leaf) in routes {
            leaf.score=simulation_score(&leaf,context,human,options.priority,objectives);
            let leaf=Rc::new(leaf);let first=Rc::new(first);
            if reply_ai.is_some() {native_review::remember(&mut review_leaves,&leaf,&first,human);}
            if setup_best.as_ref().is_none_or(|(score,_)|leaf.score>*score) {setup_best=Some((leaf.score,Rc::clone(&first)));}
            if best.as_ref().is_none_or(|(score,_)|leaf.score>*score) {best=Some((leaf.score,first));}
        }
    }
    if options.setpiece_route_review && setpiece_eligible && !setpiece_goal_seen {
        let (routes,used)=setpiece_review::review(&setpiece_root,&setpiece_prefixes,setpiece_placement.as_ref().map(|(_,c)|c),human,32);
        replays+=used;
        for (first,mut leaf) in routes {
            leaf.score=simulation_score(&leaf,context,human,options.priority,objectives);
            let leaf=Rc::new(leaf);
            if reply_ai.is_some() {native_review::remember(&mut review_leaves,&leaf,&first,human);}
            if setup_best.as_ref().is_none_or(|(score,_)|leaf.score>*score) {setup_best=Some((leaf.score,Rc::clone(&first)));}
            if best.as_ref().is_none_or(|(score,_)|leaf.score>*score) {best=Some((leaf.score,first));}
        }
    }
    #[cfg(feature="heading-support-review")]
    if manager_fallback.is_some() {crate::manager_change_opportunity::record();}
    let continuation_best=best.or(manager_fallback);
    if let (Some((_,a)),Some((_,b)))=(&setup_best,&continuation_best) {
        if !Rc::ptr_eq(a,b) {crate::manager_change_opportunity::record();}
    }
    // Release the counterfactual before unwrapping the chosen first node;
    // keeping it alive would force a full squad/RNG clone on agreeing roots.
    let selected=match options.immediate_changes {
        ImmediateChanges::Continuation=>{drop(setup_best);continuation_best},
        ImmediateChanges::SetupValue=>{drop(continuation_best);setup_best},
    };
    let (_, first) = selected.ok_or("No legal simulated decision within search budget")?;
    let first=if let Some(ai)=reply_ai {
        let (selected,extra)=native_review::choose(&review_leaves,&first,context,human,options.priority,objectives,ai,options.native_health_review);
        replays+=extra;drop(first);selected
    }else{first};
    #[cfg(feature="possession-exit-review")]
    if exit_eligible && options.replay_budget.saturating_sub(replays)>=6
        && native_review::exit_opportunity(&setpiece_root,&first,&exit_shots,human) {crate::possession_exit_opportunity::record();}
    #[cfg(feature="possession-exit-review")]
    let first=if options.possession_exit_review && exit_eligible {
        if let Some(ai)=_review_ai {
            let available=options.replay_budget.saturating_sub(replays);
            let (selected,extra)=native_review::choose_exit(&setpiece_root,&first,&exit_shots,human,options.priority,objectives,ai,available);
            debug_assert!(extra<=available,"Possession exit review exceeded unused caller budget");
            replays+=extra;drop(first);selected
        }else{first}
    }else{first};
    let first=if options.corner_route_review {
        if let Some(ai)=_review_ai {
            let (candidate,extra)=corner_routes::review(&setpiece_root,&first,human,ai,32);
            replays+=extra;candidate.unwrap_or(first)
        }else{first}
    }else{first};
    drop(review_leaves);
    #[cfg(feature="possession-exit-review")]
    drop(exit_shots);
    drop(beam);
    let mut first = Rc::try_unwrap(first).unwrap_or_else(|shared| (*shared).clone());
    #[cfg(feature="setpiece-no-change-inspection")]
    if setpiece_eligible && !setpiece_goal_seen && !options.setpiece_route_review {
        crate::preparation_setpiece_inspection::record(scene,snapshot,context,options,objectives,allow_end_turn,management,
            &first.scene,&first.snapshot,&first.context,&first.steps[0]);
    }
    first.steps[0].setpiece_opportunity=setpiece_eligible && !setpiece_goal_seen && setpiece_review::opportunity(&setpiece_root,human);
    Ok((
        first.scene,
        first.snapshot,
        first.context,
        first.steps[0].clone(),
        replays,
    ))
}
fn evaluate_inner(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &Captured,
    options: Options,
    review_continuations: bool,
) -> Result<Evaluation> {
    evaluate_native_inner(scene,snapshot,context,options,review_continuations,None)
}
pub fn evaluate_with_ai(scene:&Scene,snapshot:&Snapshot,context:&Captured,
    options:Options,ai:Option<&crate::native_ai::Snapshot>)->Result<Evaluation> {
    evaluate_native_inner(scene,snapshot,context,options,true,ai)
}
#[derive(Clone,Copy)]
pub(super) struct LivePolicy {
    management:crate::simulation_manager::Policy,
    allow_end_turn:bool,
}
impl LivePolicy {
    fn choices(self,n:&Node,human:u8,choices:&mut Vec<Decision>)->Result<()> {
        let request=self.management.request(&n.scene,&n.context,&n.snapshot,human)?;
        choices.retain(|d|match d {
            Decision::Substitute(c)=>self.management.allows(&n.context,c) || request.as_ref().is_some_and(|r|r==c),
            Decision::Play(s)=>self.allow_end_turn || !n.steps.is_empty() || s.action!="end_turn",
            _=>true,
        });
        if let Some(c)=request {
            if !choices.iter().any(|d|matches!(d,Decision::Substitute(old) if old==&c)) {choices.push(Decision::Substitute(c));}
        }
        Ok(())
    }
}
/// Live advice has its own budget and always forecasts the captured native reply.
/// Preparation/full-match policies remain cheap and keep their existing meaning.
pub(crate) fn evaluate_live_plan(scene:&Scene,snapshot:&Snapshot,context:&Captured,
    plan:&crate::match_policy::Policy,ai:&crate::native_ai::Snapshot,allow_end_turn:bool)->Result<Evaluation> {
    let human=context.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||context.active_team(),|p|p.active_team);
    let effective=plan.policy.effective(context,human)?;
    let options=Options{priority:effective.priority,max_actions:16,..Default::default()};
    evaluate_managed_inner(scene,snapshot,context,options,true,Some(ai),
        Some(LivePolicy{management:plan.management,allow_end_turn}))
}
fn evaluate_native_inner(scene:&Scene,snapshot:&Snapshot,context:&Captured,
    options:Options,review_continuations:bool,ai:Option<&crate::native_ai::Snapshot>)->Result<Evaluation> {
    evaluate_managed_inner(scene,snapshot,context,options,review_continuations,ai,None)
}
pub(super) fn evaluate_managed_inner(scene:&Scene,snapshot:&Snapshot,context:&Captured,
    options:Options,review_continuations:bool,ai:Option<&crate::native_ai::Snapshot>,managed:Option<LivePolicy>)->Result<Evaluation> {
    if options.score_tactics.is_some() || options.conditional_search.is_some() {return Err("Score-dependent tactics and conditional search require a full-match plan".into());}
    if options.immediate_changes!=ImmediateChanges::Continuation {return Err("Immediate squad-change policies require a full-match plan".into());}
    if options.setpiece_route_review || options.corner_route_review {
        return Err("Set-piece planning is available while following a full-match plan".into());
    }
    if options.native_health_review {
        return Err("Native health review is a full-match simulation policy; live turn integration is not yet available".into());
    }
    if let Some(ai)=ai {ai.validate()?;}
    if matches!(options.priority,Priority::PositionalXp|Priority::PlayerDevelopment) && context.game.gain_class_exp.is_none() {
        return Err("Read the running game again to capture positional XP rules before using the Positional XP priority".into());
    }
    if !(1..=64).contains(&options.beam_width)
        || !(1..=16).contains(&options.max_actions)
        || !(1..=20_000).contains(&options.replay_budget)
        || !(1..=10).contains(&options.results)
    {
        return Err("Invalid turn search limits".into());
    }
    snapshot.validate()?;
    context
        .turn_state
        .as_ref()
        .ok_or("Read the running game to capture the turn clock and action points")?
        .validate()?;
    if context
        .restarts
        .iter()
        .filter(|r| r.phase.is_some())
        .count()
        > 1
    {
        return Err("Select one active restart placement phase".into());
    }
    let phase = context.restarts.iter().find_map(|r| r.phase.as_ref());
    let human = phase.map_or_else(|| context.active_team(), |p| p.active_team);
    if human > 1 {
        return Err("Invalid restart team".into());
    }
    if !snapshot.human[human as usize] {
        return Err("The current turn belongs to the opponent".into());
    }
    if let Some((why, _)) = stop(context, human) {
        return Err(why.into());
    }
    if context.restarts.iter().any(|r| r.roster.is_none()) {
        return Err("Turn ranking requires both native rosters and score totals; read the running game again".into());
    }
    let owner = owner(scene, context)?;
    let mut root_scene = scene.clone();
    let mut root_context = context.clone();
    crate::pressing::synchronize(&mut root_context)?;
    if let Some(id) = owner {
        let player = scene.players.iter().find(|p| p.id == id).unwrap();
        root_scene.ball = id;
        // Native ball_p can retain an earlier landing while the ball is
        // owned. Cohort ball slots, not that stale tile, define possession.
        root_context.ball_position = point(player);
    }
    let root_node = Node {
        scene: root_scene,
        snapshot: snapshot.clone(),
        context: root_context,
        owner,
        steps: vec![],
        score: 0.,
        stop: None,
        complete: false,
    };
    if ai.is_some() && phase.is_some_and(|p|p.kind=="corner" && p.active_team==human && p.kick_team!=human) {
        let ai=ai.ok_or("Read the running game to capture the attacking AI before recommending a corner defense")?;
        return corner_defense::evaluate(root_node,context,human,&options,ai);
    }
    if let Some(ai)=ai.filter(|_|phase.is_some_and(|p|p.kind=="corner" && p.kick_team==human)) {
        return corner_attack::evaluate(root_node,context,human,&options,ai,managed);
    }
    let mut beam = vec![root_node.clone()];
    let mut leaves = vec![];
    let mut replays = 0;
    let mut rejected = 0;
    let mut red_card_exclusions = 0;
    let mut pruned = 0;
    let mut reasons = BTreeSet::new();
    let mut exhausted = false;
    let mut tactical_replays = 0;
    let mut fallback_roots = vec![];
    for tactical in [true, false] {
        let phase_width=if tactical {options.beam_width}else{options.beam_width.div_ceil(3).max(1)};
        if !tactical {
            if exhausted
                || leaves.iter().any(|n: &Node| {
                    scores(&n.context)[human as usize] > scores(context)[human as usize]
                })
            {
                break;
            }
            // Revisit tactical prefixes only to try the deferred decisions.
            // Replaying the entire tactical pass would waste the remaining budget.
            // The tactical pass has already examined the broad frontier.
            // Concentrate the expensive support search on its best prefixes;
            // reopening the entire tactical beam multiplies off-ball work.
            trim(&mut fallback_roots, phase_width, true);
            beam = std::mem::take(&mut fallback_roots);
        }
        'depth: for depth in 0..options.max_actions {
            let mut next = vec![];
            let mut work = beam
                .drain(..)
                .map(|n| {
                    if tactical {
                        fallback_roots.push(n.clone());
                    }
                    let mut choices = candidates_for(&n, human, tactical)?;
                    if let Some(policy)=managed {policy.choices(&n,human,&mut choices)?;}
                    if !tactical && depth == 0 {
                        choices.retain(|d| match d {
                            Decision::Substitute(_) => true,
                            Decision::Play(s) => {
                                s.action == "swap"
                                    || s.action == "pressing"
                                    || s.action == "move"
                                        && (n.owner.is_some()
                                            || s.target != n.context.ball_position)
                            }
                            Decision::SharedCross{..} | Decision::Restart(_) => false,
                        });
                    }
                    if !tactical {
                        let (shortlisted, skipped) = shortlist_support(&n, choices);
                        choices = shortlisted;
                        pruned += skipped;
                    }
                    let (shortlisted, skipped) = shortlist_restart(&n, choices);
                    choices = shortlisted;
                    pruned += skipped;
                    Ok((n, choices.into_iter(), 0usize))
                })
                .collect::<Result<Vec<_>>>()?;
            loop {
                let mut progressed = false;
                for (n, choices, count) in &mut work {
                    if replays >= options.replay_budget {
                        n.stop = Some("Search replay budget reached");
                        leaves.push(n.clone());
                        exhausted = true;
                        continue;
                    }
                    if let Some(s) = choices.next() {
                        progressed = true;
                        *count += 1;
                        if replays >= options.replay_budget {
                            exhausted = true;
                            break;
                        }
                        replays += 1;
                        if tactical {
                            tactical_replays += 1;
                        }
                        match advance(n, s, human, context) {
                            Ok(mut child) => {
                                if valuation::new_red_card(&child.context, context, human) {
                                    red_card_exclusions += 1;
                                    continue;
                                }
                                // The user's priority governs frontier pruning as well
                                // as final reranking. Opponent policy remains unchanged.
                                child.score = valuation::breakdown_for(
                                    &child,
                                    context,
                                    human,
                                    options.priority,
                                )
                                .total();
                                if child.stop.is_some() {
                                    leaves.push(child);
                                } else if child.steps.len() >= options.max_actions {
                                    child.stop = Some("Search decision limit reached");
                                    leaves.push(child);
                                } else {
                                    next.push(child);
                                }
                                // Native captures include both full campaign squads.
                                // Keep only bounded frontier/leaf storage, even when
                                // a single position offers hundreds of legal moves.
                                if next.len() > phase_width * 2 {
                                    pruned += trim(&mut next, phase_width, false);
                                }
                                if leaves.len() > (options.results * 4).max(options.beam_width) * 2
                                {
                                    trim(
                                        &mut leaves,
                                        (options.results * 4).max(options.beam_width),
                                        true,
                                    );
                                }
                            }
                            Err(e) => {
                                rejected += 1;
                                if reasons.len() < 20 {
                                    reasons.insert(e);
                                }
                            }
                        }
                    }
                }
                if !progressed || exhausted {
                    break;
                }
            }
            for (mut n, _, count) in work {
                if count == 0 && tactical {
                    n.stop = Some("No replayable continuation found");
                    leaves.push(n);
                }
            }
            pruned += trim(&mut next, phase_width, false);
            if exhausted {
                for mut n in next {
                    n.stop = Some("Search replay budget reached");
                    leaves.push(n);
                }
                break 'depth;
            }
            beam = next;
            if beam.is_empty() {
                break;
            }
        }
    }
    // Complete turns rank ahead of unfinished prefixes. Prefixes are never
    // advertised as a completed human round.
    leaves.sort_by(|a, b| {
        b.complete
            .cmp(&a.complete)
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| complexity(a).cmp(&complexity(b)))
    });
    // Keep alternatives for reply reranking: pruning to the requested result
    // count first would hide safer possessions behind superficially good ones.
    let plain = leaves.iter().find(|n| complexity(n).0 == 0).cloned();
    trim(&mut leaves, (options.results * 2).max(6).min(20), true);
    if !leaves.iter().any(|n| complexity(n).0 == 0) {
        if let Some(plain) = plain {
            leaves.push(plain);
        }
    }
    let workers =
        std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).clamp(1, 4));
    let mut ranked = assess_finalists_with_ai(leaves, context, human, options.priority, workers,ai);
    let simplification_replays =
        simplify::swaps_with_ai(&mut ranked, &root_node, context, human, options.priority,ai);
    let finishing_replays = simplify::holds_with_ai(
        &mut ranked,
        &root_node,
        context,
        human,
        options.priority,
        options.max_actions,
        ai,
    );
    let continued = if review_continuations {
        continuation::review_managed(&mut ranked, &root_node, context, human, &options,ai,managed)
    } else {
        Default::default()
    };
    // Nested continuation searches share the original top-level review. Do
    // not multiply its fixed allowance by reopening it inside each prefix.
    let defensive=if review_continuations {defensive_cover::review(&mut ranked,&root_node,human,&options,ai,managed)}else{Default::default()};
    // Supplementary replays must obey the same hard constraint as the beam.
    ranked.retain(|(n, _, _)| {
        let excluded = valuation::new_red_card(&n.context, context, human);
        red_card_exclusions += usize::from(excluded);
        !excluded
    });
    if let Some(policy)=managed {
        // Simplification can remove time-consuming moves before a timed rest
        // request. Recheck such scripts against the plan at their actual time.
        ranked.retain(|(n,_,_)| {
            if !policy.allow_end_turn && n.steps.first().is_some_and(|s|s.action=="end_turn") {return false;}
            if !n.steps.iter().any(|s|s.substitution_choice.is_some()) {return true;}
            let mut at=root_node.clone();
            for step in &n.steps {
                if let Some(c)=&step.substitution_choice {
                    if !policy.management.allows(&at.context,c)
                        && !policy.management.request(&at.scene,&at.context,&at.snapshot,human)
                            .is_ok_and(|r|r.as_ref()==Some(c)) {return false;}
                }
                let Some(next)=simplify::replay_prefix(&at,std::slice::from_ref(step),context,human,&mut replays) else{return false;};
                at=next;
            }
            true
        });
    }
    prune_manager_lines(&mut ranked);
    sort_ranked(&mut ranked, context, human);
    let mut seen = BTreeSet::new();
    ranked.retain(|(n, _, _)| seen.insert(simplify::key(&n.steps)));
    ranked.truncate(options.results);
    Ok(Evaluation {cache_hit:false,elapsed_ms:0,priority:options.priority,human_team:human,initial_points:context.restarts[human as usize].turns_remaining,initial_phase:phase.map(|p|p.kind.clone()),
        lines:ranked.into_iter().map(|(n, valuation, opponent_reply)| {let a=scores(&n.context);let b=scores(context);Line {
            corner_attack:None,
            positional_xp_gain:opponent_reply.as_ref().map_or_else(||valuation::positional_xp_gain(&n.context,context,human),|r|r.positional_xp_gain),
            defensive_priority:a[human as usize]<=b[human as usize],reply_goal_risk_upper_bound:opponent_reply.as_ref().map_or_else(||reply_risk(&n,None),Reply::native_goal_risk_upper_bound),
            steps:n.steps,score:valuation.total(),goals:[a[0]-b[0],a[1]-b[1]],ball_owner:n.owner,
            stop:n.stop.unwrap_or("Search stopped").into(),complete:n.complete,valuation,opponent_reply}}).collect(),
        replays,tactical_replays,positioning_replays:replays-tactical_replays,simplification_replays,finishing_replays,continuation_replays:continued.replays,continuation_reviews:continued.reviews,rejected_replays:rejected,red_card_exclusions,rejected_reasons:reasons.into_iter().collect(),pruned,budget_exhausted:exhausted,
        warnings:vec![
            "Experimental beam search: ranks explored lines; does not prove a global optimum. Defensive free-kick setup uses the installed AI destination set: three inner goal-area squares and the wall, retaining three available defenders per destination ranked by effective Defence, plus Skip.".into(),
            if ai.is_some() {"Non-scoring outcomes prioritize avoiding a goal in the native opponent reply, then selected utility. Native replay uses independent captured AI and match generators. A missing policy path or intervening human restart choice leaves reply goal risk unknown.".into()} else {"Native AI state was not supplied. Opponent replies use a sampled diagnostic policy; actual reply goal risk remains unknown.".into()},
            if ai.is_some() {"Expand Score details to inspect the native opponent actions, named targets and duel rolls. Prediction assumes the captured build and state remain unchanged until the selected human instructions are executed.".into()} else {"Sampled reply diagnostics use independent draws and a bounded pass/carry-to-finish estimate. They do not forecast the actual native decision policy.".into()},
            "Goalkeeper-possession clearance follows native roster order and occupied-square selection. Automatic movement is retained in each recommendation step and in subsequent simulated positions.".into(),
            format!("Human sequences with a newly predicted own red card are disqualified in every priority, including second yellows. {red_card_exclusions} branches or supplementary lines excluded. Opponent-turn consequences remain in reply valuation."),
            format!("Positioning fallback concentrates on the best third of the tactical beam. Destinations are shortlisted per player for cheap movement, ball support, attacking support and goal-side coverage. Pending substitutions require an estimated injury, fatigue or level benefit and retain up to four alternatives ranked by injury, class fit, fatigue and level; immediate restart substitutions remain available. This remains selective search. AI-inspired tactical search used {tactical_replays} replays before {} positioning fallback replays. Shots and crosses are replayed first across frontier positions; swaps, off-ball positioning and optional substitutions are deferred. The attacking reach estimate affects frontier ordering only, not displayed utility.",replays-tactical_replays),
            "Coverage still excludes competition-specific kick-away and penalty substitution dispatch/continuation. Substitutions use native immediate restart windows or stay pending when manager access was captured.".into(),
            "Priority applies during human search and after opponent replies. Balanced values each native positional XP point at 10 utility; Positional XP at 100 with goals weighted 250; Conserve energy multiplies energy utility by 12 with goals weighted 250 and XP weighted 2. Win-focused scores goals (1,000), possession and restart position, while retaining injury avoidance in every priority. A new own injury of 14+ days costs more than one goal against; already-existing absence is not charged again. Scores are not match win probabilities.".into(),
            "Equal-utility lines prefer fewer manager changes and shorter sequences. Complete pending-substitution plans are omitted unless a modeled continuation actually puts the replacement on the field.".into(),
            format!("Continuation review searched {} shortlisted early-ending prefixes with renewed remaining-round budgets. Combined sequences are replayed and rescored from the original capture; this remains bounded search, not an optimality proof. {}",continued.reviews,continued.warnings.join(" ")),
            format!("Coordinated defensive cover reviewed {} layouts using {} human transitions and at most {} native AI operations. Whole two-defender setups bypass individual-move pruning; each AI reply is recomputed. Unfinished replies are not certified safe.",defensive.trials,defensive.human_replays,defensive.trials*8),
            "Early-ending review explicitly compares End turn and legal Hold then End turn from the root and shortlisted endings, including native energy, XP, Control patches and opponent replies. Hold is not automatically preferred.".into(),
            "Swap review replays bounded alternatives from the same capture, including their RNG advancement and opponent replies. A swap is removed when a legal simpler sequence is within one utility point or better under the selected priority. XP-producing swaps can remain useful, especially in training mode.".into(),
            if context.game.gain_class_exp.is_none() {"Positional XP rules were not captured; refresh the running game. Unavailable awards are not estimated.".into()}
            else if context.game.gain_class_exp==Some(0.) {"This captured match mode disables positional XP awards.".into()}
            else {"Positional XP gain uses native action awards and class caps, deduplicated by campaign player across field reloads. The human priority never changes opponent move preferences.".into()},
            "Opponent replies use an approximate probabilistic policy: independent sample draws estimate move attractiveness; only conditional outcomes use captured RNG. This is not an exact port of AI decision thresholds/noise.".into(),
            "Reply lookahead is bounded. Unexpanded probability mass is scored at its last reached position and reported as incomplete; no probability mass is silently discarded.".into(),
            "Restart rankings additionally use taker abilities, attacking positions and defensive heading/marking strength. These setup weights do not predict an opponent reply.".into(),
            if context.manual_changes_allowed.is_none() { "Manager access was not captured; refresh the running game to include pending substitution choices.".into() } else { "Substitutions use immediate restart windows or stay pending without spending action points or draws.".into() },
            "Action replay fidelity remains under gameplay verification. Refresh the capture after each real play.".into(),
        ]})
}

#[cfg(test)]
mod tactical_regressions {
    use super::*;
    #[derive(Deserialize)]
    struct Capture {
        scene: Scene,
        snapshot: Snapshot,
        context: Captured,
    }
    fn capture(raw: &str) -> Capture {
        serde_json::from_str(raw).unwrap()
    }
    #[test]
    fn defensive_search_efficiency() {
        #[derive(Deserialize)]
        struct Input {scene:Scene,snapshot:Snapshot,context:Captured,native_ai_snapshot:crate::native_ai::Snapshot}
        let i:Input=serde_json::from_str(include_str!("../../tests/fixtures/search-defensive-efficiency.json")).unwrap();
        let r=evaluate_with_ai(&i.scene,&i.snapshot,&i.context,Options::default(),Some(&i.native_ai_snapshot)).unwrap();

        assert!(!r.budget_exhausted);
        assert!(r.replays<1200);
        assert!(r.lines[0].score.is_finite());
        assert!(r.lines[0].complete);
        let reply=r.lines[0].opponent_reply.as_ref().unwrap();
        assert!(reply.native_ai.available);
        assert_eq!(reply.native_ai.opponent_scores,Some(false));
    }
    #[test]
    fn captured_position_remains_complete_without_exhausting_the_budget() {
        #[derive(Deserialize)]
        struct Input {scene:Scene,snapshot:Snapshot,context:Captured,native_ai_snapshot:crate::native_ai::Snapshot}
        let i:Input=serde_json::from_str(include_str!("../../tests/fixtures/search-efficiency.json")).unwrap();
        let r=evaluate_with_ai(&i.scene,&i.snapshot,&i.context,Options::default(),Some(&i.native_ai_snapshot)).unwrap();
        assert!(!r.budget_exhausted);
        assert!(r.replays<1200,"{} human replays",r.replays);
        assert!(r.lines.iter().all(|l|l.complete));
        assert!(r.lines[0].opponent_reply.as_ref().is_some_and(|r|r.native_ai.available && r.native_ai.opponent_scores==Some(false)));
    }
    #[test]
    fn positioning_shortlist_keeps_tactics_and_avoids_pending_replacement_chains() {
        #[derive(Deserialize)]
        struct Input {scene:Scene,snapshot:Snapshot,context:Captured}
        let i:Input=serde_json::from_str(include_str!("../../tests/fixtures/search-efficiency.json")).unwrap();
        let human=i.context.active_team();
        let mut n=Node {scene:i.scene,snapshot:i.snapshot,context:i.context,owner:None,steps:vec![],score:0.,stop:None,complete:false};
        n.owner=owner(&n.scene,&n.context).unwrap();
        let all=candidates_for(&n,human,false).unwrap();
        let tactical=all.iter().filter(|d| !matches!(d,Decision::Substitute(_)) && !matches!(d,Decision::Play(s) if s.action=="move")).count();
        let pending=all.iter().find(|d|matches!(d,Decision::Substitute(_))).cloned().unwrap();
        let before=all.len();let (short,skipped)=shortlist_support(&n,all);
        assert!(skipped>0);assert_eq!(before-short.len(),skipped);
        assert_eq!(short.iter().filter(|d| !matches!(d,Decision::Substitute(_)) && !matches!(d,Decision::Play(s) if s.action=="move")).count(),tactical);
        assert!(short.iter().filter(|d|matches!(d,Decision::Substitute(_))).count()<=4);
        let after=advance(&n,pending,human,&n.context).unwrap();
        let (short,_)=shortlist_support(&after,candidates_for(&after,human,false).unwrap());
        assert!(!short.iter().any(|d|matches!(d,Decision::Substitute(_))));
    }
    #[test]
    fn three_basic_goalkeeper_moves_keep_their_xp_after_the_native_ai_reply() {
        let i:crate::native_ai_forecast::tests::Input=serde_json::from_str(include_str!("../../tests/fixtures/keeper-automatic-return.json")).unwrap();
        let mut n=Node{scene:i.scene.clone(),snapshot:i.draw_snapshot,context:i.contact_context,owner:Some(i.scene.ball),steps:vec![],score:0.,stop:None,complete:false};
        n.context.restarts[0].turns_remaining=3.;
        let roster=n.context.restarts[0].roster.as_mut().unwrap();let identity=roster.active.iter_mut().find(|m|m.field_id==1).unwrap();let index=identity.manage_id as usize;
        identity.runtime.as_mut().unwrap().values.put("class_star",crate::roster::Value::Number(0.)).unwrap();
        roster.players[index].put("class_star",crate::roster::Value::Number(0.)).unwrap();
        let baseline=n.context.clone();let original=serde_json::to_value((&n.scene,&n.context,&n.snapshot)).unwrap();
        for target in [[1,2],[0,3],[1,4]] {let mut scene=n.scene.clone();scene.actor=1;scene.action="move".into();scene.target=target;scene.receiver=None;n=advance(&n,Decision::Play(scene),0,&baseline).unwrap();}
        assert!(n.complete);let earned=n.steps.iter().map(|s|s.positional_xp_gain).sum::<f64>();assert!(earned>0.);
        assert_eq!(valuation::positional_xp_gain(&n.context,&baseline,0),earned);
        {let assessed=reply::assess_native(&n,&baseline,0,Priority::Balanced,&i.native_ai_snapshot).unwrap();assert!(assessed.native_ai.available,"{}",assessed.native_ai.reason);assert!(assessed.positional_xp_gain>=earned,"human move XP must survive any reply/reload");}
        // Replaying the same line starts from an unchanged captured baseline.
        assert_eq!(serde_json::to_value(&baseline).unwrap(),original[1]);
    }
    #[test]
    fn keeper_move_and_return_in_same_action_is_reported() {
        // Reconstructed human sequence, independently checked against native
        // ordinary-turn return rules; not an observed pre-action capture.
        let i: crate::native_ai_forecast::tests::Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/keeper-automatic-return.json")).unwrap();
        let mut scene = i.scene;
        scene.actor = 1; scene.action = "move".into(); scene.target = [1,2];
        let n = Node { scene: scene.clone(), snapshot: i.draw_snapshot,
            context: i.contact_context, owner: Some(scene.ball), steps: vec![],
            score: 0., stop: None, complete: false };
        let after = advance(&n, Decision::Play(scene),0,&n.context).unwrap();
        assert!(after.steps[0].automatic_moves.iter().any(|m|
            m.player == 1 && m.from == [1,2] && m.to == [0,3]));
        assert_eq!(point(after.scene.players.iter().find(|p|p.id==1).unwrap()),[0,3]);
    }
    #[test]
    fn live_loose_ball_import_does_not_create_possession_until_collected() {
        let c=capture(include_str!("../../tests/fixtures/loose-ball-search.json"));
        assert_eq!(owner(&c.scene,&c.context).unwrap(),None);
        assert_eq!(c.context.ball_position,[10,0]);
        assert_eq!(c.scene.action,"move");
        let mut invalid_pass=c.scene.clone();invalid_pass.action="pass".into();
        assert!(crate::movement::validate_context(&invalid_pass,&c.context).unwrap_err().contains("ball is loose"));
        let original=serde_json::to_value((&c.scene,&c.snapshot,&c.context)).unwrap();
        let n=Node {scene:c.scene.clone(),snapshot:c.snapshot.clone(),context:c.context.clone(),
            owner:None,steps:vec![],score:0.,stop:None,complete:false};
        let collect=play_candidates(&n,1).into_iter().find(|s|s.action=="move"&&s.actor==107&&s.target==[10,0]).unwrap();
        let next=advance(&n,Decision::Play(collect),1,&c.context).unwrap();
        assert_eq!(next.owner,Some(107));
        assert_eq!(next.steps[0].outcome,"Loose ball collected");
        assert_eq!(owner(&next.scene,&next.context).unwrap(),Some(107));
        assert_eq!(serde_json::to_value((&c.scene,&c.snapshot,&c.context)).unwrap(),original);
    }
    #[test]
    fn live_indirect_free_kick_after_substitution_accepts_the_opening_pass() {
        let c=capture(include_str!("../../tests/fixtures/indirect-free-kick-search.json"));
        assert!(c.context.restarts[1].free_kick);
        assert_eq!(c.context.restarts[1].turns_remaining,3.);
        assert!(!c.context.restarts[1].roster.as_ref().unwrap().changed.is_empty());
        let before=serde_json::to_value((&c.scene,&c.snapshot,&c.context)).unwrap();
        let n=Node {scene:c.scene.clone(),snapshot:c.snapshot.clone(),context:c.context.clone(),
            owner:Some(c.scene.ball),steps:vec![],score:0.,stop:None,complete:false};
        let pass=play_candidates(&n,1).into_iter().find(|s|s.action=="pass").unwrap();
        assert_eq!(pass.actor,c.scene.ball);
        let next=advance(&n,Decision::Play(pass),1,&c.context).unwrap();
        assert_eq!(next.steps.len(),1);
        assert!(!next.context.restarts[1].free_kick);
        assert_eq!(serde_json::to_value((&c.scene,&c.snapshot,&c.context)).unwrap(),before);
    }
    #[test]
    fn defensive_reply_risk_precedes_training_utility_and_unknown_is_not_safe() {
        let c = capture(include_str!(
            "../../tests/fixtures/keeper-reply-search.json"
        ));
        let root = c.context.clone();
        let n = Node {
            scene: c.scene,
            context: c.context,
            snapshot: c.snapshot,
            owner: Some(108),
            steps: vec![],
            score: 0.,
            stop: Some("Opponent turn"),
            complete: true,
        };
        let report = |p, upper| Reply {
            human_injury_cost:0.,
            native_ai: reply::NativeAiCoverage::unavailable(),
            ending: None,
            native_goal_delta: None,
            valuation: Breakdown::default(),
            possession_probability: 0.,
            opponent_goal_probability: p,
            opponent_goal_probability_upper_bound: upper,
            scoring_example: vec![],
            completed_probability: 1. - (upper - p),
            replays: 0,
            policy_samples: 0,
            example: vec![],
            example_probability: 0.,
            warnings: vec![],
            positional_xp_gain: 0.,
            substitution_applied_probability: 0.,
        };
        let make = |utility, p, upper| {
            (
                n.clone(),
                Breakdown {
                    positional_xp: utility,
                    ..Default::default()
                },
                Some(report(p, upper)),
            )
        };
        let mut ranked = vec![make(800., 0.8, 0.8), make(10., 0., 0.), make(900., 0., 0.6)];
        sort_ranked(&mut ranked, &root, 1);
        assert_eq!(ranked[0].1.total(), 10.);
        assert_eq!(ranked[1].1.total(), 900.);
        let mut goal = make(1200., 0.3, 0.3);
        goal.0.context.restarts[1].roster.as_mut().unwrap().score += 1.;
        ranked.push(goal);
        sort_ranked(&mut ranked, &root, 1);
        assert_eq!(ranked[0].1.total(), 1200.);
        // A scoring line with a severe career cost does not automatically win.
        ranked[0].1.positional_xp = -2000.;
        sort_ranked(&mut ranked, &root, 1);
        assert_eq!(ranked[0].1.total(), 10.);
        let mut injured=make(-1500.,0.,0.);injured.2.as_mut().unwrap().human_injury_cost=1800.;
        let concede=make(-1000.,1.,1.);
        let mut health=vec![injured,concede];sort_ranked(&mut health,&root,1);
        assert_eq!(health[0].1.total(),-1000.,"A known long injury is worse than a goal against");
    }
    #[test]
    fn goalkeeper_catch_clears_attackers_in_native_order_and_preserves_future_positions() {
        let c = capture(include_str!(
            "../../tests/fixtures/keeper-reply-search.json"
        ));
        let mut n = Node {
            scene: c.scene,
            context: c.context,
            snapshot: c.snapshot,
            owner: Some(108),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        for (id, at) in [
            (108, [3, 3]),
            (3, [4, 0]),
            (5, [4, 6]),
            (102, [2, 2]),
            (103, [2, 4]),
            (104, [2, 1]),
            (4, [3, 6]),
            (2, [3, 0]),
            (110, [1, 2]),
            (111, [1, 4]),
        ] {
            let p = n.scene.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            n.context.players.get_mut(&id).unwrap().position = at;
        }
        n.context.synchronize_roster(&n.scene).unwrap();
        n.context.ball_position = [3, 3];
        n.context.ball_hand = false;
        n.context.ball_head = false;
        n.context.restarts[0].ball_slot = -1;
        n.context.restarts[0].turns_remaining = 0.;
        n.context.restarts[1].ball_slot = 7;
        n.context.restarts[1].turns_remaining = 3.;
        n.context.restarts[1].first_move = false;
        n.context.game.tutorial_foul = -1;
        n.scene.actor = 108;
        n.scene.ball = 108;
        n.scene.action = "precision".into();
        n.scene.target = [0, 3];
        n.snapshot.balanced = false;
        n.snapshot.low_random = 0;
        n.snapshot.generator.cursor = 0;
        n.snapshot.generator.words.fill(0);
        n.snapshot.generator.words[1] = u32::MAX;
        let original = serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap();
        let saved = advance(&n, Decision::Play(n.scene.clone()), 1, &n.context).unwrap();
        assert_eq!(saved.owner, Some(1));
        assert!(saved.complete);
        assert!(saved.context.ball_hand);
        assert_eq!(saved.context.restarts[0].turns_remaining, 3.);
        assert_eq!(saved.context.players[&110].position, [2, 3]);
        assert_eq!(saved.context.players[&111].position, [2, 5]);
        for id in [110, 111] {
            let p = saved.scene.players.iter().find(|p| p.id == id).unwrap();
            assert!(p.x >= 2, "attacker must leave the keeper area");
            assert_eq!(saved.context.players[&id].position, point(p));
            assert!(saved.steps[0]
                .automatic_moves
                .iter()
                .any(|m| m.player == id && m.to == point(p)));
        }
        let mut reversed = n.clone();
        reversed.scene.players.reverse();
        let other = advance(
            &reversed,
            Decision::Play(reversed.scene.clone()),
            1,
            &reversed.context,
        )
        .unwrap();
        for id in [110, 111] {
            assert_eq!(
                saved.context.players[&id].position, other.context.players[&id].position,
                "clearance uses native roster order, not UI scene order"
            );
        }
        assert_eq!(
            serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap(),
            original
        );
    }
    #[test]
    fn tackle_preserves_injury_and_red_details_and_disqualifies_the_line() {
        let c = capture(include_str!(
            "../../tests/fixtures/kickoff-scoring-search.json"
        ));
        let mut n = Node {
            scene: c.scene,
            context: c.context,
            snapshot: c.snapshot,
            owner: Some(107),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        n.scene.players.iter_mut().find(|p| p.id == 8).unwrap().y = 0;
        n.context.players.get_mut(&8).unwrap().position = [5, 0];
        n.scene.actor = 9;
        n.scene.ball = 107;
        n.scene.action = "tackle".into();
        n.scene.target = [6, 2];
        n.scene.players.iter_mut().find(|p| p.id == 9).unwrap().x = 5;
        n.scene.players.iter_mut().find(|p| p.id == 9).unwrap().y = 2;
        n.context.players.get_mut(&9).unwrap().position = [5, 2];
        n.context.ball_position = [6, 2];
        n.context.restarts[0].ball_slot = -1;
        n.context.restarts[0].first_move = false;
        n.context.restarts[0].turns_remaining = 1.;
        n.context.restarts[1].ball_slot = 6;
        n.context.game.ball_team_turn = 1;
        n.context.game.force_foul = true;
        n.context.game.force_injury = true;
        n.context.game.force_card = 2;
        n.context.game.tutorial_foul = 0;
        n.context.synchronize_roster(&n.scene).unwrap();
        n.snapshot.balanced = false;
        n.snapshot.low_random = 0;
        n.snapshot.generator.words.fill(0);
        n.snapshot.generator.cursor = 0;
        n.snapshot.generator.words[1] = u32::MAX;
        let baseline = n.context.clone();
        let before = serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap();
        let child = advance(&n, Decision::Play(n.scene.clone()), 0, &baseline).unwrap();
        let event = child.steps[0]
            .contacts
            .first()
            .expect("Foul consequences must survive into recommendation steps");
        assert_eq!(event.offender, 9);
        assert_eq!(event.victim, 107);
        assert!(event.resolution.injured);
        assert!(event.resolution.injury_duration.is_some());
        assert_eq!(event.resolution.card, 2);
        assert!(valuation::new_red_card(&child.context, &baseline, 0));
        let costs = valuation::breakdown_for(&child, &baseline, 0, Priority::Balanced);
        assert!(costs.cards < -500.);
        assert!(costs.injuries > 0.);
        for priority in [
            Priority::Balanced,
            Priority::PositionalXp,
            Priority::Energy,
            Priority::Win,
        ] {
            let result = evaluate_inner(
                &n.scene,
                &n.snapshot,
                &n.context,
                Options {
                    priority,
                    replay_budget: 64,
                    ..Default::default()
                },
                false,
            )
            .unwrap();
            assert!(result.red_card_exclusions > 0);
            assert!(
                !result.lines.is_empty(),
                "End turn remains a safe alternative"
            );
            assert!(result.lines.iter().all(|l| !l.steps.iter().any(|s| s
                .contacts
                .iter()
                .any(|c| c.resolution.card == 2 && c.offender < 100))));
        }
        assert_eq!(
            serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap(),
            before
        );
    }
    #[test]
    fn immediate_goals_precede_swaps_even_with_a_two_replay_budget() {
        let c = capture(include_str!(
            "../../tests/fixtures/one-ap-scoring-search.json"
        ));
        let before = serde_json::to_value((&c.scene, &c.context, &c.snapshot)).unwrap();
        let r = evaluate_inner(
            &c.scene,
            &c.snapshot,
            &c.context,
            Options {
                replay_budget: 2,
                ..Default::default()
            },
            false,
        )
        .unwrap();
        assert_eq!(r.tactical_replays, 2);
        assert_eq!(r.positioning_replays, 0);
        assert_eq!(r.rejected_replays, 0);
        assert_eq!(r.lines[0].goals, [1., 0.]);
        assert!(r.lines[0].complete);
        assert_eq!(r.lines[0].steps.len(), 1);
        assert!(matches!(
            r.lines[0].steps[0].action.as_str(),
            "precision" | "power"
        ));
        assert_eq!(
            serde_json::to_value((&c.scene, &c.context, &c.snapshot)).unwrap(),
            before
        );
    }
    #[test]
    fn win_goal_ties_preserve_resources_without_spurious_manager_review() {
        let checkpoint:crate::match_checkpoint::Checkpoint=serde_json::from_str(include_str!(
            "../../tests/fixtures/win-goal-preferences-checkpoint.json")).unwrap();
        let state=checkpoint.restore().unwrap();
        let before=crate::match_checkpoint::state_digest(&state).unwrap();
        let human=state.draw_snapshot.human.iter().position(|v|*v).unwrap() as u8;
        let actor=owner(&state.scene,&state.contact_context).unwrap().unwrap();
        let root=Node{scene:state.scene.clone(),snapshot:state.draw_snapshot.clone(),context:state.contact_context.clone(),
            owner:Some(actor),steps:vec![],score:0.,stop:None,complete:false};
        let shot=|action:&str|{
            let mut scene=root.scene.clone();scene.actor=actor;scene.action=action.into();
            scene.target=[if human==0 {11}else{0},3];scene.receiver=None;
            advance(&root,Decision::Play(scene),human,&root.context).unwrap()
        };
        let precision=shot("precision");let power=shot("power");let objectives=crate::simulation::Objectives::default();
        for goal in [&precision,&power] {assert_eq!(scores(&goal.context)[human as usize],scores(&root.context)[human as usize]+1.);}
        let value=|n:&Node,p|simulation_score(n,&root.context,human,p,&objectives);
        for goal in [&precision,&power] {
            let (win,balanced)=simulation_goal_scores(goal,&root.context,human,&objectives);
            assert_eq!(win.to_bits(),value(goal,Priority::Win).to_bits());
            assert_eq!(balanced.to_bits(),value(goal,Priority::Balanced).to_bits());
        }
        assert_eq!(value(&precision,Priority::Win),value(&power,Priority::Win));
        assert!(value(&power,Priority::Balanced)>value(&precision,Priority::Balanced));
        let evidence=crate::manager_change_opportunity::Scope::enter();
        let (_,_,after,step,cost)=simulation_decision(&state.scene,&state.draw_snapshot,&state.contact_context,
            &Options{beam_width:2,max_actions:3,replay_budget:72,results:1,priority:Priority::Win,..Default::default()},
            &objectives,true,crate::simulation_manager::Policy::Tactical).unwrap();
        assert_eq!(step.action,"power");assert_eq!(step.actor,Some(actor));
        assert_eq!(scores(&after)[human as usize],scores(&root.context)[human as usize]+1.);
        assert!(cost<=72);assert!(!evidence.seen(),"An ordinary shot-method tie must not request a substitution-policy comparison");
        assert_eq!(crate::match_checkpoint::state_digest(&state).unwrap(),before);
    }
    #[test]
    fn kickoff_discovers_a_legal_scoring_sequence_at_the_default_budget() {
        let c = capture(include_str!(
            "../../tests/fixtures/kickoff-scoring-search.json"
        ));
        let r =
            evaluate_inner(&c.scene, &c.snapshot, &c.context, Options::default(), false).unwrap();
        assert_eq!(r.lines[0].goals, [1., 0.]);
        assert!(r.lines[0].complete);
        assert_eq!(r.lines[0].steps[0].actor, Some(c.scene.ball));
        assert_eq!(r.positioning_replays, 0);
        assert!(r.replays <= 1500);
        assert_eq!(r.rejected_replays, 0);
        assert!(!r.lines[0]
            .steps
            .iter()
            .any(|s| s.action == "swap" || s.action == "move"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn restart_fixture(kind: &str) -> (Scene, Captured, Snapshot) {
        let (mut s, mut c) = crate::restart_decisions::tests::fixture();
        for r in &mut c.restarts {
            r.corner_cover = Some(vec![]);
        }
        if kind == "corner" {
            crate::arrangements::begin_phase(&mut s, &mut c, "corner", 0, [11, 0]).unwrap();
        }
        let mut r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        r.human = [true, false];
        (s, c, r)
    }
    fn replay_restart_line(
        s: &Scene,
        c: &Captured,
        r: &Snapshot,
        line: &Line,
        human: u8,
    ) -> Captured {
        let (mut scene, mut context) = (s.clone(), c.clone());
        let energies = |s: &Scene| {
            s.players
                .iter()
                .map(|p| (p.id, p.energy))
                .collect::<Vec<_>>()
        };
        for step in &line.steps {
            assert!(step
                .actor
                .is_none_or(|id| scene.players.iter().any(|p| p.id == id && p.team == human)));
            assert!(step.draws.is_empty());
            assert_eq!(
                context
                    .restarts
                    .iter()
                    .find_map(|r| r.phase.as_ref())
                    .unwrap()
                    .active_team,
                human
            );
            let before = energies(&scene);
            let next = crate::restart_decisions::preview(
                &scene,
                &context,
                step.restart_choice.as_ref().unwrap(),
            )
            .unwrap();
            assert_eq!(next.contact_context.game.duration, c.game.duration);
            assert_eq!(
                serde_json::to_value(&next.contact_context.campaign_generator).unwrap(),
                serde_json::to_value(&c.campaign_generator).unwrap()
            );
            assert_eq!(energies(&next.scene), before);
            scene = next.scene;
            context = next.contact_context;
            assert_eq!(
                step.points_remaining,
                context.restarts[human as usize].turns_remaining
            );
        }
        // Search uses no match draws for these steps; its source snapshot is
        // checked separately for byte-identical preservation by each caller.
        assert_eq!(r.history.len(), 20);
        context
    }
    #[test]
    fn attacking_setups_choose_taker_and_placements_then_stop_before_opponent_setup() {
        for kind in ["throw_in", "corner"] {
            let (s, c, r) = restart_fixture(kind);
            let original = serde_json::to_value((&s, &c, &r)).unwrap();
            let result = evaluate(
                &s,
                &r,
                &c,
                Options {
                    beam_width: 6,
                    replay_budget: 1200,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(result.initial_phase.as_deref(), Some(kind));
            assert!(!result.lines.is_empty());
            for line in &result.lines {
                assert!(line.complete);
                assert_eq!(line.stop, "Opponent restart decision");
                assert_eq!(line.steps[0].action, "restart_taker");
                let end = replay_restart_line(&s, &c, &r, line, 0);
                assert_eq!(end.restarts[0].phase.as_ref().unwrap().active_team, 1);
                assert!(!end.restarts[0].corner && !end.restarts[0].throw_in);
            }
            if kind == "throw_in" {
                let ranks = |id| {
                    s.players
                        .iter()
                        .find(|p| p.id == id)
                        .unwrap()
                        .abilities
                        .get("skill_throw_in")
                        .copied()
                        .unwrap_or(0)
                };
                let best = crate::restart_decisions::choices(&s, &c)
                    .unwrap()
                    .iter()
                    .filter_map(|c| match c {
                        crate::restart_decisions::Choice::Place { player, .. } => {
                            Some(ranks(*player))
                        }
                        _ => None,
                    })
                    .max()
                    .unwrap();
                assert_eq!(
                    ranks(result.lines[0].steps[0].actor.unwrap()),
                    best,
                    "prefer the available Long Throw ability, independent of field-slot reorder"
                );
            }
            assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
        }
    }
    #[test]
    fn defensive_corner_setup_includes_marking_and_stops_before_the_opponent_kicks() {
        use crate::restart_decisions::{preview, Choice};
        let (s, c, mut r) = restart_fixture("corner");
        let a = preview(
            &s,
            &c,
            &Choice::Place {
                player: 3,
                position: [11, 0],
            },
        )
        .unwrap();
        let a = preview(
            &a.scene,
            &a.contact_context,
            &Choice::Place {
                player: 2,
                position: [10, 3],
            },
        )
        .unwrap();
        let a = preview(&a.scene, &a.contact_context, &Choice::Skip).unwrap();
        r.human = [false, true];
        let original = serde_json::to_value((&a.scene, &a.contact_context, &r)).unwrap();
        let result = evaluate(
            &a.scene,
            &r,
            &a.contact_context,
            Options {
                beam_width: 6,
                replay_budget: 1200,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.human_team, 1);
        assert!(!result.lines.is_empty());
        assert!(result.lines[0]
            .steps
            .iter()
            .any(|s| matches!(s.restart_choice, Some(Choice::Cover { .. }))));
        for line in &result.lines {
            assert!(line.complete);
            assert_eq!(line.stop, "Opponent turn");
            let end = replay_restart_line(&a.scene, &a.contact_context, &r, line, 1);
            assert!(end.restarts.iter().all(|r| r.phase.is_none()));
            assert!(end.restarts[0].corner);
            assert_eq!(end.restarts[0].turns_remaining, 2.);
        }
        assert_eq!(
            serde_json::to_value((&a.scene, &a.contact_context, &r)).unwrap(),
            original
        );
    }
    #[test]
    fn restart_limit_preserves_partial_label_and_unsupported_setups_are_explicit() {
        let (s, mut c, r) = restart_fixture("throw_in");
        let result = evaluate(
            &s,
            &r,
            &c,
            Options {
                max_actions: 1,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(result
            .lines
            .iter()
            .all(|l| !l.complete && l.stop == "Search decision limit reached"));
        c.restarts[0].phase.as_mut().unwrap().kind = "penalty".into();
        c.restarts[0].phase.as_mut().unwrap().penalty = Some(crate::arrangements::Penalty {
            taker: 2,
            keeper: 101,
            kick_position: [10, 3],
            keeper_position: [11, 3],
            continue_mode: false,
            fw_select: None,
            gk_select: None,
        });
        c.restarts[0].turns_remaining = 1.;
        c.restarts[1].turns_remaining = 0.;
        let aims = evaluate(&s, &r, &c, Options::default()).unwrap();
        assert!(aims.lines.iter().all(|l| l.complete
            && l.stop == "Opponent restart decision"
            && l.steps.len() == 1
            && l.steps[0].action == "penalty_aim"));
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .continue_mode = true;
        assert!(evaluate(&s, &r, &c, Options::default())
            .err()
            .unwrap()
            .contains("not yet modeled"));
    }
    #[test]
    fn contextual_carrier_gates_are_filtered_before_spending_search_replays() {
        for mirror in [false, true] {
            let (mut s, mut c, r) = fixture();
            s.ball = 1;
            if mirror {
                for p in &mut s.players {
                    p.team = 1 - p.team;
                    p.x = 11 - p.x;
                    p.y = 6 - p.y;
                }
                for p in c.players.values_mut() {
                    p.team = 1 - p.team;
                }
                c.restarts.swap(0, 1);
            }
            let team = u8::from(mirror);
            c.ball_head = false;
            c.ball_hand = false;
            c.restarts[team as usize].ball_slot = 0;
            c.restarts[(1 - team) as usize].ball_slot = -1;
            let n = Node {
                scene: s,
                context: c,
                snapshot: r,
                owner: Some(1),
                steps: vec![],
                score: 0.,
                stop: None,
                complete: false,
            };
            let baseline = play_candidates(&n, team);
            assert!(baseline.iter().any(|s| s.action == "hold"));
            assert!(baseline.iter().any(|s| s.action == "dribble"));
            for gate in ["aerial", "opening", "corner", "free_kick", "pressing"] {
                let mut c = n.context.clone();
                match gate {
                    "aerial" => c.ball_head = true,
                    "opening" => c.restarts[team as usize].first_move = true,
                    "corner" => c.restarts[team as usize].corner = true,
                    "free_kick" => c.restarts[team as usize].free_kick = true,
                    _ => {
                        let p = c.players.get_mut(&1).unwrap();
                        p.movement_blocked = true;
                        p.native_patches
                            .as_mut()
                            .unwrap()
                            .push(crate::match_attributes::Patch {
                                id: "pressing_target".into(),
                                modeled: true,
                                ..Default::default()
                            });
                    }
                }
                // Every previously offered hold/dribble must be rejected by
                // the same preflight used in the actual forecast.
                for s in baseline
                    .iter()
                    .filter(|s| matches!(s.action.as_str(), "hold" | "dribble"))
                {
                    assert!(
                        crate::movement::target_restriction(s, &c).is_some(),
                        "{gate}"
                    );
                }
                let gated = Node {
                    context: c,
                    scene: n.scene.clone(),
                    snapshot: n.snapshot.clone(),
                    owner: n.owner,
                    steps: vec![],
                    score: 0.,
                    stop: None,
                    complete: false,
                };
                let offers = play_candidates(&gated, team);
                assert!(
                    !offers
                        .iter()
                        .any(|s| matches!(s.action.as_str(), "hold" | "dribble")),
                    "{gate}"
                );
                assert!(
                    !offers.is_empty(),
                    "{gate} must not suppress unrelated choices"
                );
            }
        }
    }
    #[test]
    fn special_play_candidates_keep_legal_variants_and_filter_captured_restrictions() {
        for action in [
            "olympic", "cannon", "cross", "feint", "nutmeg", "breakin", "flankrun",
        ] {
            let (mut s, mut c, r) = fixture();
            s.ball = 1;
            c.ball_head = false;
            c.ball_hand = false;
            c.restarts[0].ball_slot = 0;
            c.restarts[1].ball_slot = -1;
            for ability in [
                "skill_corner_maple",
                "skill_cannon_kick",
                "skill_avoid_trick",
                "skill_kick_forward",
            ] {
                s.players[0].abilities.insert(ability.into(), 3);
            }
            let (from, target) = match action {
                "olympic" => {
                    c.restarts[0].corner = true;
                    ([11, 0], [11, 3])
                }
                "cannon" => ([8, 3], [11, 3]),
                "cross" => ([9, 0], [10, 5]),
                "breakin" => {
                    s.players[0].class = "RF".into();
                    ([10, 6], [10, 4])
                }
                "flankrun" => {
                    s.players[1].x = 6;
                    s.players[1].y = 2;
                    ([4, 1], [8, 1])
                }
                "nutmeg" => {
                    s.players[1].y = 0;
                    ([4, 0], [6, 0])
                }
                _ => ([4, 0], [5, 1]),
            };
            s.players[0].x = from[0];
            s.players[0].y = from[1];
            if action == "cross" {
                let mut header = s.players[0].clone();
                header.id = 2;
                header.x = 10;
                header.y = 3;
                let mut native = c.players[&1].clone();
                native.id = 2;
                native.position = [10, 3];
                s.players.push(header);
                c.players.insert(2, native);
            }
            c.ball_position = from;
            let mut n = Node {
                scene: s,
                context: c,
                snapshot: r,
                owner: Some(1),
                steps: vec![],
                score: 0.,
                stop: None,
                complete: false,
            };
            let before = serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap();
            let offers = play_candidates(&n, 0);
            assert!(
                offers
                    .iter()
                    .any(|s| s.actor == 1 && s.action == action && s.target == target),
                "missing legal {action}"
            );
            assert_eq!(
                serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap(),
                before
            );
            match action {
                "olympic" => n.context.restarts[0].corner = false,
                "cannon" => n.context.restarts[0].corner = true,
                "cross" => n.context.ball_hand = true,
                "feint" => n.context.restarts[0].first_move = true,
                "nutmeg" | "flankrun" => n.context.ball_head = true,
                "breakin" => n.context.restarts[0].free_kick = true,
                _ => unreachable!(),
            }
            assert!(
                !play_candidates(&n, 0)
                    .iter()
                    .any(|s| s.actor == 1 && s.action == action),
                "offered restricted {action}"
            );
        }
    }
    pub(super) fn fixture() -> (Scene, Captured, Snapshot) {
        let (s, mut c, mut r) = crate::turn_patches::tests::fixture();
        r.human = [true, false];
        r.balanced = false;
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        for side in 0..2 {
            let p = &s.players[side];
            let mut roster = crate::roster::tests::contact_fixture();
            roster.active.truncate(1);
            roster.players.truncate(1);
            roster.active[0].field_id = p.id;
            roster.active[0].manage_id = 0;
            roster.active[0].position = point(p);
            roster.active[0].energy = p.energy as f32;
            roster.statistics = None;
            roster.score = 0.;
            c.restarts[side].roster = Some(roster);
        }
        c.restarts[0].ball_slot = -1;
        c.restarts[1].ball_slot = 0;
        c.ball_position = [9, 6]; // Deliberately stale held-ball coordinate.
        (s, c, r)
    }
    #[test]
    fn semantic_player_targets_cover_duels_receivers_and_extended_skill_destinations() {
        let (s, c, r) = fixture();
        let n = Node {
            scene: s.clone(),
            context: c,
            snapshot: r,
            owner: Some(101),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let mut scene = s;
        scene.actor = 1;
        scene.players[0].x = 4;
        scene.players[0].y = 1;
        scene.players[1].x = 5;
        scene.players[1].y = 1;
        scene.players[1].name = "Projected opponent".into();
        for action in ["tackle", "hard_tackle", "pressing", "rollup"] {
            scene.action = action.into();
            scene.target = if action == "rollup" { [6, 1] } else { [5, 1] };
            assert_eq!(
                named_target(&n, &scene).unwrap().name,
                "Projected opponent",
                "{action}"
            );
        }
        for action in [
            "dribble", "feint", "am_feint", "throwin", "breakin", "flankrun", "nutmeg",
        ] {
            scene.action = action.into();
            scene.target = if action == "nutmeg" { [7, 1] } else { [5, 1] };
            assert_eq!(named_target(&n, &scene).unwrap().id, 101, "{action}");
        }
        scene.players[1].team = 0;
        for action in ["pass", "lofted", "longpass", "swap", "cross", "layoff"] {
            scene.action = action.into();
            scene.receiver = None;
            scene.target = [5, 1];
            assert_eq!(named_target(&n, &scene).unwrap().id, 101, "{action}");
        }
        for action in ["cross", "layoff"] {
            scene.action = action.into();
            scene.receiver = Some(101);
            scene.target = [8, 3];
            assert_eq!(
                named_target(&n, &scene).unwrap().id,
                101,
                "explicit receiver differs from delivery tile"
            );
        }
        scene.receiver = None;
        scene.target = [5, 1];
        for action in [
            "move",
            "hold",
            "precision",
            "power",
            "cannon",
            "olympic",
            "clearance",
            "header_clearance",
            "end_turn",
        ] {
            scene.action = action.into();
            assert!(
                named_target(&n, &scene).is_none(),
                "{action} is not a player-target command"
            );
        }
        scene.action = "dribble".into();
        scene.target = [6, 2];
        assert!(
            named_target(&n, &scene).is_none(),
            "empty tiles remain destinations"
        );
        scene.target = [5, 1];
        scene.players[1].wall = true;
        assert!(
            named_target(&n, &scene).is_none(),
            "wall placeholders are not footballers"
        );
        // Nutmeg's first defender is in the attacking direction for either team.
        scene.players[1].wall = false;
        scene.players[0].team = 1;
        scene.players[1].team = 0;
        scene.players[1].x = 3;
        scene.action = "nutmeg".into();
        scene.target = [1, 1];
        assert_eq!(named_target(&n, &scene).unwrap().id, 101);
    }
    #[test]
    fn replayed_tackle_names_the_projected_opponent_without_changing_execution_inputs() {
        let (s, c, r) = fixture();
        let original = serde_json::to_value((&s, &c, &r)).unwrap();
        let n = Node {
            scene: s,
            context: c.clone(),
            snapshot: r,
            owner: Some(101),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let play = play_candidates(&n, 0)
            .into_iter()
            .find(|s| s.action == "tackle")
            .unwrap();
        let opponent = play.players.iter().find(|p| p.id == 101).unwrap().clone();
        assert!(play.receiver.is_none());
        let next = advance_play(&n, play, 0, &c).unwrap();
        assert_eq!(
            next.steps[0].target_player_name.as_deref(),
            Some(opponent.name.as_str())
        );
        assert_eq!(next.steps[0].target_player_position, Some(point(&opponent)));
        assert_eq!(next.steps[0].receiver, None);
        assert_eq!(
            serde_json::to_value((&n.scene, &n.context, &n.snapshot)).unwrap(),
            original
        );
    }
    #[test]
    fn training_priority_rejects_missing_progress_rules_and_unknown_priorities() {
        let (s, c, r) = fixture();
        let e = evaluate(
            &s,
            &r,
            &c,
            Options {
                priority: Priority::PositionalXp,
                ..Default::default()
            },
        );
        assert!(e.err().unwrap().contains("positional XP rules"));
        assert!(serde_json::from_str::<Options>(r#"{"priority":"unknown"}"#).is_err());
        assert_eq!(
            serde_json::from_str::<Options>("{}").unwrap().priority,
            Priority::Balanced
        );
    }

    #[test]
    fn slide_tackle_candidates_include_both_ball_and_extended_destination() {
        let (mut s, mut c, r) = fixture();
        s.players[0].abilities.insert("skill_roll_up".into(), 1);
        c.restarts[0].turns_remaining = 2.;
        let n = Node {
            scene: s,
            snapshot: r,
            context: c,
            owner: Some(101),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let options = play_candidates(&n, 0);
        let destinations: BTreeSet<_> = options
            .iter()
            .filter(|s| s.action == "rollup")
            .map(|s| s.target)
            .collect();
        assert_eq!(destinations, BTreeSet::from([[5, 1], [6, 2]]));
        let mut edge = n;
        edge.scene.players[0].x = 9;
        edge.scene.players[0].y = 2;
        edge.scene.players[1].x = 10;
        edge.scene.players[1].y = 2;
        let targets: BTreeSet<_> = play_candidates(&edge, 0)
            .iter()
            .filter(|s| s.action == "rollup")
            .map(|s| s.target)
            .collect();
        assert_eq!(targets, BTreeSet::from([[10, 2]]));
        edge.scene.players[0].y = 3;
        edge.scene.players[1].y = 3;
        let targets: BTreeSet<_> = play_candidates(&edge, 0)
            .iter()
            .filter(|s| s.action == "rollup")
            .map(|s| s.target)
            .collect();
        assert_eq!(targets, BTreeSet::from([[10, 3], [11, 3]]));
    }

    #[test]
    fn am_false_kick_is_enumerated_once_per_team_and_can_continue_to_other_plays() {
        let (mut s, mut c, r) = fixture();
        s.players[0].class = "AM".into();
        s.players[0].x = 7;
        s.players[0].y = 3;
        s.players[1].x = 9;
        s.players[1].y = 3;
        s.ball = 1;
        c.restarts[0].ball_slot = 0;
        c.restarts[1].ball_slot = -1;
        c.restarts[0].turns_remaining = 2.;
        c.restarts[0].trick_used = Some(0);
        c.ball_position = [7, 3];
        let n = Node {
            scene: s,
            snapshot: r,
            context: c.clone(),
            owner: Some(1),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let choice = play_candidates(&n, 0)
            .into_iter()
            .find(|s| s.action == "am_feint")
            .unwrap();
        let next = advance_play(&n, choice, 0, &c).unwrap();
        assert_eq!(next.context.restarts[0].turns_remaining, 2.);
        assert_eq!(point(&next.scene.players[1]), [8, 3]);
        let choices = play_candidates(&next, 0);
        assert!(!choices.iter().any(|s| s.action == "am_feint"));
        assert!(choices.iter().any(|s| s.action == "precision"));
    }
    #[test]
    fn header_clearances_are_enumerated_only_in_aerial_possession_and_replay_into_space() {
        let (mut s, mut c, r) = fixture();
        s.ball = 1;
        c.restarts[0].ball_slot = 0;
        c.restarts[1].ball_slot = -1;
        c.restarts[0].turns_remaining = 2.;
        c.ball_position = point(&s.players[0]);
        let mut n = Node {
            scene: s,
            snapshot: r,
            context: c.clone(),
            owner: Some(1),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        assert!(!play_candidates(&n, 0)
            .iter()
            .any(|s| s.action == "header_clearance"));
        n.context.ball_head = true;
        let candidate = play_candidates(&n, 0)
            .into_iter()
            .find(|s| s.action == "header_clearance")
            .unwrap();
        let next = advance_play(&n, candidate, 0, &c).unwrap();
        assert_eq!(next.steps[0].action, "header_clearance");
        assert!(!next.context.ball_head);
        assert_eq!(next.context.restarts[0].turns_remaining, 1.);
        assert!(next.owner.is_none());
    }
    #[test]
    fn ground_clearance_candidates_use_exact_native_range_and_only_exist_without_a_pass() {
        let (mut s, mut c, r) = fixture();
        s.ball = 1;
        c.restarts[0].ball_slot = 0;
        c.restarts[1].ball_slot = -1;
        let mut n = Node {
            scene: s,
            snapshot: r,
            context: c,
            owner: Some(1),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let choices = play_candidates(&n, 0);
        let clearances: Vec<_> = choices.iter().filter(|s| s.action == "clearance").collect();
        assert!(!clearances.is_empty());
        for choice in clearances {
            let a = &n.scene.players[0];
            assert_eq!(
                (a.x - choice.target[0])
                    .abs()
                    .max((a.y - choice.target[1]).abs()),
                3
            );
        }
        let mut mate = n.scene.players[0].clone();
        mate.id = 2;
        mate.x += 1;
        let mut native = n.context.players[&1].clone();
        native.id = 2;
        n.context.players.insert(2, native);
        n.scene.players.push(mate);
        assert!(!play_candidates(&n, 0)
            .iter()
            .any(|s| s.action == "clearance"));
    }
    #[test]
    fn aggressive_tackle_is_enumerated_only_with_the_captured_sporting_anger_bonus() {
        let (s, c, r) = fixture();
        let mut n = Node {
            scene: s,
            snapshot: r,
            context: c,
            owner: Some(101),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        assert!(!play_candidates(&n, 0)
            .iter()
            .any(|s| s.action == "hard_tackle"));
        n.context.players.get_mut(&1).unwrap().luck_bonus = 1;
        assert!(play_candidates(&n, 0)
            .iter()
            .any(|s| s.action == "hard_tackle"));
    }
    #[test]
    fn support_choices_are_enumerated_and_can_finish_after_player_availability_is_spent() {
        let (mut s, mut c, r) = fixture();
        s.players[0].class = "M".into();
        c.restarts[0].turns_remaining = 2.;
        let root = c.clone();
        let n = Node {
            scene: s.clone(),
            snapshot: r.clone(),
            context: c.clone(),
            owner: Some(101),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let offers = play_candidates(&n, 0);
        assert!(offers.iter().any(|s| s.action == "pressing"));
        assert_eq!(offers.iter().filter(|s| s.action == "end_turn").count(), 1);
        let pressed = advance_play(
            &n,
            offers.into_iter().find(|s| s.action == "pressing").unwrap(),
            0,
            &root,
        )
        .unwrap();
        let next = play_candidates(&pressed, 0);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].action, "end_turn");
        let end = advance_play(&pressed, next[0].clone(), 0, &root).unwrap();
        assert!(end.complete);
        assert_eq!(end.stop, Some("Opponent turn"));
        assert_eq!(
            end.steps
                .iter()
                .map(|s| s.action.as_str())
                .collect::<Vec<_>>(),
            vec!["pressing", "end_turn"]
        );
        s.ball = 1;
        c.restarts[0].ball_slot = 0;
        c.restarts[1].ball_slot = -1;
        c.ball_position = point(&s.players[0]);
        let n = Node {
            scene: s.clone(),
            snapshot: r,
            context: c.clone(),
            owner: Some(1),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let hold = play_candidates(&n, 0)
            .into_iter()
            .find(|s| s.action == "hold")
            .unwrap();
        let held = advance_play(&n, hold, 0, &c).unwrap();
        assert_eq!(held.owner, Some(1));
        let end = play_candidates(&held, 0)
            .into_iter()
            .find(|s| s.action == "end_turn")
            .unwrap();
        assert!(advance_play(&held, end, 0, &c).unwrap().complete);
        let mut n = n;
        let mut mate = s.players[0].clone();
        mate.id = 2;
        mate.y += 1;
        let mut native = c.players[&1].clone();
        native.id = 2;
        native.position = point(&mate);
        n.context.players.insert(2, native);
        n.scene.players.push(mate);
        assert!(play_candidates(&n, 0)
            .iter()
            .any(|s| s.action == "swap" && s.actor == 1));
    }

    #[test]
    fn possession_does_not_end_the_human_turn() {
        let (_, mut c, _) = crate::turn_patches::tests::fixture();
        c.game.ball_team_turn = 1;
        c.restarts[0].ball_slot = -1;
        c.restarts[1].ball_slot = 0;
        assert!(stop(&c, 0).is_none());
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 3.;
        assert_eq!(stop(&c, 0), Some(("Opponent turn", true)));
    }
    #[test]
    fn one_point_search_finishes_without_opponent_actions_or_input_mutation() {
        let (s, c, r) = fixture();
        let before = serde_json::to_value((&s, &c, &r)).unwrap();
        let e = evaluate(
            &s,
            &r,
            &c,
            Options {
                replay_budget: 500,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!e.lines.is_empty());
        assert!(
            e.lines.iter().all(|l| l.complete
                && !l.steps.is_empty()
                && l.steps.iter().all(|s| s.actor == Some(1))),
            "Human-only completion contract: {}",
            serde_json::to_string(&e.lines).unwrap()
        );
        assert!(e.lines.iter().all(|l| l.stop == "Opponent turn"));
        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
    }
    #[test]
    fn exhausted_budget_does_not_claim_an_unfinished_turn_is_complete() {
        let n = simplify::tests::fixture();
        let (s, mut c, r) = (n.scene, n.context, n.snapshot);
        c.restarts[0].turns_remaining = 3.;
        c.restarts[0].first_move = true; // Native End Turn is unavailable here.
        let e = evaluate(
            &s,
            &r,
            &c,
            Options {
                replay_budget: 1,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(e.budget_exhausted);
        assert!(e.lines.iter().all(|l| !l.complete));
        assert_eq!(e.replays, 1);
    }
    #[test]
    fn layoff_candidates_include_each_explicit_receiver_and_empty_destination() {
        let (mut s, mut c, r) = fixture();
        s.ball = 1;
        s.players[0]
            .abilities
            .insert("skill_pass_forward".into(), 1);
        let mut receiver = s.players[0].clone();
        receiver.id = 2;
        receiver.x = 3;
        s.players.push(receiver);
        let mut native = c.players[&1].clone();
        native.id = 2;
        c.players.insert(2, native);
        let node = Node {
            scene: s,
            snapshot: r,
            context: c,
            owner: Some(1),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let choices = play_candidates(&node, 0);
        let layoff: Vec<_> = choices.iter().filter(|s| s.action == "layoff").collect();
        assert!(!layoff.is_empty());
        assert!(layoff.iter().all(|s| s.receiver == Some(2)));
        assert!(layoff.iter().any(|s| s.target == [2, 1]));
        let mut blocked = node;
        blocked.context.walls[1] = vec![[2, 1]];
        let choices = play_candidates(&blocked, 0);
        let passes: Vec<_> = choices.iter().filter(|s| s.action == "layoff").collect();
        assert!(!passes.is_empty());
        assert!(passes.iter().all(|s| s.target != [2, 1]));
        assert_eq!(
            passes
                .iter()
                .map(|s| (s.receiver, s.target))
                .collect::<Vec<_>>(),
            layoff
                .iter()
                .filter(|s| s.target != [2, 1])
                .map(|s| (s.receiver, s.target))
                .collect::<Vec<_>>()
        );
    }
    #[test]
    fn pending_substitutions_are_search_choices_with_unchanged_field_points_and_rng() {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        c.manual_changes_allowed = Some(true);
        c.ball_hand = false;
        c.ball_head = false;
        let mut snapshot: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.human = [true, false];
        let original = serde_json::to_value((&s, &c, &snapshot)).unwrap();
        let root = c.clone();
        let n = Node {
            scene: s.clone(),
            snapshot: snapshot.clone(),
            context: c.clone(),
            owner: Some(2),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let expected = crate::substitution_decisions::choices(&c, 0).unwrap();
        let decisions = candidates(&n, 0).unwrap();
        let offered: Vec<_> = decisions
            .iter()
            .filter_map(|d| {
                if let Decision::Substitute(c) = d {
                    Some(c.clone())
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(offered, expected);
        assert!(!offered.is_empty());
        let choice = crate::substitution_decisions::Choice {
            team: 0,
            outgoing: 1,
            incoming: 2,
        };
        let child = advance(&n, Decision::Substitute(choice.clone()), 0, &root).unwrap();
        assert_eq!(
            serde_json::to_value(&child.scene).unwrap(),
            serde_json::to_value(&s).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&child.snapshot).unwrap(),
            serde_json::to_value(&snapshot).unwrap()
        );
        assert_eq!(child.owner, Some(2));
        assert_eq!(child.context.game.duration, c.game.duration);
        assert_eq!(child.steps[0].points_remaining, 3.);
        assert!(child.steps[0].draws.is_empty());
        assert_eq!(child.steps[0].substitution_choice, Some(choice.clone()));
        assert!(candidates(&child, 0)
            .unwrap()
            .iter()
            .all(|d| !matches!(d,Decision::Substitute(x) if x==&choice)));
        let mut end = child.scene.clone();
        end.action = "end_turn".into();
        end.target = point(end.players.iter().find(|p| p.id == end.actor).unwrap());
        end.receiver = None;
        let with_pending = advance(&child, Decision::Play(end.clone()), 0, &root).unwrap();
        let without_pending = advance(&n, Decision::Play(end), 0, &root).unwrap();
        assert!(with_pending.complete);
        assert_eq!(with_pending.stop, Some("Opponent turn"));
        assert_eq!(
            serde_json::to_value(&with_pending.scene.players).unwrap(),
            serde_json::to_value(&without_pending.scene.players).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&with_pending.snapshot).unwrap(),
            serde_json::to_value(&without_pending.snapshot).unwrap()
        );
        assert_eq!(
            with_pending.context.game.duration,
            without_pending.context.game.duration
        );
        assert!(
            with_pending
                .scene
                .players
                .iter()
                .any(|p| p.team == 0 && p.name == "Outgoing"),
            "Round end alone must not load the substitute"
        );
        assert!(!with_pending
            .scene
            .players
            .iter()
            .any(|p| p.team == 0 && p.name == "Incoming"));
        let mut alternatives = vec![
            (
                with_pending.clone(),
                valuation::breakdown(&with_pending, &root, 0),
                None,
            ),
            (
                without_pending.clone(),
                valuation::breakdown(&without_pending, &root, 0),
                None,
            ),
        ];
        prune_manager_lines(&mut alternatives);
        assert_eq!(
            alternatives.len(),
            1,
            "unused queued replacements are not benefits"
        );
        assert!(alternatives[0]
            .0
            .steps
            .iter()
            .all(|s| s.substitution_choice.is_none()));
        let mut manager = with_pending.clone();
        manager.score = 100.;
        manager.complete = false;
        let mut play = without_pending.clone();
        play.score = -100.;
        play.complete = false;
        for mut frontier in [
            vec![manager.clone(), play.clone()],
            vec![manager.clone(), manager.clone(), play.clone()],
        ] {
            trim(&mut frontier, 2, false);
            assert_eq!(
                complexity(&frontier[0]).0,
                0,
                "real plays expand before free manager plans, even at exact beam width"
            );
            assert_eq!(frontier.len(), 2);
        }

        assert!(advance(
            &n,
            Decision::Substitute(crate::substitution_decisions::Choice { team: 1, ..choice }),
            0,
            &root
        )
        .is_err());
        let evaluation = evaluate(
            &s,
            &snapshot,
            &c,
            Options {
                beam_width: 2,
                max_actions: 2,
                replay_budget: 1,
                results: 1,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(evaluation.replays, 1);
        assert!(evaluation.budget_exhausted);
        assert!(
            !child.complete,
            "A queued player does not finish the human round"
        );
        assert!(evaluation.finishing_replays > 0);
        assert!(evaluation.lines[0].complete, "Explicit finishing review rescues a legal round ending from a manager-only one-replay beam");
        assert!(evaluation.lines[0]
            .steps
            .iter()
            .all(|s| s.substitution_choice.is_none()));
        assert!(evaluation.lines[0]
            .steps
            .last()
            .is_some_and(|s| s.action == "end_turn"));
        assert_eq!(serde_json::to_value((&s, &c, &snapshot)).unwrap(), original);
    }
    #[test]
    fn restart_substitution_replay_refreshes_possession_and_allows_the_incoming_taker_choice() {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        c.manual_changes_allowed = Some(true);
        c.ball_hand = false;
        c.ball_head = false;
        c.restarts[0].phase = Some(crate::arrangements::Phase {
            kind: "corner".into(),
            kick_team: 0,
            active_team: 0,
            move_count: 0,
            throw_range: None,
            ball: [11, 0],
            wall_position: None,
            penalty: None,
            victim_link_id: None,
        });
        for r in &mut c.restarts {
            r.corner_cover = Some(vec![]);
        }
        let mut snapshot: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.human = [true, false];
        let root = c.clone();
        let n = Node {
            scene: s,
            snapshot: snapshot.clone(),
            context: c,
            owner: Some(2),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        let choice = crate::substitution_decisions::Choice {
            team: 0,
            outgoing: 1,
            incoming: 2,
        };
        assert!(candidates(&n, 0)
            .unwrap()
            .iter()
            .any(|d| matches!(d,Decision::Substitute(x) if x==&choice)));
        let child = advance(&n, Decision::Substitute(choice), 0, &root).unwrap();
        assert_eq!(child.owner, owner(&child.scene, &child.context).unwrap());
        assert_eq!(child.steps[0].action, "substitute_now");
        assert_eq!(
            serde_json::to_value(&child.snapshot).unwrap(),
            serde_json::to_value(&snapshot).unwrap()
        );
        assert_eq!(
            child.context.restarts[0].phase.as_ref().unwrap().move_count,
            0
        );
        let incoming = child
            .scene
            .players
            .iter()
            .find(|p| p.team == 0 && p.name == "Incoming")
            .unwrap()
            .id;
        let taker=candidates(&child,0).unwrap().into_iter().find(|d|matches!(d,Decision::Restart(crate::restart_decisions::Choice::Place{player,..}) if *player==incoming)).expect("The incoming player can be selected as the corner taker");
        let next = advance(&child, taker, 0, &root).unwrap();
        assert_eq!(
            next.context.restarts[0].phase.as_ref().unwrap().move_count,
            1
        );
        assert_eq!(next.steps[1].actor, Some(incoming));
        assert!(next.steps[1].draws.is_empty());
        assert_eq!(
            serde_json::to_value(&next.snapshot).unwrap(),
            serde_json::to_value(&snapshot).unwrap()
        );
    }
    #[test]
    fn opponent_capture_and_invalid_limits_are_rejected() {
        let (s, c, mut r) = fixture();
        r.human = [false, true];
        assert!(evaluate(&s, &r, &c, Options::default())
            .err()
            .unwrap()
            .contains("opponent"));
        assert!(evaluate(
            &s,
            &r,
            &c,
            Options {
                beam_width: 0,
                ..Default::default()
            }
        )
        .is_err());
    }
}
