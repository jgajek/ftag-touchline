//! Match accounting across sparse read-only observations. This is not a
//! resumable simulation checkpoint: manager facts and policy memory are separate.
use crate::{format::Result,simulation::State,simulation_metrics::{MetricBasis,TeamMetrics},draw_forecast::Generator,roster::Value};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
fn digest<T:Serialize>(v:&T)->Result<String>{Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))}
type Counters=[Vec<Vec<f64>>;2];
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {period:u8,time:f32,action:Generator,campaign:Generator,execution:String,draw:String,xp:Counters,persisted:[String;2]}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {epoch:String,basis:Option<MetricBasis>,origin:Option<String>,last:Anchor,xp:Option<[f64;2]>,unknown:Option<String>,binding:String}
#[derive(Serialize)]
pub struct Readout {
    pub original_basis_known:bool,
    pub positional_xp:Option<[f64;2]>,
    pub unavailable_reason:Option<String>,
    /// Original-to-current statistics remain valid after XP coverage is lost.
    /// XP is then null, never a fabricated zero.
    pub metrics:Option<[ObservedMetrics;2]>,
}
#[derive(Serialize)]
pub struct ObservedMetrics {
    pub goals_scored:f64,pub goals_conceded:f64,pub assists:f64,pub saves:f64,pub tackles:f64,
    pub positional_xp:Option<f64>,pub yellow_cards:f64,pub red_cards:f64,pub added_injury_days:f64,
    pub energy_spent:f64,pub shots:f64,pub opponent_shots:f64,pub opponent_corners:f64,
    pub players:Vec<crate::simulation_metrics::PlayerMetrics>,
}
impl ObservedMetrics {
    fn from_metrics(m:TeamMetrics,xp:Option<f64>)->Self {
        Self{goals_scored:m.goals_scored,goals_conceded:m.goals_conceded,assists:m.assists,saves:m.saves,tackles:m.tackles,
            positional_xp:xp,yellow_cards:m.yellow_cards,red_cards:m.red_cards,added_injury_days:m.added_injury_days,
            energy_spent:m.energy_spent,shots:m.shots,opponent_shots:m.opponent_shots,opponent_corners:m.opponent_corners,players:m.players}
    }
}
/// Accounting projection only. The absent manager, cup, AI and policy-memory
/// fields must not be treated as a valid simulation continuation.
pub fn accounting_state(scene:&crate::play_calculator::Scene,draw:&crate::draw_forecast::Snapshot,
    context:&crate::discipline::Captured)->Result<State> {
    let sides=match draw.human {[true,false]=>[0,1],[false,true]=>[1,0],_=>return Err("Match accounting requires one human club".into())};
    Ok(State{scene:scene.clone(),draw_snapshot:draw.clone(),contact_context:context.clone(),sides,
        zero_time_passes:0,native_ai_snapshot:None,manager_motivation:None,cup:None})
}
fn anchor(state:&State)->Result<Anchor>{
    if !matches!(state.sides,[0,1]|[1,0]) {return Err("Invalid ledger club orientation".into());}
    let clock=state.contact_context.turn_state.as_ref().ok_or("Missing ledger clock")?;clock.validate()?;
    state.draw_snapshot.validate()?;state.contact_context.campaign_generator.validate()?;
    let mut xp:[Vec<Vec<f64>>;2]=[vec![],vec![]];let mut persisted=[String::new(),String::new()];
    for side in 0..2 {
        let club=state.sides[side] as usize;
        let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing ledger roster")?;
        let mut values=vec![vec![];roster.players.len()];
        for man in roster.active.iter().chain(&roster.changed).chain(&roster.disabled) {
            let row=values.get_mut(man.manage_id as usize).ok_or("Invalid ledger player identity")?;
            if !row.is_empty() && row.len()!=man.class_exp.len() {return Err("Inconsistent ledger XP dimensions".into());}
            row.resize(man.class_exp.len(),0.);
            for (a,b) in row.iter_mut().zip(&man.class_exp) {
                if !b.is_finite() || *b<0. {return Err("Invalid ledger positional XP".into());}
                *a=f64::max(*a,*b as f64);
            }
        }
        let saved=roster.players.iter().map(|p|{
            match p.member("class_exp2") {
                // Native save_team creates class_exp2 even when every transferred
                // component is zero. Absence and an all-zero saved vector
                // both represent zero credited XP, not a missed positive award.
                Some(Value::Vector(v)) if v.iter().all(|x|x.is_finite() && *x>=0.)=>Ok((!v.iter().all(|x|*x==0.)).then_some(v)),
                None=>Ok(None),_=>Err("Invalid ledger persisted positional XP".into()),
            }
        }).collect::<Result<Vec<_>>>()?;
        persisted[club]=digest(&saved)?;xp[club]=values;
    }
    let time=state.contact_context.game.duration+clock.duration_base;
    if !time.is_finite() || time<0. {return Err("Invalid ledger time".into());}
    Ok(Anchor{period:clock.period,time,action:state.draw_snapshot.generator.clone(),campaign:state.contact_context.campaign_generator.clone(),execution:crate::match_execution::fingerprint(&state.contact_context)?,draw:digest(&state.draw_snapshot)?,xp,persisted})
}
fn descendant(before:&Generator,after:&Generator)->Result<()> {
    let count=after.index.wrapping_sub(before.index);
    if before.seed!=after.seed || count>1_000_000 {return Err("Ledger RNG epoch changed or rewound".into());}
    let mut replay=before.clone();for _ in 0..count {replay.next();}
    if &replay!=after {return Err("Ledger RNG state is not a continuation".into());}Ok(())
}
/// Strict initial planning-turn recognition. Nonzero or unrecognized captures
/// remain explicitly incomplete; a minute-zero label alone is insufficient.
fn kickoff(state:&State,a:&Anchor)->bool {
    let c=&state.contact_context;let t=c.turn_state.as_ref().unwrap();let side=c.active_team() as usize;
    a.period==1 && a.time==0. && t.duration_base==0. && !t.terminated && t.ball_age==0
        && t.skip==[false,false] && t.extra_points==[0,0] && !t.restart_active
        && state.draw_snapshot.history.iter().all(|n|*n== -1)
        && c.restarts[side].first_move && c.restarts[side].turns_remaining==t.actions_per_turn as f32
        && c.restarts[1-side].turns_remaining==0.
        && c.restarts[side].setup.as_ref().is_some_and(|s|s.initial_team as usize==side && c.restarts[side].ball_slot==s.kickoff_slot as i32)
        && c.restarts.iter().all(|r|!r.corner && !r.throw_in && !r.free_kick && !r.goal_kick && r.phase.is_none()
            && r.roster.as_ref().is_some_and(|r|r.score==0. && r.changed.is_empty() && r.disabled.is_empty()
                && r.players.iter().all(|p|p.member("class_exp2").is_none_or(|v|matches!(v,Value::Vector(v) if v.iter().all(|x|*x==0.))))))
        && a.xp.iter().flatten().flatten().all(|x|*x==0.)
}
impl Ledger {
    pub(crate) fn continuation_basis(&self,state:&State,fixture:&crate::live_fixture::Observation)
        ->Result<(MetricBasis,String,Option<[f64;2]>)> {
        self.readout(state)?;
        if self.epoch!=fixture.epoch(&state.contact_context,&state.draw_snapshot)? {
            return Err("Match accounting belongs to another scheduled fixture".into());
        }
        Ok((self.basis.clone().ok_or("Original match metric basis was not observed")?,
            self.origin.clone().ok_or("Missing original match accounting identity")?,self.xp))
    }
    fn seal(&mut self)->Result<()> {self.binding=digest(&(&self.epoch,&self.basis,&self.origin,&self.last,self.xp,&self.unknown))?;Ok(())}
    fn validate(&self)->Result<()> {
        if self.epoch.len()!=64 || self.basis.is_some()!=self.origin.is_some() || self.xp.is_some()!=self.unknown.is_none()
            || self.xp.is_some() && self.basis.is_none() || self.xp.is_some_and(|x|x.iter().any(|v|!v.is_finite() || *v<0.)) {
            return Err("Invalid match accounting ledger".into());
        }
        if self.binding!=digest(&(&self.epoch,&self.basis,&self.origin,&self.last,self.xp,&self.unknown))? {return Err("Match accounting ledger changed after capture".into());}
        self.last.action.validate()?;self.last.campaign.validate()?;Ok(())
    }
    /// Epoch must come from the observation bound to this exact state.
    pub fn observe(previous:Option<&Self>,state:&State,fixture:&crate::live_fixture::Observation)->Result<Self> {
        let epoch=fixture.epoch(&state.contact_context,&state.draw_snapshot)?;let next=anchor(state)?;
        if let Some(old)=previous {
            old.validate()?;
            if old.epoch==epoch {
                // Native second-half time restarts at 46 regardless of first-
                // half stoppage time. Compare time only within the same period.
                if next.period<old.last.period || next.period==old.last.period && next.time<old.last.time {return Err("Match accounting clock rewound".into());}
                descendant(&old.last.action,&next.action)?;descendant(&old.last.campaign,&next.campaign)?;
                if let Some(basis)=&old.basis {basis.validate_rosters(state)?;}
                let mut result=old.clone();
                if let Some(mut total)=old.xp {
                    let mut loss=None;
                    if next.period!=old.last.period {loss=Some("Missed positional XP transfer at a period boundary");}
                    else if next.persisted!=old.last.persisted {loss=Some("Positional XP was saved between observations");}
                    else {
                        for club in 0..2 {
                            if next.xp[club].len()!=old.last.xp[club].len() {return Err("Ledger roster changed".into());}
                            for (before,after) in old.last.xp[club].iter().zip(&next.xp[club]) {
                                if !before.is_empty() && before.len()!=after.len() {loss=Some("Positional XP cohort was reloaded between observations");break;}
                                for (i,value) in after.iter().enumerate() {
                                    let previous=before.get(i).copied().unwrap_or(0.);
                                    if *value<previous {loss=Some("Positional XP counter reset between observations");break;}
                                    total[club]+=value-previous;
                                }
                            }
                        }
                    }
                    if let Some(reason)=loss {result.xp=None;result.unknown=Some(reason.into());}else{result.xp=Some(total);}
                }
                result.last=next;result.seal()?;return Ok(result);
            }
        }
        let known=kickoff(state,&next);
        let mut result=Self{epoch,basis:if known {Some(MetricBasis::capture(state)?)}else{None},
            origin:if known {Some(digest(&(fixture,&state.draw_snapshot))?)}else{None},last:next,
            xp:known.then_some([0.;2]),unknown:(!known).then(||"Original kickoff was not observed".into()),binding:String::new()};
        result.seal()?;Ok(result)
    }
    pub fn readout(&self,state:&State)->Result<Readout> {
        self.validate()?;
        if digest(&anchor(state)?)?!=digest(&self.last)? {return Err("Match accounting readout is stale".into());}
        let metrics=match &self.basis {
            Some(b)=>{let [a,c]=b.between(state)?;Some([ObservedMetrics::from_metrics(a,self.xp.map(|x|x[0])),
                ObservedMetrics::from_metrics(c,self.xp.map(|x|x[1]))])},None=>None,
        };
        Ok(Readout{original_basis_known:self.basis.is_some(),positional_xp:self.xp,unavailable_reason:self.unknown.clone(),metrics})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn state()->State {serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()}
    fn observation(s:&State)->crate::live_fixture::Observation {
        use crate::live_fixture::{Club,Date,Raw,Observation};
        let clubs=s.contact_context.restarts.each_ref().map(|r|{
            let r=r.roster.as_ref().unwrap();let field=|key|&r.team_fields.iter().find(|(k,_)|k==key).unwrap().1;
            Club{country:field("country").text().unwrap().into(),id:field("id").number().unwrap() as u32}
        });
        let setup=if s.sides==[0,1] {clubs}else{[clubs[1].clone(),clubs[0].clone()]};
        Observation::capture(Raw{competition:"amateur".into(),match_tour:Value::Number(0.),date:Date{year:2027,month:1,day:2},setup,cup:None},&s.contact_context).unwrap()
    }
    fn observe(old:Option<&Ledger>,s:&State)->Ledger {Ledger::observe(old,s,&observation(s)).unwrap()}
    fn json(v:impl Serialize)->serde_json::Value {serde_json::to_value(v).unwrap()}
    #[test]
    fn sparse_same_period_captures_count_xp_once_and_preserve_original_metrics() {
        let mut s=state();let initial=s.clone();let first=observe(None,&s);
        assert!(first.basis.is_some());assert_eq!(first.xp,Some([0.;2]));
        s.contact_context.game.duration=12.;s.draw_snapshot.generator.next();s.contact_context.campaign_generator.next();
        let r=s.contact_context.restarts[0].roster.as_mut().unwrap();r.active[0].class_exp[0]+=2.5;
        r.changed.push(r.active[0].clone());r.active[0].energy-=9.;r.score+=1.;
        let later=observe(Some(&first),&s);assert_eq!(later.xp,Some([2.5,0.]));
        let repeated=observe(Some(&later),&s);assert_eq!(repeated.binding,later.binding);
        let mut expected=crate::simulation_metrics::between(&initial,&s).unwrap();expected[0].positional_xp=2.5;
        assert_eq!(json(repeated.readout(&s).unwrap().metrics.unwrap()),json(expected));
        let roundtrip:Ledger=serde_json::from_value(json(&later)).unwrap();assert_eq!(json(roundtrip.readout(&s).unwrap()),json(later.readout(&s).unwrap()));
    }
    #[test]
    fn missed_halftime_keeps_starting_basis_and_marks_xp_unknown() {
        let mut s=state();s.contact_context.restarts[0].roster.as_mut().unwrap().players[0].put("trauma_recover",Value::Number(7.)).unwrap();
        let initial=s.clone();let first=observe(None,&s);
        let r=s.contact_context.restarts[0].roster.as_mut().unwrap();r.players[0].put("trauma_recover",Value::Number(4.)).unwrap();r.players[1].put("trauma_recover",Value::Number(5.)).unwrap();
        s.contact_context.restarts.swap(0,1);s.sides.swap(0,1);s.draw_snapshot.human.swap(0,1);
        let t=s.contact_context.turn_state.as_mut().unwrap();t.period=2;t.duration_base=46.;
        let later=observe(Some(&first),&s);let read=later.readout(&s).unwrap();assert!(read.original_basis_known);assert!(read.positional_xp.is_none());
        let metrics=read.metrics.unwrap();assert_eq!(metrics[0].added_injury_days,5.);assert_eq!(json(&metrics)[0]["positional_xp"],serde_json::Value::Null);
        let expected=crate::simulation_metrics::between(&initial,&s).unwrap();assert_eq!(metrics[0].energy_spent,expected[0].energy_spent);
        let repeated=observe(Some(&later),&s);assert!(repeated.xp.is_none());
    }
    #[test]
    fn field_save_and_counter_reset_do_not_fabricate_complete_xp() {
        let mut s=state();let first=observe(None,&s);
        let r=s.contact_context.restarts[0].roster.as_mut().unwrap();r.active[0].class_exp[0]=3.;
        let prefix=observe(Some(&first),&s);assert_eq!(prefix.xp,Some([3.,0.]));
        let r=s.contact_context.restarts[0].roster.as_mut().unwrap();r.active[0].class_exp[0]=0.;
        let reset=observe(Some(&prefix),&s);assert!(reset.xp.is_none());assert!(reset.unknown.unwrap().contains("counter reset"));
        let mut saved=s.clone();saved.contact_context.restarts[0].roster.as_mut().unwrap().players[0].put("class_exp2",Value::Vector(vec![3.;4])).unwrap();
        let reset=observe(Some(&prefix),&saved);assert!(reset.xp.is_none());assert!(reset.unknown.unwrap().contains("saved"));
    }
    #[test]
    fn late_start_stale_state_and_tampered_or_rewound_ledgers_are_rejected() {
        let mut s=state();let first=observe(None,&s);
        s.contact_context.game.duration=1.;let late=observe(None,&s);assert!(late.basis.is_none());assert!(late.readout(&s).unwrap().metrics.is_none());
        assert!(first.readout(&s).is_err());
        let later=observe(Some(&first),&s);assert!(Ledger::observe(Some(&later),&state(),&observation(&state())).is_err());
        let mut tampered=later.clone();tampered.xp=Some([999.,0.]);assert!(tampered.readout(&s).is_err());
        let mut other=s.clone();other.draw_snapshot.generator.words[0]^=1;
        assert!(Ledger::observe(Some(&later),&other,&observation(&other)).is_err());
        let mut changed=s;changed.contact_context.restarts[0].roster.as_mut().unwrap().active[0].energy-=1.;
        assert!(later.readout(&changed).is_err());
    }
    #[test]
    fn creating_zero_saved_xp_vectors_does_not_lose_coverage() {
        let mut s=state();let first=observe(None,&s);
        for r in &mut s.contact_context.restarts {
            let roster=r.roster.as_mut().unwrap();
            for man in &roster.active {roster.players[man.manage_id as usize].put("class_exp2",Value::Vector(vec![0.;man.class_exp.len()])).unwrap();}
        }
        s.contact_context.restarts[0].roster.as_mut().unwrap().active[0].class_exp[0]=2.;
        let later=observe(Some(&first),&s);assert_eq!(later.xp,Some([2.,0.]));assert!(later.unknown.is_none());
    }
    #[test]
    fn minute_zero_label_alone_cannot_establish_original_kickoff() {
        for variant in 0..5 {
            let mut s=state();
            match variant {
                0=>s.contact_context.restarts[0].first_move=false,
                1=>s.draw_snapshot.history[0]=42,
                2=>s.contact_context.turn_state.as_mut().unwrap().ball_age=1,
                3=>s.contact_context.restarts[0].roster.as_mut().unwrap().active[0].class_exp[0]=1.,
                _=>s.contact_context.restarts[0].roster.as_mut().unwrap().players[0].put("class_exp2",Value::Vector(vec![1.;4])).unwrap(),
            }
            let ledger=observe(None,&s);assert!(ledger.basis.is_none(),"variant {variant}");assert!(ledger.xp.is_none());
        }
    }
    #[test]
    fn projected_accounting_orientation_follows_human_club_and_is_not_a_checkpoint() {
        let s=state();let projection=accounting_state(&s.scene,&s.draw_snapshot,&s.contact_context).unwrap();assert_eq!(projection.sides,[0,1]);
        let mut draw=s.draw_snapshot.clone();draw.human=[false,true];assert_eq!(accounting_state(&s.scene,&draw,&s.contact_context).unwrap().sides,[1,0]);
        draw.human=[true,true];assert!(accounting_state(&s.scene,&draw,&s.contact_context).is_err());
        assert!(projection.native_ai_snapshot.is_none());assert!(projection.manager_motivation.is_none());
    }
    #[test]
    fn complete_live_basis_builds_scoped_second_half_checkpoint_only() {
        let mut s=state();let start=observe(None,&s);
        let t=s.contact_context.turn_state.as_mut().unwrap();t.period=2;t.duration_base=46.;
        let current=observe(Some(&start),&s);let fixture=observation(&s);
        let rules=crate::simulation::Rules::default();
        let plan=crate::match_policy::Policy{label:"Live scope".into(),policy:rules.policies[0].clone(),objectives:rules.objectives[0],management:rules.management[0]};
        let frame=crate::match_checkpoint::Checkpoint::capture_live_comparison(&s,&current,&fixture,&rules,&plan,Default::default()).unwrap();
        frame.restore_for(&s,&plan).unwrap();assert!(frame.whole_metrics(&s,[0.;2]).is_err());
        assert!(matches!(frame.comparison_metrics(&s,[1.,2.]).unwrap().xp_scope,crate::match_checkpoint::XpScope::ContinuationOnly));
        let early=state();let early_ledger=observe(None,&early);
        assert!(crate::match_checkpoint::Checkpoint::capture_live_comparison(&early,&early_ledger,&observation(&early),&rules,&plan,Default::default()).is_err());
        let mut incomplete=s.clone();incomplete.native_ai_snapshot=None;
        assert!(crate::match_checkpoint::Checkpoint::capture_live_comparison(&incomplete,&current,&fixture,&rules,&plan,Default::default()).is_err());
        let late=observe(None,&s);
        assert!(crate::match_checkpoint::Checkpoint::capture_live_comparison(&s,&late,&fixture,&rules,&plan,Default::default()).is_err());
    }

    #[test]
    fn halftime_clock_reset_after_stoppage_preserves_original_basis() {
        let mut s=state();let first=observe(None,&s);s.contact_context.game.duration=49.;
        let stoppage=observe(Some(&first),&s);
        let t=s.contact_context.turn_state.as_mut().unwrap();t.period=2;t.duration_base=46.;s.contact_context.game.duration=0.;
        let second=observe(Some(&stoppage),&s);let read=second.readout(&s).unwrap();
        assert!(read.original_basis_known);assert!(read.positional_xp.is_none());assert!(read.metrics.is_some());
        let mut rewind=s.clone();rewind.contact_context.turn_state.as_mut().unwrap().period=1;
        assert!(Ledger::observe(Some(&second),&rewind,&observation(&rewind)).is_err());
    }

}
