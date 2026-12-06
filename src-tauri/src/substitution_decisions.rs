//! Manager bench choices use native immediate restart windows or publish a
//! pending roster for the next native stoppage/contact lifecycle.
use crate::{discipline::Captured, format::Result, play_calculator::Scene, roster::Value};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub team: u8,
    pub outgoing: usize,
    pub incoming: usize,
}
#[derive(Serialize)]
pub struct Preview {
    pub scene: Scene,
    pub contact_context: Captured,
    pub choice: Choice,
    pub outgoing_name: String,
    pub incoming_name: String,
    pub detail: String,
    pub immediate: bool,
    pub saved_only: bool,
}
fn eligible_context(c: &Captured, team: u8) -> Result<()> {
    if team > 1 {
        return Err("Invalid substitution team".into());
    }
    match c.manual_changes_allowed {
        Some(true) => (),
        Some(false) => return Err("Manager changes are disabled in this match".into()),
        None => return Err("Manager access was not captured; read the running game again".into()),
    }
    let turn = c
        .turn_state
        .as_ref()
        .ok_or("Missing native manager clock")?;
    if turn.terminated {
        return Err("The period has ended".into());
    }
    saved_only(c)?;
    if let Some(phase) = c.restarts.iter().find_map(|r| r.phase.as_ref()) {
        phase.validate()?;
        if phase.active_team != team {
            return Err("Cannot choose a substitution for the inactive restart side".into());
        }
    }
    if c.restarts[team as usize].turns_remaining <= 0. {
        return Err("Cannot choose substitutions for the inactive team".into());
    }
    let r = c.restarts[team as usize]
        .roster
        .as_ref()
        .ok_or("Missing native substitution roster")?;
    if !r.human || !r.local {
        return Err("Cannot choose an opponent substitution".into());
    }
    Ok(())
}
/// Manager confirmation always saves a backup. In the audited installation,
/// penalti_mode is emitted but penati_mode is tested, so no push/load follows.
/// State 3 explicitly routes through show_plan_changes instead.
pub fn saved_only(c: &Captured) -> Result<bool> {
    if c.restarts.iter().any(|r| {
        r.phase
            .as_ref()
            .is_some_and(|p| p.kind == "penalty" && p.move_count != 3)
    }) {
        match c.penalty_manager_dispatch {
            Some(false) => Ok(true),
            _ => Err("Penalty manager dispatch was not verified for this game installation".into()),
        }
    } else {
        Ok(false)
    }
}
/// Exact show_hint(changes=1) windows. At later placement steps the same
/// manager button calls show_plan_changes and publishes pending changes.
pub fn immediate(c: &Captured, team: u8) -> Result<bool> {
    if team > 1 {
        return Err("Invalid substitution team".into());
    }
    if let Some(p) = c.restarts.iter().find_map(|r| r.phase.as_ref()) {
        p.validate()?;
        return match p.kind.as_str() {
            "throw_in" => Ok([0, 2].contains(&p.move_count)),
            "corner" => Ok([0, 3].contains(&p.move_count)),
            "free_kick" => Ok([0, 4].contains(&p.move_count)),
            "penalty" => {
                saved_only(c)?;
                Ok(false)
            }
            _ => Err("Unsupported substitution restart".into()),
        };
    }
    let r = &c.restarts[team as usize];
    // breach_phase(free_mode=1) emits input.free_kick and three points;
    // the post-wall free_mode=0 emits only breach_mode and two points.
    // The common breach_kick marker alone cannot distinguish these hints.
    Ok(r.goal_kick || (r.free_kick && r.turns_remaining == 3.))
}
pub fn choices(c: &Captured, team: u8) -> Result<Vec<Choice>> {
    eligible_context(c, team)?;
    let r = c.restarts[team as usize].roster.as_ref().unwrap();
    let mut result = vec![];
    for dst in &r.active {
        for incoming in 0..r.players.len() {
            if r.can_manual_substitute(dst.manage_id as usize, incoming)? {
                result.push(Choice {
                    team,
                    outgoing: dst.manage_id as usize,
                    incoming,
                });
            }
        }
    }
    Ok(result)
}
pub(crate) fn name(c: &Captured, s: &Scene, team: usize, manage: usize) -> String {
    let r = c.restarts[team].roster.as_ref().unwrap();
    r.active
        .iter()
        .find(|m| m.manage_id as usize == manage)
        .and_then(|m| s.players.iter().find(|p| p.id == m.field_id))
        .map(|p| p.name.clone())
        .or_else(|| {
            r.reload
                .as_ref()
                .and_then(|r| r.display_names.as_ref())
                .and_then(|names| names.get(manage))
                .cloned()
                .flatten()
        })
        .unwrap_or_else(|| format!("Player {}", manage + 1))
}
#[derive(Serialize)]
pub struct OptionView {
    pub immediate: bool,
    pub saved_only: bool,
    pub choice: Choice,
    pub outgoing_name: String,
    pub incoming_name: String,
}
pub fn options(s: &Scene, c: &Captured, team: u8) -> Result<Vec<OptionView>> {
    choices(c, team)?
        .into_iter()
        .map(|choice| {
            Ok(OptionView {
                immediate: immediate(c, team)?,
                saved_only: saved_only(c)?,
                outgoing_name: name(c, s, team as usize, choice.outgoing),
                incoming_name: name(c, s, team as usize, choice.incoming),
                choice,
            })
        })
        .collect()
}
pub fn preview(s: &Scene, c: &Captured, choice: &Choice) -> Result<Preview> {
    eligible_context(c, choice.team)?;
    let outgoing_name = name(c, s, choice.team as usize, choice.outgoing);
    let incoming_name = name(c, s, choice.team as usize, choice.incoming);
    let saved_only = saved_only(c)?;
    let mut next = c.clone();
    next.synchronize_roster(s)?;
    // show_plan_changes opens after field_action.save_teams. The manager
    // edits campaign placements, preserving the active runtime cohort.
    for r in &mut next.restarts {
        r.roster
            .as_mut()
            .ok_or("Missing native manager opponent roster")?
            .save_team(false)?;
    }
    let time = crate::roster::time_position(
        next.game.duration,
        next.turn_state.as_ref().unwrap().duration_base,
        45.,
    )?;
    next.restarts[choice.team as usize]
        .roster
        .as_mut()
        .unwrap()
        .stage_manual_substitution(choice.outgoing, choice.incoming)?;
    if saved_only {
        next.restarts[choice.team as usize]
            .roster
            .as_mut()
            .unwrap()
            .save_replacement_backup(time)?;
    } else {
        next.restarts[choice.team as usize]
            .roster
            .as_mut()
            .unwrap()
            .confirm_manual_substitutions(time)?;
        // push_changes publishes BOTH campaign squads' current backup indices.
        // It does not invoke load_changes unless an explicit load option is set.
        for r in &mut next.restarts {
            let r = r.roster.as_mut().unwrap();
            let Value::Object(backups) = r.replacement.required("backup")? else {
                return Err("Expected native replacement backups".into());
            };
            let latest = backups
                .len()
                .checked_sub(1)
                .ok_or("Missing native initial replacement backup")?;
            r.replacement
                .put("required", Value::Number(latest as f64))?;
        }
    }
    let immediate = immediate(&next, choice.team)?;
    let mut scene = s.clone();
    if immediate {
        crate::field_match_reload::manual_setup(&mut next, &mut scene, choice.team as usize)?;
    }
    Ok(Preview {
        immediate,
        saved_only,
        scene,
        contact_context: next,
        choice: choice.clone(),
        detail: format!(
            "{}",
            if saved_only {
                format!("Save {incoming_name} for {outgoing_name} in the manager backup; this game version does not publish or load the penalty change")
            } else if immediate {
                format!("{incoming_name} replaces {outgoing_name} now during restart setup")
            } else {
                format!("{incoming_name} replaces {outgoing_name} at the next native substitution stoppage")
            }
        ),
        outgoing_name,
        incoming_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Captured, Scene, crate::draw_forecast::Generator) {
        let (mut c, s, r) = crate::field_match_reload::tests::fixture();
        c.manual_changes_allowed = Some(true);
        (c, s, r)
    }
    #[test]
    fn publishing_a_manual_choice_preserves_field_clock_energy_and_both_generators() {
        let (c, s, rng) = fixture();
        let choice = Choice {
            team: 0,
            outgoing: 1,
            incoming: 2,
        };
        assert!(choices(&c, 0).unwrap().contains(&choice));
        let before = serde_json::to_value((&s, &c)).unwrap();
        let p = preview(&s, &c, &choice).unwrap();
        assert_eq!(serde_json::to_value((&s, &c)).unwrap(), before);
        assert_eq!(
            serde_json::to_value(&p.scene).unwrap(),
            serde_json::to_value(&s).unwrap()
        );
        assert_eq!(p.contact_context.game.duration, c.game.duration);
        assert_eq!(
            serde_json::to_value(&p.contact_context.turn_state).unwrap(),
            serde_json::to_value(&c.turn_state).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&p.contact_context.campaign_generator).unwrap(),
            serde_json::to_value(&rng).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&p.contact_context.players).unwrap(),
            serde_json::to_value(&c.players).unwrap()
        );
        for side in 0..2 {
            let old = c.restarts[side].roster.as_ref().unwrap();
            let now = p.contact_context.restarts[side].roster.as_ref().unwrap();
            assert_eq!(
                serde_json::to_value(&now.active).unwrap(),
                serde_json::to_value(&old.active).unwrap()
            );
        }
        let r = p.contact_context.restarts[0].roster.as_ref().unwrap();
        assert_eq!(
            r.players[1].member("replace").and_then(Value::text),
            Some("del_pending")
        );
        assert_eq!(
            r.players[2].member("replace").and_then(Value::text),
            Some("add_pending")
        );
        assert_eq!(
            r.replacement
                .required("change_left")
                .unwrap()
                .number()
                .unwrap(),
            2.
        );
        assert_ne!(
            r.replacement.required("required").unwrap(),
            r.replacement.required("loaded").unwrap()
        );
        assert!(!choices(&p.contact_context, 0).unwrap().contains(&choice));
    }
    #[test]
    fn pending_choice_is_loaded_by_the_next_native_goal_restart_not_by_confirmation() {
        let (c, s, mut rng) = fixture();
        let p = preview(
            &s,
            &c,
            &Choice {
                team: 0,
                outgoing: 1,
                incoming: 2,
            },
        )
        .unwrap();
        let mut c = p.contact_context;
        let mut s = p.scene;
        let mut raw = vec![];
        c.ball_hand = false;
        c.ball_head = false;
        let t = crate::arrangements::complete(
            &mut s,
            &mut c,
            true,
            [11, 3],
            0,
            true,
            Some((&mut rng, &mut raw)),
        )
        .unwrap()
        .unwrap();
        assert!(t
            .owner
            .is_some_and(|id| s.players.iter().any(|p| p.id == id && p.team == 1)));
        assert!(s
            .players
            .iter()
            .any(|p| p.team == 0 && p.name == "Incoming"));
        assert!(!s
            .players
            .iter()
            .any(|p| p.team == 0 && p.name == "Outgoing"));
        let r = c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(
            r.players[1].member("replace").and_then(Value::text),
            Some("del")
        );
        assert_eq!(
            r.replacement.required("required").unwrap(),
            r.replacement.required("loaded").unwrap()
        );
    }
    #[test]
    fn missing_or_disabled_manager_access_and_opponent_choices_are_rejected() {
        let (mut c, s, _) = fixture();
        let choice = Choice {
            team: 0,
            outgoing: 1,
            incoming: 2,
        };
        assert!(preview(
            &s,
            &c,
            &Choice {
                team: 1,
                ..choice.clone()
            }
        )
        .is_err());
        for permission in [None, Some(false)] {
            c.manual_changes_allowed = permission;
            assert!(preview(&s, &c, &choice).is_err());
        }
        c.manual_changes_allowed = Some(true);
        c.turn_state.as_mut().unwrap().terminated = true;
        assert!(preview(&s, &c, &choice).is_err());
    }
}

