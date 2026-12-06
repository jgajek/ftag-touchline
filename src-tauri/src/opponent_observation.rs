//! Descriptive evidence from a completed simulated opponent trajectory.
//! Attempts are not successes; an unobserved route is not an unavailable route.
use crate::simulation::Report;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone,Debug,PartialEq,Serialize)]
pub struct Actions {
    pub logical_team:u8,pub decisions:usize,pub shootout_decisions:usize,
    pub attempts:BTreeMap<String,usize>,pub last_period:u8,pub last_minute:f32,
}
pub struct Action<'a> {pub team:u8,pub period:u8,pub minute:f32,pub action:&'a str}
impl Actions {
    pub fn from_report(report:&Report,team:u8)->Option<Self> {
        Self::collect(report.complete,report.failure.is_some(),team,report.events.iter().map(|e|Action{
            team:e.team,period:e.period,minute:e.minute,action:&e.step.action}))
    }
    /// The public iterator form supports read-only analysis of frozen reports.
    /// Production callers use `from_report` on an evaluator-owned result.
    pub fn collect<'a>(complete:bool,failed:bool,team:u8,events:impl IntoIterator<Item=Action<'a>>)->Option<Self> {
        if !complete || failed || team>1 {return None;}
        let mut out=Self{logical_team:team,decisions:0,shootout_decisions:0,attempts:BTreeMap::new(),last_period:0,last_minute:0.};
        for e in events {
            if e.team!=team {continue;}
            if e.period>2 {out.shootout_decisions+=1;continue;}
            out.decisions+=1;*out.attempts.entry(e.action.into()).or_default()+=1;
            if e.period>out.last_period || e.period==out.last_period && e.minute>out.last_minute {
                out.last_period=e.period;out.last_minute=e.minute;
            }
        }
        Some(out)
    }
    /// Directly observed delivery/skill action only. A Cannon Shot alone does
    /// not prove long-pass or layoff delivery; carries do not identify a native
    /// flank-run combination. Zero is descriptive and must never veto a route.
    pub fn delivery_attempts(&self,route:&str)->Option<usize> {
        let action=match route {
            "far_pass"=>"longpass",
            r if r.starts_with("head_play")=>"cross",
            r if r.starts_with("cannon_kick")=>"layoff",
            r if r.starts_with("kick_forward")=>"nutmeg",
            _=>return None,
        };
        Some(self.attempts.get(action).copied().unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_sides_survive_halftime_and_shootouts_are_not_ai_attack_evidence() {
        let events=||vec![Action{team:0,period:1,minute:2.,action:"cross"},
            Action{team:1,period:1,minute:5.,action:"cannon"},Action{team:1,period:2,minute:55.,action:"cross"},
            Action{team:1,period:3,minute:90.,action:"penalty_aim"}];
        let p=Actions::collect(true,false,1,events()).unwrap();
        assert_eq!(p.decisions,2);assert_eq!(p.shootout_decisions,1);
        assert_eq!(p.last_period,2);assert_eq!(p.last_minute,55.);
        assert_eq!(p.delivery_attempts("head_play_super_l"),Some(1));
        assert_eq!(p.delivery_attempts("far_pass"),Some(0));
        assert_eq!(p.delivery_attempts("cannon_kick_l"),Some(0),"A finishing action does not prove a delivery combination");
        assert_eq!(p.delivery_attempts("flank_run_l"),None);
        assert!(Actions::collect(false,false,1,events()).is_none());
        assert!(Actions::collect(true,true,1,events()).is_none());
    }
}
