//! Native credited statistics, preserved across substitutions and side swaps.
use crate::{format::Result, roster::Value, simulation::State};
use serde::Serialize;
#[path="metric_basis.rs"]
mod basis;
pub use basis::MetricBasis;
/// XP credited by one ordinary operation, indexed by physical field side.
/// Accumulate before halftime swaps sides or roster reloads reset counters;
/// shootout awards use the separate once-only cup ledger.
pub fn positional_xp_gains(before:&crate::discipline::Captured,after:&crate::discipline::Captured)->[f64;2] {
    crate::turn_search::positional_xp_gains(before,after)
}
#[derive(Clone, Default, Serialize)]
pub struct PlayerMetrics {
    pub manage_id: usize,
    pub name: String,
    pub goals: f64,
    pub assists: f64,
    pub saves: f64,
    pub tackles: f64,
}
#[derive(Clone, Default, Serialize)]
pub struct TeamMetrics {
    #[serde(skip_serializing_if="crate::simulation::development_zero")]
    pub loan_appearances:f64,
    #[serde(skip_serializing_if="crate::simulation::development_zero")]
    pub development_xp:f64,
    pub goals_scored: f64,
    pub goals_conceded: f64,
    pub assists: f64,
    pub saves: f64,
    pub tackles: f64,
    pub positional_xp: f64,
    pub yellow_cards: f64,
    pub red_cards: f64,
    pub added_injury_days: f64,
    pub energy_spent: f64,
    pub shots: f64,
    pub opponent_shots: f64,
    pub opponent_corners: f64,
    pub players: Vec<PlayerMetrics>,
}
impl TeamMetrics {
    /// All components are oriented so larger is better. Keep this vector in
    /// reports even when a weighted score selects one deployment candidate.
    pub fn benefits(&self, result: f64) -> [f64; 11] {
        [
            result,
            self.goals_scored,
            self.assists,
            self.saves,
            self.tackles,
            self.positional_xp,
            -self.yellow_cards,
            -self.red_cards,
            -self.added_injury_days,
            -self.energy_spent,
            -(self.opponent_shots + self.opponent_corners * 0.5),
        ]
    }
    pub fn utility(&self, weights: &crate::simulation::Objectives, result: f64) -> f64 {
        result * 1000. * weights.winning
            + self.development_xp * 0.1 * weights.development
            + self.loan_appearances * 3. * weights.development
            + self.goals_scored * 10. * weights.goals_scored
            + self.assists * 8. * weights.assists
            + self.saves * 3. * weights.saves
            + self.tackles * 2. * weights.tackles
            + self.positional_xp * 0.1 * weights.positional_xp
            - (self.yellow_cards * 25. + self.red_cards * 200.) * weights.cards
            - self.added_injury_days * 100. * weights.injuries
            - self.energy_spent * 0.1 * weights.energy
            - (self.opponent_shots * 8. + self.opponent_corners * 4.)
                * weights.opponent_opportunities
    }
}
pub fn dominates(a: &[f64; 11], b: &[f64; 11]) -> bool {
    a.iter().zip(b).all(|(a, b)| a >= b) && a.iter().zip(b).any(|(a, b)| a > b)
}
/// Preparation compares plans from before kickoff effects. Rollout reports
/// deliberately start at the supplied field state, so add the observed squad
/// debit once at the preparation evaluator boundary, before caching/scoring.
/// Live continuations and halftime spending retain their ordinary delta basis.
pub(crate) fn include_preparation_energy(initial:&State,metrics:&mut[TeamMetrics;2])->Result<()> {
    let Some(manager)=&initial.manager_motivation else{return Ok(());};
    if !matches!(initial.sides,[0,1]|[1,0]) || initial.zero_time_passes!=0 || initial.contact_context.game.duration!=0.
        || initial.contact_context.turn_state.as_ref().is_none_or(|t|t.period!=1 || t.duration_base!=0. || t.ball_age!=0 || t.terminated) {
        return Err("Kickoff energy accounting requires an untouched preparation state".into());
    }
    manager.validate_checkpoint(1)?;
    let mut debit=[0.;2];
    for (side,audit) in manager.boundaries[0].effects.iter().enumerate() {
        if audit.side!=side || !audit.squad_energy_spent.is_finite() || audit.squad_energy_spent<0.
            || audit.squad_energy_spent!=0. && audit.motivation.is_none_or(|m|m.id!=crate::manager_motivation::Kind::Yell) {
            return Err("Invalid kickoff squad-energy debit".into());
        }
        debit[initial.sides[side] as usize]=audit.squad_energy_spent;
    }
    for club in 0..2 {metrics[club].energy_spent+=debit[club];}
    Ok(())
}
fn number(v: Option<&Value>) -> f64 {
    v.and_then(|v| v.number().ok()).unwrap_or(0.) as f64
}
pub(crate) fn stat(c: &crate::discipline::Captured, side: usize, key: &str) -> f64 {
    c.restarts[side]
        .roster
        .as_ref()
        .and_then(|r| r.statistics.as_ref())
        .map_or(0., |s| {
            s.players.iter().map(|p| number(p.member(key))).sum()
        })
}
fn side(s: &State, club: usize) -> usize {
    s.sides.iter().position(|v| *v as usize == club).unwrap()
}
fn counters(s: &State, club: usize, key: &str) -> f64 {
    number(
        s.contact_context.restarts[side(s, club)]
            .field_counters
            .as_ref()
            .and_then(|v| v.member(key)),
    )
}
fn energy(s: &State, club: usize) -> Result<f64> {
    let r = s.contact_context.restarts[side(s, club)]
        .roster
        .as_ref()
        .unwrap();
    r.players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            Ok(r.active
                .iter()
                // Changed/disabled records retain historical field energy.
                // Native save_team saves outgoing healthy players first;
                // later recovery or squad-wide effects update campaign data.
                // Injuries likewise keep their separately assigned campaign
                // energy because native save_team skips injured field men.
                .find(|m| m.manage_id as usize == i && !m.injured)
                .map(|m| m.energy as f64)
                .unwrap_or(p.required("energy")?.number()? as f64))
        })
        .sum()
}
pub fn between(initial: &State, end: &State) -> Result<[TeamMetrics; 2]> {
    let initial_score = crate::simulation::score(initial);
    let final_score = crate::simulation::score(end);
    let mut out = [TeamMetrics::default(), TeamMetrics::default()];
    for club in 0..2 {
        let old = initial.contact_context.restarts[side(initial, club)]
            .roster
            .as_ref()
            .unwrap();
        let new = end.contact_context.restarts[side(end, club)]
            .roster
            .as_ref()
            .unwrap();
        let delta = |key| {
            stat(&end.contact_context, side(end, club), key)
                - stat(&initial.contact_context, side(initial, club), key)
        };
        let mut players = vec![];
        for (id, player) in new.players.iter().enumerate() {
            let a = old.statistics.as_ref().and_then(|s| s.players.get(id));
            let b = new.statistics.as_ref().and_then(|s| s.players.get(id));
            let gain =
                |key| number(b.and_then(|v| v.member(key))) - number(a.and_then(|v| v.member(key)));
            players.push(PlayerMetrics {
                manage_id: id,
                name: player.required("name")?.text().unwrap_or("").into(),
                goals: gain("goal"),
                assists: gain("pass"),
                saves: gain("save"),
                tackles: gain("capture"),
            });
        }
        let injury_days = new
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                (number(p.member("trauma_recover"))
                    - number(old.players.get(i).and_then(|p| p.member("trauma_recover"))))
                .max(0.)
            })
            .sum();
        out[club] = TeamMetrics {
            loan_appearances:loan_appearances(end,club),
            development_xp:0.,
            goals_scored: (final_score[club] - initial_score[club]) as f64,
            goals_conceded: (final_score[1 - club] - initial_score[1 - club]) as f64,
            assists: delta("pass"),
            saves: delta("save"),
            tackles: delta("capture"),
            positional_xp: 0.,
            yellow_cards: delta("card1"),
            red_cards: delta("card2"),
            added_injury_days: injury_days,
            energy_spent: energy(initial, club)? - energy(end, club)?,
            shots: counters(end, club, "kick_count") - counters(initial, club, "kick_count"),
            opponent_shots: counters(end, 1 - club, "kick_count")
                - counters(initial, 1 - club, "kick_count"),
            opponent_corners: counters(end, 1 - club, "corner_count")
                - counters(initial, 1 - club, "corner_count"),
            players,
        };
    }
    Ok(out)
}
/// Native loan_reward credits matches with nonzero loaded playing history.
/// Report opportunities only at full time, without inventing a Glory quote.
pub(crate) fn loan_appearances(end:&State,club:usize)->f64 {
    if !end.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated&&t.period>=2) {return 0.;}
    let Some(r)=&end.contact_context.restarts[side(end,club)].roster else{return 0.};
    r.players.iter().enumerate().filter(|(id,p)|crate::turn_search::is_loan(p)&&
        (r.statistics.as_ref().and_then(|s|s.players.get(*id)).and_then(|s|s.member("play"))
            .is_some_and(|v|v.number().is_ok_and(|v|v>0.))
         || if matches!(r.replacement,Value::Null) {p.placement().is_ok_and(|p|p[1]>=0.)}
            else {crate::roster_history::played_fraction(r,*id).is_ok_and(|v|v>0.)})).count() as f64
}
#[cfg(test)]
pub(crate) fn unlocked_preparation_fixture(away:bool)->State {
    let original:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
    let mut template=(**original.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap()).clone();
    template.account.levels=[2;4];template.account.fame=vec![100];
    let mut ai=original.native_ai_snapshot.clone();
    if away {
        template.base.sides.swap(0,1);template.base.draw_snapshot.human.swap(0,1);
        template.base.contact_context.restarts.swap(0,1);template.base.contact_context.game.teams.swap(0,1);
        ai.as_mut().unwrap().teams.swap(0,1);
    }
    let template=std::sync::Arc::new(template);let manager=template.manager(None).unwrap();
    let mut state=crate::simulation_save::initialize_kickoff((*template.base).clone(),Some(manager),None).unwrap();
    state.native_ai_snapshot=ai;state
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loan_opportunities_credit_native_played_history_once_and_preserve_state() {
        let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-fulltime-after.json")).unwrap();
        let mut state=State{scene:serde_json::from_value(v["scene"].clone()).unwrap(),
            draw_snapshot:serde_json::from_value(v["draw_snapshot"].clone()).unwrap(),
            contact_context:serde_json::from_value(v["contact_context"].clone()).unwrap(),zero_time_passes:0,sides:[0,1],
            native_ai_snapshot:None,manager_motivation:None,cup:None};
        let r=state.contact_context.restarts[0].roster.as_mut().unwrap();
        let play=|id:usize|r.statistics.as_ref().unwrap().players.get(id).and_then(|s|s.member("play")).and_then(|v|v.number().ok()).unwrap_or(0.);
        let played=(0..r.players.len()).find(|&id|play(id)>0.).unwrap();
        let unused=(0..r.players.len()).find(|&id|play(id)==0.).unwrap();
        r.players[played].put("advisor_loan",Value::Number(1.)).unwrap();
        r.players[unused].put("advisor_loan",Value::Number(1.)).unwrap();
        let before=crate::match_checkpoint::state_digest(&state).unwrap();
        assert_eq!(loan_appearances(&state,0),1.);assert_eq!(loan_appearances(&state,0),1.);
        assert_eq!(crate::match_checkpoint::state_digest(&state).unwrap(),before);
        let w=crate::simulation::Objectives{development:30.,..Default::default()};
        let a=TeamMetrics{loan_appearances:1.,..Default::default()};
        assert_eq!(a.utility(&w,1.)-TeamMetrics::default().utility(&w,1.),90.);
        state.contact_context.turn_state.as_mut().unwrap().period=1;
        assert_eq!(loan_appearances(&state,0),0.,"do not report a full-time reward before it is earned");
    }
    #[test]
    fn development_accounting_preserves_native_play_and_rng() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let rules=crate::simulation::Rules{max_decisions:3,..Default::default()};
        let original=crate::match_checkpoint::state_digest(&state).unwrap();
        let ordinary=crate::simulation::run(&state,&rules).unwrap();
        let tracked=crate::simulation::run(&state,&crate::simulation::Rules{track_development:true,..rules}).unwrap();
        assert_eq!(crate::match_checkpoint::state_digest(&ordinary.state).unwrap(),crate::match_checkpoint::state_digest(&tracked.state).unwrap());
        assert_eq!(crate::match_checkpoint::state_digest(&state).unwrap(),original);
        for club in 0..2 {
            assert_eq!(ordinary.metrics[club].positional_xp,tracked.metrics[club].positional_xp);
            assert!(tracked.metrics[club].development_xp>=tracked.metrics[club].positional_xp);
        }
        assert!(tracked.metrics.iter().any(|m|m.development_xp>0.));
    }
    #[test]
    fn preparation_energy_maps_physical_debits_without_touching_other_metrics_or_state() {
        for away in [false,true] {for kind in [crate::manager_motivation::Kind::Yell,crate::manager_motivation::Kind::Inspire,
            crate::manager_motivation::Kind::Relax,crate::manager_motivation::Kind::Important] {
            let initial=unlocked_preparation_fixture(away);
            let strategy=crate::simulation_adversarial::Strategy{label:"Upfront energy".into(),policy:Default::default(),
                objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],
                talks:Some(crate::simulation_adversarial::Talks{kickoff:Some(kind),halftime:None})};
            let prepared=crate::simulation_search::deploy(&initial,&strategy).unwrap();
            let before=crate::match_checkpoint::state_digest(&prepared).unwrap();
            let mut metrics=[TeamMetrics{energy_spent:3.,goals_scored:2.,assists:1.,tackles:4.,..Default::default()},TeamMetrics::default()];
            let mut expected=metrics.clone();
            for audit in &prepared.manager_motivation.as_ref().unwrap().boundaries[0].effects {
                expected[prepared.sides[audit.side] as usize].energy_spent+=audit.squad_energy_spent;
            }
            include_preparation_energy(&prepared,&mut metrics).unwrap();
            assert_eq!(serde_json::to_vec(&metrics).unwrap(),serde_json::to_vec(&expected).unwrap());
            if kind==crate::manager_motivation::Kind::Yell {assert!(metrics[0].energy_spent>3.);}else{assert_eq!(metrics[0].energy_spent,3.);}
            assert_eq!(before,crate::match_checkpoint::state_digest(&prepared).unwrap());
            let mut late=prepared.clone();late.contact_context.game.duration=2.;let saved=serde_json::to_vec(&metrics).unwrap();
            assert!(include_preparation_energy(&late,&mut metrics).is_err());assert_eq!(saved,serde_json::to_vec(&metrics).unwrap());
        }}
    }
    #[test]
    fn yell_audit_sums_native_fractional_energy_without_rounding_the_total_to_f32() {
        let initial=unlocked_preparation_fixture(false);
        let mut template=(**initial.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap()).clone();
        let roster=template.base.contact_context.restarts[0].roster.as_mut().unwrap();
        for (id,p) in roster.players.iter_mut().enumerate() {p.put("energy",Value::Number((0.1_f32+id as f32*0.01) as f64)).unwrap();}
        let expected=roster.players.iter().filter(|p|!p.member("trauma_recover").is_some_and(Value::truthy))
            .map(|p|p.required("energy").unwrap().number().unwrap() as f64).sum::<f64>();
        let template=std::sync::Arc::new(template);let manager=template.manager(Some(crate::manager_motivation::Kind::Yell)).unwrap();
        let prepared=crate::simulation_save::initialize_kickoff((*template.base).clone(),Some(manager),Some(crate::manager_motivation::Kind::Yell)).unwrap();
        assert_eq!(prepared.manager_motivation.as_ref().unwrap().boundaries[0].effects[0].squad_energy_spent,expected);
    }
    #[test]
    fn native_assists_saves_and_tackles_are_credited_to_campaign_players() {
        let mut initial = crate::simulation::tests::fixture();
        for r in &mut initial.contact_context.restarts {
            for p in &mut r
                .roster
                .as_mut()
                .unwrap()
                .statistics
                .as_mut()
                .unwrap()
                .players
            {
                *p = Value::Object(vec![]);
            }
        }
        let mut end = initial.clone();
        let c = &mut end.contact_context;
        crate::action_progress::uncredited_goal(c, 0).unwrap();
        crate::action_progress::goal_stat(c, 2).unwrap();
        crate::action_progress::goal_pass(c, 2).unwrap();
        crate::action_progress::tackle(c, 2).unwrap();
        crate::action_progress::save_stat(c, 101, [11, 3]).unwrap();
        let metrics = between(&initial, &end).unwrap();
        assert_eq!(
            (
                metrics[0].goals_scored,
                metrics[0].assists,
                metrics[0].tackles
            ),
            (1., 1., 1.)
        );
        assert_eq!(metrics[1].saves, 1.);
        assert_eq!(metrics[0].players[1].goals, 1.);
        assert_eq!(metrics[0].players[1].assists, 1.);
        assert_eq!(metrics[0].players[1].tackles, 1.);
        assert_eq!(metrics[1].players[0].saves, 1.);
    }
    #[test]
    fn energy_uses_current_bench_condition_instead_of_historical_field_records() {
        let mut initial=crate::simulation::tests::fixture();
        let r=initial.contact_context.restarts[0].roster.as_mut().unwrap();
        let outgoing=r.active.remove(1);let id=outgoing.manage_id as usize;
        r.players[id].put("energy",Value::Number(outgoing.energy as f64)).unwrap();
        r.changed.push(outgoing.clone());
        let mut recovered=initial.clone();
        recovered.contact_context.restarts[0].roster.as_mut().unwrap().players[id]
            .put("energy",Value::Number((outgoing.energy+8.) as f64)).unwrap();
        assert_eq!(between(&initial,&recovered).unwrap()[0].energy_spent,-8.);
        let mut drained=initial.clone();
        drained.contact_context.restarts[0].roster.as_mut().unwrap().players[id]
            .put("energy",Value::Number((outgoing.energy-10.) as f64)).unwrap();
        assert_eq!(between(&initial,&drained).unwrap()[0].energy_spent,10.);
        // Disabled snapshots are also history, never the bench's live balance.
        let r=drained.contact_context.restarts[0].roster.as_mut().unwrap();
        r.disabled=r.changed.drain(..).collect();
        assert_eq!(between(&initial,&drained).unwrap()[0].energy_spent,10.);
    }
    #[test]
    fn injured_field_history_does_not_override_native_campaign_energy() {
        let initial=crate::simulation::tests::fixture();let mut end=initial.clone();
        let r=end.contact_context.restarts[0].roster.as_mut().unwrap();
        let before=r.active[1].energy;
        let id=r.active[1].manage_id as usize;r.active[1].injured=true;
        r.players[id].put("energy",Value::Number(40.)).unwrap();
        assert_eq!(between(&initial,&end).unwrap()[0].energy_spent,(before-40.) as f64);
    }
    #[test]
    fn tradeoffs_are_not_pareto_dominance() {
        let a = TeamMetrics {
            positional_xp: 10.,
            energy_spent: 20.,
            ..Default::default()
        }
        .benefits(3.);
        let b = TeamMetrics {
            positional_xp: 5.,
            energy_spent: 10.,
            ..Default::default()
        }
        .benefits(3.);
        assert!(!dominates(&a, &b));
        assert!(!dominates(&b, &a));
    }
}
