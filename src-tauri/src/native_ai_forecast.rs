//! Execute the installed opponent decision policy against isolated match state.
//! AI-selection and match-outcome generators remain separate throughout.
use crate::{
    discipline::Captured,
    draw_forecast,
    format::Result,
    native_ai,
    native_ai_runtime::{self as runtime, Host, Operation, Phase},
    play_calculator::Scene,
    turn_search::Step,
};
use serde::Serialize;
#[derive(Clone, Serialize)]
pub struct Forecast {
    pub scene: Scene,
    pub draw_snapshot: draw_forecast::Snapshot,
    pub contact_context: Captured,
    pub native_ai_snapshot: native_ai::Snapshot,
    pub steps: Vec<Step>,
    pub selection_draws: Vec<u32>,
    pub stop: String,
}
struct Executor {
    scene: Scene,
    draws: draw_forecast::Snapshot,
    context: Captured,
    ai: native_ai::Snapshot,
    side: u8,
    steps: Vec<Step>,
    raw: Vec<u32>,
}
impl Executor {
    fn penalty(&mut self) -> Result<()> {
        let cell = crate::penalty_advice::ai_select(
            &mut self.ai.generator,
            &crate::penalty_advice::native_weights(),
            &mut self.raw,
        )?;
        let (scene, draws, context, step) = crate::turn_search::replay_native_operation(
            &self.scene,
            &self.draws,
            &self.context,
            self.side,
            crate::native_ai_adapter::Decision::Restart(
                crate::restart_decisions::Choice::PenaltyCell { cell },
            ),
        )?;
        step.native_logic.apply(&mut self.ai);
        self.scene = scene;
        self.draws = draws;
        self.context = context;
        self.steps.push(step);
        Ok(())
    }
}
impl Host for Executor {
    fn state(&self) -> &native_ai::TeamSnapshot {
        &self.ai.teams[self.side as usize]
    }
    fn state_mut(&mut self) -> &mut native_ai::TeamSnapshot {
        &mut self.ai.teams[self.side as usize]
    }
    fn continuation_complete(&self) -> bool {
        self.ai.continuation_complete
    }
    fn phase(&self) -> Phase {
        match self.context.restarts.iter().find_map(|r| r.phase.as_ref()) {
            Some(p) if p.kind == "corner" => Phase::Corner {
                move_count: p.move_count,
            },
            Some(p) if p.kind == "free_kick" => Phase::FreeKick,
            Some(p) if p.kind == "throw_in" => Phase::ThrowIn,
            _ => Phase::Play,
        }
    }
    fn advance(&mut self) -> Result<()> {
        let selected =
            crate::native_ai_controller::advance(&self.scene, &self.context, self.side, &self.ai)?;
        self.ai = selected.snapshot;
        self.raw.extend(selected.raw);
        Ok(())
    }
    fn show_hint(&mut self) -> Result<()> {
        Ok(())
    }
    fn execute(&mut self, operation: &Operation) -> Result<()> {
        let (scene, draws, context, step) = crate::native_ai_adapter::replay(
            &self.scene,
            &self.draws,
            &self.context,
            self.side,
            operation,
        )?;
        step.native_logic.apply(&mut self.ai);
        self.scene = scene;
        self.draws = draws;
        self.context = context;
        self.steps.push(step);
        Ok(())
    }
}
/// Stop at the next human decision, including restart placement, or period end.
/// Missing policy paths return an error; they never become an end-turn action.
pub(crate) fn decision(
    scene: &Scene, draws: &draw_forecast::Snapshot, context: &Captured,
    ai: &native_ai::Snapshot, side: u8,
) -> Result<Forecast> {
    ai.validate()?; draws.validate()?;
    if side > 1 || draws.human[side as usize] {
        return Err("Native decision requires a non-human physical team".into());
    }
    if !ai.warnings.is_empty() {
        return Err(format!("Native AI capture is incomplete: {}",ai.warnings.join("; ")));
    }
    let active=context.restarts.iter().find_map(|r|r.phase.as_ref())
        .map_or_else(||context.active_team(),|p|p.active_team);
    if active!=side || context.turn_state.as_ref().is_none_or(|t|t.terminated) {
        return Err("Native decision requires an active nonterminal turn".into());
    }
    let mut host=Executor {scene:scene.clone(),draws:draws.clone(),context:context.clone(),
        ai:ai.clone(),side,steps:vec![],raw:vec![]};
    if context.restarts.iter().filter_map(|r|r.phase.as_ref()).any(|p|p.kind=="penalty") {
        host.penalty()?;
    }else {runtime::step(&mut host)?;}
    Ok(Forecast {scene:host.scene,draw_snapshot:host.draws,contact_context:host.context,
        native_ai_snapshot:host.ai,steps:host.steps,selection_draws:host.raw,stop:"Native operation complete".into()})
}

