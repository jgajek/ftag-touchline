//! One bounded full-match review at the first human decision after minute 80.
//! Opponent decisions and all subsequent human policies remain unchanged.
use crate::{format::Result,match_checkpoint::Checkpoint,match_policy::{self,Advice,Policy,Clubs},
    simulation::{self,State,FirstDecision},simulation_metrics::TeamMetrics,turn_search};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::time::Instant;

fn digest<T:Serialize>(value:&T)->Result<String> {
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(value).map_err(|e|e.to_string())?)))
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    epoch:String,root:Option<String>,choice:Option<FirstDecision>,binding:String,
}
impl Ledger {
    fn new(epoch:String)->Result<Self> {let mut s=Self{epoch,root:None,choice:None,binding:String::new()};s.seal()?;Ok(s)}
    fn seal(&mut self)->Result<()> {self.binding=digest(&(&self.epoch,&self.root,&self.choice))?;Ok(())}
    fn validate(&self,epoch:&str)->Result<()> {
        if self.epoch!=epoch || self.root.is_some()!=self.choice.is_some()
            || self.binding!=digest(&(&self.epoch,&self.root,&self.choice))? {
            return Err("Endgame review ledger is stale or changed".into());
        }
        Ok(())
    }
}
#[derive(Clone,Serialize)]
pub struct Trial {
    pub choice:FirstDecision,pub complete:bool,pub utility:Option<f64>,
    pub score:Option<[f32;2]>,pub cup_result:Option<crate::cup_match::Outcome>,
    pub metrics:Option<[TeamMetrics;2]>,pub continuation_forecasts:usize,
    /// Present only when absolute earlier XP is unknown. The XP component and
    /// utility omit a common prefix; metrics above remain absent in that case.
    #[serde(skip_serializing_if="Option::is_none")]
    pub comparison_metrics:Option<crate::match_checkpoint::ComparisonMetrics>,
    pub failure:Option<crate::simulation_failure::Failure>,pub error:Option<String>,
}
#[derive(Clone,Copy,Serialize,PartialEq,Eq,Debug)]
#[serde(rename_all="snake_case")]
pub enum Status {BeforeThreshold,AlreadyReviewed,ReusedDecision,NoAlternatives,Reviewed}
#[derive(Clone,Serialize)]
pub struct Review {
    pub status:Status,pub baseline:Option<Trial>,pub alternatives:Vec<Trial>,
    pub selected_alternative:Option<usize>,pub utility_gain:Option<f64>,
    pub matches:usize,pub continuation_forecasts:usize,pub selected_replay_forecasts:usize,
}
#[derive(Clone,Serialize)]
pub struct Response {pub advice:Advice,pub review:Review,pub ledger:Ledger}
fn response(mut advice:Advice,review:Review,ledger:Ledger,started:Instant)->Response {
    advice.elapsed_ms=started.elapsed().as_millis() as u64;
    if review.matches>0 || review.selected_replay_forecasts>0 {advice.cache_hit=false;}
    Response{advice,review,ledger}
}

