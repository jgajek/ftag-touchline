//! Mechanics-directed screening hypotheses, with bounded static inspection.
//! No match actions are simulated. Deployments use isolated startup/planning
//! state; the caller's private state and RNG streams remain untouched.
use crate::{format::Result,simulation::State,simulation_adversarial::{Strategy,LineupEdit},
    simulation_search,formation_matchup::{self,Assessment},movement::PrecisionRoute};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Debug,Serialize)]
pub struct OpeningChange {pub route:String,pub players:Vec<String>,pub before:f32,pub after:f32}
/// Conditional native envelopes, not expected goals or a counterfactual score.
#[derive(Clone,Debug,Serialize)]
pub struct PowerTradeoffs {pub weakened_opponent_screens:Vec<String>,pub weakened_own_shots:Vec<String>}
impl PowerTradeoffs {
    fn count(&self)->usize {self.weakened_opponent_screens.len()+self.weakened_own_shots.len()}
}
#[derive(Clone,Serialize)]
pub struct Proposal {
    pub strategy:Strategy,pub manage_id:usize,pub name:String,pub from:[f32;2],pub to:[f32;2],
    pub screened_shooters:Vec<String>,pub added_contests:usize,pub strengthened_contests:usize,pub shape_before:[usize;4],pub shape_after:[usize;4],
    pub bonus_zone_before:bool,pub bonus_zone_after:bool,
    pub passing_before:crate::formation_progression::Network,pub passing_after:crate::formation_progression::Network,
    #[serde(skip_serializing_if="Option::is_none")] pub preserved_uncontested_links:Option<usize>,
    #[serde(skip_serializing_if="Option::is_none")] pub lost_uncontested_links:Option<Vec<crate::formation_progression::DeliveryLink>>,
    #[serde(skip_serializing_if="Option::is_none")] pub suppressed_openings:Option<Vec<OpeningChange>>,
    #[serde(skip_serializing_if="Option::is_none")] pub power_tradeoffs:Option<PowerTradeoffs>,
}
#[derive(Serialize)]
pub struct Report {pub proposals:Vec<Proposal>,pub inspected:usize,pub bonus_zone_pruned:usize,pub illegal:usize,pub illegal_reasons:BTreeMap<String,usize>,pub rejected:BTreeMap<String,usize>,pub comparison_limit:usize,pub limit_reached:bool,
 #[serde(skip_serializing_if="Option::is_none")] pub outlet_rejections:Option<Vec<OutletRejection>>}
#[derive(Serialize)]
pub struct OutletRejection {pub manage_id:usize,pub from:[f32;2],pub to:[f32;2],pub lost:Vec<crate::formation_progression::DeliveryLink>}
fn bonus_zone(class:&str,side:usize,tile:[f32;2])->bool {
    let position=if side==0 {[tile[1] as i32,tile[0] as i32]}else{[11-tile[1] as i32,6-tile[0] as i32]};
    crate::match_attributes::class_zone(&class.to_lowercase(),side as u8,position)
}
fn manage(state:&State,side:usize,id:u32)->Option<usize> {
    state.contact_context.restarts[side].roster.as_ref()?.active.iter()
        .find(|a|a.field_id==id).map(|a|a.manage_id as usize)
}
fn defence(shot:&PrecisionRoute)->BTreeMap<[i32;2],Vec<[u32;2]>> {
    let mut out=BTreeMap::<_,Vec<_>>::new();
    for d in &shot.blockers {out.entry(d.intercept_at).or_default().push(d.rolls);}
    out
}
fn covers(stronger:&BTreeMap<[i32;2],Vec<[u32;2]>>,weaker:&BTreeMap<[i32;2],Vec<[u32;2]>>)->bool {
    weaker.iter().all(|(tile,old)|{
        let Some(new)=stronger.get(tile) else{return false;};let mut remaining=new.clone();
        let mut old=old.clone();old.sort_by(|a,b|b.cmp(a));
        for value in old {
            // Descending lower bounds mean every currently eligible defender
            // also meets all later lower bounds. Consume the least sufficient
            // upper bound, preserving higher ceilings for later constraints.
            // Choosing the lowest lower bound instead can miss a valid pairing.
            let best=remaining.iter().enumerate().filter(|(_,n)|n[0]>=value[0] && n[1]>=value[1])
                .min_by_key(|(_,n)|(n[1],n[0])).map(|(i,_)|i);
            let Some(index)=best else{return false;};remaining.remove(index);
        }
        true
    })
}
fn power_tradeoffs(old:&Assessment,new:&Assessment)->PowerTradeoffs {
    let weakened_opponent_screens=old.opponent_ordinary_power_shots.iter().filter(|o|{
        new.opponent_ordinary_power_shots.iter().find(|n|n.actor==o.actor).is_none_or(|n|
            n.origin!=o.origin || n.potential!=o.potential || n.rolls!=o.rolls || n.wall!=o.wall || !covers(&defence(n),&defence(o)))
    }).map(|o|o.name.clone()).collect();
    let weakened_own_shots=old.ordinary_power_shots.iter().filter(|o|{
        new.ordinary_power_shots.iter().find(|n|n.actor==o.actor).is_none_or(|n|
            n.origin!=o.origin || n.potential<o.potential || n.rolls[0]<o.rolls[0] || n.wall!=o.wall || !covers(&defence(o),&defence(n)))
    }).map(|o|o.name.clone()).collect();
    PowerTradeoffs{weakened_opponent_screens,weakened_own_shots}
}
fn improvement(before:&State,after:&State,old:&Assessment,new:&Assessment,side:usize,moved:usize)->std::result::Result<(Vec<String>,usize,usize),&'static str> {
    // Preserve all recognised special-skill opportunities and avoid exposing
    // a stronger recognised opponent opening while closing an ordinary lane.
    for o in &old.attacking_openings {
        if !new.attacking_openings.iter().any(|n|n.route==o.route && n.players==o.players && n.rating>=o.rating) {return Err("Lost special-skill route");}
    }
    for n in &new.opponent_openings {
        if !old.opponent_openings.iter().any(|o|o.route==n.route && o.rating>=n.rating) {return Err("Exposed special-skill route");}
    }
    let mut screened=vec![];let mut added=0;let mut strengthened=0;
    for o in &old.opponent_ordinary_shots {
        let n=new.opponent_ordinary_shots.iter().find(|n|n.actor==o.actor).ok_or("Opponent shooting option missing")?;
        if n.origin!=o.origin || n.potential!=o.potential || n.rolls!=o.rolls || n.wall!=o.wall {return Err("Opponent shooting option changed");}
        let a=defence(o);let b=defence(n);
        if !covers(&b,&a) {return Err("Existing shot screen weakened");}
        let mut improved=false;
        for d in n.blockers.iter().filter(|d|manage(after,side,d.id)==Some(moved) && d.rolls[1]>n.rolls[0]) {
            if let Some(old)=a.get(&d.intercept_at) {
                if old.iter().any(|r|d.rolls[0]>=r[0] && d.rolls[1]>=r[1] && d.rolls!=*r) {strengthened+=1;improved=true;}
            }else{added+=1;improved=true;}
        }
        if improved {screened.push(o.name.clone());}
    }
    // A screen must not remove an existing starting-square shooting option,
    // weaken its attack, or add/strengthen its defensive contests.
    for o in &old.ordinary_shots {
        let id=manage(before,side,o.actor).ok_or("Own shooting identity missing")?;
        let n=new.ordinary_shots.iter().find(|n|manage(after,side,n.actor)==Some(id)).ok_or("Own shooting option missing")?;
        if n.origin!=o.origin || n.potential<o.potential || n.rolls[0]<o.rolls[0] || n.wall!=o.wall {return Err("Own shooting option weakened");}
        if !covers(&defence(o),&defence(n)) {return Err("Own shot contests strengthened");}
    }
    if screened.is_empty() {Err("No improved screen")}else{Ok((screened,added,strengthened))}
}
pub fn propose(state:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(state,parent,limit,Outlets::Ignore,false,false)
}
/// Source-directed skill-route hypotheses, also available independently for
/// controlled comparisons with ordinary screens.
pub fn propose_skill_counters(state:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(state,parent,limit,Outlets::Ignore,true,false)
}
/// Spend the small match shortlist on concrete skill-route responses first.
/// Fill any remaining slots with distinct ordinary screening responses.
/// Each model inspects at most 32 deployments; at most `limit` plans escape
/// either path. Static opening ratings never select the winning match plan.
pub fn propose_tactical(state:&State,parent:&Strategy,limit:usize)->Result<Report> {
    tactical(state,parent,limit,false)
}
/// Prefer candidates that preserve both ordinary shot kernels. Losing a power
/// envelope is a tradeoff to evaluate, never a veto or an invented match score.
pub fn propose_tactical_power_aware(state:&State,parent:&Strategy,limit:usize)->Result<Report> {
    tactical(state,parent,limit,true)
}
fn tactical(state:&State,parent:&Strategy,limit:usize,power:bool)->Result<Report> {
    let skills=propose_inner(state,parent,limit,Outlets::Ignore,true,power)?;
    if limit==0 || skills.proposals.len()>=limit && (!power || skills.proposals.iter().all(|p|p.power_tradeoffs.as_ref().is_none_or(|t|t.count()==0))) {return Ok(skills);}
    let mut ordinary=propose_inner(state,parent,limit,Outlets::Ignore,false,power)?;
    let mut proposals=skills.proposals;
    let mut seen=proposals.iter().map(|p|simulation_search::key(&p.strategy)).collect::<Result<BTreeSet<_>>>()?;
    for proposal in ordinary.proposals.drain(..) {
        if !power && proposals.len()>=limit {break;}
        if seen.insert(simulation_search::key(&proposal.strategy)?) {proposals.push(proposal);}
    }
    if power {
        // Keep the native skill-first order for equal tradeoffs; compare at
        // most two bounded model lists rather than expanding the match budget.
        proposals.sort_by_key(|p|p.power_tradeoffs.as_ref().map_or(0,PowerTradeoffs::count));
        proposals.truncate(limit);
    }
    ordinary.proposals=proposals;
    ordinary.inspected+=skills.inspected;
    ordinary.bonus_zone_pruned+=skills.bonus_zone_pruned;
    ordinary.illegal+=skills.illegal;
    ordinary.comparison_limit+=skills.comparison_limit;
    ordinary.limit_reached|=skills.limit_reached;
    for (key,value) in skills.illegal_reasons {*ordinary.illegal_reasons.entry(key).or_default()+=value;}
    for (key,value) in skills.rejected {*ordinary.rejected.entry(key).or_default()+=value;}
    Ok(ordinary)
}
pub(crate) fn skill_targets(baseline:&Assessment)->Vec<[f32;2]> {
    let mut out=vec![];let mut unique=BTreeSet::new();
    // Native coverage is cells[depth][6-placement.x]. These are the cells
    // actually read by formation_threat::partial, not a pitch-wide grid search.
    for o in &baseline.opponent_openings {
        let right=o.route.ends_with("_r");
        let (y,wing,edge)=if right {(4,5,6)}else{(2,1,0)};
        let cells=match o.route.as_str() {
            "far_pass"=>vec![(1,3),(1,2),(1,4)],
            r if r.starts_with("flank_run")=>vec![(1,edge),(2,edge)],
            r if r.starts_with("head_play")=>vec![(1,3),(2,y),(1,y),(2,wing),(2,edge),(1,edge),(2,3)],
            r if r.starts_with("cannon_kick")=>vec![(1,y),(2,wing),(1,3),(1,wing),(2,edge)],
            r if r.starts_with("kick_forward")=>vec![(1,edge)],
            _=>vec![],
        };
        for (depth,y) in cells {
            if unique.insert((depth,y)) {out.push([(6-y) as f32,depth as f32]);}
        }
    }
    out
}
fn suppressed(old:&Assessment,new:&Assessment)->Vec<OpeningChange> {
    old.opponent_openings.iter().filter_map(|o|{
        let after=new.opponent_openings.iter().find(|n|n.route==o.route).map_or(0.,|n|n.rating);
        (after<o.rating).then(||OpeningChange{route:o.route.clone(),players:o.players.clone(),before:o.rating,after})
    }).collect()
}
#[derive(Clone,Copy,PartialEq)]
enum Outlets {Ignore,Preserve,Prefer}
/// Research-only veto: disproved as a general pruning rule by the v2 study.
pub fn propose_preserving_outlets(state:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(state,parent,limit,Outlets::Preserve,false,false)
}
/// Research-only ordering: permit sacrifices but prefer fewer lost links.
pub fn propose_ordering_outlets(state:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(state,parent,limit,Outlets::Prefer,false,false)
}
fn propose_inner(state:&State,parent:&Strategy,limit:usize,outlets:Outlets,skills:bool,power:bool)->Result<Report> {
    let mut report=Report{proposals:vec![],inspected:0,bonus_zone_pruned:0,illegal:0,illegal_reasons:BTreeMap::new(),rejected:BTreeMap::new(),comparison_limit:32,limit_reached:false,
     outlet_rejections:(outlets==Outlets::Preserve).then(Vec::new)};
    if limit==0 {return Ok(report);}
    let before=simulation_search::deploy(state,parent)?;let side=simulation_search::human_side(&before)?;
    let baseline=formation_matchup::assess(&before)?;let lineup=simulation_search::current_lineup(&before)?;
    let passing_before=crate::formation_progression::analyse(&before,&baseline.ordinary_shots)?;
    let delivery_before=if outlets!=Outlets::Ignore {Some(crate::formation_progression::analyse_delivery(&before,&baseline.ordinary_shots)?)}else{None};
    let shooters=baseline.ordinary_shots.iter().filter_map(|p|manage(&before,side,p.actor)).collect::<BTreeSet<_>>();
    let screening=baseline.opponent_ordinary_shots.iter().flat_map(|s|s.blockers.iter())
        .filter_map(|p|manage(&before,side,p.id)).collect::<BTreeSet<_>>();
    let mut threats=baseline.opponent_ordinary_shots.iter().collect::<Vec<_>>();
    threats.sort_by_key(|p|(!p.can_beat_contest_floors,p.blockers.len(),std::cmp::Reverse(p.potential),p.actor));
    let mut targets=vec![];let mut unique=BTreeSet::new();
    for shot in threats.into_iter().filter(|_|!skills) {
        if !shot.can_beat_contest_floors {continue;}
        for p in crate::play_calculator::route(shot.origin,shot.goal) {
            let depth=if side==0 {p[0]}else{11-p[0]};
            if !(1..=3).contains(&depth) {continue;}
            for dy in [0,-1,1] {
                let at=[p[0],p[1]+dy];if !(0..=6).contains(&at[1]) {continue;}
                let tile=if side==0 {[at[1] as f32,at[0] as f32]}else{[(6-at[1]) as f32,(11-at[0]) as f32]};
                if crate::formation_placement::position(tile,0.).is_err() || lineup.iter().any(|p|p.placement==tile) {continue;}
                if unique.insert(at) {targets.push(tile);}
            }
        }
    }
    if skills {targets=skill_targets(&baseline);}
    targets.retain(|tile|crate::formation_placement::position(*tile,0.).is_ok() && !lineup.iter().any(|p|p.placement==*tile));
    // Every candidate below uses this same deployed baseline. Preserve the
    // first scene occurrence, matching the original find even for aliases.
    let mut field_players=BTreeMap::new();
    for player in &before.scene.players {
        if let Some(id)=manage(&before,side,player.id) {field_players.entry(id).or_insert(player);}
    }
    let strengths=field_players.iter().map(|(&id,p)|
        (id,crate::play_calculator::effective_attributes(p,&before.scene.weather)[2]))
        .collect::<BTreeMap<_,_>>();
    let roster=before.contact_context.restarts[side].roster.as_ref().ok_or("Missing screening squad")?;
    let aerial=if skills && baseline.opponent_openings.iter().any(|o|o.route.starts_with("head_play")) {
        lineup.iter().map(|p|Ok((p.manage_id,crate::formation_analysis::skills(&roster.players[p.manage_id],true)?.get("skill_head_play"))))
            .collect::<Result<BTreeMap<_,_>>>()?
    }else{BTreeMap::new()};
    for tile in targets {
        let mut players=lineup.iter().filter(|p|p.placement!=[3.,0.] && !shooters.contains(&p.manage_id)).collect::<Vec<_>>();
        players.retain(|p|{
            let Some(player)=field_players.get(&p.manage_id) else{return false;};
            let lost=bonus_zone(&player.class,side,p.placement) && !bonus_zone(&player.class,side,tile);
            report.bonus_zone_pruned+=usize::from(lost);!lost
        });
        let distance=|p:&crate::simulation_adversarial::SetupPlayer|(p.placement[0]-tile[0]).abs()+(p.placement[1]-tile[1]).abs();
        // Inspect the strongest defenders and the nearest available player,
        // rather than every permutation of the squad and pitch.
        players.sort_by(|a,b| {
            let strength=|id|strengths.get(&id).copied().unwrap_or(0.);
            strength(b.manage_id).total_cmp(&strength(a.manage_id)).then_with(||distance(a).total_cmp(&distance(b)))
        });
        let nearest=players.iter().min_by(|a,b|distance(a).total_cmp(&distance(b))).copied();
        // The strongest/nearest defenders may already cover another route.
        // Include the best uncommitted player before considering a tradeoff.
        let free=players.iter().find(|p|!screening.contains(&p.manage_id)).copied();
        let header=players.iter().max_by(|a,b|aerial.get(&a.manage_id).unwrap_or(&0.).total_cmp(aerial.get(&b.manage_id).unwrap_or(&0.)))
            .copied().filter(|p|aerial.get(&p.manage_id).is_some_and(|&v|v>0.));
        let mut shortlist=players.into_iter().take(2).collect::<Vec<_>>();
        if let Some(p)=header {if !shortlist.iter().any(|q|q.manage_id==p.manage_id) {shortlist.push(p);}}
        if let Some(p)=nearest {if !shortlist.iter().any(|q|q.manage_id==p.manage_id) {shortlist.push(p);}}
        if let Some(p)=free {if !shortlist.iter().any(|q|q.manage_id==p.manage_id) {shortlist.push(p);}}
        for p in shortlist {
            if report.inspected>=report.comparison_limit {report.limit_reached=true;break;}
            let mut strategy=parent.clone();
            if let Some(fixed)=&mut strategy.lineup {
                let Some(player)=fixed.iter_mut().find(|q|q.manage_id==p.manage_id) else{continue;};player.placement=tile;
            }else{strategy.edits.push(LineupEdit::Move{manage_id:p.manage_id,offset:[(tile[0]-p.placement[0]) as i8,(tile[1]-p.placement[1]) as i8]});}
            report.inspected+=1;
            let after=match simulation_search::deploy(state,&strategy) {Ok(s)=>s,Err(reason)=>{
                report.illegal+=1;*report.illegal_reasons.entry(reason).or_default()+=1;continue;
            }};
            let next=formation_matchup::assess(&after)?;
            let suppressed_openings=skills.then(||suppressed(&baseline,&next));
            if suppressed_openings.as_ref().is_some_and(Vec::is_empty) {
                *report.rejected.entry("No skill route weakened".into()).or_default()+=1;continue;
            }
            let passing_after=crate::formation_progression::analyse(&after,&next.ordinary_shots)?;
            if !passing_after.preserves(&passing_before) {*report.rejected.entry("Ordinary progression weakened".into()).or_default()+=1;continue;}
            let (screened_shooters,added_contests,strengthened_contests)=match improvement(&before,&after,&baseline,&next,side,p.manage_id) {
                Ok(gain)=>gain,
                Err("No improved screen") if skills=>(vec![],0,0),
                Err(reason)=>{*report.rejected.entry(reason.into()).or_default()+=1;continue;}
            };
            let mut lost_uncontested_links=None;
            if let Some(old)=&delivery_before {
                let delivery=crate::formation_progression::analyse_delivery(&after,&next.ordinary_shots)?;
                let lost=delivery.lost_uncontested_links(old);
                if outlets==Outlets::Preserve && !lost.is_empty() {
                    *report.rejected.entry("Uncontested delivery link lost".into()).or_default()+=1;
                    report.outlet_rejections.as_mut().unwrap().push(OutletRejection{manage_id:p.manage_id,from:p.placement,to:tile,lost});continue;
                }
                lost_uncontested_links=Some(lost);
            }
            let name=roster.players[p.manage_id].required("name")?.text().unwrap_or("Player").to_string();
            let class=field_players.get(&p.manage_id).ok_or("Missing screening player")?.class.as_str();
            strategy.label=if let Some(changes)=&suppressed_openings {
                format!("{} / counter {} with {name}",parent.label,changes.iter().map(|c|c.route.as_str()).collect::<Vec<_>>().join(" + "))
            }else{format!("{} / screen {} with {name}",parent.label,screened_shooters.join(" + "))};
            report.proposals.push(Proposal{strategy,manage_id:p.manage_id,name,from:p.placement,to:tile,
                screened_shooters,added_contests,strengthened_contests,shape_before:baseline.shape,shape_after:next.shape,
                bonus_zone_before:bonus_zone(class,side,p.placement),bonus_zone_after:bonus_zone(class,side,tile),
                passing_before:passing_before.clone(),passing_after,suppressed_openings,
                power_tradeoffs:power.then(||power_tradeoffs(&baseline,&next)),
                preserved_uncontested_links:delivery_before.as_ref().map(|p|p.uncontested_links.len()-lost_uncontested_links.as_ref().map_or(0,Vec::len)),lost_uncontested_links});
        }
        if report.limit_reached {break;}
    }
    report.proposals.sort_by(|a,b|{
        let highest=|p:&Proposal|p.suppressed_openings.as_ref().map_or(0.,|changes|changes.iter().map(|c|c.before).fold(0.,f32::max));
        a.power_tradeoffs.as_ref().map_or(0,PowerTradeoffs::count).cmp(&b.power_tradeoffs.as_ref().map_or(0,PowerTradeoffs::count))
        .then_with(||highest(b).total_cmp(&highest(a)))
        .then_with(||a.lost_uncontested_links.as_ref().map_or(0,Vec::len).cmp(&b.lost_uncontested_links.as_ref().map_or(0,Vec::len)))
        .then_with(||(b.added_contests+b.strengthened_contests).cmp(&(a.added_contests+a.strengthened_contests)))
        .then_with(||((a.from[0]-a.to[0]).abs()+(a.from[1]-a.to[1]).abs()).total_cmp(&((b.from[0]-b.to[0]).abs()+(b.from[1]-b.to[1]).abs())))
        .then(a.manage_id.cmp(&b.manage_id)).then_with(||a.to[0].total_cmp(&b.to[0])).then_with(||a.to[1].total_cmp(&b.to[1]))});
    report.proposals.truncate(limit);Ok(report)
}

