//! Cup completion and portable shootout orchestration, with separate regular
//! score, qualification and penalty result. No campaign bookkeeping is needed.
use crate::{format::Result,simulation::{self,State},shootout_match::Runner};
use serde::{Serialize,Deserialize};

#[derive(Clone,Serialize,Deserialize)]
pub struct Outcome {
    pub competition:String,
    pub round:String,
    pub part:u8,
    pub part_count:u8,
    pub aggregate_score:Option<[f32;2]>,
    pub penalty_score:Option<[u32;2]>,
    /// Stable logical club ID. Group/first-leg matches have no qualifier yet.
    pub qualified:Option<u8>,
    pub shootout_pending:bool,
}

fn setup_score(state:&State)->[f32;2] {
    let c=state.cup.as_ref().unwrap();let score=simulation::score(state);
    c.setup_clubs.map(|club|score[club as usize])
}
fn regulation_complete(state:&State)->bool {
    state.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period==2)
}

pub fn validate(state:&State)->Result<()> {
    let Some(cup)=&state.cup else{return Ok(());};
    cup.validate()?;
    if state.contact_context.game.gain_class_exp!=Some(1.) || state.contact_context.use_wait!=Some(false)
        || !state.contact_context.game.injuries_enabled
        || state.contact_context.restarts.iter().any(|r|r.roster.as_ref()
            .and_then(|r|r.match_id.as_deref())!=Some(cup.competition.as_str())) {
        return Err("Cup checkpoint requires matching native competition and gameplay rules".into());
    }
    let family=crate::cup_fixture::family(&cup.competition)?;
    if let Some(manager)=&state.manager_motivation {
        let facts=manager.cup.as_ref().ok_or("Missing cup manager facts")?;
        let opponent=cup.setup_clubs.iter().position(|&club|club==1).ok_or("Missing native cup opponent")?;
        let expected=cup.fixture.manager_facts_for(family,opponent)?;
        if serde_json::to_value(facts).map_err(|e|e.to_string())?
            !=serde_json::to_value(&expected).map_err(|e|e.to_string())? {
            return Err("Cup fixture and manager facts disagree".into());
        }
    }
    if let Some(checkpoint)=&cup.shootout {
        if !regulation_complete(state) || !cup.fixture.need_penalties(setup_score(state))? {
            return Err("Shootout checkpoint is outside an unresolved deciding cup fixture".into());
        }
        let runner=Runner::resume(state,checkpoint)?;
        // The original setup mapping is independent of current pitch sides.
        if runner.setup_clubs()!=cup.setup_clubs {return Err("Cup and shootout setup identities disagree".into());}
    }
    Ok(())
}

pub fn outcome(state:&State)->Result<Option<Outcome>> {
    let Some(cup)=&state.cup else{return Ok(None);};
    let score=setup_score(state);
    let aggregate_score=cup.fixture.first_leg_score.map(|prior| {
        let mut out=[0.;2];for setup in 0..2 {out[cup.setup_clubs[setup] as usize]=prior[setup]+score[setup];}out
    });
    let mut qualified=None;let mut penalty_score=None;let mut shootout_pending=false;
    if regulation_complete(state) {
        qualified=cup.fixture.qualified(score)?.map(|setup|cup.setup_clubs[setup as usize]);
        if cup.fixture.need_penalties(score)? {
            shootout_pending=true;
            if let Some(checkpoint)=&cup.shootout {
                let report=Runner::resume(state,checkpoint)?.into_report();
                penalty_score=Some(report.penalty_score);qualified=report.winner;
                shootout_pending=!report.complete;
            }
        }
    }
    Ok(Some(Outcome {competition:cup.competition.clone(),round:cup.fixture.round.clone(),
        part:cup.fixture.part,part_count:cup.fixture.part_count,aggregate_score,penalty_score,qualified,shootout_pending}))
}

