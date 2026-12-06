//! Source-derived AI dressing-room selection. Facts must describe the actual
//! competition and boundary. This stage does not apply player effects or charge
//! human resources; match_motivation dispatches these rules at managed boundaries.
use crate::{draw_forecast::Generator,format::Result,roster::Value};
use serde::{Deserialize,Serialize};
use std::sync::OnceLock;
use std::collections::BTreeMap;
#[path="manager_cup.rs"]
mod cup;
pub use cup::{chances as cup_chances,Facts as CupFacts,CupFamily,Group as CupGroup};

#[derive(Deserialize)]
struct Range {half2:f32,score_base:f32,score_half2:f32,score_important:Option<f32>}
#[derive(Deserialize)]
struct League {range_param:f32,score_diff:f32,last_match:f32,range0:Range,range1:Range,range2:Range}
#[derive(Deserialize)]
struct Cost {default:f32,important:f32}
#[derive(Deserialize)]
struct Difficulty {cost_easy:f32,cost_hard:f32}
#[derive(Deserialize)]
struct Definitions {league:League,cups:BTreeMap<CupFamily,BTreeMap<String,cup::Round>>,cost:BTreeMap<String,Cost>,difficulty:Difficulty}
fn definitions()->&'static Definitions {
    static DATA:OnceLock<Definitions>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/dressing_room.json")).unwrap())
}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq)]
pub struct Chances {pub ordinary:f32,pub important:f32}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Kind {Yell,Inspire,Relax,Important}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Currency {Fame,NationalReputation}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Unavailable {Ineligible,AlreadyApplied,Locked,Halftime,UsedThisSeason,InsufficientResources}
#[derive(Serialize,Deserialize)]
pub struct HumanFacts {
    /// test_player_motivation result: campaign scoring, config, no hotseat.
    pub eligible:bool,
    pub competition:String,pub halftime:bool,pub national_team:bool,
    /// Actual ability_level results in yell/inspire/relax/important order.
    pub levels:[u8;4],pub important_used:bool,pub already_applied:bool,
    pub difficult_start:bool,pub easy_start:bool,pub resources:f64,
}
#[derive(Serialize)]
pub struct HumanOption {
    pub kind:Kind,pub level:u8,pub cost:f32,pub currency:Currency,
    pub unavailable:Option<Unavailable>,
}
/// Source UI eligibility and nominal payment quote. No resource is charged;
/// the caller supplies the appropriate fame/reputation balance and effective
/// ability levels. Cup costs require the actual native competition key.
pub fn human_options(facts:&HumanFacts)->Result<Vec<HumanOption>> {
    if facts.levels.iter().any(|l|*l>3) || !facts.resources.is_finite() {
        return Err("Invalid human motivation ability/resource facts".into());
    }
    let d=definitions();let costs=d.cost.get(&facts.competition).ok_or("Unsupported native motivation competition")?;
    Ok([Kind::Yell,Kind::Inspire,Kind::Relax,Kind::Important].into_iter().enumerate().map(|(i,kind)| {
        let important=kind==Kind::Important;
        let mut cost=if important {costs.important}else{costs.default};
        if facts.difficult_start {cost=(cost*d.difficulty.cost_hard).ceil();}
        if facts.easy_start {cost=(cost*d.difficulty.cost_easy).ceil();}
        let unavailable=if !facts.eligible {Some(Unavailable::Ineligible)}
            else if facts.already_applied {Some(Unavailable::AlreadyApplied)}
            else if important && facts.important_used {Some(Unavailable::UsedThisSeason)}
            else if important && facts.halftime {Some(Unavailable::Halftime)}
            else if facts.levels[i]==0 {Some(Unavailable::Locked)}
            else if (cost as f64)>facts.resources {Some(Unavailable::InsufficientResources)}else{None};
        HumanOption {kind,level:facts.levels[i],cost,currency:if facts.national_team {Currency::NationalReputation}else{Currency::Fame},unavailable}
    }).collect())
}
/// Domestic league branch only. Cup/group contexts need their native tables
/// and aggregate/table facts and must not substitute league probabilities.
pub fn league_chances(tour:f32,capacity:f32,points:[f32;2],lost_first_half:bool)->Result<Chances> {
    if !tour.is_finite() || tour<0. || tour.fract()!=0. || !capacity.is_finite()
        || capacity<2. || capacity.fract()!=0. || points.iter().any(|p|!p.is_finite()) {
        return Err("Invalid native motivation league facts".into());
    }
    let mut chances=Chances {ordinary:0.,important:0.};
    let circle=capacity-1.;
    if tour<circle {return Ok(chances);}
    let d=&definitions().league;
    let mut range=&d.range0;
    if tour-circle>=circle*(1.-d.range_param) {range=&d.range1;}
    if tour>=circle*2.-d.last_match {range=&d.range2;}
    if lost_first_half {chances.ordinary=range.half2;}
    if (points[0]-points[1]).abs()<=d.score_diff {
        chances.ordinary=if lost_first_half {range.score_half2}else{range.score_base};
        chances.important=range.score_important.unwrap_or(0.);
    }
    Ok(chances)
}
#[derive(Clone,Copy,Serialize,Deserialize)]
pub struct AiFacts {
    /// test_ai_motivation result: campaign scoring, enabled config, no hotseat.
    pub eligible:bool,pub debug_mode:bool,pub half:u8,pub chances:Chances,
}
#[derive(Serialize)]
pub struct Selection {pub team:Value,pub generator:Generator,pub raw:Vec<u32>}
fn level(profile:&Value,id:&str)->Result<f32> {
    let level=match profile.member(id) {None|Some(Value::Null)=>0.,Some(v)=>v.number()?};
    if !level.is_finite() || level.fract()!=0. || !(0. ..=3.).contains(&level) {
        return Err("Invalid native AI motivation level".into());
    }
    Ok(level)
}
/// Exact selection draws use an isolated copy of the supplied global generator.
/// Empty/absent profiles differ from profiles containing a false-valued member.
/// Probability comparisons intentionally remain unclamped, as in the script.
pub fn select_ai(team:&Value,facts:AiFacts,generator:&Generator)->Result<Selection> {
    generator.validate()?;
    if ![1,2].contains(&facts.half) || [facts.chances.ordinary,facts.chances.important].iter().any(|p|!p.is_finite() || *p<0.) {
        return Err("Invalid native AI motivation boundary".into());
    }
    let mut out=Selection {team:team.clone(),generator:generator.clone(),raw:vec![]};
    if !facts.eligible || facts.debug_mode {return Ok(out);}
    let Some(profile)=team.member("ai_motivation").filter(|p|p.truthy()) else {return Ok(out);};
    if facts.half==2 && team.member("motivation").filter(|m|m.truthy())
        .and_then(|m|m.member("id")).and_then(Value::text)==Some("important") {return Ok(out);}
    let important=level(profile,"important")?;
    let used=profile.member("important_used").is_some_and(Value::truthy);
    out.team.delete("motivation")?;
    let mut id=None;
    if out.generator.float(1.,&mut out.raw)<facts.chances.important && important!=0. && !used && facts.half==1 {
        id=Some("important");
    } else if out.generator.float(1.,&mut out.raw)<facts.chances.ordinary {
        let yell=level(profile,"yell")?;
        let inspire=level(profile,"inspire")?;
        if yell!=0. {id=Some("yell");}
        if inspire!=0. {id=Some("inspire");}
        if yell!=0. && inspire!=0. {
            id=Some(if out.generator.float(1.,&mut out.raw)<0.5 {"yell"}else{"inspire"});
        }
    }
    if let Some(id)=id {
        out.team.put("motivation",Value::Object(vec![("id".into(),Value::Text(id.into())),
            ("level".into(),Value::Number((level(profile,id)?-1.) as f64))]))?;
        if id=="important" {
            out.team.member_mut("ai_motivation").ok_or("Missing native AI motivation profile")?.increment("important_used",1.)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(fields:Vec<(&str,Value)>)->Value {Value::Object(fields.into_iter().map(|(k,v)|(k.into(),v)).collect())}
    fn facts()->AiFacts {AiFacts {eligible:true,debug_mode:false,half:1,chances:Chances {ordinary:1.,important:0.}}}
    fn team()->Value {object(vec![("ai_motivation",object(vec![("yell",Value::Number(2.)),("inspire",Value::Number(3.)),("important",Value::Number(1.))]))])}
    #[test]
    fn domestic_ranges_use_tour_and_table_gap_and_do_not_motivate_first_circle() {
        assert_eq!(league_chances(18.,20.,[3.,3.],true).unwrap(),Chances {ordinary:0.,important:0.});
        assert_eq!(league_chances(19.,20.,[3.,3.],false).unwrap().ordinary,0.1);
        assert_eq!(league_chances(33.,20.,[3.,3.],true).unwrap().ordinary,0.5);
        assert_eq!(league_chances(36.,20.,[3.,6.],true).unwrap(),Chances {ordinary:0.6,important:0.5});
        assert_eq!(league_chances(36.,20.,[3.,7.],true).unwrap(),Chances {ordinary:0.1,important:0.});
    }
    #[test]
    fn zero_chances_still_consume_two_words_and_clear_previous_half_choice() {
        let mut t=team();t.put("motivation",object(vec![("id",Value::Text("inspire".into())),("level",Value::Number(1.))])).unwrap();
        let g=Generator::from_native_seed(77);let mut f=facts();f.half=2;f.chances.ordinary=0.;
        let out=select_ai(&t,f,&g).unwrap();assert_eq!(out.raw.len(),2);
        assert!(out.team.member("motivation").is_none());assert_eq!(g.index,0);
        assert!(t.member("motivation").is_some());
    }
    #[test]
    fn important_is_used_once_and_persists_through_halftime_without_draws() {
        let g=Generator::from_native_seed(77);let mut f=facts();f.chances.important=1.;
        let first=select_ai(&team(),f,&g).unwrap();assert_eq!(first.raw.len(),1);
        assert_eq!(first.team.required("motivation").unwrap().required("id").unwrap().text(),Some("important"));
        assert_eq!(first.team.required("motivation").unwrap().required("level").unwrap().number().unwrap(),0.);
        f.half=2;let retained=select_ai(&first.team,f,&first.generator).unwrap();
        assert!(retained.raw.is_empty());assert_eq!(serde_json::to_value(retained.team).unwrap(),serde_json::to_value(first.team).unwrap());
    }
    #[test]
    fn both_ordinary_abilities_draw_a_tie_break_but_one_does_not() {
        let g=Generator::from_native_seed(77);let out=select_ai(&team(),facts(),&g).unwrap();assert_eq!(out.raw.len(),3);
        let mut t=team();t.member_mut("ai_motivation").unwrap().delete("inspire").unwrap();
        let out=select_ai(&t,facts(),&g).unwrap();assert_eq!(out.raw.len(),2);
        assert_eq!(out.team.required("motivation").unwrap().required("level").unwrap().number().unwrap(),1.);
    }
    #[test]
    fn disabled_empty_and_absent_profiles_preserve_state_and_draw_nothing() {
        let g=Generator::from_native_seed(77);let mut f=facts();f.eligible=false;
        assert!(select_ai(&team(),f,&g).unwrap().raw.is_empty());
        assert!(select_ai(&object(vec![]),facts(),&g).unwrap().raw.is_empty());
        assert!(select_ai(&object(vec![("ai_motivation",object(vec![]))]),facts(),&g).unwrap().raw.is_empty());
        let t=object(vec![("ai_motivation",object(vec![("important_used",Value::Number(0.))]))]);
        assert_eq!(select_ai(&t,facts(),&g).unwrap().raw.len(),2);
    }
    #[test]
    fn human_quotes_follow_sequential_ceil_difficulty_and_real_resource_currency() {
        let mut f=HumanFacts {eligible:true,competition:"third".into(),halftime:false,national_team:false,levels:[1,2,3,1],
            important_used:false,already_applied:false,difficult_start:true,easy_start:true,resources:4.};
        let options=human_options(&f).unwrap();
        // ceil(ceil(5 * 1.5) * .5) = 4; ceil(ceil(8 * 1.5) * .5) = 6.
        assert_eq!(options[0].cost,4.);assert!(options[0].unavailable.is_none());
        assert_eq!(options[3].cost,6.);assert_eq!(options[3].unavailable,Some(Unavailable::InsufficientResources));
        f.national_team=true;f.resources=6.;
        assert_eq!(human_options(&f).unwrap()[3].currency,Currency::NationalReputation);
        assert!(human_options(&f).unwrap()[3].unavailable.is_none());
    }
    #[test]
    fn human_important_is_not_a_repeatable_or_halftime_option() {
        let mut f=HumanFacts {eligible:true,competition:"premier".into(),halftime:true,national_team:false,levels:[0,1,1,3],
            important_used:false,already_applied:false,difficult_start:false,easy_start:false,resources:100.};
        let options=human_options(&f).unwrap();
        assert_eq!(options[0].unavailable,Some(Unavailable::Locked));
        assert_eq!(options[3].unavailable,Some(Unavailable::Halftime));
        f.levels[3]=0;
        assert_eq!(human_options(&f).unwrap()[3].unavailable,Some(Unavailable::Halftime));
        f.important_used=true;
        assert_eq!(human_options(&f).unwrap()[3].unavailable,Some(Unavailable::UsedThisSeason));
        f.already_applied=true;
        assert!(human_options(&f).unwrap().iter().all(|o|o.unavailable==Some(Unavailable::AlreadyApplied)));
        f.eligible=false;
        assert!(human_options(&f).unwrap().iter().all(|o|o.unavailable==Some(Unavailable::Ineligible)));
    }
}
