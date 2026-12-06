//! Native in-match penalty choices, seeded accuracy, rewards and restarts.
//! Poses use model_anim.rgen; the accuracy check uses the match generator.
//! Opponent direction choices are never simulated.
use crate::{
    arrangements::{Penalty, Phase, Transition},
    discipline::Captured,
    format::Result,
    play_calculator::{effective_attributes, Scene},
};
pub(crate) fn cell_label(cell: u8) -> &'static str {
    static GRID: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    GRID.get_or_init(|| serde_json::from_str(include_str!("../data/penalty-layout.json")).unwrap())
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["cell"].as_u64() == Some(cell as u64))
        .and_then(|p| p["label"].as_str())
        .unwrap_or("Unknown target")
}
fn participants(s: &Scene, team: u8) -> Result<(usize, usize)> {
    if team > 1 {
        return Err("Invalid penalty team".into());
    }
    let side: Vec<_> = s
        .players
        .iter()
        .enumerate()
        .filter(|(_, p)| p.team == team)
        .map(|(i, _)| i)
        .collect();
    let Some(&first) = side.first() else {
        return Err("Penalty team has no active players".into());
    };
    // select_penalti_kick initializes slot zero's sort key to zero even if
    // that player's Accuracy is higher. It does not filter by learned class.
    let mut taker = first;
    let mut best = 0f32;
    for &i in side.iter().skip(1) {
        let score = (effective_attributes(&s.players[i], &s.weather)[0] / 100.) as f32;
        if score > best {
            taker = i;
            best = score;
        }
    }
    let keeper = s
        .players
        .iter()
        .position(|p| p.team == 1 - team)
        .ok_or("Penalty defending team has no active players")?;
    Ok((taker, keeper))
}
pub(crate) fn begin(
    s: &Scene,
    c: &mut Captured,
    team: u8,
    owner: Option<u32>,
    ball: [i32; 2],
) -> Result<Option<Transition>> {
    if !crate::arrangements::available(s, c) {
        return Ok(None);
    }
    let (taker, keeper) = participants(s, team)?;
    let continue_mode = [taker, keeper]
        .into_iter()
        .any(|i| c.players[&s.players[i].id].injured);
    let phase = Phase {
        kind: "penalty".into(),
        kick_team: team,
        active_team: team,
        move_count: 0,
        throw_range: None,
        ball,
        wall_position: None,
        victim_link_id: None,
        penalty: Some(Penalty {
            taker: s.players[taker].id,
            keeper: s.players[keeper].id,
            kick_position: [if team == 0 { 10 } else { 1 }, 3],
            keeper_position: [if team == 0 { 11 } else { 0 }, 3],
            continue_mode,
            fw_select: None,
            gk_select: None,
        }),
    };
    phase.validate()?;
    // set_state(0).set_active_team sets a one-selection quota on the
    // original team objects (whose current ids can be swapped at half-time).
    // It does not refresh field attributes or starting-turn possession.
    for (side, r) in c.restarts.iter_mut().enumerate() {
        r.turns_remaining = if side == team as usize { 1. } else { 0. };
    }
    c.restarts[team as usize].phase = Some(phase);
    if let Some(t) = c.turn_state.as_mut() {
        t.ball_age += 1;
    }
    Ok(Some(Transition {
        owner,
        ball,
        moves: vec![],
        detail: format!(
            "Penalty setup: {} against {} · continue in the game",
            s.players[taker].name, s.players[keeper].name
        ),
    }))
}

/// ui.tactic.penalti.load_changes follows object references, not numeric slot
/// caches. A retained object can get a new ID, while an explicit replacement
/// points at the incoming object. Resolve from ORIGINAL IDs to avoid cascades.
pub(crate) fn after_manual_changes(
    s: &Scene,
    c: &mut Captured,
    applied: &crate::field_match_reload::Applied,
) -> Result<()> {
    let slots: Vec<_> = c
        .restarts
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.phase.as_ref().filter(|p| p.kind == "penalty").map(|_| i))
        .collect();
    for slot in slots {
        let mut phase = c.restarts[slot].phase.clone().unwrap();
        phase.validate()?;
        let p = phase.penalty.as_mut().unwrap();
        let map = |id| {
            applied
                .changes
                .iter()
                .find(|x| x.outgoing == id)
                .map(|x| x.incoming)
                .or_else(|| {
                    applied
                        .references
                        .iter()
                        .find(|(old, _)| *old == id)
                        .and_then(|(_, new)| *new)
                })
                .unwrap_or(id)
        };
        p.taker = map(p.taker);
        p.keeper = map(p.keeper);
        c.restarts[slot].phase = Some(phase);
    }
    continue_after_changes(s, c)
}
/// The manager-close load_changes callback invokes continue_penalti only in
/// continue_mode. begin_anim2 reselects participants, retains the old cell fields
/// and resets the INTRO/one-choice quota. It does not age the ball or the match.
fn continue_after_changes(s: &Scene, c: &mut Captured) -> Result<()> {
    let Some(slot) = c.restarts.iter().position(|r| {
        r.phase.as_ref().is_some_and(|p| {
            p.kind == "penalty" && p.penalty.as_ref().is_some_and(|p| p.continue_mode)
        })
    }) else {
        return Ok(());
    };
    let mut phase = c.restarts[slot].phase.clone().unwrap();
    let (taker, keeper) = participants(s, phase.kick_team)?;
    let p = phase
        .penalty
        .as_mut()
        .ok_or("Missing continued penalty metadata")?;
    p.taker = s.players[taker].id;
    p.keeper = s.players[keeper].id;
    p.continue_mode = [p.taker, p.keeper]
        .into_iter()
        .any(|id| c.players[&id].injured);
    p.kick_position = [if phase.kick_team == 0 { 10 } else { 1 }, 3];
    p.keeper_position = [if phase.kick_team == 0 { 11 } else { 0 }, 3];
    phase.move_count = 0;
    phase.active_team = phase.kick_team;
    phase.validate()?;
    for (side, r) in c.restarts.iter_mut().enumerate() {
        r.turns_remaining = if side == phase.active_team as usize {
            1.
        } else {
            0.
        };
    }
    c.restarts[slot].phase = Some(phase);
    Ok(())
}

