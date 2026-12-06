//! Lossless portable continuation inputs for whole-match decision comparisons.
//! This is an explicit offline checkpoint, not an inference from a live capture.
use crate::{format::Result,simulation::{self,State,Rules,Objectives},simulation_metrics::{MetricBasis,TeamMetrics},
    match_policy::Policy,roster::Value};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};

#[derive(Clone,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Competition { League {id:String}, Cup }
#[derive(Clone,Copy,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ManagerObservation { Managed, Unmanaged, PostHalftimeApplied }
#[derive(Clone,Copy,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum XpScope { WholeMatch, ContinuationOnly }
impl XpScope {pub fn is_whole(&self)->bool {*self==Self::WholeMatch}}
#[derive(Clone,Serialize)]
pub struct ComparisonMetrics {pub metrics:[TeamMetrics;2],pub xp_scope:XpScope}
fn required_prefix<'de,D:serde::Deserializer<'de>>(d:D)->std::result::Result<Option<[f64;2]>,D::Error> {
    Option::<[f64;2]>::deserialize(d)
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerCache {id:u32,ability:Option<Value>,pressing_known:bool}

/// Required fields deliberately have no serde defaults. An ordinary captured
/// State does not establish absent manager/fixture facts or zero prefix XP.
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    version:u8,
    current:State,
    caches:Vec<PlayerCache>,
    competition:Competition,
    manager:ManagerObservation,
    rules:Rules,
    plan:Policy,
    requested:Objectives,
    basis:MetricBasis,
    #[serde(deserialize_with="required_prefix")]
    prefix_xp:Option<[f64;2]>,
    origin_binding:String,
    binding:String,
}
fn digest<T:Serialize>(value:&T)->Result<String> {
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(value).map_err(|e|e.to_string())?)))
}
fn caches(state:&State)->Vec<PlayerCache> {
    state.contact_context.players.iter().map(|(&id,p)|PlayerCache{id,ability:p.ability_state.clone(),pressing_known:p.pressing_cache_known}).collect()
}
/// Includes private execution caches that ordinary State serialization omits.
pub fn state_digest(state:&State)->Result<String> {digest(&(state,caches(state)))}
fn descendant(start:&crate::draw_forecast::Generator,end:&crate::draw_forecast::Generator)->Result<()> {
    start.validate()?;end.validate()?;
    let count=end.index.wrapping_sub(start.index);
    if start.seed!=end.seed || count>1_000_000 {return Err("Checkpoint random source belongs to a different match epoch".into());}
    let mut replay=start.clone();for _ in 0..count {replay.next();}
    if &replay!=end {return Err("Checkpoint random source is not a continuation of the prepared match".into());}
    Ok(())
}
fn facts(state:&State,competition:&Competition,manager:ManagerObservation)->Result<()> {
    match competition {
        Competition::Cup=>{state.cup.as_ref().ok_or("Missing explicit cup fixture")?.validate()?;},
        Competition::League{id}=>{
            if !matches!(id.as_str(),"amateur"|"third"|"second"|"first"|"premier") || state.cup.is_some() {
                return Err("Invalid explicit league competition".into());
            }
            if state.contact_context.restarts.iter().any(|r|r.roster.as_ref().and_then(|r|r.match_id.as_deref())!=Some(id)) {
                return Err("League facts do not match captured squads".into());
            }
        }
    }
    if matches!(manager,ManagerObservation::Managed)!=state.manager_motivation.is_some() {
        return Err("Manager observation does not match checkpoint state".into());
    }
    if matches!(manager,ManagerObservation::PostHalftimeApplied)
        && !state.contact_context.turn_state.as_ref().is_some_and(|t|t.period==2 && !t.terminated) {
        return Err("Past manager history may only be omitted in an active second half".into());
    }
    Ok(())
}
impl Checkpoint {
    pub fn capture(initial:&State,current:&State,rules:&Rules,plan:&Policy,requested:Objectives,
        competition:Competition,manager:ManagerObservation,prefix_xp:[f64;2])->Result<Self> {
        simulation::validate(initial,rules)?;simulation::validate(current,rules)?;
        facts(initial,&competition,manager)?;facts(current,&competition,manager)?;
        if digest(&initial.cup.as_ref().map(|c|(&c.competition,&c.fixture,c.setup_clubs)))?
            !=digest(&current.cup.as_ref().map(|c|(&c.competition,&c.fixture,c.setup_clubs)))? {
            return Err("Checkpoint cup fixture changed during the match".into());
        }
        let basis=MetricBasis::capture(initial)?;basis.validate_rosters(current)?;
        descendant(&initial.draw_snapshot.generator,&current.draw_snapshot.generator)?;
        descendant(&initial.contact_context.campaign_generator,&current.contact_context.campaign_generator)?;
        let a=initial.native_ai_snapshot.as_ref().ok_or("Missing initial native AI")?;
        let b=current.native_ai_snapshot.as_ref().ok_or("Missing current native AI")?;
        descendant(&a.generator,&b.generator)?;
        let mut out=Self{version:2,current:current.clone(),caches:caches(current),competition,manager,
            rules:rules.clone(),plan:plan.clone(),requested,basis,prefix_xp:Some(prefix_xp),origin_binding:state_digest(initial)?,binding:String::new()};
        out.validate_contents()?;out.binding=out.content_digest()?;Ok(out)
    }
    /// Same original metric basis and complete execution facts, but no claim
    /// about unobserved earlier XP. Only comparisons may use this frame.
    pub fn capture_with_unknown_prefix(initial:&State,current:&State,rules:&Rules,plan:&Policy,requested:Objectives,
        competition:Competition,manager:ManagerObservation)->Result<Self> {
        let mut out=Self::capture(initial,current,rules,plan,requested,competition,manager,[0.;2])?;
        out.version=3;out.prefix_xp=None;out.validate_contents()?;out.binding=out.content_digest()?;Ok(out)
    }
    /// A live original-to-current basis is accepted only from the sealed,
    /// fixture-bound ledger. Manager effects must already be captured in the
    /// players; no halftime boundary or new talk may remain in this horizon.
    pub fn capture_live_comparison(current:&State,ledger:&crate::match_ledger::Ledger,
        fixture:&crate::live_fixture::Observation,rules:&Rules,plan:&Policy,requested:Objectives)->Result<Self> {
        let (basis,origin_binding,prefix_xp)=ledger.continuation_basis(current,fixture)?;
        let competition=if fixture.fixture()?.is_some() {Competition::Cup}else{Competition::League{id:fixture.competition().into()}};
        let expected=fixture.for_state(current)?;
        if digest(&expected)?!=digest(&current.cup)? {return Err("Live continuation cup facts differ from the observed fixture".into());}
        let mut out=Self{version:3,current:current.clone(),caches:caches(current),competition,
            manager:ManagerObservation::PostHalftimeApplied,rules:rules.clone(),plan:plan.clone(),requested,
            basis,prefix_xp,origin_binding,binding:String::new()};
        out.validate_contents()?;out.binding=out.content_digest()?;Ok(out)
    }
    fn content_digest(&self)->Result<String> {
        digest(&(self.version,&self.current,&self.caches,&self.competition,self.manager,&self.rules,&self.plan,self.requested,&self.basis,self.prefix_xp,&self.origin_binding))
    }
    fn validate_contents(&self)->Result<()> {
        if !matches!(self.version,2|3) || self.version==2 && self.prefix_xp.is_none()
            || self.origin_binding.len()!=64 || self.prefix_xp.iter().flatten().any(|x|!x.is_finite() || *x<0.) {
            return Err("Invalid checkpoint version or explicit XP ledger".into());
        }
        if matches!(self.manager,ManagerObservation::PostHalftimeApplied) && self.rules.halftime_motivation.is_some() {
            return Err("Post-halftime continuation cannot schedule another manager talk".into());
        }
        self.requested.validate()?;self.plan.objectives.validate()?;
        simulation::validate(&self.current,&self.rules)?;facts(&self.current,&self.competition,self.manager)?;
        self.basis.validate_rosters(&self.current)?;
        if self.rules.opponent!=simulation::Opponent::NativeAi
            || digest(&(&self.rules.policies[0],self.rules.objectives[0],self.rules.management[0]))?
                !=digest(&(&self.plan.policy,self.plan.objectives,self.plan.management))? {
            return Err("Checkpoint continuation rules differ from selected human plan".into());
        }
        let h=if self.current.draw_snapshot.human==[true,false] {0}
            else if self.current.draw_snapshot.human==[false,true] {1}
            else {return Err("Checkpoint requires one human opponent".into());};
        if self.current.sides[h]!=0 {return Err("Checkpoint human is not logical club zero".into());}
        let ai=self.current.native_ai_snapshot.as_ref().ok_or("Missing native AI continuation")?;ai.validate()?;
        if !ai.continuation_complete || !ai.warnings.is_empty() {return Err("Incomplete native AI continuation".into());}
        if self.caches.len()!=self.current.contact_context.players.len()
            || self.caches.iter().zip(&self.current.contact_context.players).any(|(cache,(&id,_))|cache.id!=id) {
            return Err("Checkpoint caches do not match captured player identities".into());
        }
        Ok(())
    }
    pub fn restore(&self)->Result<State> {
        self.validate_contents()?;
        if self.binding!=self.content_digest()? {return Err("Checkpoint contents changed after capture".into());}
        let mut state=self.current.clone();
        for cache in &self.caches {
            let p=state.contact_context.players.get_mut(&cache.id).unwrap();
            p.ability_state=cache.ability.clone();p.pressing_cache_known=cache.pressing_known;
        }
        Ok(state)
    }
    /// A frame cannot be reused after a live refresh, plan change or RNG step.
    pub fn restore_for(&self,current:&State,plan:&Policy)->Result<State> {
        let state=self.restore()?;
        if state_digest(&state)?!=state_digest(current)? || digest(&self.plan)?!=digest(plan)? {
            return Err("Checkpoint is stale or belongs to another match plan".into());
        }
        Ok(state)
    }
    pub fn rules(&self)->&Rules {&self.rules}
    pub fn requested(&self)->Objectives {self.requested}
    /// Stable across decisions, distinct for another prepared match or plan.
    pub fn review_epoch(&self)->Result<String> {
        self.restore()?;digest(&(&self.origin_binding,&self.plan,self.requested,&self.rules))
    }
    pub fn binding(&self)->&str {&self.binding}
    pub fn whole_metrics(&self,end:&State,tail_xp:[f64;2])->Result<[TeamMetrics;2]> {
        if self.prefix_xp.is_none() {return Err("Absolute whole-match XP is unknown; use explicitly scoped comparison metrics".into());}
        Ok(self.comparison_metrics(end,tail_xp)?.metrics)
    }
    /// Unknown prefix XP is a common additive constant under Objectives.
    /// Retain every other original-to-final component, especially the nonlinear
    /// injury floor. Continuation-only XP must never be reported as total XP.
    pub fn comparison_metrics(&self,end:&State,tail_xp:[f64;2])->Result<ComparisonMetrics> {
        self.restore()?;
        if tail_xp.iter().any(|x|!x.is_finite() || *x<0.) {return Err("Invalid continuation XP ledger".into());}
        let mut metrics=self.basis.between(end)?;
        for i in 0..2 {metrics[i].positional_xp=self.prefix_xp.map_or(0.,|p|p[i])+tail_xp[i];}
        Ok(ComparisonMetrics{metrics,xp_scope:if self.prefix_xp.is_some() {XpScope::WholeMatch}else{XpScope::ContinuationOnly}})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(State,Rules,Policy) {
        let mut state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        state.contact_context.players.values_mut().next().unwrap().pressing_cache_known=true;
        let rules=Rules::default();
        let plan=Policy{label:"Checkpoint tests".into(),policy:rules.policies[0].clone(),objectives:rules.objectives[0],management:rules.management[0]};
        (state,rules,plan)
    }
    fn checkpoint(s:&State,r:&Rules,p:&Policy)->Checkpoint {
        Checkpoint::capture(s,s,r,p,Objectives{winning:7.,..Default::default()},Competition::League{id:"amateur".into()},ManagerObservation::Unmanaged,[12.,4.]).unwrap()
    }
    #[test]
    fn portable_checkpoint_preserves_private_caches_and_separates_requested_weights() {
        let(s,r,p)=fixture();let frame=checkpoint(&s,&r,&p);
        let json=serde_json::to_value(&frame).unwrap();
        let frame:Checkpoint=serde_json::from_value(json.clone()).unwrap();
        assert_eq!(state_digest(&frame.restore_for(&s,&p).unwrap()).unwrap(),state_digest(&s).unwrap());
        assert_eq!(frame.requested().winning,7.);assert_eq!(frame.plan.objectives.winning,1.);
        let metrics=frame.whole_metrics(&s,[3.,2.]).unwrap();
        assert_eq!(metrics[0].positional_xp,15.);assert_eq!(metrics[1].positional_xp,6.);
        for field in ["competition","manager","prefix_xp","requested","caches"] {
            let mut missing=json.clone();missing.as_object_mut().unwrap().remove(field);
            assert!(serde_json::from_value::<Checkpoint>(missing).is_err(),"{field}");
        }
    }
    #[test]
    fn checkpoint_rejects_stale_generators_private_caches_plan_and_modified_ledger() {
        let(s,r,p)=fixture();let frame=checkpoint(&s,&r,&p);
        let mut changed=s.clone();changed.draw_snapshot.generator.next();
        assert!(frame.restore_for(&changed,&p).is_err());
        changed=s.clone();changed.contact_context.players.values_mut().next().unwrap().pressing_cache_known=false;
        assert!(frame.restore_for(&changed,&p).is_err());
        let mut other=p.clone();other.management=crate::simulation_manager::Policy::Preserve;
        assert!(frame.restore_for(&s,&other).is_err());
        let mut changed=frame.clone();changed.prefix_xp.as_mut().unwrap()[0]+=1.;assert!(changed.restore().is_err());
        changed=frame.clone();changed.caches[0].id+=1000;assert!(changed.restore().is_err());
        let mut wrong=s.clone();wrong.draw_snapshot.generator=crate::draw_forecast::Generator::from_native_seed(999);
        assert!(Checkpoint::capture(&s,&wrong,&r,&p,Objectives::default(),Competition::League{id:"amateur".into()},ManagerObservation::Unmanaged,[0.;2]).is_err());
        assert!(Checkpoint::capture(&s,&s,&r,&p,Objectives::default(),Competition::Cup,ManagerObservation::Unmanaged,[0.;2]).is_err());
        assert!(Checkpoint::capture(&s,&s,&r,&p,Objectives::default(),Competition::League{id:"amateur".into()},ManagerObservation::Managed,[0.;2]).is_err());
    }
    #[test]
    fn unknown_prefix_is_explicit_required_and_cannot_supply_absolute_metrics() {
        let(s,r,p)=fixture();
        let frame=Checkpoint::capture_with_unknown_prefix(&s,&s,&r,&p,Objectives::default(),Competition::League{id:"amateur".into()},ManagerObservation::Unmanaged).unwrap();
        let value=serde_json::to_value(&frame).unwrap();assert!(value["prefix_xp"].is_null());assert_eq!(value["version"],3);
        assert!(frame.whole_metrics(&s,[2.,3.]).is_err());
        let comparison=frame.comparison_metrics(&s,[2.,3.]).unwrap();assert!(matches!(comparison.xp_scope,XpScope::ContinuationOnly));assert_eq!(comparison.metrics[0].positional_xp,2.);
        let mut missing=value.clone();missing.as_object_mut().unwrap().remove("prefix_xp");assert!(serde_json::from_value::<Checkpoint>(missing).is_err());
        let mut legacy=value;legacy["version"]=serde_json::json!(2);let legacy:Checkpoint=serde_json::from_value(legacy).unwrap();assert!(legacy.restore().is_err());
        let known=checkpoint(&s,&r,&p);
        let legacy_digest=digest(&(known.version,&known.current,&known.caches,&known.competition,known.manager,&known.rules,&known.plan,known.requested,&known.basis,known.prefix_xp.unwrap(),&known.origin_binding)).unwrap();
        assert_eq!(known.binding,legacy_digest);
    }
    #[test]
    fn xp_common_prefix_cancels_without_replacing_the_original_injury_basis() {
        let(mut initial,r,p)=fixture();initial.contact_context.restarts[0].roster.as_mut().unwrap().players[0].put("trauma_recover",Value::Number(7.)).unwrap();
        let unknown=Checkpoint::capture_with_unknown_prefix(&initial,&initial,&r,&p,Objectives::default(),Competition::League{id:"amateur".into()},ManagerObservation::Unmanaged).unwrap();
        let mut a=initial.clone();let mut b=initial.clone();
        a.contact_context.restarts[0].roster.as_mut().unwrap().players[0].put("trauma_recover",Value::Number(4.)).unwrap();
        a.contact_context.restarts[0].roster.as_mut().unwrap().players[1].put("trauma_recover",Value::Number(5.)).unwrap();
        b.contact_context.restarts[0].roster.as_mut().unwrap().players[0].put("trauma_recover",Value::Number(8.)).unwrap();
        let ca=unknown.comparison_metrics(&a,[8.,2.]).unwrap();let cb=unknown.comparison_metrics(&b,[3.,4.]).unwrap();assert_eq!(ca.metrics[0].added_injury_days,5.);assert_eq!(cb.metrics[0].added_injury_days,1.);
        for prefix in [0.,1.,1000.,1_000_000.] {for xp_weight in [0.,1.,7.,20.] {
            let weights=Objectives{positional_xp:xp_weight,..Default::default()};
            let known=Checkpoint::capture(&initial,&initial,&r,&p,weights,Competition::League{id:"amateur".into()},ManagerObservation::Unmanaged,[prefix,2.*prefix]).unwrap();
            let ka=known.whole_metrics(&a,[8.,2.]).unwrap();let kb=known.whole_metrics(&b,[3.,4.]).unwrap();
            let delta=ca.metrics[0].utility(&weights,1.)-cb.metrics[0].utility(&weights,1.);
            let absolute=ka[0].utility(&weights,1.)-kb[0].utility(&weights,1.);assert!((delta-absolute).abs()<1e-8);
        }}
    }
    #[test]
    fn omitted_manager_history_is_restricted_to_an_active_second_half() {
        let(mut s,mut r,p)=fixture();
        assert!(facts(&s,&Competition::League{id:"amateur".into()},ManagerObservation::PostHalftimeApplied).is_err());
        s.contact_context.turn_state.as_mut().unwrap().period=2;
        assert!(facts(&s,&Competition::League{id:"amateur".into()},ManagerObservation::PostHalftimeApplied).is_ok());
        let mut frame=Checkpoint::capture(&s,&s,&r,&p,Objectives::default(),Competition::League{id:"amateur".into()},ManagerObservation::PostHalftimeApplied,[0.;2]).unwrap();
        r.halftime_motivation=Some(crate::manager_motivation::Kind::Yell);frame.rules=r;assert!(frame.restore().is_err());
        s.contact_context.turn_state.as_mut().unwrap().terminated=true;assert!(facts(&s,&Competition::League{id:"amateur".into()},ManagerObservation::PostHalftimeApplied).is_err());
    }

}
