//! Budgeted alternating best responses; payoff results are cached across rounds.
use crate::{
    format::Result,
    simulation::{self, Objectives, Rules, State},
    simulation_metrics::TeamMetrics,
    turn_search::Options,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};
#[derive(Clone, Serialize, Deserialize)]
pub struct Strategy {
    pub label: String,
    pub policy: Options,
    #[serde(default)]
    pub objectives: Objectives,
    #[serde(default)]
    pub management: crate::simulation_manager::Policy,
    /// None preserves the prepared kickoff choice and the caller's halftime
    /// rule. Some explicitly selects/declines each human boundary choice.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub talks:Option<Talks>,
    /// Optional pre-match squad and formation, using stable campaign indices.
    #[serde(default)]
    pub lineup: Option<Vec<SetupPlayer>>,
    /// Ordered changes to each scenario's prepared lineup. Mutually exclusive
    /// with a fixed lineup. Absent active players leave that edit unapplied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<LineupEdit>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize,Default)]
#[serde(default,deny_unknown_fields)]
pub struct Talks {
    pub kickoff:Option<crate::manager_motivation::Kind>,
    pub halftime:Option<crate::manager_motivation::Kind>,
}
impl Strategy {
    pub fn configure_rules(&self,rules:&mut Rules) {
        rules.policies[0]=self.policy.clone();rules.objectives[0]=self.objectives;
        rules.management[0]=self.management;
        if let Some(talks)=self.talks {rules.halftime_motivation=talks.halftime;}
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetupPlayer {
    pub manage_id: usize,
    /// Native formation coordinates: [width row, distance from own goal].
    pub placement: [f32; 2],
    #[serde(default)]
    pub primary_class: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LineupEdit {
    /// Rebuild from this scenario's whole squad, using isolated planning draws.
    /// Must be the first edit; following edits refine the generated deployment.
    Setup { use_top: bool, defense_preset: usize },
    Replace { outgoing: usize, incoming: usize },
    Move { manage_id: usize, offset: [i8; 2] },
    Swap { first: usize, second: usize },
    Class { manage_id: usize, primary_class: String },
}
fn prepared_lineup(r: &crate::roster::Capture) -> Result<Vec<SetupPlayer>> {
    let mut lineup = Vec::new();
    if r.active.is_empty() {
        for (manage_id,p) in r.players.iter().enumerate() {
            let placement=p.placement()?;
            if placement[1]>=0. {
                lineup.push(SetupPlayer {manage_id,placement,primary_class:p.selected_class()?});
            }
        }
        return Ok(lineup);
    }
    for active in &r.active {
        let id = active.manage_id as usize;
        let p = r.players.get(id).ok_or("Invalid active squad identity")?;
        let crate::roster::Value::Vector(tile) = p.required("placement")? else {
            return Err("Missing squad placement".into());
        };
        lineup.push(SetupPlayer { manage_id: id,
            placement: tile.clone().try_into().map_err(|_| "Invalid squad placement")?,
            primary_class: p.selected_class()? });
    }
    lineup.sort_by_key(|p| p.manage_id);
    Ok(lineup)
}
fn resolve_lineup(r: &crate::roster::Capture, opponent: &crate::roster::Capture,
    planning: &crate::draw_forecast::Generator, strategy: &Strategy,
    original:Option<Vec<SetupPlayer>>) -> Result<Option<Vec<SetupPlayer>>> {
    if let Some(lineup) = &strategy.lineup {
        if !strategy.edits.is_empty() { return Err("Choose a fixed lineup or adaptive edits, not both".into()); }
        return Ok(Some(lineup.clone()));
    }
    if strategy.edits.is_empty() { return Ok(None); }
    if strategy.edits.len() > 64 { return Err("Too many adaptive lineup edits".into()); }
    let original = match original {Some(lineup)=>lineup,None=>prepared_lineup(r)?};
    let mut lineup = original.clone();
    for (index, edit) in strategy.edits.iter().enumerate() {
        let ids = match edit {
            LineupEdit::Setup {..} => vec![],
            LineupEdit::Replace { outgoing, incoming } => vec![*outgoing, *incoming],
            LineupEdit::Move { manage_id, .. } | LineupEdit::Class { manage_id, .. } => vec![*manage_id],
            LineupEdit::Swap { first, second } => vec![*first, *second],
        };
        if ids.iter().any(|id| *id >= r.players.len()) { return Err("Invalid adaptive squad identity".into()); }
        match edit {
            LineupEdit::Setup {use_top, defense_preset} => {
                if index != 0 {return Err("Coordinated setup must be the first lineup edit".into());}
                let mut squad = r.clone();
                crate::formation_repair::setup(&mut squad, opponent,
                    crate::formation_repair::SetupOptions {use_top:*use_top, defense_preset:*defense_preset,
                        ..Default::default()}, &mut planning.clone(), &mut vec![])?;
                lineup.clear();
                for (manage_id, player) in squad.players.iter().enumerate() {
                    let placement = player.placement()?;
                    if placement[1] >= 0. {
                        lineup.push(SetupPlayer {manage_id,placement,primary_class:player.selected_class()?});
                    }
                }
            }
            LineupEdit::Replace { outgoing, incoming } => {
                if let Some(slot) = lineup.iter().position(|p| p.manage_id == *outgoing) {
                    if !lineup.iter().any(|p| p.manage_id == *incoming) {
                        lineup[slot].manage_id = *incoming;
                        lineup[slot].primary_class = r.players[*incoming].selected_class()?;
                    }
                }
            }
            LineupEdit::Move { manage_id, offset } => {
                if offset.iter().any(|v| !(-11..=11).contains(v)) { return Err("Invalid adaptive formation offset".into()); }
                if let Some(p) = lineup.iter_mut().find(|p| p.manage_id == *manage_id) {
                    p.placement[0] += offset[0] as f32;
                    p.placement[1] += offset[1] as f32;
                }
            }
            LineupEdit::Swap { first, second } => {
                if let (Some(a), Some(b)) = (lineup.iter().position(|p| p.manage_id == *first),
                    lineup.iter().position(|p| p.manage_id == *second)) {
                    let tile = lineup[a].placement;
                    lineup[a].placement = lineup[b].placement;
                    lineup[b].placement = tile;
                }
            }
            LineupEdit::Class { manage_id, primary_class } => {
                let mut player = r.players[*manage_id].clone();
                crate::formation_placement::promote_primary(&mut player, primary_class)?;
                if let Some(p) = lineup.iter_mut().find(|p| p.manage_id == *manage_id) {
                    p.primary_class = Some(primary_class.clone());
                }
            }
        }
    }
    lineup.sort_by_key(|p| p.manage_id);
    Ok((lineup != original).then_some(lineup))
}
fn set_lineup(r:&mut crate::roster::Capture,lineup:&[SetupPlayer])->Result<()> {
        if !(6..=11).contains(&lineup.len()) || !lineup.iter().any(|p| p.placement == [3., 0.]) {
            return Err("Candidate lineup needs 6–11 players including a goalkeeper tile".into());
        }
        for (i, item) in lineup.iter().enumerate() {
            if item.manage_id >= r.players.len()
                || item
                    .placement
                    .iter()
                    .any(|v| !v.is_finite() || v.fract() != 0.)
                || !(0. ..=6.).contains(&item.placement[0])
                || !(0. ..=11.).contains(&item.placement[1])
                || ([0., 11.].contains(&item.placement[1]) && item.placement[0] != 3.)
                || crate::formation_placement::position(item.placement, 0.).is_err()
                || lineup[..i]
                    .iter()
                    .any(|p| p.manage_id == item.manage_id || p.placement == item.placement)
                || r.players[item.manage_id]
                    .member("trauma")
                    .is_some_and(crate::roster::Value::truthy)
                || crate::roster::card_status(
                    &r.players[item.manage_id],
                    r.match_id.as_deref().unwrap_or(""),
                )?
                .banned
            {
                return Err("Illegal pre-match lineup candidate".into());
            }
            if let Some(class) = &item.primary_class {
                let classes = r.players[item.manage_id].member("class2");
                let learned = match classes {
                    Some(crate::roster::Value::Object(v) | crate::roster::Value::Table(v)) => {
                        v.iter().any(|(_, v)| v.text() == Some(class.as_str()))
                    }
                    _ => false,
                };
                if !learned {
                    return Err("Pre-match class choice must already be learned".into());
                }
            }
        }
        for (id, p) in r.players.iter_mut().enumerate() {
            let tile = if let Some(selected)=lineup.iter().find(|p|p.manage_id==id) {
                selected.placement
            }else{
                // A formation edit does not move unrelated substitutes. Native
                // planning captures retain distinct bench coordinates, which
                // also belong in the later replacement backup.
                let previous=p.placement()?;
                if previous[1]<0. {previous}else{[0.,-1.]}
            };
            p.put("placement", crate::roster::Value::Vector(tile.to_vec()))?;
            if let Some(class) = lineup
                .iter()
                .find(|p| p.manage_id == id)
                .and_then(|p| p.primary_class.as_ref())
            {
                crate::formation_placement::promote_primary(p, class)?;
            }
        }
        r.active.clear();
        r.changed.clear();
        r.disabled.clear();
        r.reload
            .as_mut()
            .ok_or("Missing lineup reload metadata")?
            .ball_slot = -1;
        r.update_order()?;
    Ok(())
}
/// Carry manual preparation metadata, never post-talk energy, grants or XP.
/// Primary-class tags may change, but the original learned classes must agree.
fn carry_preparation(base:&mut crate::roster::Capture,current:&crate::roster::Capture)->Result<()> {
    use crate::roster::Value;
    if base.players.len()!=current.players.len() {return Err("Managed preparation squad changed since capture".into());}
    for (before,now) in base.players.iter_mut().zip(&current.players) {
        let same_classes=match (before.member("class2"),now.member("class2")) {
            (Some(Value::Object(a)|Value::Table(a)),Some(Value::Object(b)|Value::Table(b)))=>
                a.len()==b.len() && a.iter().zip(b).all(|((_,a),(_,b))|a==b),
            (a,b)=>a==b,
        };
        if !same_classes {return Err("Managed preparation cannot change learned classes".into());}
        before.put("placement",now.required("placement")?.clone())?;
        if let Some(classes)=now.member("class2") {before.put("class2",classes.clone())?;}
    }
    let order=current.team_fields.iter().find(|(k,_)|k=="order").ok_or("Missing current preparation order")?.1.clone();
    let target=base.team_fields.iter_mut().find(|(k,_)|k=="order").ok_or("Missing original preparation order")?;
    target.1=order;Ok(())
}
fn regenerate(initial:&State,strategies:&[&Strategy;2])->Result<State> {
    crate::preparation_advice::validate(initial)?;
    if initial.contact_context.game.duration!=0. || !matches!(initial.sides,[0,1]|[1,0])
        || initial.contact_context.turn_state.as_ref().is_none_or(|t|t.period!=1 || t.terminated)
        || initial.zero_time_passes!=0 {
        return Err("Managed lineup regeneration requires an untouched virtual kickoff".into());
    }
    let side=crate::simulation_search::human_side(initial)?;
    let old=initial.manager_motivation.as_ref().ok_or("Missing managed preparation")?;
    old.validate_checkpoint(1)?;
    let template=old.preparation.as_ref().ok_or("Managed kickoff has no fresh preparation template; prepare it again from the save")?;
    let mut base=(*template.base).clone();
    if base.sides!=initial.sides || base.draw_snapshot.human!=initial.draw_snapshot.human {return Err("Managed preparation template belongs to a different controller assignment".into());}
    base.native_ai_snapshot=initial.native_ai_snapshot.clone();
    if base.native_ai_snapshot.as_ref().is_some_and(|ai|ai.teams.iter().any(|t|t.armed || t.idea.is_some())) {
        return Err("Managed preparation cannot reuse an active native plan".into());
    }
    // Human candidates see the fixed native-prepared opponent; they never
    // optimize or regenerate its squad. Planning consumes an isolated copy.
    if strategies[1].lineup.is_some() || !strategies[1].edits.is_empty() || strategies[1].talks.is_some() {
        return Err("Managed preparation fixes the native opponent's lineup".into());
    }
    let current=initial.contact_context.restarts[side].roster.as_ref().ok_or("Missing current preparation squad")?;
    // Saved placements may include injured/suspended players that native
    // loading excluded. Local edits start from the actual field cohort.
    let original=prepared_lineup(current)?;
    carry_preparation(base.contact_context.restarts[side].roster.as_mut().ok_or("Missing preparation squad")?,current)?;
    let own=base.contact_context.restarts[side].roster.as_ref().unwrap();
    let opponent=base.contact_context.restarts[1-side].roster.as_ref().ok_or("Missing preparation opponent")?;
    if let Some(lineup)=resolve_lineup(own,opponent,&base.contact_context.campaign_generator,strategies[0],Some(original))? {
        set_lineup(base.contact_context.restarts[side].roster.as_mut().unwrap(),&lineup)?;
    }
    let kickoff=strategies[0].talks.map_or(old.account.selected[0].map(|m|m.id),|t|t.kickoff);
    let manager=template.manager(kickoff)?;
    let out=crate::simulation_save::initialize_kickoff(base,Some(manager),
        if template.selected_ai.is_some(){None}else{kickoff})?;
    if let Some(talks)=strategies[0].talks {
        out.manager_motivation.as_ref().unwrap().account.commit(2,talks.halftime)?;
    }
    let mut occupied=BTreeSet::new();
    if out.scene.players.iter().any(|p|!occupied.insert((p.x,p.y))) {
        return Err("Candidate formation creates overlapping players at kickoff".into());
    }
    Ok(out)
}
pub(crate) fn apply_lineups(initial: &State, strategies: &[&Strategy; 2]) -> Result<State> {
    if initial.manager_motivation.is_some() && strategies.iter().any(|s|s.lineup.is_some() || !s.edits.is_empty() || s.talks.is_some()) {
        return regenerate(initial,strategies);
    }
    if strategies.iter().any(|s|s.talks.is_some()) {return Err("Talk choices require a fresh managed preparation template".into());}
    let mut state = initial.clone();
    let mut changed = false;
    for club in 0..2 {
        if strategies[club].lineup.is_none() && strategies[club].edits.is_empty() { continue; }
        if state.contact_context.game.duration != 0.
            || state.contact_context.turn_state.as_ref().is_none_or(|t| t.period != 1 || t.terminated)
            || !matches!(state.sides,[0,1]|[1,0])
        {
            return Err("Lineup candidates require a pre-kickoff checkpoint".into());
        }
        let side=state.sides.iter().position(|&id|id as usize==club).ok_or("Invalid pre-match club mapping")?;
        let r = state.contact_context.restarts[side].roster.as_ref().ok_or("Missing pre-match squad")?;
        let opponent = state.contact_context.restarts[1-side].roster.as_ref().ok_or("Missing preparation opponent")?;
        let Some(lineup) = resolve_lineup(r, opponent, &state.contact_context.campaign_generator, strategies[club],None)? else {
            continue;
        };
        changed = true;
        let c = &mut state.contact_context;
        set_lineup(c.restarts[side].roster.as_mut().unwrap(),&lineup)?;
        c.restarts[side].ball_slot = -1;
        crate::field_match_reload::replace(
            c,
            &mut state.scene,
            side,
            crate::field_reload::ReloadRequest {
                time: 0.,
                remove_keeper: false,
                touch_formation: true,
            },
        )?;
    }
    if changed {
        let c = &mut state.contact_context;
        let next = c.restarts[0]
            .setup
            .as_ref()
            .ok_or("Missing kickoff metadata")?
            .initial_team;
        let reset = crate::arrangements::reset(&mut state.scene, c, next)?;
        state.scene.ball = reset.ball;
        state.scene.actor = reset.ball;
        c.restarts[next as usize].first_move = true;
        let mut occupied=BTreeSet::new();
        if state.scene.players.iter().any(|p|!occupied.insert((p.x,p.y))) {
            return Err("Candidate formation creates overlapping players at kickoff".into());
        }
    }
    Ok(state)
}
#[derive(Serialize)]
pub struct Matchup {
    pub strategies: [usize; 2],
    pub complete: bool,
    pub stop: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<crate::simulation_failure::Failure>,
    pub score: [f32; 2],
    #[serde(skip_serializing_if="Option::is_none")]
    pub cup_result:Option<crate::cup_match::Outcome>,
    pub metrics: [TeamMetrics; 2],
    pub utility: [f64; 2],
    pub elapsed_ms: u64,
    pub replays: usize,
}
#[derive(Serialize)]
pub struct Refinement {
    pub incumbents: Vec<[usize; 2]>,
    pub matchups: Vec<Matchup>,
    pub selected: [usize; 2],
    pub stop: String,
    pub best_responses_stable: bool,
    pub robust_selected: [Option<usize>; 2],
    pub pareto_front: [Vec<usize>; 2],
}
/// Objectives used to evaluate a response remain fixed while its policy varies;
/// otherwise a candidate could win by changing its own scoring weights.
pub fn refine(
    initial: &State,
    strategies: &[Vec<Strategy>; 2],
    objectives: [Objectives; 2],
    base: &Rules,
    rounds: usize,
    match_budget: usize,
) -> Result<Refinement> {
    if strategies.iter().any(|s| s.is_empty() || s.len() > 16)
        || !(1..=32).contains(&rounds)
        || !(1..=256).contains(&match_budget)
    {
        return Err("Invalid adversarial refinement limits".into());
    }
    for w in objectives {
        w.validate()?;
    }
    if base.opponent == simulation::Opponent::NativeAi && strategies[1].len() != 1 {
        return Err("Native-AI refinement fixes the non-human opponent; provide exactly one opponent controller".into());
    }
    if base.opponent == simulation::Opponent::NativeAi && (strategies[1][0].lineup.is_some() || !strategies[1][0].edits.is_empty() || strategies[1][0].talks.is_some() || strategies[1][0].management != Default::default()) {
        return Err("Native-AI refinement cannot optimize the opponent's lineup or management".into());
    }
    let mut matchups: Vec<Matchup> = vec![];
    let mut cache = BTreeMap::new();
    let mut incumbent = [0, 0];
    let mut history = vec![incumbent];
    let mut visited = BTreeSet::from([incumbent]);
    let mut stable = false;
    let mut stop = "Round limit";
    'round: for _ in 0..rounds {
        let before = incumbent;
        for side in 0..2 {
            if side == 1 && base.opponent == simulation::Opponent::NativeAi {
                continue;
            }
            let mut best = None;
            for candidate in 0..strategies[side].len() {
                let mut pair = incumbent;
                pair[side] = candidate;
                let index = if let Some(&index) = cache.get(&pair) {
                    index
                } else {
                    if matchups.len() >= match_budget {
                        stop = "Match budget";
                        break 'round;
                    }
                    let mut rules = base.clone();
                    for side in 0..2 {
                        rules.policies[side] = strategies[side][pair[side]].policy.clone();
                        rules.objectives[side] = strategies[side][pair[side]].objectives;
                        rules.management[side] = strategies[side][pair[side]].management;
                    }
                    if let Some(talks)=strategies[0][pair[0]].talks {rules.halftime_motivation=talks.halftime;}
                    let start = Instant::now();
                    let prepared = apply_lineups(
                        initial,
                        &[&strategies[0][pair[0]], &strategies[1][pair[1]]],
                    )?;
                    let mut r = simulation::run(&prepared, &rules)?;
                    crate::simulation_metrics::include_preparation_energy(&prepared,&mut r.metrics)?;
                    let utility = std::array::from_fn(|side| {
                        r.metrics[side].utility(
                            &objectives[side],
                            crate::cup_match::result_points(r.score,r.cup_result.as_ref(),side),
                        )
                    });
                    let index = matchups.len();
                    matchups.push(Matchup {
                        strategies: pair,
                        complete: r.complete,
                        stop: r.stop,
                        failure: r.failure,
                        score: r.score,
                        cup_result:r.cup_result,
                        metrics: r.metrics,
                        utility,
                        elapsed_ms: start.elapsed().as_millis() as u64,
                        replays: r.replays,
                    });
                    cache.insert(pair, index);
                    index
                };
                let result = &matchups[index];
                if result.complete && best.is_none_or(|(_, score)| result.utility[side] > score) {
                    best = Some((candidate, result.utility[side]));
                }
            }
            if let Some((candidate, _)) = best {
                incumbent[side] = candidate;
            } else {
                stop = "No completed best-response evaluation";
                break 'round;
            }
        }
        history.push(incumbent);
        if incumbent == before {
            stable = true;
            stop = "Stable best responses in supplied candidate sets";
            break;
        }
        if !visited.insert(incumbent) {
            stop = "Best-response cycle; retain competing candidates";
            break;
        }
    }
    // A cyclic best-response incumbent is not a robust recommendation. Rank
    // only strategies tested to completion against EVERY supplied opponent.
    let mut robust_selected = [None; 2];
    let mut pareto_front = [vec![], vec![]];
    for side in 0..2 {
        let mut covered: Vec<(usize, f64, [f64; 11])> = vec![];
        for strategy in 0..strategies[side].len() {
            let mut worst = f64::INFINITY;
            let mut benefits = [f64::INFINITY; 11];
            let mut complete = true;
            for opponent in 0..strategies[1 - side].len() {
                let mut pair = [0, 0];
                pair[side] = strategy;
                pair[1 - side] = opponent;
                let Some(m) = matchups.iter().find(|m| m.strategies == pair && m.complete) else {
                    complete = false;
                    break;
                };
                worst = worst.min(m.utility[side]);
                let b = m.metrics[side].benefits(crate::cup_match::result_points(m.score,m.cup_result.as_ref(),side));
                for i in 0..11 {
                    benefits[i] = benefits[i].min(b[i]);
                }
            }
            if complete {
                covered.push((strategy, worst, benefits));
            }
        }
        robust_selected[side] = covered
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .map(|p| p.0);
        pareto_front[side] = covered
            .iter()
            .filter(|a| {
                !covered
                    .iter()
                    .any(|b| crate::simulation_metrics::dominates(&b.2, &a.2))
            })
            .map(|p| p.0)
            .collect();
    }
    Ok(Refinement {
        incumbents: history,
        matchups,
        selected: incumbent,
        stop: stop.into(),
        best_responses_stable: stable,
        robust_selected,
        pareto_front,
    })
}
#[cfg(test)]
mod tests {
    #[test]
    fn adversarial_preparation_includes_the_kickoff_squad_debit() {
        for away in [false,true] {
            let initial=crate::simulation_metrics::unlocked_preparation_fixture(away);
            let human=Strategy{label:"Yell accounting".into(),policy:crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()},
                objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],talks:Some(Talks{kickoff:Some(crate::manager_motivation::Kind::Yell),halftime:None})};
            let opponent=Strategy{label:"Native AI".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],talks:None};
            let prepared=crate::simulation_search::deploy(&initial,&human).unwrap();let side=crate::simulation_search::human_side(&prepared).unwrap();
            let cost=prepared.manager_motivation.as_ref().unwrap().boundaries[0].effects[side].squad_energy_spent;
            let mut rules=Rules{max_decisions:1,..Default::default()};human.configure_rules(&mut rules);
            let raw=crate::simulation::run(&prepared,&rules).unwrap();
            let result=refine(&initial,&[vec![human],vec![opponent]],[Default::default();2],&rules,1,1).unwrap();
            assert_eq!(result.matchups[0].metrics[0].energy_spent,raw.metrics[0].energy_spent+cost);
        }
    }
    use super::*;
    #[test]
    fn stable_responses_reuse_pair_payoffs_and_preserve_input() {
        let mut state = crate::simulation::tests::fixture();
        let clock = state.contact_context.turn_state.as_mut().unwrap();
        clock.period = 2;
        clock.terminated = true;
        let before = serde_json::to_value(&state).unwrap();
        let strategy = Strategy {talks:None,
            label: "baseline".into(),
            policy: Options::default(),
            objectives: Objectives::default(),
            management: Default::default(), edits: vec![], lineup: None,
        };
        let strategies = [vec![strategy.clone(); 2], vec![strategy; 2]];
        let r = refine(
            &state,
            &strategies,
            [Objectives::default(); 2],
            &Rules {
                opponent: simulation::Opponent::DiagnosticPlanner,
                ..Default::default()
            },
            3,
            8,
        )
        .unwrap();
        assert!(r.best_responses_stable);
        assert_eq!(r.matchups.len(), 3);
        assert_eq!(r.selected, [0, 0]);
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
    }
    #[test]
    fn match_budget_does_not_claim_convergence() {
        let mut state = crate::simulation::tests::fixture();
        state
            .contact_context
            .turn_state
            .as_mut()
            .unwrap()
            .terminated = true;
        state.contact_context.turn_state.as_mut().unwrap().period = 2;
        let s = Strategy {talks:None,
            label: "baseline".into(),
            policy: Options::default(),
            objectives: Objectives::default(),
            management: Default::default(), edits: vec![], lineup: None,
        };
        let r = refine(
            &state,
            &[vec![s.clone(); 2], vec![s; 2]],
            [Objectives::default(); 2],
            &Rules {
                opponent: simulation::Opponent::DiagnosticPlanner,
                ..Default::default()
            },
            3,
            1,
        )
        .unwrap();
        assert!(!r.best_responses_stable);
        assert_eq!(r.stop, "Match budget");
    }
}