/// Aiming is a human decision boundary. The following defender choice belongs
/// to the opponent; neither its selection nor its separate AI RNG is replayed.
fn selection_phase(c: &Captured) -> Result<(usize, &Phase)> {
    let phases: Vec<_> = c
        .restarts
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.phase.as_ref().map(|p| (i, p)))
        .collect();
    let [(slot, phase)] = phases.as_slice() else {
        return Err("Select one active penalty phase".into());
    };
    phase.validate()?;
    if phase.kind != "penalty" {
        return Err("No active penalty selection".into());
    }
    if c.turn_state.as_ref().is_some_and(|t| t.terminated) {
        return Err("The penalty period has ended".into());
    }
    if phase.penalty.as_ref().unwrap().continue_mode {
        return Err("Replace injured penalty participants before selecting a cell".into());
    }
    // State zero only waits for the intro animation before advancing to one.
    if ![0, 1, 2].contains(&phase.move_count)
        || phase.active_team
            != if phase.move_count == 2 {
                1 - phase.kick_team
            } else {
                phase.kick_team
            }
    {
        return Err("Read the running game at a penalty selection step".into());
    }
    if phase.move_count == 2 && phase.penalty.as_ref().unwrap().fw_select.is_none() {
        return Err("Read the running game to capture the chosen shooting cell".into());
    }
    if c.restarts[phase.active_team as usize].turns_remaining != 1. {
        return Err("Refresh the active penalty selection quota".into());
    }
    Ok((*slot, phase))
}
fn attack_phase(c: &Captured) -> Result<(usize, &Phase)> {
    let p = selection_phase(c)?;
    if p.1.move_count == 2 {
        return Err("The defender chooses the goalkeeper cell now".into());
    }
    Ok(p)
}
pub(crate) fn choice_ready(c: &Captured) -> bool {
    selection_phase(c).is_ok_and(|(_, p)| {
        p.move_count != 2 || c.restarts.iter().all(|r| r.penalty_statistics_known)
    })
}
pub(crate) fn attack_ready(c: &Captured) -> bool {
    attack_phase(c).is_ok()
}
pub(crate) fn choices(s: &Scene, c: &Captured) -> Result<Vec<crate::restart_decisions::Choice>> {
    let (_, phase) = selection_phase(c)?;
    if phase.move_count == 2 && (!choice_ready(c) || !crate::arrangements::available(s, c)) {
        return Err("Read the running game to capture penalty restart and history state".into());
    }
    let p = phase.penalty.as_ref().unwrap();
    if !s
        .players
        .iter()
        .any(|a| a.id == p.taker && a.team == phase.kick_team)
        || !s
            .players
            .iter()
            .any(|a| a.id == p.keeper && a.team != phase.kick_team)
    {
        return Err("Penalty participants are missing from the captured squad".into());
    }
    Ok((0..6)
        .map(|cell| crate::restart_decisions::Choice::PenaltyCell { cell })
        .collect())
}
pub(crate) fn preview_attack(
    s: &Scene,
    c: &Captured,
    choice: &crate::restart_decisions::Choice,
) -> Result<crate::restart_decisions::Preview> {
    let (slot, original) = attack_phase(c)?;
    if !choices(s, c)?.contains(choice) {
        return Err("Choose one of the six penalty cells".into());
    }
    let crate::restart_decisions::Choice::PenaltyCell { cell } = choice else {
        unreachable!()
    };
    let mut phase = original.clone();
    phase.move_count = 2;
    phase.active_team = 1 - phase.kick_team;
    let p = phase.penalty.as_mut().unwrap();
    p.fw_select = Some(*cell);
    let mut next = c.clone();
    for (side, r) in next.restarts.iter_mut().enumerate() {
        r.turns_remaining = if side == phase.active_team as usize {
            1.
        } else {
            0.
        };
    }
    next.restarts[slot].phase = Some(phase.clone());
    Ok(crate::restart_decisions::Preview {
        scene: s.clone(),
        contact_context: next,
        active_team: phase.active_team,
        ready_for_play: false,
        draw_snapshot: None,
        raw: vec![],
        penalty_result: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn add(s: &mut Scene, c: &mut Captured, id: u32, accuracy: f64, energy: f64) {
        let mut p = s.players[1].clone();
        p.id = id;
        p.name = format!("Candidate{id}");
        p.attributes[0] = accuracy;
        p.energy = energy;
        p.x = 5;
        p.y = 5;
        let mut n = c.players[&2].clone();
        n.id = id;
        n.energy = energy as f32;
        n.injured = false;
        s.players.push(p);
        c.players.insert(id, n);
    }
    #[test]
    fn selection_uses_conditioned_accuracy_and_ignores_first_slots_actual_accuracy() {
        let (mut s, mut c) = crate::arrangements::tests::fixture();
        s.players[0].attributes[0] = 1000.;
        s.players[0].energy = 100.;
        s.players[1].attributes[0] = 20.;
        s.players[1].energy = 100.;
        add(&mut s, &mut c, 3, 30., 25.);
        assert_eq!(
            s.players[participants(&s, 0).unwrap().0].id,
            2,
            "fatigue makes30Accuracy become15"
        );
        s.players.last_mut().unwrap().energy = 100.;
        assert_eq!(s.players[participants(&s, 0).unwrap().0].id, 3);
        s.players.last_mut().unwrap().attributes[0] = 20.;
        assert_eq!(
            s.players[participants(&s, 0).unwrap().0].id,
            2,
            "stable equal-key order"
        );
    }
    #[test]
    fn setup_keeps_field_state_and_rng_but_assigns_the_one_selection_quota() {
        let (s, mut c) = crate::arrangements::tests::fixture();
        let before = s.players.clone();
        let rng = serde_json::to_value(&c.campaign_generator).unwrap();
        let game = serde_json::to_value(&c.game).unwrap();
        c.restarts[0].turns_remaining = 2.;
        c.restarts[1].turns_remaining = 0.;
        let f = begin(&s, &mut c, 0, Some(2), [8, 3]).unwrap().unwrap();
        assert_eq!(f.owner, Some(2));
        assert_eq!(f.ball, [8, 3]);
        assert!(f.moves.is_empty());
        let phase = c.restarts[0].phase.as_ref().unwrap();
        assert_eq!(phase.active_team, 0);
        assert_eq!(phase.move_count, 0);
        let p = phase.penalty.as_ref().unwrap();
        assert_eq!((p.taker, p.keeper), (2, 101));
        assert_eq!(p.kick_position, [10, 3]);
        assert_eq!(p.keeper_position, [11, 3]);
        assert_eq!(c.restarts[0].turns_remaining, 1.);
        assert_eq!(c.restarts[1].turns_remaining, 0.);
        assert_eq!(c.turn_state.as_ref().unwrap().ball_age, 9);
        assert_eq!(
            serde_json::to_value(&s.players).unwrap(),
            serde_json::to_value(before).unwrap()
        );
        assert_eq!(serde_json::to_value(&c.game).unwrap(), game);
        assert_eq!(serde_json::to_value(&c.campaign_generator).unwrap(), rng);
        assert!(crate::turns::begin(&mut c, 0)
            .unwrap_err()
            .contains("penalty selection"));
    }
    #[test]
    fn injured_selected_participants_enable_continue_mode_without_choosing_replacements() {
        for mirror in [false, true] {
            let (mut s, mut c) = crate::arrangements::tests::fixture();
            if mirror {
                for p in &mut s.players {
                    p.team = 1 - p.team;
                    p.x = 11 - p.x;
                    p.y = 6 - p.y;
                }
            }
            let team = u8::from(mirror);
            c.players.get_mut(&101).unwrap().injured = true;
            begin(&s, &mut c, team, Some(2), [5, 3]).unwrap().unwrap();
            let p = c.restarts[team as usize]
                .phase
                .as_ref()
                .unwrap()
                .penalty
                .as_ref()
                .unwrap();
            assert!(p.continue_mode);
            assert_eq!((p.taker, p.keeper), (2, 101));
            assert_eq!(p.keeper_position, [if mirror { 0 } else { 11 }, 3]);
        }
    }
    #[test]
    fn malformed_penalty_phase_is_rejected_before_another_field_action() {
        let (s, mut c) = crate::arrangements::tests::fixture();
        begin(&s, &mut c, 0, Some(2), [8, 3]).unwrap();
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .keeper_position = [10, 3];
        assert!(crate::turns::begin(&mut c, 0)
            .unwrap_err()
            .contains("Invalid penalty"));
    }
}

#[cfg(test)]
mod selection_tests {
    use super::*;
    use crate::restart_decisions::{choices, preview, Choice};
    fn fixture() -> (Scene, Captured) {
        let (s, mut c) = crate::arrangements::tests::fixture();
        begin(&s, &mut c, 0, Some(2), [8, 3]).unwrap();
        (s, c)
    }
    #[test]
    fn aiming_preserves_stale_defender_field_without_treating_it_as_a_new_decision() {
        let (s, mut c) = fixture();
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .gk_select = Some(4);
        let next = preview(&s, &c, &Choice::PenaltyCell { cell: 0 }).unwrap();
        let phase = next.contact_context.restarts[0].phase.as_ref().unwrap();
        assert_eq!(phase.penalty.as_ref().unwrap().gk_select, Some(4));
        assert_eq!(phase.move_count, 2);
        assert!(!attack_ready(&next.contact_context));
        c.restarts[0].turns_remaining = 0.;
        assert!(choices(&s, &c).is_err());
    }
    #[test]
    fn six_cells_preserve_zero_as_a_real_selection_and_stop_before_the_defender_choice() {
        let (s, c) = fixture();
        assert_eq!(
            choices(&s, &c).unwrap(),
            (0..6)
                .map(|cell| Choice::PenaltyCell { cell })
                .collect::<Vec<_>>()
        );
        let original = serde_json::to_value(&c).unwrap();
        for cell in 0..6 {
            let next = preview(&s, &c, &Choice::PenaltyCell { cell }).unwrap();
            let p = next.contact_context.restarts[0].phase.as_ref().unwrap();
            assert_eq!(p.move_count, 2);
            assert_eq!(p.active_team, 1);
            assert_eq!(p.penalty.as_ref().unwrap().fw_select, Some(cell));
            assert_eq!(p.penalty.as_ref().unwrap().gk_select, None);
            assert_eq!(next.contact_context.restarts[0].turns_remaining, 0.);
            assert_eq!(next.contact_context.restarts[1].turns_remaining, 1.);
            assert!(!next.ready_for_play);
            assert_eq!(
                serde_json::to_value(&next.scene).unwrap(),
                serde_json::to_value(&s).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&next.contact_context.game).unwrap(),
                serde_json::to_value(&c.game).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&next.contact_context.players).unwrap(),
                serde_json::to_value(&c.players).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&next.contact_context.campaign_generator).unwrap(),
                serde_json::to_value(&c.campaign_generator).unwrap()
            );
        }
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
    }
    #[test]
    fn intro_and_ready_states_allow_aiming_but_not_injured_or_finished_phases() {
        let (s, mut c) = fixture();
        c.restarts[0].phase.as_mut().unwrap().move_count = 1;
        assert_eq!(choices(&s, &c).unwrap().len(), 6);
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .continue_mode = true;
        assert!(choices(&s, &c).is_err());
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .continue_mode = false;
        c.turn_state.as_mut().unwrap().terminated = true;
        assert!(choices(&s, &c).is_err());
    }
    #[test]
    fn invalid_cells_placement_commands_and_missing_participants_are_rejected() {
        let (mut s, c) = fixture();
        for choice in [
            Choice::PenaltyCell { cell: 6 },
            Choice::Skip,
            Choice::Place {
                player: 2,
                position: [8, 3],
            },
        ] {
            assert!(preview(&s, &c, &choice).is_err());
        }
        s.players.retain(|p| p.id != 101);
        assert!(choices(&s, &c).is_err());
    }
    #[test]
    fn legacy_penalty_metadata_remains_readable_and_invalid_selected_cells_fail_validation() {
        assert_eq!(cell_label(0), "Lower left");
        assert_eq!(cell_label(3), "Upper left");
        let (_, mut c) = fixture();
        let phase = c.restarts[0].phase.as_mut().unwrap();
        let mut json = serde_json::to_value(&phase.penalty).unwrap();
        json.as_object_mut().unwrap().remove("fw_select");
        json.as_object_mut().unwrap().remove("gk_select");
        let restored: Penalty = serde_json::from_value(json).unwrap();
        assert_eq!(restored.fw_select, None);
        assert_eq!(restored.gk_select, None);
        phase.penalty.as_mut().unwrap().gk_select = Some(6);
        assert!(phase.validate().is_err());
    }
}

