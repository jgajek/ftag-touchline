//! Deterministic finalize_man_stat aggregation. Loan class XP is a separate
//! random phase; returned candidates must be processed before match XP.
use crate::{format::Result,roster::{Capture,Value}};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,sync::OnceLock};
#[derive(Deserialize)]
struct Rules {competitions:Vec<String>,stat:Value,chart:Value,circle:Value,circle_max_age:f32}
fn rules()->&'static Rules {
    static RULES:OnceLock<Rules>=OnceLock::new();
    RULES.get_or_init(||serde_json::from_str(include_str!("../data/campaign-statistics.json")).expect("Audited campaign statistics"))
}
pub struct Settings {
    /// None/Null means no tour; numeric league rounds count toward charts.
    pub tour:Option<Value>,
    /// Native dayDifference from season start, required only for a new injury.
    pub injury_day:Option<f32>,
    pub hotseat:bool,
}
#[derive(Debug,Serialize)]
pub struct Aggregated {
    pub team_actions:BTreeMap<String,f32>,
    pub loan_class_candidates:Vec<usize>,
}
fn number(v:&Value,key:&str)->Result<f32> {
    match v.member(key) {None|Some(Value::Null)=>Ok(0.),Some(v)=>v.number()}
}
fn ensure<'a>(man:&'a mut Value,key:&str,template:&Value)->Result<&'a mut Value> {
    if man.member(key).is_none() {man.put(key,template.clone())?;}
    man.member_mut(key).ok_or_else(||"Missing native campaign statistic".into())
}
fn append_counter(container:&mut Value,key:&str,index:usize,amount:f32,grow:bool)->Result<()> {
    // t_stat's unmaterialized fields contain schema metadata (counter/lead),
    // rather than earned counts. Native setValue replaces them with a vector.
    if !matches!(container.member(key),Some(Value::Vector(_))) {
        container.put(key,Value::Vector(vec![0.;rules().competitions.len()]))?;
    }
    let Some(Value::Vector(values))=container.member_mut(key) else {unreachable!()};
    if grow && values.len()<=index {values.resize(index+1,0.);}
    let value=values.get_mut(index).ok_or("Native campaign statistic index out of range")?;
    *value+=amount;
    if !value.is_finite() {return Err("Native campaign statistic overflow".into());}
    Ok(())
}
fn append(man:&mut Value,key:&str,index:usize,amount:f32,chart:bool)->Result<()> {
    if amount==0. {return Ok(());}
    if !amount.is_finite() || amount<0. {return Err("Invalid native campaign statistic increment".into());}
    append_counter(ensure(man,"stat",&rules().stat)?,key,index,amount,false)?;
    if chart && rules().chart.member(key).is_some() {
        append_counter(ensure(man,"stat_chart",&rules().chart)?,key,index,amount,true)?;
    }
    Ok(())
}
/// Saves native per-match result statistics and participation into campaign
/// players. Applies MVP to stable manage ID, including substituted players.
/// Returns campaign-level action deltas and pending loan-class XP candidates.
pub fn aggregate(roster:&mut Capture,mvp:Option<usize>,settings:&Settings)->Result<Aggregated> {
    let index=rules().competitions.iter().position(|id|Some(id.as_str())==roster.match_id.as_deref())
        .ok_or("Unknown campaign statistic competition")?;
    let chart=settings.tour.as_ref().is_some_and(|v|!matches!(v,Value::Null) &&
        !matches!(v.text(),Some("qual"|"qual2"|"qual3")));
    let final_round=settings.tour.as_ref().and_then(Value::text)==Some("final");
    let mut next=roster.clone();
    if let Some(id)=mvp {
        if id>=next.players.len() {return Err("Invalid native MVP manage ID".into());}
        let stats=next.statistics.as_mut().ok_or("Missing native match statistics")?;
        stats.player_mut(id)?.increment("best",1.)?;
    }
    let mut stats=next.statistics.clone().ok_or("Missing native match statistics")?;
    if stats.players.len()>next.players.len() {return Err("Native match statistics exceed squad size".into());}
    let mut result=Aggregated {team_actions:BTreeMap::new(),loan_class_candidates:vec![]};
    for (id,stat) in stats.players.iter_mut().enumerate() {
        if matches!(stat,Value::Null) {continue;}
        let play=if matches!(next.replacement,Value::Null) {
            if next.players[id].placement()?[1]>=0. {1.} else {0.}
        } else {crate::roster_history::played_fraction(&next,id)?};
        let man=&mut next.players[id];
        for key in ["goal","pass","capture","save","best","penalti_goal","card1","card2","trauma","absent"] {
            let value=number(stat,key)?;
            append(man,key,index,value,chart && matches!(key,"goal"|"pass"|"capture"|"save"|"best"))?;
            if final_round && key=="goal" {append(man,"final_goal",index,value,chart)?;}
            if matches!(key,"pass"|"capture"|"save") && value!=0. {
                *result.team_actions.entry(key.into()).or_default()+=value;
            }
        }
        if settings.hotseat && number(stat,"penalti_save")?!=0. {
            return Err("Hotseat penalty save aggregation requires the native deferred-stat phase".into());
        }
        let absent=number(stat,"trauma_list")?;
        if absent!=0. {
            let day=settings.injury_day.filter(|v|v.is_finite()).ok_or("Missing native injury season-day offset")?.abs();
            let campaign=ensure(man,"stat",&rules().stat)?;
            if !matches!(campaign.member("trauma_list"),Some(Value::Vector(_))) {
                campaign.put("trauma_list",Value::Vector(vec![]))?;
            }
            let Some(Value::Vector(values))=campaign.member_mut("trauma_list") else {unreachable!()};
            values.extend([day,absent]);
        }
        if play!=0. {stat.put("play",Value::Number(play as f64))?;}
        if number(stat,"play")?!=0. {
            append(man,"match",index,1.,false)?;
            if number(man,"age")?<rules().circle_max_age {
                ensure(man,"stat_circle",&rules().circle)?.increment("match",1.)?;
            }
            if let Some(loan)=man.member_mut("loan") {loan.increment("match",1.)?;}
            if man.member("loan").is_some() {result.loan_class_candidates.push(id);}
        }
    }
    next.statistics=Some(stats);
    *roster=next;Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_fulltime_campaign_statistics_match_every_player_on_both_squads() {
        let (played,observed)=crate::match_performance::tests::recorded_end();
        let ranking=crate::match_performance::rank(std::array::from_fn(|i|played.contact_context.restarts[i].roster.as_ref().unwrap()),
            &played.draw_snapshot.generator,[1,0]).unwrap();
        for side in 0..2 {
            let mut roster=played.contact_context.restarts[side].roster.clone().unwrap();
            let native=observed.contact_context.restarts[side].roster.as_ref().unwrap();
            let mvp=(side==ranking.best_side as usize).then_some(ranking.best_manage_id as usize);
            let result=aggregate(&mut roster,mvp,&Settings {tour:Some(Value::Number(12.)),injury_day:None,hotseat:false}).unwrap();
            assert!(result.loan_class_candidates.is_empty());
            for (id,(man,expected)) in roster.players.iter().zip(&native.players).enumerate() {
                for key in ["stat","stat_chart","stat_circle","loan"] {
                    assert_eq!(man.member(key),expected.member(key),"native side {side}, player {id}, {key}");
                }
            }
            let actual=roster.statistics.as_ref().unwrap();
            let expected=native.statistics.as_ref().unwrap();
            assert_eq!(actual.players,expected.players,"native per-match result players on side {side}");
            assert_eq!(actual.template,expected.template);
            // The live last-passer alias has action XP cleared by the later
            // save_team phase; statistic aggregation itself leaves it intact.
            assert_eq!(actual.trace,played.contact_context.restarts[side].roster.as_ref().unwrap().statistics.as_ref().unwrap().trace);

        }
    }
}
