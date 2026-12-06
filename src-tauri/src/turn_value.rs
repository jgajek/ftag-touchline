//! Utility in goal-equivalent units (one goal = 1,000). These are preferences,
//! not game rules or win probabilities. All player weights use the root squad.
use super::{scores, Node};
use crate::{discipline::Captured, roster::Value};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    #[default]
    Balanced,
    PositionalXp,
    PlayerDevelopment,
    Energy,
    Win,
}

#[derive(Clone, Default, Serialize)]
pub struct Breakdown {
    pub goals: f64,
    pub possession: f64,
    pub pressure: f64,
    pub motivation: f64,
    pub energy: f64,
    pub cards: f64,
    pub injuries: f64,
    pub restarts: f64,
    pub positional_xp: f64,
}
impl Breakdown {
    pub fn total(&self) -> f64 {
        self.goals
            + self.possession
            + self.pressure
            + self.motivation
            + self.energy
            + self.cards
            + self.injuries
            + self.restarts
            + self.positional_xp
    }
    pub fn add_scaled(&mut self, b: &Self, weight: f64) {
        self.goals += b.goals * weight;
        self.possession += b.possession * weight;
        self.pressure += b.pressure * weight;
        self.motivation += b.motivation * weight;
        self.energy += b.energy * weight;
        self.cards += b.cards * weight;
        self.injuries += b.injuries * weight;
        self.restarts += b.restarts * weight;
        self.positional_xp += b.positional_xp * weight;
    }
}
fn number(p: &Value, key: &str) -> f64 {
    p.member(key)
        .and_then(|v| v.number().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.) as f64
}
fn quality(p: &Value) -> f64 {
    let mut a = std::array::from_fn::<_, 4, _>(|i| p.attribute(i).unwrap_or(1.).max(1.) as f64);
    a.sort_by(|a, b| b.total_cmp(a));
    let skills = match p.member("skill") {
        Some(Value::Object(v) | Value::Table(v)) => v
            .iter()
            .map(|(_, s)| number(s, "level").max(0.))
            .sum::<f64>(),
        _ => 0.,
    };
    a[0] + 0.35 * a[1] + 8. * skills
}
fn importance(root: &Captured, team: usize, index: usize) -> f64 {
    let Some(r) = &root.restarts[team].roster else {
        return 1.;
    };
    let Some(player) = r.players.get(index) else {
        return 1.;
    };
    let q = quality(player);
    let mean = r
        .active
        .iter()
        .filter_map(|m| r.players.get(m.manage_id as usize))
        .map(quality)
        .collect::<Vec<_>>();
    let mean = if mean.is_empty() {
        q
    } else {
        mean.iter().sum::<f64>() / mean.len() as f64
    };
    let role = player.basic_class().ok();
    let cover = r
        .players
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            *i != index
                && !r.active.iter().any(|m| m.manage_id as usize == *i)
                && p.basic_class().ok() == role
                && !p.member("trauma").is_some_and(Value::truthy)
                && crate::roster::card_status(p, r.match_id.as_deref().unwrap_or(""))
                    .is_ok_and(|s| !s.banned)
        })
        .map(|(_, p)| quality(p))
        .fold(0., f64::max);
    (q / mean.max(1.)).sqrt().clamp(0.65, 2.) * (1. + 0.5 * (1. - cover / q).clamp(0., 1.))
}
// The root squad is fixed throughout one leaf valuation. Parse each player's
// quality and bench eligibility once, instead of rescanning and reparsing the
// entire squad for every player's injury, card and energy contribution.
fn importance_weights(root:&Captured,team:usize)->Vec<f64> {
    let Some(r)=&root.restarts[team].roster else{return vec![];};
    let qualities=r.players.iter().map(quality).collect::<Vec<_>>();
    let active=r.active.iter().filter_map(|m|qualities.get(m.manage_id as usize)).copied().collect::<Vec<_>>();
    let mean=(!active.is_empty()).then(||active.iter().sum::<f64>()/active.len() as f64);
    let roles=r.players.iter().map(|p|p.basic_class().ok()).collect::<Vec<_>>();
    let cover=r.players.iter().enumerate().filter(|(i,p)|
        !r.active.iter().any(|m|m.manage_id as usize==*i)
        && !p.member("trauma").is_some_and(Value::truthy)
        && crate::roster::card_status(p,r.match_id.as_deref().unwrap_or("")).is_ok_and(|s|!s.banned))
        .map(|(i,_)|i).collect::<Vec<_>>();
    qualities.iter().enumerate().map(|(i,&q)| {
        let best=cover.iter().copied().filter(|&j|j!=i && roles[j]==roles[i])
            .map(|j|qualities[j]).fold(0.,f64::max);
        (q/mean.unwrap_or(q).max(1.)).sqrt().clamp(0.65,2.)*(1.+0.5*(1.-best/q).clamp(0.,1.))
    }).collect()
}
fn energy_utility(e: f64) -> f64 {
    // Fatigue below 50 directly reduces attributes. Preserve reserves above it,
    // too, rather than treating a 100 -> 51 drop as virtually free.
    let e = e.clamp(0., 100.);
    0.8 * e + 2.2 * e.min(50.)
}
fn card_cost(card: u8) -> f64 {
    match card {
        2 => 700.,
        1 => 70.,
        _ => 0.,
    }
}
fn injury_cost(injured: bool, days: f64, own: bool) -> f64 {
    if !injured {
        return 0.;
    }
    // The opponent's long-term campaign loss is less useful to us than ours
    // is costly. Its immediate match absence still counts equally.
    45. + days.max(0.) * if own { 12. } else { 3. }
        + if own && days>=14. {1800.}else{0.}
}
fn runtime(c: &Captured, team: usize, index: usize) -> Option<&crate::discipline::Player> {
    // Field slots are reassigned on reload. Historical identities can share
    // their old field ID with a different active player; never borrow that state.
    c.restarts[team]
        .roster
        .as_ref()?
        .active
        .iter()
        .find(|m| m.manage_id as usize == index)
        .and_then(|m| c.players.get(&m.field_id))
}
fn card_state(c: &Captured, team: usize, index: usize) -> u8 {
    let Some(r) = c.restarts[team].roster.as_ref() else {
        return 0;
    };
    let campaign = r
        .players
        .get(index)
        .and_then(|p| crate::roster::card_status(p, r.match_id.as_deref().unwrap_or("")).ok())
        .map_or(0, |s| {
            if s.red != 0. {
                2
            } else if s.current_yellow && s.yellow != 0. {
                1
            } else {
                0
            }
        });
    let identity = r
        .active
        .iter()
        .chain(&r.changed)
        .chain(&r.disabled)
        .filter(|m| m.manage_id as usize == index)
        .map(|m| m.card)
        .max()
        .unwrap_or(0);
    campaign
        .max(identity)
        .max(runtime(c, team, index).map_or(0, |p| p.card))
}
pub(super) fn new_red_card(c: &Captured, root: &Captured, human: u8) -> bool {
    let team = human as usize;
    if c.game.teams[team].red_cards > root.game.teams[team].red_cards {
        return true;
    }
    root.restarts[team].roster.as_ref().is_some_and(|r| {
        (0..r.players.len()).any(|i| card_state(c, team, i) == 2 && card_state(root, team, i) != 2)
    })
}
pub(super) fn new_injury(c:&Captured,root:&Captured,human:u8)->bool {
    let side=human as usize;
    let (Some(before),Some(after))=(&root.restarts[side].roster,&c.restarts[side].roster) else {return false;};
    before.players.iter().enumerate().any(|(index,old)| {
        let Some(new)=after.players.get(index) else {return false;};
        let old_rt=runtime(root,side,index);let new_rt=runtime(c,side,index);
        let injured=|p:&Value,rt:Option<&crate::discipline::Player>|p.member("trauma").is_some_and(Value::truthy)
            ||rt.is_some_and(|p|p.injured);
        let days=|p:&Value,rt:Option<&crate::discipline::Player>|number(p,"trauma_recover")
            .max(rt.map_or(0.,|p|p.recovery_days as f64));
        injured(new,new_rt) && (!injured(old,old_rt) || days(new,new_rt)>days(old,old_rt))
    })
}
/// Added own-team injury cost, keeping campaign identity through substitutions.
pub(crate) fn human_injury_cost(before:&Captured,after:&Captured,human:u8)->f64{
    let side=human as usize;
    let (Some(a),Some(b))=(&before.restarts[side].roster,&after.restarts[side].roster)else{return 0.;};
    let weights=importance_weights(before,side);
    let cost=|c:&Captured,p:&Value,index:usize|{
        let rt=runtime(c,side,index);
        injury_cost(p.member("trauma").is_some_and(Value::truthy)||rt.is_some_and(|r|r.injured),
            number(p,"trauma_recover").max(rt.map_or(0.,|r|r.recovery_days as f64)),true)
    };
    a.players.iter().enumerate().filter_map(|(i,p)|b.players.get(i).map(|n|
        weights[i]*(cost(after,n,i)-cost(before,p,i)).max(0.))).sum()
}
fn energy(c: &Captured, team: usize, index: usize, p: &Value) -> f64 {
    if let Some(r)=&c.restarts[team].roster {
        if let Some(man)=r.active.iter().find(|m|m.manage_id as usize==index) {
            return c.players.get(&man.field_id).map_or(man.energy as f64,|p|p.energy as f64);
        }
        // A healthy outgoing field record is history. Native manager saves
        // persist its energy before removal; later campaign recovery/drains
        // must be valued rather than masked by that snapshot. Retain the
        // injury fatigue floor: injury can reset campaign energy independently.
        if let Some(man)=r.changed.iter().chain(&r.disabled).find(|m|m.manage_id as usize==index).filter(|m|m.injured) {
            return man.energy as f64;
        }
    }
    number(p,"energy")
}
// Native save_team transfers action XP into campaign class_exp2 and clears the
// field counter, including when a goal/restart reloads the squads. Count both
// stores. An active cohort supersedes historical copies of that same player;
// otherwise duplicate changed/disabled records contribute their maximum once.
fn xp(c: &Captured, side: usize) -> std::collections::BTreeMap<u32, Vec<f64>> {
    let mut totals = std::collections::BTreeMap::<u32, Vec<f64>>::new();
    if let Some(r) = &c.restarts[side].roster {
        let mut pending = std::collections::BTreeMap::<u32, Vec<f64>>::new();
        let active:std::collections::BTreeSet<_>=r.active.iter().map(|m|m.manage_id).collect();
        for m in r.active.iter().chain(r.changed.iter().chain(&r.disabled).filter(|m|!active.contains(&m.manage_id))) {
            let entry = pending.entry(m.manage_id).or_default();
            entry.resize(entry.len().max(m.class_exp.len()), 0.);
            for (i, &v) in m.class_exp.iter().enumerate() {
                if v.is_finite() { entry[i] = entry[i].max(v as f64); }
            }
        }
        for (id,p) in r.players.iter().enumerate() {
            if let Some(Value::Vector(saved))=p.member("class_exp2") {
                totals.insert(id as u32,saved.iter().map(|v|if v.is_finite(){(*v as f64).max(0.)}else{0.}).collect());
            }
        }
        for (id,values) in pending {
            let entry=totals.entry(id).or_default();entry.resize(entry.len().max(values.len()),0.);
            for (total,value) in entry.iter_mut().zip(values) {*total+=value;}
        }
    }
    totals
}
pub(super) fn positional_xp_gain(c: &Captured, root: &Captured, human: u8) -> f64 {
    xp_gain(c,root,human,None)
}
/// Preference weights, not native XP multipliers. Campaign facts stay fixed
/// while comparing moves; changing a lineup cannot manufacture development.
pub(crate) fn development_weight(p:&Value, busiest:f64)->f64 {
    let age=number(p,"age");
    let youth=if (16. ..=21.).contains(&age) {2.} else if (22. ..=25.).contains(&age) {1.} else {0.};
    let matches=appearances(p);
    let underused=if busiest>0. {(1.-matches/busiest).clamp(0.,1.)}else{0.};
    let untrained=if p.member("class_star").is_some() && number(p,"class_star")<2. {0.5}else{0.};
    let loan=if is_loan(p) {2.}else{0.};
    1.+youth+underused+untrained+loan
}
pub(crate) fn is_loan(p:&Value)->bool {
    p.member("advisor_loan").is_some_and(Value::truthy)
        || p.member("loan").is_some_and(|v|!matches!(v,Value::Null))
}
fn appearances(p:&Value)->f64 {
    match p.member("stat").and_then(|s|s.member("match")) {
        Some(Value::Vector(v))=>v.first().copied().filter(|v|v.is_finite()).unwrap_or(0.).max(0.) as f64,
        Some(v)=>number(v,"counter").max(0.),None=>0.,
    }
}
pub(crate) fn development_weights(root:&Captured,side:usize)->Vec<f64> {
    let Some(r)=&root.restarts[side].roster else{return vec![]};
    let busiest=r.players.iter().map(appearances).fold(0.,f64::max);
    r.players.iter().map(|p|development_weight(p,busiest)).collect()
}
pub(crate) fn development_xp_gain(c:&Captured,root:&Captured,human:u8,weights:&[f64])->f64 {
    xp_gain(c,root,human,Some(weights))
}
fn xp_gain(c:&Captured,root:&Captured,human:u8,weights:Option<&[f64]>)->f64 {
    let before = xp(root, human as usize);
    xp(c, human as usize)
        .into_iter()
        .map(|(id, values)| {
            values
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    (v - before
                        .get(&id)
                        .and_then(|v| v.get(i))
                        .copied()
                        .unwrap_or(0.))
                    .max(0.)
                })
                .sum::<f64>() * weights.map_or(1.,|w|w.get(id as usize).copied().unwrap_or(1.))
        })
        .sum()
}
fn counter(c: &Captured, side: usize, key: &str) -> f64 {
    c.restarts[side].field_counters.as_ref().map_or(0.,|v|number(v,key))
}
fn gain(c: &Captured, root: &Captured, side: usize, key: &str) -> f64 {
    (counter(c,side,key)-counter(root,side,key)).max(0.)
}
pub(super) fn saved_shot_delta(c: &Captured, root: &Captured) -> [u32;2] {
    std::array::from_fn(|side| {
        let goals=(scores(c)[side]-scores(root)[side]).max(0.) as f64;
        // Per-action matching avoids mistaking a later goalkeeper tackle for
        // a save of an earlier missed shot. Goals have their own utility.
        (gain(c,root,side,"kick_count")-goals).max(0.)
            .min(gain(c,root,1-side,"save_count")) as u32
    })
}
fn pressure(n: &Node, root: &Captured, human: usize) -> f64 {
    let saved_shots=|side:usize|n.steps.iter().map(|s|s.saved_shots[side] as f64).sum::<f64>();
    100.*(saved_shots(human)-saved_shots(1-human))
        + 30.*(gain(&n.context,root,human,"corner_count")-gain(&n.context,root,1-human,"corner_count"))
        + 12.*(gain(&n.context,root,1-human,"violation_count")-gain(&n.context,root,human,"violation_count"))
}
fn motivation_asset(c: &Captured, root: &Captured, side: usize) -> f64 {
    if c.turn_state.as_ref().is_some_and(|t|t.terminated && t.period>=2) {return 0.;}
    let Some(roster)=&c.restarts[side].roster else {return 0.};
    roster.active.iter().filter_map(|m| {
        let n=c.players.get(&m.field_id)?;
        if n.injured || n.card==2 {return None;}
        let meter=n.sporting_anger.as_ref().map_or(0.,|s|s.progress.clamp(0.,100.) as f64)*0.45;
        let patch=n.native_patches.as_ref().and_then(|ps|ps.iter().find(|p|p.id=="luck" && p.action_age.is_none_or(|a|a>=0)));
        let active=if let Some(patch)=patch {
            // Native role fw also covers CF/LF/RF; only class fw receives
            // the longer basic/universal forward Motivation duration.
            let native_class=m.runtime.as_ref().and_then(|r|r.values.member("class")).and_then(Value::text);
            let class=if native_class==Some("fw") {"FW"}else{""};
            let duration=crate::sporting_anger::duration(class,n.sporting_anger.as_ref().map_or(0,|s|s.duration_bonus)).max(1) as f64;
            let remaining=patch.action_age.map_or(duration,|age|(age+1).max(0) as f64);
            40.+60.*(remaining/(duration+1.)).clamp(0.,1.)
        } else if n.luck_bonus>0 {100.}else{0.};
        Some((active+meter*(1.-active/100.).clamp(0.,1.))*importance(root,side,m.manage_id as usize))
    }).sum::<f64>().min(300.)
}
pub(super) fn breakdown(n: &Node, root: &Captured, human: u8) -> Breakdown {
    breakdown_for(n, root, human, Priority::Balanced)
}
pub(super) fn breakdown_for(n: &Node, root: &Captured, human: u8, priority: Priority) -> Breakdown {
    breakdown_inner(n, root, human, priority, true)
}
/// The whole-match scorer reads neither pressure nor Motivation. Avoid their
/// squad scans for each beam leaf; published Line valuations still use the
/// complete breakdown above. This does not add/remove a scoring preference.
pub(super) fn simulation_breakdown(n: &Node, root: &Captured, human: u8, priority: Priority) -> Breakdown {
    breakdown_inner(n, root, human, priority, false)
}
fn breakdown_inner(n: &Node, root: &Captured, human: u8, priority: Priority, include_assets: bool) -> Breakdown {
    let mut v = Breakdown::default();
    let a = scores(&n.context);
    let b = scores(root);
    let h = human as usize;
    v.goals = ((a[h] - b[h]) - (a[1 - h] - b[1 - h])) as f64 * 1000.;
    if let Some(p) = n.scene.players.iter().find(|p| Some(p.id) == n.owner) {
        let forward = if p.team == 0 { p.x } else { 11 - p.x };
        let territory=match forward {
            0..=4=>10.+3.*forward as f64,
            5..=7=>30.+12.*(forward-4) as f64,
            _=>95.+15.*(forward-8) as f64,
        };
        v.possession = if p.team == human { 1. } else { -1. }
            * (territory-2.*(p.y-3).abs() as f64).max(0.);
    }
    // Use campaign identity, not transient field IDs: injured/sent-off players
    // can disappear during a native cohort reload and substitutes get new IDs.
    for team in 0..2 {
        let (Some(before), Some(after)) = (
            &root.restarts[team].roster,
            &n.context.restarts[team].roster,
        ) else {
            continue;
        };
        let own = team == h;
        let sign = if own { 1. } else { -1. };
        let weights=importance_weights(root,team);
        for (index, old) in before.players.iter().enumerate() {
            let Some(new) = after.players.get(index) else {
                continue;
            };
            let weight = weights[index];
            let old_rt = runtime(root, team, index);
            let new_rt = runtime(&n.context, team, index);
            let injured = |p: &Value, rt: Option<&crate::discipline::Player>| {
                p.member("trauma").is_some_and(Value::truthy) || rt.is_some_and(|p| p.injured)
            };
            let days = |p: &Value, rt: Option<&crate::discipline::Player>| {
                number(p, "trauma_recover").max(rt.map_or(0., |p| p.recovery_days as f64))
            };
            let old_injured = injured(old, old_rt);
            let new_injured = injured(new, new_rt);
            // Only the added absence is charged; never reward a temporary
            // reload that clears a flag or deduct the existing injury twice.
            let added = (injury_cost(new_injured, days(new, new_rt), own)
                - injury_cost(old_injured, days(old, old_rt), own))
            .max(0.);
            v.injuries -= sign * weight * added;
            let old_card = card_state(root, team, index);
            let new_card = card_state(&n.context, team, index);
            v.cards -= sign * weight * (card_cost(new_card) - card_cost(old_card)).max(0.);
            // Bench energy participates only if the player was on the field
            // at either endpoint. Substituting cannot erase spent energy.
            if (old_rt.is_some() || new_rt.is_some()) && (priority != Priority::Energy || own) {
                let e0 = energy(root, team, index, old);
                let e1 = energy(&n.context, team, index, new);
                // Injury cannot erase spent energy or turn the campaign-only
                // energy reset into a recovery reward.
                let delta = energy_utility(e1) - energy_utility(e0);
                let delta = if new_injured || new_card == 2 {
                    delta.min(0.)
                } else {
                    delta
                };
                v.energy += sign * weight * delta;
            }
        }
    }
    v.restarts = super::restart_value(n, human);
    if include_assets {
        v.pressure = pressure(n,root,h);
        v.motivation = (motivation_asset(&n.context,root,h)-motivation_asset(root,root,h))
            -(motivation_asset(&n.context,root,1-h)-motivation_asset(root,root,1-h));
    }
    let xp_weight = match priority {
        Priority::Balanced => 2.,
        Priority::PlayerDevelopment => {
            // Retain meaningful match and health costs, unlike pure XP farming.
            v.goals *= 0.75;
            v.energy *= 1.5;
            35.
        }
        Priority::PositionalXp => {
            v.goals *= 0.25;
            v.possession *= 0.5;
            v.restarts *= 0.5;
            v.pressure *= 0.5;
            v.motivation *= 0.5;
            100.
        }
        Priority::Energy => {
            v.goals *= 0.25;
            v.possession *= 0.5;
            v.restarts *= 0.5;
            v.pressure *= 0.5;
            v.motivation *= 0.5;
            v.energy *= 12.;
            2.
        }
        Priority::Win => {
            v.energy = 0.;
            v.cards = 0.;
            0.
        }
    };
    v.positional_xp = if priority==Priority::PlayerDevelopment {
        let weights=development_weights(root,human as usize);
        let active_value=|c:&Captured|c.restarts[h].roster.as_ref().map_or(0.,|r|r.active.iter()
            .filter(|m|!m.injured && m.card!=2).map(|m|weights.get(m.manage_id as usize).copied().unwrap_or(1.)).sum::<f64>());
        let ended=n.context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period>=2);
        // A small prospective playing-time asset makes a useful youth change
        // visible before the substitute has touched the ball. Swaps/repeated
        // moves cannot add it; full time has no remaining opportunity value.
        let opportunity=if ended {0.}else{(active_value(&n.context)-active_value(root))*15.};
        development_xp_gain(&n.context,root,human,&weights)*xp_weight+opportunity
    }else{positional_xp_gain(&n.context, root, human) * xp_weight};
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn development_rewards_youth_and_underused_players_for_the_same_native_xp() {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut root=state.contact_context;
        let roster=root.restarts[0].roster.as_mut().unwrap();
        for p in &mut roster.players {
            p.put("age",Value::Number(30.)).unwrap();p.put("class_star",Value::Number(3.)).unwrap();
            if let Value::Object(fields)|Value::Table(fields)=p {
                fields.retain(|(k,_)|k!="stat"&&k!="class_exp2");
                fields.push(("stat".into(),Value::Table(vec![("match".into(),Value::Vector(vec![20.]))])));
                fields.push(("class_exp2".into(),Value::Vector(vec![0.;13])));
            }
        }
        for m in &mut roster.active {m.class_exp=vec![0.;13];}
        let youth=roster.active[1].manage_id as usize;let senior=roster.active[2].manage_id as usize;
        roster.players[youth].put("age",Value::Number(18.)).unwrap();
        let mut stats=roster.players[youth].member("stat").unwrap().clone();stats.put("match",Value::Vector(vec![0.])).unwrap();roster.players[youth].put("stat",stats).unwrap();
        let weights=development_weights(&root,0);assert_eq!(weights[youth],4.);assert_eq!(weights[senior],1.);
        let before=serde_json::to_vec(&root).unwrap();
        let mut young=root.clone();young.restarts[0].roster.as_mut().unwrap().active[1].class_exp[0]+=3.;
        let mut old=root.clone();old.restarts[0].roster.as_mut().unwrap().active[2].class_exp[0]+=3.;
        assert_eq!(positional_xp_gain(&young,&root,0),positional_xp_gain(&old,&root,0));
        assert_eq!(development_xp_gain(&young,&root,0,&weights),12.);
        assert_eq!(development_xp_gain(&old,&root,0,&weights),3.);
        assert_eq!(serde_json::to_vec(&root).unwrap(),before);
        let p=&mut root.restarts[0].roster.as_mut().unwrap().players[senior];
        p.put("advisor_loan",Value::Number(1.)).unwrap();
        assert_eq!(development_weights(&root,0)[senior],3.,"loan XP carries an additional development preference");
    }
    #[test]
    fn shared_squad_weights_match_individual_scans_bit_for_bit() {
        for raw in [include_str!("../../tests/fixtures/specialist-kickoff.json"),
            include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),
            include_str!("../../tests/fixtures/crossing-ready-away-kickoff.json")] {
            let state:crate::simulation::State=serde_json::from_str(raw).unwrap();
            for empty_active in [false,true] {
                let mut root=state.contact_context.clone();
                if empty_active {for side in 0..2 {root.restarts[side].roster.as_mut().unwrap().active.clear();}}
                let original=serde_json::to_vec(&root).unwrap();
                for side in 0..2 {
                    let weights=importance_weights(&root,side);
                    assert_eq!(weights.len(),root.restarts[side].roster.as_ref().unwrap().players.len());
                    for (index,weight) in weights.into_iter().enumerate() {
                        assert_eq!(weight.to_bits(),importance(&root,side,index).to_bits(),"side {side}, player {index}, empty={empty_active}");
                    }
                }
                assert_eq!(serde_json::to_vec(&root).unwrap(),original);
            }
        }
    }
    #[test]
    fn simulation_breakdown_preserves_scored_terms_and_keeps_published_assets() {
        let (mut n, mut root) = fixture();
        for c in [&mut root, &mut n.context] {
            counters(c,0,0.,0.);counters(c,1,0.,0.);
            for p in c.players.values_mut(){p.luck_bonus=0;p.native_patches=Some(vec![]);}
            meter(c,1,0.);meter(c,101,0.);
        }
        n.context.restarts[0].field_counters.as_mut().unwrap().put("corner_count",Value::Number(1.)).unwrap();
        meter(&mut n.context,1,70.);motivated(&mut n.context,1,6);
        let original=serde_json::to_vec(&(&n.scene,&n.context,&n.snapshot,&root)).unwrap();
        for human in 0..=1 {for priority in [Priority::Balanced,Priority::Win,Priority::PositionalXp,Priority::Energy] {
            let full=breakdown_for(&n,&root,human,priority);
            assert_ne!(full.pressure,0.);assert_ne!(full.motivation,0.);
            let mut expected=full.clone();expected.pressure=0.;expected.motivation=0.;
            let scoring=simulation_breakdown(&n,&root,human,priority);
            assert_eq!(serde_json::to_vec(&scoring).unwrap(),serde_json::to_vec(&expected).unwrap());
        }}
        assert_eq!(serde_json::to_vec(&(&n.scene,&n.context,&n.snapshot,&root)).unwrap(),original);
    }
    #[test]
    fn starting_card_baseline_excludes_historical_yellows_from_advisor_card_state() {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut c=state.contact_context;
        let id=c.restarts[0].roster.as_ref().unwrap().active.iter().find(|p|p.card==0).unwrap().manage_id as usize;
        let card=|n|Value::Object(vec![("card1".into(),Value::Vector(vec![n;4]))]);
        {
            let r=c.restarts[0].roster.as_mut().unwrap();r.match_id=Some("amateur".into());
            r.players[id].put("card",card(2.)).unwrap();r.players[id].delete("card_backup").unwrap();
        }
        assert_eq!(card_state(&c,0,id),1);
        crate::startup_backup::install_card_backups(c.restarts[0].roster.as_mut().unwrap()).unwrap();
        assert_eq!(card_state(&c,0,id),0);
        c.restarts[0].roster.as_mut().unwrap().players[id].put("card",card(3.)).unwrap();
        assert_eq!(card_state(&c,0,id),1);
    }
    fn fixture() -> (Node, Captured) {
        let (scene, context, snapshot) = crate::turn_search::tests::fixture();
        let root = context.clone();
        (
            Node {
                scene,
                context,
                snapshot,
                owner: Some(101),
                steps: vec![],
                score: 0.,
                stop: None,
                complete: false,
            },
            root,
        )
    }
    fn injure(n: &mut Node, days: f32) {
        let p = n.context.players.get_mut(&1).unwrap();
        p.injured = true;
        p.recovery_days = days;
    }
    fn counters(c: &mut Captured, side:usize, shots:f64, saves:f64) {
        c.restarts[side].field_counters=Some(Value::Object(vec![
            ("kick_count".into(),Value::Number(shots)),("save_count".into(),Value::Number(saves))]));
    }
    #[test]
    fn shot_credit_requires_a_save_and_shot_in_the_same_action() {
        let (_,mut root)=fixture();counters(&mut root,0,0.,0.);counters(&mut root,1,0.,0.);
        let mut missed=root.clone();counters(&mut missed,0,1.,0.);
        assert_eq!(saved_shot_delta(&missed,&root),[0,0]);
        let mut later_tackle=missed.clone();counters(&mut later_tackle,1,0.,1.);
        assert_eq!(saved_shot_delta(&later_tackle,&missed),[0,0]);
        let mut saved=root.clone();counters(&mut saved,0,1.,0.);counters(&mut saved,1,0.,1.);
        assert_eq!(saved_shot_delta(&saved,&root),[1,0]);
        saved.restarts[0].roster.as_mut().unwrap().score+=1.;
        assert_eq!(saved_shot_delta(&saved,&root),[0,0],"goals already earn goal utility");
    }
    fn restart(n:&mut Node,kind:&str,team:u8,ball:[i32;2]) {
        for r in &mut n.context.restarts {r.phase=None;r.corner=false;r.free_kick=false;r.throw_in=false;}
        n.owner=None;
        n.context.restarts[team as usize].phase=Some(crate::arrangements::Phase {
            kind:kind.into(),kick_team:team,active_team:team,move_count:0,throw_range:None,
            ball,wall_position:None,penalty:None,victim_link_id:None});
    }
    #[test]
    fn attacking_restarts_outweigh_own_end_training_and_opponent_restarts_are_costly() {
        let (mut back,root)=fixture();back.owner=Some(1);
        let p=back.scene.players.iter_mut().find(|p|p.id==1).unwrap();p.x=1;p.y=3;
        let initial=back.context.restarts[0].roster.as_ref().unwrap().active[0].class_exp.clone();
        let m=&mut back.context.restarts[0].roster.as_mut().unwrap().active[0];
        m.class_exp=initial.clone();if m.class_exp.is_empty(){m.class_exp.push(0.);}m.class_exp[0]+=27.;
        let circulation=breakdown(&back,&root,0).total();
        let mut attack=back.clone();attack.context=root.clone();restart(&mut attack,"corner",0,[11,0]);
        assert!(breakdown(&attack,&root,0).total()>circulation);
        restart(&mut attack,"free_kick",0,[9,3]);let forward=breakdown(&attack,&root,0);
        assert!(forward.total()>circulation);
        restart(&mut attack,"free_kick",0,[2,3]);
        assert!(breakdown(&attack,&root,0).restarts<forward.restarts);
        restart(&mut attack,"free_kick",1,[2,3]);
        assert!(breakdown(&attack,&root,0).restarts<0.);
        attack.context=back.context.clone();attack.owner=Some(1);
        attack.scene.players.iter_mut().find(|p|p.id==1).unwrap().x=9;
        assert!(breakdown(&attack,&root,0).possession>breakdown(&back,&root,0).possession+70.);
    }
    fn meter(c:&mut Captured,id:u32,progress:f32) {
        c.players.get_mut(&id).unwrap().sporting_anger=Some(crate::sporting_anger::State {
            progress,factor:1.,rate:100.,duration_bonus:0,energy_loss:0.});
    }
    fn motivated(c:&mut Captured,id:u32,age:i32) {
        let n=c.players.get_mut(&id).unwrap();n.luck_bonus=1;
        n.native_patches=Some(vec![crate::match_attributes::Patch {
            id:"luck".into(),action_age:Some(age),luck_delta:1,..Default::default()}]);
    }
    #[test]
    fn motivation_rewards_our_build_up_and_activation_and_penalizes_the_opponent() {
        let (mut n,mut root)=fixture();
        for c in [&mut root,&mut n.context] {meter(c,1,0.);meter(c,101,0.);for p in c.players.values_mut(){p.luck_bonus=0;p.native_patches=Some(vec![]);}}
        meter(&mut n.context,1,50.);let ours=breakdown(&n,&root,0).motivation;assert!(ours>0.);
        meter(&mut n.context,1,0.);meter(&mut n.context,101,50.);assert!(breakdown(&n,&root,0).motivation<0.);
        meter(&mut n.context,101,0.);meter(&mut root,1,99.);motivated(&mut n.context,1,6);
        assert!(breakdown(&n,&root,0).motivation>0.,"activation must outweigh resetting the meter");
        let full=motivation_asset(&n.context,&root,0);motivated(&mut n.context,1,1);
        assert!(motivation_asset(&n.context,&root,0)<full);
        n.context.players.get_mut(&1).unwrap().injured=true;
        assert_eq!(motivation_asset(&n.context,&root,0),0.);
        n.context.players.get_mut(&1).unwrap().injured=false;
        assert!(motivation_asset(&n.context,&root,0)>0.);
        n.context.turn_state=crate::native_ai_forecast::tests::projected().contact_context.turn_state;
        let clock=n.context.turn_state.as_mut().unwrap();clock.period=2;clock.terminated=true;
        assert_eq!(motivation_asset(&n.context,&root,0),0.,"no future Motivation utility after full-time");
    }
    #[test]
    fn two_week_own_injury_is_worse_than_conceding_in_every_priority(){
        for priority in [Priority::Balanced,Priority::Win,Priority::Energy,Priority::PositionalXp,Priority::PlayerDevelopment]{
            let (mut injured,root)=fixture();injure(&mut injured,14.);
            let mut conceded=injured.clone();conceded.context=root.clone();
            conceded.context.restarts[1].roster.as_mut().unwrap().score+=1.;
            let cost=breakdown_for(&injured,&root,0,priority);
            assert!(cost.injuries < -1000.);
            assert!(cost.total()<breakdown_for(&conceded,&root,0,priority).total());
            assert!((human_injury_cost(&root,&injured.context,0)+cost.injuries).abs()<1e-8);
            assert_eq!(human_injury_cost(&injured.context,&injured.context,0),0.);
        }
    }
    #[test]
    fn long_absence_can_outweigh_a_goal_but_two_days_do_not() {
        let (mut n, root) = fixture();
        injure(&mut n, 2.);
        let short = breakdown(&n, &root, 0);
        injure(&mut n, 120.);
        n.context.restarts[0].roster.as_mut().unwrap().score += 1.;
        let long = breakdown(&n, &root, 0);
        assert!(short.injuries < 0. && short.injuries > -200.);
        assert!(long.injuries < -1000.);
        assert!(long.total() < short.total());
    }
    #[test]
    fn existing_absence_is_not_charged_again_only_its_extension() {
        let (mut n, _) = fixture();
        injure(&mut n, 30.);
        let root = n.context.clone();
        assert_eq!(breakdown(&n, &root, 0).injuries, 0.);
        injure(&mut n, 32.);
        let extended = breakdown(&n, &root, 0).injuries;
        assert!((extended + 24. * importance(&root, 0, 0)).abs() < 1e-8);
        injure(&mut n, 20.);
        assert_eq!(breakdown(&n, &root, 0).injuries, 0.);
    }
    #[cfg(feature="native-reply-risk")]
    #[test]
    fn native_review_injury_trigger_tracks_own_identity_and_only_added_absence() {
        let (mut n,root)=fixture();
        assert!(!new_injury(&n.context,&root,0));
        injure(&mut n,30.);
        assert!(new_injury(&n.context,&root,0));
        assert!(!new_injury(&n.context,&root,1),"opponent injury is not our hazard");
        let existing=n.context.clone();
        assert!(!new_injury(&n.context,&existing,0));
        injure(&mut n,31.);assert!(new_injury(&n.context,&existing,0));
        injure(&mut n,20.);assert!(!new_injury(&n.context,&existing,0));
        // Native cohort reload removes the field player; saved campaign injury
        // must still trigger by the stable manage index.
        let roster=n.context.restarts[0].roster.as_mut().unwrap();
        let id=roster.active.iter().find(|m|m.field_id==1).unwrap().manage_id as usize;
        roster.players[id].put("trauma",Value::Number(1.)).unwrap();
        roster.players[id].put("trauma_recover",Value::Number(40.)).unwrap();
        roster.active.retain(|m|m.field_id!=1);n.context.players.remove(&1);
        assert!(new_injury(&n.context,&existing,0));
    }
    #[test]
    fn cohort_removal_does_not_erase_an_injury() {
        let (mut n, root) = fixture();
        injure(&mut n, 120.);
        let cost = breakdown(&n, &root, 0).injuries;
        let roster = n.context.restarts[0].roster.as_mut().unwrap();
        roster.players[0].put("trauma", Value::Number(1.)).unwrap();
        roster.players[0]
            .put("trauma_recover", Value::Number(120.))
            .unwrap();
        roster.disabled.push(roster.active.remove(0));
        n.context.players.remove(&1);
        n.scene.players.retain(|p| p.id != 1);
        assert_eq!(breakdown(&n, &root, 0).injuries, cost);
    }
    #[test]
    fn recycled_field_ids_cannot_erase_a_disabled_players_red_card() {
        let (mut n, root) = fixture();
        let r = n.context.restarts[0].roster.as_mut().unwrap();
        let mut removed = r.active.remove(0);
        removed.card = 2;
        let mut replacement = removed.clone();
        replacement.manage_id = r.players.len() as u32;
        replacement.card = 0;
        r.players.push(r.players[0].clone());
        r.disabled.push(removed);
        r.active.push(replacement);
        n.context.players.get_mut(&1).unwrap().card = 0;
        assert!(new_red_card(&n.context, &root, 0));
        assert!(breakdown(&n, &root, 0).cards <= -700.);
        assert!(!new_red_card(&root, &root, 0));
    }
    #[test]
    fn fatigue_below_fifty_is_more_expensive_and_red_cards_matter() {
        let (mut n, mut root) = fixture();
        root.players.get_mut(&1).unwrap().energy = 100.;
        n.context.players.get_mut(&1).unwrap().energy = 90.;
        let high = breakdown(&n, &root, 0).energy;
        root.players.get_mut(&1).unwrap().energy = 50.;
        n.context.players.get_mut(&1).unwrap().energy = 40.;
        let low = breakdown(&n, &root, 0).energy;
        assert!(high < -1. && low < high * 3.);
        n.context.players.get_mut(&1).unwrap().card = 2;
        assert!(breakdown(&n, &root, 0).cards <= -700.);
        root.players.get_mut(&1).unwrap().card = 2;
        assert_eq!(breakdown(&n, &root, 0).cards, 0.);
    }
    #[test]
    fn quality_and_same_role_cover_scale_loss() {
        let (mut n, mut root) = fixture();
        let r = root.restarts[0].roster.as_mut().unwrap();
        r.players[0]
            .put("param", Value::Vector(vec![100., 40., 1., 1.]))
            .unwrap();
        r.players[0].put("class", Value::Number(3.)).unwrap();
        let mut cover = r.players[0].clone();
        cover
            .put("param", Value::Vector(vec![5., 1., 1., 1.]))
            .unwrap();
        r.players.push(cover);
        n.context = root.clone();
        injure(&mut n, 60.);
        let poor_cover = breakdown(&n, &root, 0).injuries;
        root.restarts[0].roster.as_mut().unwrap().players[1]
            .put("param", Value::Vector(vec![100., 40., 1., 1.]))
            .unwrap();
        let good_cover = breakdown(&n, &root, 0).injuries;
        assert!(poor_cover < good_cover);
        // Field attribute changes cannot change the root player's valuation.
        n.scene.players[0].attributes = [999.; 4];
        assert_eq!(breakdown(&n, &root, 0).injuries, good_cover);
    }
    #[test]
    fn substitution_cannot_erase_energy_spent_by_the_outgoing_player() {
        let (mut n, root) = fixture();
        n.context.players.get_mut(&1).unwrap().energy = 40.;
        let expected = breakdown(&n, &root, 0).energy;
        let r = n.context.restarts[0].roster.as_mut().unwrap();
        // The native manager saves the active cohort before removing it.
        r.active[0].energy=40.;
        r.save_field_state().unwrap();
        let mut outgoing = r.active.remove(0);
        outgoing.energy = 40.;
        r.changed.push(outgoing);
        n.context.players.remove(&1);
        n.scene.players.retain(|p| p.id != 1);
        assert!(expected < 0.);
        assert_eq!(breakdown(&n, &root, 0).energy, expected);
    }
    #[test]
    fn healthy_bench_energy_uses_the_live_campaign_balance_for_recovery_and_drains() {
        let (mut n,mut root)=fixture();
        root.players.get_mut(&1).unwrap().energy=40.;
        let r=root.restarts[0].roster.as_mut().unwrap();r.active[0].energy=40.;
        r.players[0].put("energy",Value::Number(40.)).unwrap();
        let mut partial=root.clone();partial.players.remove(&1);
        assert_eq!(energy(&partial,0,0,&partial.restarts[0].roster.as_ref().unwrap().players[0]),40.);
        n.context=root.clone();
        let r=n.context.restarts[0].roster.as_mut().unwrap();
        let outgoing=r.active.remove(0);r.changed.push(outgoing);
        r.players[0].put("energy",Value::Number(48.)).unwrap();
        n.context.players.remove(&1);n.scene.players.retain(|p|p.id!=1);
        let weight=importance(&root,0,0);
        let expected=(energy_utility(48.)-energy_utility(40.))*weight*12.;
        assert_eq!(breakdown_for(&n,&root,0,Priority::Energy).energy,expected);
        let r=n.context.restarts[0].roster.as_mut().unwrap();
        r.players[0].put("energy",Value::Number(30.)).unwrap();
        r.disabled=r.changed.drain(..).collect();
        let expected=(energy_utility(30.)-energy_utility(40.))*weight*12.;
        assert_eq!(breakdown_for(&n,&root,0,Priority::Energy).energy,expected);
        // Injury resets must not turn spent field energy into a recovery gain.
        let r=n.context.restarts[0].roster.as_mut().unwrap();
        r.disabled[0].injured=true;r.players[0].put("trauma",Value::Number(1.)).unwrap();
        r.players[0].put("energy",Value::Number(100.)).unwrap();
        assert_eq!(energy(&n.context,0,0,&n.context.restarts[0].roster.as_ref().unwrap().players[0]),40.);
    }
    #[test]
    fn native_manager_save_and_half_summary_keep_bench_history_out_of_energy_lookup() {
        let (mut c,mut scene,mut generator)=crate::field_match_reload::tests::fixture();
        c.manual_changes_allowed=Some(true);c.game.duration=44.;c.restarts[0].goal_kick=true;
        let outgoing=c.restarts[0].roster.as_ref().unwrap().active.iter().find(|m|m.manage_id==1).unwrap().field_id;
        scene.players.iter_mut().find(|p|p.id==outgoing).unwrap().energy=40.;
        c.players.get_mut(&outgoing).unwrap().energy=40.;
        let original=serde_json::to_value((&scene,&c)).unwrap();
        let preview=crate::substitution_decisions::preview(&scene,&c,&crate::substitution_decisions::Choice {
            team:0,outgoing:1,incoming:2,
        }).unwrap();
        assert!(preview.immediate);
        assert_eq!(serde_json::to_value((&scene,&c)).unwrap(),original);
        let (mut scene,mut c)=(preview.scene,preview.contact_context);
        let r=c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(r.players[1].required("energy").unwrap().number().unwrap(),40.);
        assert_eq!(r.changed.iter().find(|m|m.manage_id==1).unwrap().energy,40.);
        crate::simulation::first_half_summary(&mut scene,&mut c,&mut generator).unwrap();
        let r=c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(r.players[1].required("energy").unwrap().number().unwrap(),48.);
        assert_eq!(r.changed.iter().find(|m|m.manage_id==1).unwrap().energy,40.);
        assert_eq!(energy(&c,0,1,&r.players[1]),48.);
    }
    #[test]
    fn xp_is_incremental_and_survives_reload_without_duplicate_awards() {
        let (mut n, mut root) = fixture();
        root.restarts[0].roster.as_mut().unwrap().active[0].class_exp = vec![10., 20.];
        n.context = root.clone();
        let r = n.context.restarts[0].roster.as_mut().unwrap();
        r.active[0].class_exp = vec![11., 23.];
        r.changed
            .push(root.restarts[0].roster.as_ref().unwrap().active[0].clone());
        r.disabled
            .extend([r.active[0].clone(), r.active[0].clone()]);
        assert_eq!(positional_xp_gain(&n.context, &root, 0), 4.);
        n.context.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .active
            .clear();
        assert_eq!(positional_xp_gain(&n.context, &root, 0), 4.);
        assert_eq!(positional_xp_gain(&n.context, &root, 1), 0.);
    }
    #[test]
    fn positional_xp_survives_native_save_and_reload_after_an_opponent_goal() {
        let (mut n,mut root)=fixture();
        let r=root.restarts[0].roster.as_mut().unwrap();let id=r.active[0].manage_id as usize;
        r.players[id].put("class_exp",Value::Vector(vec![0.;13])).unwrap();
        r.players[id].put("class_exp2",Value::Vector(vec![5.;13])).unwrap();
        r.active[0].class_exp=vec![0.;13];n.context=root.clone();
        let r=n.context.restarts[0].roster.as_mut().unwrap();r.active[0].class_exp[0]=6.;
        assert_eq!(positional_xp_gain(&n.context,&root,0),6.);
        // A duplicate historical field object must not double an award after
        // save_team clears the current field object and credits class_exp2.
        let r=n.context.restarts[0].roster.as_mut().unwrap();let historical=r.active[0].clone();r.save_field_state().unwrap();
        n.context.restarts[1].roster.as_mut().unwrap().score+=1.;
        assert_eq!(positional_xp_gain(&n.context,&root,0),6.,"saved action XP must not disappear when the field counter clears");
        n.context.restarts[0].roster.as_mut().unwrap().changed.push(historical);
        assert_eq!(positional_xp_gain(&n.context,&root,0),6.,"a stale historical copy must not double the saved award");
        assert_eq!(breakdown_for(&n,&root,0,Priority::PositionalXp).positional_xp,600.);
        n.context.restarts[0].roster.as_mut().unwrap().save_field_state().unwrap();
        assert_eq!(positional_xp_gain(&n.context,&root,0),6.);
    }
    #[test]
    fn priorities_rank_training_rest_and_match_advantage_differently() {
        let (mut rest, mut root) = fixture();
        root.players.get_mut(&1).unwrap().energy = 100.;
        root.restarts[0].roster.as_mut().unwrap().active[0].class_exp = vec![0.; 13];
        rest.context = root.clone();
        let mut training = rest.clone();
        training.context.players.get_mut(&1).unwrap().energy = 90.;
        training.context.restarts[0].roster.as_mut().unwrap().active[0].class_exp[0] = 3.;
        let mut goal = rest.clone();
        goal.context.players.get_mut(&1).unwrap().energy = 50.;
        goal.context.restarts[0].roster.as_mut().unwrap().score = 1.;
        let score = |n: &Node, p| breakdown_for(n, &root, 0, p).total();
        assert!(score(&goal, Priority::Balanced) > score(&training, Priority::Balanced));
        assert!(score(&training, Priority::PositionalXp) > score(&goal, Priority::PositionalXp));
        assert!(score(&training, Priority::PositionalXp) > score(&rest, Priority::PositionalXp));
        assert!(score(&rest, Priority::Energy) > score(&goal, Priority::Energy));
        assert!(score(&rest, Priority::Energy) > score(&training, Priority::Energy));
        assert!(score(&goal, Priority::Win) > score(&training, Priority::Win));
        let win = breakdown_for(&training, &root, 0, Priority::Win);
        assert_eq!(win.positional_xp, 0.);
        assert_eq!(win.energy, 0.);
    }
    #[test]
    fn injury_or_red_card_cannot_erase_fatigue_cost() {
        let (mut n, root) = fixture();
        n.context.players.get_mut(&1).unwrap().energy = 40.;
        let spent = breakdown_for(&n, &root, 0, Priority::Energy).energy;
        injure(&mut n, 2.);
        assert_eq!(breakdown_for(&n, &root, 0, Priority::Energy).energy, spent);
        n.context.players.get_mut(&1).unwrap().card = 2;
        assert_eq!(breakdown_for(&n, &root, 0, Priority::Energy).energy, spent);
    }
    #[test]
    fn energy_priority_conserves_our_squad_instead_of_rewarding_opponent_exertion() {
        let (mut n, root) = fixture();
        n.context.players.get_mut(&101).unwrap().energy = 5.;
        assert!(breakdown_for(&n, &root, 0, Priority::Balanced).energy > 0.);
        assert_eq!(breakdown_for(&n, &root, 0, Priority::Energy).energy, 0.);
    }
    #[test]
    fn native_xp_award_and_class_cap_are_reflected_in_utility() {
        let (mut c, scene, generator) = crate::field_match_reload::tests::fixture();
        c.game.gain_class_exp = Some(2.);
        let root = c.clone();
        let award = crate::action_progress::experience(&mut c, 2, "action_capture", 2, None)
            .unwrap()
            .unwrap();
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.generator = generator;
        let mut n = Node {
            scene,
            context: c,
            snapshot,
            owner: Some(2),
            steps: vec![],
            score: 0.,
            stop: None,
            complete: false,
        };
        assert_eq!(
            positional_xp_gain(&n.context, &root, 0),
            award.amount as f64
        );
        assert_eq!(
            breakdown_for(&n, &root, 0, Priority::PositionalXp).positional_xp,
            100. * award.amount as f64
        );
        let m = n.context.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .active
            .iter_mut()
            .find(|m| m.field_id == 2)
            .unwrap();
        m.runtime
            .as_mut()
            .unwrap()
            .values
            .put("class_star", Value::Number(18.))
            .unwrap();
        assert!(
            crate::action_progress::experience(&mut n.context, 2, "action_capture", 2, None)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            positional_xp_gain(&n.context, &root, 0),
            award.amount as f64
        );
    }
}
