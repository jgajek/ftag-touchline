//! Connect installed normal-play finders, dispatch and noisy selection.
//! Unsupported decision families remain explicit errors. This selects native
//! commands; UI execution, action resets and manager lifecycle are separate.
use crate::{
    discipline::Captured,
    format::Result,
    native_ai::{RatedAction, Snapshot},
    native_ai_dispatch::{self as dispatch, Choice, Finder, Request},
    native_ai_map::{position, Map},
    native_ai_plan::{self as plan, Item},
    native_ai_rank::Ranked,
    native_ai_skill::LocalContext,
    play_calculator::Scene,
};
#[derive(Clone, serde::Serialize)]
pub struct Attempt {
    pub request: Request,
    pub candidates: usize,
    pub choice: Choice,
}
pub struct Advanced {
    pub snapshot: Snapshot,
    pub raw: Vec<u32>,
    pub attempts: Vec<Attempt>,
    pub audit: Vec<SelectionAudit>,
}
#[derive(serde::Serialize)]
pub struct SelectionAudit {
    pub request: Request,
    pub before_index: u32,
    pub after_finder_index: u32,
    pub after_selection_index: u32,
    pub candidates: usize,
    pub selection: Option<usize>,
    pub ranked: Vec<crate::native_ai_runtime::Action>,
}
struct Host<'a> {
    scene: &'a Scene,
    captured: &'a Captured,
    side: usize,
    map: Map,
    local: LocalContext,
    flight: crate::native_ai_flight::Context,
    attack: crate::native_ai_attack::Context,
    settings: plan::Context,
    turn_left: f32,
    score_difference: f32,
    snapshot: Snapshot,
    raw: Vec<u32>,
    attempts: Vec<Attempt>,
    selected_corner_idea: Option<String>,
    audit: Option<Vec<SelectionAudit>>,
}
impl dispatch::Host for Host<'_> {
    fn begin(&mut self) -> Result<()> {
        let state = &mut self.snapshot.teams[self.side];
        state.action = None;
        state.armed = false;
        state.selected_value = None;
        state.sequence_length = None;
        self.map.initialize(&[])
    }
    fn select(&mut self, request: Request) -> Result<Choice> {
        #[cfg(feature="search-profile")]
        let _profile=crate::search_profile::scope(match request.finder {
            Finder::Kick=>"native_finder_kick",
            Finder::Capture=>"native_finder_capture",
            Finder::Isolate|Finder::IsolateOneMove=>"native_finder_isolate",
            Finder::Improve=>"native_finder_improve",
            Finder::Defense=>"native_finder_defense",
            _=>"native_finder_restart_or_other",
        });
        let before_index = self.snapshot.generator.index;
        let rng = &mut self.snapshot.generator;
        let mut corner_ideas = vec![];
        let (ranked, raw, reject): (Vec<Ranked<Item>>, Vec<u32>, bool) = match request.finder {
            Finder::Kick => {
                let out = crate::native_ai_attack::find(
                    &self.map,
                    &self.attack,
                    crate::native_ai_attack::Finder {
                        points: self.settings.points,
                        ball_position: self.settings.initial_ball,
                        turn_left: self.turn_left,
                        selected: None,
                        idea: self.snapshot.teams[self.side].idea.as_deref(),
                        invert: false,
                        corner: false,
                    },
                    &self.flight,
                    rng,
                )?;
                (out.ranked, out.raw, out.reject)
            }
            Finder::Capture => {
                if let Some(c) =
                    crate::native_ai_capture::Context::from_match(&self.map, self.captured)?
                {
                    let out = crate::native_ai_capture_routes::find(
                        &self.map,
                        &c,
                        self.settings.points,
                        self.turn_left,
                        &self.local,
                        &self.flight,
                        None,
                        rng,
                    )?;
                    (out.ranked, out.raw, false)
                } else {
                    (vec![], vec![], true)
                }
            }
            Finder::Isolate | Finder::IsolateOneMove => {
                let unavailable = if let Some(i) = self.attack.carrier {
                    !self.map.players[i].values.required("on")?.truthy()
                } else {
                    false
                };
                if self.local.ball[1 - self.side].is_some() || unavailable {
                    (vec![], vec![], true)
                } else {
                    let mut c = crate::native_ai_isolate::Context::from_match(
                        &self.map,
                        self.scene,
                        self.captured,
                        if request.finder == Finder::IsolateOneMove {
                            1
                        } else {
                            3
                        },
                    )?;
                    c.ball = self.settings.initial_ball;
                    let risk = crate::native_ai_capture_map::RiskMap::from_match(
                        self.scene,
                        self.captured,
                        self.side as u8,
                    )?;
                    let out = crate::native_ai_isolate::find(&self.map, &c, &risk, rng)?;
                    (out.ranked, out.raw, out.reject)
                }
            }
            Finder::Improve => {
                let out = crate::native_ai_positioning::improve(
                    &self.map,
                    &self.settings,
                    self.attack.carrier,
                    self.captured.ball_hand,
                    self.attack.out_kick,
                    self.turn_left,
                    None,
                )?;
                (out.ranked, out.raw, out.reject)
            }
            Finder::Defense => {
                let out = crate::native_ai_defense::find(
                    &self.map,
                    &crate::native_ai_environment::Environment {
                        scene: self.scene,
                        context: self.captured,
                    },
                    self.settings.points,
                    self.turn_left,
                    None,
                    rng,
                )?;
                (out.ranked, out.raw, out.reject)
            }
            Finder::BreachKick | Finder::BreachDefend => {
                let phase = self.captured.restarts.iter()
                    .find_map(|r| r.phase.as_ref())
                    .filter(|p| p.kind == "free_kick")
                    .ok_or("Missing native free-kick placement phase")?;
                let breach = crate::native_ai_breach::Breach {
                    wall: phase.wall_position.ok_or("Missing native free-kick wall position")?,
                    move_count: phase.move_count,
                };
                let env = crate::native_ai_environment::Environment {
                    scene: self.scene, context: self.captured,
                };
                let out = if request.finder == Finder::BreachKick {
                    // find_kick writes base.turn=2; retain it for any later
                    // finder if noisy selection rejects this setup plan.
                    self.settings.points = 2.;
                    crate::native_ai_breach::find_kick(&self.map, &env, breach, None, false)?
                } else {
                    crate::native_ai_breach::setup_defend(
                        &self.map, &env, breach, None, self.settings.points,
                    )?
                };
                (out.ranked, out.raw, out.reject)
            }
            Finder::OutKick => {
                let out = crate::native_ai_kick_out::find(
                    &self.map,
                    &crate::native_ai_environment::Environment {scene: self.scene, context: self.captured},
                    self.settings.points, None,
                )?;
                (out.ranked, out.raw, out.reject)
            }
            Finder::OutThrow => {
                let phase = self.captured.restarts.iter().find_map(|r| r.phase.as_ref())
                    .filter(|p| p.kind == "throw_in")
                    .ok_or("Missing native throw-in placement phase")?;
                let ranked = crate::native_ai_out::setup_throw(&self.map,
                    &crate::native_ai_environment::Environment {scene:self.scene, context:self.captured},
                    phase.move_count, self.settings.points)?;
                (ranked, vec![], false)
            }
            Finder::OutSetupKick => {
                let phase = self.captured.restarts.iter().find_map(|r| r.phase.as_ref())
                    .filter(|p| p.kind == "throw_in")
                    .ok_or("Missing native throw-in placement phase")?;
                let ranked = crate::native_ai_out::setup_kick(&self.map,
                    &crate::native_ai_environment::Environment {scene:self.scene, context:self.captured},
                    phase.move_count, self.settings.points, None)?;
                (ranked, vec![], false)
            }
            Finder::OutDefend => {
                let out = crate::native_ai_out_defense::find(&self.map,
                    &crate::native_ai_environment::Environment {scene:self.scene, context:self.captured},
                    self.settings.points, rng)?;
                (out.ranked, out.raw, out.reject)
            }
            Finder::CornerDefend => {
                let out = crate::native_ai_corner_defense::find(&self.map,
                    &crate::native_ai_environment::Environment {scene:self.scene, context:self.captured},
                    self.settings.points, rng)?;
                (out.ranked, out.raw, out.reject)
            }
            Finder::CornerKick => {
                let phase = self.captured.restarts.iter().find_map(|r|r.phase.as_ref())
                    .filter(|p|p.kind=="corner").ok_or("Missing native corner placement phase")?;
                let out=crate::native_ai_corner::setup_kick(&self.map,
                    &crate::native_ai_environment::Environment{scene:self.scene,context:self.captured},
                    phase.move_count,self.settings.points,self.snapshot.teams[self.side].idea.as_deref(),false)?;
                corner_ideas=out.ideas;
                (out.ranked,out.raw,out.reject)
            }
            Finder::Terminate => {
                let out = crate::native_ai_positioning::terminate(
                    &self.map,
                    &self.settings,
                    self.attack.carrier,
                    self.turn_left,
                    None,
                    self.attack.enable_skill,
                    rng,
                )?;
                (out.ranked, out.raw, out.reject)
            }
        };
        self.raw.extend(raw);
        let after_finder_index = self.snapshot.generator.index;
        if reject {
            self.attempts.push(Attempt {
                request,
                candidates: ranked.len(),
                choice: Choice::Rejected,
            });
            return Ok(Choice::Rejected);
        }
        let actions = ranked
            .iter()
            .map(|p| RatedAction {
                value: p.value,
                has_sequence: !p.steps.is_empty(),
            })
            .collect::<Vec<_>>();
        let selection = crate::native_ai_values::select(
            request.category,
            &actions,
            self.score_difference,
            self.turn_left,
            false,
            &mut self.snapshot.generator,
        )?;
        if let Some(audit) = &mut self.audit {
            let mut actions = Vec::new();
            for item in ranked.iter().take(32) {
                let items = item.steps.iter().filter_map(|s| s.payload).collect::<Vec<_>>();
                actions.push(crate::native_ai_adapter::portable_action(item.value, &items)?);
            }
            audit.push(SelectionAudit {request, before_index, after_finder_index,
                after_selection_index: self.snapshot.generator.index, candidates: ranked.len(),
                selection: selection.index, ranked: actions});
        }
        self.raw.extend(selection.raw);
        if let Some(index) = selection.index {
            if request.finder == Finder::CornerKick {
                self.selected_corner_idea=corner_ideas.get(index).cloned().flatten();
            }
            let selected = &ranked[index];
            let items = selected
                .steps
                .iter()
                .map(|s| {
                    s.payload
                        .ok_or("Native selected plan has no command".to_string())
                })
                .collect::<Result<Vec<_>>>()?;
            let action = crate::native_ai_adapter::portable_action(selected.value, &items)?;
            let state = &mut self.snapshot.teams[self.side];
            state.sequence_length = Some(action.commands.len());
            state.selected_value = Some(selected.value);
            state.action = Some(action);
            if selection.result == 2 {
                state.armed = true;
            }
        }
        let choice = match selection.result {
            0 => Choice::Rejected,
            1 => Choice::Accepted,
            2 => Choice::Armed,
            _ => unreachable!(),
        };
        self.attempts.push(Attempt {
            request,
            candidates: ranked.len(),
            choice,
        });
        Ok(choice)
    }
    fn skip(&mut self) -> Result<()> {
        let state = &mut self.snapshot.teams[self.side];
        state.action = None;
        state.armed = true;
        state.selected_value = None;
        state.sequence_length = None;
        Ok(())
    }
    fn remember_corner_idea(&mut self) -> Result<()> {
        self.snapshot.teams[self.side].idea=self.selected_corner_idea.clone();
        Ok(())
    }
}
/// One complete execute_advance selection, using only the supplied private AI
/// RNG. Match/campaign RNG and save-derived inputs remain unchanged. An armed
/// plan must go through the executor instead of being silently replanned.
pub fn advance(
    scene: &Scene,
    captured: &Captured,
    team: u8,
    snapshot: &Snapshot,
) -> Result<Advanced> {
    advance_impl(scene, captured, team, snapshot, false)
}
/// Same native selection with opt-in intermediate RNG/candidate evidence.
/// Normal forecasting does not clone the ranked candidate lists.
pub fn advance_audited(scene: &Scene, captured: &Captured, team: u8, snapshot: &Snapshot) -> Result<Advanced> {
    advance_impl(scene, captured, team, snapshot, true)
}
fn advance_impl(scene: &Scene, captured: &Captured, team: u8, snapshot: &Snapshot, audit: bool) -> Result<Advanced> {
    #[cfg(feature="search-profile")]
    let mut profile=crate::search_profile::scope("native_controller_validation");
    snapshot.validate()?;
    if team > 1 {
        return Err("Invalid native controller team".into());
    }
    let side = team as usize;
    if snapshot.teams[side].armed {
        return Err("Native controller must continue the existing armed plan".into());
    }
    if !snapshot.continuation_complete && snapshot.teams.iter().any(|t| t.armed) {
        return Err("Other native armed continuation is incomplete".into());
    }
    #[cfg(feature="search-profile")]
    profile.next("native_controller_context");
    let map = Map::from_match(scene, captured, team)?;
    let local = LocalContext::from_match(&map, captured, scene.genius_factor as f32)?;
    let flight = crate::native_ai_flight::Context::from_match(&map, captured)?;
    let time = crate::native_ai::time_info(captured, team)?;
    let carrier = local.ball[side];
    let designated = carrier.or(local.ball[1 - side]);
    let ball = designated
        .map(|i| position(&map.players[i].values))
        .transpose()?
        .unwrap_or(captured.ball_position);
    let actor = map
        .players
        .iter()
        .position(|m| m.field_id / 100 == team as u32)
        .ok_or("Missing native controller team")?;
    let keeper = map
        .players
        .iter()
        .position(|m| m.field_id / 100 != team as u32)
        .ok_or("Missing native controller opponent")?;
    let own = &captured.restarts[side];
    let phase = captured.restarts.iter().find_map(|r| r.phase.as_ref());
    if phase.is_some_and(|p| p.active_team != team) {
        return Err("Native controller team is not active in the restart".into());
    }
    if phase.is_some_and(|p| !matches!(p.kind.as_str(), "corner" | "free_kick" | "throw_in")) {
        return Err("Native AI restart kind is not connected".into());
    }
    let moves = |kind: &str| {
        phase
            .filter(|p| p.kind == kind)
            .map(|p| p.move_count as f32)
    };
    let dispatch_context = dispatch::Context {
        first_move: own.first_move,
        enemy_has_ball: local.ball[1 - side].is_some(),
        own_has_ball: carrier.is_some(),
        own_keeper_has_ball: carrier.is_some_and(|i| {
            map.players[i].values.member("role").and_then(|v| v.text()) == Some("gk")
        }),
        out_kick: own.throw_in,
        turn_left: time.turn_left,
        corner_moves: moves("corner"),
        breach_moves: moves("free_kick"),
        out_moves: moves("throw_in"),
    };
    let score = |side: usize| {
        captured.restarts[side]
            .roster
            .as_ref()
            .map(|r| r.score)
            .ok_or("Missing native controller score".to_string())
    };
    let score_difference = score(side)? - score(1 - side)?;
    let attack = crate::native_ai_attack::Context {
        actor,
        keeper,
        carrier,
        out_kick: own.throw_in,
        first_move: own.first_move,
        breach_kick: own.free_kick,
        trick_used: own
            .trick_used
            .ok_or("Native trick-use counter was not captured")?
            != 0,
        corner_kick: own.corner,
        enable_skill: time.enable_skill,
        use_kick: true,
        use_corner_kick: true,
        wall: flight.walls.last().map(|w| w.position),
        walls: flight.walls.iter().map(|w| w.position).collect(),
        age: 0.,
        local: Some(local.clone()),
    };
    let settings = plan::Context {
        points: time.point_left,
        initial_ball: ball,
        focal_player: actor,
        flight: flight.clone(),
        skill: Some(local.clone()),
        capture: None,
    };
    let mut host = Host {
        scene,
        captured,
        side,
        map,
        local,
        flight,
        attack,
        settings,
        turn_left: time.turn_left,
        score_difference,
        snapshot: snapshot.clone(),
        raw: vec![],
        attempts: vec![],
        selected_corner_idea: None,
        audit: audit.then(Vec::new),
    };
    #[cfg(feature="search-profile")]
    profile.next("native_controller_dispatch");
    dispatch::advance(dispatch_context, &mut host)?;
    #[cfg(feature="search-profile")]
    profile.next("native_controller_finalize");
    host.snapshot.continuation_complete = true;
    host.snapshot.validate()?;
    Ok(Advanced {
        snapshot: host.snapshot,
        raw: host.raw,
        attempts: host.attempts,
        audit: host.audit.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_runtime::{Command, Operation};
    fn fixture() -> (Captured, Scene, Snapshot) {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        c.ball_hand = false;
        c.ball_head = false;
        c.ball_reflect = None;
        for r in &mut c.restarts {
            r.pressing = Some(vec![]);
            r.corner_cover = Some(vec![]);
            r.capture_gk_used = Some(false);
            r.trick_used = Some(0);
        }
        for p in &mut s.players {
            if p.id == 2 {
                p.x = 10;
                p.y = 3;
            }
            if p.id == 101 {
                p.x = 11;
                p.y = 6;
            }
            if p.id == 102 {
                p.x = 9;
                p.y = 6;
            }
        }
        let snapshot = Snapshot {
            generator: crate::draw_forecast::Generator::from_native_seed(42),
            teams: [
                crate::native_ai::TeamSnapshot {
                    automatic: true,
                    ..Default::default()
                },
                Default::default(),
            ],
            continuation_complete: false,
            warnings: vec![],
        };
        (c, s, snapshot)
    }
    #[test]
    fn selection_audit_preserves_normal_decisions_and_rng_consumption() {
        let (capture, scene, snapshot) = fixture();
        let original = serde_json::to_value((&capture, &scene, &snapshot)).unwrap();
        let normal = advance(&scene, &capture, 0, &snapshot).unwrap();
        let audited = advance_audited(&scene, &capture, 0, &snapshot).unwrap();
        assert!(normal.audit.is_empty());
        assert!(!audited.audit.is_empty());
        assert_eq!(normal.raw, audited.raw);
        assert_eq!(serde_json::to_value(normal.snapshot).unwrap(), serde_json::to_value(audited.snapshot).unwrap());
        assert_eq!(serde_json::to_value(normal.attempts).unwrap(), serde_json::to_value(audited.attempts).unwrap());
        assert_eq!(original, serde_json::to_value((&capture, &scene, &snapshot)).unwrap());
    }
    #[test]
    fn dispatch_selects_a_native_command_and_shared_replay_executes_it() {
        let (c, s, snapshot) = fixture();
        let before = (
            serde_json::to_value(&c).unwrap(),
            serde_json::to_value(&s).unwrap(),
            serde_json::to_value(&snapshot).unwrap(),
        );
        let selected = advance(&s, &c, 0, &snapshot).unwrap();
        assert!(selected.snapshot.teams[0].armed);
        assert!(selected.snapshot.continuation_complete);
        assert_eq!(selected.attempts.len(), 1);
        assert_eq!(selected.attempts[0].request.finder, Finder::Kick);
        assert_eq!(selected.attempts[0].choice, Choice::Armed);
        assert!(!selected.raw.is_empty());
        let Command::Play {
            native_id,
            origin,
            target,
            via,
        } = selected.snapshot.teams[0].action.as_ref().unwrap().commands[0].clone()
        else {
            panic!()
        };
        let operation = Operation::Play {
            native_id,
            origin,
            target,
            via,
        };
        let primary = crate::draw_forecast::Snapshot {
            generator: c.campaign_generator.clone(),
            history: vec![-1; 20],
            balanced: false,
            low_random: 0,
            human: [true, false],
            warnings: vec![],
        };
        let (_, _, after, step) =
            crate::native_ai_adapter::replay(&s, &primary, &c, 0, &operation).unwrap();
        assert!(matches!(
            step.action.as_str(),
            "precision" | "power" | "run"
        ));
        assert!(after.game.duration > c.game.duration);
        assert_eq!(serde_json::to_value(&c).unwrap(), before.0);
        assert_eq!(serde_json::to_value(&s).unwrap(), before.1);
        assert_eq!(serde_json::to_value(&snapshot).unwrap(), before.2);
    }
    #[test]
    fn free_kick_dispatch_selects_placements_for_attack_and_defense() {
        for (team, count, finder) in [(0, 4, Finder::BreachKick), (1, 0, Finder::BreachDefend)] {
            let (mut c, s, mut snapshot) = fixture();
            c.ball_position = [9, 3];
            for r in &mut c.restarts { r.ball_slot = -1; r.turns_remaining = 3.; }
            c.restarts[0].phase = Some(crate::arrangements::Phase {
                kind: "free_kick".into(), kick_team: 0, active_team: team,
                move_count: count, throw_range: None, ball: [9, 3],
                wall_position: Some([8, 3]), penalty: None, victim_link_id: None,
            });
            snapshot.teams[team as usize].automatic = true;
            let before = serde_json::to_value((&c, &s, &snapshot)).unwrap();
            let out = advance(&s, &c, team, &snapshot).unwrap();
            assert_eq!(out.attempts[0].request.finder, finder);
            assert!(out.snapshot.teams[team as usize].armed);
            assert!(matches!(out.snapshot.teams[team as usize].action.as_ref().unwrap().commands[0], Command::Place {..}));
            assert_eq!(serde_json::to_value((&c, &s, &snapshot)).unwrap(), before);
        }
    }
    #[test]
    fn unsupported_restart_and_incomplete_armed_plan_preserve_the_input() {
        let (mut c, s, mut snapshot) = fixture();
        c.restarts[0].phase = Some(crate::arrangements::Phase {
            kind: "penalty".into(),
            kick_team: 0,
            active_team: 0,
            move_count: 0,
            throw_range: None,
            ball: [11, 0],
            wall_position: None,
            penalty: None,
            victim_link_id: None,
        });
        let before = serde_json::to_value(&snapshot).unwrap();
        assert!(advance(&s, &c, 0, &snapshot)
            .err()
            .unwrap()
            .contains("restart kind"));
        assert_eq!(serde_json::to_value(&snapshot).unwrap(), before);
        snapshot.teams[0].armed = true;
        assert!(advance(&s, &c, 0, &snapshot)
            .err()
            .unwrap()
            .contains("existing armed plan"));
        snapshot.teams[0].armed = false;
        snapshot.teams[1].armed = true;
        assert!(advance(&s, &c, 0, &snapshot)
            .err()
            .unwrap()
            .contains("Other native armed"));
    }
    #[test]
    fn nonhuman_side_uses_native_selection_then_shared_replay_with_original_rng_flags() {
        let (mut c, mut s, mut snapshot) = fixture();
        c.restarts[0].ball_slot = -1;
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].ball_slot = 1;
        c.restarts[1].turns_remaining = 3.;
        let roster = c.restarts[1].roster.as_mut().unwrap();
        roster.human = false;
        roster.local = false;
        roster.automatic = true;
        snapshot.teams[1].automatic = true;
        s.actor = 102;
        s.ball = 102;
        for p in &mut s.players {
            if p.id == 102 {
                p.x = 1;
                p.y = 3;
            }
            if p.id == 1 {
                p.x = 0;
                p.y = 6;
            }
            if p.id == 2 {
                p.x = 2;
                p.y = 6;
            }
        }
        let selected = advance(&s, &c, 1, &snapshot).unwrap();
        assert!(selected.snapshot.teams[1].armed);
        let Command::Play {
            native_id,
            origin,
            target,
            via,
        } = selected.snapshot.teams[1].action.as_ref().unwrap().commands[0].clone()
        else {
            panic!()
        };
        let primary = crate::draw_forecast::Snapshot {
            generator: c.campaign_generator.clone(),
            history: vec![-1; 20],
            balanced: false,
            low_random: 0,
            human: [true, false],
            warnings: vec![],
        };
        let (_, after_rng, after, step) = crate::native_ai_adapter::replay(
            &s,
            &primary,
            &c,
            1,
            &Operation::Play {
                native_id,
                origin,
                target,
                via,
            },
        )
        .unwrap();
        assert!(matches!(
            step.action.as_str(),
            "precision" | "power" | "run"
        ));
        assert_eq!(after_rng.human, [true, false]);
        assert!(after.game.duration > c.game.duration);
        assert_eq!(snapshot.teams[1].action, None);
    }
}
