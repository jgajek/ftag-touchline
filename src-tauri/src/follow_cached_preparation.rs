//! One preparation owner per bounded cache entry; early collection is opt-in.
use super::*;
pub(super) enum CachedPreparation {
    Normal(follow_simulation::Prepared),
    #[cfg(feature="reserve-early-reuse")]
    Early(Box<follow_simulation::ReservePrepared>),
}
impl std::ops::Deref for CachedPreparation {
    type Target=follow_simulation::Prepared;
    fn deref(&self)->&Self::Target {match self {
        Self::Normal(p)=>p,
        #[cfg(feature="reserve-early-reuse")]
        Self::Early(p)=>p.prepared(),
    }}
}
impl CachedPreparation {
    pub(super) fn collect(state:&State,rules:&Rules,plan:&Policy,weights:Objectives)->Result<Self> {
        #[cfg(feature="reserve-early-reuse")]
        if plan.management.alternate_reserve_choice().is_some() {
            return follow_simulation::prepare_reserve_source(state,rules,plan,weights).map(|p|Self::Early(Box::new(p)));
        }
        follow_simulation::prepare_to_review(state,rules,plan,weights).map(Self::Normal)
    }
}
pub(super) struct Reuse {
    pub prepared:follow_simulation::Prepared,
    pub skipped_reported_forecasts:usize,pub remaining_control_forecasts:usize,
    #[cfg(feature="reserve-root-reuse")]
    pub early:bool,
}
#[cfg(feature="reserve-root-reuse")]
impl Evaluator {
    pub(super) fn reserve_preparation(&self,state:&State,rules:&Rules,plan:&Policy,weights:Objectives)->Result<Option<Reuse>> {
        let Some(alternate)=plan.management.alternate_reserve_choice() else{return Ok(None);};
        let mut source_rules=rules.clone();source_rules.management[0]=alternate;
        let source_key=prepared_key(state,&source_rules)?;
        let Some(source)=self.entries.iter().find(|e|e.key==source_key) else{return Ok(None);};
        // The complete deployed state and every other rule remain in the key.
        // This fast path does no match work when unavailable or mismatched.
        if let Some(prepared)=source.prepared.alternate_reserve_root(state,rules,plan).ok().flatten() {
            return Ok(Some(Reuse{skipped_reported_forecasts:prepared.control().game.replays,prepared,
                remaining_control_forecasts:0,early:false}));
        }
        #[cfg(feature="reserve-early-reuse")]
        if let CachedPreparation::Early(source)=&source.prepared {
            // Errors may follow real resumed work. Propagate them as unknown;
            // never silently execute another uncharged full control.
            if let Some(reused)=source.prepare_alternate(rules,plan,weights)? {
                return Ok(Some(Reuse{prepared:reused.prepared,skipped_reported_forecasts:reused.skipped_reported_forecasts,
                    remaining_control_forecasts:reused.remaining_control_forecasts,early:true}));
            }
        }
        #[cfg(not(feature="reserve-early-reuse"))]
        let _=weights;
        Ok(None)
    }
}
#[cfg(all(test,feature="reserve-early-reuse"))]
mod tests {
    use super::*;
    #[test]
    fn early_cache_reuses_real_query_cut_without_promoting_incomplete_outcomes() {
        let mut state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        crate::simulation_manager::tests::quality_candidates(&mut state.scene,&mut state.contact_context,0);
        let frozen=crate::match_checkpoint::state_digest(&state).unwrap();
        let mut strategy=Strategy{label:"Unknown rest source".into(),policy:crate::turn_search::Options{
            beam_width:1,max_actions:1,replay_budget:1,..Default::default()},objectives:Default::default(),
            management:crate::simulation_manager::Policy::Rest{earliest_minute:0,below_energy:65,minimum_gain:10,reserve_choice:Default::default()},
            lineup:None,edits:vec![],talks:None};
        let rules=Rules{max_decisions:1,..Default::default()};let weights=Objectives::default();
        let mut evaluator=Evaluator::default();let mut used=0;
        let source=evaluator.evaluate_remaining(std::slice::from_ref(&state),strategy.clone(),0,&rules,&weights,&mut used,10).unwrap();
        assert!(!source.complete && source.worst_utility.is_none());
        strategy.management=strategy.management.alternate_reserve_choice().unwrap();
        for _ in 0..2 {
            let target=evaluator.evaluate_remaining(std::slice::from_ref(&state),strategy.clone(),0,&rules,&weights,&mut used,10).unwrap();
            assert!(!target.complete && target.worst_utility.is_none());
        }
        assert_eq!(evaluator.work.reserve_early_prefix_hits,1);
        assert_eq!(evaluator.work.reserve_control_continuations,1);
        assert_eq!(evaluator.work.completed_cache_hits,0);assert_eq!(evaluator.work.unmeasured_reserve_failures,0);
        assert_eq!(used,2);assert_eq!(evaluator.entries.len(),2);
        assert_eq!(frozen,crate::match_checkpoint::state_digest(&state).unwrap());
    }
}
