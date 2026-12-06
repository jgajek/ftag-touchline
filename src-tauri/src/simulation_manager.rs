//! Searchable human manager heuristics, executed through native bench choices.
//! These are strategy preferences, not alterations to substitution mechanics.
use crate::{discipline::Captured, draw_forecast::Snapshot, format::Result,
    play_calculator::Scene, substitution_decisions::{self, Choice}};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ReserveChoice {#[default] Energy,Quality,Development}
impl ReserveChoice {fn is_energy(&self)->bool {*self==Self::Energy}}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Policy {
    #[default]
    Tactical,
    Preserve,
    Rest { earliest_minute: u8, below_energy: u8, minimum_gain: u8,
        #[serde(default,skip_serializing_if="ReserveChoice::is_energy")] reserve_choice:ReserveChoice },
    TacticalRest { earliest_minute: u8, below_energy: u8, minimum_gain: u8,
        #[serde(default,skip_serializing_if="ReserveChoice::is_energy")] reserve_choice:ReserveChoice },
}
impl Policy {
    pub fn reserve_choice(self)->ReserveChoice {
        match self {Self::Rest{reserve_choice,..}|Self::TacticalRest{reserve_choice,..}=>reserve_choice,_=>ReserveChoice::Energy}
    }
    pub(crate) fn alternate_reserve_choice(self)->Option<Self> {
        let alternate=match self.reserve_choice() {ReserveChoice::Energy=>ReserveChoice::Quality,ReserveChoice::Quality|ReserveChoice::Development=>ReserveChoice::Energy};
        match self {
            Self::Rest{earliest_minute,below_energy,minimum_gain,..}=>Some(Self::Rest{earliest_minute,below_energy,minimum_gain,reserve_choice:alternate}),
            Self::TacticalRest{earliest_minute,below_energy,minimum_gain,..}=>Some(Self::TacticalRest{earliest_minute,below_energy,minimum_gain,reserve_choice:alternate}),
            _=>None,
        }
    }
    /// Add timing while preserving the incumbent's ordinary substitution rules.
    pub(crate) fn rest_overlay(self)->Option<Self> {
        match self {
            Self::Tactical=>Some(Self::TacticalRest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()}),
            Self::Preserve=>Some(Self::Rest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()}),
            _=>None,
        }
    }
    /// Add later rest without suppressing an incumbent timed request.
    pub(crate) fn late_rest_overlay(self)->Option<Self> {
        match self {
            Self::Tactical=>Some(Self::TacticalRest{earliest_minute:60,below_energy:65,minimum_gain:10,reserve_choice:Default::default()}),
            Self::Preserve=>Some(Self::Rest{earliest_minute:60,below_energy:65,minimum_gain:10,reserve_choice:Default::default()}),
            _=>None,
        }
    }
    /// Allocation cue only: native legality and energy relief, without quality
    /// scoring, forecasting, generator draws or retaining a future match state.
    pub(crate) fn rest_opportunity(self,scene:&Scene,c:&Captured,team:u8)->Result<bool> {
        self.validate()?;
        let (earliest_minute,below_energy,minimum_gain)=match self {
            Self::Rest{earliest_minute,below_energy,minimum_gain,..}
            |Self::TacticalRest{earliest_minute,below_energy,minimum_gain,..}=>(earliest_minute,below_energy,minimum_gain),
            _=>return Ok(false),
        };
        if team>1{return Err("Invalid human manager team".into());}
        match c.manual_changes_allowed {Some(true)=>(),Some(false)=>return Ok(false),None=>return Err("Human manager access was not captured".into())}
        let time=c.turn_state.as_ref().ok_or("Missing manager match clock")?;
        if c.game.duration+time.duration_base<earliest_minute as f32 || substitution_decisions::saved_only(c)? {return Ok(false);}
        let roster=c.restarts[team as usize].roster.as_ref().ok_or("Missing manager roster")?;
        if roster.active.iter().any(|m|m.injured) {return Ok(false);}
        if !roster.active.iter().any(|m|m.energy<below_energy as f32 && scene.players.iter().any(|p|p.id==m.field_id && !p.is_goalkeeper())) {return Ok(false);}
        for choice in substitution_decisions::choices(c,team)? {
            let outgoing=roster.active.iter().find(|m|m.manage_id as usize==choice.outgoing).ok_or("Missing outgoing manager player")?;
            if outgoing.energy>=below_energy as f32 || scene.players.iter().find(|p|p.id==outgoing.field_id).is_none_or(|p|p.is_goalkeeper()) {continue;}
            if roster.players[choice.incoming].required("energy")?.number()? - outgoing.energy>=minimum_gain as f32 {return Ok(true);}
        }
        Ok(false)
    }
    pub fn validate(self) -> Result<()> {
        if let Self::Rest { earliest_minute, below_energy, minimum_gain,.. }
            | Self::TacticalRest { earliest_minute, below_energy, minimum_gain,.. } = self {
            if earliest_minute > 91 || below_energy > 100 || minimum_gain > 100 {
                return Err("Invalid human substitution policy thresholds".into());
            }
        }
        Ok(())
    }
    /// Keep forced injury replacement available even when healthy players rest.
    pub(crate) fn allows(self, c: &Captured, choice: &Choice) -> bool {
        matches!(self,Self::Tactical|Self::TacticalRest{..}) || c.restarts[choice.team as usize].roster.as_ref()
            .and_then(|r| r.active.iter().find(|m| m.manage_id as usize == choice.outgoing))
            .is_some_and(|m| m.injured)
    }
    /// Rest heuristics first choose the largest energy relief, then the native
    /// formation score for the outgoing player's base role. Score trials use
    /// an isolated planning generator. No learned class is changed implicitly.
    pub(crate) fn request(self, scene: &Scene, c: &Captured, draws: &Snapshot, team: u8) -> Result<Option<Choice>> {
        self.validate()?;
        let (earliest_minute,below_energy,minimum_gain)=match self {
            Self::Rest { earliest_minute, below_energy, minimum_gain,.. }
            | Self::TacticalRest { earliest_minute, below_energy, minimum_gain,.. } =>(earliest_minute,below_energy,minimum_gain),
            _=>return Ok(None),
        };
        if team > 1 { return Err("Invalid human manager team".into()); }
        match c.manual_changes_allowed {
            Some(true) => (),
            Some(false) => return Ok(None),
            None => return Err("Human manager access was not captured".into()),
        }
        let time = c.turn_state.as_ref().ok_or("Missing manager match clock")?;
        if c.game.duration + time.duration_base < earliest_minute as f32 { return Ok(None); }
        if substitution_decisions::saved_only(c)? { return Ok(None); }
        let roster = c.restarts[team as usize].roster.as_ref().ok_or("Missing manager roster")?;
        // Leave the existing forced-injury choices available before spending
        // any remaining bench allowance on voluntary rest.
        if roster.active.iter().any(|m| m.injured) { return Ok(None); }
        let parameters = crate::formation::ScoreParameters {
            match_id: roster.match_id.clone().ok_or("Missing manager competition")?, ..Default::default()
        };
        #[cfg(feature="manager-duty-research")]
        let mode = crate::simulation_manager_duties::mode();
        #[cfg(feature="manager-duty-research")]
        let parameters = if mode==2 { crate::simulation_manager_duties::parameters(c,team,parameters)? } else { parameters };
        #[cfg(feature="manager-duty-research")]
        let slot_parameters=if mode==5 {Some(crate::simulation_manager_duties::parameters(c,team,parameters.clone())?)}else{None};
        #[cfg(feature="manager-duty-research")]
        let mut slot_planning=draws.generator.clone();
        #[cfg(feature="manager-duty-research")]
        let mut slot_scores=BTreeMap::new();
        #[cfg(feature="manager-duty-research")]
        let mut outgoing_scores = BTreeMap::new();
        #[cfg(feature="manager-duty-research")]
        let mut audit = vec![];
        #[cfg(feature="manager-duty-research")]
        let mut incoming_choices = vec![];
        let mut planning = draws.generator.clone();
        let mut scores = BTreeMap::new();
        let mut quality_choices=Vec::new();
        let mut best: Option<(f32, f32, Choice)> = None;
        for choice in substitution_decisions::choices(c, team)? {
            let outgoing = roster.active.iter().find(|m| m.manage_id as usize == choice.outgoing)
                .ok_or("Missing outgoing manager player")?;
            if outgoing.injured || outgoing.energy >= below_energy as f32
                || scene.players.iter().find(|p| p.id == outgoing.field_id).is_none_or(|p| p.is_goalkeeper()) {
                continue;
            }
            let incoming = &roster.players[choice.incoming];
            let gain = incoming.required("energy")?.number()? - outgoing.energy;
            if gain < minimum_gain as f32 { continue; }
            if !scores.contains_key(&choice.incoming) {
                let score = crate::formation::evaluate(incoming, &parameters,
                    crate::formation::ScoreOptions { repair: true, ban: true, ..Default::default() },
                    None, &mut planning, &mut vec![])?.score;
                scores.insert(choice.incoming, score);
            }
            let role = roster.players[choice.outgoing].basic_class()?;
            let quality = scores[&choice.incoming][role];
            quality_choices.push((choice.clone(),gain,quality));
            let (primary,secondary) = (gain,quality);
            #[cfg(feature="manager-duty-research")]
            let (primary,secondary) = {
                if !outgoing_scores.contains_key(&choice.outgoing) {
                    let mut player=roster.players[choice.outgoing].clone();
                    player.put("energy",crate::roster::Value::Number(outgoing.energy as f64))?;
                    // This diagnostic must not consume incoming trial-scoring draws.
                    let mut isolated=draws.generator.clone();
                    let score=crate::formation::evaluate(&player,&parameters,
                        crate::formation::ScoreOptions{repair:true,ban:true,..Default::default()},
                        None,&mut isolated,&mut vec![])?.score;
                    outgoing_scores.insert(choice.outgoing,score);
                }
                let delta=quality-outgoing_scores[&choice.outgoing][role];
                let destination_role=if mode>=4 {Some(crate::simulation_manager_duties::destination_role(roster,choice.outgoing)?)}else{None};
                let destination_quality=if let Some(destination)=destination_role {
                    if let Some(parameters)=&slot_parameters {
                        if !slot_scores.contains_key(&choice.incoming) {
                            let score=crate::formation::evaluate(incoming,parameters,
                                crate::formation::ScoreOptions{repair:true,ban:true,..Default::default()},
                                None,&mut slot_planning,&mut vec![])?.score;
                            slot_scores.insert(choice.incoming,score);
                        }
                        Some(slot_scores[&choice.incoming][destination])
                    }else{Some(scores[&choice.incoming][destination])}
                }else{None};
                audit.push(serde_json::json!({"choice":choice,"energy_gain":gain,"incoming_quality":quality,
                    "outgoing_quality":outgoing_scores[&choice.outgoing][role],"role_gain":delta,
                    "basic_role":role,"destination_role":destination_role,"destination_quality":destination_quality}));
                if mode>=3 {incoming_choices.push(crate::simulation_manager_duties::Candidate{
                    choice:choice.clone(),gain,quality:destination_quality.unwrap_or(quality)});}
                if mode==0 || mode>=3 {(primary,secondary)} else {(delta,gain)}
            };
            if best.as_ref().is_none_or(|(g, q, _)| primary > *g || primary == *g && secondary > *q) {
                best = Some((primary, secondary, choice));
            }
        }
        if let Some((_,_,reference))=&mut best {
            let mut candidate:Option<&(Choice,f32,f32)>=None;
            for choice in quality_choices.iter().filter(|c|c.0.outgoing==reference.outgoing) {
                if candidate.is_none_or(|b|choice.2>b.2 || choice.2==b.2 && choice.1>b.1) {candidate=Some(choice);}
            }
            let quality=&candidate.ok_or("Missing eligible quality reserve")?.0;
            if *quality!=*reference {crate::reserve_choice_opportunity::record();}
            if self.reserve_choice()==ReserveChoice::Quality {*reference=quality.clone();}
            if self.reserve_choice()==ReserveChoice::Development {
                let weights=crate::turn_search::development_weights(c,team as usize);
                let choice=quality_choices.iter().filter(|v| {
                    let best_quality=quality_choices.iter().filter(|q|q.0.outgoing==v.0.outgoing).map(|q|q.2).fold(0.,f32::max);
                    v.2>=best_quality*0.6 && roster.players[v.0.incoming].basic_class().ok()==roster.players[v.0.outgoing].basic_class().ok()
                        && weights[v.0.incoming]>weights[v.0.outgoing]+0.25
                }).max_by(|a,b|(weights[a.0.incoming]-weights[a.0.outgoing]).total_cmp(&(weights[b.0.incoming]-weights[b.0.outgoing])).then(a.2.total_cmp(&b.2)));
                let Some(choice)=choice else{crate::reserve_choice_opportunity::record();return Ok(None)};
                if *reference!=choice.0 {crate::reserve_choice_opportunity::record();}
                *reference=choice.0.clone();
            }
        }
        #[cfg(feature="manager-duty-research")]
        if mode>=3 {
            if let Some((_,_,choice))=&mut best {
                *choice=crate::simulation_manager_duties::within_outgoing(choice,&incoming_choices)
                    .ok_or("Missing eligible incoming duty candidate")?;
            }
        }
        #[cfg(feature="manager-duty-research")]
        if !audit.is_empty() {eprintln!("{}",serde_json::json!({"manager_duty":{"mode":mode,
            "minute":c.game.duration+time.duration_base,"team":team,"bump_ld":parameters.bump_ld,
            "bump_rd":parameters.bump_rd,"bump_head_play":parameters.bump_head_play,
            "selected":best.as_ref().map(|(_,_,c)|c),"candidates":audit}}));}
        Ok(best.map(|(_, _, choice)| choice))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::roster::Value;
    pub(crate) fn quality_candidates(scene:&mut Scene,c:&mut Captured,team:u8)->(Choice,Choice) {
        c.manual_changes_allowed=Some(true);
        let roster=c.restarts[team as usize].roster.as_ref().unwrap();
        let outgoing=roster.active.iter().find(|m|scene.players.iter().any(|p|p.id==m.field_id && !p.is_goalkeeper())).unwrap().manage_id as usize;
        let incoming:Vec<_>=substitution_decisions::choices(c,team).unwrap().into_iter().filter(|v|v.outgoing==outgoing).map(|v|v.incoming).take(2).collect();
        assert_eq!(incoming.len(),2);
        let roster=c.restarts[team as usize].roster.as_mut().unwrap();
        for (id,p) in roster.players.iter_mut().enumerate() {
            if !roster.active.iter().any(|m|m.manage_id as usize==id) {p.put("energy",Value::Number(0.)).unwrap();}
        }
        let mut energies=vec![];
        for m in &mut roster.active {
            m.energy=if m.manage_id as usize==outgoing {40.}else{100.};
            if let Some(runtime)=&mut m.runtime {runtime.values.put("energy",Value::Number(m.energy as f64)).unwrap();}
            energies.push((m.field_id,m.energy));
        }
        for (id,energy,attribute) in [(incoming[0],100.,1.),(incoming[1],95.,100.)] {
            let p=&mut roster.players[id];
            p.put("energy",Value::Number(energy)).unwrap();p.put("class",Value::Number(2.)).unwrap();
            p.put("class_star",Value::Number(1.)).unwrap();p.put("param",Value::Vector(vec![attribute;4])).unwrap();
            p.put("class2",Value::Object(vec![("a".into(),Value::Text("cm".into()))])).unwrap();
            p.put("skill",Value::Object(vec![("".into(),Value::Null),("".into(),Value::Null)])).unwrap();
        }
        for (id,energy) in energies {
            c.players.get_mut(&id).unwrap().energy=energy;
            scene.players.iter_mut().find(|p|p.id==id).unwrap().energy=energy as f64;
        }
        (Choice{team,outgoing,incoming:incoming[0]},Choice{team,outgoing,incoming:incoming[1]})
    }
    #[test]
    fn development_rotation_prefers_a_usable_young_reserve_and_rejects_a_weak_one() {
        let (mut scene,mut c,draws)=fixture();let (weak,strong)=quality_candidates(&mut scene,&mut c,0);
        let r=c.restarts[0].roster.as_mut().unwrap();
        let class=r.players[strong.outgoing].basic_class().unwrap();
        for p in &mut r.players {p.put("age",crate::roster::Value::Number(30.)).unwrap();}
        for id in [weak.incoming,strong.incoming] {
            r.players[id].put("class",crate::roster::Value::Number(class as f64)).unwrap();
            r.players[id].put("age",crate::roster::Value::Number(18.)).unwrap();
        }
        let policy=Policy::Rest{earliest_minute:46,below_energy:80,minimum_gain:0,reserve_choice:ReserveChoice::Development};
        let before=serde_json::to_vec(&(&scene,&c,&draws)).unwrap();
        assert_eq!(policy.request(&scene,&c,&draws,0).unwrap(),Some(strong.clone()));
        assert_eq!(serde_json::to_vec(&(&scene,&c,&draws)).unwrap(),before);
        c.restarts[0].roster.as_mut().unwrap().players[strong.incoming].put("age",crate::roster::Value::Number(30.)).unwrap();
        assert_ne!(policy.request(&scene,&c,&draws,0).unwrap(),Some(weak),"a weak youth option must not displace the usable reserve");
    }
    #[test]
    fn quality_preference_preserves_outgoing_legality_and_rng_with_a_real_score_disagreement() {
        let (mut scene,mut c,draws)=fixture();let (energy,quality)=quality_candidates(&mut scene,&mut c,0);
        let policy=Policy::Rest{earliest_minute:60,below_energy:65,minimum_gain:15,reserve_choice:ReserveChoice::Energy};
        let before=serde_json::to_vec(&(&scene,&c,&draws)).unwrap();
        let scope=crate::reserve_choice_opportunity::Scope::enter();
        assert_eq!(policy.request(&scene,&c,&draws,0).unwrap(),Some(energy));assert!(scope.seen());
        let alternate=policy.alternate_reserve_choice().unwrap();
        assert_eq!(alternate.request(&scene,&c,&draws,0).unwrap(),Some(quality.clone()));
        assert!(substitution_decisions::choices(&c,0).unwrap().contains(&quality));
        assert_eq!(serde_json::to_vec(&(&scene,&c,&draws)).unwrap(),before);
        assert!(serde_json::to_value(policy).unwrap().get("reserve_choice").is_none());
        assert_eq!(serde_json::to_value(alternate).unwrap()["reserve_choice"],"quality");
        assert_eq!(serde_json::from_value::<Policy>(serde_json::to_value(alternate).unwrap()).unwrap(),alternate);
        assert_eq!(alternate.alternate_reserve_choice(),Some(policy));
    }
    pub(crate) fn fixture() -> (Scene, Captured, Snapshot) {
        let mut s = crate::simulation::tests::fixture();
        let mut c = s.contact_context;
        c.manual_changes_allowed = Some(true);
        c.turn_state.as_mut().unwrap().period = 2;
        c.turn_state.as_mut().unwrap().duration_base = 46.;
        c.game.duration = 14.;
        let r = c.restarts[0].roster.as_mut().unwrap();
        r.active[1].energy = 40.;
        let field = r.active[1].field_id;
        r.active[1].runtime.as_mut().unwrap().values.put("energy", Value::Number(40.)).unwrap();
        c.players.get_mut(&field).unwrap().energy = 40.;
        s.scene.players.iter_mut().find(|p| p.id == field).unwrap().energy = 40.;
        for (i, p) in r.players.iter_mut().enumerate() {
            if !r.active.iter().any(|m| m.manage_id as usize == i) {
                p.put("energy", Value::Number(100.)).unwrap();
            }
        }
        (s.scene, c, s.draw_snapshot)
    }
    #[test]
    fn later_overlay_requires_its_own_opportunity_and_never_delays_existing_rest() {
        let (scene,mut c,draws)=fixture();
        let late=Policy::Tactical.late_rest_overlay().unwrap();
        assert!(matches!(late,Policy::TacticalRest{earliest_minute:60,below_energy:65,minimum_gain:10,..}));
        assert!(matches!(Policy::Preserve.late_rest_overlay().unwrap(),Policy::Rest{earliest_minute:60,below_energy:65,minimum_gain:10,..}));
        assert!(late.late_rest_overlay().is_none());
        assert!(Policy::Rest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()}.late_rest_overlay().is_none());
        c.game.duration=13.;assert!(Policy::Tactical.rest_overlay().unwrap().rest_opportunity(&scene,&c,0).unwrap());
        assert!(!late.rest_opportunity(&scene,&c,0).unwrap());
        c.game.duration=14.;let before=serde_json::to_value((&scene,&c,&draws)).unwrap();
        assert!(late.rest_opportunity(&scene,&c,0).unwrap());
        assert_eq!(serde_json::to_value((&scene,&c,&draws)).unwrap(),before);
    }
    #[test]
    fn rest_requests_are_timed_legal_and_do_not_advance_rng_or_mutate_inputs() {
        let (scene, mut c, draws) = fixture();
        let policy = Policy::Rest { earliest_minute: 60, below_energy: 65, minimum_gain: 15 ,reserve_choice:Default::default()};
        c.game.duration = 13.;
        assert!(policy.request(&scene, &c, &draws, 0).unwrap().is_none());
        c.game.duration = 14.;
        let before = serde_json::to_value((&scene, &c, &draws)).unwrap();
        let request = policy.request(&scene, &c, &draws, 0).unwrap().unwrap();
        assert_eq!(request.outgoing, 1);
        assert!(substitution_decisions::choices(&c, 0).unwrap().contains(&request));
        assert_eq!(serde_json::to_value((&scene, &c, &draws)).unwrap(), before);
        let published = substitution_decisions::preview(&scene, &c, &request).unwrap();
        assert!(!published.immediate);
        assert_eq!(published.contact_context.game.duration, c.game.duration);
        assert_eq!(serde_json::to_value(published.contact_context.campaign_generator).unwrap(),
            serde_json::to_value(c.campaign_generator).unwrap());
    }
    #[test]
    fn tactical_rest_preserves_ordinary_tactical_choices_and_uses_the_same_rest_request() {
        let (scene,c,draws)=fixture();
        let rest=Policy::Rest{earliest_minute:60,below_energy:65,minimum_gain:15,reserve_choice:Default::default()};
        let additive=Policy::TacticalRest{earliest_minute:60,below_energy:65,minimum_gain:15,reserve_choice:Default::default()};
        assert_eq!(additive.request(&scene,&c,&draws,0).unwrap(),rest.request(&scene,&c,&draws,0).unwrap());
        for choice in substitution_decisions::choices(&c,0).unwrap() {
            assert_eq!(additive.allows(&c,&choice),Policy::Tactical.allows(&c,&choice));
        }
        let mut earlier=c.clone();earlier.game.duration=13.;
        assert!(additive.request(&scene,&earlier,&draws,0).unwrap().is_none());
        assert!(Policy::TacticalRest{earliest_minute:92,below_energy:65,minimum_gain:15,reserve_choice:Default::default()}.validate().is_err());
        let encoded=serde_json::to_value(additive).unwrap();assert_eq!(encoded["mode"],"tactical_rest");
        assert_eq!(serde_json::from_value::<Policy>(encoded).unwrap(),additive);
    }
    #[test]
    fn rest_allocation_cue_needs_real_access_time_energy_and_a_legal_reserve() {
        let (scene,c,_)=fixture();let policy=Policy::Preserve.rest_overlay().unwrap();
        let before=serde_json::to_vec(&(&scene,&c)).unwrap();
        assert!(policy.rest_opportunity(&scene,&c,0).unwrap());
        assert_eq!(serde_json::to_vec(&(&scene,&c)).unwrap(),before);
        let mut no=c.clone();no.manual_changes_allowed=Some(false);assert!(!policy.rest_opportunity(&scene,&no,0).unwrap());
        no=c.clone();no.game.duration=0.;assert!(policy.rest_opportunity(&scene,&no,0).unwrap());
        let later=Policy::Rest{earliest_minute:75,below_energy:80,minimum_gain:10,reserve_choice:Default::default()};
        assert!(!later.rest_opportunity(&scene,&c,0).unwrap());
        no=c.clone();for p in &mut no.restarts[0].roster.as_mut().unwrap().players {p.put("energy",crate::roster::Value::Number(0.)).unwrap();}
        assert!(!policy.rest_opportunity(&scene,&no,0).unwrap());
        no=c.clone();no.restarts[0].roster.as_mut().unwrap().active[1].injured=true;
        assert!(!policy.rest_opportunity(&scene,&no,0).unwrap());
        assert!(Policy::Rest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()}.rest_overlay().is_none());
    }
    #[test]
    fn rest_commits_the_native_pending_choice_without_a_play_or_random_draw() {
        let (scene, c, draws) = fixture();
        let policy = Policy::Rest { earliest_minute: 60, below_energy: 65, minimum_gain: 15 ,reserve_choice:Default::default()};
        let expected = policy.request(&scene, &c, &draws, 0).unwrap().unwrap();
        let options = crate::turn_search::Options { beam_width: 1, max_actions: 1, replay_budget: 1, results: 1, ..Default::default() };
        let (s, d, next, step, cost) = crate::turn_search::simulation_decision(
            &scene, &draws, &c, &options, &Default::default(), true, policy).unwrap();
        assert_eq!(step.substitution_choice, Some(expected));
        assert_eq!(cost, 1);
        assert_eq!(next.game.duration, c.game.duration);
        assert_eq!(serde_json::to_value(d).unwrap(), serde_json::to_value(&draws).unwrap());
        assert_eq!(serde_json::to_value(&next.campaign_generator).unwrap(), serde_json::to_value(&c.campaign_generator).unwrap());
        assert_eq!(serde_json::to_value(s).unwrap(), serde_json::to_value(&scene).unwrap());
    }
    #[test]
    fn native_opponent_management_cannot_be_overridden() {
        let state = crate::simulation::tests::fixture();
        let mut rules = crate::simulation::Rules::default(); rules.management[1] = Policy::Preserve;
        assert!(crate::simulation::run(&state, &rules).err().unwrap().contains("Native opponent management"));
    }
    #[test]
    fn preserve_keeps_forced_injury_changes_and_rest_needs_fresher_reserves() {
        let (scene, mut c, draws) = fixture();
        let choice = substitution_decisions::choices(&c, 0).unwrap().into_iter().find(|x| x.outgoing == 1).unwrap();
        assert!(!Policy::Preserve.allows(&c, &choice));
        c.restarts[0].roster.as_mut().unwrap().active[1].injured = true;
        assert!(Policy::Preserve.allows(&c, &choice));
        c.restarts[0].roster.as_mut().unwrap().active[1].injured = false;
        for p in &mut c.restarts[0].roster.as_mut().unwrap().players { p.put("energy", Value::Number(40.)).unwrap(); }
        let policy = Policy::Rest { earliest_minute: 60, below_energy: 65, minimum_gain: 15 ,reserve_choice:Default::default()};
        assert!(policy.request(&scene, &c, &draws, 0).unwrap().is_none());
        assert!(Policy::Rest { earliest_minute: 92, below_energy: 65, minimum_gain: 15 ,reserve_choice:Default::default()}.validate().is_err());
        c.manual_changes_allowed = None;
        assert!(policy.request(&scene, &c, &draws, 0).err().unwrap().contains("not captured"));
    }
}
