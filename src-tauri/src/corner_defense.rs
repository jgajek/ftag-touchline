//! Rank legal defensive corner setups by replaying the actual attacking AI.
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captured_corner_defense_ranks_complete_native_replies_without_mutating_capture() {
        #[derive(serde::Deserialize)]
        struct Capture {
            scene: Scene,
            draw_snapshot: Snapshot,
            contact_context: Captured,
            native_ai_snapshot: crate::native_ai::Snapshot,
        }
        let c:Capture=serde_json::from_str(include_str!("../../tests/fixtures/corner-defense-live.json")).unwrap();
        let before=serde_json::to_value((&c.scene,&c.draw_snapshot,&c.contact_context,&c.native_ai_snapshot)).unwrap();
        let result=super::super::evaluate_with_ai(&c.scene,&c.draw_snapshot,&c.contact_context,
            Options{replay_budget:96,beam_width:2,..Default::default()},Some(&c.native_ai_snapshot)).unwrap();
        assert_eq!(result.initial_phase.as_deref(),Some("corner"));
        assert!(result.replays<=96);
        assert!(!result.lines.is_empty());
        assert!(result.lines.iter().all(|l|l.complete));
        assert!(result.lines.iter().any(|l|l.opponent_reply.as_ref().is_some_and(|r|r.native_ai.available)));
        let first=&result.lines[0];
        assert_eq!(first.opponent_reply.as_ref().unwrap().native_ai.opponent_scores,Some(false));
        assert!(first.steps.iter().all(|s|s.restart_choice.is_some()));
        assert!(first.steps.iter().all(|s|s.projected_positions.len()==22));
        assert_eq!(before,serde_json::to_value((&c.scene,&c.draw_snapshot,&c.contact_context,&c.native_ai_snapshot)).unwrap());
    }
}