pub fn forecast(
    scene: &Scene,
    draws: &draw_forecast::Snapshot,
    context: &Captured,
    ai: &native_ai::Snapshot,
    side: u8,
) -> Result<Forecast> {
    use sha2::{Digest, Sha256};
    use std::{
        collections::VecDeque,
        sync::{Mutex, OnceLock},
    };
    type Entries = VecDeque<([u8; 32], Result<Forecast>)>;
    static CACHE: OnceLock<Mutex<Entries>> = OnceLock::new();
    // Exact-state reuse across Hold/swap simplification and renewed searches.
    // The AI queue and private generator are independent cache inputs.
    let encoded =
        serde_json::to_vec(&(scene, draws, context, ai, side)).map_err(|e| e.to_string())?;
    let key: [u8; 32] = Sha256::digest(encoded).into();
    let cache = CACHE.get_or_init(|| Mutex::new(VecDeque::new()));
    {
        let mut entries = cache.lock().map_err(|e| e.to_string())?;
        if let Some(at) = entries.iter().position(|(k, _)| *k == key) {
            let entry = entries.remove(at).unwrap();
            let result = entry.1.clone();
            entries.push_front(entry);
            return result;
        }
    }
    let result = forecast_uncached(scene, draws, context, ai, side);
    let mut entries = cache.lock().map_err(|e| e.to_string())?;
    entries.retain(|(k, _)| *k != key);
    entries.push_front((key, result.clone()));
    entries.truncate(24);
    result
}
fn forecast_uncached(
    scene: &Scene,
    draws: &draw_forecast::Snapshot,
    context: &Captured,
    ai: &native_ai::Snapshot,
    side: u8,
) -> Result<Forecast> {
    forecast_with_limit(scene,draws,context,ai,side,128)
}
/// A small isolated review can decline an overlong reply without changing the
/// ordinary forecast's limit or treating unfinished play as a safe outcome.
pub(crate) fn forecast_with_limit(scene:&Scene,draws:&draw_forecast::Snapshot,context:&Captured,
    ai:&native_ai::Snapshot,side:u8,limit:usize)->Result<Forecast> {
    ai.validate()?;
    draws.validate()?;
    if !ai.warnings.is_empty() {
        return Err(format!("Native AI capture is incomplete: {}",ai.warnings.join("; ")));
    }
    if side > 1 {
        return Err("Invalid native reply team".into());
    }
    if draws.human[side as usize] {
        return Err("Native reply cannot control the human team".into());
    }
    if context.turn_state.is_none() {
        return Err("Native reply requires captured turn clock".into());
    }
    let mut host = Executor {
        scene: scene.clone(),
        draws: draws.clone(),
        context: context.clone(),
        ai: ai.clone(),
        side,
        steps: vec![],
        raw: vec![],
    };
    let stop = loop {
        if host
            .context
            .turn_state
            .as_ref()
            .is_some_and(|t| t.terminated)
        {
            break "Period ended";
        }
        if let Some(p) = host.context.restarts.iter().find_map(|r| r.phase.as_ref()) {
            if p.active_team != side {
                break "Human restart decision";
            }
            if !matches!(
                p.kind.as_str(),
                "corner" | "free_kick" | "throw_in" | "penalty"
            ) {
                return Err(format!(
                    "Native reply does not support {} decisions",
                    p.kind
                ));
            }
        } else if host.context.active_team() != side {
            break "Human turn";
        }
        if host.steps.len() >= limit.min(128) {
            return Err(format!("Native reply exceeded {} operations without returning control",limit.min(128)));
        }
        if host
            .context
            .restarts
            .iter()
            .filter_map(|r| r.phase.as_ref())
            .any(|p| p.kind == "penalty")
        {
            host.penalty()?;
        } else {
            runtime::step(&mut host)
                .map_err(|e| format!("After {} native reply actions: {e}", host.steps.len()))?;
        }
    };
    Ok(Forecast {
        scene: host.scene,
        draw_snapshot: host.draws,
        contact_context: host.context,
        native_ai_snapshot: host.ai,
        steps: host.steps,
        selection_draws: host.raw,
        stop: stop.into(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[derive(serde::Deserialize)]
    pub(crate) struct Input {
        pub scene: Scene,
        pub draw_snapshot: draw_forecast::Snapshot,
        pub contact_context: Captured,
        pub native_ai_snapshot: native_ai::Snapshot,
    }
    fn mechanical_capture(mut c: Captured) -> serde_json::Value {
        let clear = |v: &mut crate::roster::Value| {
            v.delete("potential_display").unwrap();
            v.delete("param_bonus").unwrap();
        };
        // Only source-audited presentation caches; every other field remains.
        for restart in &mut c.restarts {
            let roster = restart.roster.as_mut().unwrap();
            for man in roster.active.iter_mut().chain(&mut roster.changed).chain(&mut roster.disabled) {
                clear(&mut man.runtime.as_mut().unwrap().values);
            }
            if let Some(passer) = roster.statistics.as_mut().unwrap().trace.member_mut("last_pass") {
                clear(passer);
            }
        }
        serde_json::to_value(c).unwrap()
    }
    #[test]
    fn recorded_pressing_motivation_and_expiry_replies_match_complete_checkpoints() {
        for (label, before, after) in [
            ("first reachable pressing destination",
                include_str!("../../tests/fixtures/native-pressing-first-reachable-reply-before.json"),
                include_str!("../../tests/fixtures/native-pressing-first-reachable-reply-after.json")),
            ("Motivation generation and precision save",
                include_str!("../../tests/fixtures/native-pressing-motivation-save-reply-before.json"),
                include_str!("../../tests/fixtures/native-pressing-motivation-save-reply-after.json")),
            ("Motivation expiry",
                include_str!("../../tests/fixtures/native-motivation-expiry-reply-before.json"),
                include_str!("../../tests/fixtures/native-motivation-expiry-reply-after.json")),
        ] {
            let mut input: Input = serde_json::from_str(before).unwrap();
            let observed: Input = serde_json::from_str(after).unwrap();
            let (scene, draws, context, step) = crate::native_ai_adapter::replay(
                &input.scene, &input.draw_snapshot, &input.contact_context,
                input.contact_context.active_team(), &Operation::EndTurn).unwrap();
            step.native_logic.apply(&mut input.native_ai_snapshot);
            runtime::Resets {state:true, memory:false}.apply(&mut input.native_ai_snapshot);
            let actual = forecast(&scene, &draws, &context, &input.native_ai_snapshot, 0).unwrap();
            let scene_state = |s: Scene| {
                let mut value = serde_json::to_value(s).unwrap();
                for key in ["actor", "action", "target", "receiver"] {
                    value.as_object_mut().unwrap().remove(key);
                }
                value
            };
            assert_eq!(scene_state(actual.scene), scene_state(observed.scene), "{label}: scene");
            assert_eq!(serde_json::to_value(actual.draw_snapshot).unwrap(),
                serde_json::to_value(observed.draw_snapshot).unwrap(), "{label}: action RNG and warnings");
            assert_eq!(serde_json::to_value(actual.native_ai_snapshot).unwrap(),
                serde_json::to_value(observed.native_ai_snapshot).unwrap(), "{label}: native AI state and RNG");
            assert_eq!(mechanical_capture(actual.contact_context),
                mechanical_capture(observed.contact_context), "{label}: complete mechanical context");
        }
    }
    #[test]
    fn continuous_native_replay_from_kickoff_through_halftime_and_second_half_scoring() {
        fn advance(state: &mut Input, operation: Operation) {
            let end_turn = matches!(operation, Operation::EndTurn);
            let side=state.contact_context.restarts.iter().find_map(|r|r.phase.as_ref())
                .map_or_else(||state.contact_context.active_team(),|p|p.active_team);
            let (s,d,c,step) = crate::native_ai_adapter::replay(&state.scene,
                &state.draw_snapshot, &state.contact_context, side, &operation).unwrap();
            step.native_logic.apply(&mut state.native_ai_snapshot);
            runtime::Resets {state:true,memory:false}.apply(&mut state.native_ai_snapshot);
            state.scene=s; state.draw_snapshot=d; state.contact_context=c;
            if end_turn {
                let npc=state.native_ai_snapshot.teams.iter().position(|t|t.automatic).unwrap() as u8;
                let next=forecast(&state.scene,&state.draw_snapshot,&state.contact_context,
                    &state.native_ai_snapshot,npc).unwrap();
                state.scene=next.scene; state.draw_snapshot=next.draw_snapshot;
                state.contact_context=next.contact_context; state.native_ai_snapshot=next.native_ai_snapshot;
            }
        }
        fn check(state: &Input, recorded: &str) {
            let observed: Input = serde_json::from_str(recorded).unwrap();
            let scene = |s: &Scene| {
                let mut value = serde_json::to_value(s).unwrap();
                for key in ["actor", "action", "target", "receiver"] {value.as_object_mut().unwrap().remove(key);}
                value
            };
            assert_eq!(scene(&state.scene), scene(&observed.scene));
            assert_eq!(serde_json::to_value(&state.draw_snapshot).unwrap(), serde_json::to_value(observed.draw_snapshot).unwrap());
            assert_eq!(serde_json::to_value(&state.native_ai_snapshot).unwrap(), serde_json::to_value(observed.native_ai_snapshot).unwrap());
            assert_eq!(mechanical_capture(state.contact_context.clone()), mechanical_capture(observed.contact_context));
        }
        let mut state: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        for operation in [
            Operation::Play {native_id:"pass".into(), origin:[5,2], target:[5,4], via:None},
            Operation::EndTurn, Operation::EndTurn,
        ] { advance(&mut state, operation); }
        assert_eq!(state.contact_context.game.duration, 12.);
        check(&state, include_str!("../../tests/fixtures/native-continuous-minute12-after.json"));
        for operation in [
            Operation::EndTurn,
            Operation::Play {native_id:"pass".into(), origin:[5,2], target:[5,4], via:None},
            Operation::EndTurn, Operation::EndTurn,
        ] { advance(&mut state, operation); }
        assert_eq!(state.contact_context.game.duration, 26.);
        check(&state, include_str!("../../tests/fixtures/native-continuous-penalty-setup-after.json"));
        advance(&mut state, Operation::PenaltyCell {cell:1});
        check(&state, include_str!("../../tests/fixtures/native-continuous-penalty-save-after.json"));
        advance(&mut state, Operation::Play {native_id:"pass".into(),origin:[0,3],target:[1,3],via:None});
        check(&state, include_str!("../../tests/fixtures/native-continuous-keeper-pass-after.json"));
        for operation in [
            Operation::EndTurn,
            Operation::Play {native_id:"pass".into(),origin:[5,2],target:[5,4],via:None},
            Operation::EndTurn, Operation::EndTurn,
            Operation::PenaltyCell {cell:0},
            Operation::Play {native_id:"pass".into(),origin:[0,3],target:[1,3],via:None},
        ] { advance(&mut state, operation); }
        assert_eq!(state.contact_context.game.duration, 46.);
        check(&state, include_str!("../../tests/fixtures/native-continuous-minute46-after.json"));
        advance(&mut state, Operation::EndTurn);
        check(&state, include_str!("../../tests/fixtures/native-continuous-halftime-after.json"));
        let next=crate::simulation::start_second_half(&crate::simulation::State {
            scene:state.scene,draw_snapshot:state.draw_snapshot,contact_context:state.contact_context,
            native_ai_snapshot:Some(state.native_ai_snapshot),sides:[0,1],zero_time_passes:0,manager_motivation:None,cup:None,
        },&Default::default()).unwrap();
        let next=forecast(&next.scene,&next.draw_snapshot,&next.contact_context,
            next.native_ai_snapshot.as_ref().unwrap(),0).unwrap();
        state=Input {scene:next.scene,draw_snapshot:next.draw_snapshot,
            contact_context:next.contact_context,native_ai_snapshot:next.native_ai_snapshot};
        advance(&mut state,Operation::EndTurn);
        check(&state, include_str!("../../tests/fixtures/native-continuous-minute54-after.json"));
    }
    pub(crate) fn projected() -> Input {
        let mut i: Input =
            serde_json::from_str(include_str!("../../tests/fixtures/native-ai-reply.json"))
                .unwrap();
        let actor = i
            .scene
            .players
            .iter()
            .find(|p| p.id == i.scene.actor)
            .unwrap();
        let side = actor.team;
        let operation = Operation::Play {
            native_id: "pass".into(),
            origin: [actor.x, actor.y],
            target: i.scene.target,
            via: None,
        };
        for operation in [operation, Operation::EndTurn] {
            let (s, d, c, step) = crate::native_ai_adapter::replay(
                &i.scene,
                &i.draw_snapshot,
                &i.contact_context,
                side,
                &operation,
            )
            .unwrap();
            step.native_logic.apply(&mut i.native_ai_snapshot);
            i.scene = s;
            i.draw_snapshot = d;
            i.contact_context = c;
        }
        runtime::Resets {
            state: true,
            memory: false,
        }
        .apply(&mut i.native_ai_snapshot);
        i
    }
    #[test]
    fn observed_keeper_return_after_failed_cd_reaction_keeps_reply_in_sync() {
        // Captured after Labojko's run and Zybała's failed automatic CD tackle.
        // The subsequent keeper move and reply were recorded read-only and
        // independently confirmed by the user, including the displayed rolls.
        let mut i: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-ai-keeper-cd-reply.json")).unwrap();
        assert!(i.contact_context.players[&104].unavailable);
        let keeper = i.scene.players.iter().find(|p| p.id == 1).unwrap();
        let (scene, draws, context, step) = crate::native_ai_adapter::replay(
            &i.scene, &i.draw_snapshot, &i.contact_context, 0,
            &Operation::Play {native_id:"move".into(),origin:[keeper.x,keeper.y],target:[1,4],via:None}).unwrap();
        assert!(step.automatic_moves.iter().any(|m|m.player==1 && m.from==[1,4] && m.to==[0,3]));
        assert!(step.automatic_moves.iter().any(|m|m.player==111 && m.to==[2,2]));
        assert!(!context.players[&104].unavailable,"CD becomes available again at the next turn");
        assert_eq!(draws.generator.index,44,"native CF reaction consumes three draws");
        step.native_logic.apply(&mut i.native_ai_snapshot);
        runtime::Resets {state:true,memory:false}.apply(&mut i.native_ai_snapshot);
        let result = forecast_uncached(&scene,&draws,&context,&i.native_ai_snapshot,1).unwrap();
        assert_eq!(result.steps.iter().map(|s|(s.name.as_str(),s.action.as_str())).collect::<Vec<_>>(),
            [("Zybała","tackle"),("Sobczuk","tackle"),("Sobczuk","pass")]);
        assert_eq!(result.steps[0].draws,vec![[2,3]]);
        assert_eq!(result.steps[1].draws,vec![[17,1]]);
        assert_eq!(result.steps[2].target_player_name.as_deref(),Some("Gazda"));
        // The action ends at 50; the settled halftime summary then ranks
        // both eleven-player teams, consuming another 22 action-RNG words.
        assert_eq!(result.draw_snapshot.generator.index,72);
        assert_eq!(result.native_ai_snapshot.generator.index,4639);
        assert_eq!(result.stop,"Period ended");
    }
    #[test]
    fn recorded_intercepted_kickoff_reply_matches_the_complete_native_checkpoint() {
        let mut input: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-intercepted-kickoff-reply-before.json")).unwrap();
        let observed: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-intercepted-kickoff-reply-after.json")).unwrap();
        let (scene, draws, capture, step) = crate::native_ai_adapter::replay(
            &input.scene, &input.draw_snapshot, &input.contact_context, 1,
            &Operation::EndTurn).unwrap();
        step.native_logic.apply(&mut input.native_ai_snapshot);
        runtime::Resets { state: true, memory: false }.apply(&mut input.native_ai_snapshot);
        let actual = forecast_uncached(&scene, &draws, &capture, &input.native_ai_snapshot, 0).unwrap();
        assert_eq!(actual.steps.iter().map(|s| s.action.as_str()).collect::<Vec<_>>(),
            ["move", "pass", "power"]);
        assert_eq!(serde_json::to_value(actual.scene.players).unwrap(), serde_json::to_value(observed.scene.players).unwrap());
        assert_eq!(serde_json::to_value(actual.draw_snapshot).unwrap(), serde_json::to_value(observed.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(actual.native_ai_snapshot).unwrap(), serde_json::to_value(observed.native_ai_snapshot).unwrap());
        assert_eq!(mechanical_capture(actual.contact_context), mechanical_capture(observed.contact_context));
    }
    #[test]
    fn recorded_defensive_free_kick_matches_native_goal_and_full_checkpoint() {
        let mut input: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-defensive-free-kick-before.json")).unwrap();
        let observed: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-defensive-free-kick-after.json")).unwrap();
        let (scene, draws, capture, step) = crate::native_ai_adapter::replay(
            &input.scene, &input.draw_snapshot, &input.contact_context, 1,
            &Operation::SkipSetup { restart: "free_kick".into() }).unwrap();
        step.native_logic.apply(&mut input.native_ai_snapshot);
        runtime::Resets { state: true, memory: false }.apply(&mut input.native_ai_snapshot);
        let actual = forecast_uncached(&scene, &draws, &capture, &input.native_ai_snapshot, 0).unwrap();
        assert_eq!(actual.steps.iter().map(|s| s.action.as_str()).collect::<Vec<_>>(),
            ["restart_taker", "restart_place", "restart_place", "precision"]);
        assert_eq!(serde_json::to_value(actual.scene.players).unwrap(), serde_json::to_value(observed.scene.players).unwrap());
        assert_eq!(serde_json::to_value(actual.draw_snapshot).unwrap(), serde_json::to_value(observed.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(actual.native_ai_snapshot).unwrap(), serde_json::to_value(observed.native_ai_snapshot).unwrap());
        assert_eq!(mechanical_capture(actual.contact_context), mechanical_capture(observed.contact_context));
    }
    #[test]
    fn recorded_scoring_reply_retains_native_scorer_trace_and_all_rngs() {
        let mut input: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-scoring-reply-before.json")).unwrap();
        let observed: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-scoring-reply-after.json")).unwrap();
        let (scene, draws, capture, step) = crate::native_ai_adapter::replay(
            &input.scene, &input.draw_snapshot, &input.contact_context, 1, &Operation::EndTurn).unwrap();
        step.native_logic.apply(&mut input.native_ai_snapshot);
        runtime::Resets { state: true, memory: false }.apply(&mut input.native_ai_snapshot);
        let actual = forecast_uncached(&scene, &draws, &capture, &input.native_ai_snapshot, 0).unwrap();
        assert_eq!(actual.steps.iter().map(|s| s.action.as_str()).collect::<Vec<_>>(), ["move", "tackle", "precision"]);
        assert_eq!(serde_json::to_value(actual.draw_snapshot).unwrap(), serde_json::to_value(observed.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(actual.native_ai_snapshot).unwrap(), serde_json::to_value(observed.native_ai_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&actual.contact_context.campaign_generator).unwrap(), serde_json::to_value(&observed.contact_context.campaign_generator).unwrap());
        assert_eq!(actual.contact_context.ball_position, observed.contact_context.ball_position);
        for side in 0..2 {
            let predicted = actual.contact_context.restarts[side].roster.as_ref().unwrap();
            let real = observed.contact_context.restarts[side].roster.as_ref().unwrap();
            assert_eq!(predicted.score, real.score);
            assert_eq!(predicted.replacement, real.replacement);
            assert_eq!(predicted.players, real.players);
            assert_eq!(predicted.statistics.as_ref().unwrap().trace,
                real.statistics.as_ref().unwrap().trace);
        }
        assert_eq!(serde_json::to_value(actual.scene.players).unwrap(), serde_json::to_value(observed.scene.players).unwrap());
        assert_eq!(mechanical_capture(actual.contact_context), mechanical_capture(observed.contact_context));
    }
    #[test]
    fn recorded_kickoff_pass_refreshes_class_talent_and_live_passer_reference() {
        let mut input: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-kickoff-pass-before.json")).unwrap();
        let observed: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-kickoff-pass-after.json")).unwrap();
        let (scene, draws, capture, step) = crate::native_ai_adapter::replay(
            &input.scene, &input.draw_snapshot, &input.contact_context, 1,
            &Operation::Play { native_id: "pass".into(), origin: [6,4], target: [6,2], via: None }).unwrap();
        step.native_logic.apply(&mut input.native_ai_snapshot);
        runtime::Resets { state: true, memory: false }.apply(&mut input.native_ai_snapshot);
        assert_eq!(scene.players[5].abilities.get("skill_intercept"), None);
        assert_eq!(serde_json::to_value(scene.players).unwrap(), serde_json::to_value(observed.scene.players).unwrap());
        assert_eq!(serde_json::to_value(draws).unwrap(), serde_json::to_value(observed.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(input.native_ai_snapshot).unwrap(), serde_json::to_value(observed.native_ai_snapshot).unwrap());
        let mechanical = |mut c: Captured| {
            // Installed script consumers audited in parity-display-fields-*
            // write these labels during mechanics and read them only for UI.
            let clear = |v: &mut crate::roster::Value| {
                v.delete("potential_display").unwrap();
                v.delete("param_bonus").unwrap();
            };
            for restart in &mut c.restarts {
                let roster = restart.roster.as_mut().unwrap();
                for player in roster.active.iter_mut().chain(&mut roster.changed).chain(&mut roster.disabled) {
                    clear(&mut player.runtime.as_mut().unwrap().values);
                }
                if let Some(passer) = roster.statistics.as_mut().unwrap().trace.member_mut("last_pass") {
                    clear(passer);
                }
            }
            serde_json::to_value(c).unwrap()
        };
        assert_eq!(mechanical(capture), mechanical(observed.contact_context));
    }
    #[test]
    fn recorded_reply_matches_actions_board_energy_experience_and_both_generators() {
        // Direct read-only captures either side of the observed opponent turn.
        let mut i: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-ai-observed-reply-before.json")).unwrap();
        let observed: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-ai-observed-reply-after.json")).unwrap();
        let (s, d, c, step) = crate::native_ai_adapter::replay(
            &i.scene, &i.draw_snapshot, &i.contact_context, 0, &Operation::EndTurn).unwrap();
        step.native_logic.apply(&mut i.native_ai_snapshot);
        runtime::Resets { state: true, memory: false }.apply(&mut i.native_ai_snapshot);
        i.scene = s; i.draw_snapshot = d; i.contact_context = c;
        let actual = forecast_uncached(&i.scene, &i.draw_snapshot, &i.contact_context,
            &i.native_ai_snapshot, 1).unwrap();
        assert_eq!(actual.steps.iter().map(|s| (s.name.as_str(),s.action.as_str())).collect::<Vec<_>>(),
            [("Witek","pass"),("Prorok","dribble"),("Groszek","tackle")]);
        assert_eq!(actual.steps[1].draws, vec![[4,12]]);
        assert_eq!(actual.steps[2].draws, vec![[3,10]]);
        assert_eq!(serde_json::to_value(&actual.scene.players).unwrap(),
            serde_json::to_value(&observed.scene.players).unwrap());
        assert_eq!(serde_json::to_value(&actual.draw_snapshot).unwrap(),
            serde_json::to_value(&observed.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&actual.native_ai_snapshot).unwrap(),
            serde_json::to_value(&observed.native_ai_snapshot).unwrap());
        // Compare the entire mechanical capture, including the campaign RNG,
        // all retained objects, substitutions, counters and positional XP.
        // The native action gathers write potential_display for UI widgets;
        // it is not read by the match mechanics. Other fields remain exact.
        // Audited consumers: native-potential-display-source-index.json.
        let mechanical = |mut capture: Captured| {
            for restart in &mut capture.restarts {
                let roster = restart.roster.as_mut().unwrap();
                for player in roster.active.iter_mut().chain(&mut roster.changed).chain(&mut roster.disabled) {
                    player.runtime.as_mut().unwrap().values
                        .put("potential_display", crate::roster::Value::Null).unwrap();
                }
            }
            serde_json::to_value(capture).unwrap()
        };
        assert_eq!(mechanical(actual.contact_context.clone()), mechanical(observed.contact_context.clone()));
        for (predicted, real) in actual.contact_context.restarts.iter().zip(&observed.contact_context.restarts) {
            let (predicted,real) = (predicted.roster.as_ref().unwrap(),real.roster.as_ref().unwrap());
            for (p,r) in predicted.active.iter().zip(&real.active) {
                assert_eq!(p.class_exp,r.class_exp,"positional XP for {}",p.field_id);
                let (p,r) = (&p.runtime.as_ref().unwrap().values,&r.runtime.as_ref().unwrap().values);
                assert_eq!(p.required("turn_p0").unwrap(),r.required("turn_p0").unwrap());
            }
        }
    }
    #[test]
    fn native_reply_wins_ball_delivers_and_scores_without_mutating_capture() {
        let i = projected();
        let original = serde_json::to_value((
            &i.scene,
            &i.draw_snapshot,
            &i.contact_context,
            &i.native_ai_snapshot,
        ))
        .unwrap();
        let a = forecast(
            &i.scene,
            &i.draw_snapshot,
            &i.contact_context,
            &i.native_ai_snapshot,
            0,
        )
        .unwrap();
        assert_eq!(a.stop, "Human turn");
        assert_eq!(
            a.steps
                .iter()
                .map(|s| s.action.as_str())
                .collect::<Vec<_>>(),
            ["tackle", "pass", "precision"]
        );
        assert_eq!(a.steps[0].target_player_id, Some(109));
        assert!(a.steps.last().unwrap().outcome.starts_with("Goal"));
        assert_eq!(
            a.contact_context.restarts[0].roster.as_ref().unwrap().score,
            i.contact_context.restarts[0].roster.as_ref().unwrap().score + 1.
        );
        let b = forecast_uncached(
            &i.scene,
            &i.draw_snapshot,
            &i.contact_context,
            &i.native_ai_snapshot,
            0,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(a).unwrap(),
            serde_json::to_value(b).unwrap()
        );
        assert_eq!(
            original,
            serde_json::to_value((
                &i.scene,
                &i.draw_snapshot,
                &i.contact_context,
                &i.native_ai_snapshot
            ))
            .unwrap()
        );
    }
    #[test]
    fn opponent_penalty_aim_uses_private_ai_rng_then_waits_for_human_keeper() {
        let mut i = projected();
        crate::penalties::begin(
            &i.scene,
            &mut i.contact_context,
            0,
            Some(i.scene.ball),
            [9, 3],
        )
        .unwrap()
        .unwrap();
        let mut expected = i.native_ai_snapshot.generator.clone();
        let mut raw = vec![];
        let cell = crate::penalty_advice::ai_select(
            &mut expected,
            &crate::penalty_advice::native_weights(),
            &mut raw,
        )
        .unwrap();
        let result = forecast(
            &i.scene,
            &i.draw_snapshot,
            &i.contact_context,
            &i.native_ai_snapshot,
            0,
        )
        .unwrap();
        assert_eq!(result.stop, "Human restart decision");
        assert_eq!(result.steps.len(), 1);
        assert_eq!(result.steps[0].action, "penalty_aim");
        let phase = result
            .contact_context
            .restarts
            .iter()
            .find_map(|r| r.phase.as_ref())
            .unwrap();
        assert_eq!(phase.penalty.as_ref().unwrap().fw_select, Some(cell));
        assert_eq!(
            serde_json::to_value(result.native_ai_snapshot.generator).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
        assert_eq!(
            serde_json::to_value(result.draw_snapshot).unwrap(),
            serde_json::to_value(i.draw_snapshot).unwrap()
        );
    }
    #[test]
    fn missing_native_capture_is_an_error_instead_of_an_early_end_turn() {
        let mut i = projected();
        i.contact_context.restarts[0].trick_used = None;
        let e = forecast(
            &i.scene,
            &i.draw_snapshot,
            &i.contact_context,
            &i.native_ai_snapshot,
            0,
        )
        .err()
        .unwrap();
        assert!(e.contains("trick-use"), "{e}");
    }
}
