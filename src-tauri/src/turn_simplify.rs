//! Verify optional swap removal by replaying the simpler sequence, including
//! its changed clock, energy, XP, RNG and opponent response. Never edit a
//! recommendation's instructions without recomputing its resulting state.
use super::{
    advance, complexity, point, reply, stop, valuation, Decision, Node, Priority, Ranked, Step,
};
use crate::discipline::Captured;
use std::collections::BTreeMap;

pub(super) fn step_key(s: &Step) -> serde_json::Value {
    if s.action == "end_turn" {
        return serde_json::json!(["end_turn"]);
    }
    if s.action == "swap" {
        if let (Some(a), Some(b)) = (s.actor, s.target_player_id) {
            return serde_json::json!(["swap", a.min(b), a.max(b)]);
        }
    }
    serde_json::json!([
        s.action,
        s.actor,
        s.target,
        s.receiver,
        s.restart_choice,
        s.substitution_choice
    ])
}
pub(super) fn key(steps: &[Step]) -> String {
    serde_json::to_string(&steps.iter().map(step_key).collect::<Vec<_>>()).unwrap()
}
pub(super) fn replay_prefix(
    root: &Node,
    script: &[Step],
    baseline: &Captured,
    human: u8,
    work: &mut usize,
) -> Option<Node> {
    let mut n = root.clone();
    for s in script {
        if n.complete {
            if s.action == "end_turn" {
                continue;
            }
            return None;
        }
        let decision = if let Some(c) = &s.substitution_choice {
            Decision::Substitute(c.clone())
        } else if let Some(c) = &s.restart_choice {
            Decision::Restart(c.clone())
        } else {
            let mut scene = n.scene.clone();
            let actor = if s.action == "end_turn" {
                scene
                    .players
                    .iter()
                    .find(|p| p.team == human && !p.wall)?
                    .id
            } else {
                s.actor?
            };
            if !scene.players.iter().any(|p| p.id == actor) {
                return None;
            }
            scene.actor = actor;
            scene.action = s.action.clone();
            scene.target = if s.action == "end_turn" {
                point(scene.players.iter().find(|p| p.id == actor)?)
            } else {
                s.target
            };
            scene.receiver = s.receiver;
            if !crate::play_calculator::calculate(&scene).is_ok_and(|a| a.legal) {
                return None;
            }
            Decision::Play(scene)
        };
        *work += 1;
        n = advance(&n, decision, human, baseline).ok()?;
        if valuation::new_red_card(&n.context, baseline, human) {
            return None;
        }
    }
    Some(n)
}
pub(super) fn finish(mut n: Node, baseline: &Captured, human: u8, work: &mut usize) -> Option<Node> {
    if !n.complete {
        // Removing a swap may leave an action point. Ending early must itself
        // be legal; aerial/opening/restart restrictions are not bypassed.
        if stop(&n.context, human).is_some() || !crate::turns::can_end(&n.context, human) {
            return None;
        }
        let mut scene = n.scene.clone();
        let p = scene.players.iter().find(|p| p.team == human && !p.wall)?;
        scene.actor = p.id;
        scene.target = point(p);
        scene.receiver = None;
        scene.action = "end_turn".into();
        *work += 1;
        n = advance(&n, Decision::Play(scene), human, baseline).ok()?;
    }
    n.complete.then_some(n)
}
pub(super) fn replay(
    root: &Node,
    script: &[Step],
    baseline: &Captured,
    human: u8,
    work: &mut usize,
) -> Option<Node> {
    finish(
        replay_prefix(root, script, baseline, human, work)?,
        baseline,
        human,
        work,
    )
}
#[cfg(test)]
pub(super) fn assess(n: Node, baseline: &Captured, human: u8, priority: Priority) -> Ranked {
    assess_with_ai(n, baseline, human, priority, None)
}
pub(super) fn assess_with_ai(
    n: Node,
    baseline: &Captured,
    human: u8,
    priority: Priority,
    ai: Option<&crate::native_ai::Snapshot>,
) -> Ranked {
    let assessed = match ai {
        Some(ai) => reply::assess_native(&n, baseline, human, priority, ai),
        None => reply::assess_for(&n, baseline, human, priority),
    };
    let value = assessed.as_ref().map_or_else(
        || valuation::breakdown_for(&n, baseline, human, priority),
        |r| r.valuation.clone(),
    );
    (n, value, assessed)
}
/// Protect Hold -> End turn from immediate-score beam pruning. Evaluate both
/// endings with native transitions and the same bounded opponent policy.
#[cfg(test)]
pub(super) fn holds(
    ranked: &mut Vec<Ranked>,
    root: &Node,
    baseline: &Captured,
    human: u8,
    priority: Priority,
    max_actions: usize,
) -> usize {
    holds_with_ai(ranked, root, baseline, human, priority, max_actions, None)
}
pub(super) fn holds_with_ai(
    ranked: &mut Vec<Ranked>,
    root: &Node,
    baseline: &Captured,
    human: u8,
    priority: Priority,
    max_actions: usize,
    ai: Option<&crate::native_ai::Snapshot>,
) -> usize {
    let mut work = 0;
    let mut seen = ranked
        .iter()
        .map(|(n, _, _)| key(&n.steps))
        .collect::<std::collections::BTreeSet<_>>();
    let mut prefixes = ranked
        .iter()
        .filter_map(|(n, _, _)| {
            (n.complete && n.steps.last().is_some_and(|s| s.action == "end_turn"))
                .then(|| n.steps[..n.steps.len() - 1].to_vec())
        })
        .collect::<Vec<_>>();
    // Always compare the simplest root endings, even if immediate utility or
    // a small beam displaced them before reply assessment.
    prefixes.insert(0, vec![]);
    let mut prefixes_seen = std::collections::BTreeSet::new();
    for script in prefixes {
        if !prefixes_seen.insert(key(&script)) {
            continue;
        }
        let Some(n) = replay_prefix(root, &script, baseline, human, &mut work) else {
            continue;
        };
        if n.complete || n.stop.is_some() || !crate::turns::can_end(&n.context, human) {
            continue;
        }
        if script.len() < max_actions {
            if let Some(end) = finish(n.clone(), baseline, human, &mut work) {
                if seen.insert(key(&end.steps)) {
                    ranked.push(assess_with_ai(end, baseline, human, priority, ai));
                }
            }
        }
        let Some(hold) = super::play_candidates(&n, human)
            .into_iter()
            .find(|s| s.action == "hold")
        else {
            continue;
        };
        if script.len() >= max_actions {
            continue;
        }
        work += 1;
        let Ok(held) = advance(&n, Decision::Play(hold), human, baseline) else {
            continue;
        };
        let Some(ended) = finish(held, baseline, human, &mut work) else {
            continue;
        };
        if ended.steps.len() <= max_actions && seen.insert(key(&ended.steps)) {
            ranked.push(assess_with_ai(ended, baseline, human, priority, ai));
        }
    }
    work
}
#[cfg(test)]
pub(super) fn swaps(
    ranked: &mut [Ranked],
    root: &Node,
    baseline: &Captured,
    human: u8,
    priority: Priority,
) -> usize {
    swaps_with_ai(ranked, root, baseline, human, priority, None)
}
pub(super) fn swaps_with_ai(
    ranked: &mut [Ranked],
    root: &Node,
    baseline: &Captured,
    human: u8,
    priority: Priority,
    ai: Option<&crate::native_ai::Snapshot>,
) -> usize {
    let mut cache = BTreeMap::<String, Option<Ranked>>::new();
    let mut work = 0;
    for entry in ranked {
        while entry.0.complete
            && entry.0.steps.iter().any(|s| s.action == "swap")
            && cache.len() < 24
        {
            let swaps = entry
                .0
                .steps
                .iter()
                .enumerate()
                .filter_map(|(i, s)| (s.action == "swap").then_some(i))
                .collect::<Vec<_>>();
            let mut removals = vec![swaps.clone()];
            if swaps.len() > 1 {
                removals.extend(swaps.into_iter().map(|i| vec![i]));
            }
            let mut replacement = None;
            for omit in removals {
                let script = entry
                    .0
                    .steps
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !omit.contains(i))
                    .map(|(_, s)| s.clone())
                    .collect::<Vec<_>>();
                let id = key(&script);
                if !cache.contains_key(&id) {
                    if cache.len() >= 24 {
                        break;
                    }
                    let candidate = replay(root, &script, baseline, human, &mut work)
                        .map(|n| assess_with_ai(n, baseline, human, priority, ai));
                    cache.insert(id.clone(), candidate);
                }
                if let Some(Some(candidate)) = cache.get(&id) {
                    let h = human as usize;
                    let defensive = super::scores(&candidate.0.context)[h]
                        <= super::scores(baseline)[h]
                        && super::scores(&entry.0.context)[h] <= super::scores(baseline)[h];
                    let safer = super::reply_risk(&candidate.0, candidate.2.as_ref()) + 0.0001
                        < super::reply_risk(&entry.0, entry.2.as_ref());
                    let no_less_safe = super::reply_risk(&candidate.0, candidate.2.as_ref())
                        <= super::reply_risk(&entry.0, entry.2.as_ref()) + 0.0001;
                    if ((!defensive || no_less_safe) && candidate.1.total() + 1. >= entry.1.total()
                        || defensive && safer)
                        && complexity(&candidate.0) < complexity(&entry.0)
                    {
                        replacement = Some(candidate.clone());
                        break;
                    }
                }
            }
            if let Some(candidate) = replacement {
                *entry = candidate;
            } else {
                break;
            }
        }
    }
    work
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{draw_forecast::Snapshot, roster::Value};
    pub(crate) fn fixture() -> Node {
        let (mut context, mut scene, generator) = crate::field_match_reload::tests::fixture();
        context.turn_state.as_mut().unwrap().ball_age = 1;
        context.game.gain_class_exp = Some(2.);
        context.game.tutorial_foul = -1;
        context.ball_head = false;
        context.ball_hand = false;
        context.ball_reflect = None;
        for (id, at) in [(1, [4, 3]), (2, [5, 3])] {
            let p = scene.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            p.class = "M".into();
            p.goalkeeper = Some(false);
            context.players.get_mut(&id).unwrap().position = at;
            let roster = context.restarts[0].roster.as_mut().unwrap();
            let m = roster.active.iter_mut().find(|m| m.field_id == id).unwrap();
            m.position = at;
            let v = &mut m.runtime.as_mut().unwrap().values;
            v.put("class", Value::Text("mf".into())).unwrap();
            v.put("class_star", Value::Number(1.)).unwrap();
            for key in ["p", "p0", "turn_p0"] {
                v.put(key, Value::Vector(at.map(|x| x as f32).to_vec()))
                    .unwrap();
            }
        }
        scene.actor = 2;
        scene.ball = 2;
        context.ball_position = [5, 3];
        let mut snapshot: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.generator = generator;
        snapshot.human = [true, false];
        Node {
            scene,
            context,
            snapshot,
            owner: Some(2),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        }
    }
    fn swapped(root: &Node) -> Node {
        let mut scene = root.scene.clone();
        scene.actor = 2;
        scene.action = "swap".into();
        scene.target = [4, 3];
        scene.receiver = None;
        let n = advance(root, Decision::Play(scene), 0, &root.context).unwrap();
        let mut work = 0;
        replay(root, &n.steps, &root.context, 0, &mut work).unwrap()
    }
    fn ranked(n: Node, root: &Node, priority: Priority) -> Ranked {
        let r = reply::assess_for(&n, &root.context, 0, priority);
        let v = r.as_ref().map_or_else(
            || valuation::breakdown_for(&n, &root.context, 0, priority),
            |r| r.valuation.clone(),
        );
        (n, v, r)
    }
    #[test]
    fn parallel_finalist_assessment_preserves_order_values_replies_and_capture() {
        let root = fixture();
        let before = serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap();
        let mut work = 0;
        let end = replay(&root, &[], &root.context, 0, &mut work).unwrap();
        let mut hold = root.scene.clone();
        hold.actor = 2;
        hold.action = "hold".into();
        hold.target = [5, 3];
        hold.receiver = None;
        let held = advance(&root, Decision::Play(hold), 0, &root.context).unwrap();
        let held_end = replay(&root, &held.steps, &root.context, 0, &mut work).unwrap();
        let leaves = vec![end, held_end];
        let summarize = |v: Vec<Ranked>| {
            v.into_iter()
                .map(|(n, b, r)| serde_json::to_value((n.steps, b, r)).unwrap())
                .collect::<Vec<_>>()
        };
        let serial = summarize(super::super::assess_finalists(
            leaves.clone(),
            &root.context,
            0,
            Priority::Balanced,
            1,
        ));
        let parallel = summarize(super::super::assess_finalists(
            leaves,
            &root.context,
            0,
            Priority::Balanced,
            2,
        ));
        assert_eq!(serial, parallel);
        assert_eq!(
            serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap(),
            before
        );
    }
    #[test]
    fn kickoff_skills_stay_blocked_after_the_opening_pass_until_the_turn_ends() {
        let skills = [
            ("feint", "skill_avoid_trick"), ("nutmeg", "skill_kick_forward"),
            ("cannon", "skill_cannon_kick"), ("longpass", "skill_far_pass"),
            ("layoff", "skill_pass_forward"), ("rollup", "skill_roll_up"),
            ("olympic", "skill_corner_maple"),
        ];
        let mut root = fixture();
        for p in &mut root.scene.players {
            for (_, skill) in skills { p.abilities.insert(skill.into(), 3); }
        }
        root.context.restarts[0].first_move = true;
        root.context.turn_state.as_mut().unwrap().ball_age = 0;
        let before = serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap();
        for (action, _) in skills {
            let mut s = root.scene.clone();s.action = action.into();s.target = [4, 3];
            assert!(crate::movement::validate_context(&s, &root.context).unwrap_err().contains("kickoff"), "{action}");
            for team in 0..2 {
                let mut c = root.context.clone();c.restarts[team].first_move = true;
                assert!(crate::turns::opening_skill_reason(action, &c, team as u8).is_some());
                c.restarts[team].first_move = false;
                assert!(crate::turns::opening_skill_reason(action, &c, team as u8).is_some());
                c.turn_state.as_mut().unwrap().ball_age = 1;
                assert!(crate::turns::opening_skill_reason(action, &c, team as u8).is_none());
            }
        }
        let offers = super::super::play_candidates(&root, 0);
        assert!(offers.iter().all(|s| !skills.iter().any(|(action, _)| s.action == *action)));
        let pass = offers.into_iter().find(|s| s.action == "pass").expect("ordinary kickoff pass");
        let next = advance(&root, Decision::Play(pass), 0, &root.context).unwrap();
        assert!(!next.context.restarts[0].first_move);
        assert_eq!(next.context.turn_state.as_ref().unwrap().ball_age, 0);
        assert!(super::super::play_candidates(&next, 0).iter().all(|s| !skills.iter().any(|(action, _)| s.action == *action)));
        let end = super::super::play_candidates(&next, 0).into_iter().find(|s| s.action == "end_turn").unwrap();
        let ended = advance(&next, Decision::Play(end), 0, &root.context).unwrap();
        assert!(ended.context.turn_state.as_ref().unwrap().ball_age >= 1);
        for (action, _) in skills {
            assert!(crate::turns::opening_skill_reason(action, &ended.context, 0).is_none());
        }
        assert_eq!(serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap(), before);
    }
    #[test]
    fn captured_second_half_kickoff_blocks_arak_rainbow_feint_after_the_pass() {
        let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/kickoff-round-after-opening-pass.json")).unwrap();
        let scene:crate::play_calculator::Scene=serde_json::from_value(v["scene"].clone()).unwrap();
        let context:Captured=serde_json::from_value(v["contact_context"].clone()).unwrap();
        let snapshot:Snapshot=serde_json::from_value(v["draw_snapshot"].clone()).unwrap();
        assert!(!context.restarts[0].first_move);assert_eq!(context.restarts[0].turns_remaining,2.);
        assert_eq!(context.turn_state.as_ref().unwrap().period,2);assert_eq!(context.turn_state.as_ref().unwrap().ball_age,0);
        assert!(crate::play_calculator::calculate(&scene).unwrap().legal);
        let before=serde_json::to_value((&scene,&context,&snapshot)).unwrap();
        assert!(crate::movement::forecast(&scene,&snapshot,&context).err().unwrap().contains("kickoff turn"));
        let root=Node{scene,context,snapshot,owner:Some(11),steps:vec![],score:0.,stop:None,complete:false};
        assert!(super::super::play_candidates(&root,0).iter().all(|s| crate::turns::opening_skill_reason(&s.action,&root.context,0).is_none()));
        let mut later=root.context.clone();later.turn_state.as_mut().unwrap().ball_age=1;
        assert!(crate::movement::validate_context(&root.scene,&later).is_ok());
        assert_eq!(serde_json::to_value((&root.scene,&root.context,&root.snapshot)).unwrap(),before);
    }
    #[test]
    fn kickoff_locks_actions_to_the_carrier_before_swap_deduplication() {
        let mut root = fixture();
        root.context.restarts[0].first_move = true;
        let mut offball = root.scene.clone();
        offball.actor = 1;
        offball.action = "swap".into();
        offball.target = [5, 3];
        assert!(crate::movement::validate_context(&offball, &root.context)
            .unwrap_err()
            .contains("kickoff"));
        offball.action = "move".into();
        offball.target = [4, 2];
        assert!(crate::movement::validate_context(&offball, &root.context)
            .unwrap_err()
            .contains("kickoff"));
        // A stale/manual nominal owner cannot override the native roster slot.
        offball.ball = 1;
        assert!(crate::movement::validate_context(&offball, &root.context)
            .unwrap_err()
            .contains("kickoff"));
        let offers = super::super::play_candidates(&root, 0);
        assert!(!offers.is_empty());
        assert!(offers.iter().all(|s| s.actor == 2));
        let swaps = offers
            .iter()
            .filter(|s| s.action == "swap")
            .collect::<Vec<_>>();
        assert_eq!(swaps.len(), 1);
        assert_eq!(
            swaps[0].actor, 2,
            "carrier orientation must survive even though its ID is higher"
        );
        let pass = offers.into_iter().find(|s| s.action == "pass").unwrap();
        let next = advance(&root, Decision::Play(pass), 0, &root.context).unwrap();
        assert!(!next.context.restarts[0].first_move);
        assert!(
            super::super::play_candidates(&next, 0)
                .iter()
                .any(|s| s.actor == 2),
            "other players unlock after the opening action"
        );
    }
    #[test]
    fn opposite_swap_initiators_have_the_same_native_result_and_ranking_key() {
        let root = fixture();
        let mut nodes = vec![];
        for (actor, target) in [(1, [5, 3]), (2, [4, 3])] {
            let mut scene = root.scene.clone();
            scene.actor = actor;
            scene.action = "swap".into();
            scene.target = target;
            scene.receiver = None;
            nodes.push(advance(&root, Decision::Play(scene), 0, &root.context).unwrap());
        }
        assert_eq!(nodes[0].steps[0].target_player_id, Some(2));
        assert_eq!(nodes[1].steps[0].target_player_id, Some(1));
        assert_eq!(key(&nodes[0].steps), key(&nodes[1].steps));
        assert_eq!(
            super::super::tactical_key(&nodes[0]),
            super::super::tactical_key(&nodes[1])
        );
        assert_eq!(
            serde_json::to_value(&nodes[0].context).unwrap(),
            serde_json::to_value(&nodes[1].context).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&nodes[0].snapshot).unwrap(),
            serde_json::to_value(&nodes[1].snapshot).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&nodes[0].scene.players).unwrap(),
            serde_json::to_value(&nodes[1].scene.players).unwrap()
        );
        assert_eq!(nodes[0].score, nodes[1].score);
        let mut different = nodes[1].steps.clone();
        different[0].target_player_id = Some(3);
        assert_ne!(
            key(&nodes[0].steps),
            key(&different),
            "different players must not collapse even if their names match"
        );
        assert_eq!(super::super::trim(&mut nodes, 12, false), 1);
        assert_eq!(nodes.len(), 1, "equivalent swaps occupy one beam slot");
    }
    #[test]
    fn swap_pairs_are_unique_before_spending_native_replay_budget() {
        let mut root = fixture();
        for reversed in [false, true] {
            if reversed {
                root.scene.players.reverse();
            }
            let swaps = super::super::play_candidates(&root, 0)
                .into_iter()
                .filter(|s| s.action == "swap")
                .collect::<Vec<_>>();
            assert_eq!(
                swaps.len(),
                1,
                "one adjacent pair generates one native replay candidate"
            );
            let p = swaps[0]
                .players
                .iter()
                .find(|p| point(p) == swaps[0].target)
                .unwrap();
            assert_eq!(
                std::collections::BTreeSet::from([swaps[0].actor, p.id]),
                std::collections::BTreeSet::from([1, 2])
            );
        }
        root.context.players.get_mut(&2).unwrap().unavailable = true;
        assert!(
            super::super::play_candidates(&root, 0)
                .iter()
                .all(|s| s.action != "swap"),
            "canonicalization must not bypass restrictions"
        );
    }
    #[test]
    fn early_endings_evaluate_hold_with_real_xp_energy_and_protection_even_without_beam_leaves() {
        let root = fixture();
        let before = serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap();
        for priority in [Priority::PositionalXp, Priority::Energy, Priority::Win] {
            let mut lines = vec![];
            assert!(holds(&mut lines, &root, &root.context, 0, priority, 8) > 0);
            let plain = lines
                .iter()
                .find(|(n, _, _)| n.steps.len() == 1 && n.steps[0].action == "end_turn")
                .unwrap();
            let held = lines
                .iter()
                .find(|(n, _, _)| n.steps.first().is_some_and(|s| s.action == "hold"))
                .unwrap();
            assert_eq!(
                held.0
                    .steps
                    .iter()
                    .map(|s| s.action.as_str())
                    .collect::<Vec<_>>(),
                vec!["hold", "end_turn"]
            );
            assert!(held.0.complete && plain.0.complete);
            assert!(held.0.steps[0].positional_xp_gain > 0.);
            assert!(held.0.context.players[&2]
                .native_patches
                .as_ref()
                .unwrap()
                .iter()
                .any(|p| p.id == "control"));
            assert!(held.0.context.players[&2].energy < plain.0.context.players[&2].energy);
            assert!(held.0.context.game.duration > plain.0.context.game.duration);
            assert!(
                held.2.as_ref().is_some_and(|r| r.replays > 0),
                "Hold receives opponent reply assessment"
            );
            if priority == Priority::PositionalXp {
                assert!(
                    held.1.total() > plain.1.total(),
                    "training value survives immediate pruning"
                );
            }
            if priority == Priority::Energy {
                assert!(held.1.energy < plain.1.energy);
            }
            // There is no action-point charge in utility: for Win-focused,
            // only actual match outcomes/position can distinguish the endings.
            if priority == Priority::Win {
                assert_eq!(held.1.energy, 0.);
                assert_eq!(held.1.positional_xp, 0.);
            }
        }
        assert_eq!(
            serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap(),
            before
        );
    }
    #[test]
    fn hold_finish_obeys_availability_protected_keeper_and_decision_limits() {
        let root = fixture();
        let mut one_point = root.clone();
        one_point.context.restarts[0].turns_remaining = 1.;
        let mut lines = vec![];
        holds(
            &mut lines,
            &one_point,
            &root.context,
            0,
            Priority::PositionalXp,
            1,
        );
        assert!(
            lines
                .iter()
                .any(|(n, _, _)| n.complete && n.steps.len() == 1 && n.steps[0].action == "hold"),
            "last point hold finishes without an unnecessary End turn"
        );
        let mut lines = vec![];
        holds(&mut lines, &root, &root.context, 0, Priority::Balanced, 1);
        assert!(lines
            .iter()
            .all(|(n, _, _)| n.steps.len() <= 1 && n.steps[0].action == "end_turn"));
        let mut unavailable = root.clone();
        unavailable.context.players.get_mut(&2).unwrap().unavailable = true;
        let mut lines = vec![];
        holds(
            &mut lines,
            &unavailable,
            &root.context,
            0,
            Priority::Balanced,
            8,
        );
        assert!(lines
            .iter()
            .all(|(n, _, _)| n.steps.iter().all(|s| s.action != "hold")));
        let mut keeper = root.clone();
        let p = keeper.scene.players.iter_mut().find(|p| p.id == 2).unwrap();
        p.goalkeeper = Some(true);
        p.class = "GK".into();
        p.x = 0;
        p.y = 3;
        let mut lines = vec![];
        holds(&mut lines, &keeper, &root.context, 0, Priority::Balanced, 8);
        assert!(lines
            .iter()
            .all(|(n, _, _)| n.steps.iter().all(|s| s.action != "hold")));
    }
    #[test]
    fn redundant_swaps_are_replayed_removed_and_deduplicated_without_mutating_capture() {
        for priority in [Priority::Win, Priority::Energy] {
            let root = fixture();
            let before =
                serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap();
            let original = swapped(&root);
            assert_eq!(original.steps[0].receiver_name.as_deref(), Some("Keeper"));
            assert_eq!(original.steps[0].receiver, None);
            assert!(original.steps[0].positional_xp_gain > 0.);
            let mut lines = vec![ranked(original, &root, priority)];
            assert!(swaps(&mut lines, &root, &root.context, 0, priority) > 0);
            assert!(lines[0].0.steps.iter().all(|s| s.action != "swap"));
            let mut work = 0;
            let end = replay(&root, &[], &root.context, 0, &mut work).unwrap();
            assert_eq!(key(&lines[0].0.steps), key(&end.steps));
            assert_eq!(lines[0].1.total(), ranked(end, &root, priority).1.total());
            assert_eq!(
                serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap(),
                before
            );
        }
    }
    #[test]
    fn genuine_training_swaps_remain_and_invalid_shortcuts_are_rejected() {
        let root = fixture();
        let original = swapped(&root);
        let mut lines = vec![ranked(original.clone(), &root, Priority::PositionalXp)];
        let previous_risk = super::super::reply_risk(&lines[0].0, lines[0].2.as_ref());
        swaps(&mut lines, &root, &root.context, 0, Priority::PositionalXp);
        assert!(
            lines[0].0.steps.iter().any(|s| s.action == "swap")
                || super::super::reply_risk(&lines[0].0, lines[0].2.as_ref()) + 0.0001
                    < previous_risk,
            "A training swap can be removed only for a substantive defensive improvement"
        );
        // Following the swap, a pass back targets the teammate's new tile.
        // Omitting the swap would leave that tile occupied by the passer.
        let swap = original.steps[0].clone();
        let mut scene = root.scene.clone();
        scene.actor = 2;
        scene.action = "swap".into();
        scene.target = [4, 3];
        let n = advance(&root, Decision::Play(scene), 0, &root.context).unwrap();
        let mut pass = n.scene.clone();
        pass.actor = 2;
        pass.action = "pass".into();
        pass.target = [5, 3];
        pass.receiver = None;
        let passed = advance(&n, Decision::Play(pass), 0, &root.context).unwrap();
        assert_eq!(passed.steps[1].receiver_name.as_deref(), Some("Keeper"));
        let mut work = 0;
        assert!(replay(&root, &passed.steps[1..], &root.context, 0, &mut work).is_none());
        assert!(replay(
            &root,
            &[swap, passed.steps[1].clone()],
            &root.context,
            0,
            &mut work
        )
        .is_some());
    }
}
