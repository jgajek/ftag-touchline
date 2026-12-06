//! Explicit, squad-bound reuse of candidate plans across matchups.
//! No automatic history changes, opponent optimization or stored RNG futures.
use crate::{format::Result,preparation_advice::{self,Plan},simulation::{Objectives,Rules,State},
    simulation_adversarial::Strategy,simulation_search::{self,Search}};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::BTreeSet;

pub const MAX_HINTS:usize=4;
#[derive(Clone,Copy,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Binding {#[default] Squad,Policy}
fn squad_binding(binding:&Binding)->bool {*binding==Binding::Squad}
#[derive(Clone,Copy,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Allocation {#[default] Always,ResultOrHealth}
fn always(allocation:&Allocation)->bool {*allocation==Allocation::Always}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hint {
    pub version:u8,pub squad_key:String,pub strategy:Strategy,
    #[serde(default,skip_serializing_if="squad_binding")]
    pub binding:Binding,
}
#[derive(Clone,Serialize)]
pub struct Trial {
    pub hint:usize,pub attempted:bool,pub complete:bool,pub selected:bool,
    pub utility:Option<f64>,pub replays:usize,pub reason:String,
}
#[derive(Clone,Serialize)]
pub struct Report {
    pub incumbent:Plan,pub extra_matches:usize,pub base_reused_matches:usize,pub trials:Vec<Trial>,
    #[serde(skip_serializing_if="always")]
    pub allocation:Allocation,
}

