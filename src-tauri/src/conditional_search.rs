//! Allocate search work at the current decision without changing valuation or RNG.
use crate::{discipline::Captured,format::Result};
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Condition {Trailing,NotAhead}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionalSearch {
    pub after_minute:u8,pub when:Condition,
    pub beam_width:usize,pub max_actions:usize,pub replay_budget:usize,
}
impl ConditionalSearch {
    pub fn validate(self)->Result<()> {
        if self.after_minute>91 || !(1..=12).contains(&self.beam_width)
            || !(1..=8).contains(&self.max_actions) || !(1..=1500).contains(&self.replay_budget) {
            return Err("Invalid conditional search limits".into());
        }
        Ok(())
    }
    pub fn active(self,c:&Captured,team:u8)->Result<bool> {
        self.validate()?;
        if team>1 {return Err("Invalid conditional search team".into());}
        let clock=c.turn_state.as_ref().ok_or("Conditional search requires a captured clock")?;
        clock.validate()?;
        let score=|i:usize|c.restarts[i].roster.as_ref().map(|r|r.score).filter(|s|s.is_finite()).ok_or("Conditional search requires both scores");
        let lead=score(team as usize)?-score(1-team as usize)?;
        Ok(!clock.terminated && c.game.duration+clock.duration_base>=self.after_minute as f32
            && match self.when {Condition::Trailing=>lead<0.,Condition::NotAhead=>lead<=0.})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{score_tactics::ScoreTactics,turn_search::{Options,Priority}};
    #[test]
    fn conditional_work_tracks_scores_sides_clock_and_preserves_the_leading_style() {
        let mut c=crate::simulation::tests::fixture().contact_context;
        c.game.duration=14.;let clock=c.turn_state.as_mut().unwrap();clock.period=2;clock.duration_base=46.;
        let rule=ConditionalSearch{after_minute:60,when:Condition::NotAhead,beam_width:3,max_actions:5,replay_budget:128};
        let options=Options{conditional_search:Some(rule),score_tactics:Some(ScoreTactics{after_minute:60,minimum_lead:1,priority:Priority::Energy}),..Default::default()};
        for score in [[0.,0.],[0.,1.],[1.,0.]] {
            c.restarts[0].roster.as_mut().unwrap().score=score[0];c.restarts[1].roster.as_mut().unwrap().score=score[1];
            let before=serde_json::to_vec(&c).unwrap();
            for side in 0..2 {
                let effective=options.effective(&c,side).unwrap();let lead=score[side as usize]-score[1-side as usize];
                assert_eq!(effective.priority,if lead>0. {Priority::Energy}else{Priority::Balanced});
                assert_eq!((effective.beam_width,effective.max_actions,effective.replay_budget),
                    if lead<=0. {(3,5,128)}else{(options.beam_width,options.max_actions,options.replay_budget)});
            }
            assert_eq!(serde_json::to_vec(&c).unwrap(),before);
        }
        c.game.duration=13.;assert!(!rule.active(&c,0).unwrap());c.game.duration=14.;
        c.turn_state.as_mut().unwrap().terminated=true;assert!(!rule.active(&c,0).unwrap());
    }
    #[test]
    fn rejects_invalid_limits_and_incomplete_context() {
        let valid=ConditionalSearch{after_minute:60,when:Condition::Trailing,beam_width:3,max_actions:5,replay_budget:128};
        for invalid in [ConditionalSearch{after_minute:92,..valid},ConditionalSearch{beam_width:0,..valid},
            ConditionalSearch{max_actions:9,..valid},ConditionalSearch{replay_budget:1501,..valid}] {assert!(invalid.validate().is_err());}
        let mut c=crate::simulation::tests::fixture().contact_context;c.turn_state=None;
        assert!(valid.active(&c,0).is_err());assert!(valid.active(&c,2).is_err());
        let mut value=serde_json::to_value(valid).unwrap();value["priority"]=serde_json::json!("win");
        assert!(serde_json::from_value::<ConditionalSearch>(value).is_err());
    }
}
