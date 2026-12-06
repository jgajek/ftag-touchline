//! Read-only next-decision advice using the policy evaluated in a full match.
use crate::{discipline::Captured,draw_forecast::Snapshot,format::Result,native_ai,
    play_calculator::Scene,simulation::Objectives,simulation_manager,turn_search};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::VecDeque,sync::{Mutex,OnceLock},time::Instant};

#[derive(Clone,Serialize,Deserialize)]
pub struct Policy {
    pub label:String,
    pub policy:turn_search::Options,
    pub objectives:Objectives,
    pub management:simulation_manager::Policy,
}
#[derive(Clone,Serialize,Deserialize)]
pub struct Clubs {
    pub human:String,
    pub opponent:String,
    pub human_country:Option<String>,
    pub opponent_country:Option<String>,
}
#[derive(Clone,Serialize)]
pub struct Advice {
    #[serde(skip)]
    pub(crate) reserve_choice_opportunity:bool,
    #[serde(skip)]
    pub(crate) manager_change_opportunity:bool,
    #[serde(skip)]
    pub(crate) possession_exit_opportunity:bool,
    pub match_policy:bool,
    #[serde(skip_serializing_if="is_false")]
    pub live_predictive:bool,
    pub policy_label:String,
    pub cache_hit:bool,
    pub elapsed_ms:u64,
    pub priority:turn_search::Priority,
    pub human_team:u8,
    pub initial_phase:Option<String>,
    pub lines:Vec<turn_search::Line>,
    pub replays:usize,
    pub warnings:Vec<String>,
}
fn club(context:&Captured,side:usize)->Result<(&str,&str)> {
    let fields=&context.restarts[side].roster.as_ref().ok_or("Read both squads before following a match plan")?.team_fields;
    let text=|key|fields.iter().find(|(k,_)|k==key).and_then(|(_,v)|v.text());
    Ok((text("name").ok_or("Missing match club name")?,text("country").ok_or("Missing match club country")?))
}
/// Complete-context entry point. The checkpoint must match the current state
/// and selected plan, including private execution caches. This currently uses
/// the same local decision policy; full-match intervention review is separate.
pub fn evaluate_checkpoint(current:&crate::simulation::State,plan:&Policy,clubs:&Clubs,
    checkpoint:&crate::match_checkpoint::Checkpoint)->Result<Advice> {
    let state=checkpoint.restore_for(current,plan)?;
    let ai=state.native_ai_snapshot.as_ref().ok_or("Missing checkpoint native AI")?;
    evaluate(&state.scene,&state.draw_snapshot,&state.contact_context,plan,clubs,ai,state.zero_time_passes<2)
}
/// Inspect a checkpoint without warming or evicting the live advice cache.
pub(crate) fn inspect_checkpoint(current:&crate::simulation::State,plan:&Policy,clubs:&Clubs,
    checkpoint:&crate::match_checkpoint::Checkpoint)->Result<Advice> {
    let state=checkpoint.restore_for(current,plan)?;
    let ai=state.native_ai_snapshot.as_ref().ok_or("Missing checkpoint native AI")?;
    let cache=Mutex::new(VecDeque::new());
    evaluate_cached(&state.scene,&state.draw_snapshot,&state.contact_context,plan,clubs,ai,state.zero_time_passes<2,Some(&cache))
}
pub fn evaluate(scene:&Scene,snapshot:&Snapshot,context:&Captured,plan:&Policy,clubs:&Clubs,
    ai:&native_ai::Snapshot,allow_end_turn:bool)->Result<Advice> {
    evaluate_cached(scene,snapshot,context,plan,clubs,ai,allow_end_turn,None)
}
fn validate(_scene:&Scene,snapshot:&Snapshot,context:&Captured,plan:&Policy,clubs:&Clubs,
    ai:&native_ai::Snapshot)->Result<u8> {
    snapshot.validate()?;ai.validate()?;
    if !matches!(snapshot.human,[true,false]|[false,true]) {return Err("A match plan requires exactly one human team".into());}
    if !ai.continuation_complete || !ai.warnings.is_empty() {return Err("Refresh the match to capture the complete native opponent before following this plan".into());}
    let human=if snapshot.human[0] {0}else{1};
    let own=club(context,human)?;let opponent=club(context,1-human)?;
    if clubs.human.is_empty() || clubs.opponent.is_empty() || own.0!=clubs.human || opponent.0!=clubs.opponent
        || clubs.human_country.as_deref().is_some_and(|c|c!=own.1)
        || clubs.opponent_country.as_deref().is_some_and(|c|c!=opponent.1) {
        return Err("This match plan belongs to different clubs. Compare the current match or stop following the plan".into());
    }
    let active=context.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||context.active_team(),|p|p.active_team);
    if active as usize!=human {return Err("Wait for your next planning decision before following the match plan".into());}
    let clock=context.turn_state.as_ref().ok_or("Read the match clock before following a plan")?;clock.validate()?;
    if clock.terminated {return Err("The period has ended; complete the interval before requesting the next match-plan decision".into());}
    let effective=plan.policy.effective(context,human as u8)?;let o=effective.as_ref();
    if !(1..=64).contains(&o.beam_width) || !(1..=16).contains(&o.max_actions)
        || !(1..=20_000).contains(&o.replay_budget) || !(1..=10).contains(&o.results)
        || plan.label.len()>1000 || o.native_health_review && !o.native_reply_review {
        return Err("Invalid match-plan search policy".into());
    }
    plan.objectives.validate()?;plan.management.validate()?;
    if plan.policy.possession_exit_review && !cfg!(feature="possession-exit-review") {
        return Err("Possession-exit review is unavailable in this engine build".into());
    }
    Ok(human as u8)
}
/// Interactive advice evaluates a complete remaining turn and the native reply.
/// It does not change the cheap policy used by virtual full-match comparisons.
pub fn evaluate_live(scene:&Scene,snapshot:&Snapshot,context:&Captured,plan:&Policy,clubs:&Clubs,
    ai:&native_ai::Snapshot,allow_end_turn:bool)->Result<Advice> {
    let started=Instant::now();let human=validate(scene,snapshot,context,plan,clubs,ai)?;
    let key:[u8;32]=Sha256::digest(serde_json::to_vec(&(scene,snapshot,context,plan,clubs,ai,allow_end_turn,
        crate::match_execution::private_fields(context))).map_err(|e|e.to_string())?).into();
    static LIVE_CACHE:OnceLock<Cache>=OnceLock::new();
    let mut cache=LIVE_CACHE.get_or_init(||Mutex::new(VecDeque::new())).lock().map_err(|e|e.to_string())?;
    if let Some(at)=cache.iter().position(|(k,_)|*k==key) {
        let entry=cache.remove(at).unwrap();let mut result=entry.1.clone();cache.push_front(entry);
        result.cache_hit=true;result.elapsed_ms=started.elapsed().as_millis() as u64;return Ok(result);
    }
    let r=turn_search::evaluate_live_plan(scene,snapshot,context,plan,ai,allow_end_turn)?;
    let mut warnings=r.warnings;
    warnings.insert(0,"Live plan advice searches the remaining human turn and captured native AI reply. The plan supplies move priority, score-dependent tactics and substitution rules; interactive search uses its own stronger budget. Refresh after each real action.".into());
    let result=Advice{reserve_choice_opportunity:false,manager_change_opportunity:false,possession_exit_opportunity:false,
        match_policy:true,live_predictive:true,policy_label:plan.label.clone(),cache_hit:false,
        elapsed_ms:started.elapsed().as_millis() as u64,priority:r.priority,human_team:human,initial_phase:r.initial_phase,
        lines:r.lines,replays:r.replays+r.simplification_replays+r.finishing_replays+r.continuation_replays,warnings};
    cache.push_front((key,result.clone()));cache.truncate(4);Ok(result)
}
fn is_false(v:&bool)->bool {!*v}
type Cache=Mutex<VecDeque<([u8;32],Advice)>>;
fn evaluate_cached(scene:&Scene,snapshot:&Snapshot,context:&Captured,plan:&Policy,clubs:&Clubs,
    ai:&native_ai::Snapshot,allow_end_turn:bool,local_cache:Option<&Cache>)->Result<Advice> {
    let possession_exits=crate::possession_exit_opportunity::Scope::enter();
    let manager_changes=crate::manager_change_opportunity::Scope::enter();
    let reserve_choices=crate::reserve_choice_opportunity::Scope::enter();
    #[cfg(feature="search-profile")]
    let _timing=crate::search_profile::scope("match_policy_total");
    let started=Instant::now();let human=validate(scene,snapshot,context,plan,clubs,ai)? as usize;
    let effective=plan.policy.effective(context,human as u8)?;let o=effective.as_ref();
    let key:[u8;32]={
    #[cfg(feature="search-profile")]
    let _timing=crate::search_profile::scope("match_policy_key");
    Sha256::digest(serde_json::to_vec(&(scene,snapshot,context,plan,clubs,ai,allow_end_turn,
        crate::match_execution::private_fields(context))).map_err(|e|e.to_string())?).into()

    };
    static CACHE:OnceLock<Cache>=OnceLock::new();
    let storage=local_cache.unwrap_or_else(||CACHE.get_or_init(||Mutex::new(VecDeque::new())));
    let mut cache=storage.lock().map_err(|e|e.to_string())?;
    if let Some(at)=cache.iter().position(|(k,_)|*k==key) {
        let entry=cache.remove(at).unwrap();let mut result=entry.1.clone();cache.push_front(entry);
        if result.manager_change_opportunity {crate::manager_change_opportunity::record();}
        if result.possession_exit_opportunity {crate::possession_exit_opportunity::record();}
        if result.reserve_choice_opportunity {crate::reserve_choice_opportunity::record();}
        result.cache_hit=true;result.elapsed_ms=started.elapsed().as_millis() as u64;return Ok(result);
    }
    let (line,replays)=turn_search::match_policy_decision(scene,snapshot,context,o,&plan.objectives,
        allow_end_turn,plan.management,ai)?;
    let result=Advice {reserve_choice_opportunity:reserve_choices.seen(),possession_exit_opportunity:possession_exits.seen(),manager_change_opportunity:manager_changes.seen(),match_policy:true,live_predictive:false,policy_label:plan.label.clone(),cache_hit:false,
        elapsed_ms:started.elapsed().as_millis() as u64,priority:o.priority,human_team:human as u8,
        initial_phase:context.restarts.iter().find_map(|r|r.phase.as_ref()).map(|p|p.kind.clone()),
        lines:vec![line],replays,warnings:vec![
            "Follow only this next decision, then read the match again. Later decisions use the updated live state and random generators.".into(),
            "Search settings, native-response review and substitution policy match the selected preparation plan. Squad/formation changes and manager talks must be applied separately in the game.".into(),
            "The virtual match result is not a scheduled-match forecast. This recommendation uses the current captured match, campaign and private AI random generators.".into(),
        ]};
    cache.push_front((key,result.clone()));cache.truncate(4);Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_plan_always_reviews_native_reply_and_keeps_preparation_policy_unchanged() {
        let s=fixture();let p=plan();let clubs=binding(&s);let ai=s.native_ai_snapshot.as_ref().unwrap();
        let before=serde_json::to_vec(&(&s,&p)).unwrap();
        let r=evaluate_live(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,ai,true).unwrap();
        assert!(r.live_predictive);assert!(r.replays>p.policy.replay_budget);
        assert!(r.lines[0].complete);assert!(r.lines[0].steps.len()>1);
        let reply=r.lines[0].opponent_reply.as_ref().expect("live advice must include the reply horizon");
        assert!(reply.native_ai.available || reply.ending.as_ref().is_some_and(|e|e.kind=="human_goal"));
        assert!(!p.policy.native_reply_review);
        assert_eq!(serde_json::to_vec(&(&s,&p)).unwrap(),before);
        let warm=evaluate_live(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,ai,true).unwrap();assert!(warm.cache_hit);
        let mut wrong=clubs;wrong.opponent="Other club".into();
        assert!(evaluate_live(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&wrong,ai,true).is_err());
    }
    #[test]
    fn live_plan_keeps_score_dependent_priority_and_preserve_substitution_rules() {
        let mut s=fixture();let mut p=plan();
        s.contact_context.restarts[0].roster.as_mut().unwrap().score=2.;
        p.policy.score_tactics=Some(crate::score_tactics::ScoreTactics{after_minute:0,minimum_lead:1,priority:turn_search::Priority::Energy});
        p.management=simulation_manager::Policy::Preserve;
        let before=serde_json::to_vec(&s).unwrap();let clubs=binding(&s);
        let r=evaluate_live(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,s.native_ai_snapshot.as_ref().unwrap(),false).unwrap();
        assert_eq!(r.priority,turn_search::Priority::Energy);
        assert!(r.lines.iter().all(|l|l.steps.first().is_none_or(|s|s.action!="end_turn")));
        assert!(r.lines.iter().flat_map(|l|&l.steps).all(|s|s.substitution_choice.is_none()));
        assert_eq!(serde_json::to_vec(&s).unwrap(),before);
    }
    #[test]
    fn reserve_quality_evidence_survives_warm_advice_privately() {
        let mut s=fixture();let team=if s.draw_snapshot.human[0] {0}else{1};
        crate::simulation_manager::tests::quality_candidates(&mut s.scene,&mut s.contact_context,team);
        let clubs=binding(&s);let mut p=plan();
        p.management=simulation_manager::Policy::Rest{earliest_minute:0,below_energy:65,minimum_gain:15,reserve_choice:Default::default()};
        let memo=Mutex::new(VecDeque::new());
        for warm in [false,true] {
            let evidence=crate::reserve_choice_opportunity::Scope::enter();
            let a=evaluate_cached(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,s.native_ai_snapshot.as_ref().unwrap(),true,Some(&memo)).unwrap();
            assert_eq!(a.cache_hit,warm);assert!(a.reserve_choice_opportunity && evidence.seen());
            assert!(serde_json::to_value(a).unwrap().get("reserve_choice_opportunity").is_none());
        }
    }
    #[test]
    fn manager_change_evidence_survives_warm_advice_without_entering_the_wire_format() {
        let s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/simulated-immediate-substitution-chain.json")).unwrap();
        let clubs=binding(&s);let mut p=plan();
        p.policy=turn_search::Options{beam_width:2,max_actions:3,replay_budget:72,results:1,..Default::default()};
        p.management=simulation_manager::Policy::Tactical;
        let memo=Mutex::new(VecDeque::new());
        for warm in [false,true] {
            let evidence=crate::manager_change_opportunity::Scope::enter();
            let a=evaluate_cached(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,s.native_ai_snapshot.as_ref().unwrap(),true,Some(&memo)).unwrap();
            assert_eq!(a.cache_hit,warm);assert!(a.manager_change_opportunity && evidence.seen());
            assert!(serde_json::to_value(a).unwrap().get("manager_change_opportunity").is_none());
        }
    }
    static SERIAL:Mutex<()>=Mutex::new(());
    fn fixture()->crate::simulation::State {
        serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()
    }
    fn binding(s:&crate::simulation::State)->Clubs {
        let human=if s.draw_snapshot.human[0] {0}else{1};
        let a=club(&s.contact_context,human).unwrap();let b=club(&s.contact_context,1-human).unwrap();
        Clubs {human:a.0.into(),opponent:b.0.into(),human_country:Some(a.1.into()),opponent_country:Some(b.1.into())}
    }
    fn plan()->Policy {
        Policy {label:"Parity test".into(),policy:turn_search::Options {beam_width:1,max_actions:1,replay_budget:4,results:1,..Default::default()},
            objectives:Default::default(),management:Default::default()}
    }
    #[test]
    fn next_choice_matches_simulation_for_review_and_manager_policies() {
        let _guard=SERIAL.lock().unwrap();
        let s=fixture();let ai=s.native_ai_snapshot.as_ref().unwrap();let clubs=binding(&s);
        let original=serde_json::to_value(&s).unwrap();
        for review in 0..3 {
            for management in [simulation_manager::Policy::Tactical,simulation_manager::Policy::Preserve,
                simulation_manager::Policy::Rest {earliest_minute:60,below_energy:65,minimum_gain:15,reserve_choice:Default::default()}] {
                let mut p=plan();p.policy.native_reply_review=review>0;p.policy.native_health_review=review==2;p.management=management;
                let advice=evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,ai,true).unwrap();
                let mut rules=crate::simulation::Rules {max_decisions:1,..Default::default()};
                rules.policies[0]=p.policy.clone();rules.objectives[0]=p.objectives;rules.management[0]=p.management;
                let report=crate::simulation::run(&s,&rules).unwrap();
                assert_eq!(report.events.len(),1);
                assert_eq!(serde_json::to_value(&advice.lines[0].steps[0]).unwrap(),serde_json::to_value(&report.events[0].step).unwrap());
                assert_eq!(advice.replays,report.replays);
            }
        }
        assert_eq!(serde_json::to_value(&s).unwrap(),original);
    }
    #[test]
    fn cached_policy_requires_same_generators_clubs_and_cycle_control() {
        let _guard=SERIAL.lock().unwrap();
        // Other full-match tests legitimately populate/evict the shared LRU.
        // Exercise the identical cache/key path with caller-owned storage.
        let memo=Mutex::new(VecDeque::new());
        let evaluate=|scene:&Scene,snapshot:&Snapshot,context:&Captured,plan:&Policy,clubs:&Clubs,ai:&native_ai::Snapshot,allow|
            evaluate_cached(scene,snapshot,context,plan,clubs,ai,allow,Some(&memo));
        let s=fixture();let mut p=plan();p.label="Cache test".into();
        let ai=s.native_ai_snapshot.as_ref().unwrap();let clubs=binding(&s);
        let cold=evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,ai,true).unwrap();
        let warm=evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,ai,true).unwrap();
        assert!(!cold.cache_hit && warm.cache_hit);
        let blocked=evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,ai,false).unwrap();assert!(!blocked.cache_hit);
        let mut changed=ai.clone();changed.generator.integer(100,&mut vec![]);
        assert!(!evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,&changed,true).unwrap().cache_hit);
        let mut private=s.contact_context.clone();
        let player=private.players.values_mut().next().unwrap();player.pressing_cache_known=!player.pressing_cache_known;
        assert_eq!(serde_json::to_value(&private).unwrap(),serde_json::to_value(&s.contact_context).unwrap());
        assert!(!evaluate(&s.scene,&s.draw_snapshot,&private,&p,&clubs,ai,true).unwrap().cache_hit);
        let mut wrong=clubs.clone();wrong.opponent="Another club".into();
        assert!(evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&wrong,ai,true).err().unwrap().contains("different clubs"));
    }
    #[test]
    fn incomplete_opponent_and_invalid_policy_are_not_silently_downgraded() {
        let _guard=SERIAL.lock().unwrap();
        let s=fixture();let mut p=plan();let mut ai=s.native_ai_snapshot.clone().unwrap();let clubs=binding(&s);
        ai.continuation_complete=false;
        assert!(evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,&ai,true).is_err());
        ai.continuation_complete=true;p.policy.native_health_review=true;
        assert!(evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,&ai,true).is_err());
        p.policy.native_reply_review=true;
        assert!(evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,&ai,true).is_ok());
    }
    #[test]
    fn timed_rest_advice_queues_the_same_native_replacement_as_simulation() {
        let _guard=SERIAL.lock().unwrap();
        let (scene,context,draw_snapshot)=crate::simulation_manager::tests::fixture();
        let mut s=fixture();s.scene=scene;s.contact_context=context;s.draw_snapshot=draw_snapshot;
        for side in 0..2 {
            s.contact_context.restarts[side].roster.as_mut().unwrap().team_fields.extend([
                ("name".into(),crate::roster::Value::Text(format!("Constructed rest club {side}"))),
                ("country".into(),crate::roster::Value::Text("poland".into())),
            ]);
        }
        let clubs=binding(&s);let ai=s.native_ai_snapshot.as_ref().unwrap();
        let mut p=plan();p.management=simulation_manager::Policy::Rest {earliest_minute:60,below_energy:65,minimum_gain:15,reserve_choice:Default::default()};
        let a=evaluate(&s.scene,&s.draw_snapshot,&s.contact_context,&p,&clubs,ai,true).unwrap();
        assert!(a.lines[0].steps[0].substitution_choice.is_some());
        let mut rules=crate::simulation::Rules {max_decisions:1,..Default::default()};
        rules.policies[0]=p.policy;rules.management[0]=p.management;
        let report=crate::simulation::run(&s,&rules).unwrap();
        assert_eq!(serde_json::to_value(&a.lines[0].steps[0]).unwrap(),serde_json::to_value(&report.events[0].step).unwrap());
    }
}
