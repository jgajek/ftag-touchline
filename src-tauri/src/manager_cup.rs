//! init_team.ai_motivation_cup probabilities, before RNG-based talk selection.
use super::{Chances,definitions};
use crate::format::Result;
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum CupFamily {Domestic,Continental,World}
#[derive(Deserialize)]
pub(super) struct Round {
    base:f32,match2:f32,half2:f32,important:Option<f32>,important2:Option<f32>,
    match_left:Option<f32>,score_diff:Option<f32>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case")]
pub enum Group {
    /// A group fixture is observed, but its standings were not read. Cup
    /// completion needs only the fixture kind; manager selection needs more.
    Uncaptured,
    /// Native findRound has no group or no group contains both clubs.
    NoMatchingGroup,
    /// Native make_group_result row for the group containing both clubs.
    Matching {teams:u32,played:f32,points:[f32;2]},
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Facts {
    pub family:CupFamily,
    /// Native numeric rounds are supplied as their string key ("32", "16",
    /// "8", "4", "2"); native string tours retain their exact spelling.
    pub round:String,
    /// get_score0 normalized to current team slots; no first leg means false.
    pub lost_first_match:bool,pub lost_first_half:bool,
    /// None means uncaptured, not an empty/irrelevant native group.
    #[serde(default)] pub group:Option<Group>,
}
pub fn chances(facts:&Facts)->Result<Chances> {
    if facts.round.is_empty() || facts.round.len()>64 {return Err("Invalid native cup round".into());}
    let id=if facts.round.starts_with("group") {"group"}else{&facts.round};
    let table=definitions().cups.get(&facts.family).ok_or("Missing native cup motivation definition")?;
    let mut result=Chances {ordinary:0.,important:0.};
    let Some(round)=table.get(id) else{return Ok(result);};
    if id=="group" {
        match facts.group.as_ref().ok_or("Native cup group motivation requires captured group progress")? {
            Group::Uncaptured=>return Err("Native cup group motivation requires captured group progress".into()),
            Group::NoMatchingGroup=>return Ok(result),
            Group::Matching {teams,played,points}=>{
                let total=(*teams as f32-1.)*2.;
                if *teams<2 || *teams>64 || !played.is_finite() || played.fract()!=0.
                    || *played<0. || *played>total || points.iter().any(|p|!p.is_finite()) {
                    return Err("Invalid native cup group progress".into());
                }
                let left=total-*played;
                if left>round.match_left.ok_or("Missing native cup group match threshold")?
                    || (points[0]-points[1]).abs()>round.score_diff.ok_or("Missing native cup group score threshold")? {
                    return Ok(result);
                }
                let round=if left==1. {table.get("group_last").ok_or("Missing native last-group motivation rule")?}else{round};
                result.ordinary=round.base;
                if facts.lost_first_half {result.ordinary+=round.half2;}
                // Native resets both chances on entering the group branch;
                // prior-leg bonuses and Important do not survive that reset.
                return Ok(result);
            }
        }
    }
    result.ordinary=round.base;result.important=round.important.unwrap_or(0.);
    if facts.lost_first_match {result.ordinary+=round.match2;result.important+=round.important2.unwrap_or(0.);}
    if facts.lost_first_half {result.ordinary+=round.half2;}
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn facts(family:CupFamily,round:&str)->Facts {Facts {family,round:round.into(),lost_first_match:false,lost_first_half:false,group:None}}
    #[test]
    fn knockout_cup_rules_use_round_family_and_prior_leg_and_half_results() {
        let mut f=facts(CupFamily::Domestic,"final");assert_eq!(chances(&f).unwrap(),Chances {ordinary:0.5,important:0.5});
        f.lost_first_half=true;assert_eq!(chances(&f).unwrap().ordinary,0.6);
        f.round="2".into();f.lost_first_match=true;
        assert_eq!(chances(&f).unwrap(),Chances {ordinary:0.25+0.2+0.1,important:0.2});
        f.family=CupFamily::World;f.lost_first_match=false;
        assert_eq!(chances(&f).unwrap(),Chances {ordinary:0.3+0.2,important:0.2});
        f.round="unlisted".into();assert_eq!(chances(&f).unwrap(),Chances {ordinary:0.,important:0.});
    }
    #[test]
    fn group_rules_distinguish_unknown_data_reset_leg_bonuses_and_use_last_match() {
        let mut f=facts(CupFamily::Continental,"group_3");f.lost_first_half=true;f.lost_first_match=true;
        assert!(chances(&f).unwrap_err().contains("captured group progress"));
        f.group=Some(Group::NoMatchingGroup);assert_eq!(chances(&f).unwrap().ordinary,0.);
        f.group=Some(Group::Matching {teams:4,played:2.,points:[10.,10.]});assert_eq!(chances(&f).unwrap().ordinary,0.);
        f.group=Some(Group::Matching {teams:4,played:3.,points:[10.,13.]});assert_eq!(chances(&f).unwrap(),Chances {ordinary:0.3+0.1,important:0.});
        f.group=Some(Group::Matching {teams:4,played:5.,points:[10.,13.]});assert_eq!(chances(&f).unwrap().ordinary,0.6);
        f.group=Some(Group::Matching {teams:4,played:5.,points:[10.,14.]});assert_eq!(chances(&f).unwrap().ordinary,0.);
        f.group=Some(Group::Matching {teams:4,played:7.,points:[10.,10.]});assert!(chances(&f).is_err());
    }
}
