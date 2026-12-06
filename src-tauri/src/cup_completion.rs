//! Native cupTours.get_winner/needPenalti on an isolated fixture item.
//! Scores and winner IDs use the saved pair's original A/B order, not pitch sides.
use crate::{format::Result,roster::Value};
use serde::{Deserialize,Serialize};
fn pair(value:&Value)->Result<[f32;2]> {
    let values=match value {
        Value::Vector(v)=>v.clone(),
        Value::Object(v)|Value::Table(v) if v.iter().all(|(k,_)|k.is_empty())=>v.iter().map(|(_,v)|v.number()).collect::<Result<Vec<_>>>()?,
        _=>return Err("Expected native cup pair vector".into()),
    };
    let result:[f32;2]=values.try_into().map_err(|_|"Expected two native cup values")?;
    if result.iter().any(|v|!v.is_finite() || v.fract()!=0. || v.abs()>16_777_216.) {return Err("Invalid native cup pair value".into());}
    Ok(result)
}
fn score(value:Option<&Value>)->Result<Option<[f32;2]>> {
    let Some(value)=value else{return Ok(None);};
    if matches!(value,Value::Null) || matches!(value,Value::Vector(v) if v.is_empty())
        || matches!(value,Value::Object(v)|Value::Table(v) if v.is_empty()) {return Ok(None);}
    let score=pair(value)?;
    if score.iter().any(|v|*v<0. || *v>1_000_000.) {return Err("Invalid native cup score".into());}
    Ok(Some(score))
}
fn team(item:&Value,slot:usize)->Result<Option<u32>> {
    let ids=pair(item.required("team")?)?;
    if ids.iter().any(|v|*v< -1.) {return Err("Invalid native cup team identity".into());}
    Ok((ids[slot]>=0.).then_some(ids[slot] as u32))
}
/// Missing first/second results remain unresolved. Only a nonempty penalty
/// result overrides normal scores; native rows retain empty penalty members.
pub fn winner(item:&Value,away_goals:bool)->Result<Option<u32>> {
    let Some(first)=score(item.member("score0"))? else{return Ok(None);};
    if let Some(penalty)=score(item.member("penalti"))? {
        // The native helper uses the second team on equality too. The series
        // controller must never finalize a tied shootout as a completed result.
        return team(item,if penalty[0]>penalty[1] {0}else{1});
    }
    let totals=if let Some(second)=item.member("score1") {
        let Some(second)=score(Some(second))? else{return Ok(None);};
        let total=[first[0]+second[0],first[1]+second[1]];
        if total[0]==total[1] {
            if away_goals && first[1]!=second[0] {return team(item,if first[1]<second[0] {0}else{1});}
            return Ok(None);
        }
        total
    }else{first};
    if totals[0]==totals[1] {Ok(None)}else{team(item,if totals[0]>totals[1] {0}else{1})}
}
#[derive(Clone,Serialize,Deserialize)]
pub struct Facts {
    pub part:u8,pub part_count:u8,pub group:bool,pub away_goals:bool,
    /// Current fixture's team order; score is normalized to this order.
    pub teams:[u32;2],pub score:[f32;2],pub item:Value,
}
pub fn need_penalties(facts:&Facts)->Result<bool> {
    if !(1..=2).contains(&facts.part_count) || facts.part>=facts.part_count || facts.teams[0]==facts.teams[1]
        || facts.teams.iter().any(|id|*id>16_777_216)
        || facts.score.iter().any(|v|!v.is_finite() || *v<0. || v.fract()!=0. || *v>1_000_000.) {
        return Err("Invalid native cup completion facts".into());
    }
    if facts.group || facts.part!=facts.part_count-1 {return Ok(false);}
    let ids=pair(facts.item.required("team")?)?;
    let direct=ids==facts.teams.map(|v|v as f32);
    let reversed=ids==[facts.teams[1] as f32,facts.teams[0] as f32];
    if !direct && !reversed {return Err("Cup fixture teams do not match the saved pair".into());}
    let mut item=facts.item.clone();
    let score=if reversed {[facts.score[1],facts.score[0]]}else{facts.score};
    item.put(if facts.part==0 {"score0"}else{"score1"},Value::Vector(score.to_vec()))?;
    Ok(winner(&item,facts.away_goals)?.is_none())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn item()->Value {Value::Object(vec![("team".into(),Value::Vector(vec![12.,34.])),("score0".into(),Value::Vector(vec![2.,1.]))])}
    #[test]
    fn cup_winner_preserves_missing_pending_and_completed_score_distinctions() {
        let mut v=item();assert_eq!(winner(&v,false).unwrap(),Some(12));
        v.put("score1",Value::Null).unwrap();assert_eq!(winner(&v,false).unwrap(),None);
        v.put("score1",Value::Vector(vec![0.,1.])).unwrap();
        assert_eq!(winner(&v,false).unwrap(),None);assert_eq!(winner(&v,true).unwrap(),Some(34));
        v.put("penalti",Value::Null).unwrap();assert_eq!(winner(&v,true).unwrap(),Some(34));
        v.put("penalti",Value::Vector(vec![4.,3.])).unwrap();assert_eq!(winner(&v,true).unwrap(),Some(12));
    }
    #[test]
    fn deciding_leg_checks_normalize_reversed_current_teams_without_mutating_input() {
        let mut f=Facts {part:0,part_count:2,group:false,away_goals:false,teams:[34,12],score:[1.,0.],item:item()};
        assert!(!need_penalties(&f).unwrap());f.part=1;
        let before=serde_json::to_value(&f).unwrap();assert!(need_penalties(&f).unwrap());
        assert_eq!(serde_json::to_value(&f).unwrap(),before);
        f.away_goals=true;assert!(!need_penalties(&f).unwrap());
        f.away_goals=false;f.group=true;assert!(!need_penalties(&f).unwrap());
        f.group=false;f.teams=[56,78];assert!(need_penalties(&f).is_err());
    }
}
