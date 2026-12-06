//! Offline deterministic match orchestration. No game memory or save is written.
use crate::{
    discipline::Captured,
    draw_forecast::Snapshot,
    format::Result,
    play_calculator::Scene,
    turn_search::{self, Options, Step},
};
use serde::{Deserialize, Serialize};
fn development_tracking_off(v:&bool)->bool {!*v}
pub(crate) fn development_zero(n:&f64)->bool {*n==0.}

#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    pub scene: Scene,
    pub draw_snapshot: Snapshot,
    pub contact_context: Captured,
    #[serde(default)]
    pub zero_time_passes: u8,
    /// Physical field side -> logical reporting/policy club, including halftime
    /// swaps. Preparation maps human to club 0 and native opponent to club 1.
    #[serde(default = "initial_sides")]
    pub sides: [u8; 2],
    #[serde(default)]
    pub native_ai_snapshot: Option<crate::native_ai::Snapshot>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub manager_motivation:Option<crate::match_motivation::Context>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub cup:Option<crate::cup_fixture::StateContext>,
}
/// One explicit, normally validated human choice followed by configured play.
/// Outcomes and RNG/reset metadata are recomputed, never supplied by callers.
#[derive(Clone,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum FirstDecision {
    Play {actor:u32,action:String,target:[i32;2],#[serde(default)] receiver:Option<u32>},
    Restart {choice:crate::restart_decisions::Choice},
    Substitute {choice:crate::substitution_decisions::Choice},
}
impl FirstDecision {
    pub fn from_step(step:&Step)->Result<Self> {
        match (&step.restart_choice,&step.substitution_choice) {
            (Some(choice),None)=>Ok(Self::Restart{choice:choice.clone()}),
            (None,Some(choice))=>Ok(Self::Substitute{choice:choice.clone()}),
            (None,None)=>Ok(Self::Play{actor:step.actor.ok_or("Human play has no actor")?,
                action:step.action.clone(),target:step.target,receiver:step.receiver}),
            _=>Err("Ambiguous human decision metadata".into()),
        }
    }
}
fn initial_sides() -> [u8; 2] {
    [0, 1]
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Objectives {
    #[serde(skip_serializing_if="development_zero")]
    pub development: f64,
    pub winning: f64,
    pub positional_xp: f64,
    pub cards: f64,
    pub injuries: f64,
    pub energy: f64,
    pub opponent_opportunities: f64,
    pub goals_scored: f64,
    pub assists: f64,
    pub saves: f64,
    pub tackles: f64,
}
impl Default for Objectives {
    fn default() -> Self {
        Self {
            development: 0.,
            winning: 1.,
            positional_xp: 1.,
            cards: 1.,
            injuries: 1.,
            energy: 1.,
            opponent_opportunities: 1.,
            goals_scored: 1.,
            assists: 1.,
            saves: 1.,
            tackles: 1.,
        }
    }
}
impl Objectives {
    pub fn validate(&self) -> Result<()> {
        if [
            self.development,
            self.winning,
            self.positional_xp,
            self.cards,
            self.injuries,
            self.energy,
            self.opponent_opportunities,
            self.goals_scored,
            self.assists,
            self.saves,
            self.tackles,
        ]
        .iter()
        .any(|v| !v.is_finite() || !(0. ..=1000.).contains(v))
        {
            return Err("Invalid simulation objective weights".into());
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// Accounting only; does not change native awards or action preferences.
    #[serde(skip_serializing_if="development_tracking_off")]
    pub track_development:bool,
    pub half_duration: f32,
    pub max_decisions: usize,
    pub policies: [Options; 2],
    pub halftime_energy: f32,
    pub objectives: [Objectives; 2],
    pub management: [crate::simulation_manager::Policy; 2],
    pub opponent: Opponent,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub halftime_motivation:Option<crate::manager_motivation::Kind>,
}
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Opponent {
    #[default]
    NativeAi,
    DiagnosticPlanner,
}
impl Default for Rules {
    fn default() -> Self {
        let policy = Options {
            beam_width: 2,
            max_actions: 3,
            replay_budget: 72,
            results: 1,
            ..Default::default()
        };
        Self {
            track_development:false,
            half_duration: 45.,
            max_decisions: 1500,
            policies: [policy.clone(), policy],
            halftime_energy: 8.,
            objectives: [Objectives::default(); 2],
            management: Default::default(),
            opponent: Opponent::NativeAi,
            halftime_motivation:None,
        }
    }
}
#[derive(Clone,Serialize)]
pub struct Event {
    pub period: u8,
    pub minute: f32,
    pub team: u8,
    pub score: [f32; 2],
    pub rng_index: u32,
    pub campaign_rng_index: u32,
    pub step: Step,
    pub native_selection_draws: Vec<u32>,
}
#[derive(Clone,Serialize)]
pub struct Report {
    #[serde(skip)]
    pub(crate) setpiece_opportunity:bool,
    #[serde(skip)]
    pub(crate) opponent_corner_goal:bool,
    #[serde(skip)]
    pub(crate) rest_opportunity:bool,
    #[serde(skip)]
    pub(crate) late_rest_opportunity:bool,
    #[serde(skip)]
    pub(crate) late_lead_opportunity:bool,
    #[serde(skip)]
    pub(crate) late_chase_opportunity:bool,
    #[serde(skip)]
    pub(crate) reserve_choice_opportunity:bool,
    #[serde(skip)]
    pub(crate) manager_change_opportunity:bool,
    #[serde(skip)]
    pub(crate) possession_exit_opportunity:bool,
    pub state: State,
    pub score: [f32; 2],
    pub complete: bool,
    pub stop: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<crate::simulation_failure::Failure>,
    pub decisions: usize,
    pub replays: usize,
    pub events: Vec<Event>,
    pub warnings: Vec<String>,
    pub metrics: [crate::simulation_metrics::TeamMetrics; 2],
    #[serde(skip_serializing_if="Option::is_none")]
    pub cup_result:Option<crate::cup_match::Outcome>,
}
impl Report {
    /// Conservative search-allocation evidence, including nested review tails.
    /// This is not a score or a prediction that the alternative will improve it.
    pub fn manager_policy_opportunity(&self)->bool {self.manager_change_opportunity}
    pub fn reserve_quality_opportunity(&self)->bool {self.reserve_choice_opportunity}
}
pub fn score(state: &State) -> [f32; 2] {
    let mut scores = [0.; 2];
    for side in 0..2 {
        scores[state.sides[side] as usize] = state.contact_context.restarts[side]
            .roster
            .as_ref()
            .map_or(0., |r| r.score);
    }
    scores
}
pub(crate) fn validate(state: &State, rules: &Rules) -> Result<()> {
    state.draw_snapshot.validate()?;
    state.contact_context.campaign_generator.validate()?;
    state
        .contact_context
        .turn_state
        .as_ref()
        .ok_or("Simulation requires a turn clock")?
        .validate()?;
    if rules.half_duration != 45.
        || rules.halftime_energy != 8.
        || !matches!(state.sides, [0, 1] | [1, 0])
        || !(1..=100_000).contains(&rules.max_decisions)
    {
        return Err("Invalid simulation limits".into());
    }
    for p in &rules.policies {
        if let Some(rule)=p.score_tactics {rule.validate()?;}
    if let Some(rule)=p.conditional_search {rule.validate()?;}
        if !(1..=64).contains(&p.beam_width)
            || !(1..=16).contains(&p.max_actions)
            || !(1..=20_000).contains(&p.replay_budget)
        {
            return Err("Invalid simulation search limits".into());
        }
    }
    for policy in rules.management { policy.validate()?; }
    if !cfg!(feature="possession-exit-review") && rules.policies.iter().any(|p|p.possession_exit_review) {
        return Err("Possession-exit review is unavailable in this engine build".into());
    }
    if rules.policies.iter().any(|p|p.native_health_review && !p.native_reply_review) {
        return Err("Native health review requires native response review".into());
    }
    if rules.opponent == Opponent::NativeAi && rules.management[1] != Default::default() {
        return Err("Native opponent management cannot be overridden".into());
    }
    if rules.opponent==Opponent::NativeAi && (rules.policies[1].native_reply_review || rules.policies[1].native_health_review || rules.policies[1].corner_route_review || rules.policies[1].possession_exit_review || rules.policies[1].score_tactics.is_some() || rules.policies[1].conditional_search.is_some()) {
        return Err("Native opponent tactics cannot be replaced by human goal-veto review".into());
    }
    if rules.opponent!=Opponent::NativeAi && rules.policies.iter().any(|p|p.native_reply_review || p.corner_route_review || p.possession_exit_review) {
        return Err("Native goal-veto review requires the native AI opponent".into());
    }
    for objective in &rules.objectives {
        objective.validate()?;
    }
    if state
        .contact_context
        .restarts
        .iter()
        .any(|r| r.roster.is_none())
        || !crate::arrangements::available(&state.scene, &state.contact_context)
    {
        return Err("Simulation requires both rosters and complete formation metadata".into());
    }
    if state.cup.is_some() && rules.opponent!=Opponent::NativeAi {
        return Err("Cup simulation requires the native AI opponent".into());
    }
    crate::cup_match::validate(state)?;
    if let Some(manager)=&state.manager_motivation {
        if manager.account.national_team || state.contact_context.restarts.iter().any(|r|
            r.roster.as_ref().and_then(|r|r.match_id.as_deref())!=Some(manager.account.competition.as_str())) {
            return Err("Managed league checkpoint requires matching domestic competition facts".into());
        }
        let period=state.contact_context.turn_state.as_ref().unwrap().period;
        manager.validate_checkpoint(period)?;
        if period==1 {manager.account.commit(2,rules.halftime_motivation)?;}
    } else if rules.halftime_motivation.is_some() {
        return Err("Motivation advice requires captured manager facts".into());
    }
    Ok(())
}

fn mirror([x, y]: [i32; 2]) -> [i32; 2] {
    [11 - x, 6 - y]
}
fn swap_id(id: u32) -> u32 {
    if id >= 100 {
        id - 100
    } else {
        id + 100
    }
}
fn mirror_patches(patches: &mut [crate::match_attributes::Patch]) {
    for p in patches {
        p.source = p.source.map(swap_id);
        p.press_ball = p.press_ball.map(mirror);
    }
}
use crate::roster_history::played_fraction;

// field_team.raiseEnergy: save current non-traumatized field energy first.
fn recover_half_energy(roster: &mut crate::roster::Capture, bonus: f32) -> Result<()> {
    use crate::roster::Value;
    for man in &mut roster.active {
        if let Some(rt) = &mut man.runtime { rt.values.put("potential_display", Value::Null)?; }
        if !man.injured {
            roster.players.get_mut(man.manage_id as usize).ok_or("Missing native campaign player")?
                .put("energy", Value::Number(man.energy as f64))?;
        }
    }
    for id in 0..roster.players.len() {
        let p = &roster.players[id];
        if p.member("trauma_recover").is_some_and(Value::truthy) { continue; }
        let stamina = p.member("tree").and_then(|t| t.member("stamina_half")).is_some_and(Value::truthy);
        // campaign.def.star_tree.stamina.stamina_half.value = 1 in the audited archive.
        let delta = if stamina && played_fraction(roster, id)? == 1. { bonus + bonus * 1. } else { bonus };
        let energy = (p.required("energy")?.number()? + delta).min(100.);
        roster.players[id].put("energy", Value::Number(energy as f64))?;
    }
    for man in &mut roster.active {
        if !man.injured {
            man.energy = roster.players[man.manage_id as usize].required("energy")?.number()?;
            if let Some(rt) = &mut man.runtime { rt.values.put("energy", Value::Number(man.energy as f64))?; }
        }
    }
    Ok(())
}

/// show_stats_panel resets energy before view_stats.load ranks each active and
/// changed player. Ranking draws once per player from action.rgen, including
/// players with unequal scores; it does not update balanced duel history.
/// This runs only on the transition into the first-half summary screen.
pub(crate) fn first_half_summary(scene: &mut Scene, c: &mut Captured,
    generator: &mut crate::draw_forecast::Generator) -> Result<()> {
    use crate::roster::Value;
    for restart in &mut c.restarts {
        let roster = restart.roster.as_mut().ok_or("Missing halftime roster")?;
        // Every installed game_type uses half_energy=8 (simulation-context.json).
        recover_half_energy(roster, 8.)?;
        for man in &roster.active {
            if let Some(p) = scene.players.iter_mut().find(|p| p.id == man.field_id) {
                p.energy = man.energy as f64;
                if let Some(n) = c.players.get_mut(&man.field_id) {n.energy=man.energy;}
                if let Some(runtime) = &man.runtime {
                    // raiseEnergy updates energy but retains param until the
                    // next update_man. Match the live reader's projection.
                    (p.attributes,p.post_condition_attributes) =
                        crate::field_projection::attribute_projection(&runtime.values,
                            p.energy,&scene.weather)?;
                }
            }
        }
        // last_pass is a native alias, so its energy changes with the keeper.
        if let Some(trace) = roster.statistics.as_mut().map(|s| &mut s.trace) {
            if let Some(passer) = trace.member_mut("last_pass") {
                if let Some(id) = passer.member("manage_id").and_then(|v|v.number().ok()) {
                    if let Some(man) = roster.active.iter().find(|m|m.manage_id as f32==id) {
                        passer.put("energy",Value::Number(man.energy as f64))?;
                    }
                }
            }
        }
    }
    // view_stats.load uses the same ranking as the final match summary.
    // Its output is display-only here; its exact RNG state is retained.
    let rosters=std::array::from_fn(|side|c.restarts[side].roster.as_ref().unwrap());
    *generator=crate::match_performance::rank(rosters,generator,[0,1])?.generator;
    c.manual_changes_allowed = Some(false);
    Ok(())
}

/// Native setup_reset swaps physical teams, mirrors p0, resets the half clock,
/// then invokes both load_changes callbacks. Summary energy recovery is already
/// complete when the second-half button becomes available.
fn halftime(state: &mut State, rules: &Rules) -> Result<()> {
    let mut next=state.clone();
    let mut manager=next.manager_motivation.take();
    if let Some(m)=&mut manager {
        let score=score(&next);
        let mut rosters=next.contact_context.restarts.iter().map(|r|r.roster.clone().ok_or("Missing manager squad".to_string())).collect::<Result<Vec<_>>>()?;
        m.prepare(&mut rosters,next.sides,2,rules.halftime_motivation,score,&mut next.contact_context.campaign_generator)?;
        for (r,roster) in next.contact_context.restarts.iter_mut().zip(rosters) {r.roster=Some(roster);}
    }
    halftime_inner(&mut next,rules,&mut manager)?;
    next.manager_motivation=manager;*state=next;Ok(())
}
fn halftime_inner(state:&mut State,rules:&Rules,manager:&mut Option<crate::match_motivation::Context>)->Result<()> {
    let c = &mut state.contact_context;
    c.synchronize_roster(&state.scene)?;
    c.restarts.swap(0, 1);
    c.game.teams.swap(0, 1);
    state.sides.swap(0, 1);
    state.draw_snapshot.human.swap(0, 1);
    if let Some(ai) = &mut state.native_ai_snapshot { ai.teams.swap(0,1); }
    for p in &mut state.scene.players {
        p.id = swap_id(p.id);
        p.team = 1 - p.team;
    }
    state.scene.ball = swap_id(state.scene.ball);
    state.scene.actor = swap_id(state.scene.actor);
    state.scene.receiver = state.scene.receiver.map(swap_id);
    c.players = std::mem::take(&mut c.players)
        .into_values()
        .map(|mut n| {
            n.id = swap_id(n.id);
            n.team = 1 - n.team;
            n.start_position = n.start_position.map(mirror);
            if let Some(m) = &mut n.attribute_model {
                m.team = n.team;
            }
            if let Some(patches) = &mut n.native_patches {
                mirror_patches(patches);
            }
            (n.id, n)
        })
        .collect();
    for (side, r) in c.restarts.iter_mut().enumerate() {
        r.setup.as_ref().ok_or("Missing initial kickoff")?;
        r.support = Some(Default::default());
        r.pressing = Some(vec![]);
        r.corner_cover = Some(vec![]);
        r.phase = None;
        let roster = r.roster.as_mut().unwrap();
        for m in roster.active.iter_mut().chain(&mut roster.changed).chain(&mut roster.disabled) {
            m.field_id = swap_id(m.field_id);
            if let Some(rt) = &mut m.runtime {
                rt.values
                    .put("team", crate::roster::Value::Number(side as f64))?;
                mirror_patches(&mut rt.patches);
            }
        }
        for m in &mut roster.active {
            // setup_reset mirrors only active p0. Changed/disabled objects
            // retain their original geometry, including old p0 and turn_p0.
            m.start_position = m.start_position.map(mirror);
            if let Some(rt) = &mut m.runtime {
                if let Some(crate::roster::Value::Vector(p)) = rt.values.member("p0") {
                    if p.len()==2 {
                        let mirrored=vec![11.-p[0],6.-p[1]];
                        rt.values.put("p0",crate::roster::Value::Vector(mirrored))?;
                    }
                }
            }
        }
    }
    c.walls = Default::default();
    c.wall_members = Default::default();
    if c.game.ball_team_turn >= 0 {
        c.game.ball_team_turn = 1 - c.game.ball_team_turn;
    }
    c.ball_position = mirror(c.ball_position);
    let t = c.turn_state.as_mut().unwrap();
    t.period = 2;
    t.duration_base = rules.half_duration + 1.;
    t.max_duration = rules.half_duration;
    t.duration_extra = 0.;
    t.duration_extra_locked = false;
    t.terminated = false;
    t.ball_age = 0;
    c.game.duration = 0.;
    for side in 0..2 {
        crate::field_match_reload::load(
            c,
            &mut state.scene,
            side,
            crate::field_reload::LoadOptions {
                reset: true,
                use_score: true,
                ..Default::default()
            },
            &mut state.draw_snapshot.generator,
            &mut vec![],
        )?;
    }
    state.scene.players.sort_by_key(|p|p.id);
    let next = c.restarts[0].setup.as_ref().unwrap().initial_team;
    let reset = crate::arrangements::reset(&mut state.scene, c, next)?;
    state.scene.ball = reset.ball;
    state.scene.actor = reset.ball;
    state.scene.receiver = None;
    if let Some(m)=manager {
        c.synchronize_roster(&state.scene)?;
        m.apply_prepared(&mut state.scene,c,state.sides,2)?;
    }
    c.restarts[next as usize].first_move = true;
    c.manual_changes_allowed = Some(true);
    state.zero_time_passes = 0;
    Ok(())
}

/// Resume an explicit halftime decision without selecting either team's next
/// play. Summary recovery has already completed; this performs the same side
/// swap and reload as full games.
pub fn start_second_half(initial: &State, rules: &Rules) -> Result<State> {
    validate(initial, rules)?;
    if !initial.contact_context.turn_state.as_ref()
        .is_some_and(|t| t.period == 1 && t.terminated) {
        return Err("Second-half setup requires a completed first half".into());
    }
    let mut state = initial.clone();
    halftime(&mut state, rules)?;
    Ok(state)
}
pub fn run(initial: &State, rules: &Rules) -> Result<Report> {
    run_inner(initial,rules,None)
}
/// Replay an explicit first human decision, then resume the same policies.
/// The original full checkpoint, all RNGs, cup facts and manager context stay isolated.
pub fn run_with_first_decision(initial:&State,rules:&Rules,first:&FirstDecision)->Result<Report> {
    run_inner(initial,rules,Some(first.clone()))
}
#[cfg(feature="preparation-prefix-reuse")]
#[derive(Clone)]
pub(crate) struct RolloutPrefix {
    state:State,events:Vec<Event>,pub(crate) replays:usize,positional_xp:[f64;2],development_xp:[f64;2],
    setpiece:bool,corner_goal:bool,rest:bool,late_rest:bool,late_lead:bool,late_chase:bool,
    reserve:bool,manager:bool,possession_exit:bool,
}
fn run_inner(initial:&State,rules:&Rules,mut first:Option<FirstDecision>)->Result<Report> {
    let possession_exits=crate::possession_exit_opportunity::Scope::enter();
    let manager_changes=crate::manager_change_opportunity::Scope::enter();
    let reserve_choices=crate::reserve_choice_opportunity::Scope::enter();
    validate(initial, rules)?;
    let counterfactual=first.is_some();
    if counterfactual {
        if initial.contact_context.turn_state.as_ref().unwrap().terminated {
            return Err("A first human decision requires an active period".into());
        }
        let c=&initial.contact_context;
        let side=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
        if side>1 || initial.sides[side as usize]!=0 {
            return Err("A first decision requires the human planning turn".into());
        }
    }
    let mut state = initial.clone();
    let mut events: Vec<Event> = vec![];
    let mut replays = 0;
    let mut failure = None;
    let mut shootout_decisions=0;
    let mut positional_xp=[0.;2];
    let mut development_xp=[0.;2];
    let development=rules.track_development||rules.objectives.iter().any(|w|w.development>0.);
    let development_weights: [Vec<f64>;2]=std::array::from_fn(|side|if development {
        crate::turn_search::development_weights(&initial.contact_context,side)
    }else{vec![]});
    let mut setpiece_opportunity=false;
    let mut opponent_corner_goal=false;
    let mut rest_opportunity=false;let mut late_rest_opportunity=false;
    let mut late_lead_opportunity=false;let mut late_chase_opportunity=false;
    #[cfg(feature="preparation-prefix-reuse")]
    let prefix_key=if counterfactual {None}else{crate::simulation_prefix::key(initial,rules)?};
    #[cfg(feature="preparation-prefix-reuse")]
    let mut captured_prefix=false;
    #[cfg(feature="preparation-prefix-reuse")]
    let mut avoided_forecasts=0;
    #[cfg(feature="preparation-prefix-reuse")]
    if let Some(prefix)=prefix_key.as_ref().and_then(|key|crate::simulation_prefix::get(key,rules)) {
        avoided_forecasts=prefix.replays;captured_prefix=true;
        state=prefix.state;events=prefix.events;replays=prefix.replays;positional_xp=prefix.positional_xp;development_xp=prefix.development_xp;
        setpiece_opportunity=prefix.setpiece;opponent_corner_goal=prefix.corner_goal;
        rest_opportunity=prefix.rest;late_rest_opportunity=prefix.late_rest;
        late_lead_opportunity=prefix.late_lead;late_chase_opportunity=prefix.late_chase;
        if prefix.reserve {crate::reserve_choice_opportunity::record();}
        if prefix.manager {crate::manager_change_opportunity::record();}
        if prefix.possession_exit {crate::possession_exit_opportunity::record();}
    }
    while events.len() < rules.max_decisions {
        if state
            .contact_context
            .turn_state
            .as_ref()
            .unwrap()
            .terminated
        {
            if state.contact_context.turn_state.as_ref().unwrap().period >= 2 {
                if state.cup.is_some() {
                    match crate::cup_match::finish(&state,rules.max_decisions-events.len()) {
                        Ok(finished)=>{
                            state=finished.state;shootout_decisions=finished.kicks;
                            replays+=finished.kicks;
                            if let Some(error)=finished.failure {
                                failure=Some(crate::simulation_failure::Failure::classify(error,false,Some("shootout")));
                            }
                        },
                        Err(error)=>failure=Some(crate::simulation_failure::Failure::classify(error,false,Some("shootout"))),
                    }
                }
                break;
            }
            if let Err(e)=halftime(&mut state,rules) {
                failure=Some(crate::simulation_failure::Failure::classify(e,false,None));break;
            }
        }
        let c = &state.contact_context;
        let team = c
            .restarts
            .iter()
            .find_map(|r| r.phase.as_ref())
            .map_or_else(|| c.active_team(), |p| p.active_team);
        let period = c.turn_state.as_ref().unwrap().period;
        let minute = c.game.duration + c.turn_state.as_ref().unwrap().duration_base;
        #[cfg(feature="preparation-prefix-reuse")]
        if !captured_prefix && state.sides[team as usize]==0 && minute>=60. {
            captured_prefix=true;
            if let Some(key)=prefix_key {
                crate::simulation_prefix::insert(key,RolloutPrefix{state:state.clone(),events:events.clone(),replays,positional_xp,development_xp,
                    setpiece:setpiece_opportunity,corner_goal:opponent_corner_goal,rest:rest_opportunity,
                    late_rest:late_rest_opportunity,late_lead:late_lead_opportunity,late_chase:late_chase_opportunity,
                    reserve:reserve_choices.seen(),manager:manager_changes.seen(),possession_exit:possession_exits.seen()});
            }
        }
        // Native End turn spends no clock. Two mutually passive planners can
        // otherwise pass forever. Break that policy cycle with a legal play;
        // never invent elapsed minutes or consume synthetic random words.
        let allow_end_turn = state.zero_time_passes < 2;
        let native = state.sides[team as usize] == 1 && rules.opponent == Opponent::NativeAi;
        if state.sides[team as usize]==0 && (!late_lead_opportunity || !late_chase_opportunity) {
            let lead=score(&state)[0]-score(&state)[1];
            late_lead_opportunity|=minute>=60. && lead>=1.;
            late_chase_opportunity|=minute>=60. && lead<=0.;
        }
        if !rest_opportunity && state.sides[team as usize]==0 {
            if let Some(rest)=rules.management[0].rest_overlay() {
                rest_opportunity=rest.rest_opportunity(&state.scene,c,team).unwrap_or(false);
            }
        }
        if !late_rest_opportunity && state.sides[team as usize]==0 {
            if let Some(rest)=rules.management[0].late_rest_overlay() {
                late_rest_opportunity=rest.rest_opportunity(&state.scene,c,team).unwrap_or(false);
            }
        }
        let next = if native {
            #[cfg(feature="search-profile")]
            let _timing=crate::search_profile::scope("simulation_native");
            state.native_ai_snapshot.as_ref().ok_or_else(||"Simulation requires a complete native AI snapshot".to_string())
                .and_then(|ai|crate::native_ai_forecast::decision(&state.scene,&state.draw_snapshot,c,ai,team))
                .and_then(|mut out|{
                    if out.steps.len()!=1{return Err("Native simulation operation did not produce exactly one event".into());}
                    Ok((out.scene,out.draw_snapshot,out.contact_context,out.steps.remove(0),1,
                        Some(out.native_ai_snapshot),out.selection_draws))
                })
        } else {
            #[cfg(feature="search-profile")]
            let _timing=crate::search_profile::scope("simulation_human");
            let search=||turn_search::simulation_decision(
            &state.scene,
            &state.draw_snapshot,
            c,
            &rules.policies[state.sides[team as usize] as usize],
            &rules.objectives[state.sides[team as usize] as usize],
            allow_end_turn,
            rules.management[state.sides[team as usize] as usize],
        );
            let searched=if let Some(first)=first.take() {
                turn_search::replay_human_decision(&state.scene,&state.draw_snapshot,c,team,&first)
                    .map(|(s,d,c,step)|(s,d,c,step,1))
            }else if rules.opponent==Opponent::NativeAi
                && (rules.policies[state.sides[team as usize] as usize].native_reply_review
                    || rules.policies[state.sides[team as usize] as usize].corner_route_review
                    || rules.policies[state.sides[team as usize] as usize].possession_exit_review) {
                if let Some(ai)=&state.native_ai_snapshot {
                    turn_search::simulation_decision_with_ai(&state.scene,&state.draw_snapshot,c,
                        &rules.policies[state.sides[team as usize] as usize],
                        &rules.objectives[state.sides[team as usize] as usize],allow_end_turn,
                        rules.management[state.sides[team as usize] as usize],ai)
                }else{search()}
            }else{search()};
            searched.map(|(s,d,c,step,cost)|{
            let mut ai=state.native_ai_snapshot.clone();
            if let Some(ai)=&mut ai{step.native_logic.apply(ai);}
            (s,d,c,step,cost,ai,vec![])
        })};
        let (scene, snapshot, context, step, cost, native_ai_snapshot, native_selection_draws) = match next {
            Ok(next) => next,
            Err(e) => {
                failure = Some(crate::simulation_failure::Failure::classify(e, native,
                    c.restarts.iter().find_map(|r| r.phase.as_ref()).map(|p| p.kind.as_str())));
                break;
            }
        };
        if native && c.restarts[team as usize].corner {
            let goals=|c:&Captured|c.restarts[team as usize].roster.as_ref().map_or(0.,|r|r.score);
            opponent_corner_goal|=goals(&context)>goals(c);
        }
        if state.sides[team as usize]==0 {setpiece_opportunity|=step.setpiece_opportunity;}
        let passes = if step.action == "end_turn" && context.game.duration == c.game.duration {
            state.zero_time_passes.saturating_add(1)
        } else {
            0
        };
        for (side,xp) in crate::simulation_metrics::positional_xp_gains(c,&context).into_iter().enumerate() {
            positional_xp[state.sides[side] as usize]+=xp;
        }
        if development {for side in 0..2 {
            let initial_side=initial.sides.iter().position(|&club|club==state.sides[side]).unwrap();
            development_xp[state.sides[side] as usize]+=crate::turn_search::development_xp_gain(c,&context,side as u8,&development_weights[initial_side]);
        }}
        state = State {
            scene,
            draw_snapshot: snapshot,
            contact_context: context,
            zero_time_passes: passes,
            sides: state.sides,
            native_ai_snapshot,
            manager_motivation:state.manager_motivation,
            cup:state.cup,
        };
        replays += cost;
        events.push(Event {
            period,
            minute,
            team: state.sides[team as usize],
            score: score(&state),
            rng_index: state.draw_snapshot.generator.index,
            campaign_rng_index: state.contact_context.campaign_generator.index,
            step,
            native_selection_draws,
        });
    }
    let cup_result=crate::cup_match::outcome(&state)?;
    let missing_cup=state.cup.is_none() && state.contact_context.restarts.iter().any(|r|r.roster.as_ref()
        .and_then(|r|r.match_id.as_deref()).is_some_and(|id|crate::cup_fixture::family(id).is_ok()));
    if missing_cup && state.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period>=2)
        && failure.is_none() {
        failure=Some(crate::simulation_failure::Failure::classify(
            "Cup completion requires explicit round/leg/group and setup identity facts".into(),false,None));
    }
    let complete = state
        .contact_context
        .turn_state
        .as_ref()
        .is_some_and(|t| t.terminated && t.period >= 2)
        && !missing_cup
        && !cup_result.as_ref().is_some_and(|c|c.shootout_pending);
    let mut metrics = crate::simulation_metrics::between(initial, &state)?;
    for (club,xp) in positional_xp.into_iter().enumerate() {
        metrics[club].positional_xp += xp;
        metrics[club].development_xp = development_xp[club];
    }
    for (club,xp) in crate::cup_match::new_xp(initial,&state).into_iter().enumerate() {metrics[club].positional_xp+=xp;}
    let stop = failure.as_ref().map(|f| f.message.clone())
        .unwrap_or_else(|| if complete { "Full time" } else { "Decision limit" }.into());
    let cup_warning=cup_result.is_some();
    let mut report=Report { reserve_choice_opportunity:reserve_choices.seen(),possession_exit_opportunity:possession_exits.seen(),manager_change_opportunity:manager_changes.seen(),late_rest_opportunity,late_chase_opportunity,late_lead_opportunity,rest_opportunity,opponent_corner_goal,setpiece_opportunity,score: score(&state), decisions: events.len()+shootout_decisions, state, complete, metrics,cup_result,
        stop, failure,
        replays, events, warnings: vec![
            if rules.opponent == Opponent::DiagnosticPlanner {
                "Diagnostic proxy opponent: these results cannot establish performance against the in-game AI.".into()
            } else { "Native AI is required; unsupported decisions stop without a proxy fallback.".into() },
            "After two consecutive zero-time passes the policy requires a legal play to break the cycle.".into(),
            if cup_warning {
                "Virtual cup: native leg/aggregate/away-goal completion and seeded shootouts; fixture facts and kickoff rolls are explicit, not a scheduled-fixture prediction.".into()
            } else if initial.manager_motivation.is_some() {
                "Managed virtual fixture: source-derived motivation callbacks; observed native startup validation remains open. Extra time and shootouts are not modeled.".into()
            } else {"Dressing-room motivation changes, extra time and shootouts are not yet modeled.".into()},
        ] };
    if counterfactual {report.warnings.push("Counterfactual continuation: the requested first human decision replaces the policy's first choice. Later decisions follow the configured policies.".into());}
    #[cfg(feature="preparation-prefix-reuse")]
    if prefix_key.is_some() {crate::simulation_prefix::finished(report.replays,avoided_forecasts);}
    Ok(report)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn fixture() -> State {
        let (mut c, s, rng) = crate::field_match_reload::tests::fixture();
        c.turn_state.as_mut().unwrap().period = 1;
        c.ball_hand = false;
        c.ball_head = false;
        State {
            scene: s,
            draw_snapshot: Snapshot {
                generator: rng,
                history: vec![-1; 20],
                balanced: false,
                low_random: 0,
                human: [true, false],
                warnings: vec![],
            },
            contact_context: c,
            zero_time_passes:0,manager_motivation:None,cup:None,
            sides: initial_sides(),
            native_ai_snapshot: None,
        }
    }
    #[test]
    fn opponent_policy_can_act_without_changing_rng_human_flags_and_input_is_immutable() {
        let mut state = fixture();
        state.contact_context.restarts[0].turns_remaining = 0.;
        state.contact_context.restarts[1].turns_remaining = 3.;
        let before = serde_json::to_value(&state).unwrap();
        let rules = Rules {
            max_decisions: 1,
            opponent: Opponent::DiagnosticPlanner,
            ..Default::default()
        };
        let result = run(&state, &rules).unwrap();
        assert_eq!(result.decisions, 1, "{}", result.stop);
        assert_eq!(result.events[0].team, 1);
        assert_eq!(result.state.draw_snapshot.human, [true, false]);
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
        assert!(!result.complete);
    }
    #[test]
    fn identical_checkpoints_produce_identical_events_and_rng() {
        let state = fixture();
        let rules = Rules {
            max_decisions: 2,
            opponent: Opponent::DiagnosticPlanner,
            ..Default::default()
        };
        let a = run(&state, &rules).unwrap();
        let b = run(&state, &rules).unwrap();
        assert_eq!(a.decisions, 2, "{}", a.stop);
        assert_eq!(
            serde_json::to_value(&a).unwrap(),
            serde_json::to_value(&b).unwrap()
        );
    }
    #[test]
    fn resuming_a_checkpoint_keeps_policy_memory_and_rng_exact() {
        let initial = fixture();
        let rules = Rules {
            max_decisions: 4,
            opponent: Opponent::DiagnosticPlanner,
            ..Default::default()
        };
        let continuous = run(&initial, &rules).unwrap();
        let short = Rules {
            max_decisions: 2,
            ..rules
        };
        let first = run(&initial, &short).unwrap();
        let second = run(&first.state, &short).unwrap();
        assert_eq!(continuous.decisions, first.decisions + second.decisions);
        for club in 0..2 {
            assert_eq!(continuous.metrics[club].positional_xp,
                first.metrics[club].positional_xp+second.metrics[club].positional_xp);
        }
        assert_eq!(
            serde_json::to_value(continuous.state).unwrap(),
            serde_json::to_value(second.state).unwrap()
        );
    }
    #[test]
    fn halftime_resets_local_clock_alternates_kickoff_and_keeps_scores() {
        let mut s = fixture();
        s.contact_context.turn_state.as_mut().unwrap().terminated = true;
        s.contact_context.restarts[0].roster.as_mut().unwrap().score = 2.;
        halftime(&mut s, &Rules::default()).unwrap();
        let t = s.contact_context.turn_state.as_ref().unwrap();
        assert_eq!((t.period, t.duration_base, t.max_duration), (2, 46., 45.));
        assert_eq!(s.contact_context.game.duration, 0.);
        assert_eq!(score(&s), [2., 0.]);
        assert!(s.contact_context.restarts[0].first_move);
        assert_eq!(s.contact_context.active_team(), 0);
        assert_eq!(s.sides, [1, 0]);
        assert_eq!(s.draw_snapshot.human, [false, true]);
        let mut after_pass=s.contact_context.clone();after_pass.restarts[0].first_move=false;
        assert!(crate::turns::opening_skill_reason("feint", &after_pass, 0).is_some(), "the whole second-half kickoff turn remains protected");
    }
    #[test]
    fn halftime_energy_uses_live_energy_and_only_full_history_gets_stamina_bonus() {
        use crate::roster::Value;
        let mut state = fixture();
        let r = state.contact_context.restarts[0].roster.as_mut().unwrap();
        // Four players: full-match starter, unused reserve, substitute, trauma recovery.
        let player = |recover| Value::Object(vec![
            ("energy".into(), Value::Number(80.)),
            ("tree".into(), Value::Object(vec![("stamina_half".into(), Value::Number(1.))])),
            ("trauma_recover".into(), Value::Number(recover)),
        ]);
        r.players = vec![player(0.), player(0.), player(0.), player(2.)];
        let row = |loaded, positions: [[f32; 2]; 4]| Value::Object(vec![
            ("loaded".into(), loaded),
            ("placement".into(), Value::Object(positions.into_iter().map(|p| ("".into(), Value::Vector(p.to_vec()))).collect())),
        ]);
        r.replacement = Value::Object(vec![("backup".into(), Value::Object(vec![
            ("".into(), row(Value::Number(0.), [[3., 5.], [0., -1.], [0., -1.], [0., -1.]])),
            ("".into(), row(Value::Number(0.25), [[3., 6.], [0., -1.], [2., 5.], [0., -1.]])),
            // A pending change must not affect actual playing history.
            ("".into(), row(Value::Null, [[0., -1.]; 4])),
        ]))]);
        assert_eq!(played_fraction(r, 0).unwrap(), 1.);
        assert_eq!(played_fraction(r, 1).unwrap(), 0.);
        assert_eq!(played_fraction(r, 2).unwrap(), 0.75);
        let mut active = r.active[0].clone();
        active.manage_id = 0;
        active.energy = 40.;
        active.injured = false;
        r.active = vec![active];
        recover_half_energy(r, 8.).unwrap();
        let energies: Vec<_> = r.players.iter().map(|p| p.required("energy").unwrap().number().unwrap()).collect();
        assert_eq!(energies, vec![56., 88., 88., 80.]);
        assert_eq!(r.active[0].energy, 56.);
        // Substituting the starter out truncates the history rather than granting the bonus.
        let Value::Object(backups) = r.replacement.member_mut("backup").unwrap() else { unreachable!() };
        backups.pop();
        backups.push(("".into(), row(Value::Number(0.5), [[0., -1.]; 4])));
        assert_eq!(played_fraction(r, 0).unwrap(), 0.5);
        assert_eq!(played_fraction(r, 2).unwrap(), 0.25);
    }

    #[test]
    fn fulltime_is_terminal_without_consuming_draws() {
        let mut s = fixture();
        let t = s.contact_context.turn_state.as_mut().unwrap();
        t.period = 2;
        t.terminated = true;
        let report = run(&s, &Rules::default()).unwrap();
        assert!(report.complete);
        assert_eq!(report.decisions, 0);
        assert_eq!(
            serde_json::to_value(&s).unwrap(),
            serde_json::to_value(&report.state).unwrap()
        );
    }
    #[test]
    fn managed_halftime_payment_and_effects_are_not_repeated_on_resume() {
        let mut initial:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-league-halftime.json")).unwrap();
        // Synthetic unlocked ability/balance, distinct from the real profile.
        let account=&mut initial.manager_motivation.as_mut().unwrap().account;
        account.levels=[2;4];account.fame=vec![100];
        let before=serde_json::to_value(&initial).unwrap();
        let rules=Rules {max_decisions:2,halftime_motivation:Some(crate::manager_motivation::Kind::Yell),..Default::default()};
        let next=start_second_half(&initial,&rules).unwrap();
        let manager=next.manager_motivation.as_ref().unwrap();
        assert_eq!(manager.account.fame,vec![55]);assert_eq!(manager.boundaries[1].payment.cost,45.);
        assert_eq!(manager.boundaries[1].effects[1].motivation.unwrap().id,crate::manager_motivation::Kind::Yell);
        assert_eq!(next.sides,[1,0]);assert_eq!(manager.boundaries[1].effects[1].grants.len(),11);
        let direct=run(&initial,&rules).unwrap();let resumed=run(&next,&rules).unwrap();
        assert_eq!(direct.decisions,2,"{}",direct.stop);assert_eq!(resumed.decisions,2,"{}",resumed.stop);
        assert_eq!(serde_json::to_value(&direct.state).unwrap(),serde_json::to_value(&resumed.state).unwrap());
        assert_eq!(direct.state.manager_motivation.as_ref().unwrap().account.fame,vec![55]);
        assert_eq!(serde_json::to_value(initial).unwrap(),before);
    }
    #[test]
    fn managed_half_keeps_native_ai_before_human_in_the_shared_effect_stream() {
        use crate::{manager_motivation::Kind,roster::Value};
        let mut initial:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-league-halftime.json")).unwrap();
        initial.contact_context.campaign_generator=crate::draw_forecast::Generator::from_native_seed(2);
        let context=initial.manager_motivation.as_mut().unwrap();
        context.account.levels=[2;4];context.account.fame=vec![100];
        context.account.levels[1]=3;
        context.ai_team=Value::Object(vec![("ai_motivation".into(),Value::Object(vec![("inspire".into(),Value::Number(2.))]))]);
        context.league.as_mut().unwrap().tour=33.;context.league.as_mut().unwrap().points=[50.,50.];
        let rules=Rules {halftime_motivation:Some(Kind::Inspire),..Default::default()};
        // Independently stop the same native half setup just before callbacks.
        let mut prepared=initial.clone();let mut manager=prepared.manager_motivation.take().unwrap();
        let mut rosters=prepared.contact_context.restarts.iter().map(|r|r.roster.clone().unwrap()).collect::<Vec<_>>();
        manager.prepare(&mut rosters,prepared.sides,2,Some(Kind::Inspire),score(&prepared),&mut prepared.contact_context.campaign_generator).unwrap();
        for (r,roster) in prepared.contact_context.restarts.iter_mut().zip(rosters) {r.roster=Some(roster);}
        halftime_inner(&mut prepared,&rules,&mut None).unwrap();
        let mut expected=prepared.contact_context.campaign_generator.clone();let mut raw=vec![];
        let expected_ai:Vec<_>=(0..11).map(|_|0.3_f32*100.+expected.integer(71,&mut raw) as f32).collect();
        let expected_human:Vec<_>=(0..11).map(|_|70.+expected.integer(31,&mut raw) as f32).collect();
        let next=start_second_half(&initial,&rules).unwrap();
        let audit=&next.manager_motivation.as_ref().unwrap().boundaries[1];
        assert_eq!(audit.effects[0].motivation.unwrap().id,Kind::Inspire);
        assert_eq!(audit.effects[1].motivation.unwrap().id,Kind::Inspire);
        assert_eq!((audit.effects[0].side,audit.effects[1].side),(0,1));
        assert_eq!(audit.effects[0].inspiration.iter().map(|(_,v)|*v).collect::<Vec<_>>(),expected_ai);
        assert_eq!(audit.effects[1].inspiration.iter().map(|(_,v)|*v).collect::<Vec<_>>(),expected_human);
        assert_eq!([audit.effects[0].raw.clone(),audit.effects[1].raw.clone()].concat(),raw);
        assert_eq!(serde_json::to_value(&expected).unwrap(),serde_json::to_value(&next.contact_context.campaign_generator).unwrap());
    }
    #[test]
    fn manager_boundary_failure_retains_the_last_complete_checkpoint() {
        let mut initial:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-league-halftime.json")).unwrap();
        let manager=initial.manager_motivation.as_mut().unwrap();
        manager.account.levels=[2;4];manager.account.fame=vec![100];manager.league=None;
        let before=serde_json::to_value(&initial).unwrap();
        let rules=Rules {halftime_motivation:Some(crate::manager_motivation::Kind::Yell),..Default::default()};
        let report=run(&initial,&rules).unwrap();
        assert!(!report.complete);assert_eq!(report.decisions,0);
        assert!(report.stop.contains("domestic table facts"));
        assert!(report.failure.is_some());
        assert_eq!(serde_json::to_value(&report.state).unwrap(),before);
        assert_eq!(serde_json::to_value(&initial).unwrap(),before);
    }
    #[test]
    fn actual_saved_manager_cannot_receive_locked_or_unaffordable_talks() {
        let initial:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-league-halftime.json")).unwrap();
        let before=serde_json::to_value(&initial).unwrap();
        let rules=Rules {halftime_motivation:Some(crate::manager_motivation::Kind::Yell),..Default::default()};
        assert!(start_second_half(&initial,&rules).err().unwrap().contains("Locked"));
        let mut poor=initial.clone();poor.manager_motivation.as_mut().unwrap().account.levels=[2;4];
        assert!(start_second_half(&poor,&rules).err().unwrap().contains("InsufficientResources"));
        assert_eq!(serde_json::to_value(&initial).unwrap(),before);
    }
    #[test]
    fn ownerless_half_end_does_not_require_an_active_loose_ball_planner() {
        // Generated from coordinated preparation, not a native UI capture.
        let initial:State=serde_json::from_str(include_str!("../../tests/fixtures/simulated-ownerless-halftime-before.json")).unwrap();
        let before=serde_json::to_value(&initial).unwrap();
        let rules=Rules {max_decisions:1,..Default::default()};
        let first=run(&initial,&rules).unwrap();
        assert_eq!(first.decisions,1,"{}",first.stop);
        assert!(first.failure.is_none());
        assert!(first.state.contact_context.turn_state.as_ref().unwrap().terminated);
        assert_eq!(first.state.contact_context.turn_state.as_ref().unwrap().period,1);
        assert!(first.state.contact_context.restarts.iter().all(|r|r.ball_slot == -1 && r.turns_remaining == 0.));
        assert!(first.state.scene.players.iter().any(|p|p.id==first.state.scene.ball));
        let resumed=run(&first.state,&rules).unwrap();
        let continuous=run(&initial,&Rules {max_decisions:2,..Default::default()}).unwrap();
        assert_eq!(resumed.decisions,1,"{}",resumed.stop);
        assert!(resumed.failure.is_none());
        assert_eq!(resumed.state.contact_context.turn_state.as_ref().unwrap().period,2);
        assert_eq!(serde_json::to_value(&resumed.state).unwrap(),serde_json::to_value(&continuous.state).unwrap());
        assert_eq!(serde_json::to_value(&initial).unwrap(),before);
    }
    #[test]
    fn native_opponent_executes_and_checkpoint_resume_preserves_both_generators() {
        let i=crate::native_ai_forecast::tests::projected();
        let initial=State {scene:i.scene,draw_snapshot:i.draw_snapshot,contact_context:i.contact_context,
            zero_time_passes:0,manager_motivation:None,cup:None,sides:[1,0],native_ai_snapshot:Some(i.native_ai_snapshot)};
        let before=serde_json::to_value(&initial).unwrap();
        let rules=Rules {max_decisions:3,..Default::default()};
        let full=run(&initial,&rules).unwrap();
        assert_eq!(full.decisions,3,"{}",full.stop);
        assert!(full.events.iter().all(|e|e.team==1));
        assert!(!full.events[0].native_selection_draws.is_empty());
        let first=run(&initial,&Rules{max_decisions:1,..rules.clone()}).unwrap();
        let rest=run(&first.state,&Rules{max_decisions:2,..rules}).unwrap();
        assert_eq!(rest.decisions,2,"{}",rest.stop);
        assert_eq!(serde_json::to_value(&full.state).unwrap(),serde_json::to_value(&rest.state).unwrap());
        assert_eq!(full.state.draw_snapshot.human,initial.draw_snapshot.human);
        assert_eq!(serde_json::to_value(&initial).unwrap(),before);
    }
    #[test]
    fn native_opponent_never_silently_uses_the_diagnostic_planner() {
        let mut state = fixture();
        state.contact_context.restarts[0].turns_remaining = 0.;
        state.contact_context.restarts[1].turns_remaining = 3.;
        let before = serde_json::to_value(&state).unwrap();
        let report = run(&state, &Rules::default()).unwrap();
        assert!(!report.complete);
        assert_eq!(report.decisions, 0);
        assert_eq!(report.replays, 0);
        assert!(report.stop.contains("complete native AI snapshot"));
        assert_eq!(report.failure.as_ref().unwrap().kind, crate::simulation_failure::Kind::ExecutionError);
        assert!(report.failure.as_ref().unwrap().native_fault_evidence.is_none());
        assert_eq!(serde_json::to_value(report.state).unwrap(), before);
    }
}

#[cfg(test)]
#[path="simulation_first_decision_tests.rs"]
mod first_decision_tests;
