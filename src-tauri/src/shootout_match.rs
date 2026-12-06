//! Offline shootout gameplay projection. Fixture eligibility is checked by the
//! caller; this module never turns a drawn league/group/first-leg game into a
//! knockout. It requires explicit native setup-team order at full time.
use crate::{format::Result, shootout::{Kick, Participant, Series},
            shootout_kick::{self, Experience}, simulation::State};
use serde::{Serialize,Deserialize};

#[derive(Clone,Serialize,Deserialize)]
pub struct Event {
    pub kick: Kick,
    pub club: u8,
    pub outcome: crate::shootout::Outcome,
    pub shooting_cell: u8,
    pub goalkeeper_cell: u8,
    pub accuracy_roll: u32,
    pub accuracy_threshold: f32,
    pub ai_raw: Vec<u32>,
    pub accuracy_raw: Vec<u32>,
    pub experience: Vec<Experience>,
}

pub struct Runner {
    state: State,
    series: Series,
    setup_sides: [u8; 2],
    human_side: u8,
    coin_raw: Vec<u32>,
    events: Vec<Event>,
    origin:Checkpoint,
}

/// Portable gameplay checkpoint. Resume reconstructs only the small series
/// controller and its draw ledger; it never repeats XP/stat callbacks or any
/// regulation action. Intermediate controller internals are not deserialized.
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    version:u8,
    setup_sides:[u8;2],
    clubs:[u8;2],
    human_club:u8,
    participants:[Vec<Participant>;2],
    regular_score:[u32;2],
    primary:crate::draw_forecast::Generator,
    private:crate::draw_forecast::Generator,
    events:Vec<Event>,
}

#[derive(Serialize)]
pub struct Report {
    pub state: State,
    /// Logical club order, like simulation::Report.score. Regular goals remain
    /// in state; shootout goals/saves never enter regular-goal/save metrics.
    pub penalty_score: [u32; 2],
    pub winner: Option<u8>,
    pub complete: bool,
    pub stop: String,
    pub coin_raw: Vec<u32>,
    pub events: Vec<Event>,
}

