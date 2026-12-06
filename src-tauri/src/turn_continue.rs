//! Renew the search at promising early-ending prefixes, as a human would by
//! applying a play and evaluating again, without resetting original utility.
use super::{simplify, Captured, Node, Options, Ranked};
use std::collections::BTreeSet;
#[derive(Default)]
pub(super) struct Work {
    pub replays: usize,
    pub reviews: usize,
    pub warnings: Vec<String>,
}
#[cfg(test)]
pub(super) fn review(
    ranked: &mut Vec<Ranked>,
    root: &Node,
    baseline: &Captured,
    human: u8,
    options: &Options,
) -> Work {
    review_with_ai(ranked, root, baseline, human, options, None)
}
pub(super) fn review_with_ai(
    ranked: &mut Vec<Ranked>,
    root: &Node,
    baseline: &Captured,
    human: u8,
    options: &Options,
    ai: Option<&crate::native_ai::Snapshot>,
) -> Work {
    review_managed(ranked,root,baseline,human,options,ai,None)
}
pub(super) fn review_managed(ranked:&mut Vec<Ranked>,root:&Node,baseline:&Captured,human:u8,
    options:&Options,ai:Option<&crate::native_ai::Snapshot>,managed:Option<super::LivePolicy>)->Work {
    let mut work = Work::default();
    let mut seen = BTreeSet::new();
    // Two focused searches can extend the leading line twice, or check the
    // next alternative if the leading prefix has no beneficial continuation.
    for _ in 0..2 {
        super::sort_ranked(ranked, baseline, human);
        let script = ranked
            .iter()
            // Renew the recommendations the user can actually receive. A low
            // ranked, hidden early ending must not consume another full search.
            .take(options.results)
            .filter(|(n, _, _)| {
                n.complete
                    && n.steps.len() > 1
                    && n.steps.last().is_some_and(|s| s.action == "end_turn")
            })
            .map(|(n, _, _)| n.steps[..n.steps.len() - 1].to_vec())
            .find(|s| s.len() < options.max_actions && !seen.contains(&simplify::key(s)));
        let Some(script) = script else {
            break;
        };
        seen.insert(simplify::key(&script));
        let Some(prefix) =
            simplify::replay_prefix(root, &script, baseline, human, &mut work.replays)
        else {
            continue;
        };
        if prefix.complete || prefix.stop.is_some() {
            continue;
        }
        let mut renewed = options.clone();
        renewed.max_actions -= script.len();
        // A continuation has fewer actions left than the original position.
        // Its two reviews share a main-search-sized allowance instead of each
        // reopening a full main budget. Small explicit test/user budgets stay.
        renewed.replay_budget = options.replay_budget.min((options.replay_budget / 2).max(100));
        renewed.results = options.results.max(3);
        work.reviews += 1;
        // Disable recursive renewal: all nested search and finishing work has
        // a fixed budget, and the outer loop bounds the number of renewals.
        let mut projected_ai = ai.cloned();
        if let Some(ai) = projected_ai.as_mut() {
            crate::native_ai_runtime::Resets {
                state: !prefix.steps.is_empty(),
                memory: prefix.steps.iter().any(|s| s.native_logic.memory),
            }
            .apply(ai);
        }
        match super::evaluate_managed_inner(
            &prefix.scene,
            &prefix.snapshot,
            &prefix.context,
            renewed,
            false,
            projected_ai.as_ref(),
            managed.map(|p|super::LivePolicy{allow_end_turn:true,..p}),
        ) {
            Ok(result) => {
                work.replays +=
                    result.replays + result.finishing_replays + result.simplification_replays;
                if result.budget_exhausted {
                    work.warnings
                        .push("A renewed search reached its replay budget.".into());
                }
                for line in result.lines.into_iter().filter(|l| l.complete) {
                    let mut combined = script.clone();
                    combined.extend(line.steps);
                    if combined.len() > options.max_actions
                        || ranked
                            .iter()
                            .any(|(n, _, _)| simplify::key(&n.steps) == simplify::key(&combined))
                    {
                        continue;
                    }
                    // Replay the complete instructions from the original RNG,
                    // then use original energy/XP/availability baselines and
                    // original player-importance weights for final ranking.
                    if let Some(node) =
                        simplify::replay(root, &combined, baseline, human, &mut work.replays)
                    {
                        ranked.push(simplify::assess_with_ai(
                            node,
                            baseline,
                            human,
                            options.priority,
                            ai,
                        ));
                    }
                }
            }
            Err(e) => work
                .warnings
                .push(format!("Continuation review unavailable: {e}")),
        }
    }
    work
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn_search::{advance, Decision, Priority};
    #[test]
    fn a_renewed_remaining_round_replaces_an_early_end_and_scores_the_full_sequence() {
        let root = crate::turn_search::simplify::tests::fixture();
        let original = serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap();
        let mut pass = root.scene.clone();
        pass.actor = 2;
        pass.action = "pass".into();
        pass.target = [4, 3];
        pass.receiver = None;
        let passed = advance(&root, Decision::Play(pass), 0, &root.context).unwrap();
        assert_eq!(passed.owner, Some(1));
        let mut work = 0;
        let ended = simplify::replay(&root, &passed.steps, &root.context, 0, &mut work).unwrap();
        assert_eq!(ended.steps.last().unwrap().action, "end_turn");
        let mut ranked = vec![simplify::assess(
            ended,
            &root.context,
            0,
            Priority::Balanced,
        )];
        let old_score = ranked[0].1.total();
        let options = Options {
            beam_width: 3,
            replay_budget: 100,
            max_actions: 5,
            priority: Priority::Balanced,
            ..Default::default()
        };
        let done = review(&mut ranked, &root, &root.context, 0, &options);
        assert!((1..=2).contains(&done.reviews));
        assert!(done.replays > 0);
        let improved = ranked
            .iter()
            .filter(|(n, _, _)| {
                n.steps[0].action == "pass" && n.steps.len() > 1 && n.steps[1].action != "end_turn"
            })
            .max_by(|a, b| a.1.total().total_cmp(&b.1.total()))
            .expect("renewed search must add a real continuation");
        assert!(
            improved.1.total() > old_score,
            "continued {} vs ended {}",
            improved.1.total(),
            old_score
        );
        assert!(improved.0.complete);
        assert!(improved.0.steps.len() <= options.max_actions);
        let replayed =
            simplify::replay(&root, &improved.0.steps, &root.context, 0, &mut work).unwrap();
        assert_eq!(
            serde_json::to_value(&replayed.context).unwrap(),
            serde_json::to_value(&improved.0.context).unwrap()
        );
        assert_eq!(
            simplify::assess(replayed, &root.context, 0, Priority::Balanced)
                .1
                .total(),
            improved.1.total()
        );
        assert_eq!(
            serde_json::to_value((&root.scene, &root.context, &root.snapshot)).unwrap(),
            original
        );
    }
    #[test]
    fn hidden_early_endings_do_not_launch_a_full_extra_search() {
        let root = crate::turn_search::simplify::tests::fixture();
        let mut pass = root.scene.clone();
        pass.actor = 2;
        pass.action = "pass".into();
        pass.target = [4, 3];
        pass.receiver = None;
        let passed = advance(&root, Decision::Play(pass), 0, &root.context).unwrap();
        let mut work = 0;
        let ended = simplify::replay(&root, &passed.steps, &root.context, 0, &mut work).unwrap();
        let mut hold = passed.scene.clone();
        hold.actor = 1;
        hold.action = "hold".into();
        hold.target = [4, 3];
        hold.receiver = None;
        let held = advance(&passed, Decision::Play(hold), 0, &root.context).unwrap();
        let mut run = held.scene.clone();
        run.actor = 2;
        run.action = "move".into();
        run.target = [5, 2];
        run.receiver = None;
        let complete = advance(&held, Decision::Play(run), 0, &root.context).unwrap();
        assert!(complete.complete);
        assert!(complete.steps.iter().all(|s| s.action != "end_turn"));
        let mut best = simplify::assess(complete, &root.context, 0, Priority::Balanced);
        let lower = simplify::assess(ended, &root.context, 0, Priority::Balanced);
        // Isolate review scheduling from score weights: this terminal line is
        // ranked ahead of the early ending, which is outside the result count.
        best.1.goals = lower.1.total().abs() + 10000.;
        let mut ranked = vec![best, lower];
        let done = review(
            &mut ranked,
            &root,
            &root.context,
            0,
            &Options {
                results: 1,
                ..Default::default()
            },
        );
        assert_eq!(done.reviews, 0);
        assert_eq!(done.replays, 0);
    }
    #[test]
    fn renewed_search_does_not_repeat_an_empty_prefix_or_exceed_the_decision_limit() {
        let root = crate::turn_search::simplify::tests::fixture();
        let mut work = 0;
        let ended = simplify::replay(&root, &[], &root.context, 0, &mut work).unwrap();
        let mut ranked = vec![simplify::assess(
            ended,
            &root.context,
            0,
            Priority::Balanced,
        )];
        let done = review(&mut ranked, &root, &root.context, 0, &Options::default());
        assert_eq!(done.reviews, 0);
        assert_eq!(done.replays, 0);
    }
}