#[cfg(test)]
mod tests {
    #[test]
    fn coverage_pairs_the_least_sufficient_upper_bound_first() {
        let old=std::collections::BTreeMap::from([([1,3],vec![[5,6],[4,9]])]);
        let new=std::collections::BTreeMap::from([([1,3],vec![[5,9],[6,6]])]);
        assert!(super::covers(&new,&old),"Pair [6,6] with [5,6], retaining [5,9] for [4,9]");
    }
    #[test]
    fn interval_coverage_matches_exhaustive_one_to_one_assignment() {
        fn oracle(need:&[[u32;2]],available:&[[u32;2]])->bool {
            let Some((first,rest))=need.split_first() else{return true;};
            if need.len()>available.len() {return false;}
            available.iter().enumerate().any(|(i,v)|v[0]>=first[0] && v[1]>=first[1] && {
                let mut remaining=available.to_vec();remaining.remove(i);oracle(rest,&remaining)
            })
        }
        fn sets(values:&[[u32;2]],start:usize,current:&mut Vec<[u32;2]>,out:&mut Vec<Vec<[u32;2]>>) {
            out.push(current.clone());if current.len()==3 {return;}
            for i in start..values.len() {current.push(values[i]);sets(values,i,current,out);current.pop();}
        }
        let values=(0..4).flat_map(|a|(a..4).map(move |b|[a,b])).collect::<Vec<_>>();
        let mut all=vec![];sets(&values,0,&mut vec![],&mut all);let mut checked=0;
        for need in &all {for available in &all {
            let expected=oracle(need,available);
            let old=BTreeMap::from([([1,3],need.clone())]);let mut new=BTreeMap::from([([1,3],available.clone())]);
            assert_eq!(covers(&new,&old),expected,"need={need:?}, available={available:?}");
            new.get_mut(&[1,3]).unwrap().reverse();
            assert_eq!(covers(&new,&old),expected,"Input order cannot affect coverage");
            checked+=1;
        }}
        assert_eq!(checked,81_796);
        let old=BTreeMap::from([([1,3],vec![[1,2],[1,2]])]);
        assert!(!covers(&BTreeMap::from([([1,3],vec![[2,3]])]),&old),"A defender cannot cover two required contests");
        assert!(!covers(&BTreeMap::from([([2,3],vec![[3,3],[3,3]])]),&old),"A different interception square is not interchangeable");
    }
    use super::*;
    fn strategy()->Strategy {Strategy{label:"Screening incumbent".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),talks:None,lineup:None,edits:vec![]}}
    #[test]
    fn power_tradeoff_detects_native_precision_gain_without_counting_it_as_two_threats() {
        use crate::{movement::{self,tests::{player,context,snapshot}},play_calculator::Scene};
        let mut attacker=player(101,1,3,3,"F",1.,1.);attacker.attributes[0]=100.;
        let before:Scene=serde_json::from_value(serde_json::json!({"players":[attacker,
            player(1,0,0,3,"GK",40.,1.),player(2,0,2,3,"D",85.,1.),player(3,0,3,4,"D",16.,1.)],
            "actor":101,"ball":101,"target":[0,3],"action":"precision","rng":"normal","weather":"normal"})).unwrap();
        let mut after=before.clone();after.players.iter_mut().find(|p|p.id==2).unwrap().y=2;
        let rng=snapshot(0);let c=context(&before,&rng);let d=context(&after,&rng);
        let p=movement::precision_routes(&before,&c,&rng,1).unwrap();let q=movement::precision_routes(&after,&d,&rng,1).unwrap();
        assert!(covers(&defence(&q[0]),&defence(&p[0])));
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut old=formation_matchup::assess(&state).unwrap();old.ordinary_power_shots.clear();
        old.opponent_ordinary_power_shots=movement::power_routes(&before,&c,&rng,1).unwrap();
        let mut new=old.clone();new.opponent_ordinary_power_shots=movement::power_routes(&after,&d,&rng,1).unwrap();
        let tradeoff=power_tradeoffs(&old,&new);
        assert_eq!(tradeoff.weakened_opponent_screens,vec!["Player 101"]);assert!(tradeoff.weakened_own_shots.is_empty());assert_eq!(tradeoff.count(),1);
        assert_eq!(power_tradeoffs(&old,&old).count(),0);
        old.ordinary_power_shots=old.opponent_ordinary_power_shots.clone();old.opponent_ordinary_power_shots.clear();
        let mut missing=old.clone();missing.ordinary_power_shots.clear();
        assert_eq!(power_tradeoffs(&old,&missing).weakened_own_shots,vec!["Player 101"]);
    }
    #[test]
    fn power_order_retains_all_candidates_without_extra_static_search_or_match_slots() {
        let mut positive=0;
        for source in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),include_str!("../../tests/fixtures/constructed-away-kickoff.json"),include_str!("../../tests/fixtures/specialist-kickoff.json")] {
            let raw:State=serde_json::from_str(source).unwrap();let state=crate::preparation_advice::human_perspective(&raw).unwrap();
            let digest=crate::match_checkpoint::state_digest(&state).unwrap();
            for skills in [false,true] {
                let legacy=propose_inner(&state,&strategy(),usize::MAX,Outlets::Ignore,skills,false).unwrap();
                let ordered=propose_inner(&state,&strategy(),usize::MAX,Outlets::Ignore,skills,true).unwrap();
                assert_eq!(legacy.inspected,ordered.inspected);assert_eq!(legacy.proposals.len(),ordered.proposals.len());
                let keys=|r:&Report|r.proposals.iter().map(|p|simulation_search::key(&p.strategy).unwrap()).collect::<BTreeSet<_>>();
                assert_eq!(keys(&legacy),keys(&ordered));positive+=ordered.proposals.len();
                assert!(ordered.proposals.windows(2).all(|p|p[0].power_tradeoffs.as_ref().unwrap().count()<=p[1].power_tradeoffs.as_ref().unwrap().count()));
            }
            let tactical=propose_tactical_power_aware(&state,&strategy(),2).unwrap();assert!(tactical.inspected<=64 && tactical.proposals.len()<=2);
            assert_eq!(digest,crate::match_checkpoint::state_digest(&state).unwrap());
        }
        assert!(positive>0);
    }
    #[test]
    fn tactical_shortlist_preserves_ordinary_fallback_and_never_expands_the_match_list() {
        let mut saw_skill=false;let mut saw_fallback=false;
        for source in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),include_str!("../../tests/fixtures/constructed-away-kickoff.json")] {
            let raw:State=serde_json::from_str(source).unwrap();let state=crate::preparation_advice::human_perspective(&raw).unwrap();
            let before=crate::match_checkpoint::state_digest(&state).unwrap();let parent=strategy();
            let skills=propose_skill_counters(&state,&parent,2).unwrap();let actual=propose_tactical(&state,&parent,2).unwrap();
            let expected=if skills.proposals.is_empty() {saw_fallback=true;propose(&state,&parent,2).unwrap()}else{saw_skill=true;skills};
            assert_eq!(serde_json::to_vec(&actual.proposals).unwrap(),serde_json::to_vec(&expected.proposals).unwrap());
            assert!(actual.inspected<=64 && actual.proposals.len()<=2);
            assert_eq!(before,crate::match_checkpoint::state_digest(&state).unwrap());
            let zero=propose_tactical(&state,&parent,0).unwrap();assert_eq!(zero.inspected,0);assert!(zero.proposals.is_empty());
        }
        assert!(saw_skill && saw_fallback);
    }
    #[test]
    fn skill_counter_targets_follow_native_coverage_and_preserve_private_inputs() {
        let mut positive=0;
        for source in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),
            include_str!("../../tests/fixtures/constructed-away-kickoff.json"),include_str!("../../tests/fixtures/specialist-kickoff.json")] {
            let raw:State=serde_json::from_str(source).unwrap();
            let state=crate::preparation_advice::human_perspective(&raw).unwrap();let parent=strategy();
            let digest=crate::match_checkpoint::state_digest(&state).unwrap();
            let before=simulation_search::deploy(&state,&parent).unwrap();let baseline=formation_matchup::assess(&before).unwrap();
            let report=propose_skill_counters(&state,&parent,2).unwrap();
            assert!(report.inspected<=32 && report.proposals.len()<=2);
            positive+=report.proposals.len();
            for p in report.proposals {
                assert!(!p.suppressed_openings.as_ref().unwrap().is_empty());
                assert!(p.passing_after.preserves(&p.passing_before));
                assert!(!p.bonus_zone_before || p.bonus_zone_after);
                assert!(skill_targets(&baseline).contains(&p.to));
                let after=simulation_search::deploy(&state,&p.strategy).unwrap();let next=formation_matchup::assess(&after).unwrap();
                assert!(matches!(improvement(&before,&after,&baseline,&next,simulation_search::human_side(&before).unwrap(),p.manage_id),
                    Ok(_) | Err("No improved screen")));
                assert_eq!(serde_json::to_value((&before.draw_snapshot,&before.native_ai_snapshot)).unwrap(),
                    serde_json::to_value((&after.draw_snapshot,&after.native_ai_snapshot)).unwrap());
                assert!(next.opponent_openings.iter().all(|n|baseline.opponent_openings.iter().any(|o|o.route==n.route && o.rating>=n.rating)));
            }
            assert_eq!(digest,crate::match_checkpoint::state_digest(&state).unwrap());
        }
        assert!(positive>0,"The captured fixture must produce a skill counter, not just pass vacuous safety checks");
    }
    #[test]
    fn left_and_right_wing_targets_use_the_native_coverage_mirror() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut assessment=formation_matchup::assess(&state).unwrap();
        assessment.opponent_openings=vec![crate::formation_matchup::Opening{route:"flank_run_l".into(),rating:45.,players:vec!["Left winger".into()]}];
        assert_eq!(skill_targets(&assessment),vec![[6.,1.],[6.,2.]]);
        assessment.opponent_openings[0].route="flank_run_r".into();
        assert_eq!(skill_targets(&assessment),vec![[0.,1.],[0.,2.]]);
        assessment.opponent_openings.clear();assert!(skill_targets(&assessment).is_empty());
    }
    #[test]
    fn bounded_targeting_preserves_sources_and_fixed_native_opponent() {
        let mut shape_changed=false;
        for source in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),
            include_str!("../../tests/fixtures/constructed-away-kickoff.json"),include_str!("../../tests/fixtures/specialist-kickoff.json")] {
            let raw:State=serde_json::from_str(source).unwrap();
            let state=crate::preparation_advice::human_perspective(&raw).unwrap();let parent=strategy();
            let before=crate::match_checkpoint::state_digest(&state).unwrap();
            let report=propose(&state,&parent,2).unwrap();assert!(report.inspected<=32 && report.proposals.len()<=2);
            println!("{}",serde_json::to_string(&report).unwrap());
            let baseline=simulation_search::deploy(&state,&parent).unwrap();
            let old=formation_matchup::assess(&baseline).unwrap();
            for p in report.proposals {
                shape_changed|=p.shape_before!=p.shape_after;
                assert!(!p.bonus_zone_before || p.bonus_zone_after);
                assert!(p.passing_after.preserves(&p.passing_before));
                assert_eq!(serde_json::to_value((&parent.policy,&parent.objectives,parent.management,parent.talks)).unwrap(),
                    serde_json::to_value((&p.strategy.policy,&p.strategy.objectives,p.strategy.management,p.strategy.talks)).unwrap());
                let changed=simulation_search::deploy(&state,&p.strategy).unwrap();let new=formation_matchup::assess(&changed).unwrap();
                assert_eq!(serde_json::to_value((&baseline.draw_snapshot,&baseline.native_ai_snapshot)).unwrap(),
                    serde_json::to_value((&changed.draw_snapshot,&changed.native_ai_snapshot)).unwrap());
                assert_eq!(simulation_search::current_lineup(&baseline).unwrap().len(),simulation_search::current_lineup(&changed).unwrap().len());
                assert_ne!(simulation_search::current_lineup(&baseline).unwrap(),simulation_search::current_lineup(&changed).unwrap());
                assert!(p.added_contests+p.strengthened_contests>0 && !p.screened_shooters.is_empty());
                for name in p.screened_shooters {
                    let old=old.opponent_ordinary_shots.iter().find(|s|s.name==name).unwrap();
                    let new=new.opponent_ordinary_shots.iter().find(|s|s.name==name).unwrap();
                    assert!(new.blockers.iter().any(|b|b.name==p.name && b.rolls[1]>new.rolls[0]));
                    assert!(covers(&defence(new),&defence(old)));
                }
            }
            assert_eq!(before,crate::match_checkpoint::state_digest(&state).unwrap());
        }
        assert!(shape_changed,"The positive screening fixture must generate an actual role-balance change");
    }
    #[test]
    fn zero_limit_does_no_analysis_or_match_work() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let report=propose(&state,&strategy(),0).unwrap();assert_eq!(report.inspected,0);assert!(report.proposals.is_empty());
    }
    #[test]
    fn dm_bonus_zone_loss_is_identical_under_both_physical_orientations() {
        for side in 0..=1 {
            assert!(bonus_zone("DM",side,[3.,4.]));assert!(!bonus_zone("DM",side,[3.,2.]));
            assert!(bonus_zone("CD",side,[2.,2.]));assert!(bonus_zone("CD",side,[4.,3.]));
            assert!(!bonus_zone("DF",side,[2.,2.]));
        }
    }
    #[test]
    fn occupying_a_lane_can_replace_a_stronger_interceptor_and_must_be_rejected() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let parent=strategy();let old=simulation_search::deploy(&state,&parent).unwrap();
        let mut candidate=parent.clone();candidate.edits.push(LineupEdit::Move{manage_id:15,offset:[2,-4]});
        let new=simulation_search::deploy(&state,&candidate).unwrap();
        let a=formation_matchup::assess(&old).unwrap();let b=formation_matchup::assess(&new).unwrap();
        assert_eq!(improvement(&old,&new,&a,&b,0,15).unwrap_err(),"Existing shot screen weakened");
        let old=a.opponent_ordinary_shots.iter().find(|s|s.actor==110).unwrap();
        let new=b.opponent_ordinary_shots.iter().find(|s|s.actor==110).unwrap();
        assert!(old.blockers.iter().any(|d|d.name=="Moskwik" && d.potential==18));
        assert!(new.blockers.iter().any(|d|d.name=="Mioč" && d.potential==1));
    }
}
