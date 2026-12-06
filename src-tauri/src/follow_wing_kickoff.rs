//! One role-aware preparation comparison after the existing refinements.
use super::{Evaluator,ResultSet,ManagerReview};
use crate::{format::Result,simulation::{State,Rules,Objectives},simulation_search};
pub fn compare(states:&[State],result:&mut ResultSet,rules:&Rules,weights:&Objectives,budget:usize,evaluator:&mut Evaluator)->Result<Option<ManagerReview>> {
    if states.len()!=1 || result.search.scenario_count!=1 || result.search.matches>=budget {return Ok(None);}
    let Some(&index)=simulation_search::ranked(&result.search.evaluations).first() else{return Ok(None)};
    if !result.search.evaluations[index].complete {return Ok(None);}
    let model=crate::formation_kickoff::propose_wing_pair(&states[0],&result.search.evaluations[index].strategy,1)?;
    let mut candidates=vec![];let mut explanations=vec![];
    for p in model.proposals {
        let key=simulation_search::key(&p.strategy)?;
        if !result.search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).ok().as_ref()==Some(&key)) {
            explanations.push(format!("{} receives kickoff in the winger's specialist zone; {} moves centrally. The opening flank run is legal against this opposing formation.",p.winger_name,p.provider_name));
            candidates.push(p.strategy);
        }
    }
    if candidates.is_empty(){return Ok(None);}
    #[cfg(feature="possession-cache-isolation")]
    let outcome={
        // Share the existing single optional replay slot; do not evict the
        // four ordinary preparations or add another persistent cache.
        let mut cache=evaluator.tactical_cache.take().unwrap_or_else(||Box::new(Evaluator{single_entry:true,..Default::default()}));
        let outcome=super::manager_changes::compare_proposals(states,result,rules,weights,budget,&mut cache,candidates);
        evaluator.work=std::mem::take(&mut cache.work);
        for (key,profile) in cache.observations.drain(..).rev(){evaluator.remember_observation(key,profile);}
        evaluator.tactical_cache=Some(cache);outcome
    };
    #[cfg(not(feature="possession-cache-isolation"))]
    let outcome=super::manager_changes::compare_proposals(states,result,rules,weights,budget,evaluator,candidates);
    let mut report=outcome?;
    if let Some(report)=&mut report {
        for (trial,explanation) in report.trials.iter_mut().zip(explanations) {
            trial.reason=if trial.complete {explanation}else{format!("{explanation} {}",trial.reason)};
        }
    }
    Ok(report)
}
