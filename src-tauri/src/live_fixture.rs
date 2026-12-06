//! Actual scheduled fixture observations, separate from virtual fixture choices.
use crate::{format::Result,roster::Value,simulation::State,cup_fixture,manager_motivation::CupGroup};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
fn digest<T:Serialize>(value:&T)->Result<String> {Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(value).map_err(|e|e.to_string())?)))}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Club {pub country:String,pub id:u32}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Date {pub year:i32,pub month:u8,pub day:u8}
impl Date {
    pub fn from_native(value:&Value)->Result<Self> {
        let integer=|key:&str|->Result<i32>{let n=value.required(key)?.number()?;
            if !n.is_finite() || n.fract()!=0. || !(0. ..=9999.).contains(&n) {return Err("Invalid native fixture date".into());}Ok(n as i32)};
        let (year,month,day)=(integer("year")?,integer("month")?,integer("day")?);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {return Err("Invalid native fixture date".into());}
        let date=Self{year,month:month as u8,day:day as u8};date.ordinal()?;Ok(date)
    }
    fn ordinal(self)->Result<i64> {
        let leap=self.year%400==0 || self.year%4==0 && self.year%100!=0;
        let days=[31,if leap {29}else{28},31,30,31,30,31,31,30,31,30,31];
        if !(1..=9999).contains(&self.year) || !(1..=12).contains(&self.month)
            || self.day==0 || self.day>days[self.month as usize-1] {return Err("Invalid native fixture date".into());}
        let y=(self.year-1) as i64;
        Ok(365*y+y/4-y/100+y/400+days[..self.month as usize-1].iter().map(|n|*n as i64).sum::<i64>()+self.day as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample()->(State,Raw) {
        let mut state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        for r in &mut state.contact_context.restarts {r.roster.as_mut().unwrap().match_id=Some("main_cup".into());}
        let setup=[club(&state.contact_context,0).unwrap(),club(&state.contact_context,1).unwrap()];
        let raw=Raw{competition:"main_cup".into(),match_tour:Value::Text("final".into()),
            date:Date{year:2027,month:5,day:7},setup:setup.clone(),cup:Some(Cup{group_progress:None,round:Value::Text("final".into()),
                part_count:1,away_goals:false,group:false,start_date_shared:true,teams:setup.to_vec(),rows:vec![Row{teams:[0,1],score0:None,date:None}]})};
        (state,raw)
    }
    #[test]
    fn planning_summary_retains_original_away_assignment_and_leg_through_half_swap() {
        let(mut state,mut raw)=sample();raw.setup.swap(0,1);
        let cup=raw.cup.as_mut().unwrap();cup.part_count=2;cup.start_date_shared=false;cup.rows[0].score0=Some([2.,1.]);
        let before=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        let facts=before.planning_summary(&state.contact_context,&state.draw_snapshot,"rain").unwrap();
        assert!(!facts.human_home);assert_eq!(facts.cup.as_ref().unwrap().first_leg_score,Some([1.,2.]));
        state.contact_context.restarts.swap(0,1);state.sides.swap(0,1);state.draw_snapshot.human.swap(0,1);
        assert!(before.planning_summary(&state.contact_context,&state.draw_snapshot,"rain").is_err());
        let fresh=Observation::capture(raw,&state.contact_context).unwrap();
        let after=fresh.planning_summary(&state.contact_context,&state.draw_snapshot,"rain").unwrap();
        assert_eq!(serde_json::to_value(facts).unwrap(),serde_json::to_value(after).unwrap());
    }
    #[test]
    fn scheduled_second_leg_retains_actual_prior_score_in_current_home_order() {
        let(state,mut raw)=sample();raw.setup.swap(0,1);
        let cup=raw.cup.as_mut().unwrap();cup.part_count=2;cup.start_date_shared=false;cup.rows[0].score0=Some([2.,1.]);
        let observed=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        let cup=observed.for_state(&state).unwrap().unwrap();
        assert_eq!(cup.fixture.part,1);assert_eq!(cup.fixture.first_leg_score,Some([1.,2.]));assert_eq!(cup.setup_clubs,[1,0]);
        raw.cup.as_mut().unwrap().rows[0].score0=None;assert!(Observation::capture(raw,&state.contact_context).is_err());
    }
    #[test]
    fn schedule_binding_tracks_half_swap_and_rejects_stale_and_changed_facts() {
        let(mut state,raw)=sample();let before=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        assert_eq!(before.for_state(&state).unwrap().unwrap().setup_clubs,[0,1]);
        state.contact_context.restarts.swap(0,1);state.sides.swap(0,1);
        assert!(before.for_state(&state).is_err());
        let fresh=Observation::capture(raw,&state.contact_context).unwrap();
        assert_eq!(fresh.for_state(&state).unwrap().unwrap().setup_clubs,[0,1]);
        let mut changed=fresh.clone();changed.raw.cup.as_mut().unwrap().away_goals=true;assert!(changed.fixture().is_err());
        let restored:Observation=serde_json::from_value(serde_json::to_value(&fresh).unwrap()).unwrap();restored.for_state(&state).unwrap();
    }
    #[test]
    fn dated_group_schedule_overrides_alias_and_does_not_invent_manager_standings() {
        let(state,mut raw)=sample();raw.match_tour=Value::Text("group#2".into());
        let cup=raw.cup.as_mut().unwrap();cup.round=raw.match_tour.clone();cup.group=true;cup.start_date_shared=false;cup.rows[0].date=Some(raw.date);
        let observation=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        let fixture=observation.fixture().unwrap().unwrap();assert_eq!(fixture.part,0);
        assert!(matches!(fixture.group,Some(CupGroup::Uncaptured)));
        let facts=fixture.manager_facts(crate::manager_motivation::CupFamily::Continental).unwrap();
        assert!(crate::manager_motivation::cup_chances(&facts).is_err());
        let mut missing_marker=raw.clone();missing_marker.cup.as_mut().unwrap().group=false;
        assert!(Observation::capture(missing_marker,&state.contact_context).is_err());
        raw.date.day+=1;assert!(Observation::capture(raw,&state.contact_context).is_err());
    }
    #[test]
    fn calendar_difference_includes_century_and_leap_year_rules() {
        let d=|y,m,day|Date{year:y,month:m,day}.ordinal().unwrap();
        assert_eq!(d(2000,3,1)-d(2000,2,28),2);assert_eq!(d(1900,3,1)-d(1900,2,28),1);
        assert_eq!(d(2027,1,1)-d(2026,12,31),1);
        assert!(Date{year:1900,month:2,day:29}.ordinal().is_err());
    }
    #[test]
    fn captured_group_progress_is_manager_context_and_not_fixture_ownership() {
        let(state,mut raw)=sample();raw.match_tour=Value::Text("group4".into());
        let cup=raw.cup.as_mut().unwrap();cup.round=raw.match_tour.clone();cup.group=true;
        cup.group_progress=Some(CupGroup::Matching{teams:4,played:5.,points:[5.,6.]});
        let observation=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        let epoch=observation.epoch(&state.contact_context,&state.draw_snapshot).unwrap();
        let context=observation.for_state(&state).unwrap().unwrap();
        let home=context.fixture.manager_facts_for(crate::manager_motivation::CupFamily::Continental,0).unwrap();
        assert!(matches!(home.group,Some(CupGroup::Matching{teams:4,played:5.,points:[6.,5.]})));
        assert_eq!(crate::manager_motivation::cup_chances(&home).unwrap().ordinary,0.5);
        raw.cup.as_mut().unwrap().group_progress=Some(CupGroup::Matching{teams:4,played:5.,points:[5.,10.]});
        let fresh=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        assert_eq!(epoch,fresh.epoch(&state.contact_context,&state.draw_snapshot).unwrap());
        let facts=fresh.fixture().unwrap().unwrap().manager_facts(crate::manager_motivation::CupFamily::Continental).unwrap();
        assert_eq!(crate::manager_motivation::cup_chances(&facts).unwrap().ordinary,0.);
        let mut tampered=observation;tampered.raw.cup.as_mut().unwrap().group_progress=None;
        assert!(tampered.fixture().is_err());
        raw.cup.as_mut().unwrap().group_progress=Some(CupGroup::Matching{teams:4,played:7.,points:[5.,10.]});
        assert!(Observation::capture(raw,&state.contact_context).is_err());
    }
    #[test]
    fn knockout_cannot_carry_group_manager_progress() {
        let(state,mut raw)=sample();raw.cup.as_mut().unwrap().group_progress=Some(CupGroup::NoMatchingGroup);
        assert!(Observation::capture(raw,&state.contact_context).is_err());
    }
    #[test]
    fn fixture_epoch_survives_play_side_swap_and_unrelated_cup_results() {
        let(mut state,raw)=sample();
        let before=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        let epoch=before.epoch(&state.contact_context,&state.draw_snapshot).unwrap();
        state.draw_snapshot.generator.next();state.contact_context.campaign_generator.next();
        state.contact_context.restarts[0].roster.as_mut().unwrap().score+=1.;
        assert!(before.epoch(&state.contact_context,&state.draw_snapshot).is_err());
        state.contact_context.restarts.swap(0,1);state.sides.swap(0,1);
        let mut refreshed=raw.clone();let cup=refreshed.cup.as_mut().unwrap();
        cup.rows[0].score0=Some([1.,0.]);
        cup.rows.push(Row{teams:[-1,-1],score0:Some([3.,0.]),date:None});
        let fresh=Observation::capture(refreshed,&state.contact_context).unwrap();
        assert_eq!(epoch,fresh.epoch(&state.contact_context,&state.draw_snapshot).unwrap());
        let mut next=raw;next.date.day+=1;
        assert_ne!(epoch,Observation::capture(next,&state.contact_context).unwrap().epoch(&state.contact_context,&state.draw_snapshot).unwrap());
        state.draw_snapshot.generator.seed=state.draw_snapshot.generator.seed.wrapping_add(1);
        assert_ne!(epoch,fresh.epoch(&state.contact_context,&state.draw_snapshot).unwrap());
    }
    #[test]
    fn fixture_epoch_distinguishes_prior_leg_results_and_detects_tampering() {
        let(state,mut raw)=sample();let cup=raw.cup.as_mut().unwrap();
        cup.part_count=2;cup.start_date_shared=false;cup.rows[0].score0=Some([1.,0.]);
        let observation=Observation::capture(raw.clone(),&state.contact_context).unwrap();
        let epoch=observation.epoch(&state.contact_context,&state.draw_snapshot).unwrap();
        raw.cup.as_mut().unwrap().rows[0].score0=Some([2.,0.]);
        assert_ne!(epoch,Observation::capture(raw,&state.contact_context).unwrap().epoch(&state.contact_context,&state.draw_snapshot).unwrap());
        let mut changed=observation;changed.raw.date.day+=1;
        assert!(changed.epoch(&state.contact_context,&state.draw_snapshot).is_err());
    }
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {pub teams:[i32;2],pub score0:Option<[f32;2]>,pub date:Option<Date>}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cup {
    pub round:Value,pub part_count:u8,pub away_goals:bool,pub group:bool,
    /// Manager-relevant standings derived from the native group schedule, in
    /// original fixture home/away order. Absent in legacy captures.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub group_progress:Option<CupGroup>,
    /// Native `share` comparison of match.date with round.start.date.
    /// This is an observed alias relationship, not calendar equality.
    pub start_date_shared:bool,pub teams:Vec<Club>,pub rows:Vec<Row>,
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raw {pub competition:String,pub match_tour:Value,pub date:Date,pub setup:[Club;2],pub cup:Option<Cup>}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {raw:Raw,execution_binding:String,binding:String}
fn club(context:&crate::discipline::Captured,physical:usize)->Result<Club> {
    let fields=&context.restarts[physical].roster.as_ref().ok_or("Missing fixture roster")?.team_fields;
    let get=|key:&str|fields.iter().find(|(k,_)|k==key).map(|(_,v)|v).ok_or("Missing fixture club identity");
    let id=get("id")?.number()?;
    if !id.is_finite() || id.fract()!=0. || !(0. ..=16_777_216.).contains(&id) {return Err("Invalid fixture club ID".into());}
    Ok(Club{country:get("country")?.text().ok_or("Missing fixture country")?.into(),id:id as u32})
}
fn round_name(value:&Value)->Result<String> {
    match value {
        Value::Text(s) if !s.is_empty() && s.len()<=64=>Ok(s.clone()),
        Value::Number(_)=>{let n=value.number()?;if n.is_finite() && n.fract()==0. && (0. ..=1024.).contains(&n) {Ok(format!("{n:.0}"))}else{Err("Invalid native round identifier".into())}},
        _=>Err("Invalid native round identifier".into()),
    }
}
impl Raw {
    /// Validate a scheduled fixture before tactical state exists. This shares
    /// the post-kickoff cup decoder but has no execution/RNG ancestry claim.
    pub fn fixture_for(&self,participants:&[Club;2])->Result<Option<cup_fixture::Fixture>> {
        self.date.ordinal()?;round_name(&self.match_tour)?;
        if self.setup[0]==self.setup[1] || participants[0]==participants[1]
            || self.setup.iter().any(|c|c.country.is_empty() || c.id>16_777_216 || !participants.contains(c)) {
            return Err("Scheduled participants disagree with the planning squads".into());
        }
        let is_cup=cup_fixture::family(&self.competition).is_ok();
        if is_cup!=self.cup.is_some() || !is_cup && !matches!(self.competition.as_str(),"amateur"|"third"|"second"|"first"|"premier") {
            return Err("Scheduled competition facts are incomplete or unsupported".into());
        }
        Observation::decode_schedule(self)
    }
}
impl Observation {
    pub fn capture(raw:Raw,context:&crate::discipline::Captured)->Result<Self> {
        raw.date.ordinal()?;round_name(&raw.match_tour)?;
        if raw.setup[0]==raw.setup[1] || raw.setup.iter().any(|c|c.country.is_empty() || c.id>16_777_216) {
            return Err("Invalid scheduled fixture participants".into());
        }
        let is_cup=cup_fixture::family(&raw.competition).is_ok();
        if is_cup!=raw.cup.is_some() || !is_cup && !matches!(raw.competition.as_str(),"amateur"|"third"|"second"|"first"|"premier") {
            return Err("Scheduled competition facts are incomplete or unsupported".into());
        }
        let physical=[club(context,0)?,club(context,1)?];
        if raw.setup.iter().any(|c|!physical.contains(c)) || context.restarts.iter().any(|r|r.roster.as_ref()
            .and_then(|r|r.match_id.as_deref())!=Some(raw.competition.as_str())) {return Err("Scheduled clubs or competition disagree with captured squads".into());}
        let mut result=Self{raw,execution_binding:crate::match_execution::fingerprint(context)?,binding:String::new()};
        result.decode_fixture()?;result.binding=digest(&(&result.raw,&result.execution_binding))?;Ok(result)
    }
    pub fn competition(&self)->&str {&self.raw.competition}
    /// Reuse the bound native decoder to compare a pre-match observed setup
    /// with the live fixture, including leg/prior-result facts and orientation.
    pub fn planning_summary(&self,context:&crate::discipline::Captured,draw:&crate::draw_forecast::Snapshot,
        weather:&str)->Result<crate::planning_fixture::Summary> {
        if crate::match_execution::fingerprint(context)?!=self.execution_binding {return Err("Scheduled summary belongs to another capture".into());}
        if !matches!(draw.human,[true,false]|[false,true]) {return Err("Scheduled summary needs one human club".into());}
        self.fixture()?;
        let side=usize::from(draw.human[1]);
        crate::planning_fixture::Facts::capture(self.raw.clone(),Some(&Value::Text(weather.into())),
            &[club(context,side)?,club(context,1-side)?])?.summary(&[club(context,side)?,club(context,1-side)?])
    }
    /// Stable fixture identity for plan/ledger ownership, not a proof of RNG
    /// ancestry. Refreshes and halftime preserve it; continuation validation
    /// must still check the complete generators and execution binding.
    pub fn epoch(&self,context:&crate::discipline::Captured,draw:&crate::draw_forecast::Snapshot)->Result<String> {
        if crate::match_execution::fingerprint(context)?!=self.execution_binding {
            return Err("Scheduled fixture epoch belongs to another capture".into());
        }
        draw.validate()?;context.campaign_generator.validate()?;
        let mut fixture=self.fixture()?;
        // Standings are decision context, not match ownership. A result in
        // another group fixture must not detach the active Follow ledger.
        if let Some(fixture)=&mut fixture {if fixture.group.is_some() {fixture.group=Some(CupGroup::Uncaptured);}}
        // Exclude mutable scores, row order and other ties' results. The
        // decoded fixture retains this tie's actual prior-leg result.
        digest(&("scheduled-fixture-v1",&self.raw.competition,&self.raw.match_tour,
            self.raw.date,&self.raw.setup,fixture,draw.generator.seed,context.campaign_generator.seed))
    }
    pub fn fixture(&self)->Result<Option<cup_fixture::Fixture>> {
        if self.binding!=digest(&(&self.raw,&self.execution_binding))? {return Err("Scheduled fixture observation changed after capture".into());}
        self.decode_fixture()
    }
    fn decode_fixture(&self)->Result<Option<cup_fixture::Fixture>> {Self::decode_schedule(&self.raw)}
    fn decode_schedule(raw:&Raw)->Result<Option<cup_fixture::Fixture>> {
        let Some(cup)=&raw.cup else{return Ok(None);};
        if cup.round!=raw.match_tour || !(1..=2).contains(&cup.part_count) || cup.teams.len()>4096 || cup.rows.len()>4096 {
            return Err("Native cup round does not match the scheduled match".into());
        }
        let round=round_name(&cup.round)?;
        let ids=raw.setup.each_ref().map(|club|cup.teams.iter().position(|c|c==club));
        let ids=[ids[0].ok_or("Home club is absent from native cup teams")? as i32,ids[1].ok_or("Away club is absent from native cup teams")? as i32];
        if cup.teams.iter().enumerate().any(|(i,c)|cup.teams[..i].contains(c)) {return Err("Ambiguous native cup club identities".into());}
        let part=if cup.rows.first().is_some_and(|r|r.date.is_some()) {
            let date=raw.date.ordinal()?;
            let passed=cup.rows.iter().map(|r|r.date.map(Date::ordinal).transpose()).collect::<Result<Vec<_>>>()?
                .into_iter().filter(|d|d.is_some_and(|d|d<date)).count();
            u8::from(passed==cup.rows.len())
        }else{u8::from(!cup.start_date_shared)};
        let group=cup.group;
        if group!=round.starts_with("group") {return Err("Native group marker disagrees with the supported round identity".into());}
        if !group && cup.group_progress.is_some() {return Err("Group progress attached to a knockout fixture".into());}
        if cup.rows.iter().any(|r|r.teams.iter().any(|id|*id< -1 || *id>=cup.teams.len() as i32)) {return Err("Invalid native cup pair index".into());}
        let mut matching=cup.rows.iter().filter(|r|r.teams==ids || r.teams==[ids[1],ids[0]]).collect::<Vec<_>>();
        if group && matching.len()>1 {matching.retain(|r|r.date==Some(raw.date));}
        if matching.len()!=1 {return Err("Scheduled clubs do not identify one native cup tie".into());}
        let first_leg_score=if part==1 {
            let row=matching[0];let score=row.score0.ok_or("Second cup leg is missing its actual first result")?;
            Some(if row.teams==ids {score}else{[score[1],score[0]]})
        }else{None};
        let fixture=cup_fixture::Fixture{round,part,part_count:cup.part_count,away_goals:cup.away_goals,first_leg_score,
            group:group.then(||cup.group_progress.clone().unwrap_or(CupGroup::Uncaptured))};
        fixture.validate()?;Ok(Some(fixture))
    }
    /// Reorient original setup clubs through halftime without guessing home
    /// from the current physical direction or treating an unknown cup as league.
    pub fn for_state(&self,state:&State)->Result<Option<cup_fixture::StateContext>> {
        if crate::match_execution::fingerprint(&state.contact_context)?!=self.execution_binding {
            return Err("Scheduled fixture observation belongs to another capture".into());
        }
        let physical=[club(&state.contact_context,0)?,club(&state.contact_context,1)?];
        if state.contact_context.restarts.iter().any(|r|r.roster.as_ref().and_then(|r|r.match_id.as_deref())!=Some(self.competition())) {
            return Err("Scheduled competition disagrees with captured squads".into());
        }
        let mut setup_clubs=[0;2];
        for i in 0..2 {let side=physical.iter().position(|c|*c==self.raw.setup[i]).ok_or("Scheduled clubs disagree with captured squads")?;setup_clubs[i]=state.sides[side];}
        if !matches!(setup_clubs,[0,1]|[1,0]) {return Err("Invalid scheduled club orientation".into());}
        Ok(self.fixture()?.map(|fixture|cup_fixture::StateContext{competition:self.raw.competition.clone(),fixture,setup_clubs,shootout:None}))
    }
}