/// Completed deciding ties enter the native shootout; group/first-leg draws
/// complete normally. A zero remaining decision budget never starts the coin.
pub struct Finished {pub state:State,pub kicks:usize,pub failure:Option<String>}
pub fn finish(initial:&State,budget:usize)->Result<Finished> {
    let cup=initial.cup.as_ref().ok_or("Missing cup fixture")?;
    if !regulation_complete(initial) || !cup.fixture.need_penalties(setup_score(initial))? || budget==0 {
        return Ok(Finished {state:initial.clone(),kicks:0,failure:None});
    }
    let setup_sides=cup.setup_clubs.map(|club|initial.sides.iter().position(|id|*id==club).unwrap() as u8);
    // Avoid copying the growing ledger through every kick's gameplay context.
    let mut boundary=initial.clone();boundary.cup=None;
    let mut runner=if let Some(checkpoint)=&cup.shootout {Runner::resume(&boundary,checkpoint)?}
        else{Runner::start(&boundary,setup_sides,0)?};
    let mut kicks=0;let mut failure=None;
    for _ in 0..budget {
        if runner.complete() {break;}
        if let Err(error)=runner.advance() {failure=Some(error);break;}
        kicks+=1;
    }
    let checkpoint=runner.checkpoint();let mut state=runner.into_report().state;
    let mut context=cup.clone();context.shootout=Some(checkpoint);state.cup=Some(context);
    Ok(Finished {state,kicks,failure})
}

pub fn result_points(score:[f32;2],cup:Option<&Outcome>,side:usize)->f64 {
    if let Some(winner)=cup.and_then(|c|c.qualified) {return if winner as usize==side {3.}else{0.};}
    let diff=score[side]-score[1-side];if diff>0. {3.}else if diff==0. {1.}else{0.}
}

pub fn new_xp(initial:&State,end:&State)->[f64;2] {
    let old=initial.cup.as_ref().and_then(|c|c.shootout.as_ref()).map_or(0,|c|Runner::pending_events(c).len());
    let mut xp=[0.;2];
    if let Some(checkpoint)=end.cup.as_ref().and_then(|c|c.shootout.as_ref()) {
        for event in Runner::pending_events(checkpoint).iter().skip(old) {
            for award in &event.experience {
                if let Some(grant)=&award.grant {
                    let side=end.contact_context.players[&award.player].team as usize;
                    xp[end.sides[side] as usize]+=grant.amount as f64;
                }
            }
        }
    }
    xp
}