#[cfg(test)]
mod restart_tests {
    use super::*;
    #[test]
    fn setup_windows_load_immediately_but_later_placements_only_publish_pending_changes() {
        for (kind, total, windows) in [
            ("throw_in", 4, vec![0, 2]),
            ("corner", 6, vec![0, 3]),
            ("free_kick", 7, vec![0, 4]),
        ] {
            for count in 0..total {
                let (mut c, s, _) = crate::field_match_reload::tests::fixture();
                c.manual_changes_allowed = Some(true);
                c.ball_hand = false;
                c.ball_head = false;
                c.restarts[0].phase = Some(crate::arrangements::Phase {
                    kind: kind.into(),
                    kick_team: 0,
                    active_team: 0,
                    move_count: count,
                    throw_range: None,
                    ball: [5, 0],
                    wall_position: None,
                    penalty: None,
                    victim_link_id: None,
                });
                let phase = serde_json::to_value(&c.restarts[0].phase).unwrap();
                let points = c.restarts[0].turns_remaining;
                let original = serde_json::to_value((&c, &s)).unwrap();
                let p = preview(
                    &s,
                    &c,
                    &Choice {
                        team: 0,
                        outgoing: 1,
                        incoming: 2,
                    },
                )
                .unwrap();
                let now = windows.contains(&count);
                assert_eq!(p.immediate, now, "{kind} {count}");
                assert_eq!(
                    p.scene
                        .players
                        .iter()
                        .any(|p| p.team == 0 && p.name == "Incoming"),
                    now,
                    "{kind} {count}"
                );
                assert_eq!(p.contact_context.restarts[0].turns_remaining, points);
                assert_eq!(
                    serde_json::to_value(&p.contact_context.restarts[0].phase).unwrap(),
                    phase
                );
                assert_eq!(p.contact_context.game.duration, c.game.duration);
                assert_eq!(
                    serde_json::to_value(&p.contact_context.campaign_generator).unwrap(),
                    serde_json::to_value(&c.campaign_generator).unwrap()
                );
                assert_eq!(serde_json::to_value((&c, &s)).unwrap(), original);
                let r = p.contact_context.restarts[0].roster.as_ref().unwrap();
                assert_eq!(
                    r.replacement.required("required").unwrap()
                        == r.replacement.required("loaded").unwrap(),
                    now
                );
            }
        }
    }
    #[test]
    fn goal_kick_and_three_action_free_kick_accept_immediate_changes_before_the_play() {
        for kind in ["goal_kick", "free_kick"] {
            let (mut c, s, _) = crate::field_match_reload::tests::fixture();
            c.manual_changes_allowed = Some(true);
            if kind == "goal_kick" {
                c.restarts[0].goal_kick = true;
            } else {
                c.restarts[0].free_kick = true;
            }
            let p = preview(
                &s,
                &c,
                &Choice {
                    team: 0,
                    outgoing: 1,
                    incoming: 2,
                },
            )
            .unwrap();
            assert!(p.immediate, "{kind}");
            assert!(p
                .scene
                .players
                .iter()
                .any(|p| p.team == 0 && p.name == "Incoming"));
        }
    }
    #[test]
    fn a_two_action_post_wall_free_kick_only_queues_substitutions() {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        c.manual_changes_allowed = Some(true);
        c.restarts[0].free_kick = true;
        c.restarts[0].turns_remaining = 2.;
        let p = preview(
            &s,
            &c,
            &Choice {
                team: 0,
                outgoing: 1,
                incoming: 2,
            },
        )
        .unwrap();
        assert!(!p.immediate);
        assert_eq!(
            serde_json::to_value(&p.scene).unwrap(),
            serde_json::to_value(&s).unwrap()
        );
        assert_eq!(p.contact_context.restarts[0].turns_remaining, 2.);
    }
}

