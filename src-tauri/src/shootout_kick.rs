//! Source mode-two kick resolution against native target selection. No ordinary
//! turn/restart is executed: regulation is already over. Animation randomness
//! is separate; this projection retains gameplay generators and statistics.
use crate::{
    action_progress::{self, Grant}, discipline::Captured,
    draw_forecast::{Generator, Snapshot}, format::Result,
    penalty_advice, play_calculator::Scene, shootout::{Kick, Outcome},
};
use serde::{Serialize,Deserialize};

#[derive(Clone,Serialize,Deserialize)]
pub struct Experience {
    pub player: u32,
    pub success: u8,
    pub grant: Option<Grant>,
}

#[derive(Serialize)]
pub struct Resolution {
    pub kick: Kick,
    pub outcome: Outcome,
    pub shooting_cell: u8,
    pub goalkeeper_cell: u8,
    pub accuracy_roll: u32,
    pub accuracy_threshold: f32,
    pub ai_raw: Vec<u32>,
    pub accuracy_raw: Vec<u32>,
    pub experience: Vec<Experience>,
    pub contact_context: Captured,
    pub draw_snapshot: Snapshot,
    pub ai_generator: Generator,
}

fn validate(scene: &Scene, c: &Captured, snapshot: &Snapshot, ai: &Generator,
            kick: &Kick) -> Result<()> {
    snapshot.validate()?;
    ai.validate()?;
    if kick.team > 1 || kick.taker == kick.keeper || kick.round == 0 {
        return Err("Invalid shootout kick".into());
    }
    if c.game.gain_class_exp.is_none() {
        return Err("Shootout XP rules were not captured".into());
    }
    for (id, side) in [(kick.taker, kick.team), (kick.keeper, 1-kick.team)] {
        let player = scene.players.iter().find(|p| p.id == id && p.team == side)
            .ok_or("Shootout participant does not match the scene")?;
        if player.attributes.iter().any(|a| !a.is_finite() || *a < 0.) {
            return Err("Invalid shootout participant attributes".into());
        }
        let native = c.players.get(&id).ok_or("Missing shootout participant context")?;
        let roster = c.restarts[side as usize].roster.as_ref()
            .ok_or("Missing shootout roster")?;
        if native.team != side || !roster.active.iter().any(|m| m.field_id == id) {
            return Err("Shootout participant is not in the active roster".into());
        }
        if roster.statistics.is_none() || !c.restarts[side as usize].penalty_statistics_known {
            return Err("Shootout statistics were not captured".into());
        }
    }
    Ok(())
}

fn experience(c: &mut Captured, id: u32, success: u8) -> Result<Experience> {
    let side = c.players[&id].team as usize;
    let mode = c.game.gain_class_exp.unwrap();
    // Native class_exp exits before reading p0 for disabled/nonprofile XP.
    let position = if mode == 0. || mode == 1. && !c.restarts[side].roster.as_ref().unwrap().profile {
        None
    } else {
        Some(c.players[&id].start_position.ok_or("Missing shootout positional-XP origin")?)
    };
    let grant = action_progress::experience(c, id, "penalti", success, position)?;
    Ok(Experience { player: id, success, grant })
}

