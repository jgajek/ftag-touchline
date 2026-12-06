//! Score/time conditions select a move style, never alter gameplay or RNG.
use crate::{discipline::Captured,format::Result,turn_search::{Options,Priority}};
use serde::{Deserialize,Serialize};
use std::borrow::Cow;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreTactics {pub after_minute:u8,pub minimum_lead:u8,pub priority:Priority}
impl ScoreTactics {
    pub fn validate(self)->Result<()> {
        if self.after_minute>91 || !(1..=10).contains(&self.minimum_lead) {return Err("Invalid score-dependent tactic thresholds".into());}
        Ok(())
    }
    pub fn active(self,c:&Captured,team:u8)->Result<bool> {
        self.validate()?;
        if team>1 {return Err("Invalid tactics team".into());}
        let clock=c.turn_state.as_ref().ok_or("Score-dependent tactics require a captured clock")?;
        clock.validate()?;
        let score=|i:usize|c.restarts[i].roster.as_ref().map(|r|r.score).filter(|s|s.is_finite()).ok_or("Score-dependent tactics require both scores");
        let lead=score(team as usize)?-score(1-team as usize)?;
        Ok(!clock.terminated && c.game.duration+clock.duration_base>=self.after_minute as f32 && lead>=self.minimum_lead as f32)
    }
}
impl Options {
    pub fn effective<'a>(&'a self,c:&Captured,team:u8)->Result<Cow<'a,Self>> {
        let style=self.score_tactics.map(|r|r.active(c,team)).transpose()?.unwrap_or(false);
        let search=self.conditional_search.map(|r|r.active(c,team)).transpose()?.unwrap_or(false);
        if !style && !search {return Ok(Cow::Borrowed(self));}
        let mut options=self.clone();
        if style {options.priority=self.score_tactics.unwrap().priority;}
        if search {let rule=self.conditional_search.unwrap();options.beam_width=rule.beam_width;options.max_actions=rule.max_actions;options.replay_budget=rule.replay_budget;}
        options.score_tactics=None;options.conditional_search=None;
        Ok(Cow::Owned(options))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rule_uses_current_physical_scores_clock_and_reverts_without_changing_inputs() {
        let s=crate::simulation::tests::fixture();let mut c=s.contact_context;
        c.game.duration=14.;c.turn_state.as_mut().unwrap().duration_base=46.;c.turn_state.as_mut().unwrap().period=2;
        c.restarts[0].roster.as_mut().unwrap().score=1.;c.restarts[1].roster.as_mut().unwrap().score=0.;
        let rule=ScoreTactics{after_minute:60,minimum_lead:1,priority:Priority::Energy};
        let options=Options{score_tactics:Some(rule),priority:Priority::Balanced,..Default::default()};
        let before=serde_json::to_vec(&c).unwrap();assert_eq!(options.effective(&c,0).unwrap().priority,Priority::Energy);
        assert_eq!(options.effective(&c,1).unwrap().priority,Priority::Balanced);
        assert_eq!(serde_json::to_vec(&c).unwrap(),before);
        c.game.duration=13.;assert_eq!(options.effective(&c,0).unwrap().priority,Priority::Balanced);
        c.game.duration=14.;c.restarts[1].roster.as_mut().unwrap().score=1.;
        assert_eq!(options.effective(&c,0).unwrap().priority,Priority::Balanced);
        c.restarts[0].roster.as_mut().unwrap().score=2.;assert!(rule.active(&c,0).unwrap());
        c.turn_state.as_mut().unwrap().terminated=true;assert!(!rule.active(&c,0).unwrap());
    }
    #[test]
    fn absent_rule_requires_no_extra_context_and_invalid_rules_are_rejected() {
        let mut c=crate::simulation::tests::fixture().contact_context;c.turn_state=None;
        assert!(matches!(Options::default().effective(&c,0).unwrap(),Cow::Borrowed(_)));
        for (after_minute,minimum_lead) in [(92,1),(60,0),(60,11)] {
            assert!(ScoreTactics{after_minute,minimum_lead,priority:Priority::Energy}.validate().is_err());
        }
        let options=Options{score_tactics:Some(ScoreTactics{after_minute:60,minimum_lead:1,priority:Priority::Energy}),..Default::default()};
        assert!(options.effective(&c,0).is_err());
    }
}
