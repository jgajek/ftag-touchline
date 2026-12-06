//! Experimental exact reuse across reserve preferences, outside product search.
//! Cut before the first observed selector disagreement or full-match review.
//! Earlier requests agree for both preferences; allows() is preference-neutral.
use super::*;

pub struct ReservePrepared {prepared:Prepared,reserve:Option<Prefix>}
pub struct ReserveReuse {
    pub prepared:Prepared,pub skipped_decisions:usize,pub skipped_reported_forecasts:usize,
    pub remaining_control_forecasts:usize,
}
pub fn prepare_reserve_source(initial:&State,rules:&Rules,plan:&Policy,requested:Objectives)->Result<ReservePrepared> {
    let mut prefix=None;let mut reserve=None;
    let control=run_inner(initial,rules,plan,requested,false,None,Some(&mut prefix),true,Some(&mut reserve))?;
    Ok(ReservePrepared{prepared:Prepared{control,prefix},reserve})
}
impl Prepared {
    /// Reuse only an existing root whose whole preceding query history agrees
    /// across reserve preferences. Never collect another prefix on this path.
    pub fn alternate_reserve_root(&self,initial:&State,rules:&Rules,plan:&Policy)->Result<Option<Prepared>> {
        if plan.label.len()>1000 {return Err("Invalid reserve-reuse policy label".into());}
        let Some(prefix)=&self.prefix else{return Ok(None);};
        if prefix.reserve_choice_opportunity || self.control.game.reserve_quality_opportunity() {return Ok(None);}
        let Some(management)=prefix.plan.management.alternate_reserve_choice() else{return Ok(None);};
        let mut expected_plan=prefix.plan.clone();expected_plan.management=management;expected_plan.label=plan.label.clone();
        let mut expected_rules=prefix.rules.clone();expected_rules.management[0]=management;
        if crate::match_checkpoint::state_digest(initial)?!=crate::match_checkpoint::state_digest(&prefix.initial)?
            || serde_json::to_vec(plan).unwrap()!=serde_json::to_vec(&expected_plan).unwrap()
            || serde_json::to_vec(rules).unwrap()!=serde_json::to_vec(&expected_rules).unwrap() {
            return Err("Reserve-root reuse requires the identical kickoff and alternate incoming preference".into());
        }
        let mut resume=prefix.clone();resume.rules=rules.clone();resume.plan=plan.clone();
        Ok(Some(Prepared{control:self.control.clone(),prefix:Some(resume)}))
    }
}
impl ReservePrepared {
    pub fn prepared(&self)->&Prepared {&self.prepared}
    /// This Rust-owned prefix cannot be rebound to another setup, local policy,
    /// native AI, initial RNG, rest timing or opponent rule. Labels are display.
    /// No eligible cut means unknown reuse applicability, not a free result.
    pub fn prepare_alternate(&self,rules:&Rules,plan:&Policy,requested:Objectives)->Result<Option<ReserveReuse>> {
        requested.validate()?;
        if plan.label.len()>1000 {return Err("Invalid reserve-reuse policy label".into());}
        let Some(prefix)=&self.reserve else{return Ok(None);};
        let management=prefix.plan.management.alternate_reserve_choice().ok_or("Reserve reuse requires a timed rest policy")?;
        let mut expected_plan=prefix.plan.clone();expected_plan.management=management;expected_plan.label=plan.label.clone();
        let mut expected_rules=prefix.rules.clone();expected_rules.management[0]=management;
        if serde_json::to_vec(plan).unwrap()!=serde_json::to_vec(&expected_plan).unwrap()
            || serde_json::to_vec(rules).unwrap()!=serde_json::to_vec(&expected_rules).unwrap() {
            return Err("Reserve reuse permits only the alternate incoming preference".into());
        }
        let skipped=prefix.audit.decision_forecasts+prefix.audit.review_forecasts+prefix.audit.execution_forecasts;
        let mut resume=prefix.clone();resume.rules=rules.clone();resume.plan=plan.clone();
        let mut next=None;
        let control=run_inner(&resume.initial,rules,plan,requested,false,Some(&resume),Some(&mut next),true,None)?;
        let remaining=control.game.replays.checked_sub(skipped).ok_or("Invalid reserve-prefix forecast ledger")?;
        Ok(Some(ReserveReuse{prepared:Prepared{control,prefix:next},skipped_decisions:prefix.decisions,
            skipped_reported_forecasts:skipped,remaining_control_forecasts:remaining}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserve_reuse_rejects_different_timing_or_move_policy_at_the_private_cut() {
        let mut state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        crate::simulation_manager::tests::quality_candidates(&mut state.scene,&mut state.contact_context,0);
        let mut rules=Rules::default();rules.max_decisions=1;
        let management=crate::simulation_manager::Policy::Rest{earliest_minute:0,below_energy:65,minimum_gain:10,reserve_choice:Default::default()};
        rules.management[0]=management;
        let mut plan=Policy{label:"Source".into(),policy:rules.policies[0].clone(),objectives:rules.objectives[0],management};
        plan.policy.beam_width=1;plan.policy.max_actions=1;plan.policy.replay_budget=1;rules.policies[0]=plan.policy.clone();
        let source=prepare_reserve_source(&state,&rules,&plan,Default::default()).unwrap();assert!(source.reserve.is_some());
        let mut alternate=plan.clone();alternate.management=management.alternate_reserve_choice().unwrap();
        let mut changed=rules.clone();changed.management[0]=alternate.management;
        assert!(source.prepare_alternate(&changed,&alternate,Default::default()).unwrap().is_some());
        alternate.policy.replay_budget+=1;
        assert!(source.prepare_alternate(&changed,&alternate,Default::default()).is_err());
        alternate=plan.clone();alternate.management=crate::simulation_manager::Policy::Rest{earliest_minute:1,below_energy:65,minimum_gain:10,reserve_choice:crate::simulation_manager::ReserveChoice::Quality};
        changed.management[0]=alternate.management;
        assert!(source.prepare_alternate(&changed,&alternate,Default::default()).is_err());
        assert!(source.prepare_alternate(&rules,&plan,Default::default()).is_err());
    }
    #[test]
    fn existing_root_reuse_checks_history_kickoff_rules_and_only_alternate_preference() {
        let mut state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        crate::simulation_manager::tests::quality_candidates(&mut state.scene,&mut state.contact_context,0);
        let mut rules=Rules::default();rules.max_decisions=1;
        let management=crate::simulation_manager::Policy::Rest{earliest_minute:0,below_energy:65,minimum_gain:10,reserve_choice:Default::default()};
        rules.management[0]=management;rules.policies[0].beam_width=1;rules.policies[0].max_actions=1;rules.policies[0].replay_budget=1;
        let plan=Policy{label:"Source".into(),policy:rules.policies[0].clone(),objectives:rules.objectives[0],management};
        let source=prepare_reserve_source(&state,&rules,&plan,Default::default()).unwrap();
        // The collector provides a real initialized pre-query cut. This unit
        // checks binding guards; full-match/root eligibility is tested separately.
        let mut control=source.prepared.control.clone();control.game.reserve_choice_opportunity=false;
        let mut prepared=Prepared{control,prefix:source.reserve.clone()};
        assert!(!prepared.prefix.as_ref().unwrap().reserve_choice_opportunity);
        let mut alternate=plan.clone();alternate.management=management.alternate_reserve_choice().unwrap();
        let mut changed=rules.clone();changed.management[0]=alternate.management;
        assert!(prepared.alternate_reserve_root(&state,&changed,&alternate).unwrap().is_some());
        let mut other=state.clone();other.contact_context.game.duration=1.;
        assert!(prepared.alternate_reserve_root(&other,&changed,&alternate).is_err());
        assert!(prepared.alternate_reserve_root(&state,&rules,&plan).is_err());
        let mut wrong=changed.clone();wrong.max_decisions+=1;
        assert!(prepared.alternate_reserve_root(&state,&wrong,&alternate).is_err());
        prepared.prefix.as_mut().unwrap().reserve_choice_opportunity=true;
        assert!(prepared.alternate_reserve_root(&state,&changed,&alternate).unwrap().is_none());
        prepared.prefix.as_mut().unwrap().reserve_choice_opportunity=false;prepared.control.game.reserve_choice_opportunity=true;
        assert!(prepared.alternate_reserve_root(&state,&changed,&alternate).unwrap().is_none());
        prepared.prefix=None;assert!(prepared.alternate_reserve_root(&state,&changed,&alternate).unwrap().is_none());
    }
}