impl Runner {
    /// setup_sides maps native setup_team0/1 objects to CURRENT physical sides.
    /// Preserve this from kickoff/fixture initialization: logical human role
    /// or current pitch zero alone cannot identify the native coin-toss order.
    pub fn start(initial: &State, setup_sides: [u8; 2], human_club: u8) -> Result<Self> {
        if !matches!(setup_sides, [0,1] | [1,0])
            || !matches!(initial.sides, [0,1] | [1,0]) || human_club > 1 {
            return Err("Invalid shootout team mapping".into());
        }
        if !initial.contact_context.turn_state.as_ref().is_some_and(|t| t.terminated && t.period == 2) {
            return Err("Shootout requires completed regulation".into());
        }
        initial.draw_snapshot.validate()?;
        initial.native_ai_snapshot.as_ref().ok_or("Missing native shootout AI generator")?.validate()?;
        let mut teams = [vec![], vec![]];
        let mut score = [0; 2];
        for setup in 0..2 {
            let side = setup_sides[setup] as usize;
            let roster = initial.contact_context.restarts[side].roster.as_ref().ok_or("Missing shootout roster")?;
            if !roster.score.is_finite() || roster.score < 0. || roster.score.fract() != 0. || roster.score > 1_000_000. {
                return Err("Invalid shootout regulation score".into());
            }
            score[setup] = roster.score as u32;
            for man in &roster.active {
                let values = &man.runtime.as_ref().ok_or("Missing shootout runtime")?.values;
                let precision = values.required("param")?.required("prec")?.number()?;
                teams[setup].push(Participant {id:man.field_id, precision});
            }
        }
        let origin=Checkpoint {version:1,setup_sides,clubs:initial.sides,human_club,
            participants:teams.clone(),regular_score:score,primary:initial.draw_snapshot.generator.clone(),
            private:initial.native_ai_snapshot.as_ref().unwrap().generator.clone(),events:vec![]};
        let mut state = initial.clone();
        let mut coin_raw = vec![];
        let series = Series::start(&teams, score, &mut state.draw_snapshot.generator, &mut coin_raw)?;
        let human_side = state.sides.iter().position(|s| *s == human_club).unwrap() as u8;
        Ok(Self {state, series, setup_sides, human_side, coin_raw, events:vec![],origin})
    }
    pub fn checkpoint(&self)->Checkpoint {
        Checkpoint {events:self.events.clone(),..self.origin.clone()}
    }
    pub fn resume(initial:&State,checkpoint:&Checkpoint)->Result<Self> {
        if checkpoint.version!=1 || checkpoint.clubs!=initial.sides || checkpoint.events.len()>10_000 {
            return Err("Invalid shootout checkpoint version, mapping or length".into());
        }
        checkpoint.primary.validate()?;checkpoint.private.validate()?;
        let mut before=initial.clone();
        before.draw_snapshot.generator=checkpoint.primary.clone();
        before.native_ai_snapshot.as_mut().ok_or("Missing checkpoint AI generator")?.generator=checkpoint.private.clone();
        let mut runner=Self::start(&before,checkpoint.setup_sides,checkpoint.human_club)?;
        if runner.origin.participants!=checkpoint.participants || runner.origin.regular_score!=checkpoint.regular_score {
            return Err("Shootout checkpoint roster or regulation score changed".into());
        }
        let mut primary=runner.state.draw_snapshot.generator.clone();
        let mut private=checkpoint.private.clone();
        let weights=crate::penalty_advice::native_weights();
        for event in &checkpoint.events {
            let kick=runner.series.next().ok_or("Shootout checkpoint continues after a winner")?;
            if event.kick!=kick || event.club!=initial.sides[checkpoint.setup_sides[kick.team as usize] as usize]
                || event.shooting_cell>=6 || event.goalkeeper_cell>=6 {
                return Err("Invalid shootout checkpoint kick order or target".into());
            }
            let mut ai_raw=vec![];let mut accuracy_raw=vec![];
            let target=crate::penalty_advice::ai_select(&mut private,&weights,&mut ai_raw)?;
            let roll=primary.integer(100,&mut accuracy_raw);
            let side=checkpoint.setup_sides[kick.team as usize];
            let native_cell=if side==runner.human_side {event.goalkeeper_cell}else{event.shooting_cell};
            let threshold=crate::penalties::kick_chance(&initial.scene,kick.taker,event.shooting_cell)?;
            let outcome=if roll as f32>threshold {crate::shootout::Outcome::Miss}
                else if event.shooting_cell==event.goalkeeper_cell {crate::shootout::Outcome::Save}
                else {crate::shootout::Outcome::Goal};
            if event.ai_raw!=ai_raw || event.accuracy_raw!=accuracy_raw || native_cell!=target
                || event.accuracy_roll!=roll || event.accuracy_threshold!=threshold || event.outcome!=outcome {
                return Err("Shootout checkpoint does not match its retained RNG ledger".into());
            }
            // XP metadata feeds utility after resume, so validate it against
            // the native callback identities, success codes and award rules.
            let callbacks:Vec<_>=if outcome==crate::shootout::Outcome::Miss {vec![(kick.keeper,1)]}
                else{vec![(kick.taker,if outcome==crate::shootout::Outcome::Goal {2}else{0}),
                    (kick.keeper,if outcome==crate::shootout::Outcome::Goal {0}else{2})]};
            if event.experience.len()!=callbacks.len() {return Err("Invalid shootout XP callback count".into());}
            let mut check=initial.contact_context.clone();
            for (award,(id,success)) in event.experience.iter().zip(callbacks) {
                if award.player!=id || award.success!=success {return Err("Invalid shootout XP callback".into());}
                let position=check.players.get(&id).and_then(|p|p.start_position);
                let expected=crate::action_progress::experience(&mut check,id,"penalti",success,position)?;
                if award.grant!=expected {return Err("Invalid shootout XP award ledger".into());}
            }
            runner.series.record(outcome)?;
        }
        if primary!=initial.draw_snapshot.generator
            || private!=initial.native_ai_snapshot.as_ref().unwrap().generator {
            return Err("Shootout checkpoint generators do not match the current match state".into());
        }
        runner.state=initial.clone();runner.events=checkpoint.events.clone();runner.origin.events.clear();
        Ok(runner)
    }
    pub fn pending_events(checkpoint:&Checkpoint)->&[Event] {&checkpoint.events}
    pub fn complete(&self) -> bool { self.series.winner().is_some() }
    pub fn state(&self) -> &State { &self.state }
    pub fn events(&self) -> &[Event] { &self.events }
    pub fn setup_clubs(&self)->[u8;2] {self.setup_sides.map(|side|self.state.sides[side as usize])}