#[derive(Clone, serde::Serialize)]
pub struct Resolution {
    pub outcome: String,
    pub accuracy_roll: u32,
    pub accuracy_threshold: f32,
    pub shooting_cell: u8,
    pub goalkeeper_cell: u8,
    pub goal: bool,
}
fn rules() -> &'static serde_json::Value {
    static DATA: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/penalty.json")).unwrap())
}
pub(crate) fn kick_chance(s: &Scene, id: u32, cell: u8) -> Result<f32> {
    let p = s
        .players
        .iter()
        .find(|p| p.id == id)
        .ok_or("Missing penalty shooter")?;
    let base = rules()["chance"][cell as usize]
        .as_f64()
        .ok_or("Invalid penalty target")? as f32;
    let prec = ((effective_attributes(p, &s.weather)[0] / 100.) as f32) * 100.;
    let mut boost = crate::native_math::round(prec * rules()["control"].as_f64().unwrap() as f32);
    if base + boost > 99. {
        boost = 99. - base;
    }
    if boost < 0. {
        boost = 0.;
    }
    Ok(base + boost)
}
pub(crate) fn history(c: &mut Captured, side: usize, event: &str, cell: u8) -> Result<()> {
    use crate::roster::Value;
    if !c.restarts[side].penalty_statistics_known {
        return Err("Penalty history was not captured; refresh the running game".into());
    }
    let Some(stats) = c.restarts[side].penalty_statistics.as_mut() else {
        return Ok(());
    };
    if stats.member(event).is_none_or(|v| matches!(v, Value::Null)) {
        stats.put(event, Value::Vector(vec![0.; 6]))?;
    }
    let Value::Vector(values) = stats
        .member_mut(event)
        .ok_or("Missing penalty history vector")?
    else {
        return Err("Invalid penalty history vector".into());
    };
    if values.len() != 6 || values.iter().any(|v| !v.is_finite() || *v < 0.) {
        return Err("Invalid penalty history counters".into());
    }
    values[cell as usize] += 1.;
    Ok(())
}
pub(crate) fn preview(
    s: &Scene,
    c: &Captured,
    choice: &crate::restart_decisions::Choice,
    snapshot: Option<&crate::draw_forecast::Snapshot>,
) -> Result<crate::restart_decisions::Preview> {
    let (_, phase) = selection_phase(c)?;
    if phase.move_count != 2 {
        return preview_attack(s, c, choice);
    }
    if !choices(s, c)?.contains(choice) {
        return Err("Choose one of the six goalkeeper cells".into());
    }
    let crate::restart_decisions::Choice::PenaltyCell { cell } = choice else {
        unreachable!()
    };
    let mut rng = snapshot
        .ok_or("Read the running game to capture the penalty generator")?
        .clone();
    rng.validate()?;
    let mut scene = s.clone();
    let mut context = c.clone();
    let p = phase.penalty.as_ref().unwrap();
    let shoot = p.fw_select.ok_or("Missing selected shooting cell")?;
    let chance = kick_chance(s, p.taker, shoot)?;
    let mut raw = vec![];
    let roll = rng.integer(100, &mut raw);
    let missed = roll as f32 > chance;
    let saved = !missed && shoot == *cell;
    let goal = !missed && !saved;
    let attack = phase.kick_team as usize;
    let defend = 1 - attack;
    crate::action_progress::team_stat(&mut context, attack, "kick_count", 1.)?;
    history(&mut context, defend, "defense_jump", *cell)?;
    let start = |id: u32| -> Result<[i32; 2]> {
        c.players
            .get(&id)
            .and_then(|p| p.start_position)
            .ok_or_else(|| "Missing penalty positional-XP origin".into())
    };
    if missed {
        crate::action_progress::trace_stat(&mut context, attack, "penalty_missed", 1.)?;
        history(&mut context, attack, "attack_miss", shoot)?;
        history(&mut context, defend, "defense_miss", shoot)?;
        crate::action_progress::experience(
            &mut context,
            p.keeper,
            "penalti",
            1,
            Some(start(p.keeper)?),
        )?;
    } else if saved {
        crate::action_progress::trace_stat(&mut context, defend, "penalty_taken", 1.)?;
        crate::action_progress::trace_stat(&mut context, attack, "penalty_fail", 1.)?;
        crate::action_progress::success(
            &mut context,
            p.keeper,
            rules()["save_rating"].as_f64().unwrap() as f32,
        )?;
        crate::action_progress::player_stat(&mut context, p.keeper, "save")?;
        crate::action_progress::player_stat(&mut context, p.keeper, "penalti_save")?;
        crate::action_progress::team_stat(&mut context, defend, "save_count", 1.)?;
        history(&mut context, defend, "defense_taken", shoot)?;
        history(&mut context, attack, "attack_taken", shoot)?;
        crate::action_progress::experience(
            &mut context,
            p.taker,
            "penalti",
            0,
            Some(start(p.taker)?),
        )?;
        crate::action_progress::experience(
            &mut context,
            p.keeper,
            "penalti",
            2,
            Some(start(p.keeper)?),
        )?;
    } else {
        crate::action_progress::trace_stat(&mut context, attack, "penalty_scored", 1.)?;
        crate::action_progress::success(
            &mut context,
            p.taker,
            rules()["goal_rating"].as_f64().unwrap() as f32,
        )?;
        crate::action_progress::player_stat(&mut context, p.taker, "goal")?;
        crate::action_progress::player_stat(&mut context, p.taker, "penalti_goal")?;
        history(&mut context, attack, "attack_goal", shoot)?;
        history(&mut context, defend, "defense_goal", shoot)?;
        crate::action_progress::experience(
            &mut context,
            p.taker,
            "penalti",
            2,
            Some(start(p.taker)?),
        )?;
        crate::action_progress::experience(
            &mut context,
            p.keeper,
            "penalti",
            0,
            Some(start(p.keeper)?),
        )?;
        crate::action_progress::uncredited_goal(&mut context, attack)?;
    }
    let t = context
        .turn_state
        .as_mut()
        .ok_or("Missing penalty turn state")?;
    t.extra_points = [0; 2];
    if context.game.duration >= t.max_duration {
        context.game.duration = t.max_duration;
        t.terminated = true;
    }
    let ended = t.terminated;
    for r in &mut context.restarts {
        r.phase = None;
    }
    if goal {
        if !ended {
            context.turn_state.as_mut().unwrap().ball_age = 0;
            crate::arrangements::penalty_reset(
                &mut scene,
                &mut context,
                defend as u8,
                false,
                &mut rng,
                &mut raw,
            )?;
        }
    } else {
        let ball = Some(p.keeper);
        crate::turns::sync_ball_slots(&scene, &mut context, ball);
        context.ball_hand = !missed;
        let mut position =
            crate::play_calculator::point(scene.players.iter().find(|q| q.id == p.keeper).unwrap());
        crate::turns::finish_penalty(
            &mut scene,
            &mut context,
            &mut rng,
            &mut raw,
            ball,
            &mut position,
            attack as u8,
        )?;
        // A caught penalty changes the owner and hand flags, but the native
        // completion callback invokes setup_advance_begin(from_penalti=1)
        // without writing state.ball_pos. Only the missed-shot gate restart
        // replaces that retained coordinate.
        if missed { context.ball_position = position; }
        scene.ball = p.keeper;
        if missed && !ended {
            crate::arrangements::penalty_reset(
                &mut scene,
                &mut context,
                defend as u8,
                true,
                &mut rng,
                &mut raw,
            )?;
        }
        if !ended {
            crate::turn_patches::update_action(&mut scene, &mut context, Some(p.keeper), 0, None)?;
        }
    }
    if ended {
        for r in &mut context.restarts {
            r.turns_remaining = 0.;
        }
    }
    context.synchronize_roster(&scene)?;
    let result = Resolution {
        outcome: if missed {
            "Penalty missed"
        } else if saved {
            "Penalty saved"
        } else {
            "Penalty scored"
        }
        .into(),
        accuracy_roll: roll,
        accuracy_threshold: chance,
        shooting_cell: shoot,
        goalkeeper_cell: *cell,
        goal,
    };
    Ok(crate::restart_decisions::Preview {
        scene,
        active_team: context.active_team(),
        contact_context: context,
        ready_for_play: !ended,
        draw_snapshot: Some(rng),
        raw,
        penalty_result: Some(result),
    })
}

