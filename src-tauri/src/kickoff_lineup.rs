//! One coordinated starting-XI hypothesis from an already completed trajectory.
//! Only substitution requests preceding every match action at minute zero are
//! promoted. No match is simulated and no substitution is applied to the source.
use crate::{format::Result,simulation::{State,Report as MatchReport},simulation_adversarial::{Strategy,LineupEdit},
    simulation_search,substitution_decisions::Choice};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone,Serialize)]
pub struct Change {pub outgoing:usize,pub incoming:usize,pub outgoing_name:String,pub incoming_name:String,pub placement:[f32;2]}
#[derive(Clone,Serialize)]
pub struct Proposal {pub strategy:Strategy,pub changes:Vec<Change>,pub shape:[usize;4]}
#[derive(Serialize)]
pub struct Review {pub proposal:Option<Proposal>,pub reason:String,
    #[serde(skip_serializing_if="Option::is_none")] pub rejected_requests:Option<Vec<Rejected>>}
#[derive(Serialize)]
pub struct Rejected {pub outgoing:usize,pub incoming:usize,pub reason:String}
pub struct Event<'a> {pub team:u8,pub period:u8,pub minute:f32,pub action:&'a str,pub choice:Option<&'a Choice>}
fn unavailable(reason:&str)->Review {Review{proposal:None,reason:reason.into(),rejected_requests:None}}

pub fn propose(initial:&State,parent:&Strategy,report:&MatchReport)->Result<Review> {
    from_events(initial,parent,report.complete,report.failure.is_some(),report.events.iter().map(|e|Event{
        team:e.team,period:e.period,minute:e.minute,action:&e.step.action,choice:e.step.substitution_choice.as_ref()}))
}
/// Iterator entry point for read-only studies of previously recorded games.
/// Production callers must supply an evaluator-owned report via `propose`.
pub fn from_events<'a>(initial:&State,parent:&Strategy,complete:bool,failed:bool,events:impl IntoIterator<Item=Event<'a>>)->Result<Review> {
    from_events_inner(initial,parent,complete,failed,events,false)
}
/// A second hypothesis, not a general veto on the existing starting lineup.
pub fn from_events_fitting<'a>(initial:&State,parent:&Strategy,complete:bool,failed:bool,events:impl IntoIterator<Item=Event<'a>>)->Result<Review> {
    from_events_inner(initial,parent,complete,failed,events,true)
}
fn bonus(player:&crate::roster::Value,side:usize,tile:[f32;2])->Result<bool> {
    if player.required("class_star")?.number()?<2. {return Ok(false);}
    let class=crate::formation_analysis::class_name(player)?;
    let position=if side==0 {[tile[1] as i32,tile[0] as i32]}else{[11-tile[1] as i32,6-tile[0] as i32]};
    Ok(crate::match_attributes::class_zone(&class,side as u8,position))
}
fn fit_rejection(old:&crate::roster::Value,new:&crate::roster::Value,side:usize,tile:[f32;2],threat:&crate::formation_analysis::Skills)->Result<Option<&'static str>> {
    let role=crate::formation_placement::position(tile,0.)?.role;
    let new_bonus=bonus(new,side,tile)?;
    if role==0 && new.basic_class()?!=0 {return Ok(Some("The requested goalkeeper is an outfield player"));}
    if new.basic_class()?!=role && !new_bonus {return Ok(Some("The reserve has neither the slot's base role nor a specialist bonus there"));}
    if bonus(old,side,tile)? && !new_bonus {return Ok(Some("The change removes an existing specialist position bonus"));}
    if role==0 {
        let a=crate::formation_analysis::skills(old,false)?;let b=crate::formation_analysis::skills(new,false)?;
        for (attack,counter) in [("skill_cannon_kick","skill_strong_gk"),("skill_avoid_trick","skill_reaction"),("skill_head_play","skill_out_gk")] {
            if threat.get(attack)>0. && b.get(counter)<a.get(counter) {return Ok(Some("The goalkeeper loses a counter to a skill in the opponent's active squad"));}
        }
    }
    Ok(None)
}
fn from_events_inner<'a>(initial:&State,parent:&Strategy,complete:bool,failed:bool,events:impl IntoIterator<Item=Event<'a>>,fit:bool)->Result<Review> {
    if !complete || failed {return Ok(unavailable("The source game is incomplete or failed"));}
    let side=simulation_search::human_side(initial)?;
    if initial.sides[side]!=0 {return Ok(unavailable("Starting-change evidence requires logical human team zero"));}
    let mut requests=vec![];
    for e in events {
        if e.period!=1 || e.minute!=0. || e.team!=0 || e.action!="substitute" {break;}
        let Some(choice)=e.choice else{return Ok(unavailable("Starting substitution metadata is missing"));};
        if choice.team as usize!=side {return Ok(unavailable("Starting substitution belongs to another physical side"));}
        requests.push(choice.clone());
        if requests.len()>11 {return Ok(unavailable("Starting substitution sequence exceeds a squad"));}
    }
    if requests.is_empty() {return Ok(unavailable("No substitution was requested before the first match action"));}
    let before=simulation_search::deploy(initial,parent)?;
    let lineup=simulation_search::current_lineup(&before)?;
    let roster=before.contact_context.restarts[side].roster.as_ref().ok_or("Missing starting-change roster")?;
    let mut threat=crate::formation_analysis::Skills::default();
    if fit {
        let opponent=before.contact_context.restarts[1-side].roster.as_ref().ok_or("Missing goalkeeper opponent skills")?;
        let active=opponent.active.iter().map(|p|opponent.players[p.manage_id as usize].clone()).collect::<Vec<_>>();
        threat=crate::formation_analysis::skill_threat(&active)?;
    }
    let starters=lineup.iter().map(|p|p.manage_id).collect::<BTreeSet<_>>();
    let mut outgoing=BTreeSet::new();let mut incoming=BTreeSet::new();let mut changes=vec![];
    let mut strategy=parent.clone();let mut rejected=vec![];
    for request in requests {
        if !starters.contains(&request.outgoing) || starters.contains(&request.incoming)
            || !outgoing.insert(request.outgoing) || !incoming.insert(request.incoming) {
            return Ok(unavailable("Starting requests overwrite, cycle or reuse a player"));
        }
        let Some(old)=lineup.iter().find(|p|p.manage_id==request.outgoing) else{return Ok(unavailable("Missing starting outgoing player"));};
        let Some(player)=roster.players.get(request.incoming) else{return Ok(unavailable("Starting reserve identity is invalid"));};
        if fit {if let Some(reason)=fit_rejection(&roster.players[request.outgoing],player,side,old.placement,&threat)? {
            rejected.push(Rejected{outgoing:request.outgoing,incoming:request.incoming,reason:reason.into()});continue;
        }}
        let name=|id:usize|roster.players[id].required("name").map(|v|v.text().unwrap_or("Player").to_string());
        changes.push(Change{outgoing:request.outgoing,incoming:request.incoming,outgoing_name:name(request.outgoing)?,
            incoming_name:name(request.incoming)?,placement:old.placement});
        if let Some(fixed)=&mut strategy.lineup {
            let p=fixed.iter_mut().find(|p|p.manage_id==request.outgoing).ok_or("Missing fixed starting player")?;
            p.manage_id=request.incoming;p.primary_class=player.selected_class()?;
        }else{strategy.edits.push(LineupEdit::Replace{outgoing:request.outgoing,incoming:request.incoming});}
    }
    if changes.is_empty() {return Ok(Review{proposal:None,reason:"No requested reserve retained position and goalkeeper fit".into(),rejected_requests:Some(rejected)});}
    strategy.label.push_str(if fit {" / start position-fit requested reserves"}else{" / start the immediately requested reserves"});
    let after=match simulation_search::deploy(initial,&strategy) {
        Ok(state)=>state,Err(error)=>return Ok(Review{proposal:None,reason:format!("Requested starting lineup is illegal: {error}"),rejected_requests:fit.then_some(rejected)}),
    };
    let actual=simulation_search::current_lineup(&after)?;
    let expected=lineup.iter().map(|p|{
        let id=changes.iter().find(|c|c.outgoing==p.manage_id).map_or(p.manage_id,|c|c.incoming);
        (id,p.placement)
    }).collect::<Vec<_>>();
    if actual.len()!=lineup.len() || expected.iter().any(|(id,at)|!actual.iter().any(|p|p.manage_id==*id && p.placement==*at)) {
        return Ok(unavailable("Native preparation did not retain the requested starting positions"));
    }
    if serde_json::to_vec(&(&before.draw_snapshot,&before.native_ai_snapshot,&before.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())?
        !=serde_json::to_vec(&(&after.draw_snapshot,&after.native_ai_snapshot,&after.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())? {
        return Err("Starting-lineup proposal changed the fixed opponent or RNG streams".into());
    }
    let mut shape=[0;4];for p in &actual {shape[crate::formation_placement::position(p.placement,0.)?.role]+=1;}
    Ok(Review{proposal:Some(Proposal{strategy,changes,shape}),reason:"One coordinated hypothesis from the completed game's initial manager requests".into(),rejected_requests:fit.then_some(rejected)})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn initial()->State {serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()}
    fn strategy()->Strategy {Strategy{label:"Starting request fixture".into(),policy:Default::default(),objectives:Default::default(),
        management:Default::default(),talks:None,lineup:None,edits:vec![]}}
    fn requests(s:&State)->Vec<Choice> {
        let r=s.contact_context.restarts[0].roster.as_ref().unwrap();let mut out=vec![];
        for c in crate::substitution_decisions::choices(&s.contact_context,0).unwrap() {
            if r.players[c.incoming].basic_class().unwrap()==r.players[c.outgoing].basic_class().unwrap()
                && out.iter().all(|p:&Choice|p.outgoing!=c.outgoing && p.incoming!=c.incoming) {out.push(c);}
            if out.len()==2 {break;}
        }
        assert_eq!(out.len(),2);out
    }
    fn event(c:&Choice)->Event<'_> {Event{team:0,period:1,minute:0.,action:"substitute",choice:Some(c)}}
    fn player(base:f64,class:Option<&str>,skills:[Option<(&str,f64)>;2])->crate::roster::Value {
        use crate::roster::Value;
        let mut fields=vec![("class".into(),Value::Number(base)),("class_star".into(),Value::Number(3.)),
            ("skill".into(),Value::Object(skills.into_iter().enumerate().map(|(i,s)|
                (i.to_string(),s.map(|(id,level)|Value::Object(vec![("id".into(),Value::Text(id.into())),("level".into(),Value::Number(level))])).unwrap_or(Value::Null))).collect()))];
        if let Some(class)=class {fields.push(("class2".into(),Value::Object(vec![("a".into(),Value::Text(class.into()))])));}
        Value::Object(fields)
    }
    #[test]
    fn fitting_respects_specialist_zones_and_the_opponents_actual_keeper_counters() {
        let generic=player(2.,None,[None,None]);let cd=player(1.,Some("cd"),[None,None]);
        let forward=player(3.,Some("cf"),[None,None]);let threat=crate::formation_analysis::Skills::default();
        for side in 0..=1 {
            assert!(fit_rejection(&generic,&cd,side,[2.,3.],&threat).unwrap().is_none(),"CD bonus permits this midfield-depth screen");
            assert!(fit_rejection(&cd,&generic,side,[2.,3.],&threat).unwrap().is_some(),"Keep an existing specialist bonus");
            assert!(fit_rejection(&generic,&forward,side,[2.,3.],&threat).unwrap().is_some());
            assert!(fit_rejection(&generic,&cd,side,[3.,0.],&threat).unwrap().is_some(),"Outfield defence alone is not goalkeeper fit");
        }
        let old=player(0.,None,[Some(("skill_strong_gk",2.)),Some(("skill_reaction",3.))]);
        let weaker_cannon=player(0.,None,[Some(("skill_strong_gk",1.)),Some(("skill_reaction",3.))]);
        let weaker_feint=player(0.,None,[Some(("skill_strong_gk",2.)),Some(("skill_reaction",1.))]);
        let cannon=crate::formation_analysis::Skills(vec![("skill_cannon_kick".into(),3.)]);
        let feint=crate::formation_analysis::Skills(vec![("skill_avoid_trick".into(),3.)]);
        assert!(fit_rejection(&old,&weaker_cannon,0,[3.,0.],&cannon).unwrap().is_some());
        assert!(fit_rejection(&old,&weaker_feint,0,[3.,0.],&cannon).unwrap().is_none());
        assert!(fit_rejection(&old,&weaker_feint,0,[3.,0.],&feint).unwrap().is_some());
    }
    #[test]
    fn joint_starting_changes_keep_positions_policy_opponent_and_source_private_state() {
        let s=initial();let changes=requests(&s);let before=crate::match_checkpoint::state_digest(&s).unwrap();
        for fixed in [false,true] {
            let mut parent=strategy();if fixed {parent.lineup=Some(simulation_search::current_lineup(&s).unwrap());}
            let result=from_events(&s,&parent,true,false,changes.iter().map(event)).unwrap();
            let p=result.proposal.unwrap_or_else(||panic!("{}",result.reason));assert_eq!(p.changes.len(),2);
            assert_eq!(serde_json::to_value((&parent.policy,parent.objectives,parent.management,parent.talks)).unwrap(),
                serde_json::to_value((&p.strategy.policy,p.strategy.objectives,p.strategy.management,p.strategy.talks)).unwrap());
            let old=simulation_search::deploy(&s,&parent).unwrap();let new=simulation_search::deploy(&s,&p.strategy).unwrap();
            let lineup=simulation_search::current_lineup(&new).unwrap();
            for change in &p.changes {
                assert!(!lineup.iter().any(|p|p.manage_id==change.outgoing));
                assert!(lineup.iter().any(|p|p.manage_id==change.incoming && p.placement==change.placement));
            }
            assert_eq!(serde_json::to_value((&old.draw_snapshot,&old.native_ai_snapshot,&old.contact_context.restarts[1].roster)).unwrap(),
                serde_json::to_value((&new.draw_snapshot,&new.native_ai_snapshot,&new.contact_context.restarts[1].roster)).unwrap());
        }
        assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
    }
    #[test]
    fn later_or_unresolved_requests_do_not_become_starting_lineup_evidence() {
        let s=initial();let p=strategy();let c=requests(&s).remove(0);
        assert!(from_events(&s,&p,false,false,[event(&c)]).unwrap().proposal.is_none());
        assert!(from_events(&s,&p,true,true,[event(&c)]).unwrap().proposal.is_none());
        for e in [Event{minute:1.,..event(&c)},Event{period:2,..event(&c)},Event{team:1,..event(&c)},
            Event{action:"pass",choice:None,..event(&c)}] {
            assert!(from_events(&s,&p,true,false,[e,event(&c)]).unwrap().proposal.is_none());
        }
        assert!(from_events(&s,&p,true,false,[event(&c),event(&c)]).unwrap().proposal.is_none());
    }
}