#[cfg(test)]
mod tests {
    use super::*;
    fn boundary()->State {
        let mut s=crate::simulation::tests::fixture();
        let t=s.contact_context.turn_state.as_mut().unwrap();t.period=2;t.terminated=true;
        s.contact_context.game.duration=45.;s.contact_context.game.gain_class_exp=Some(1.);
        s.contact_context.game.injuries_enabled=true;s.contact_context.use_wait=Some(false);
        for (side,r) in s.contact_context.restarts.iter_mut().enumerate() {
            r.penalty_statistics_known=true;r.penalty_statistics=Some(crate::roster::Value::Object(vec![]));
            let roster=r.roster.as_mut().unwrap();roster.match_id=Some("national".into());roster.score=0.;
            roster.profile=side==0;
        }
        s.draw_snapshot.generator=crate::draw_forecast::Generator::from_native_seed(7);
        s.native_ai_snapshot=Some(crate::simulation_save::KickoffSeeds {action_seed:19,campaign_seed:1}.initialize().unwrap().2);
        s.cup=Some(crate::cup_fixture::StateContext {competition:"national".into(),setup_clubs:[0,1],shootout:None,
            fixture:crate::cup_fixture::Fixture {round:"final".into(),part:0,part_count:1,away_goals:false,first_leg_score:None,group:None}});
        s
    }
    #[test]
    fn deciding_tie_resumes_from_portable_state_without_duplicate_xp_or_draws() {
        let initial=boundary();let before=serde_json::to_value(&initial).unwrap();
        let rules=simulation::Rules {max_decisions:32,..Default::default()};
        let full=simulation::run(&initial,&rules).unwrap();assert!(full.complete);
        let prefix=simulation::run(&initial,&simulation::Rules {max_decisions:1,..rules.clone()}).unwrap();
        assert!(!prefix.complete);assert_eq!(prefix.decisions,1);
        assert!(prefix.cup_result.as_ref().unwrap().shootout_pending);
        let state=serde_json::from_value(serde_json::to_value(&prefix.state).unwrap()).unwrap();
        let tail=simulation::run(&state,&rules).unwrap();assert!(tail.complete);
        assert_eq!(serde_json::to_value(&full.state).unwrap(),serde_json::to_value(&tail.state).unwrap());
        assert_eq!(prefix.decisions+tail.decisions,full.decisions);
        for club in 0..2 {
            assert_eq!(prefix.metrics[club].positional_xp+tail.metrics[club].positional_xp,full.metrics[club].positional_xp);
            assert_eq!(full.metrics[club].goals_scored,0.);assert_eq!(full.metrics[club].saves,0.);
            assert_eq!(full.metrics[club].energy_spent,0.);assert_eq!(full.metrics[club].added_injury_days,0.);
        }
        let winner=full.cup_result.as_ref().unwrap().qualified.unwrap();
        assert_eq!(result_points(full.score,full.cup_result.as_ref(),winner as usize),3.);
        assert_eq!(serde_json::to_value(&initial).unwrap(),before);
    }
    #[test]
    fn unknown_native_cup_facts_never_report_a_completed_match() {
        let mut state=boundary();state.cup=None;
        let before=serde_json::to_value(&state).unwrap();
        let report=simulation::run(&state,&simulation::Rules::default()).unwrap();
        assert!(!report.complete);assert_eq!(report.decisions,0);
        assert!(report.stop.contains("explicit round/leg/group"));
        assert_eq!(serde_json::to_value(&report.state).unwrap(),before);
    }
    #[test]
    fn group_and_first_leg_draws_complete_without_consuming_a_coin_or_targets() {
        for group in [false,true] {
            let mut s=boundary();let f=&mut s.cup.as_mut().unwrap().fixture;
            if group {f.round="group0".into();f.group=Some(crate::manager_motivation::CupGroup::NoMatchingGroup);}
            else{f.round="2".into();f.part_count=2;}
            let before=serde_json::to_value(&s).unwrap();
            let report=simulation::run(&s,&simulation::Rules::default()).unwrap();
            assert!(report.complete);assert_eq!(report.decisions,0);
            assert_eq!(report.cup_result.unwrap().qualified,None);
            assert_eq!(serde_json::to_value(&report.state).unwrap(),before);
        }
    }
    #[test]
    fn corrupted_draw_and_xp_ledgers_cannot_resume_or_supply_utility() {
        let prefix=simulation::run(&boundary(),&simulation::Rules {max_decisions:1,..Default::default()}).unwrap();
        for xp in [false,true] {
            let mut v=serde_json::to_value(&prefix.state).unwrap();
            if xp {v["cup"]["shootout"]["events"][0]["experience"][0]["player"]=serde_json::json!(9999);}
            else{v["cup"]["shootout"]["events"][0]["accuracy_roll"]=serde_json::json!(9999);}
            let invalid=serde_json::from_value(v).unwrap();
            assert!(simulation::run(&invalid,&simulation::Rules::default()).is_err());
        }
    }
    #[test]
    fn qualification_can_outweigh_a_lost_return_leg_without_penalties() {
        let mut s=boundary();let c=s.cup.as_mut().unwrap();
        c.fixture.part=1;c.fixture.part_count=2;c.fixture.first_leg_score=Some([4.,0.]);
        s.contact_context.restarts[1].roster.as_mut().unwrap().score=1.;
        let r=simulation::run(&s,&simulation::Rules::default()).unwrap();
        assert!(r.complete);assert_eq!(r.score,[0.,1.]);assert_eq!(r.decisions,0);
        assert_eq!(r.cup_result.as_ref().unwrap().qualified,Some(0));
        assert_eq!(result_points(r.score,r.cup_result.as_ref(),0),3.);
    }
}