#[cfg(test)]
pub(crate) mod penalty_tests {
    use super::*;
    pub(crate) fn fixture(step: u32) -> (Captured, Scene) {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        c.manual_changes_allowed = Some(true);
        c.penalty_manager_dispatch = Some(false);
        c.restarts[0].phase = Some(crate::arrangements::Phase {
            kind: "penalty".into(),
            kick_team: 0,
            active_team: 0,
            move_count: step,
            throw_range: None,
            ball: [10, 3],
            wall_position: None,
            victim_link_id: None,
            penalty: Some(crate::arrangements::Penalty {
                taker: 2,
                keeper: 101,
                kick_position: [10, 3],
                keeper_position: [11, 3],
                continue_mode: true,
                fw_select: Some(0),
                gk_select: None,
            }),
        });
        c.players.get_mut(&2).unwrap().injured = true;
        c.synchronize_roster(&s).unwrap();
        (c, s)
    }
    #[test]
    fn audited_penalty_dialog_saves_a_backup_without_publishing_or_loading_it() {
        for step in [0, 1, 2] {
            let (mut c, s) = fixture(step);
            if step == 2 {
                c.restarts[0].phase.as_mut().unwrap().active_team = 1;
                assert!(choices(&c, 0).is_err());
                continue;
            }
            let choice = Choice {
                team: 0,
                outgoing: 1,
                incoming: 2,
            };
            let before = serde_json::to_value((&c, &s)).unwrap();
            let p = preview(&s, &c, &choice).unwrap();
            assert!(p.saved_only);
            assert!(!p.immediate);
            assert!(p.detail.contains("does not publish or load"));
            assert_eq!(serde_json::to_value((&c, &s)).unwrap(), before);
            assert_eq!(
                serde_json::to_value(&p.scene).unwrap(),
                serde_json::to_value(&s).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&p.contact_context.players).unwrap(),
                serde_json::to_value(&c.players).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&p.contact_context.turn_state).unwrap(),
                serde_json::to_value(&c.turn_state).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&p.contact_context.campaign_generator).unwrap(),
                serde_json::to_value(&c.campaign_generator).unwrap()
            );
            for side in 0..2 {
                let old = c.restarts[side].roster.as_ref().unwrap();
                let now = p.contact_context.restarts[side].roster.as_ref().unwrap();
                for key in ["required", "loaded"] {
                    assert_eq!(
                        now.replacement.required(key).unwrap(),
                        old.replacement.required(key).unwrap()
                    );
                }
                assert_eq!(
                    serde_json::to_value(&now.active).unwrap(),
                    serde_json::to_value(&old.active).unwrap()
                );
                assert_eq!(
                    serde_json::to_value(&p.contact_context.restarts[side].phase).unwrap(),
                    serde_json::to_value(&c.restarts[side].phase).unwrap()
                );
            }
            let now = p.contact_context.restarts[0].roster.as_ref().unwrap();
            let Value::Object(backups) = now.replacement.required("backup").unwrap() else {
                panic!()
            };
            assert!(backups.len() >= 2);
            assert_eq!(
                now.players[2].member("replace").and_then(Value::text),
                Some("add_pending")
            );
            assert!(!choices(&p.contact_context, 0).unwrap().contains(&choice));
            assert!(options(&s, &c, 0)
                .unwrap()
                .iter()
                .all(|o| o.saved_only && !o.immediate));
        }
    }
    #[test]
    fn unverified_penalty_dispatch_is_rejected_but_state_three_uses_ordinary_confirmation() {
        let (mut c, s) = fixture(1);
        let choice = Choice {
            team: 0,
            outgoing: 1,
            incoming: 2,
        };
        for policy in [None, Some(true)] {
            c.penalty_manager_dispatch = policy;
            assert!(preview(&s, &c, &choice).is_err());
        }
        c.restarts[0].phase.as_mut().unwrap().move_count = 3;
        let p = preview(&s, &c, &choice).unwrap();
        assert!(!p.saved_only);
        assert!(!p.immediate);
        let r = p.contact_context.restarts[0].roster.as_ref().unwrap();
        assert_ne!(
            r.replacement.required("required").unwrap(),
            r.replacement.required("loaded").unwrap()
        );
    }
}