pub(super) fn evaluate(
    root: Node,
    baseline: &Captured,
    human: u8,
    options: &Options,
    ai: &crate::native_ai::Snapshot,
) -> Result<Evaluation> {
    let mut frontier = vec![root];
    let mut ranked = vec![];
    let mut replays = 0;
    let mut rejected = 0;
    let mut reasons = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut exhausted = false;
    // Native permits at most three defensive placements. Complete every prefix
    // with Skip and replay the corner before pruning it, so setup heuristics
    // cannot discard a defense that actually prevents the captured AI's goal.
    for _ in 0..3 {
        let mut next = vec![];
        for n in frontier {
            let mut choices = crate::restart_decisions::choices(&n.scene, &n.context)?;
            let danger = |id| {
                n.scene.players.iter().find(|p| p.id == id).map_or(0., |p| {
                    crate::crossing::head_level(p) as f64 * 10.
                        + crate::play_calculator::effective_attributes(p, &n.scene.weather)[0]
                })
            };
            choices.sort_by(|a, b| {
                let priority = |c: &crate::restart_decisions::Choice| match c {
                    crate::restart_decisions::Choice::Skip => 10000.,
                    crate::restart_decisions::Choice::Cover { player, target, .. } => {
                        500. + danger(*target)
                            + n.scene
                                .players
                                .iter()
                                .find(|p| p.id == *player)
                                .map_or(0., |p| {
                                    crate::play_calculator::effective_attributes(
                                        p,
                                        &n.scene.weather,
                                    )[3]
                                })
                    }
                    crate::restart_decisions::Choice::Place { position, .. } => {
                        100. - (position[0] - if human == 0 { 1 } else { 10 }).abs() as f64 * 10.
                            - (position[1] - 3).abs() as f64
                    }
                    _ => -1000.,
                };
                priority(b).total_cmp(&priority(a))
            });
            // Keep all marking alternatives and nearby defensive squares in a
            // bounded shortlist. The native reply, not this order, ranks them.
            let mut selected = Vec::new();
            selected.extend(
                choices
                    .iter()
                    .filter(|c| matches!(c, crate::restart_decisions::Choice::Skip))
                    .cloned(),
            );
            selected.extend(
                choices
                    .iter()
                    .filter(|c| matches!(c, crate::restart_decisions::Choice::Cover { .. }))
                    .take(32)
                    .cloned(),
            );
            selected.extend(
                choices
                    .into_iter()
                    .filter(|c| matches!(c, crate::restart_decisions::Choice::Place { .. }))
                    .take(15),
            );
            let mut partials = vec![];
            let mut completions = vec![];
            for choice in selected {
                if replays + 2 > options.replay_budget {
                    exhausted = true;
                    break;
                }
                replays += 1;
                let child = match advance(&n, Decision::Restart(choice), human, baseline) {
                    Ok(v) => v,
                    Err(e) => {
                        rejected += 1;
                        reasons.insert(e);
                        continue;
                    }
                };
                let key = serde_json::to_string(&(
                    child
                        .scene
                        .players
                        .iter()
                        .map(|p| (p.id, p.x, p.y))
                        .collect::<Vec<_>>(),
                    &child.context.restarts[human as usize].corner_cover,
                    child
                        .context
                        .restarts
                        .iter()
                        .find_map(|r| r.phase.as_ref())
                        .map(|p| p.move_count),
                ))
                .unwrap();
                if !seen.insert(key) {
                    continue;
                }
                let completed = if child.complete {
                    child.clone()
                } else {
                    replays += 1;
                    match advance(
                        &child,
                        Decision::Restart(crate::restart_decisions::Choice::Skip),
                        human,
                        baseline,
                    ) {
                        Ok(v) => v,
                        Err(e) => {
                            rejected += 1;
                            reasons.insert(e);
                            continue;
                        }
                    }
                };
                partials.push(child);
                completions.push(completed);
            }
            let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
            let evaluated = assess_finalists_with_ai(
                completions,
                baseline,
                human,
                options.priority,
                workers,
                Some(ai),
            );
            for (child, completed) in partials.into_iter().zip(evaluated) {
                if !child.complete {
                    next.push((child, completed.1.clone(), completed.2.clone()));
                }
                ranked.push(completed);
            }
            sort_ranked(&mut ranked, baseline, human);
            ranked.truncate(options.results.max(12));
            if exhausted {
                break;
            }
        }
        sort_ranked(&mut next, baseline, human);
        next.truncate(options.beam_width.min(8));
        frontier = next.into_iter().map(|r| r.0).collect();
        sort_ranked(&mut ranked, baseline, human);
        ranked.truncate(options.results.max(8));
        if exhausted || frontier.is_empty() {
            break;
        }
    }
    sort_ranked(&mut ranked, baseline, human);
    let mut unique = BTreeSet::new();
    ranked.retain(|(n, _, _)| unique.insert(simplify::key(&n.steps)));
    ranked.truncate(options.results);
    Ok(Evaluation {cache_hit:false,elapsed_ms:0,priority:options.priority,human_team:human,
        initial_points:baseline.restarts[human as usize].turns_remaining,initial_phase:Some("corner".into()),
        lines:ranked.into_iter().map(|(n,valuation,opponent_reply)|Line {corner_attack:None,
            positional_xp_gain:opponent_reply.as_ref().map_or(0.,|r|r.positional_xp_gain),
            defensive_priority:true,reply_goal_risk_upper_bound:opponent_reply.as_ref().map_or(1.,Reply::native_goal_risk_upper_bound),
            steps:n.steps,score:valuation.total(),goals:[0.,0.],ball_owner:n.owner,
            stop:n.stop.unwrap_or("Opponent corner").into(),complete:n.complete,valuation,opponent_reply,
        }).collect(),replays,tactical_replays:replays,positioning_replays:0,simplification_replays:0,
        finishing_replays:0,continuation_replays:0,continuation_reviews:0,rejected_replays:rejected,
        red_card_exclusions:0,rejected_reasons:reasons.into_iter().collect(),pruned:0,budget_exhausted:exhausted,
        warnings:vec!["Defensive corner search completes every tested setup and replays the captured attacking AI before pruning. Known non-scoring replies rank first; missing coverage remains unknown.".into(),
            "Bounded search of legal marking and placement alternatives; this is the best explored setup, not a proof that every possible defense was tested. Recommendations are previews; make the placements in the game.".into()]})
}
