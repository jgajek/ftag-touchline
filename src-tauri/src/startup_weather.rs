//! def.region.weather RNG step. This advances an isolated global generator;
//! it does not claim that the rest of tactical startup has been accounted for.
//! setup_matchInfo invokes this even when it keeps match.weather afterwards.
use crate::{draw_forecast::Generator,format::Result,roster::Value};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,sync::OnceLock};
#[derive(Clone,Deserialize,Serialize)]
pub struct Trial {pub weather:String,pub chance:f32}
#[derive(Clone,Deserialize)]
struct Month {season:String,trials:Vec<Trial>}
#[derive(Deserialize)]
struct Definitions {months:Vec<String>,types:Vec<String>,countries:BTreeMap<String,Vec<Month>>}
fn definitions()->&'static Definitions {
    static DATA:OnceLock<Definitions>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/startup_weather.json")).unwrap())
}
#[derive(Clone,Debug,PartialEq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub country:String,pub month:u8,
    /// Original scheduled HOME team, including its weather_preset selection.
    pub team:Value,
    /// team_info.mod_list2[country], not a replacement country-weather table.
    pub modification:Option<Value>,
    /// team_info.get_match_title_id identifies world_final/cont_final. The
    /// override happens after the rolls, so those rolls must still be consumed.
    #[serde(default)] pub finals_override:bool,
    /// The separate generateWeatherDefault entry point skips all mod/final logic.
    #[serde(default)] pub default_only:bool,
}
/// Source-resolved weather callback inputs owned by a planning capture. The
/// stored fixture weather is distinct from the discarded generated weather.
#[derive(Clone,Debug,PartialEq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Captured {
    pub competition:String,pub date:crate::live_fixture::Date,pub home:crate::live_fixture::Club,
    pub stored_weather:Option<String>,pub input:Input,
}
impl Captured {
    pub fn validate(&self,fixture:&crate::planning_fixture::Facts)->Result<()> {
        let raw=&fixture.raw;
        if self.competition!=raw.competition || self.date!=raw.date || self.home!=raw.setup[0]
            || self.input.country!=self.home.country || self.input.month!=self.date.month
            || self.input.default_only || self.input.finals_override
            || self.stored_weather.as_deref()!=fixture.weather.map(|w|w.as_str()) {
            return Err("Captured weather startup context disagrees with its scheduled fixture".into());
        }
        match &self.input.team {
            Value::Object(v) if v.len()<=1 && v.iter().all(|(k,_)|k=="weather_preset")=>{},
            _=>return Err("Invalid captured home weather-preset projection".into()),
        }
        // A local validation replay does not mutate or consume the captured
        // generator. Unknown/malformed preset schemas stay unavailable.
        replay(&self.input,&Generator::from_native_seed(1))?;Ok(())
    }
}
#[derive(Serialize)]
pub struct Replay {
    pub generated_weather:String,pub season:Option<String>,pub raw:Vec<u32>,
    pub generator:Generator,pub source:String,pub trials:Vec<Trial>,
}
fn members(value:&Value)->Result<&[(String,Value)]> {
    match value {Value::Object(rows)|Value::Table(rows)=>Ok(rows),_=>Err("Invalid native weather preset collection".into())}
}
fn selected_preset(input:&Input)->Result<Option<&Value>> {
    if input.default_only {return Ok(None);}
    let Some(modification)=input.modification.as_ref().filter(|v|v.truthy()) else{return Ok(None);};
    let mut selected=None;
    if let (Some(index),Some(presets))=(input.team.member("weather_preset"),modification.member("weather_preset")) {
        let index=index.number()?;let rows=members(presets)?;
        if index.fract()!=0. || index<0. {return Err("Invalid native team weather preset index".into());}
        if index<(rows.len() as f32) {selected=rows[index as usize].1.member("weather");}
    }
    if !selected.is_some_and(Value::truthy) {selected=modification.member("weather");}
    Ok(selected.filter(|v|v.truthy()))
}
/// Independent tests in declaration order: later successful weather overrides
/// earlier weather. Zero/missing mod probabilities still consume a roll.
pub fn replay(input:&Input,generator:&Generator)->Result<Replay> {
    generator.validate()?;
    if !(1..=12).contains(&input.month) || input.country.len()>128 {return Err("Invalid native weather country or month".into());}
    let defs=definitions();let mut out=Replay{generated_weather:"normal".into(),season:None,raw:vec![],
        generator:generator.clone(),source:"unknown_country".into(),trials:vec![]};
    if let Some(preset)=selected_preset(input)? {
        let month=preset.required(&defs.months[input.month as usize-1])?;
        out.season=match month.member("season") {
            None|Some(Value::Null)=>None,Some(Value::Text(s))=>Some(s.clone()),_=>return Err("Invalid native mod weather season".into()),
        };
        for weather in &defs.types {
            let chance=match month.member(weather) {None|Some(Value::Null)=>0.,Some(v)=>v.number()?};
            out.trials.push(Trial{weather:weather.clone(),chance});
        }
        out.source="mod_preset".into();
    }else if let Some(months)=defs.countries.get(&input.country) {
        let month=&months[input.month as usize-1];out.season=Some(month.season.clone());out.trials=month.trials.clone();
        out.source="country_default".into();
    }else{return Ok(out);}
    for trial in &out.trials {
        // The source does not normalize probabilities, stop at a successful
        // test, or shuffle this sequence. Preserve native FloatRnd precision.
        if out.generator.float(1.,&mut out.raw)<trial.chance {out.generated_weather=trial.weather.clone();}
    }
    if !input.default_only && input.finals_override {out.generated_weather="normal".into();}
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn input(country:&str,month:u8)->Input {Input{country:country.into(),month,team:Value::Object(vec![]),modification:None,finals_override:false,default_only:false}}
    fn object(fields:Vec<(&str,Value)>)->Value {Value::Object(fields.into_iter().map(|(k,v)|(k.into(),v)).collect())}
    fn preset()->Value {object(vec![("jul",object(vec![("season",Value::Text("summer".into())),
        ("hot",Value::Number(1.)),("rain",Value::Number(1.)),("snow",Value::Number(1.))]))])}
    #[test]
    fn country_rows_keep_order_and_all_draws_even_after_success() {
        let mut i=input("australia",1);let g=Generator::from_native_seed(2);let r=replay(&i,&g).unwrap();
        assert_eq!(r.trials.iter().map(|t|t.weather.as_str()).collect::<Vec<_>>(),["rain","hot"]);
        assert_eq!(r.raw.len(),2);assert_eq!(r.generator.index,2);assert_eq!(g.index,0);
        i.month=6;let r=replay(&i,&g).unwrap();assert!(r.raw.is_empty());assert_eq!(r.generated_weather,"normal");
        i.country="unknown country".into();assert!(replay(&i,&g).unwrap().season.is_none());
    }
    #[test]
    fn mod_trials_use_hot_rain_snow_and_last_success_wins() {
        let mut i=input("unknown country",7);i.modification=Some(object(vec![("weather",preset())]));
        let g=Generator::from_native_seed(2);let r=replay(&i,&g).unwrap();assert_eq!(r.generated_weather,"snow");
        assert_eq!(r.raw.len(),3);assert_eq!(r.season.as_deref(),Some("summer"));
        i.finals_override=true;let forced=replay(&i,&g).unwrap();assert_eq!(forced.generated_weather,"normal");assert_eq!(forced.raw,r.raw);
    }
    #[test]
    fn team_preset_takes_precedence_and_empty_or_out_of_range_falls_back() {
        let mut i=input("poland",7);let empty=object(vec![("jul",object(vec![]))]);
        i.team=object(vec![("weather_preset",Value::Number(0.))]);
        i.modification=Some(object(vec![("weather",preset()),("weather_preset",object(vec![("",object(vec![("weather",empty)]))]))]));
        let g=Generator::from_native_seed(2);let r=replay(&i,&g).unwrap();assert_eq!(r.generated_weather,"normal");assert_eq!(r.raw.len(),3);
        i.team=object(vec![("weather_preset",Value::Number(9.))]);assert_eq!(replay(&i,&g).unwrap().generated_weather,"snow");
        i.default_only=true;let r=replay(&i,&g).unwrap();assert_eq!(r.source,"country_default");assert_eq!(r.raw.len(),1);
    }
    #[test]
    fn invalid_month_or_generator_cannot_change_the_caller() {
        let mut i=input("poland",0);let mut g=Generator::from_native_seed(2);assert!(replay(&i,&g).is_err());
        i.month=13;assert!(replay(&i,&g).is_err());i.month=7;g.words.clear();assert!(replay(&i,&g).is_err());
    }
    #[test]
    fn captured_weather_binds_home_date_and_retains_stored_weather_separately() {
        use crate::{live_fixture::{Club,Date,Raw},planning_fixture::Facts};
        let clubs=[Club{country:"poland".into(),id:0},Club{country:"poland".into(),id:1}];
        let facts=Facts::capture(Raw{competition:"amateur".into(),match_tour:Value::Number(0.),date:Date{year:2026,month:7,day:1},setup:clubs.clone(),cup:None},Some(&Value::Text("rain".into())),&clubs).unwrap();
        let mut captured=Captured{competition:"amateur".into(),date:facts.raw.date,home:clubs[0].clone(),stored_weather:Some("rain".into()),input:input("poland",7)};
        captured.input.modification=Some(object(vec![("weather",preset())]));captured.validate(&facts).unwrap();
        let result=replay(&captured.input,&Generator::from_native_seed(2)).unwrap();assert_eq!(result.generated_weather,"snow");assert_eq!(result.raw.len(),3);
        assert_eq!(captured.stored_weather.as_deref(),Some("rain"));
        for change in ["home","country","month","stored","finals","default"] {
            let mut c=captured.clone();match change {"home"=>c.home.id=1,"country"=>c.input.country="japan".into(),"month"=>c.input.month=8,
                "stored"=>c.stored_weather=Some("hot".into()),"finals"=>c.input.finals_override=true,"default"=>c.input.default_only=true,_=>unreachable!()}
            assert!(c.validate(&facts).is_err(),"{change}");
        }
    }
}
