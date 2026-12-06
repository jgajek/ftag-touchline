//! score_params(use_top=1,use_df_preset=0) and actual eval_score top facts.
use crate::{
    format::Result,
    formation::{ScoreParameters, TopEvaluation},
    formation_analysis,
    formation_qualification::{self, Definition},
    formation_threat::{self, Selected},
    roster::{Capture, Value},
};
use serde::Serialize;
#[derive(Debug, Serialize)]
pub struct Parameters {
    pub scores: ScoreParameters,
    pub power: f32,
    pub club_power: f32,
    pub club_qualified: bool,
    pub definition: Definition,
    pub attacks: Option<formation_analysis::AttackAnalysis>,
    pub threats: Selected,
    pub evaluations: Vec<Option<TopEvaluation>>,
}
fn field<'a>(roster: &'a Capture, key: &str) -> Option<&'a Value> {
    roster
        .team_fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
}
fn national_power(roster: &Capture) -> Result<Option<f32>> {
    field(roster, "national_power")
        .map(|v| {
            if matches!(v, Value::Null) {
                Ok(0.)
            } else {
                v.number()
            }
        })
        .transpose()
}
pub fn top(
    roster: &Capture,
    candidates: &[usize],
    opponent: Option<&Capture>,
) -> Result<Parameters> {
    top_with_config(roster, candidates, opponent, false)
}
/// setup_placement uses campaign config; match repair uses its retained config.
pub(crate) fn top_with_config(
    roster: &Capture, candidates: &[usize], opponent: Option<&Capture>, setup: bool,
) -> Result<Parameters> {
    let context = roster
        .formation_context
        .as_ref()
        .ok_or("Top formation context was not captured; refresh the running game")?;
    if candidates
        .iter()
        .enumerate()
        .any(|(i, id)| *id >= roster.players.len() || candidates[..i].contains(id))
    {
        return Err("Invalid native top parameter candidates".into());
    }
    let definition =
        formation_qualification::definition(context.nation_universal, context.nation_intercept);
    let national = national_power(roster)?;
    let club_power =
        formation_qualification::team_power(Some(&roster.players), national, context.global_hard)?;
    let club_qualified = formation_qualification::is_top_club(
        club_power,
        field(roster, "trophy").is_some_and(Value::truthy),
    );
    let mut scores = ScoreParameters {
        match_id: roster
            .match_id
            .clone()
            .ok_or("Missing native top competition")?,
        use_top: true,
        ..Default::default()
    };
    let mut power = 10.;
    let mut attacks = None;
    let mut threats = Selected::default();
    let mut opponent_skills = formation_analysis::Skills::default();
    if let Some(opponent) = opponent {
        power = formation_qualification::team_power(
            Some(&roster.players),
            national,
            if setup { context.global_hard } else { context.repair_hard },
        )?;
        opponent_skills = formation_analysis::skill_threat(&opponent.players)?;
        let attack = formation_analysis::attack_type(&opponent.players)?;
        if matches!(
            attack.defense_type.as_deref(),
            Some("flank_run_df" | "head_play_df" | "far_pass_flank_run_df")
        ) {
            scores.bump_ld = attack.positions.flank[1] != 0.;
            scores.bump_rd = attack.positions.flank[5] != 0.;
        }
        scores.bump_head_play = attack.defense_type.as_deref() == Some("head_play_df");
        let selected: Vec<_> = candidates
            .iter()
            .map(|id| roster.players[*id].clone())
            .collect();
        threats = formation_threat::select(&selected, &opponent.players, &scores.match_id)?;
        attacks = Some(attack);
    }
    let mut evaluations = vec![];
    for (id, campaign_id) in candidates.iter().enumerate() {
        let player = &roster.players[*campaign_id];
        // score_params retrieves top_def even when test_top_club.r is false.
        // Qualification must therefore NOT be gated by club_qualified.
        let footballer_is_top =
            formation_qualification::top_footballer(player, power, definition)?.is_some();
        let goalkeeper_threat = if footballer_is_top && player.basic_class()? == 0 {
            formation_analysis::goalkeeper_threat(player, &opponent_skills)?
        } else {
            0.
        };
        let priority_role = threats
            .priority
            .iter()
            .find(|p| p.player == id)
            .map(|p| p.role as u8);
        evaluations.push(Some(TopEvaluation {
            footballer_is_top,
            goalkeeper_threat,
            priority_role,
        }));
    }
    Ok(Parameters {
        scores,
        power,
        club_power,
        club_qualified,
        definition,
        attacks,
        threats,
        evaluations,
    })
}
