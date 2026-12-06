//! One whole-match alternative to locally greedy XP decisions after a poor result.
//! Keep the opponent-specific squad/shape; balance play and protect a late lead.
use crate::{format::Result,simulation_search::{self,Search},simulation_adversarial::Strategy,
    simulation_manager::Policy,turn_search::Priority,score_tactics::ScoreTactics};
pub(super) fn proposal(search:&Search)->Result<Option<Strategy>> {
    if search.scenario_count!=1 || search.scoring_objectives.winning<=0. {return Ok(None);}
    let Some(index)=simulation_search::ranked(&search.evaluations).first().copied() else{return Ok(None);};
    let e=&search.evaluations[index];
    if !e.complete || e.invalid.is_some() || e.outcomes.len()!=1 || e.strategy.policy.priority!=Priority::PositionalXp {return Ok(None);}
    let outcome=&e.outcomes[0];
    if !outcome.complete || outcome.failure.is_some() || outcome.benefits[0]>=3. {return Ok(None);}
    let mut alternative=e.strategy.clone();
    alternative.policy.priority=Priority::Balanced;alternative.policy.conditional_search=None;
    alternative.policy.score_tactics=Some(ScoreTactics{after_minute:60,minimum_lead:1,priority:Priority::Energy});
    alternative.management=Policy::Preserve;
    alternative.label.push_str(" / balanced play for full-match training objectives");
    let key=simulation_search::key(&alternative)?;
    if search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).ok().as_ref()==Some(&key)) {return Ok(None);}
    Ok(Some(alternative))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets_unwon_xp_play_without_changing_squad_shape_or_objectives() {
        let mut s=super::super::tests::search();let e=&mut s.evaluations[0];
        e.strategy.policy.priority=Priority::PositionalXp;e.outcomes[0].benefits[0]=0.;
        let original=e.strategy.clone();let p=proposal(&s).unwrap().unwrap();
        assert_eq!(serde_json::to_vec(&original.lineup).unwrap(),serde_json::to_vec(&p.lineup).unwrap());
        assert_eq!(serde_json::to_vec(&original.edits).unwrap(),serde_json::to_vec(&p.edits).unwrap());
        assert_eq!(serde_json::to_vec(&original.objectives).unwrap(),serde_json::to_vec(&p.objectives).unwrap());
        assert_eq!(p.policy.priority,Priority::Balanced);assert_eq!(p.management,Policy::Preserve);
        assert_eq!(p.policy.score_tactics.unwrap().priority,Priority::Energy);
        s.evaluations[0].outcomes[0].benefits[0]=3.;assert!(proposal(&s).unwrap().is_none());
        s.evaluations[0].outcomes[0].benefits[0]=0.;s.scoring_objectives.winning=0.;assert!(proposal(&s).unwrap().is_none());
        s.scoring_objectives.winning=1.;let mut tried=s.evaluations[0].clone();tried.strategy=p;s.evaluations.push(tried);
        assert!(proposal(&s).unwrap().is_none());
    }
}