    /// Successful kicks advance both gameplay generators once; failed previews
    /// leave the runner unchanged. Calls can be split across work budgets.
    pub fn advance(&mut self) -> Result<()> {
        let setup_kick = self.series.next().ok_or("Shootout is already complete")?;
        let mut physical_kick = setup_kick.clone();
        physical_kick.team = self.setup_sides[setup_kick.team as usize];
        let resolved = shootout_kick::play(&self.state.scene, &self.state.contact_context,
            &self.state.draw_snapshot, &self.state.native_ai_snapshot.as_ref().unwrap().generator,
            &physical_kick, self.human_side)?;
        let mut series = self.series.clone();
        series.record(resolved.outcome)?;
        let mut context = resolved.contact_context;
        if series.winner().is_some() {
            // Native terminate_cleanup removes the last choice quota. No
            // ordinary end-turn restart, clock advance or recovery occurs.
            for r in &mut context.restarts { r.turns_remaining = 0.; }
        }
        self.events.push(Event {
            club:self.state.sides[physical_kick.team as usize], kick:setup_kick,
            outcome:resolved.outcome, shooting_cell:resolved.shooting_cell,
            goalkeeper_cell:resolved.goalkeeper_cell, accuracy_roll:resolved.accuracy_roll,
            accuracy_threshold:resolved.accuracy_threshold, ai_raw:resolved.ai_raw,
            accuracy_raw:resolved.accuracy_raw, experience:resolved.experience,
        });
        self.state.contact_context = context;
        self.state.draw_snapshot = resolved.draw_snapshot;
        self.state.native_ai_snapshot.as_mut().unwrap().generator = resolved.ai_generator;
        self.series = series;
        Ok(())
    }
    pub fn into_report(self) -> Report {
        let mut penalty_score = [0; 2];
        for setup in 0..2 {
            penalty_score[self.state.sides[self.setup_sides[setup] as usize] as usize] = self.series.score()[setup];
        }
        let winner = self.series.winner().map(|setup| self.state.sides[self.setup_sides[setup as usize] as usize]);
        Report {state:self.state, penalty_score, winner, complete:winner.is_some(),
            stop:if winner.is_some() {"Shootout complete"} else {"Shootout kick limit"}.into(),
            coin_raw:self.coin_raw, events:self.events}
    }
}

pub fn run(initial: &State, setup_sides: [u8; 2], human_club: u8, max_kicks: usize) -> Result<Report> {
    if !(1..=10_000).contains(&max_kicks) { return Err("Invalid shootout kick budget".into()); }
    let mut runner = Runner::start(initial, setup_sides, human_club)?;
    for _ in 0..max_kicks {
        if runner.complete() { break; }
        runner.advance()?;
    }
    Ok(runner.into_report())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn team_mapping_and_completed_regulation_are_required_before_coin_toss() {
        let (scene, contact_context, draw_snapshot) = crate::turn_patches::tests::fixture();
        let s = State {scene, contact_context, draw_snapshot, zero_time_passes:0,
            sides:[0,1], native_ai_snapshot:None, manager_motivation:None,cup:None};
        let before = serde_json::to_value(&s).unwrap();
        assert!(Runner::start(&s,[0,0],0).is_err());
        assert!(Runner::start(&s,[0,1],0).is_err());
        assert_eq!(serde_json::to_value(&s).unwrap(), before);
    }
}