/// Resolve already-selected targets, without drawing an AI target a second
/// time. Automatic native play should use play instead.
pub fn resolve_selected(scene: &Scene, c: &Captured, snapshot: &Snapshot, ai: &Generator,
                 kick: &Kick, shooting_cell: u8, goalkeeper_cell: u8) -> Result<Resolution> {
    validate(scene, c, snapshot, ai, kick)?;
    if shooting_cell >= 6 || goalkeeper_cell >= 6 {
        return Err("Invalid shootout target".into());
    }
    // Stage every callback in a private context. Errors cannot partially award
    // XP/history or consume caller-owned primary/private/campaign generators.
    let mut context = c.clone();
    let mut next = snapshot.clone();
    let mut accuracy_raw = vec![];
    let accuracy_threshold = crate::penalties::kick_chance(scene, kick.taker, shooting_cell)?;
    let accuracy_roll = next.integer(100, &mut accuracy_raw);
    let outcome = if accuracy_roll as f32 > accuracy_threshold { Outcome::Miss }
        else if shooting_cell == goalkeeper_cell { Outcome::Save } else { Outcome::Goal };
    let attack = kick.team as usize;
    let defend = 1-attack;
    crate::penalties::history(&mut context, defend, "defense_jump", goalkeeper_cell)?;
    let event = match outcome { Outcome::Miss => "miss", Outcome::Save => "taken", Outcome::Goal => "goal" };
    if outcome != Outcome::Goal {
        action_progress::trace_stat(&mut context, attack,
            if outcome == Outcome::Miss { "penalty2_missed" } else { "penalty2_fail" }, 1.)?;
    }
    crate::penalties::history(&mut context, attack, &format!("attack_{event}"), shooting_cell)?;
    crate::penalties::history(&mut context, defend, &format!("defense_{event}"), shooting_cell)?;
    let mut awards = vec![];
    if outcome != Outcome::Miss {
        awards.push(experience(&mut context, kick.taker, if outcome == Outcome::Goal {2} else {0})?);
    }
    awards.push(experience(&mut context, kick.keeper, match outcome {
        Outcome::Miss => 1, Outcome::Save => 2, Outcome::Goal => 0,
    })?);
    Ok(Resolution { kick: kick.clone(), outcome, shooting_cell, goalkeeper_cell,
        accuracy_roll, accuracy_threshold, accuracy_raw, ai_raw: vec![], experience: awards,
        contact_context: context, draw_snapshot: next, ai_generator: ai.clone() })
}

