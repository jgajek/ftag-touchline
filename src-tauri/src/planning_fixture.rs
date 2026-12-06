//! Scheduled fixture facts observed before tactical startup. These do not
//! establish the future action, campaign or private AI random streams.
use crate::{format::Result,live_fixture::{Raw,Club,Date},roster::Value,
    simulation_context::Weather,cup_fixture};
use serde::{Serialize,Deserialize};
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {pub raw:Raw,pub weather:Option<Weather>}
#[derive(Clone,Serialize)]
pub struct Summary {
    pub competition:String,pub date:Date,pub round:Value,pub human_home:bool,
    pub league_round:Option<u32>,pub weather:Option<Weather>,pub cup:Option<cup_fixture::Fixture>,
}
impl Summary {
    pub fn context(&self)->Result<crate::simulation_context::MatchContext> {
        let weather=self.weather.ok_or("The scheduled weather is not available; use explicit simulation settings")?;
        let competition=serde_json::from_value(serde_json::Value::String(self.competition.clone())).map_err(|e|e.to_string())?;
        Ok(crate::simulation_context::MatchContext{weather,competition,cup:self.cup.clone(),league:None})
    }
}
impl Facts {
    pub fn capture(raw:Raw,weather:Option<&Value>,participants:&[Club;2])->Result<Self> {
        let weather=weather.map(|v|match v.text() {
            Some("normal")=>Ok(Weather::Normal),Some("rain")=>Ok(Weather::Rain),
            Some("snow")=>Ok(Weather::Snow),Some("hot")=>Ok(Weather::Hot),
            _=>Err("Scheduled weather is unsupported or not initialized".to_string()),
        }).transpose()?;
        let facts=Self{raw,weather};facts.summary(participants)?;Ok(facts)
    }
    pub fn summary(&self,participants:&[Club;2])->Result<Summary> {
        let cup=self.raw.fixture_for(participants)?;
        let league_round=if cup.is_none() {
            let n=self.raw.match_tour.number()?;
            if !n.is_finite() || n.fract()!=0. || !(0. ..=1000.).contains(&n) {return Err("Invalid scheduled league round".into());}
            Some(n as u32)
        }else{None};
        Ok(Summary{competition:self.raw.competition.clone(),date:self.raw.date,round:self.raw.match_tour.clone(),
            human_home:self.raw.setup[0]==participants[0],league_round,weather:self.weather,cup})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn clubs()->[Club;2] {[Club{country:"poland".into(),id:0},Club{country:"poland".into(),id:67}]}
    fn league()->Raw {Raw{competition:"amateur".into(),match_tour:Value::Number(0.),
        date:Date{year:2026,month:7,day:19},setup:clubs(),cup:None}}
    #[test]
    fn home_and_away_round_zero_weather_and_unknown_weather_remain_distinct() {
        let own=clubs();let mut raw=league();
        let facts=Facts::capture(raw.clone(),None,&own).unwrap();
        let s=facts.summary(&own).unwrap();assert!(s.human_home);assert_eq!(s.league_round,Some(0));assert!(s.weather.is_none());
        assert!(s.context().is_err());
        raw.setup.swap(0,1);
        let s=Facts::capture(raw,Some(&Value::Text("rain".into())),&own).unwrap().summary(&own).unwrap();
        assert!(!s.human_home);assert_eq!(s.weather.unwrap().as_str(),"rain");
        let context=s.context().unwrap();assert_eq!(context.weather.as_str(),"rain");assert!(context.league.is_none());
        for value in [Value::Null,Value::Text("wind".into()),Value::Number(0.)] {assert!(Facts::capture(league(),Some(&value),&own).is_err());}
        for round in [-1.,0.5,1001.] {let mut raw=league();raw.match_tour=Value::Number(round);assert!(Facts::capture(raw,None,&own).is_err());}
    }
    #[test]
    fn second_leg_decodes_native_prior_result_in_scheduled_home_order() {
        let own=clubs();let mut raw=league();raw.competition="national".into();raw.match_tour=Value::Text("2".into());raw.setup.swap(0,1);
        raw.cup=Some(crate::live_fixture::Cup{group_progress:None,round:raw.match_tour.clone(),part_count:2,away_goals:true,group:false,start_date_shared:false,
            teams:own.to_vec(),rows:vec![crate::live_fixture::Row{teams:[0,1],score0:Some([2.,1.]),date:None}]});
        let s=Facts::capture(raw.clone(),Some(&Value::Text("snow".into())),&own).unwrap().summary(&own).unwrap();
        let cup=s.cup.unwrap();assert!(!s.human_home);assert_eq!(s.league_round,None);assert_eq!(cup.part,1);assert_eq!(cup.first_leg_score,Some([1.,2.]));
        raw.cup.as_mut().unwrap().rows[0].score0=None;assert!(Facts::capture(raw,None,&own).is_err());
    }
    #[test]
    fn group_facts_do_not_invent_manager_standings_and_participants_are_bound() {
        let own=clubs();let mut raw=league();raw.competition="main_cup".into();raw.match_tour=Value::Text("group0".into());
        raw.cup=Some(crate::live_fixture::Cup{group_progress:None,round:raw.match_tour.clone(),part_count:1,away_goals:false,group:true,start_date_shared:true,
            teams:own.to_vec(),rows:vec![crate::live_fixture::Row{teams:[0,1],score0:None,date:Some(raw.date)}]});
        let s=Facts::capture(raw.clone(),None,&own).unwrap().summary(&own).unwrap();
        assert!(matches!(s.cup.unwrap().group,Some(crate::manager_motivation::CupGroup::Uncaptured)));
        let mut different=own.clone();different[1].id+=1;assert!(Facts::capture(raw,None,&different).is_err());
        let mut invalid=league();invalid.date.day=32;assert!(Facts::capture(invalid,None,&own).is_err());
    }
}