#[cfg(test)]
mod resolution_tests {
    use super::*;
    use crate::{draw_forecast::Snapshot, restart_decisions::Choice, roster::Value};
    fn word(mut y: u32) -> u32 {
        let mut x = y;
        for _ in 0..2 {
            x = y ^ (x >> 18);
        }
        y = x;
        for _ in 0..3 {
            x = y ^ ((x << 15) & 0xefc60000);
        }
        y = x;
        for _ in 0..5 {
            x = y ^ ((x << 7) & 0x9d2c5680);
        }
        y = x;
        for _ in 0..3 {
            x = y ^ (x >> 11);
        }
        x
    }
    fn fixture(draw: u32) -> (Scene, Captured, Snapshot) {
        let (mut c, mut s) = crate::movement::tests::skill_progress_fixture("skill_head_play", 1.);
        for p in &mut s.players {
            p.attributes[0] = 1.;
            c.players
                .get_mut(&p.id)
                .unwrap()
                .attribute_model
                .as_mut()
                .unwrap()
                .base[0] = 1.;
        }
        for r in &mut c.restarts {
            r.penalty_statistics_known = true;
            r.penalty_statistics = Some(Value::Object(vec![(
                "attack_goal".into(),
                Value::Vector(vec![0.; 6]),
            )]));
            let roster = r.roster.as_mut().unwrap();
            let n = roster.active[0].class_exp.len();
            for p in &mut roster.players {
                p.put("class_exp", Value::Vector(vec![0.; n])).unwrap();
            }
        }
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_reflect = None;
        begin(&s, &mut c, 0, Some(2), [8, 3]).unwrap();
        let phase = c.restarts[0].phase.as_mut().unwrap();
        phase.move_count = 2;
        phase.active_team = 1;
        phase.penalty.as_mut().unwrap().taker = 2;
        phase.penalty.as_mut().unwrap().fw_select = Some(3);
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 1.;
        let mut rng: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        rng.generator.words = vec![0; 624];
        rng.generator.cursor = 0;
        rng.generator.words[0] = word(((draw as u64 * (1u64 << 32) + 99) / 100) as u32);
        rng.balanced = true;
        rng.low_random = 3;
        rng.human = [false, true];
        (s, c, rng)
    }
    fn xp(c: &Captured, side: usize, id: u32) -> f32 {
        let r = c.restarts[side].roster.as_ref().unwrap();
        let p = r.active.iter().find(|p| p.field_id == id).unwrap();
        let stored = match r.players[p.manage_id as usize].member("class_exp2") {
            Some(Value::Vector(v)) => v.iter().sum::<f32>(),
            _ => 0.,
        };
        p.class_exp.iter().sum::<f32>() + stored
    }
    fn rating(c: &Captured, side: usize, id: u32) -> f32 {
        c.restarts[side]
            .roster
            .as_ref()
            .unwrap()
            .active
            .iter()
            .find(|p| p.field_id == id)
            .unwrap()
            .success_count
    }
    #[test]
    fn threshold_is_inclusive_and_native_hundred_cell_is_not_capped_to_ninety_nine() {
        let (s, c, r) = fixture(70);
        assert_eq!(kick_chance(&s, 2, 3).unwrap(), 70.);
        assert_eq!(kick_chance(&s, 2, 1).unwrap(), 100.);
        let f = preview(&s, &c, &Choice::PenaltyCell { cell: 0 }, Some(&r)).unwrap();
        assert_eq!(f.penalty_result.as_ref().unwrap().accuracy_roll, 70);
        assert!(f.penalty_result.unwrap().goal);
        let (s, c, r) = fixture(71);
        let f = preview(&s, &c, &Choice::PenaltyCell { cell: 0 }, Some(&r)).unwrap();
        assert_eq!(f.penalty_result.unwrap().outcome, "Penalty missed");
    }
    #[test]
    fn miss_save_goal_have_distinct_native_xp_ratings_stats_and_restart_flags() {
        for kind in ["miss", "save", "goal"] {
            let (s, c, r) = fixture(if kind == "miss" { 99 } else { 0 });
            let a = xp(&c, 0, 2);
            let k = xp(&c, 1, 101);
            let ar = rating(&c, 0, 2);
            let kr = rating(&c, 1, 101);
            let before = serde_json::to_value((&s, &c, &r)).unwrap();
            let f = preview(
                &s,
                &c,
                &Choice::PenaltyCell {
                    cell: if kind == "save" { 3 } else { 0 },
                },
                Some(&r),
            )
            .unwrap();
            let n = &f.contact_context;
            assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
            assert_eq!(n.game.duration, c.game.duration);
            assert!(n.restarts.iter().all(|r| r.phase.is_none()));
            assert_eq!(n.restarts[1].turns_remaining, 3.);
            assert_eq!(n.restarts[0].turns_remaining, 0.);
            assert_eq!(f.draw_snapshot.as_ref().unwrap().history, r.history);
            assert_eq!(
                f.draw_snapshot.as_ref().unwrap().generator.index,
                r.generator.index + f.raw.len() as u32
            );
            assert_eq!(rating(n, 0, 2) - ar, if kind == "goal" { 2. } else { 0. });
            assert_eq!(rating(n, 1, 101) - kr, if kind == "save" { 3. } else { 0. });
            assert_eq!(
                xp(n, 0, 2) - a,
                if kind == "goal" {
                    5.
                } else if kind == "save" {
                    2.
                } else {
                    0.
                }
            );
            assert_eq!(
                xp(n, 1, 101) - k,
                if kind == "goal" {
                    3.
                } else if kind == "save" {
                    8.
                } else {
                    2.
                }
            );
            assert_eq!(
                n.restarts[0].roster.as_ref().unwrap().score
                    - c.restarts[0].roster.as_ref().unwrap().score,
                if kind == "goal" { 1. } else { 0. }
            );
            assert_eq!(n.restarts[1].goal_kick, kind == "miss");
            assert_eq!(n.restarts[1].first_move, kind != "save");
            assert_eq!(n.ball_hand, kind == "save");
            assert_eq!(
                n.turn_state.as_ref().unwrap().ball_age,
                if kind == "goal" {
                    0
                } else {
                    c.turn_state.as_ref().unwrap().ball_age + 1
                }
            );
            let event = if kind == "miss" {
                "defense_miss"
            } else if kind == "save" {
                "defense_taken"
            } else {
                "defense_goal"
            };
            let stats = n.restarts[1].penalty_statistics.as_ref().unwrap();
            let Value::Vector(v) = stats.member(event).unwrap() else {
                panic!()
            };
            assert_eq!(v[3], 1.);
        }
    }
    #[test]
    fn period_end_records_result_without_starting_another_turn_or_restoring_formation() {
        for goal in [false, true] {
            let (s, mut c, r) = fixture(0);
            c.game.duration = 45.;
            let before: Vec<_> = s
                .players
                .iter()
                .map(|p| (p.id, p.x, p.y, p.energy))
                .collect();
            let f = preview(
                &s,
                &c,
                &Choice::PenaltyCell {
                    cell: if goal { 0 } else { 3 },
                },
                Some(&r),
            )
            .unwrap();
            assert!(!f.ready_for_play);
            assert!(f.contact_context.turn_state.as_ref().unwrap().terminated);
            assert!(f
                .contact_context
                .restarts
                .iter()
                .all(|r| r.turns_remaining == 0.));
            assert_eq!(f.raw.len(), 1);
            if goal {
                assert_eq!(
                    f.scene
                        .players
                        .iter()
                        .map(|p| (p.id, p.x, p.y, p.energy))
                        .collect::<Vec<_>>(),
                    before
                );
            }
        }
    }
    #[test]
    fn penalty_turn_switch_skips_cf_reactions_and_spends_no_heat_energy() {
        let (mut s, mut c, r) = fixture(0);
        s.weather = "hot".into();
        let cf = s
            .players
            .iter()
            .find(|p| p.team == 1 && p.id != 101)
            .unwrap()
            .id;
        for p in &mut s.players {
            if p.team == 0 && !p.is_goalkeeper() {
                p.x = 2;
                p.y = (p.id % 6) as i32;
            }
            let n = c.players.get_mut(&p.id).unwrap();
            n.position = [p.x, p.y];
            if p.id == cf {
                p.x = 3;
                p.y = 3;
                n.position = [3, 3];
                p.class = "CF".into();
                n.attribute_model.as_mut().unwrap().class = "cf".into();
                n.role = Some("fw".into());
            }
        }
        let before: Vec<_> = s
            .players
            .iter()
            .map(|p| (p.id, p.x, p.y, p.energy))
            .collect();
        let f = preview(&s, &c, &Choice::PenaltyCell { cell: 3 }, Some(&r)).unwrap();
        assert_eq!(
            f.raw.len(),
            1,
            "no three-key CF sequence or presentation draws in the match generator"
        );
        assert_eq!(
            f.scene
                .players
                .iter()
                .map(|p| (p.id, p.x, p.y, p.energy))
                .collect::<Vec<_>>(),
            before
        );
        assert!(f.contact_context.players.values().all(|p| !p.unavailable));
    }
    #[test]
    fn recommender_ranks_the_known_shot_save_above_conceding_without_an_ai_choice() {
        let (s, mut c, r) = fixture(0);
        c.game.duration = 45.;
        let e = crate::turn_search::evaluate(
            &s,
            &r,
            &c,
            crate::turn_search::Options {
                max_actions: 1,
                results: 6,
                beam_width: 6,
                replay_budget: 40,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(e.lines.len(), 6);
        assert_eq!(
            e.lines[0].steps[0].restart_choice,
            Some(Choice::PenaltyCell { cell: 3 })
        );
        assert!(e.lines[0].steps[0].outcome.contains("Penalty saved"));
        assert!(e.lines.iter().all(|l| l.complete
            && l.stop == "Period ended"
            && l.steps[0].action == "penalty_defend"));
        assert!(e.lines.iter().any(|l| l.goals[0] == 1.));
    }
    #[test]
    fn freshly_captured_null_table_history_initializes_only_the_observed_events() {
        let (s, mut c, r) = fixture(0);
        let keys = [
            "attack_goal",
            "attack_miss",
            "attack_taken",
            "defense_goal",
            "defense_miss",
            "defense_taken",
            "defense_jump",
        ];
        c.restarts[0].penalty_statistics = None;
        c.restarts[1].penalty_statistics = Some(Value::Table(
            keys.iter().map(|k| ((*k).into(), Value::Null)).collect(),
        ));
        let before = serde_json::to_value(&c).unwrap();
        let f = preview(&s, &c, &Choice::PenaltyCell { cell: 0 }, Some(&r)).unwrap();
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        let stats = f.contact_context.restarts[1]
            .penalty_statistics
            .as_ref()
            .unwrap();
        assert!(matches!(stats, Value::Table(_)));
        let Value::Vector(jump) = stats.member("defense_jump").unwrap() else {
            panic!()
        };
        assert_eq!(jump, &vec![1., 0., 0., 0., 0., 0.]);
        let Value::Vector(goal) = stats.member("defense_goal").unwrap() else {
            panic!()
        };
        assert_eq!(goal, &vec![0., 0., 0., 1., 0., 0.]);
        assert!(matches!(stats.member("attack_goal"), Some(Value::Null)));
        assert!(f.contact_context.restarts[0].penalty_statistics.is_none());
    }
    #[test]
    fn old_or_incomplete_capture_never_invents_a_shooting_cell_or_random_state() {
        let (s, mut c, r) = fixture(0);
        assert!(preview(&s, &c, &Choice::PenaltyCell { cell: 0 }, None).is_err());
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .fw_select = None;
        assert!(preview(&s, &c, &Choice::PenaltyCell { cell: 0 }, Some(&r)).is_err());
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .fw_select = Some(0);
        c.restarts[0].penalty_statistics_known = false;
        assert!(preview(&s, &c, &Choice::PenaltyCell { cell: 0 }, Some(&r)).is_err());
    }
}

#[cfg(test)]
mod continuation_tests {
    use super::*;
    use crate::{
        field_cohort::Change, field_match_reload::Applied, field_reload::ReloadEffect,
        roster::Value,
    };
    fn applied(changes: Vec<Change>, references: Vec<(u32, Option<u32>)>) -> Applied {
        Applied {
            effect: ReloadEffect::default(),
            changes,
            removed_manage: vec![],
            references,
            touch_formation: false,
        }
    }
    fn change(outgoing: u32, incoming: u32) -> Change {
        Change {
            incoming,
            outgoing,
            incoming_manage: 0,
            outgoing_manage: 0,
            context: None,
            previous: Value::Null,
            player: Value::Null,
        }
    }
    fn fixture() -> (Scene, Captured) {
        let (s, mut c) = crate::arrangements::tests::fixture();
        begin(&s, &mut c, 0, Some(2), [8, 3]).unwrap();
        (s, c)
    }
    #[test]
    fn continuation_reselects_without_spending_time_or_aging_the_ball_and_keeps_raw_cells() {
        let (mut s, mut c) = fixture();
        let mut extra = s.players.iter().find(|p| p.id == 2).unwrap().clone();
        extra.id = 3;
        extra.attributes[0] = 200.;
        extra.x = 5;
        extra.y = 4;
        let mut native = c.players[&2].clone();
        native.id = 3;
        native.position = [5, 4];
        c.players.insert(3, native);
        s.players.push(extra);
        let p = c.restarts[0].phase.as_mut().unwrap();
        p.move_count = 2;
        p.active_team = 1;
        p.penalty.as_mut().unwrap().continue_mode = true;
        p.penalty.as_mut().unwrap().fw_select = Some(4);
        p.penalty.as_mut().unwrap().gk_select = Some(1);
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 1.;
        let before = serde_json::to_value((
            &s,
            &c.players,
            &c.game,
            &c.turn_state,
            &c.campaign_generator,
        ))
        .unwrap();
        after_manual_changes(&s, &mut c, &applied(vec![], vec![])).unwrap();
        assert_eq!(
            serde_json::to_value((
                &s,
                &c.players,
                &c.game,
                &c.turn_state,
                &c.campaign_generator
            ))
            .unwrap(),
            before
        );
        let p = c.restarts[0].phase.as_ref().unwrap();
        let m = p.penalty.as_ref().unwrap();
        assert_eq!(p.move_count, 0);
        assert_eq!(p.active_team, 0);
        assert_eq!((m.taker, m.keeper), (3, 101));
        assert!(!m.continue_mode);
        assert_eq!((m.fw_select, m.gk_select), (Some(4), Some(1)));
        assert_eq!(
            [c.restarts[0].turns_remaining, c.restarts[1].turns_remaining],
            [1., 0.]
        );
        assert_eq!(choices(&s, &c).unwrap().len(), 6);
    }
    #[test]
    fn continuing_does_not_heal_or_skip_the_highest_accuracy_injured_taker() {
        let (s, mut c) = fixture();
        c.players.get_mut(&2).unwrap().injured = true;
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .continue_mode = true;
        after_manual_changes(&s, &mut c, &applied(vec![], vec![])).unwrap();
        let p = c.restarts[0]
            .phase
            .as_ref()
            .unwrap()
            .penalty
            .as_ref()
            .unwrap();
        assert_eq!(p.taker, 2);
        assert!(p.continue_mode);
        assert!(c.players[&2].injured);
        assert!(choices(&s, &c).is_err());
    }
    #[test]
    fn healthy_penalty_uses_explicit_object_replacements_without_numeric_id_cascades() {
        let (s, mut c) = fixture();
        c.restarts[0].phase.as_mut().unwrap().move_count = 1;
        after_manual_changes(
            &s,
            &mut c,
            &applied(vec![change(2, 3), change(3, 2)], vec![(101, Some(102))]),
        )
        .unwrap();
        let phase = c.restarts[0].phase.as_ref().unwrap();
        let p = phase.penalty.as_ref().unwrap();
        assert_eq!((p.taker, p.keeper), (3, 102));
        assert_eq!(phase.move_count, 1);
    }
}