fn squad_key(state:&State)->Result<String> {
    let side=simulation_search::human_side(state)?;
    let r=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing candidate squad")?;
    let club:Vec<_>=["name","country"].iter().map(|key|r.team_fields.iter().find(|(k,_)|k==key)
        .map(|(_,v)|v.clone()).ok_or("Missing candidate club identity")).collect::<std::result::Result<_,_>>()?;
    let bytes=serde_json::to_vec(&(1_u8,club,simulation_search::identity(state)?)).map_err(|e|e.to_string())?;
    Ok(format!("{:x}",Sha256::digest(bytes)))
}
fn valid_strategy(strategy:&Strategy)->Result<()> {
    let p=&strategy.policy;
    if p.possession_exit_review && !cfg!(feature="possession-exit-review") {return Err("Possession-exit review is unavailable in this engine build".into());}
    if !(1..=12).contains(&p.beam_width) || !(1..=8).contains(&p.max_actions)
        || !(1..=1500).contains(&p.replay_budget) || !(1..=10).contains(&p.results)
        || p.native_health_review && !p.native_reply_review || strategy.label.len()>1000
        || strategy.edits.len()>64 || strategy.lineup.as_ref().is_some_and(|l|l.len()>11) {
        return Err("Invalid reusable candidate limits".into());
    }
    if let Some(rule)=strategy.policy.score_tactics {rule.validate()?;}
    if let Some(rule)=p.conditional_search {rule.validate()?;}
    strategy.objectives.validate()?;strategy.management.validate()
}
/// Exporting a legal proposal is not a claim that it was or will be successful.
/// Current energy, injuries, placement, AI state and RNG are never carried over.
pub fn capture(state:&State,strategy:&Strategy)->Result<Hint> {
    let state=preparation_advice::human_perspective(state)?;
    valid_strategy(strategy)?;
    let strategy=simulation_search::canonical(&state,strategy.clone())?;
    simulation_search::deploy(&state,&strategy)?;
    Ok(Hint {version:schema(&strategy),squad_key:squad_key(&state)?,strategy,binding:Binding::Squad})
}
fn schema(strategy:&Strategy)->u8 {
    if strategy.policy.possession_exit_review {9}
    else if strategy.management.reserve_choice()!=crate::simulation_manager::ReserveChoice::Energy {8}
    else if strategy.policy.immediate_changes!=crate::turn_search::ImmediateChanges::Continuation {7}
    else if strategy.policy.conditional_search.is_some() {6}
    else if strategy.policy.score_tactics.is_some() {5}
    else if matches!(strategy.management,crate::simulation_manager::Policy::TacticalRest{..}) {4}
    else if strategy.policy.corner_route_review {3}
    else if strategy.policy.setpiece_route_review {2}else{1}
}
fn player_free(strategy:&Strategy)->bool {
    strategy.lineup.is_none() && strategy.edits.is_empty() && strategy.talks.is_none()
}
/// Export tactical search, valuation and substitution preferences without any
/// player indices, formation, paid talk choice, club or source RNG binding.
pub fn capture_policy(strategy:&Strategy)->Result<Hint> {
    valid_strategy(strategy)?;
    if !player_free(strategy) {return Err("Portable policy hints cannot include a lineup, player edits or talks".into());}
    Ok(Hint {version:schema(strategy),squad_key:String::new(),strategy:strategy.clone(),binding:Binding::Policy})
}
fn compatible(hint:&Hint,own:&str)->Result<()> {
    if hint.version<9 && hint.strategy.policy.possession_exit_review {return Err("Possession-exit review requires candidate schema 9".into());}
    if hint.version<8 && hint.strategy.management.reserve_choice()!=crate::simulation_manager::ReserveChoice::Energy {return Err("Reserve-quality selection requires candidate schema 8".into());}
    if hint.version<7 && hint.strategy.policy.immediate_changes!=crate::turn_search::ImmediateChanges::Continuation {return Err("Immediate squad-change policy requires candidate schema 7".into());}
    if hint.version<6 && hint.strategy.policy.conditional_search.is_some() {return Err("Conditional search requires candidate schema 6".into());}
    if hint.version<5 && hint.strategy.policy.score_tactics.is_some() {return Err("Score-dependent tactics require candidate schema 5".into());}
    if ![1,2,3,4,5,6,7,8,9].contains(&hint.version) {return Err("Candidate belongs to a different squad or schema".into());}
    if hint.version<4 && matches!(hint.strategy.management,crate::simulation_manager::Policy::TacticalRest{..}) {return Err("Timed tactical rest requires candidate schema 4".into());}
    if hint.version<3 && hint.strategy.policy.corner_route_review {return Err("Corner planning requires candidate schema 3".into());}
    if hint.version==1 && hint.strategy.policy.setpiece_route_review {return Err("Set-piece planning requires candidate schema 2".into());}
    match hint.binding {
        Binding::Squad if hint.squad_key!=own=>Err("Candidate belongs to a different squad or schema".into()),
        Binding::Policy if !hint.squad_key.is_empty() || !player_free(&hint.strategy)=>
            Err("Portable policy hints cannot include a squad key, lineup, player edits or talks".into()),
        _=>Ok(()),
    }
}
/// Allocation prior only: a clean maximum-result plan can still be improved
/// in XP, goals or energy. Always remains available for that broader search.
fn opportunity(incumbent:&Plan,weights:&Objectives)->bool {
    let points=crate::cup_match::result_points(incumbent.score,incumbent.cup_result.as_ref(),0);
    let m=&incumbent.metrics;
    let health=m.added_injury_days*100.*weights.injuries+m.red_cards*200.*weights.cards;
    points<3. && weights.winning>0. || health>0. && health>=1000.*weights.winning
}
pub(crate) fn extend(state:&State,result:&mut Search,selected:&mut usize,rules:&Rules,
    weights:&Objectives,hints:&[Hint],allocation:Allocation)->Result<Report> {
    if hints.len()>MAX_HINTS {return Err("Supply at most four reusable candidate hints".into());}
    let incumbent=preparation_advice::plan(&result.evaluations[*selected],state)?;
    let allocate=allocation==Allocation::Always || opportunity(&incumbent,weights);
    let own=squad_key(state)?;let before=result.matches;
    let mut seen:BTreeSet<_>=result.evaluations.iter().map(|e|simulation_search::key(&e.strategy)).collect::<Result<_>>()?;
    let mut trials=vec![];
    for (index,hint) in hints.iter().enumerate() {
        let mut trial=Trial {hint:index,attempted:false,complete:false,selected:false,utility:None,replays:0,reason:String::new()};
        let candidate=(||{
            compatible(hint,&own)?;
            valid_strategy(&hint.strategy)?;
            let candidate=simulation_search::canonical(state,hint.strategy.clone())?;
            if !seen.insert(simulation_search::key(&candidate)?) {return Err("Candidate already tested in this preparation".into());}
            Ok(candidate)
        })();
        match candidate {
            Err(reason)=>trial.reason=reason,
            Ok(candidate)=>{
                if !allocate {trial.reason="Maximum result without material health cost; optional trial skipped".into();}
                else if result.matches>before {trial.reason="Additional match budget already spent".into();}
                else {
                    let attempt_before=result.matches;let candidate_index=result.evaluations.len();
                    match simulation_search::evaluate(std::slice::from_ref(state),candidate,1,rules,weights,
                        &mut result.matches,before+1) {
                        Ok(evaluation)=>{
                            trial.attempted=result.matches>attempt_before;trial.complete=evaluation.complete;
                            trial.utility=evaluation.worst_utility;trial.replays=evaluation.outcomes.iter().map(|o|o.replays).sum();
                            trial.reason=if let Some(error)=&evaluation.invalid {format!("Illegal candidate: {error}")}
                                else if !evaluation.complete {"Incomplete native match remains unknown".into()}
                                else {"Completed combined utility comparison".into()};
                            result.evaluations.push(evaluation);*selected=simulation_search::ranked(&result.evaluations)[0];
                            trial.selected=*selected==candidate_index;
                        },
                        Err(error)=>{trial.attempted=result.matches>attempt_before;trial.reason=format!("Evaluation failed; incumbent retained: {error}");},
                    }
                }
            },
        }
        trials.push(trial);
    }
    Ok(Report {incumbent,extra_matches:result.matches-before,base_reused_matches:0,trials,allocation})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::Value;
    #[test]
    fn possession_exit_requires_explicit_supported_schema() {
        let mut s=strategy();let old=serde_json::to_value(&s.policy).unwrap();
        assert!(old.get("possession_exit_review").is_none());s.policy.possession_exit_review=true;
        if !cfg!(feature="possession-exit-review") {assert!(capture_policy(&s).err().unwrap().contains("unavailable"));return;}
        let mut hint=capture_policy(&s).unwrap();assert_eq!(hint.version,9);assert!(compatible(&hint,"").is_ok());
        hint.version=8;assert!(compatible(&hint,"").err().unwrap().contains("schema 9"));
    }
    #[test]
    fn reserve_quality_requires_schema_eight_and_legacy_rest_stays_compatible() {
        let mut s=strategy();s.management=crate::simulation_manager::Policy::Rest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()};
        assert_eq!(capture_policy(&s).unwrap().version,1);
        s.management=s.management.alternate_reserve_choice().unwrap();
        let mut hint=capture_policy(&s).unwrap();assert_eq!(hint.version,8);assert!(compatible(&hint,"").is_ok());
        for version in 1..8 {hint.version=version;assert!(compatible(&hint,"").unwrap_err().contains("schema 8"));}
    }
    #[test]
    fn immediate_change_policy_requires_an_explicit_new_schema() {
        let mut s=strategy();s.policy.immediate_changes=crate::turn_search::ImmediateChanges::SetupValue;
        let mut hint=capture_policy(&s).unwrap();assert_eq!(hint.version,7);
        assert!(compatible(&hint,"").is_ok());
        assert_eq!(capture(&fixture(),&s).unwrap().version,7);
        for version in 1..=6 {hint.version=version;assert!(compatible(&hint,"").unwrap_err().contains("schema 7"));}
        s.policy.immediate_changes=crate::turn_search::ImmediateChanges::Continuation;
        assert_eq!(capture_policy(&s).unwrap().version,1);
    }
    fn fixture()->State {serde_json::from_str(include_str!("../../tests/fixtures/constructed-away-kickoff.json")).unwrap()}
    fn strategy()->Strategy {Strategy {label:"Reusable".into(),policy:crate::turn_search::Options {
        beam_width:2,max_actions:3,replay_budget:72,results:1,..Default::default()},
        objectives:Default::default(),management:Default::default(),talks:None,lineup:None,edits:vec![]}}
    #[test]
    fn explicit_setpiece_policy_requires_the_new_hint_schema() {
        let mut strategy=strategy();assert_eq!(capture_policy(&strategy).unwrap().version,1);
        strategy.policy.setpiece_route_review=true;
        let mut hint=capture_policy(&strategy).unwrap();assert_eq!(hint.version,2);
        assert!(compatible(&hint,"").is_ok());
        assert_eq!(capture(&fixture(),&strategy).unwrap().version,2);
        hint.version=1;assert!(compatible(&hint,"").unwrap_err().contains("schema 2"));
        hint.version=255;assert!(compatible(&hint,"").is_err());
    }
    #[test]
    fn corner_policy_is_explicit_and_requires_schema_three() {
        let mut s=strategy();let old=simulation_search::key(&s).unwrap();
        assert!(serde_json::to_value(&s.policy).unwrap().get("corner_route_review").is_none());
        s.policy.corner_route_review=true;assert_ne!(simulation_search::key(&s).unwrap(),old);
        let mut hint=capture_policy(&s).unwrap();assert_eq!(hint.version,3);assert!(compatible(&hint,"").is_ok());
        for version in [1,2] {hint.version=version;assert!(compatible(&hint,"").unwrap_err().contains("schema 3"));}
        assert_eq!(capture(&fixture(),&s).unwrap().version,3);
    }
    #[test]
    fn tactical_rest_requires_schema_four_without_changing_older_manager_hints() {
        let mut s=strategy();assert_eq!(capture_policy(&s).unwrap().version,1);
        s.management=crate::simulation_manager::Policy::TacticalRest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()};
        let mut hint=capture_policy(&s).unwrap();assert_eq!(hint.version,4);assert!(compatible(&hint,"").is_ok());
        for version in [1,2,3] {hint.version=version;assert!(compatible(&hint,"").unwrap_err().contains("schema 4"));}
        s.management=crate::simulation_manager::Policy::Rest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()};
        assert_eq!(capture_policy(&s).unwrap().version,1);
    }
    #[test]
    fn squad_binding_ignores_rolls_energy_and_geometry_but_not_player_order_or_club() {
        let state=preparation_advice::human_perspective(&fixture()).unwrap();let key=squad_key(&state).unwrap();
        let side=simulation_search::human_side(&state).unwrap();let mut changed=state.clone();
        changed.draw_snapshot.generator=crate::draw_forecast::Generator::from_native_seed(19);
        let r=changed.contact_context.restarts[side].roster.as_mut().unwrap();
        r.players[0].put("energy",Value::Number(1.)).unwrap();
        r.players[0].put("placement",Value::Vector(vec![1.,2.])).unwrap();
        assert_eq!(key,squad_key(&changed).unwrap());
        changed.contact_context.restarts[side].roster.as_mut().unwrap().players.swap(0,1);
        assert_ne!(key,squad_key(&changed).unwrap());
        let mut changed=state.clone();
        let r=changed.contact_context.restarts[side].roster.as_mut().unwrap();
        r.team_fields.iter_mut().find(|(k,_)|k=="name").unwrap().1=Value::Text("Other club".into());
        assert_ne!(key,squad_key(&changed).unwrap());
    }
    #[test]
    fn conditional_tactics_require_schema_five_and_preserve_older_hint_versions() {
        let mut s=strategy();s.policy.score_tactics=Some(crate::score_tactics::ScoreTactics{after_minute:60,minimum_lead:1,priority:crate::turn_search::Priority::Energy});
        let mut hint=capture_policy(&s).unwrap();assert_eq!(hint.version,5);assert!(compatible(&hint,"").is_ok());
        for version in [1,2,3,4] {hint.version=version;assert!(compatible(&hint,"").unwrap_err().contains("schema 5"));}
        assert_eq!(capture(&fixture(),&s).unwrap().version,5);
        s.policy.score_tactics=None;assert_eq!(capture_policy(&s).unwrap().version,1);
    }
    #[test]
    fn conditional_search_requires_schema_six_without_losing_leading_tactics() {
        let mut s=strategy();s.policy.score_tactics=Some(crate::score_tactics::ScoreTactics{after_minute:60,minimum_lead:1,priority:crate::turn_search::Priority::Energy});
        s.policy.conditional_search=Some(crate::conditional_search::ConditionalSearch{after_minute:60,when:crate::conditional_search::Condition::NotAhead,beam_width:3,max_actions:5,replay_budget:128});
        let mut hint=capture_policy(&s).unwrap();assert_eq!(hint.version,6);assert!(compatible(&hint,"").is_ok());
        for version in 1..=5 {hint.version=version;assert!(compatible(&hint,"").unwrap_err().contains("schema 6"));}
        assert_eq!(capture(&fixture(),&s).unwrap().version,6);
        s.policy.conditional_search=None;assert_eq!(capture_policy(&s).unwrap().version,5);
    }
    #[test]
    fn exported_hint_does_not_capture_generators_or_opposing_squad() {
        let s=fixture();let before=serde_json::to_value(&s).unwrap();
        let hint=capture(&s,&strategy()).unwrap();let value=serde_json::to_value(hint).unwrap();
        assert_eq!(value.as_object().unwrap().len(),3);
        assert_eq!(serde_json::to_value(s).unwrap(),before);
    }
    #[test]
    fn malformed_expensive_or_ambiguous_candidate_is_rejected_before_export() {
        let s=fixture();let mut p=strategy();p.policy.replay_budget=1501;
        assert!(capture(&s,&p).is_err());p.policy.replay_budget=72;
        p.policy.native_health_review=true;assert!(capture(&s,&p).is_err());
    }
    #[test]
    fn portable_policy_crosses_squads_but_cannot_smuggle_player_or_talk_choices() {
        let mut hint=capture_policy(&strategy()).unwrap();
        assert!(compatible(&hint,"different squad").is_ok());
        let value=serde_json::to_value(&hint).unwrap();assert_eq!(value["binding"],"policy");
        hint.strategy.edits.push(crate::simulation_adversarial::LineupEdit::Swap {first:1,second:2});
        assert!(compatible(&hint,"anything").is_err());assert!(capture_policy(&hint.strategy).is_err());
        hint.strategy.edits.clear();hint.strategy.talks=Some(Default::default());
        assert!(capture_policy(&hint.strategy).is_err());hint.strategy.talks=None;
        hint.squad_key="source club".into();assert!(compatible(&hint,"source club").is_err());
    }
    #[test]
    fn historical_hint_json_defaults_to_strict_squad_binding() {
        let hint=capture(&fixture(),&strategy()).unwrap();let value=serde_json::to_value(&hint).unwrap();
        assert!(value.get("binding").is_none());let decoded:Hint=serde_json::from_value(value).unwrap();
        assert!(decoded.binding==Binding::Squad && compatible(&decoded,"wrong squad").is_err());
    }
    #[test]
    fn result_gate_uses_qualification_and_requested_health_cost_not_just_goals() {
        let mut p=Plan {opening:None,matchup:None,score:[0.,0.],utility:0.,metrics:Default::default(),strategy:strategy(),replays:0,manager:None,
            cup_result:Some(crate::cup_match::Outcome {competition:"main_cup".into(),round:"final".into(),part:0,part_count:1,
                aggregate_score:None,penalty_score:Some([3,0]),qualified:Some(0),shootout_pending:false})};
        let w=Objectives::default();assert!(!opportunity(&p,&w));
        p.metrics.added_injury_days=25.;assert!(opportunity(&p,&w));
        let win=Objectives {injuries:0.,cards:0.,..w};assert!(!opportunity(&p,&win));
        p.metrics.added_injury_days=0.;p.cup_result.as_mut().unwrap().qualified=Some(1);assert!(opportunity(&p,&w));
        p.cup_result=None;p.score=[1.,0.];assert!(!opportunity(&p,&w));p.score=[1.,1.];assert!(opportunity(&p,&w));
    }
}
