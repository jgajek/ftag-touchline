//! Rust-owned live capture and one-use review ownership. No game writes.
use crate::{format::Result,simulation::{State,Rules,Objectives},match_policy::{self,Policy,Clubs},
    match_ledger::{Ledger,Readout},live_fixture::Observation,endgame_review};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::{borrow::Cow,collections::BTreeMap,sync::{Mutex,OnceLock}};
fn digest<T:Serialize>(v:&T)->Result<String>{Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))}
#[derive(Clone)]
struct Capture {id:String,state:State,fixture:Observation}
#[derive(Clone,Default)]
pub struct Session {pid:Option<u32>,accounting:Option<Ledger>,accounting_reset:Option<String>,epoch:Option<String>,capture:Option<Capture>,reviews:BTreeMap<String,endgame_review::Ledger>}
#[derive(Serialize)]
pub struct Advice {
    #[serde(flatten)] pub advice:match_policy::Advice,
    #[serde(skip_serializing_if="Option::is_none")] pub endgame_review:Option<endgame_review::Review>,
}
pub fn session()->&'static Mutex<Session>{static STORE:OnceLock<Mutex<Session>>=OnceLock::new();STORE.get_or_init(||Mutex::new(Session::default()))}
impl Session {
    pub fn invalidate_capture(&mut self){self.capture=None;}
    pub fn accounting_reset(&self)->Option<&str>{self.accounting_reset.as_deref()}
    /// Read-only work planning for a Rust-owned, already observed review root.
    /// Uses the same checkpoint, cycle setting and first-decision policy as
    /// evaluate; it cannot spend a review or replace its retained capture.
    pub(crate) fn review_match_bound(&self,plan:&Policy,clubs:&Clubs,allow_end_turn:bool,requested:Objectives)->Result<endgame_review::MatchBound> {
        let capture=self.capture.as_ref().ok_or("Missing retained review capture")?;
        let mut incoming=capture.state.clone();incoming.zero_time_passes=if allow_end_turn {0}else{2};
        let mut rules=Rules::default();rules.policies[0]=plan.policy.clone();rules.objectives[0]=plan.objectives;rules.management[0]=plan.management;
        let frame=crate::match_checkpoint::Checkpoint::capture_live_comparison(&incoming,
            self.accounting.as_ref().ok_or("Missing live match accounting")?,&capture.fixture,&rules,plan,requested)?;
        let epoch=frame.review_epoch()?;
        endgame_review::match_bound(&incoming,plan,clubs,&frame,self.reviews.get(&epoch))
    }
    /// Called only after matching native snapshots. `execution_complete` also
    /// excludes penalty workspaces, whose dedicated advisor retains ownership.
    pub fn observe(&mut self,pid:u32,state:State,fixture:Observation,execution_complete:bool)->Result<(Readout,Option<String>)> {
        self.observe_inner(pid,Cow::Owned(state),fixture,execution_complete)
    }
    /// Offline Follow still owns the current projection after accounting.
    /// Retain a copy only when this observation actually opens a review root.
    pub(crate) fn observe_borrowed(&mut self,pid:u32,state:&State,fixture:Observation,execution_complete:bool)->Result<(Readout,Option<String>)> {
        self.observe_inner(pid,Cow::Borrowed(state),fixture,execution_complete)
    }
    fn observe_inner(&mut self,pid:u32,state:Cow<'_,State>,fixture:Observation,execution_complete:bool)->Result<(Readout,Option<String>)> {
        self.capture=None;
        let epoch=fixture.epoch(&state.contact_context,&state.draw_snapshot)?;
        if self.pid!=Some(pid) || self.epoch.as_ref()!=Some(&epoch) {
            self.accounting=None;self.accounting_reset=None;self.reviews.clear();self.pid=Some(pid);self.epoch=Some(epoch);
        }
        let next=match Ledger::observe(self.accounting.as_ref(),&state,&fixture) {
            Ok(next)=>next,
            Err(error)=>{let fresh=Ledger::observe(None,&state,&fixture)?;self.accounting_reset=Some(error);self.reviews.clear();fresh},
        };
        let readout=next.readout(&state)?;self.accounting=Some(next);
        let c=&state.contact_context;let clock=c.turn_state.as_ref().ok_or("Missing live review clock")?;
        let active=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
        let eligible=execution_complete && readout.original_basis_known && clock.period==2 && !clock.terminated
            && c.game.duration+clock.duration_base>=80. && active<2 && state.sides[active as usize]==0
            && state.native_ai_snapshot.as_ref().is_some_and(|ai|ai.continuation_complete && ai.warnings.is_empty());
        let id=if eligible {
            let id=digest(&(pid,crate::match_checkpoint::state_digest(&state)?,&fixture))?;
            self.capture=Some(Capture{id:id.clone(),state:state.into_owned(),fixture});Some(id)
        }else{None};
        Ok((readout,id))
    }
    /// Ordinary advice cannot access or mutate this Rust-owned Session.
    /// This permits retaining a pre-query continuation after inspecting advice.
    pub(crate) fn evaluate_unreviewed(scene:&crate::play_calculator::Scene,draw:&crate::draw_forecast::Snapshot,
        context:&crate::discipline::Captured,plan:&Policy,clubs:&Clubs,ai:&crate::native_ai::Snapshot,
        allow_end_turn:bool)->Result<Advice> {
        let mut advice=match_policy::evaluate(scene,draw,context,plan,clubs,ai,allow_end_turn)?;
        if context.turn_state.as_ref().is_some_and(|t|t.period==2 && context.game.duration+t.duration_base>=80.) {
            advice.warnings.push("Late-match comparison needs an unchanged live capture and a match record from kickoff. This decision follows the selected plan.".into());
        }
        Ok(Advice{advice,endgame_review:None})
    }
    pub fn evaluate(&mut self,token:Option<&str>,scene:&crate::play_calculator::Scene,draw:&crate::draw_forecast::Snapshot,
        context:&crate::discipline::Captured,plan:&Policy,clubs:&Clubs,ai:&crate::native_ai::Snapshot,
        allow_end_turn:bool,requested:Option<Objectives>)->Result<Advice> {
        let (Some(token),Some(requested))=(token,requested) else{
            return Self::evaluate_unreviewed(scene,draw,context,plan,clubs,ai,allow_end_turn);
        };
        let normal=||match_policy::evaluate(scene,draw,context,plan,clubs,ai,allow_end_turn);
        let capture=self.capture.as_ref().filter(|c|c.id==token).ok_or("The live review capture changed. Read the match again.")?;
        let mut incoming=crate::match_ledger::accounting_state(scene,draw,context)?;
        incoming.native_ai_snapshot=Some(ai.clone());incoming.cup=capture.fixture.for_state(&incoming)?;
        // JS may normalize public -0 values. Compare its typed public view,
        // require exact restored execution facts, and simulate the Rust-owned
        // native state rather than replacing it with round-tripped numbers.
        if crate::match_execution::fingerprint(context)?!=crate::match_execution::fingerprint(&capture.state.contact_context)?
            || serde_json::to_value((&incoming.scene,&incoming.draw_snapshot,&incoming.native_ai_snapshot,incoming.sides)).map_err(|e|e.to_string())?
                !=serde_json::to_value((&capture.state.scene,&capture.state.draw_snapshot,&capture.state.native_ai_snapshot,capture.state.sides)).map_err(|e|e.to_string())? {
            return Err("Live review inputs differ from the native capture. Read the match again.".into());
        }
        incoming=capture.state.clone();
        // This is the advisor's explicit cycle-control setting, not a guessed
        // native gameplay field. Native opponent decisions never use this guard.
        incoming.zero_time_passes=if allow_end_turn {0}else{2};
        let mut rules=Rules::default();rules.policies[0]=plan.policy.clone();rules.objectives[0]=plan.objectives;rules.management[0]=plan.management;
        let frame=match crate::match_checkpoint::Checkpoint::capture_live_comparison(&incoming,
            self.accounting.as_ref().ok_or("Missing live match accounting")?,&capture.fixture,&rules,plan,requested) {
            Ok(frame)=>frame,
            Err(error)=>{
                let mut advice=normal()?;advice.warnings.push(format!("Full-match comparison unavailable: {error}"));
                return Ok(Advice{advice,endgame_review:None});
            },
        };
        let epoch=frame.review_epoch()?;
        let response=endgame_review::evaluate(&incoming,plan,clubs,&frame,self.reviews.get(&epoch))?;
        self.reviews.insert(epoch,response.ledger);
        Ok(Advice{advice:response.advice,endgame_review:Some(response.review)})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn state()->State {serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()}
    fn fixture(s:&State)->Observation {
        use crate::live_fixture::{Raw,Date,Club};use crate::roster::Value;
        let setup=[0,1].map(|logical|{
            let side=s.sides.iter().position(|v|*v==logical).unwrap();let r=s.contact_context.restarts[side].roster.as_ref().unwrap();
            let field=|key|&r.team_fields.iter().find(|(k,_)|k==key).unwrap().1;
            Club{country:field("country").text().unwrap().into(),id:field("id").number().unwrap() as u32}
        });
        Observation::capture(Raw{competition:"amateur".into(),match_tour:Value::Number(0.),date:Date{year:2027,month:1,day:2},setup,cup:None},&s.contact_context).unwrap()
    }
    fn observe(session:&mut Session,s:&State,complete:bool)->Option<String> {session.observe(1,s.clone(),fixture(s),complete).unwrap().1}
    fn root()->(Session,State,String) {
        let mut session=Session::default();let mut s=state();assert!(observe(&mut session,&s,true).is_none());
        s.contact_context.turn_state.as_mut().unwrap().period=2;s.contact_context.turn_state.as_mut().unwrap().duration_base=46.;s.contact_context.game.duration=34.;
        for r in &mut s.contact_context.restarts {r.first_move=false;}
        let id=observe(&mut session,&s,true).unwrap();(session,s,id)
    }
    fn plan(s:&State)->(Policy,Clubs) {
        let r=Rules::default();let p=Policy{label:"Live integration".into(),policy:crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:4,..r.policies[0].clone()},objectives:r.objectives[0],management:r.management[0]};
        let text=|side:usize,key|s.contact_context.restarts[side].roster.as_ref().unwrap().team_fields.iter().find(|(k,_)|k==key).unwrap().1.text().unwrap().to_string();
        let clubs=Clubs{human:text(0,"name"),opponent:text(1,"name"),human_country:Some(text(0,"country")),opponent_country:Some(text(1,"country"))};(p,clubs)
    }
    fn evaluate(session:&mut Session,s:&State,id:Option<&str>,allow:bool,requested:Option<Objectives>)->Result<Advice> {
        let (p,c)=plan(s);session.evaluate(id,&s.scene,&s.draw_snapshot,&s.contact_context,&p,&c,s.native_ai_snapshot.as_ref().unwrap(),allow,requested)
    }
    #[test]
    fn eligibility_requires_origin_current_execution_threshold_and_human_turn() {
        let mut session=Session::default();let s=state();assert!(observe(&mut session,&s,true).is_none());
        let(mut session,mut s,id)=root();assert_eq!(observe(&mut session,&s,true).unwrap(),id);
        assert!(observe(&mut session,&s,false).is_none());
        s.contact_context.game.duration=33.;assert!(observe(&mut session,&s,true).is_none());
        let mut late=Session::default();let(_,s,_)=root();assert!(observe(&mut late,&s,true).is_none());
    }
    #[test]
    fn stale_and_changed_inputs_never_spend_a_review() {
        let(mut session,s,id)=root();let mut changed=s.clone();changed.scene.target[0]+=1;
        assert!(evaluate(&mut session,&changed,Some(&id),true,Some(Default::default())).is_err());assert!(session.reviews.is_empty());
        session.invalidate_capture();assert!(evaluate(&mut session,&s,Some(&id),true,Some(Default::default())).is_err());
        let normal=evaluate(&mut session,&s,None,true,Some(Default::default())).unwrap();assert!(normal.endgame_review.is_none());assert!(session.reviews.is_empty());
    }
    #[test]
    fn live_review_is_once_per_plan_and_preserves_cycle_guard() {
        let(mut session,s,id)=root();
        let(p,c)=plan(&s);
        let bound=session.review_match_bound(&p,&c,false,Default::default()).unwrap();
        let first=evaluate(&mut session,&s,Some(&id),false,Some(Default::default())).unwrap();let review=first.endgame_review.unwrap();assert!(review.matches<=3);
        assert_eq!(bound.matches,review.matches);
        assert_eq!(session.review_match_bound(&p,&c,false,Default::default()).unwrap().matches,0);
        assert!(review.alternatives.iter().all(|t|!matches!(&t.choice,crate::simulation::FirstDecision::Play{action,..} if action=="end_turn")));
        let second=evaluate(&mut session,&s,Some(&id),false,Some(Default::default())).unwrap();assert_eq!(second.endgame_review.unwrap().matches,0);
        assert_eq!(serde_json::to_value(&first.advice.lines).unwrap(),serde_json::to_value(&second.advice.lines).unwrap());
        assert_eq!(session.reviews.len(),1);
        session.invalidate_capture();let refreshed=observe(&mut session,&s,true).unwrap();
        let third=evaluate(&mut session,&s,Some(&refreshed),false,Some(Default::default())).unwrap();
        assert_eq!(third.endgame_review.unwrap().matches,0);assert_eq!(session.reviews.len(),1);
        let plain=evaluate(&mut session,&s,Some(&id),true,None).unwrap();assert!(plain.endgame_review.is_none());assert_eq!(session.reviews.len(),1);
    }
}