fn proposals(state:&State)->Vec<FirstDecision> {
    let c=&state.contact_context;let side=c.active_team();
    if side>1 || state.sides[side as usize]!=0 || !crate::turns::can_end(c,side) {return vec![];}
    let mut out=vec![];
    if state.zero_time_passes<2 {
        if let Some(p)=state.scene.players.iter().find(|p|p.team==side && !p.wall) {
            out.push(FirstDecision::Play{actor:p.id,action:"end_turn".into(),target:[p.x,p.y],receiver:None});
        }
    }
    let restart=&c.restarts[side as usize];
    if restart.ball_slot>=0 {
        if let Some(man)=restart.roster.as_ref().and_then(|r|r.active.get(restart.ball_slot as usize)) {
            if let Some(p)=state.scene.players.iter().find(|p|p.id==man.field_id && p.team==side && !p.wall) {
                let keeper=p.goalkeeper.unwrap_or(matches!(p.class.as_str(),"G"|"GK"));
                let goal=if side==0 {0}else{11};let inner=if side==0 {1}else{10};
                if !(keeper && (p.x==goal && p.y==3 || p.x==inner && (2..=4).contains(&p.y))) {
                    out.push(FirstDecision::Play{actor:p.id,action:"hold".into(),target:[p.x,p.y],receiver:None});
                }
            }
        }
    }
    out
}
fn review_choices(state:&State,first:&FirstDecision)->Result<Vec<FirstDecision>> {
    let first_key=digest(first)?;let mut choices=vec![];
    for candidate in proposals(state) {if digest(&candidate)?!=first_key {choices.push(candidate);}}
    Ok(choices)
}
/// Exact upper bound on continuation trials, without running any trial. The
/// unchanged first decision excludes its duplicate from the passive choices.
#[derive(Clone,Copy,Default)]
pub(crate) struct MatchBound {pub matches:usize,pub decision_forecasts:usize}
pub(crate) fn match_bound(current:&State,plan:&Policy,clubs:&Clubs,checkpoint:&Checkpoint,ledger:Option<&Ledger>)->Result<MatchBound> {
    let state=checkpoint.restore_for(current,plan)?;let epoch=checkpoint.review_epoch()?;
    if let Some(ledger)=ledger {ledger.validate(&epoch)?;if ledger.root.is_some() {return Ok(MatchBound::default());}}
    let clock=state.contact_context.turn_state.as_ref().ok_or("Missing review clock")?;
    if clock.period!=2 || state.contact_context.game.duration+clock.duration_base<80. || clock.terminated {return Ok(MatchBound::default());}
    let advice=match_policy::inspect_checkpoint(&state,plan,clubs,checkpoint)?;
    let first=FirstDecision::from_step(advice.lines.first().and_then(|l|l.steps.first()).ok_or("No baseline Follow decision")?)?;
    let choices=review_choices(&state,&first)?;
    Ok(MatchBound{matches:if choices.is_empty() {0}else{1+choices.len()},decision_forecasts:advice.replays})
}
fn trial(state:&State,checkpoint:&Checkpoint,choice:FirstDecision)->Result<Trial> {
    let rules=simulation::Rules{max_decisions:checkpoint.rules().max_decisions.min(1500),..checkpoint.rules().clone()};
    match simulation::run_with_first_decision(state,&rules,&choice) {
        Ok(report)=>{
            let complete=report.complete && report.failure.is_none();
            let mut comparison=checkpoint.comparison_metrics(&report.state,report.metrics.each_ref().map(|m|m.positional_xp))?;
            // The unknown weighted-XP prefix is constant across continuation choices.
            for club in 0..2 {comparison.metrics[club].development_xp=report.metrics[club].development_xp;}
            let utility=complete.then(||comparison.metrics[0].utility(&checkpoint.requested(),
                crate::cup_match::result_points(report.score,report.cup_result.as_ref(),0)));
            let (metrics,comparison_metrics)=if comparison.xp_scope.is_whole() {(Some(comparison.metrics),None)}else{(None,Some(comparison))};
            Ok(Trial{choice,complete,utility,score:Some(report.score),cup_result:report.cup_result,
                metrics,comparison_metrics,continuation_forecasts:report.replays,failure:report.failure,error:None})
        },
        Err(error)=>Ok(Trial{choice,complete:false,utility:None,score:None,cup_result:None,metrics:None,
            comparison_metrics:None,continuation_forecasts:0,failure:None,error:Some(error)}),
    }
}
fn replace_next(advice:&mut Advice,state:&State,plan:&Policy,checkpoint:&Checkpoint,choice:&FirstDecision)->Result<usize> {
    let one=simulation::run_with_first_decision(state,&simulation::Rules{max_decisions:1,..checkpoint.rules().clone()},choice)?;
    if one.failure.is_some() || one.events.len()!=1 {return Err("Selected endgame decision did not replay as one legal operation".into());}
    let step=one.events[0].step.clone();
    advice.lines=vec![turn_search::intervention_line(state,&one.state,step,plan)?];
    Ok(one.replays)
}
/// Complete context is mandatory. Ordinary live advice remains available when
/// it has not been captured; this API never invents a fixture or XP ledger.
pub fn evaluate(current:&State,plan:&Policy,clubs:&Clubs,checkpoint:&Checkpoint,ledger:Option<&Ledger>)->Result<Response> {
    let started=Instant::now();
    let state=checkpoint.restore_for(current,plan)?;let epoch=checkpoint.review_epoch()?;
    let mut ledger=match ledger {Some(l)=>{l.validate(&epoch)?;l.clone()},None=>Ledger::new(epoch)?};
    let mut advice=match_policy::evaluate_checkpoint(&state,plan,clubs,checkpoint)?;
    let first=FirstDecision::from_step(advice.lines.first().and_then(|l|l.steps.first()).ok_or("No baseline Follow decision")?)?;
    let mut review=Review{status:Status::BeforeThreshold,baseline:None,alternatives:vec![],selected_alternative:None,
        utility_gain:None,matches:0,continuation_forecasts:0,selected_replay_forecasts:0};
    if let Some(root)=&ledger.root {
        if root==checkpoint.binding() {
            review.status=Status::ReusedDecision;
            let choice=ledger.choice.as_ref().unwrap();
            if digest(choice)?!=digest(&first)? {review.selected_replay_forecasts=replace_next(&mut advice,&state,plan,checkpoint,choice)?;}
        }else{review.status=Status::AlreadyReviewed;}
        return Ok(response(advice,review,ledger,started));
    }
    let clock=state.contact_context.turn_state.as_ref().ok_or("Missing review clock")?;
    if clock.period!=2 || state.contact_context.game.duration+clock.duration_base<80. || clock.terminated {
        return Ok(response(advice,review,ledger,started));
    }
    let choices=review_choices(&state,&first)?;
    let mut chosen=first.clone();
    review.status=if choices.is_empty() {Status::NoAlternatives}else{Status::Reviewed};
    if !choices.is_empty() {
        let baseline=trial(&state,checkpoint,first)?;
        let mut best=baseline.utility;
        review.continuation_forecasts+=baseline.continuation_forecasts;review.matches+=1;
        for choice in choices {
            let candidate=trial(&state,checkpoint,choice)?;
            if let (Some(current),Some(next))=(best,candidate.utility) {
                if next>current {
                    best=Some(next);chosen=candidate.choice.clone();review.selected_alternative=Some(review.alternatives.len());
                }
            }
            review.continuation_forecasts+=candidate.continuation_forecasts;review.matches+=1;
            review.alternatives.push(candidate);
        }
        review.utility_gain=best.zip(baseline.utility).map(|(a,b)|a-b);
        review.baseline=Some(baseline);
        if review.selected_alternative.is_some() {
            review.selected_replay_forecasts=replace_next(&mut advice,&state,plan,checkpoint,&chosen)?;
            advice.warnings.push("The next decision was selected by a bounded full-match endgame comparison using your requested match objectives. Later decisions resume the selected plan.".into());
        }
    }
    ledger.root=Some(checkpoint.binding().into());ledger.choice=Some(chosen);ledger.seal()?;
    Ok(response(advice,review,ledger,started))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_ledger_roundtrip_rejects_changed_choice_and_match_epoch() {
        let mut ledger=Ledger::new("a".repeat(64)).unwrap();
        ledger.root=Some("b".repeat(64));ledger.choice=Some(FirstDecision::Play{actor:1,action:"hold".into(),target:[5,3],receiver:None});ledger.seal().unwrap();
        let mut round:Ledger=serde_json::from_value(serde_json::to_value(&ledger).unwrap()).unwrap();
        round.validate(&"a".repeat(64)).unwrap();assert!(round.validate(&"c".repeat(64)).is_err());
        round.choice=None;assert!(round.validate(&"a".repeat(64)).is_err());
    }
    #[test]
    fn native_gates_prevent_passive_choices_at_kickoff_or_in_a_cycle() {
        let mut s:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        assert!(proposals(&s).is_empty());
        for r in &mut s.contact_context.restarts {r.first_move=false;}
        s.zero_time_passes=2;
        assert!(proposals(&s).iter().all(|p|!matches!(p,FirstDecision::Play{action,..} if action=="end_turn")));
    }
}
