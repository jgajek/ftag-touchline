//! Full-match evaluation of the live Follow policy, with explicit work accounting.
//! Regular Follow decisions use live_review::Session; native AI and penalty
//! resolution use the existing simulator. No recursive advisor review in tails.
use crate::{format::Result,simulation::{self,State,Rules,Objectives,FirstDecision,Report},
    match_policy::{Policy,Clubs},live_fixture::{Observation,Raw,Cup,Row,Club,Date},roster::Value};
use serde::Serialize;
#[derive(Clone,Default,Serialize)]
pub struct Audit {
    pub human_decisions:usize,pub native_decisions:usize,pub penalty_resolver_decisions:usize,
    pub reviews:usize,pub review_matches:usize,pub selected_interventions:usize,
    pub decision_forecasts:usize,pub review_forecasts:usize,pub execution_forecasts:usize,pub policy_cache_hits:usize,
    pub root_choices:Vec<ReviewRoot>,
}
#[derive(Clone,Serialize)]
pub struct ReviewRoot {pub period:u8,pub minute:f32,pub matches:usize,pub status:crate::endgame_review::Status,pub selected:Option<usize>,pub utility_gain:Option<f64>}
#[derive(Clone,Serialize)]
pub struct Evaluation {#[serde(flatten)] pub game:Report,pub advisor:Audit,pub review_enabled:bool,pub utility:Option<f64>,pub benefits:Option<[f64;11]>}
type LastDecision=Option<(u8,f32,String,bool,String)>;
fn allow_next(last:&LastDecision,period:u8,now:f32,key:&str)->bool {
    match last {
        Some((p,time,action,allow,old)) if *p==period && *time==now=>if old==key {*allow}else{action!="end_turn"},
        _=>true,
    }
}
fn clubs(initial:&State)->Result<Clubs> {
    let side=crate::simulation_search::human_side(initial)?;
    let text=|side:usize,key|->Result<String>{initial.contact_context.restarts[side].roster.as_ref().ok_or("Missing Follow club")?
        .team_fields.iter().find(|(k,_)|k==key).and_then(|(_,v)|v.text()).map(str::to_string).ok_or("Missing Follow club identity".into())};
    Ok(Clubs{human:text(side,"name")?,opponent:text(1-side,"name")?,human_country:Some(text(side,"country")?),opponent_country:Some(text(1-side,"country")?)})
}
/// Private, in-memory continuation. No caller can substitute another squad,
/// plan or random stream into a retained prefix.
#[derive(Clone)]
pub struct Prefix {
    initial:State,rules:Rules,plan:Policy,
    state:State,session:crate::live_review::Session,audit:Audit,
    events:Vec<simulation::Event>,xp:[f64;2],development_xp:[f64;2],decisions:usize,flags:[bool;6],last:LastDecision,
    reserve_choice_opportunity:bool,manager_change_opportunity:bool,possession_exit_opportunity:bool,
}
pub struct Prepared {control:Evaluation,prefix:Option<Prefix>}
#[path="follow_reserve_prefix.rs"]
mod reserve_prefix;
pub use reserve_prefix::{ReservePrepared,ReserveReuse,prepare_reserve_source};
#[derive(Clone,Copy,Default,Serialize)]
pub struct RemainingWork {pub attempts:usize,pub inspection_forecasts:usize}
#[derive(Serialize)]
pub struct Reused {
    pub evaluation:Evaluation,pub skipped_prefix_decisions:usize,pub skipped_reported_forecasts:usize,
    pub remaining_reported_forecasts:usize,pub retained_root:bool,
}
impl Prepared {
    /// Collected control history. `prepare_to_review` stops this at the review root;
    /// an incomplete collection is never a scored full-match outcome.
    pub fn control(&self)->&Evaluation {&self.control}
    pub fn has_review_root(&self)->bool {self.prefix.is_some()}
    pub fn prefix_decisions(&self)->usize {self.prefix.as_ref().map_or(self.control.game.decisions,|p|p.decisions)}
    /// Remaining attempt units for this immutable prefix: one resumed Follow
    /// tail plus the actual review-choice upper bound, or zero without a root.
    pub fn remaining_attempt_bound(&self,requested:Objectives)->Result<usize> {
        Ok(self.remaining_work_bound(requested)?.attempts)
    }
    /// Inspection work is additional to forecasts reported by the game replay.
    pub fn remaining_work_bound(&self,requested:Objectives)->Result<RemainingWork> {
        requested.validate()?;
        let Some(prefix)=&self.prefix else{return Ok(RemainingWork::default());};
        let(native,_,_)=projection(&prefix.state)?;
        let clock=native.contact_context.turn_state.as_ref().ok_or("Missing retained review clock")?;
        let now=native.contact_context.game.duration+clock.duration_base;
        let key=crate::match_checkpoint::state_digest(&native)?;
        let allow=allow_next(&prefix.last,clock.period,now,&key);
        let bound=prefix.session.review_match_bound(&prefix.plan,&clubs(&prefix.initial)?,allow,requested)?;
        Ok(RemainingWork{attempts:1+bound.matches,inspection_forecasts:bound.decision_forecasts})
    }
    /// Global scoring priorities may change; the captured local move policy,
    /// setup, manager choices and RNG stay fixed. Earlier XP remains common.
    pub fn review(&self,requested:Objectives)->Result<Reused> {
        requested.validate()?;
        if let Some(prefix)=&self.prefix {
            let skipped=prefix.audit.decision_forecasts+prefix.audit.review_forecasts+prefix.audit.execution_forecasts;
            let evaluation=run_inner(&prefix.initial,&prefix.rules,&prefix.plan,requested,true,Some(prefix),None,false,None)?;
            let remaining=evaluation.game.replays.checked_sub(skipped).ok_or("Invalid retained work ledger")?;
            Ok(Reused{evaluation,skipped_prefix_decisions:prefix.decisions,skipped_reported_forecasts:skipped,remaining_reported_forecasts:remaining,retained_root:true})
        }else{
            // A complete control with no eligible root has no intervention to
            // apply. Preserve incomplete/faulted outcomes as unknown too.
            let mut evaluation=self.control.clone();evaluation.review_enabled=true;
            let points=crate::cup_match::result_points(evaluation.game.score,evaluation.game.cup_result.as_ref(),0);
            let complete=evaluation.game.complete && evaluation.game.failure.is_none();
            evaluation.utility=complete.then(||evaluation.game.metrics[0].utility(&requested,points));
            evaluation.benefits=complete.then(||evaluation.game.metrics[0].benefits(points));
            Ok(Reused{skipped_prefix_decisions:evaluation.game.decisions,skipped_reported_forecasts:evaluation.game.replays,
                evaluation,remaining_reported_forecasts:0,retained_root:false})
        }
    }
}
pub fn prepare(initial:&State,rules:&Rules,plan:&Policy,requested:Objectives)->Result<Prepared> {
    let mut prefix=None;let control=run_inner(initial,rules,plan,requested,false,None,Some(&mut prefix),false,None)?;
    Ok(Prepared{control,prefix})
}
/// Search-only collection: stop before the first eligible late decision.
/// Resume with `review`; if no root exists, keep the actual terminal/unknown
/// control result. No unreviewed tail is needed to rank the resumed match.
pub fn prepare_to_review(initial:&State,rules:&Rules,plan:&Policy,requested:Objectives)->Result<Prepared> {
    let mut prefix=None;let control=run_inner(initial,rules,plan,requested,false,None,Some(&mut prefix),true,None)?;
    Ok(Prepared{control,prefix})
}
/// Synthetic schedule identity for an explicitly prepared virtual fixture. It
/// does not infer an actual campaign date, round, prior score or group standings.
fn fixture(state:&State)->Result<Observation> {
    let identity=|logical:u8|->Result<Club>{
        let side=state.sides.iter().position(|v|*v==logical).ok_or("Invalid Follow club mapping")?;
        let r=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing Follow roster")?;
        let get=|key|r.team_fields.iter().find(|(k,_)|k==key).map(|(_,v)|v).ok_or("Missing Follow fixture identity");
        let country=get("country")?.text().ok_or("Missing Follow country")?.into();let id=get("id")?.number()?;
        if !id.is_finite() || id<0. || id.fract()!=0. {return Err("Invalid Follow fixture club ID".into());}
        Ok(Club{country,id:id as u32})
    };
    let (competition,setup,cup,tour)=if let Some(cup)=&state.cup {
        let setup=[identity(cup.setup_clubs[0])?,identity(cup.setup_clubs[1])?];
        let round=Value::Text(cup.fixture.round.clone());
        (cup.competition.clone(),setup.clone(),Some(Cup{group_progress:cup.fixture.group.clone(),round:round.clone(),part_count:cup.fixture.part_count,
            away_goals:cup.fixture.away_goals,group:cup.fixture.group.is_some(),start_date_shared:cup.fixture.part==0,
            teams:setup.to_vec(),rows:vec![Row{teams:[0,1],score0:cup.fixture.first_leg_score,date:None}]}),round)
    }else {
        let id=state.contact_context.restarts[0].roster.as_ref().and_then(|r|r.match_id.clone()).ok_or("Missing Follow competition")?;
        (id,[identity(0)?,identity(1)?],None,Value::Number(0.))
    };
    Observation::capture(Raw{competition,match_tour:tour,date:Date{year:2027,month:1,day:1},setup,cup},&state.contact_context)
}
fn projection(state:&State)->Result<(State,Observation,bool)> {
    let mut p=crate::match_ledger::accounting_state(&state.scene,&state.draw_snapshot,&state.contact_context)?;
    for player in p.contact_context.players.values_mut(){player.ability_state=None;}
    p.native_ai_snapshot=state.native_ai_snapshot.clone();p.cup=state.cup.clone();
    let observation=fixture(&p)?;p.cup=observation.for_state(&p)?;
    // This in-memory continuation needs readiness, without a transport packet.
    let ready=crate::match_execution::validate_native_capture(&p.contact_context).is_ok();
    let complete=ready && !p.contact_context.restarts.iter().filter_map(|r|r.phase.as_ref()).any(|phase|phase.kind=="penalty");
    Ok((p,observation,complete))
}
pub fn run(initial:&State,rules:&Rules,plan:&Policy,requested:Objectives,review_enabled:bool)->Result<Evaluation> {
    run_inner(initial,rules,plan,requested,review_enabled,None,None,false,None)
}
/// Offline counterfactual at one exact private checkpoint. The original Follow
/// policy and native opponent resume after this normally validated operation.
/// Ordinary planning work at the replaced decision is still counted.
pub struct ForcedDecision {pub event_index:usize,pub before_digest:String,pub choice:FirstDecision}
pub fn run_with_forced_decision(initial:&State,rules:&Rules,plan:&Policy,requested:Objectives,
    review_enabled:bool,forced:&ForcedDecision)->Result<Evaluation> {
    let mut result=run_inner_with_forced(initial,rules,plan,requested,review_enabled,None,None,false,None,Some(forced))?;
    result.game.warnings.push(format!("Offline counterfactual: one normally validated human decision was forced at event {}; later decisions resumed Follow.",forced.event_index));
    Ok(result)
}
fn run_inner(initial:&State,rules:&Rules,plan:&Policy,requested:Objectives,review_enabled:bool,
    resume:Option<&Prefix>,retain:Option<&mut Option<Prefix>>,stop_at_root:bool,
    reserve_retain:Option<&mut Option<Prefix>>)->Result<Evaluation> {
    run_inner_with_forced(initial,rules,plan,requested,review_enabled,resume,retain,stop_at_root,reserve_retain,None)
}
fn run_inner_with_forced(initial:&State,rules:&Rules,plan:&Policy,requested:Objectives,review_enabled:bool,
    resume:Option<&Prefix>,mut retain:Option<&mut Option<Prefix>>,stop_at_root:bool,
    mut reserve_retain:Option<&mut Option<Prefix>>,forced:Option<&ForcedDecision>)->Result<Evaluation> {
    let possession_exits=crate::possession_exit_opportunity::Scope::enter();
    let manager_changes=crate::manager_change_opportunity::Scope::enter();
    let reserve_choices=crate::reserve_choice_opportunity::Scope::enter();
    #[cfg(feature="search-profile")]
    let _total=crate::search_profile::scope("follow_total");
    #[cfg(feature="search-profile")]
    let mut _phase=crate::search_profile::scope("follow_initialize");
    simulation::validate(initial,rules)?;requested.validate()?;
    if initial.contact_context.game.duration!=0. || initial.contact_context.turn_state.as_ref()
        .is_none_or(|t|t.period!=1 || t.duration_base!=0. || t.terminated) {
        return Err("Full Follow evaluation requires an untouched kickoff".into());
    }
    if rules.opponent!=simulation::Opponent::NativeAi {return Err("Follow evaluation requires the unchanged native AI opponent".into());}
    if serde_json::to_vec(&(&rules.policies[0],rules.objectives[0],rules.management[0])).unwrap()
        !=serde_json::to_vec(&(&plan.policy,plan.objectives,plan.management)).unwrap() {return Err("Follow evaluation rules differ from its plan".into());}
    let clubs=clubs(initial)?;
    let mut state=initial.clone();let mut session=crate::live_review::Session::default();let mut audit=Audit::default();
    let mut events=vec![];let mut xp=[0.;2];let mut development_xp=[0.;2];let mut decisions=0;let mut failure=None;
    let mut flags=[false;6];let mut last:LastDecision=None;let mut root_collected=false;
    if let Some(p)=resume {
        if p.possession_exit_opportunity {crate::possession_exit_opportunity::record();}
        if p.manager_change_opportunity {crate::manager_change_opportunity::record();}
        if p.reserve_choice_opportunity {crate::reserve_choice_opportunity::record();}
        state=p.state.clone();session=p.session.clone();audit=p.audit.clone();events=p.events.clone();xp=p.xp;development_xp=p.development_xp;
        decisions=p.decisions;flags=p.flags;last=p.last.clone();
    }
    #[cfg(feature="search-profile")]
    _phase.next("follow_loop");
    let mut forced_applied=false;
    while decisions<rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().unwrap();
        if clock.terminated && clock.period==1 {
            match simulation::start_second_half(&state,rules) {Ok(next)=>state=next,Err(error)=>{failure=Some(crate::simulation_failure::Failure::classify(error,false,None));break;}}
        }
        let c=&state.contact_context;let clock=c.turn_state.as_ref().unwrap();
        let finishing=clock.terminated && clock.period==2;
        let active=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
        let human=state.sides[active as usize]==0 && !finishing;
        let (mut first,mut planning)=if !finishing {
            let (native,observation,complete)={
                #[cfg(feature="search-profile")]
                let _timing=crate::search_profile::scope("follow_projection");
                projection(&state)?
            };
            let(accounting,token)={
                #[cfg(feature="search-profile")]
                let _timing=crate::search_profile::scope("follow_observe");
                session.observe_borrowed(1,&native,observation,complete)?
            };
            if decisions==0 && !accounting.original_basis_known {return Err("Full Follow evaluation could not establish the kickoff metric basis".into());}
            if human {
                if reserve_retain.as_ref().is_some_and(|slot|slot.is_none()) && reserve_choices.seen() {
                    return Err("Reserve influence occurred outside a retained advice boundary".into());
                }
                // The first full-match review may inspect future rest requests.
                // Retain before it even when ordinary decisions still agree.
                if let Some(slot)=reserve_retain.as_deref_mut() {
                    if slot.is_none() && token.is_some() && plan.management.alternate_reserve_choice().is_some() {
                        *slot=Some(Prefix{reserve_choice_opportunity:reserve_choices.seen(),possession_exit_opportunity:possession_exits.seen(),manager_change_opportunity:manager_changes.seen(),
                            initial:initial.clone(),rules:rules.clone(),plan:plan.clone(),state:state.clone(),session:session.clone(),
                            audit:audit.clone(),events:events.clone(),xp,development_xp,decisions,flags,last:last.clone()});
                    }
                }
                if token.is_some() {if let Some(slot)=retain.as_deref_mut() {if slot.is_none() {
                    *slot=Some(Prefix{reserve_choice_opportunity:reserve_choices.seen(),possession_exit_opportunity:possession_exits.seen(),manager_change_opportunity:manager_changes.seen(),initial:initial.clone(),rules:rules.clone(),plan:plan.clone(),
                        state:state.clone(),session:session.clone(),audit:audit.clone(),events:events.clone(),xp,development_xp,decisions,flags,last:last.clone()});
                }}}
                if stop_at_root && token.is_some() {root_collected=true;break;}
                let now=c.game.duration+clock.duration_base;
                // Same live Follow rule: repeated captures retain their guard;
                // a changed capture at the same clock suppresses another pass.
                let key={
                    #[cfg(feature="search-profile")]
                    let _timing=crate::search_profile::scope("follow_cycle_digest");
                    crate::match_checkpoint::state_digest(&native)?
                };
                let allow=allow_next(&last,clock.period,now,&key);
                let collect_reserve=reserve_retain.as_ref().is_some_and(|slot|slot.is_none())
                    && plan.management.alternate_reserve_choice().is_some();
                debug_assert!(!collect_reserve || token.is_none());
                let prior_evidence=collect_reserve.then(||(reserve_choices.seen(),manager_changes.seen()));
                // A query-local scope includes recursive route/reply inspection.
                // Save the unchanged state only on its first disagreement.
                let reserve_query=collect_reserve.then(crate::reserve_choice_opportunity::Scope::enter);
                let advice={
                #[cfg(feature="search-profile")]
                let _timing=crate::search_profile::scope("follow_advice");
                let ai=native.native_ai_snapshot.as_ref().ok_or("Missing native Follow AI")?;
                let result=if review_enabled && token.is_some() {
                    session.evaluate(token.as_deref(),&native.scene,&native.draw_snapshot,&native.contact_context,plan,&clubs,ai,allow,Some(requested))
                }else{
                    crate::live_review::Session::evaluate_unreviewed(&native.scene,&native.draw_snapshot,&native.contact_context,plan,&clubs,ai,allow)
                };
                match result {
                    Ok(advice)=>advice,Err(error)=>{failure=Some(crate::simulation_failure::Failure::classify(error,false,c.restarts.iter().find_map(|r|r.phase.as_ref()).map(|p|p.kind.as_str())));break;},
                }
                };
                if reserve_query.as_ref().is_some_and(|scope|scope.seen()) {
                    if let Some(slot)=reserve_retain.as_deref_mut() {
                        let(prior_reserve,prior_manager)=prior_evidence.unwrap();
                        *slot=Some(Prefix{reserve_choice_opportunity:prior_reserve,manager_change_opportunity:prior_manager,possession_exit_opportunity:possession_exits.seen(),
                            initial:initial.clone(),rules:rules.clone(),plan:plan.clone(),state:state.clone(),session:session.clone(),
                            audit:audit.clone(),events:events.clone(),xp,development_xp,decisions,flags,last:last.clone()});
                    }
                }
                drop(reserve_query);
                let step=advice.advice.lines.first().and_then(|l|l.steps.first()).ok_or("No Follow decision")?;
                #[cfg(feature="crossing-audit")]
                crate::turn_search::crossing_audit::record(&native,step)?;
                flags[0]|=step.setpiece_opportunity;let choice=FirstDecision::from_step(step)?;last=Some((clock.period,now,step.action.clone(),allow,key));
                audit.human_decisions+=1;audit.decision_forecasts+=advice.advice.replays;audit.policy_cache_hits+=usize::from(advice.advice.cache_hit);
                if let Some(review)=advice.endgame_review {
                    audit.review_forecasts+=review.continuation_forecasts+review.selected_replay_forecasts;
                    if matches!(review.status,crate::endgame_review::Status::Reviewed|crate::endgame_review::Status::NoAlternatives) {
                        audit.reviews+=1;audit.review_matches+=review.matches;audit.selected_interventions+=usize::from(review.selected_alternative.is_some());
                        audit.root_choices.push(ReviewRoot{period:clock.period,minute:now,matches:review.matches,status:review.status,selected:review.selected_alternative,utility_gain:review.utility_gain});
                    }
                }
                (Some(choice),Some(step.clone()))
            }else {audit.native_decisions+=1;(None,None)}
        }else{(None,None)};
        let replacing=forced.filter(|f|!forced_applied && f.event_index==events.len());
        if let Some(replacement)=replacing {
            if first.is_none() {return Err("Forced Follow decision must address a human planning event".into());}
            if crate::match_checkpoint::state_digest(&state)?!=replacement.before_digest {
                return Err("Forced Follow private checkpoint does not match".into());
            }
            first=Some(replacement.choice.clone());planning=None;forced_applied=true;
        }
        let one_rules=Rules{track_development:rules.track_development||requested.development>0.,max_decisions:if finishing {rules.max_decisions-decisions}else{1},..rules.clone()};
        let out={
            #[cfg(feature="search-profile")]
            let _timing=crate::search_profile::scope("follow_execute");
            if let Some(first)=first {simulation::run_with_first_decision(&state,&one_rules,&first)?}else{simulation::run(&state,&one_rules)?}
        };
        if replacing.is_some() {
            if let (Some((_,_,action,_,_)),Some(event))=(&mut last,out.events.first()) {*action=event.step.action.clone();}
        }
        if let Some(expected)=planning {
            #[cfg(feature="search-profile")]
            let _timing=crate::search_profile::scope("follow_execution_check");
            if out.failure.is_none() && out.events.len()==1 && serde_json::to_value((&expected,&expected.native_logic,expected.saved_shots)).unwrap()!=serde_json::to_value((&out.events[0].step,&out.events[0].step.native_logic,out.events[0].step.saved_shots)).unwrap() {
                return Err("Live Follow advice metadata differs from its executed native operation".into());
            }
        }
        audit.execution_forecasts+=out.replays;if finishing {audit.penalty_resolver_decisions+=out.decisions;}
        for i in 0..2 {xp[i]+=out.metrics[i].positional_xp;development_xp[i]+=out.metrics[i].development_xp;}
        flags[0]|=out.setpiece_opportunity;flags[1]|=out.opponent_corner_goal;flags[2]|=out.rest_opportunity;
        flags[3]|=out.late_rest_opportunity;flags[4]|=out.late_lead_opportunity;flags[5]|=out.late_chase_opportunity;
        decisions+=out.decisions;let stop=out.complete || out.failure.is_some() || out.decisions==0;
        failure=out.failure;events.extend(out.events);state=out.state;if stop {break;}
    }
    #[cfg(feature="search-profile")]
    _phase.next("follow_finish");
    if reserve_retain.as_ref().is_some_and(|slot|slot.is_none()) && reserve_choices.seen() {
        return Err("Reserve influence occurred outside a retained advice boundary".into());
    }
    let cup_result=crate::cup_match::outcome(&state)?;
    let complete=state.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period==2)
        && !cup_result.as_ref().is_some_and(|c|c.shootout_pending);
    let mut metrics=crate::simulation_metrics::between(initial,&state)?;for i in 0..2 {metrics[i].positional_xp=xp[i];metrics[i].development_xp=development_xp[i];}
    if forced.is_some() && !forced_applied {return Err("Forced Follow target event was not reached".into());}
    let stop=failure.as_ref().map(|f|f.message.clone()).unwrap_or_else(||if complete {"Full time".into()}else if root_collected {"Review root collected".into()}else{"Decision limit".into()});
    let score=simulation::score(&state);
    let points=crate::cup_match::result_points(score,cup_result.as_ref(),0);
    let utility=(complete && failure.is_none()).then(||metrics[0].utility(&requested,points));
    let benefits=(complete && failure.is_none()).then(||metrics[0].benefits(points));
    Ok(Evaluation{review_enabled,utility,benefits,game:Report{reserve_choice_opportunity:reserve_choices.seen(),possession_exit_opportunity:possession_exits.seen(),manager_change_opportunity:manager_changes.seen(),state,score,complete,stop,failure,decisions,
        replays:audit.decision_forecasts+audit.review_forecasts+audit.execution_forecasts,events,metrics,cup_result,
        setpiece_opportunity:flags[0],opponent_corner_goal:flags[1],rest_opportunity:flags[2],late_rest_opportunity:flags[3],late_lead_opportunity:flags[4],late_chase_opportunity:flags[5],
        warnings:vec!["Regular human decisions use the live Follow session; native opponent decisions and penalty resolution use the existing native simulator.".into(),
            "Forecast counts include planning, bounded review tails and execution; policy cache hits are reported separately.".into()]},advisor:audit})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn initial()->State {serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()}
    fn plan(r:&Rules)->Policy {Policy{label:"Controlled Follow".into(),policy:r.policies[0].clone(),objectives:r.objectives[0],management:r.management[0]}}
    fn rules()->Rules {let mut r=Rules::default();r.policies[0].beam_width=1;r.policies[0].max_actions=1;r.policies[0].replay_budget=4;r}
    #[test]
    fn forced_identical_decision_preserves_follow_and_rejects_changed_checkpoint() {
        let s=initial();let frozen=crate::match_checkpoint::state_digest(&s).unwrap();
        let r=Rules{max_decisions:8,..rules()};let p=plan(&r);let baseline=run(&s,&r,&p,Default::default(),true).unwrap();
        let index=baseline.game.events.iter().position(|e|e.team==0).unwrap();let mut current=s.clone();
        for _ in 0..index {current=simulation::run(&current,&Rules{max_decisions:1,..r.clone()}).unwrap().state;}
        let mut forced=ForcedDecision{event_index:index,before_digest:crate::match_checkpoint::state_digest(&current).unwrap(),
            choice:FirstDecision::from_step(&baseline.game.events[index].step).unwrap()};
        let same=run_with_forced_decision(&s,&r,&p,Default::default(),true,&forced).unwrap();
        assert_eq!(crate::match_checkpoint::state_digest(&same.game.state).unwrap(),crate::match_checkpoint::state_digest(&baseline.game.state).unwrap());
        let encoded=|e:&Evaluation|serde_json::to_vec(&(&e.game.events,e.game.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics)).unwrap();
        assert_eq!(encoded(&same),encoded(&baseline));assert_eq!(same.game.score,baseline.game.score);
        forced.before_digest="changed private state".into();
        assert!(run_with_forced_decision(&s,&r,&p,Default::default(),true,&forced).err().unwrap().contains("checkpoint"));
        forced.event_index=usize::MAX;
        assert!(run_with_forced_decision(&s,&r,&p,Default::default(),true,&forced).err().unwrap().contains("not reached"));
        assert_eq!(frozen,crate::match_checkpoint::state_digest(&s).unwrap());
    }
    #[test]
    fn controlled_toggle_is_identical_before_the_review_threshold() {
        let s=initial();let before=crate::match_checkpoint::state_digest(&s).unwrap();let r=Rules{max_decisions:3,..rules()};let p=plan(&r);
        let off=run(&s,&r,&p,Default::default(),false).unwrap();let on=run(&s,&r,&p,Default::default(),true).unwrap();
        assert_eq!(crate::match_checkpoint::state_digest(&off.game.state).unwrap(),crate::match_checkpoint::state_digest(&on.game.state).unwrap());
        assert_eq!(serde_json::to_value(&off.game.events).unwrap(),serde_json::to_value(&on.game.events).unwrap());
        assert_eq!(serde_json::to_value(&off.game.metrics).unwrap(),serde_json::to_value(&on.game.metrics).unwrap());
        assert!(on.utility.is_none());assert!(off.utility.is_none());assert_eq!(on.advisor.reviews,0);assert_eq!(on.advisor.review_matches,0);assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
    }
    #[test]
    fn full_follow_uses_original_metrics_and_accounts_for_review_cost() {
        let s=initial();let r=rules();let p=plan(&r);let result=run(&s,&r,&p,Default::default(),true).unwrap();
        assert!(result.game.complete || result.game.failure.is_some());assert!(result.advisor.reviews<=1);assert!(result.advisor.review_matches<=3);
        let mut expected=crate::simulation_metrics::between(&s,&result.game.state).unwrap();for i in 0..2 {expected[i].positional_xp=result.game.metrics[i].positional_xp;}
        assert_eq!(serde_json::to_value(expected).unwrap(),serde_json::to_value(&result.game.metrics).unwrap());
        assert_eq!(result.game.replays,result.advisor.decision_forecasts+result.advisor.review_forecasts+result.advisor.execution_forecasts);
        assert_eq!(result.game.decisions,result.game.events.len()+result.advisor.penalty_resolver_decisions);
    }
    #[test]
    fn follow_evaluation_rejects_proxy_opponents_and_mismatched_plans() {
        let s=initial();let mut r=rules();let p=plan(&r);r.opponent=simulation::Opponent::DiagnosticPlanner;
        assert!(run(&s,&r,&p,Default::default(),true).is_err());r.opponent=simulation::Opponent::NativeAi;r.policies[0].beam_width+=1;
        assert!(run(&s,&r,&p,Default::default(),true).is_err());
        let mut late=s;late.contact_context.game.duration=1.;let r=rules();
        assert!(run(&late,&r,&plan(&r),Default::default(),true).err().unwrap().contains("kickoff"));
    }
    #[test]
    fn retained_prefix_replays_the_same_full_match_and_can_be_used_twice() {
        let s=initial();let r=rules();let p=plan(&r);let requested=Objectives::default();
        let prepared=prepare(&s,&r,&p,requested).unwrap();let direct=run(&s,&r,&p,requested,true).unwrap();
        let frozen=crate::match_checkpoint::state_digest(&prepared.control().game.state).unwrap();
        let bound=prepared.remaining_attempt_bound(requested).unwrap();
        assert_eq!(bound,prepared.remaining_attempt_bound(requested).unwrap());
        let resumed=prepared.review(requested).unwrap();let repeated=prepared.review(requested).unwrap();
        assert_eq!(bound,usize::from(resumed.retained_root)+resumed.evaluation.advisor.review_matches);
        assert_eq!(frozen,crate::match_checkpoint::state_digest(&prepared.control().game.state).unwrap());
        assert_eq!(crate::match_checkpoint::state_digest(&resumed.evaluation.game.state).unwrap(),crate::match_checkpoint::state_digest(&direct.game.state).unwrap());
        assert_eq!(serde_json::to_value(&resumed.evaluation.game.events).unwrap(),serde_json::to_value(&direct.game.events).unwrap());
        assert_eq!(serde_json::to_value(&resumed.evaluation.game.metrics).unwrap(),serde_json::to_value(&direct.game.metrics).unwrap());
        assert_eq!(resumed.evaluation.utility,direct.utility);
        assert_eq!(crate::match_checkpoint::state_digest(&repeated.evaluation.game.state).unwrap(),crate::match_checkpoint::state_digest(&direct.game.state).unwrap());
        assert_eq!(resumed.skipped_reported_forecasts+resumed.remaining_reported_forecasts,resumed.evaluation.game.replays);
        assert!(resumed.skipped_prefix_decisions>0);
        let short=prepare_to_review(&s,&r,&p,requested).unwrap();
        assert!(short.has_review_root());assert!(!short.control().game.complete);assert!(short.control().utility.is_none());
        assert_eq!(short.control().game.stop,"Review root collected");
        assert_eq!(short.control().game.decisions,resumed.skipped_prefix_decisions);
        assert_eq!(short.control().game.replays,resumed.skipped_reported_forecasts);
        assert_eq!(bound,short.remaining_attempt_bound(requested).unwrap());
        let short_result=short.review(requested).unwrap();
        assert_eq!(crate::match_checkpoint::state_digest(&short_result.evaluation.game.state).unwrap(),crate::match_checkpoint::state_digest(&direct.game.state).unwrap());
        assert_eq!(serde_json::to_value(&short_result.evaluation.game.events).unwrap(),serde_json::to_value(&direct.game.events).unwrap());
        assert_eq!(serde_json::to_value(&short_result.evaluation.game.metrics).unwrap(),serde_json::to_value(&direct.game.metrics).unwrap());
        assert_eq!(short_result.evaluation.utility,direct.utility);
        assert_eq!(short.control().game.replays+short_result.remaining_reported_forecasts,direct.game.replays);

    }
    #[test]
    fn incomplete_control_without_an_eligible_root_stays_unscored_on_reuse() {
        let s=initial();let r=Rules{max_decisions:1,..rules()};let p=plan(&r);
        let prepared=prepare(&s,&r,&p,Default::default()).unwrap();let result=prepared.review(Objectives{energy:4.,..Default::default()}).unwrap();
        assert_eq!(prepared.remaining_attempt_bound(Objectives{energy:4.,..Default::default()}).unwrap(),0);
        assert!(!result.retained_root);assert!(!result.evaluation.game.complete);assert!(result.evaluation.utility.is_none());
        assert_eq!(result.remaining_reported_forecasts,0);
    }

}
