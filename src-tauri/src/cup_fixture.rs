//! Explicit virtual cup facts. Scores use original fixture home/away order,
//! mapped to stable reporting clubs by setup_clubs, not current pitch sides.
//! These facts do not assert scheduling.
use crate::{format::Result, manager_motivation::{CupFamily,CupFacts,CupGroup},roster::Value};
use serde::{Deserialize,Serialize};

pub fn family(competition:&str)->Result<CupFamily> {
    match competition {
        "prestige"|"national"=>Ok(CupFamily::Domestic),
        "main_cup"|"extra_cup"|"third_cup"=>Ok(CupFamily::Continental),
        "world_club"=>Ok(CupFamily::World),
        _=>Err("Unsupported cup competition".into()),
    }
}

#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateContext {
    pub competition:String,
    pub fixture:Fixture,
    /// Native setup-team order mapped to stable logical club IDs.
    pub setup_clubs:[u8;2],
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub shootout:Option<crate::shootout_match::Checkpoint>,
}
impl StateContext {
    pub fn validate(&self)->Result<()> {
        family(&self.competition)?;self.fixture.validate()?;
        if !matches!(self.setup_clubs,[0,1]|[1,0]) {return Err("Invalid cup setup-club mapping".into());}
        Ok(())
    }
}

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub round:String,
    /// Zero-based native leg within this round.
    pub part:u8,
    pub part_count:u8,
    pub away_goals:bool,
    /// Only a second-leg fixture has a prior result. Scores are in original
    /// current-fixture home/away order, preserved through setup_clubs when
    /// reporting/controller roles change. Current home was away in leg one.
    pub first_leg_score:Option<[f32;2]>,
    /// Presence identifies a group fixture. Unknown group progress is rejected.
    pub group:Option<CupGroup>,
}
impl Fixture {
    pub fn validate(&self)->Result<()> {
        if self.round.is_empty() || self.round.len()>64 || !(1..=2).contains(&self.part_count)
            || self.part>=self.part_count || self.round.starts_with("group")!=self.group.is_some()
            || self.group.is_some() && (self.part!=0 || self.part_count!=1)
            || self.first_leg_score.is_some()!=(self.part==1)
            || self.first_leg_score.is_some_and(|s|s.iter().any(|x|!x.is_finite() || *x<0. || x.fract()!=0. || *x>1_000_000.)) {
            return Err("Invalid cup round, leg, group or prior result facts".into());
        }
        // Validate group data independently of whether this particular family
        // defines a motivation probability for the supplied round.
        if let Some(CupGroup::Matching {teams,played,points})=&self.group {
            if !(2..=64).contains(teams) || !played.is_finite() || played.fract()!=0.
                || *played<0. || *played>(*teams as f32-1.)*2.
                || points.iter().any(|p|!p.is_finite() || *p<0. || p.fract()!=0.) {
                return Err("Invalid cup group progress".into());
            }
        }
        Ok(())
    }
    pub fn manager_facts(&self,family:CupFamily)->Result<CupFacts> {
        self.manager_facts_for(family,1)
    }
    /// Opponent index in the original fixture's home/away order. Manager
    /// decisions use logical human/opponent order even when the human is away.
    pub fn manager_facts_for(&self,family:CupFamily,opponent:usize)->Result<CupFacts> {
        self.validate()?;
        if opponent>1 {return Err("Invalid cup manager opponent assignment".into());}
        let mut group=self.group.clone();
        if opponent==0 {if let Some(CupGroup::Matching{points,..})=&mut group {points.swap(0,1);}}
        Ok(CupFacts {family,round:self.round.clone(),lost_first_match:self.first_leg_score.is_some_and(|s|s[opponent]<s[1-opponent]),
            lost_first_half:false,group})
    }
    /// Native pair order is the first leg's home/away order. For leg two this
    /// is the reverse of current virtual home/away. Store scores in that order
    /// before applying the verified aggregate/away-goal helper.
    fn item(&self,score:[f32;2])->Result<Value> {
        self.validate()?;
        if score.iter().any(|x|!x.is_finite() || *x<0. || x.fract()!=0. || *x>1_000_000.) {
            return Err("Invalid cup regulation score".into());
        }
        let mut item=Value::Object(vec![]);
        if self.part==0 {
            item.put("team",Value::Vector(vec![0.,1.]))?;
            item.put("score0",Value::Vector(score.to_vec()))?;
            if self.part_count==2 {item.put("score1",Value::Null)?;}
        }else{
            let first=self.first_leg_score.unwrap();
            item.put("team",Value::Vector(vec![1.,0.]))?;
            item.put("score0",Value::Vector(vec![first[1],first[0]]))?;
            item.put("score1",Value::Vector(vec![score[1],score[0]]))?;
        }
        Ok(item)
    }
    pub fn qualified(&self,score:[f32;2])->Result<Option<u8>> {
        let item=self.item(score)?;
        if self.group.is_some() {return Ok(None);}
        Ok(crate::cup_completion::winner(&item,self.away_goals)?.map(|id|id as u8))
    }
    pub fn need_penalties(&self,score:[f32;2])->Result<bool> {
        self.validate()?;
        crate::cup_completion::need_penalties(&crate::cup_completion::Facts {
            part:self.part,part_count:self.part_count,group:self.group.is_some(),away_goals:self.away_goals,
            teams:[0,1],score,item:self.item(score)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn away_human_manager_facts_use_the_home_opponents_actual_prior_result() {
        let mut f=Fixture{round:"2".into(),part:1,part_count:2,away_goals:false,first_leg_score:Some([3.,1.]),group:None};
        assert!(!f.manager_facts_for(CupFamily::Domestic,0).unwrap().lost_first_match);
        assert!(f.manager_facts(CupFamily::Domestic).unwrap().lost_first_match);
        assert!(f.manager_facts_for(CupFamily::Domestic,2).is_err());
        f.round="group5".into();f.part=0;f.part_count=1;f.first_leg_score=None;
        f.group=Some(CupGroup::Matching{teams:4,played:5.,points:[10.,12.]});
        assert!(matches!(f.manager_facts_for(CupFamily::Continental,0).unwrap().group,
            Some(CupGroup::Matching{points:[12.,10.],..})));
    }
    #[test]
    fn second_leg_qualification_uses_logical_scores_and_actual_away_goals() {
        let mut f=Fixture {round:"2".into(),part:1,part_count:2,away_goals:true,first_leg_score:Some([1.,2.]),group:None};
        assert_eq!(f.qualified([2.,1.]).unwrap(),None);
        assert!(f.need_penalties([2.,1.]).unwrap());
        f.first_leg_score=Some([2.,3.]);
        assert_eq!(f.qualified([1.,0.]).unwrap(),Some(0));
        assert!(!f.need_penalties([1.,0.]).unwrap());
        f.away_goals=false;assert!(f.need_penalties([1.,0.]).unwrap());
        assert!(f.manager_facts(CupFamily::Domestic).unwrap().lost_first_match==false);
        f.first_leg_score=Some([3.,2.]);assert!(f.manager_facts(CupFamily::Domestic).unwrap().lost_first_match);
    }
    #[test]
    fn missing_prior_results_are_errors_and_first_legs_groups_do_not_trigger_penalties() {
        let mut f=Fixture {round:"2".into(),part:0,part_count:2,away_goals:false,first_leg_score:None,group:None};
        assert_eq!(f.qualified([4.,0.]).unwrap(),None);assert!(!f.need_penalties([0.,0.]).unwrap());
        f.part=1;assert!(f.validate().is_err());
        f.part=0;f.part_count=1;f.round="group0".into();assert!(f.validate().is_err());
        f.group=Some(CupGroup::NoMatchingGroup);assert!(!f.need_penalties([0.,0.]).unwrap());
        f.group=Some(CupGroup::Matching {teams:4,played:7.,points:[0.,0.]});assert!(f.validate().is_err());
    }
}
