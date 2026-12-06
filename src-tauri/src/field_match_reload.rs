//! Commit load_replace's rebuilt cohort to the calculator models. Native
//! scalar field-slot caches stay scalar slots; only obj.ball follows its link.
//! Pressing flags follow the captured record cache independently of patches.
//! Movement invokes this at queued native changes events; formation resets
//! invoke both team loads before setup_arrange. Period swaps remain separate.
use crate::{
    discipline::Captured, draw_forecast::Generator, field_cohort, field_reload, format::Result,
    play_calculator::Scene,
};
use serde::Serialize;
#[derive(Debug, Serialize)]
pub struct Applied {
    pub effect: field_reload::ReloadEffect,
    pub changes: Vec<field_cohort::Change>,
    pub removed_manage: Vec<u32>,
    pub references: Vec<(u32, Option<u32>)>,
    pub touch_formation: bool,
}
#[derive(Debug, Serialize)]
pub struct Loaded {
    pub driver: field_reload::LoadResult,
    pub applied: Option<Applied>,
}
/// The caller performs load_changes's campaign saves/repair first. Entire
/// player/scene/context commit is atomic, including a late invalid ball slot.
pub fn replace(
    c: &mut Captured,
    s: &mut Scene,
    side: usize,
    request: field_reload::ReloadRequest,
) -> Result<Applied> {
    if side > 1 {
        return Err("Invalid native match-reload side".into());
    }
    let mut next = c.clone();
    let mut scene = s.clone();
    let other_score = next.restarts[1 - side]
        .roster
        .as_ref()
        .ok_or("Missing native reload opponent")?
        .score;
    let red_cards = {
        let own = next.restarts[side]
            .roster
            .as_ref()
            .ok_or("Missing native reload roster")?;
        crate::roster::red_card_count(
            &own.statistics
                .as_ref()
                .ok_or("Missing native reload statistics")?
                .trace,
        )?
    };
    let result = field_cohort::replace(
        next.restarts[side].roster.as_mut().unwrap(),
        field_cohort::Options {
            side: side as u8,
            time: request.time,
            other_score,
            weather: &scene.weather,
            genius_factor: scene.genius_factor as f32,
            red_cards,
        },
    )?;
    // App selections follow the same-link occupant; this is UI policy, not a
    // remap of native scalar support/wall/patch-source slots.
    if let Some((_, Some(id))) = result
        .references
        .iter()
        .find(|(old, _)| *old == scene.actor)
    {
        scene.actor = *id;
    }
    if let Some(receiver) = scene.receiver {
        if let Some((_, mapped)) = result.references.iter().find(|(old, _)| *old == receiver) {
            scene.receiver = *mapped;
        }
    }
    let first = scene
        .players
        .iter()
        .position(|p| p.team as usize == side)
        .unwrap_or(scene.players.len());
    scene.players.retain(|p| p.team as usize != side);
    scene.players.splice(
        first.min(scene.players.len())..first.min(scene.players.len()),
        result.players,
    );
    next.players.retain(|_, p| p.team as usize != side);
    for mut contact in result.contacts {
        contact.wall = next.wall_members[side]
            .iter()
            .any(|w| w.player == contact.id);
        if let Some(player) = scene.players.iter_mut().find(|p| p.id == contact.id) {
            player.wall = contact.wall;
        }
        next.players.insert(contact.id, contact);
    }
    next.game.teams[side].red_cards = red_cards;
    let meta = next.restarts[side]
        .roster
        .as_ref()
        .unwrap()
        .reload
        .as_ref()
        .ok_or("Missing committed native reload metadata")?;
    let (ball_slot, first_kicker) = (meta.ball_slot, meta.first_kicker_slot);
    next.restarts[side].ball_slot = ball_slot;
    if let Some(setup) = &mut next.restarts[side].setup {
        setup.kickoff_slot =
            u8::try_from(first_kicker).map_err(|_| "Invalid rebuilt native kickoff slot")?;
    }
    // Support records, wall members and patch.source IDs are native numeric
    // slots. Penalty UI object references have their own explicit callback
    // when manual changes are committed; this low-level load does not run it.
    let pressers: std::collections::BTreeSet<_> = next
        .players
        .values()
        .flat_map(|p| p.native_patches.as_deref().unwrap_or(&[]))
        .filter(|p| p.id == "pressing_target")
        .filter_map(|p| p.source)
        .collect();
    for p in next.players.values_mut() {
        p.is_presser = pressers.contains(&p.id);
    }
    crate::pressing::synchronize(&mut next)?;
    // obj.ball is authoritative. Updating the scene's nominal owner does NOT
    // call set_ball, change cached has_ball/team_turn, or touch global ball data.
    let mut owner = None;
    for team in 0..2 {
        let slot = next.restarts[team].ball_slot;
        if slot >= 0 {
            if slot > 10 {
                return Err("Invalid native owner slot after reload".into());
            }
            let id = team as u32 * 100 + slot as u32 + 1;
            if !scene
                .players
                .iter()
                .any(|p| p.id == id && p.team as usize == team)
            {
                return Err("Missing native owner after reload".into());
            }
            if owner.replace(id).is_some() {
                return Err("Conflicting native ball owners after reload".into());
            }
        }
    }
    if let Some(owner) = owner {
        scene.ball = owner;
    }
    // Scene.ball/actor are required UI selections, also while the actual ball
    // is loose. Actual possession remains in the two native ball_slot fields.
    if !scene.players.iter().any(|p| p.id == scene.ball) {
        scene.ball = scene
            .players
            .first()
            .ok_or("No field players after native reload")?
            .id;
    }
    if !scene.players.iter().any(|p| p.id == scene.actor) {
        scene.actor = scene.ball;
    }
    if scene
        .receiver
        .is_some_and(|id| !scene.players.iter().any(|p| p.id == id))
    {
        scene.receiver = None;
    }
    let applied = Applied {
        effect: result.effect,
        changes: result.changes,
        removed_manage: result.removed_manage,
        references: result.references,
        touch_formation: request.touch_formation,
    };
    // reset_gk/remove_keeper is unused by this build's native load_replace.
    *c = next;
    *s = scene;
    Ok(applied)
}
/// Real load_changes driver using the actual cohort commit, not an identity
/// callback. The returned notification data is consumed by the enclosing phase.
pub fn load(
    c: &mut Captured,
    s: &mut Scene,
    side: usize,
    options: field_reload::LoadOptions,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Loaded> {
    let mut applied = None;
    let driver = field_reload::load_with(
        c,
        s,
        side,
        options,
        rng,
        raw,
        |c, s, side, request, _, _| {
            let result = replace(c, s, side, request)?;
            let effect = result.effect;
            applied = Some(result);
            Ok(effect)
        },
    )?;
    if applied.as_ref().is_some_and(|a| !a.changes.is_empty()) {
        crate::match_notification::substitution(&mut c.campaign_generator);
    }
    Ok(Loaded { driver, applied })
}

#[derive(Clone, Copy)]
pub struct ProcessOptions {
    pub affected_team: u8,
    pub card: u8,
    pub injury: bool,
}
#[derive(Debug, Serialize)]
pub struct Processed {
    pub teams: [Loaded; 2],
    pub undone_outgoing: Vec<u32>,
}
/// Native field_changes.process_changes, including team0-before-team1 order
/// and reset_turn_p0 only after both loads. All state and draws commit together.
pub fn process(
    c: &mut Captured,
    s: &mut Scene,
    options: ProcessOptions,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Processed> {
    if options.affected_team > 1 || options.card > 2 {
        return Err("Invalid native process_changes options".into());
    }
    let mut next = c.clone();
    let mut scene = s.clone();
    let mut generator = rng.clone();
    let mut draws = vec![];
    next.synchronize_roster(&scene)?;
    let mut undone_outgoing = vec![];
    if options.card == 2 && next.game.injuries_enabled {
        let other = 1 - options.affected_team as usize;
        let red: Vec<_> = next.restarts[other]
            .roster
            .as_ref()
            .ok_or("Missing native red-card roster")?
            .active
            .iter()
            .filter(|m| m.card == 2)
            .map(|m| m.manage_id)
            .collect();
        for id in red {
            if next.restarts[other]
                .roster
                .as_mut()
                .unwrap()
                .undo_pending_outgoing(id as usize)?
            {
                undone_outgoing.push(id);
            }
        }
    }
    if options.injury {
        next.restarts[0].turns_remaining = 0.;
        next.restarts[1].turns_remaining = 0.;
        next.restarts[options.affected_team as usize].turns_remaining = 1.;
    }
    let first = load(
        &mut next,
        &mut scene,
        0,
        field_reload::LoadOptions {
            immediate: true,
            ..Default::default()
        },
        &mut generator,
        &mut draws,
    )?;
    let second = load(
        &mut next,
        &mut scene,
        1,
        field_reload::LoadOptions {
            immediate: true,
            ..Default::default()
        },
        &mut generator,
        &mut draws,
    )?;
    for side in 0..2 {
        for player in &mut next.restarts[side]
            .roster
            .as_mut()
            .ok_or("Missing native turn-position roster")?
            .active
        {
            let runtime = player
                .runtime
                .as_mut()
                .ok_or("Native turn-start positions were not captured")?;
            let turn_p0=runtime.values.required("p")?.clone();
            runtime.values.put("turn_p0",turn_p0)?;
        }
    }
    *c = next;
    *s = scene;
    *rng = generator;
    raw.extend(draws);
    Ok(Processed {
        teams: [first, second],
        undone_outgoing,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::roster::Value;
    #[test]
    fn native_pending_publication_keeps_the_current_cohort_until_required_changes() {
        // Direct native capture at minute52. Campaign placements already stage
        // 21 -> 9, but loaded == required == 2 and player21 is still on field.
        let input:serde_json::Value=serde_json::from_str(include_str!(
            "../../tests/fixtures/native-pending-substitution-before-pass.json")).unwrap();
        let public:Captured=serde_json::from_value(input["contact_context"].clone()).unwrap();
        let packet:crate::match_execution::Snapshot=serde_json::from_value(input["execution_snapshot"].clone()).unwrap();
        let mut c=packet.restore(&public).unwrap();
        let mut s:Scene=serde_json::from_value(input["scene"].clone()).unwrap();
        let draw:crate::draw_forecast::Snapshot=serde_json::from_value(input["draw_snapshot"].clone()).unwrap();
        let mut rng=draw.generator;
        let own=c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(own.players[21].required("replace").unwrap().text(),Some("del_pending"));
        assert_eq!(own.players[9].required("replace").unwrap().text(),Some("add_pending"));
        assert!(!own.changes_required().unwrap());
        let active=serde_json::to_value(&own.active).unwrap();
        let campaign=serde_json::to_value(&c.campaign_generator).unwrap();
        let mut raw=vec![];
        let loaded=load(&mut c,&mut s,0,field_reload::LoadOptions{immediate:true,..Default::default()},&mut rng,&mut raw).unwrap();
        assert!(!loaded.driver.reloaded);
        assert!(loaded.applied.is_none());
        let own=c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(serde_json::to_value(&own.active).unwrap(),active);
        assert_eq!(own.changed.len(),2);
        assert!(own.active.iter().any(|m|m.manage_id==21));
        assert!(!own.active.iter().any(|m|m.manage_id==9));
        assert_eq!(own.replacement.required("required").unwrap().number().unwrap(),2.);
        assert_eq!(serde_json::to_value(&c.campaign_generator).unwrap(),campaign);
        assert!(raw.is_empty());
    }
    pub(crate) fn fixture() -> (Captured, Scene, Generator) {
        let mut own = crate::field_cohort::tests::fixture();
        own.team_fields
            .push(("country".into(), Value::Text("poland".into())));
        own.team_fields
            .push(("order".into(), Value::Vector(vec![0., 1., 2., 3.])));
        let mut other = own.clone();
        other.reload.as_mut().unwrap().ball_slot = -1;
        for m in &mut other.active {
            m.field_id += 100;
            m.position = [11 - m.position[0], 6 - m.position[1]];
            m.start_position = m.start_position.map(|p| [11 - p[0], 6 - p[1]]);
            let r = m.runtime.as_mut().unwrap();
            r.values.put("team", Value::Number(1.)).unwrap();
            for key in ["p", "p0", "turn_p0"] {
                if let Value::Vector(p) = r.values.required(key).unwrap() {
                    let at = vec![11. - p[0], 6. - p[1]];
                    r.values.put(key, Value::Vector(at)).unwrap();
                }
            }
        }
        let mut players = vec![];
        let mut contacts = std::collections::BTreeMap::new();
        for roster in [&own, &other] {
            for m in &roster.active {
                let r = m.runtime.as_ref().unwrap();
                let (p, n) = crate::field_projection::project(
                    &r.values,
                    crate::field_projection::Context {
                        weather: "normal",
                        genius_factor: 3.,
                        red_cards: 0,
                        anger_rate: 50.,
                        recovery_days: 0.,
                        wall: false,
                        is_presser: false,
                    },
                    &r.patches,
                )
                .unwrap();
                players.push(p);
                contacts.insert(n.id, n);
            }
        }
        let scene = Scene {
            players,
            actor: 2,
            ball: 2,
            target: [6, 3],
            action: "dribble".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        };
        let rng = Generator {
            seed: 1,
            index: 5,
            cursor: 0,
            words: vec![1; 624],
        };
        let restart = |roster, ball_slot, turns_remaining| crate::discipline::Restart {
            roster: Some(roster),
            support: Some(Default::default()),
            ball_slot,
            turns_remaining,
            setup: Some(crate::arrangements::Setup {
                kickoff_slot: 1,
                initial_team: 0,
            }),
            ..Default::default()
        };
        let c = Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: Some(crate::discipline::TurnState {
                duration_base: 0.,
                max_duration: 45.,
                duration_extra: 0.,
                duration_extra_locked: false,
                period: 1,
                actions_per_turn: 3,
                ball_age: 0,
                skip: [false; 2],
                extra_points: [0; 2],
                restart_active: false,
                terminated: false,
            }),
            campaign_generator: rng.clone(),
            game: crate::discipline::Context {
                duration: 20.,
                ..Default::default()
            },
            players: contacts,
            restarts: [restart(own, 1, 3.), restart(other, -1, 0.)],
            ball_hand: true,
            ball_head: true,
            ball_reflect: Some([7, 2]),
            ball_position: [5, 3],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        (c, scene, rng)
    }
    fn request() -> field_reload::ReloadRequest {
        field_reload::ReloadRequest {
            remove_keeper: false,
            touch_formation: true,
            time: 0.2,
        }
    }
    #[test]
    fn commit_reorders_models_but_preserves_numeric_caches_and_global_ball_state() {
        let (mut c, mut s, _) = fixture();
        let r = c.restarts[0].roster.as_mut().unwrap();
        r.players[0]
            .put("placement", Value::Vector(vec![3., 5.]))
            .unwrap();
        r.players[1]
            .put("placement", Value::Vector(vec![3., 0.]))
            .unwrap();
        c.wall_members[0].push(crate::discipline::WallMember {
            player: 2,
            position: [4, 2],
        });
        c.restarts[0].support.as_mut().unwrap().help = Some(crate::possession_support::Help {
            source: 1,
            target: 2,
            p0: [0, 3],
            p1: [5, 3],
        });
        c.players
            .get_mut(&101)
            .unwrap()
            .native_patches
            .as_mut()
            .unwrap()
            .push(crate::match_attributes::Patch {
                id: "pressing_target".into(),
                source: Some(1),
                modeled: true,
                ..Default::default()
            });
        let result = replace(&mut c, &mut s, 0, request()).unwrap();
        assert_eq!(result.references, vec![(1, Some(2)), (2, Some(1))]);
        assert_eq!(s.ball, 1);
        assert_eq!(s.actor, 1);
        assert_eq!(c.restarts[0].ball_slot, 0);
        let help = c.restarts[0]
            .support
            .as_ref()
            .unwrap()
            .help
            .as_ref()
            .unwrap();
        assert_eq!((help.source, help.target), (1, 2));
        assert_eq!(c.wall_members[0][0].player, 2);
        assert!(c.players[&2].wall && s.players.iter().find(|p| p.id == 2).unwrap().wall);
        assert!(c.players[&1].is_presser);
        assert!(!c.players[&2].is_presser);
        assert!(c.ball_hand && c.ball_head);
        assert_eq!(c.ball_reflect, Some([7, 2]));
        assert_eq!(c.ball_position, [5, 3]);
        assert_eq!(
            s.players.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![1, 2, 101, 102]
        );
    }
    #[test]
    fn real_load_driver_runs_cohort_callback_and_preserves_generator() {
        let (mut c, mut s, mut rng) = fixture();
        let mut raw = vec![];
        let done = load(
            &mut c,
            &mut s,
            0,
            field_reload::LoadOptions {
                reset: true,
                ..Default::default()
            },
            &mut rng,
            &mut raw,
        )
        .unwrap();
        assert!(done.driver.reloaded && done.applied.is_some());
        assert_eq!(rng.index, 5);
        assert!(raw.is_empty());
    }
    #[test]
    fn pending_substitution_commits_own_player_models_and_cached_constructor_flags() {
        let (mut c, mut s, mut rng) = fixture();
        c.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .insert_replacement(1, 2, None, false)
            .unwrap();
        let done = load(&mut c, &mut s, 0, Default::default(), &mut rng, &mut vec![]).unwrap();
        assert_eq!(done.driver.effect.changed, 1);
        assert_eq!(
            s.players.iter().find(|p| p.id == 2).unwrap().name,
            "Incoming"
        );
        assert!(c.players[&2].cannon_shot);
        assert_eq!(s.ball, 2);
        assert!(!c.players[&2].attribute_model.as_ref().unwrap().has_ball);
    }
    #[test]
    fn late_commit_error_rolls_back_cohort_and_scene() {
        let (mut c, mut s, _) = fixture();
        c.restarts[1].ball_slot = 10;
        let before = serde_json::to_value(&c).unwrap();
        let scene = serde_json::to_value(&s).unwrap();
        assert!(replace(&mut c, &mut s, 0, request())
            .unwrap_err()
            .contains("Missing native owner after reload"));
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        assert_eq!(serde_json::to_value(&s).unwrap(), scene);
    }
    #[test]
    fn process_grants_injury_turn_and_resets_both_current_turn_positions() {
        let (mut c, mut s, mut rng) = fixture();
        for m in c
            .restarts
            .iter_mut()
            .flat_map(|r| r.roster.as_mut().unwrap().active.iter_mut())
        {
            m.runtime
                .as_mut()
                .unwrap()
                .values
                .put("turn_p0", Value::Vector(vec![9., 6.]))
                .unwrap();
        }
        let done = process(
            &mut c,
            &mut s,
            ProcessOptions {
                affected_team: 1,
                card: 0,
                injury: true,
            },
            &mut rng,
            &mut vec![],
        )
        .unwrap();
        assert_eq!(
            [c.restarts[0].turns_remaining, c.restarts[1].turns_remaining],
            [0., 1.]
        );
        assert!(!done.teams[0].driver.reloaded && !done.teams[1].driver.reloaded);
        for m in c
            .restarts
            .iter()
            .flat_map(|r| &r.roster.as_ref().unwrap().active)
        {
            let v = &m.runtime.as_ref().unwrap().values;
            assert_eq!(v.required("turn_p0").unwrap(), v.required("p").unwrap());
        }
    }
    #[test]
    fn preliminary_red_undo_respects_mode_before_automatic_replacement_undo() {
        for enable in [true, false] {
            let (mut c, mut s, mut rng) = fixture();
            c.game.injuries_enabled = enable;
            c.players.get_mut(&102).unwrap().card = 2;
            let r = c.restarts[1].roster.as_mut().unwrap();
            r.players[1]
                .put(
                    "card",
                    Value::Object(vec![
                        ("card2".into(), Value::Vector(vec![1., 0., 0., 0.])),
                        ("recover".into(), Value::Vector(vec![-1., 0., 0., 0.])),
                    ]),
                )
                .unwrap();
            let stats = r.statistics.as_mut().unwrap();
            stats.trace.put("red", Value::Number(1.)).unwrap();
            stats.players[1] = Value::Object(vec![("card2".into(), Value::Number(1.))]);
            r.insert_replacement(1, 2, None, false).unwrap();
            let done = process(
                &mut c,
                &mut s,
                ProcessOptions {
                    affected_team: 0,
                    card: 2,
                    injury: false,
                },
                &mut rng,
                &mut vec![],
            )
            .unwrap();
            assert_eq!(done.undone_outgoing, if enable { vec![1] } else { vec![] });
            let r = c.restarts[1].roster.as_ref().unwrap();
            assert_eq!(
                r.replacement.required("link").unwrap(),
                &Value::Vector(vec![])
            );
            assert_eq!(
                r.replacement
                    .required("change_left")
                    .unwrap()
                    .number()
                    .unwrap(),
                3.
            );
            // Native auto_replacement subsequently undoes outgoing reds in
            // either mode; only the preliminary process_changes step is gated.
            assert_eq!(c.game.teams[1].red_cards, 1);
        }
    }
    #[test]
    fn second_team_failure_rolls_back_first_replacement_saves_and_generators() {
        let (mut c, mut s, mut rng) = fixture();
        c.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .insert_replacement(1, 2, None, false)
            .unwrap();
        let other = c.restarts[1].roster.as_mut().unwrap();
        other
            .replacement
            .put("required", Value::Number(1.))
            .unwrap();
        other.reload = None;
        let before = serde_json::to_value(&c).unwrap();
        let scene = serde_json::to_value(&s).unwrap();
        let generator = serde_json::to_value(&rng).unwrap();
        let mut raw = vec![8];
        let error = process(
            &mut c,
            &mut s,
            ProcessOptions {
                affected_team: 0,
                card: 0,
                injury: false,
            },
            &mut rng,
            &mut raw,
        )
        .unwrap_err();
        assert!(
            error.contains("Native reload metadata was not captured"),
            "{error}"
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        assert_eq!(serde_json::to_value(&s).unwrap(), scene);
        assert_eq!(serde_json::to_value(&rng).unwrap(), generator);
        assert_eq!(raw, vec![8]);
    }
}

/// Commit already staged/validated manager changes while the penalty dialog is
/// active. Native load_manual_changes bypasses automatic repair/load_changes:
/// it marks required changes loaded, saves the field team, then load_replace.
/// The manager-close callback reselects participants ONLY in continue_mode.
/// This low-level driver does not authorize a bench selection on its own.
/// Do not dispatch directly from the manager UI: the installed controller
/// writes `penalti_mode` but tests `penati_mode`. This models the explicit
/// penalti_changes_apply callback, not proof that the dialog invokes it.
pub fn manual_penalty(c: &mut Captured, s: &mut Scene, side: usize) -> Result<Applied> {
    if side > 1 {
        return Err("Invalid manual penalty substitution side".into());
    }
    if !c
        .restarts
        .iter()
        .any(|r| r.phase.as_ref().is_some_and(|p| p.kind == "penalty"))
    {
        return Err("Manual penalty changes require an active penalty dialog".into());
    }
    let mut next = c.clone();
    let mut scene = s.clone();
    next.synchronize_roster(&scene)?;
    let turn = next
        .turn_state
        .as_ref()
        .ok_or("Missing native substitution clock")?;
    let time = crate::roster::time_position(next.game.duration, turn.duration_base, 45.)?;
    let roster = next.restarts[side]
        .roster
        .as_mut()
        .ok_or("Missing manual substitution roster")?;
    // save_changes is called before the window's finalize handler. Its backup
    // deduplicates an already staged snapshot, matching saveReplacementBackup.
    roster.save_replacement_backup(time)?;
    let required = roster.replacement.required("required")?.clone();
    roster.replacement.put("loaded", required)?;
    roster.save_team(false)?;
    let result = replace(
        &mut next,
        &mut scene,
        side,
        crate::field_reload::ReloadRequest {
            remove_keeper: false,
            touch_formation: false,
            time,
        },
    )?;
    crate::penalties::after_manual_changes(&scene, &mut next, &result)?;
    next.synchronize_roster(&scene)?;
    *c = next;
    *s = scene;
    Ok(result)
}

#[cfg(test)]
mod manual_penalty_tests {
    use super::*;
    use crate::roster::Value;
    #[test]
    fn pending_injury_substitution_commits_then_restarts_penalty_selection_without_a_match_draw() {
        let (mut c, mut s, _) = super::tests::fixture();
        c.ball_hand = false;
        c.ball_head = false;
        crate::penalties::begin(&s, &mut c, 0, Some(2), [8, 3]).unwrap();
        c.players.get_mut(&2).unwrap().injured = true;
        c.restarts[0].roster.as_mut().unwrap().players[1]
            .put("trauma", Value::Number(1.))
            .unwrap();
        let p = c.restarts[0].phase.as_mut().unwrap();
        p.move_count = 2;
        p.active_team = 1;
        p.penalty.as_mut().unwrap().continue_mode = true;
        p.penalty.as_mut().unwrap().fw_select = Some(4);
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 1.;
        c.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .insert_replacement(1, 2, None, false)
            .unwrap();
        let time = c.game.duration;
        let age = c.turn_state.as_ref().unwrap().ball_age;
        let rng = serde_json::to_value(&c.campaign_generator).unwrap();
        let result = manual_penalty(&mut c, &mut s, 0).unwrap();
        assert_eq!(result.effect.changed, 1);
        assert_eq!(
            s.players.iter().find(|p| p.id == 2).unwrap().name,
            "Incoming"
        );
        assert!(!c.players[&2].injured);
        let phase = c.restarts[0].phase.as_ref().unwrap();
        assert_eq!(phase.move_count, 0);
        assert!(!phase.penalty.as_ref().unwrap().continue_mode);
        assert_eq!(phase.penalty.as_ref().unwrap().fw_select, Some(4));
        assert_eq!(c.game.duration, time);
        assert_eq!(c.turn_state.as_ref().unwrap().ball_age, age);
        assert_eq!(serde_json::to_value(&c.campaign_generator).unwrap(), rng);
        let roster = c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(
            roster
                .replacement
                .required("change_left")
                .unwrap()
                .number()
                .unwrap(),
            2.
        );
        assert_eq!(
            roster
                .replacement
                .required("loaded")
                .unwrap()
                .number()
                .unwrap(),
            roster
                .replacement
                .required("required")
                .unwrap()
                .number()
                .unwrap()
        );
        assert!(roster.players[1]
            .member("trauma")
            .is_some_and(Value::truthy));
        assert_eq!(crate::restart_decisions::choices(&s, &c).unwrap().len(), 6);
    }
    #[test]
    fn late_penalty_callback_failure_rolls_back_the_whole_staged_commit() {
        let (mut c, mut s, _) = super::tests::fixture();
        crate::penalties::begin(&s, &mut c, 0, Some(2), [8, 3]).unwrap();
        c.restarts[0]
            .phase
            .as_mut()
            .unwrap()
            .penalty
            .as_mut()
            .unwrap()
            .keeper_position = [5, 5];
        c.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .insert_replacement(1, 2, None, false)
            .unwrap();
        let before = serde_json::to_value((&s, &c)).unwrap();
        assert!(manual_penalty(&mut c, &mut s, 0).is_err());
        assert_eq!(serde_json::to_value((&s, &c)).unwrap(), before);
    }
}

/// setup_changes_apply(change_formation=0): load only the selected cohort,
/// then the native goalkeeper-position/role repair. No automatic formation
/// repair, time/energy cost, random draw, or placement quota is consumed.
pub fn manual_setup(c: &mut Captured, s: &mut Scene, side: usize) -> Result<Applied> {
    if side > 1 {
        return Err("Invalid manual setup team".into());
    }
    let mut next = c.clone();
    let mut scene = s.clone();
    next.synchronize_roster(&scene)?;
    let turn = next
        .turn_state
        .as_ref()
        .ok_or("Missing native substitution clock")?;
    let time = crate::roster::time_position(next.game.duration, turn.duration_base, 45.)?;
    let r = next.restarts[side]
        .roster
        .as_mut()
        .ok_or("Missing manual setup roster")?;
    let required = r.replacement.required("required")?.clone();
    r.replacement.put("loaded", required)?;
    r.save_team(false)?;
    let applied = replace(
        &mut next,
        &mut scene,
        side,
        crate::field_reload::ReloadRequest {
            remove_keeper: false,
            touch_formation: false,
            time,
        },
    )?;
    fixup_manual_keeper(&mut next, &mut scene, side)?;
    next.synchronize_roster(&scene)?;
    *c = next;
    *s = scene;
    Ok(applied)
}
fn fixup_manual_keeper(c: &mut Captured, s: &mut Scene, side: usize) -> Result<()> {
    use crate::roster::Value;
    let owns_ball = c.restarts[side].ball_slot == 0;
    let r = c.restarts[side]
        .roster
        .as_mut()
        .ok_or("Missing manual keeper roster")?;
    let keeper = r.active.first().ok_or("Missing manual keeper")?;
    let start = keeper
        .start_position
        .ok_or("Missing manual keeper starting position")?;
    let pos = keeper.position;
    if start == pos {
        return Ok(());
    }
    let occupant = r.active.iter().position(|m| m.position == start);
    let mut update = vec![];
    let mut update_keeper = false;
    if let Some(other) = occupant {
        let role = r.active[other]
            .runtime
            .as_ref()
            .ok_or("Missing manual occupant runtime")?
            .values
            .required("role")?
            .clone();
        r.active[0]
            .runtime
            .as_mut()
            .ok_or("Missing manual keeper runtime")?
            .values
            .put("role", role)?;
        r.active[other]
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("role", Value::Text("gk".into()))?;
        update.extend([0, other]);
        update_keeper = true;
    } else if owns_ball {
        let role = crate::field_reload::role(side, pos)?;
        r.active[0]
            .runtime
            .as_mut()
            .ok_or("Missing manual keeper runtime")?
            .values
            .put("role", Value::Text(role.into()))?;
        update.push(0);
        update_keeper = true;
    } else {
        let keeper = &mut r.active[0];
        keeper.position = start;
        let raw = &mut keeper
            .runtime
            .as_mut()
            .ok_or("Missing manual keeper runtime")?
            .values;
        let value = Value::Vector(start.iter().map(|v| *v as f32).collect());
        raw.put("p", value.clone())?;
        raw.put("turn_p0", value)?;
    }
    let red = c.game.teams[side].red_cards;
    for i in update {
        let raw = r.active[i].runtime.as_mut().unwrap();
        raw.values.put("param_bonus", Value::Object(vec![]))?;
        raw.values
            .put("param_bonus_action", Value::Object(vec![]))?;
        crate::field_player::update_physics(
            &mut raw.values,
            &s.weather,
            s.genius_factor as f32,
            red,
            &raw.patches,
        )?;
    }
    if update_keeper {
        for man in &mut r.active {
            let raw = man
                .runtime
                .as_mut()
                .ok_or("Missing manual player runtime")?;
            crate::field_player::update_goalkeeper(
                &mut raw.values,
                &s.weather,
                s.genius_factor as f32,
                red,
                &mut raw.patches,
            )?;
        }
    }
    let anger = r
        .reload
        .as_ref()
        .ok_or("Missing manual keeper reload metadata")?
        .anger_rate;
    for man in &mut r.active {
        let raw = man
            .runtime
            .as_ref()
            .ok_or("Missing manual player runtime")?;
        let old = c
            .players
            .get(&man.field_id)
            .ok_or("Missing manual projected player")?;
        let recovery = r.players[man.manage_id as usize]
            .member("trauma_recover")
            .map(Value::number)
            .transpose()?
            .unwrap_or(0.);
        let (p, n) = crate::field_projection::project(
            &raw.values,
            crate::field_projection::Context {
                weather: &s.weather,
                genius_factor: s.genius_factor as f32,
                red_cards: red,
                anger_rate: anger,
                recovery_days: recovery,
                wall: old.wall,
                is_presser: old.is_presser,
            },
            &raw.patches,
        )?;
        man.position = n.position;
        man.start_position = n.start_position;
        man.energy = n.energy;
        man.card = n.card;
        man.injured = n.injured;
        let slot = s
            .players
            .iter_mut()
            .find(|p| p.id == man.field_id)
            .ok_or("Missing manual scene player")?;
        *slot = p;
        c.players.insert(man.field_id, n);
    }
    Ok(())
}

#[cfg(test)]
mod manual_setup_tests {
    use super::*;
    use crate::roster::Value;
    fn moved(owns: bool, occupied: bool) -> (Captured, Scene) {
        let (mut c, mut s, _) = super::tests::fixture();
        c.ball_hand = false;
        c.ball_head = false;
        let gk = s.players.iter_mut().find(|p| p.id == 1).unwrap();
        gk.x = 5;
        gk.y = 3;
        if occupied {
            let p = s.players.iter_mut().find(|p| p.id == 2).unwrap();
            p.x = 0;
            p.y = 3;
        }
        if owns {
            c.restarts[0].ball_slot = 0;
            s.ball = 1;
        }
        c.synchronize_roster(&s).unwrap();
        if occupied {
            c.restarts[0].roster.as_mut().unwrap().active[1]
                .runtime
                .as_mut()
                .unwrap()
                .values
                .put("role", Value::Text("mf".into()))
                .unwrap();
        }
        (c, s)
    }
    #[test]
    fn manual_keeper_repair_moves_an_unoccupied_non_owner_back_without_spending_time_or_rng() {
        let (mut c, mut s) = moved(false, false);
        let before = serde_json::to_value((&c.game, &c.turn_state, &c.campaign_generator)).unwrap();
        let ball = c.ball_position;
        fixup_manual_keeper(&mut c, &mut s, 0).unwrap();
        let p = s.players.iter().find(|p| p.id == 1).unwrap();
        assert_eq!([p.x, p.y], [0, 3]);
        assert_eq!(c.players[&1].position, [0, 3]);
        assert_eq!(c.players[&1].role.as_deref(), Some("gk"));
        let man = &c.restarts[0].roster.as_ref().unwrap().active[0];
        assert_eq!(
            man.runtime
                .as_ref()
                .unwrap()
                .values
                .required("turn_p0")
                .unwrap(),
            &Value::Vector(vec![0., 3.])
        );
        assert_eq!(c.ball_position, ball);
        assert_eq!(c.restarts[0].ball_slot, 1);
        assert_eq!(
            serde_json::to_value((&c.game, &c.turn_state, &c.campaign_generator)).unwrap(),
            before
        );
    }
    #[test]
    fn manual_keeper_owner_stays_outfield_and_takes_the_current_tile_role() {
        let (mut c, mut s) = moved(true, false);
        let energy = s.players.iter().find(|p| p.id == 1).unwrap().energy;
        fixup_manual_keeper(&mut c, &mut s, 0).unwrap();
        let p = s.players.iter().find(|p| p.id == 1).unwrap();
        assert_eq!([p.x, p.y], [5, 3]);
        assert_eq!(p.energy, energy);
        assert_eq!(
            c.players[&1].role.as_deref(),
            Some(crate::field_reload::role(0, [5, 3]).unwrap())
        );
        assert_eq!(c.restarts[0].ball_slot, 0);
        let raw = &c.restarts[0].roster.as_ref().unwrap().active[0]
            .runtime
            .as_ref()
            .unwrap();
        assert_eq!(
            raw.values.required("param_bonus").unwrap(),
            &Value::Object(vec![])
        );
        assert!(!raw.patches.iter().any(|p| p.id == "class_bonus_gk"));
    }
    #[test]
    fn manual_keeper_repair_hands_the_keeper_role_to_the_goal_tile_occupant() {
        let (mut c, mut s) = moved(false, true);
        let positions: Vec<_> = s.players.iter().map(|p| (p.id, [p.x, p.y])).collect();
        fixup_manual_keeper(&mut c, &mut s, 0).unwrap();
        assert_eq!(c.players[&1].role.as_deref(), Some("mf"));
        assert_eq!(c.players[&2].role.as_deref(), Some("gk"));
        assert_eq!(
            s.players
                .iter()
                .map(|p| (p.id, [p.x, p.y]))
                .collect::<Vec<_>>(),
            positions
        );
        assert_eq!(c.restarts[0].ball_slot, 1);
    }
}