/// Choose the human target using the existing perfect-roll advisor. The other
/// side uses native private-generator selection, once per kick. human_side is
/// the controller assignment, independent of native balanced-roll human flags.
pub fn play(scene: &Scene, c: &Captured, snapshot: &Snapshot, ai: &Generator,
            kick: &Kick, human_side: u8) -> Result<Resolution> {
    validate(scene, c, snapshot, ai, kick)?;
    if human_side > 1 { return Err("Invalid shootout human side".into()); }
    let mut advice_snapshot = snapshot.clone();
    advice_snapshot.human = [human_side == 0, human_side == 1];
    let state = penalty_advice::State {
        shootout: true, stage: 1, kick_team: kick.team, active_team: kick.team,
        taker: kick.taker, keeper: kick.keeper, shooter_cell: None, keeper_cell: None,
        blocked: false, ai_teams: [human_side != 0, human_side != 1],
        ai_generator: Some(ai.clone()), select_weights: Some(penalty_advice::native_weights()),
        home_team: 0, scores: None, markers: None, round: kick.round,
        sudden_death: kick.sudden_death,
    };
    let advice = penalty_advice::recommend(scene, &advice_snapshot, &state)?;
    let opponent = advice.ai_cell.ok_or("Missing native shootout target")?;
    let (shot, keeper) = if kick.team == human_side {
        (advice.recommended_cell, opponent)
    } else { (opponent, advice.recommended_cell) };
    let mut result = resolve_selected(scene, c, snapshot, ai, kick, shot, keeper)?;
    // Both paths use the same accuracy rule. Preserve the original native
    // flags/history in the returned snapshot, not the advice-only assignment.
    if result.accuracy_roll != advice.accuracy_roll || result.accuracy_raw != advice.accuracy_raw {
        return Err("Shootout advisor and resolver disagree on accuracy".into());
    }
    result.ai_generator = advice.next_ai_generator.ok_or("Missing next shootout AI generator")?;
    result.ai_raw = advice.ai_raw;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::Value;
    fn fixture() -> (Scene, Captured, Snapshot, Generator, Kick) {
        let (mut c, s) = crate::movement::tests::skill_progress_fixture("skill_head_play", 1.);
        for r in &mut c.restarts {
            r.penalty_statistics_known = true;
            r.penalty_statistics = Some(Value::Object(vec![]));
        }
        c.game.gain_class_exp = Some(2.);
        c.turn_state.as_mut().unwrap().terminated = true;
        let mut snapshot: Snapshot = serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.generator = Generator::from_native_seed(7);
        let kick = Kick {
            team: 0, taker: c.restarts[0].roster.as_ref().unwrap().active[1].field_id,
            keeper: c.restarts[1].roster.as_ref().unwrap().active[0].field_id,
            round: 1, sudden_death: false,
        };
        (s, c, snapshot, Generator::from_native_seed(19), kick)
    }
    #[test]
    fn shootout_awards_xp_after_regulation_without_ordinary_goal_save_or_energy_changes() {
        let (s, c, snapshot, ai, k) = fixture();
        for (shot, keeper) in [(1, 0), (1, 1)] {
            let mut snap = snapshot.clone(); snap.generator.words = vec![0; 624]; snap.generator.cursor = 0;
            let r = resolve_selected(&s, &c, &snap, &ai, &k, shot, keeper).unwrap();
            assert_eq!(r.outcome, if shot == keeper { Outcome::Save } else { Outcome::Goal });
            assert_eq!(r.experience.len(), 2);
            assert!(r.experience.iter().any(|e| e.grant.is_some()));
            for side in 0..2 {
                let before = c.restarts[side].roster.as_ref().unwrap();
                let after = r.contact_context.restarts[side].roster.as_ref().unwrap();
                assert_eq!(before.score, after.score);
                assert_eq!(before.active.iter().map(|p| (p.energy, p.success_count)).collect::<Vec<_>>(),
                           after.active.iter().map(|p| (p.energy, p.success_count)).collect::<Vec<_>>());
                assert_eq!(before.statistics.as_ref().unwrap().players, after.statistics.as_ref().unwrap().players);
            }
            assert!(r.contact_context.turn_state.as_ref().unwrap().terminated);
            assert_eq!(serde_json::to_value(&r.contact_context.campaign_generator).unwrap(), serde_json::to_value(&c.campaign_generator).unwrap());
        }
    }
    #[test]
    fn human_keeper_uses_native_target_once_and_inputs_remain_untouched() {
        let (s, c, snapshot, ai, k) = fixture();
        let before = serde_json::to_value((&c, &snapshot, &ai)).unwrap();
        let r = play(&s, &c, &snapshot, &ai, &k, 1).unwrap();
        assert_eq!(r.shooting_cell, r.goalkeeper_cell);
        assert_ne!(r.outcome, Outcome::Goal);
        assert_eq!(r.ai_raw.len(), 1);
        assert_eq!(r.accuracy_raw.len(), 1);
        assert_eq!(r.ai_generator.index, ai.index+1);
        assert_eq!(r.draw_snapshot.generator.index, snapshot.generator.index+1);
        assert_eq!(r.draw_snapshot.human, snapshot.human);
        assert_eq!(r.draw_snapshot.history, snapshot.history);
        assert_eq!(serde_json::to_value((&c, &snapshot, &ai)).unwrap(), before);
    }
    #[test]
    fn invalid_history_rolls_back_xp_and_both_generators() {
        let (s, mut c, snapshot, ai, k) = fixture();
        c.restarts[1].penalty_statistics = Some(Value::Object(vec![("defense_jump".into(), Value::Vector(vec![0.; 2]))]));
        let before = serde_json::to_value((&c, &snapshot, &ai)).unwrap();
        assert!(play(&s, &c, &snapshot, &ai, &k, 0).err().unwrap().contains("history"));
        assert_eq!(serde_json::to_value((&c, &snapshot, &ai)).unwrap(), before);
    }
}
