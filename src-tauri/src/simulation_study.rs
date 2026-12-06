//! Common-RNG, bounded full-match experiments. Only completed games can win.
use crate::{
    format::Result,
    simulation::{self, Report, Rules, State},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, time::Instant};

#[derive(Serialize, Deserialize)]
pub struct Candidate {
    pub label: String,
    pub state: State,
    pub rules: Rules,
}
#[derive(Clone, Serialize)]
pub struct Trial {
    pub label: String,
    pub score: [f32; 2],
    #[serde(skip_serializing_if="Option::is_none")]
    pub cup_result:Option<crate::cup_match::Outcome>,
    pub complete: bool,
    pub stop: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<crate::simulation_failure::Failure>,
    pub decisions: usize,
    pub replays: usize,
    pub elapsed_ms: u64,
    pub reused_trial: Option<usize>,
    pub goal_difference: f32,
    pub final_squad_energy: f64,
    pub injury_days: f32,
    pub red_cards: u32,
    pub utility: f64,
    pub actions: BTreeMap<String, usize>,
    pub metrics: [crate::simulation_metrics::TeamMetrics; 2],
    pub benefits: [f64; 11],
}
#[derive(Serialize)]
pub struct Study {
    pub perspective: u8,
    pub trials: Vec<Trial>,
    pub selected: Option<usize>,
    pub best_match: Option<Report>,
    pub warnings: Vec<String>,
    pub pareto_front: Vec<usize>,
}
/// Each candidate is cloned by run; trials cannot consume each other's RNG.
/// Identical state+policy inputs reuse a completed computation. Ranking is
/// explicitly seed-specific; it is not a win probability or global optimum.
pub fn compare(candidates: &[Candidate], perspective: u8) -> Result<Study> {
    if perspective > 1 || candidates.is_empty() || candidates.len() > 64 {
        return Err("Choose 1–64 simulation candidates and perspective 0 or 1".into());
    }
    let mut trials: Vec<Trial> = vec![];
    let mut seen: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
    let mut selected = None;
    let mut best_match = None;
    for candidate in candidates {
        let input =
            serde_json::to_vec(&(&candidate.state, &candidate.rules)).map_err(|e| e.to_string())?;
        let key = Sha256::digest(input).to_vec();
        if let Some(&previous) = seen.get(&key) {
            let mut trial = trials[previous].clone();
            trial.label = candidate.label.clone();
            trial.reused_trial = Some(previous);
            trial.elapsed_ms = 0;
            trials.push(trial);
            continue;
        }
        let start = Instant::now();
        let report = simulation::run(&candidate.state, &candidate.rules)?;
        let side = report
            .state
            .sides
            .iter()
            .position(|s| *s == perspective)
            .unwrap();
        let own = report.state.contact_context.restarts[side]
            .roster
            .as_ref()
            .unwrap();
        let mut energy = 0.;
        let mut days = 0.;
        for (id, player) in own.players.iter().enumerate() {
            let runtime = own
                .active
                .iter()
                .chain(&own.changed)
                .chain(&own.disabled)
                .find(|m| m.manage_id as usize == id);
            energy += runtime
                .map(|r| r.energy as f64)
                .unwrap_or(player.required("energy")?.number()? as f64);
            days += player
                .member("trauma_recover")
                .map(|v| v.number())
                .transpose()?
                .unwrap_or(0.);
        }
        let reds = report.state.contact_context.game.teams[side].red_cards;
        let diff = report.score[perspective as usize] - report.score[1 - perspective as usize];
        let result=crate::cup_match::result_points(report.score,report.cup_result.as_ref(),perspective as usize);
        let own_metrics = &report.metrics[perspective as usize];
        // A candidate's internal preferences are part of its policy, never
        // permission to change the experiment's evaluation objective.
        let utility = own_metrics.utility(
            &candidates[0].rules.objectives[perspective as usize],
            result,
        );
        let benefits = own_metrics.benefits(result);
        let mut actions = BTreeMap::new();
        for event in &report.events {
            if event.team == perspective {
                *actions.entry(event.step.action.clone()).or_insert(0) += 1;
            }
        }
        let trial = Trial {
            label: candidate.label.clone(),
            score: report.score,
            cup_result:report.cup_result.clone(),
            complete: report.complete,
            stop: report.stop.clone(),
            failure: report.failure.clone(),
            decisions: report.decisions,
            replays: report.replays,
            elapsed_ms: start.elapsed().as_millis() as u64,
            reused_trial: None,
            goal_difference: diff,
            final_squad_energy: energy,
            injury_days: days,
            red_cards: reds,
            utility,
            actions,
            benefits,
            metrics: report.metrics.clone(),
        };
        if report.complete && selected.is_none_or(|i: usize| utility > trials[i].utility) {
            selected = Some(trials.len());
            best_match = Some(report);
        }
        seen.insert(key, trials.len());
        trials.push(trial);
    }
    let pareto_front = (0..trials.len())
        .filter(|&i| {
            trials[i].complete
                && !(0..trials.len()).any(|j| {
                    trials[j].complete
                        && crate::simulation_metrics::dominates(
                            &trials[j].benefits,
                            &trials[i].benefits,
                        )
                })
        })
        .collect();
    Ok(Study { perspective, trials, selected, best_match, pareto_front, warnings: vec![
        "Best completed candidate under the supplied seeds and bounded policies; not a proven global optimum.".into(),
        "Compare across additional captured RNG checkpoints before generalizing a policy.".into(),
    ] })
}
