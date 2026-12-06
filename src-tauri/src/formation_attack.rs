//! Research-only coordinated attacking hypotheses from native participant/mask
//! rules. Alignment is a setup hypothesis, not a legal or guaranteed attack.
use crate::{format::Result,roster::Value,simulation::State,simulation_adversarial::{Strategy,SetupPlayer},
    simulation_search,formation_matchup::{self,Assessment},formation_progression,formation_participants::{self,Kind}};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet};
const CHECKS:usize=16;
#[derive(Clone,Serialize)]
pub struct Member {pub manage_id:usize,pub name:String,pub from:Option<[f32;2]>,pub to:[f32;2],
    pub bonus_before:Option<bool>,pub bonus_after:bool}
#[derive(Clone,Serialize)]
pub struct Proposal {pub strategy:Strategy,pub route:String,pub potential_rating:f32,pub deployed_rating:f32,
    pub members:Vec<Member>,pub removed:Vec<usize>,pub displaced:Vec<Member>,pub aligned_before:usize,
    pub shape_before:[usize;4],pub shape_after:[usize;4],pub lost_uncontested_links:Vec<formation_progression::DeliveryLink>,
    pub opponent_openings_before:Vec<formation_matchup::Opening>,pub opponent_openings_after:Vec<formation_matchup::Opening>,
    #[serde(skip_serializing_if="Option::is_none")] pub crossing_readiness:Option<CrossingReadiness>,
    #[serde(skip_serializing_if="Option::is_none")] pub credited_sacrifice:Option<CreditedSacrifice>}
#[derive(Clone,Serialize)]
pub struct CreditedSacrifice {pub historical_value:f64,pub removed:Vec<crate::simulation_metrics::PlayerMetrics>}
#[derive(Clone,Serialize)]
pub struct CrossingReadiness {pub provider_position:[i32;2],pub receiver_position:[i32;2],pub receiver_heading:u8,
    pub has_foot_possession:bool,pub current_carrier:Option<usize>,pub uncontested_supply_hops:Option<usize>,pub possible_supply_hops:Option<usize>,
    pub uncontested_inbound_links:usize,pub possible_inbound_links:usize}
#[derive(Serialize)]
pub struct Report {pub proposals:Vec<Proposal>,pub inspected:usize,pub comparison_limit:usize,pub illegal:usize,
    pub eligible_routes:usize,pub aligned_routes:usize,pub rejected:BTreeMap<String,usize>}
fn kind(route:&str)->Option<Kind> {
    let right=route.ends_with("_r");Some(match route {
        "far_pass"=>Kind::FarPass,"flank_run_l"|"flank_run_r"=>Kind::Flank{right},
        "head_play_l"|"head_play_r"|"head_play_super_l"|"head_play_super_r"=>Kind::Head{right,skip_midfielder:false},
        "head_play_ext_l"|"head_play_ext_r"=>Kind::HeadExtended,
        "cannon_kick_l"|"cannon_kick_r"=>Kind::Cannon{right},"kick_forward_l"|"kick_forward_r"=>Kind::KickForward{right},_=>return None,
    })
}
fn bonus(roster:&crate::roster::Capture,id:usize,side:usize,tile:[f32;2])->Result<bool> {
    let p=&roster.players[id];let at=if side==0 {[tile[1] as i32,tile[0] as i32]}else{[11-tile[1] as i32,6-tile[0] as i32]};
    Ok(p.required("class_star")?.number()?>=2. && crate::match_attributes::class_zone(&crate::formation_analysis::class_name(p)?,side as u8,at))
}
fn distance(a:[f32;2],b:[f32;2])->i32 {((a[0]-b[0]).abs()+(a[1]-b[1]).abs()) as i32}
fn member(roster:&crate::roster::Capture,lineup:&[SetupPlayer],side:usize,id:usize,to:[f32;2])->Result<Member> {
    let from=lineup.iter().find(|p|p.manage_id==id).map(|p|p.placement);
    Ok(Member{manage_id:id,name:roster.players[id].required("name")?.text().unwrap_or("Player").into(),
        from,to,bonus_before:from.map(|tile|bonus(roster,id,side,tile)).transpose()?,bonus_after:bonus(roster,id,side,to)?})
}
pub fn propose(initial:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(initial,parent,limit,false,None,DutyPrior::Native)
}
/// Research-only actual crossing/receiving cells, with conditional supply
/// ranking. No action or RNG roll is executed to generate these hypotheses.
pub fn propose_crossing_ready(initial:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(initial,parent,limit,true,None,DutyPrior::Native)
}
/// Research-only soft preservation of ordinary finishing options. Current
/// energy/classes are held fixed, not projected to a future legal shot. Native
/// specialty/supply tie-breakers remain; completed matches must select advice.
pub fn propose_duty_aware(initial:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(initial,parent,limit,false,None,DutyPrior::Ordinary)
}
/// Research-only persistent skill/counter coverage, including the mandatory
/// incoming participants. Current Motivation/Weakness is not a preservation
/// veto. Native/ordinary production proposals remain unchanged.
pub fn propose_counter_aware(initial:&State,parent:&Strategy,limit:usize)->Result<Report> {
    propose_inner(initial,parent,limit,false,None,DutyPrior::CounterAware)
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum DutyPrior {Native,Ordinary,CounterAware}
#[derive(Clone,Debug,Serialize,PartialEq,Eq)]
pub struct SkillCoverage {pub levels:[u32;2],pub attempts:[u32;2]}
pub fn skill_coverage(state:&State)->Result<BTreeMap<usize,SkillCoverage>> {
    let side=simulation_search::human_side(state)?;
    let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing skill-duty squad")?;
    let keepers=state.scene.players.iter().filter(|p|p.team as usize!=side && state.contact_context.players.get(&p.id).and_then(|n|n.role.as_deref()).map_or_else(||p.is_goalkeeper(),|r|r=="gk")).collect::<Vec<_>>();
    if keepers.len()!=1 {return Err("Skill duties require one opposing goalkeeper".into());}
    let counter=["skill_reaction","skill_strong_gk"].map(|id|keepers[0].abilities.get(id).copied().unwrap_or(0) as u32);
    let mut out=BTreeMap::new();
    for (id,p) in roster.players.iter().enumerate() {
        let skills=crate::formation_analysis::skills(p,false)?;
        let mut levels=[0;2];
        let active=roster.active.iter().find(|m|m.manage_id as usize==id).and_then(|m|state.scene.players.iter().find(|p|p.id==m.field_id && p.team as usize==side));
        for (i,ability) in ["skill_avoid_trick","skill_cannon_kick"].into_iter().enumerate() {
            let raw=skills.get(ability);
            if !raw.is_finite() || !(0. ..=255.).contains(&raw) || raw.fract()!=0. {return Err("Invalid native finishing skill level".into());}
            levels[i]=active.map_or(raw as u32,|p|p.abilities.get(ability).copied().unwrap_or(0) as u32);
        }
        out.insert(id,SkillCoverage{levels,attempts:std::array::from_fn(|i|levels[i].saturating_sub(counter[i]))});
    }
    Ok(out)
}
// Minimax loss over the two named finishing methods, followed by raw skill
// loss so a currently countered skill is not equated with having no skill.
// Incoming participants are counted before selecting outgoing identities.
fn skill_loss(coverage:&BTreeMap<usize,SkillCoverage>,lineup:&[SetupPlayer],incoming:&[usize],removed:usize)->[u32;4] {
    if coverage.is_empty() {return [0;4];}
    let best=|exclude:bool,attempts:bool|[0,1].map(|i|lineup.iter().map(|p|p.manage_id).chain(incoming.iter().copied())
        .filter(|id|!exclude || *id!=removed).filter_map(|id|coverage.get(&id))
        .map(|p|if attempts {p.attempts[i]}else{p.levels[i]}).max().unwrap_or(0));
    let mut losses=[[0;2];2];
    for (i,attempts) in [true,false].into_iter().enumerate() {
        let before=best(false,attempts);let after=best(true,attempts);
        losses[i]=std::array::from_fn(|j|before[j].saturating_sub(after[j]));losses[i].sort_by(|a,b|b.cmp(a));
    }
    [losses[0][0],losses[0][1],losses[1][0],losses[1][1]]
}
/// Caller supplies the current completed incumbent's credited metrics. This
/// ranks replacement costs, not expected counterfactual losses. No player is
/// vetoed; uncredited defensive/supply duties remain in the native ordering.
pub(crate) fn propose_contribution_aware(initial:&State,parent:&Strategy,limit:usize,metrics:&crate::simulation_metrics::TeamMetrics,weights:&crate::simulation::Objectives)->Result<Report> {
    weights.validate()?;
    propose_inner(initial,parent,limit,false,Some((metrics,weights)),DutyPrior::Native)
}
fn contribution_values(metrics:&crate::simulation_metrics::TeamMetrics,weights:&crate::simulation::Objectives,players:usize)->Result<BTreeMap<usize,f64>> {
    let mut out=BTreeMap::new();
    for p in &metrics.players {
        if p.manage_id>=players || [p.goals,p.assists,p.saves,p.tackles].iter().any(|n|!n.is_finite() || *n<0.) {
            return Err("Invalid credited attacking duty".into());
        }
        let value=p.goals*10.*weights.goals_scored+p.assists*8.*weights.assists+p.saves*3.*weights.saves+p.tackles*2.*weights.tackles;
        if !value.is_finite() || out.insert(p.manage_id,value).is_some() {return Err("Invalid or duplicate credited attacking identity".into());}
    }
    Ok(out)
}
fn propose_inner(initial:&State,parent:&Strategy,limit:usize,ready:bool,credits:Option<(&crate::simulation_metrics::TeamMetrics,&crate::simulation::Objectives)>,prior:DutyPrior)->Result<Report> {
    let mut out=Report{proposals:vec![],inspected:0,comparison_limit:CHECKS,illegal:0,eligible_routes:0,aligned_routes:0,rejected:BTreeMap::new()};
    if limit==0 {return Ok(out);}
    let before=simulation_search::deploy(initial,parent)?;let side=simulation_search::human_side(&before)?;
    let roster=before.contact_context.restarts[side].roster.as_ref().ok_or("Missing attacking squad")?;
    let values=credits.map(|(metrics,weights)|contribution_values(metrics,weights,roster.players.len())).transpose()?.unwrap_or_default();
    let other=before.contact_context.restarts[1-side].roster.as_ref().ok_or("Missing attacking opponent")?;
    let opponents=other.active.iter().map(|p|other.players[p.manage_id as usize].clone()).collect::<Vec<_>>();
    let unavailable=roster.players.iter().enumerate().filter(|(_,p)|p.member("trauma").is_some_and(Value::truthy)).map(|(i,_)|i).collect::<Vec<_>>();
    let partial=crate::formation_threat::partial(&roster.players,&opponents,&unavailable,roster.match_id.as_deref().unwrap_or(""))?;
    let eligible=partial.eligible.iter().map(|&i|roster.players[i].clone()).collect::<Vec<_>>();
    let mut routes=partial.scores.iter().filter(|(_,rating)|*rating>0.).collect::<Vec<_>>();routes.sort_by(|a,b|b.1.total_cmp(&a.1));
    let baseline=formation_matchup::assess(&before)?;let lineup=simulation_search::current_lineup(&before)?;
    let passing=formation_progression::analyse_delivery(&before,&baseline.ordinary_shots)?;
    let critical=formation_matchup::attacking_participants(&before)?;
    let reserve=if prior!=DutyPrior::Native {crate::movement::finishing_reserves(&before.scene,&before.contact_context,&before.draw_snapshot,side as u8)?}else{vec![]};
    let reserve=reserve.into_iter().map(|p|{
        let id=roster.active.iter().find(|m|m.field_id==p.actor).ok_or("Missing finishing reserve identity")?.manage_id as usize;
        Ok((id,p.support))
    }).collect::<Result<BTreeMap<_,_>>>()?;
    let skills=if prior==DutyPrior::CounterAware {skill_coverage(&before)?}else{BTreeMap::new()};
    let original_streams=serde_json::to_vec(&(&before.draw_snapshot,&before.native_ai_snapshot,&before.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())?;
    let mut seen=BTreeSet::new();let mut candidates=Vec::<(Proposal,Assessment)>::new();let mut considered=0;
    for (route,rating) in routes {
        if ready && !route.starts_with("head_play") {continue;}
        let Some(kind)=kind(route) else{continue;};
        let parts=formation_participants::select(&eligible,kind,&partial.goalkeeper)?.into_iter().map(|p|partial.eligible[p.player]).collect::<Vec<_>>();
        if parts.is_empty() {continue;}
        out.eligible_routes+=1;
        let mask=crate::formation_top::threat_mask(route).ok_or("Missing native attacking mask")?;
        let targets=parts.iter().enumerate().map(|(i,&id)|{
            let old=lineup.iter().find(|p|p.manage_id==id).map(|p|p.placement);
            let wing=if route.ends_with("_r") {5.}else{1.};
            let edge=if route.ends_with("_r") {6.}else{0.};
            let mut tiles=if ready {if i==0 {vec![[wing,10.],[edge,10.],[wing,9.],[edge,9.]]}else{
                [10.,9.,8.].into_iter().flat_map(|depth|[2_f32,3.,4.].into_iter().map(move |y|[y,depth])).collect()
            }}else{mask.iter().filter(|t|t.label==(i+1).to_string()).map(|t|t.tile).collect::<Vec<_>>()};
            if ready {tiles.sort_by_key(|&tile|{
                let at=if side==0 {[tile[1] as i32,tile[0] as i32]}else{[11-tile[1] as i32,6-tile[0] as i32]};
                (before.scene.players.iter().any(|p|p.team as usize!=side && [p.x,p.y]==at),
                    !bonus(roster,id,side,tile).unwrap_or(false),std::cmp::Reverse(tile[1] as i32),
                    lineup.iter().any(|p|p.placement==tile && !parts.contains(&p.manage_id)),old.map_or(0,|p|distance(p,tile)))
            });}else{tiles.sort_by_key(|&tile|(!bonus(roster,id,side,tile).unwrap_or(false),
                lineup.iter().any(|p|p.placement==tile && !parts.contains(&p.manage_id)),old.map_or(0,|p|distance(p,tile))));}tiles
        }).collect::<Vec<_>>();
        let aligned=parts.iter().enumerate().filter(|(i,id)|lineup.iter().any(|p|p.manage_id==**id && targets[*i].contains(&p.placement))).count();
        let already_ready=if ready {
            let field=|id|roster.active.iter().find(|p|p.manage_id as usize==id).and_then(|m|before.scene.players.iter().find(|p|p.id==m.field_id));
            field(parts[0]).zip(field(parts[1])).is_some_and(|(a,b)|crate::crossing::flank(a).is_some() && crate::crossing::receiver_ids(&before.scene,a).contains(&b.id))
        }else{true};
        if aligned==parts.len() && already_ready {out.aligned_routes+=1;continue;}
        if considered>=4 {continue;}considered+=1;
        if targets.iter().any(Vec::is_empty) {continue;}
        for variant in 0..4 {
            if out.inspected>=CHECKS {break;}
            let mut chosen=targets.iter().enumerate().map(|(i,tiles)|tiles[((variant>>i)&1)%tiles.len()]).collect::<Vec<_>>();
            if ready {
                // Compare the shorter cross from depth ten with the potentially
                // easier supply/onside position at depth nine. Do not spend both
                // provider variants on adjacent cells at the same depth.
                let depth=if variant&1==0 {10.}else{9.};
                chosen[0]=*targets[0].iter().find(|p|p[1]==depth).ok_or("Missing crossing depth variant")?;
                let receivers=targets[1].iter().filter(|p|(p[0]-chosen[0][0]).abs()>=2.).copied().collect::<Vec<_>>();
                if receivers.is_empty() {continue;}chosen[1]=receivers[(variant>>1)%receivers.len()];
            }
            if chosen.iter().enumerate().any(|(i,p)|chosen[..i].contains(p)) {continue;}
            let mut fixed=lineup.clone();let mut removed=vec![];
            for (&id,&target) in parts.iter().zip(&chosen) {
                if fixed.iter().any(|p|p.manage_id==id) {continue;}
                let mut outgoing=fixed.iter().filter(|p|!parts.contains(&p.manage_id) && roster.players[p.manage_id].basic_class().ok()!=Some(0)).collect::<Vec<_>>();
                let native_key=|p:&SetupPlayer|(
                    critical.contains(&p.manage_id),roster.players[p.manage_id].basic_class().ok()!=roster.players[id].basic_class().ok(),
                    passing.uncontested_links.iter().filter(|l|l.source_manage_id==p.manage_id).count(),distance(p.placement,target),p.manage_id);
                let loss=|id|reserve_loss(&reserve,&fixed,id);
                outgoing.sort_by(|a,b|skill_loss(&skills,&fixed,&parts,a.manage_id).cmp(&skill_loss(&skills,&fixed,&parts,b.manage_id))
                    .then_with(||loss(a.manage_id).cmp(&loss(b.manage_id)))
                    .then_with(||values.get(&a.manage_id).unwrap_or(&0.).total_cmp(values.get(&b.manage_id).unwrap_or(&0.)))
                    .then_with(||native_key(a).cmp(&native_key(b))));
                let Some(old)=outgoing.first().map(|p|p.manage_id) else{continue;};removed.push(old);
                let slot=fixed.iter_mut().find(|p|p.manage_id==old).unwrap();slot.manage_id=id;slot.primary_class=roster.players[id].selected_class()?;
            }
            if !parts.iter().all(|id|fixed.iter().any(|p|p.manage_id==*id)) {continue;}
            let mut free=fixed.iter().filter(|p|parts.contains(&p.manage_id) && !chosen.contains(&p.placement)).map(|p|p.placement).collect::<Vec<_>>();
            let displaced_ids=fixed.iter().filter(|p|!parts.contains(&p.manage_id) && chosen.contains(&p.placement)).map(|p|p.manage_id).collect::<Vec<_>>();
            // Targets may be empty: unused old participant cells then remain
            // empty. Only displaced occupants need replacement cells.
            if free.len()<displaced_ids.len() {return Err("Attacking setup displacement mismatch".into());}
            let mut displaced=vec![];
            for id in displaced_ids {
                let old=fixed.iter().find(|p|p.manage_id==id).unwrap().placement;
                free.sort_by_key(|&tile|(!bonus(roster,id,side,tile).unwrap_or(false),
                    crate::formation_placement::position(tile,0.).ok().map(|p|p.role)!=roster.players[id].basic_class().ok(),distance(old,tile)));
                let tile=free.remove(0);displaced.push(member(roster,&lineup,side,id,tile)?);
                fixed.iter_mut().find(|p|p.manage_id==id).unwrap().placement=tile;
            }
            for (&id,&tile) in parts.iter().zip(&chosen) {fixed.iter_mut().find(|p|p.manage_id==id).unwrap().placement=tile;}
            fixed.sort_by_key(|p|p.manage_id);let mut strategy=parent.clone();strategy.lineup=Some(fixed);strategy.edits.clear();
            if !seen.insert(simulation_search::key(&strategy)?) {continue;}
            out.inspected+=1;
            let after=match simulation_search::deploy(initial,&strategy) {Ok(s)=>s,Err(e)=>{out.illegal+=1;*out.rejected.entry(e).or_default()+=1;continue;}};
            if serde_json::to_vec(&(&after.draw_snapshot,&after.native_ai_snapshot,&after.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())?!=original_streams {
                return Err("Attacking setup changed opponent or match RNG".into());
            }
            let deployed=simulation_search::current_lineup(&after)?;
            if !parts.iter().zip(&chosen).all(|(id,tile)|deployed.iter().any(|p|p.manage_id==*id && p.placement==*tile)) {
                *out.rejected.entry("Native deployment did not retain attacking pair".into()).or_default()+=1;continue;
            }
            let geometry=if ready {
                let r=after.contact_context.restarts[side].roster.as_ref().ok_or("Missing deployed crossing roster")?;
                let field=|id|r.active.iter().find(|p|p.manage_id as usize==id).and_then(|m|after.scene.players.iter().find(|p|p.id==m.field_id));
                let a=field(parts[0]).ok_or("Missing crossing provider")?;let b=field(parts[1]).ok_or("Missing crossing finisher")?;
                if crate::crossing::flank(a).is_none() || !crate::crossing::receiver_ids(&after.scene,a).contains(&b.id) {
                    *out.rejected.entry("Startup did not retain conditional crossing geometry".into()).or_default()+=1;continue;
                }
                Some((a,b))
            }else{None};
            let next=formation_matchup::assess(&after)?;
            let deployed_rating=next.attacking_openings.iter().find(|o|o.route==*route).map_or(0.,|o|o.rating);
            if deployed_rating<=0. {*out.rejected.entry("No deployed native route".into()).or_default()+=1;continue;}
            let delivery=formation_progression::analyse_delivery(&after,&next.ordinary_shots)?;
            let crossing_readiness=if let Some((a,b))=geometry {
                let r=after.contact_context.restarts[side].roster.as_ref().ok_or("Missing deployed crossing roster")?;
                let root=if after.contact_context.ball_head || after.contact_context.ball_hand {None}else{
                    usize::try_from(after.contact_context.restarts[side].ball_slot).ok().and_then(|slot|r.active.get(slot)).map(|p|p.field_id)
                };
                Some(CrossingReadiness{provider_position:[a.x,a.y],receiver_position:[b.x,b.y],receiver_heading:crate::crossing::head_level(b),
                    has_foot_possession:root==Some(a.id),
                    current_carrier:root.and_then(|id|r.active.iter().find(|m|m.field_id==id)).map(|m|m.manage_id as usize),
                    uncontested_supply_hops:root.and_then(|root|formation_progression::directed_hops(&delivery.routes,root,|p|p.uncontested).get(&a.id).copied()),
                    possible_supply_hops:root.and_then(|root|formation_progression::directed_hops(&delivery.routes,root,|p|p.can_beat_contest_floors).get(&a.id).copied()),
                    uncontested_inbound_links:delivery.routes.iter().filter(|p|p.receiver==a.id && p.uncontested).count(),
                    possible_inbound_links:delivery.routes.iter().filter(|p|p.receiver==a.id && p.can_beat_contest_floors).count()})
            }else{None};
            strategy.label=if ready {format!("{} / conditional crossing setup for {route}",parent.label)}else{format!("{} / align {route} combination",parent.label)};
            let credited_sacrifice=credits.map(|(metrics,_)|CreditedSacrifice{historical_value:removed.iter().map(|id|values.get(id).copied().unwrap_or(0.)).sum(),
                removed:metrics.players.iter().filter(|p|removed.contains(&p.manage_id)).cloned().collect()});
            candidates.push((Proposal{strategy,route:route.clone(),potential_rating:*rating,deployed_rating,
                members:parts.iter().zip(&chosen).map(|(&id,&tile)|member(roster,&lineup,side,id,tile)).collect::<Result<Vec<_>>>()?,removed,displaced,aligned_before:aligned,
                shape_before:baseline.shape,shape_after:next.shape,lost_uncontested_links:delivery.lost_uncontested_links(&passing),
                opponent_openings_before:baseline.opponent_openings.clone(),opponent_openings_after:next.opponent_openings.clone(),crossing_readiness,credited_sacrifice},next));
        }
    }
    let supply=|p:&Proposal|p.crossing_readiness.as_ref().map(|r|(r.uncontested_supply_hops.unwrap_or(usize::MAX),r.possible_supply_hops.unwrap_or(usize::MAX),std::cmp::Reverse(r.uncontested_inbound_links)));
    candidates.sort_by(|(a,aa),(b,bb)|supply(a).cmp(&supply(b)).then_with(||b.deployed_rating.total_cmp(&a.deployed_rating)).then_with(||aa.compare(bb))
        .then(a.lost_uncontested_links.len().cmp(&b.lost_uncontested_links.len())).then(a.displaced.len().cmp(&b.displaced.len())));
    if !candidates.is_empty() {
        out.proposals.push(candidates.remove(0).0);
        if limit>1 && !candidates.is_empty() {
            let route=&out.proposals[0].route;let i=candidates.iter().position(|(p,_)|p.route!=*route).unwrap_or(0);
            out.proposals.push(candidates.remove(i).0);
        }
    }
    Ok(out)
}
// A leave-one-out repertoire gap, never an expected utility loss. Incoming
// reserves have not yet been deployed and are conservatively omitted here.
// The order has no veto: even the unique best shooter may be replaced.
fn reserve_loss(reserve:&BTreeMap<usize,[[u32;2];8]>,lineup:&[SetupPlayer],removed:usize)->(u32,u32) {
    if reserve.is_empty() {return (0,0);}
    let mut ceiling=0;let mut floor=0;
    for i in 0..8 {
        let best=|exclude:bool|[0,1].map(|bound|lineup.iter().filter(|p|!exclude || p.manage_id!=removed)
            .filter_map(|p|reserve.get(&p.manage_id)).map(|r|r[i][bound]).max().unwrap_or(0));
        let before=best(false);let after=best(true);
        ceiling=ceiling.max(before[1].saturating_sub(after[1]));floor=floor.max(before[0].saturating_sub(after[0]));
    }
    (ceiling,floor)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn strategy()->Strategy {Strategy{label:"Attack research".into(),policy:Default::default(),objectives:Default::default(),
        management:Default::default(),lineup:None,edits:vec![],talks:None}}
    #[test]
    fn incoming_skill_coverage_changes_which_finishing_duty_is_redundant() {
        let lineup=(1..=3).map(|manage_id|SetupPlayer{manage_id,placement:[3.,7.],primary_class:None}).collect::<Vec<_>>();
        let mut coverage=BTreeMap::from([
            (1,SkillCoverage{levels:[3,0],attempts:[3,0]}),
            (2,SkillCoverage{levels:[0,3],attempts:[0,3]}),
            (4,SkillCoverage{levels:[3,0],attempts:[3,0]})]);
        assert_eq!(skill_loss(&coverage,&lineup,&[],1),[3,0,3,0]);
        assert_eq!(skill_loss(&coverage,&lineup,&[4],1),[0;4]);
        assert_eq!(skill_loss(&coverage,&lineup,&[4],2),[3,0,3,0]);
        coverage.get_mut(&2).unwrap().attempts=[0,0];
        assert_eq!(skill_loss(&coverage,&lineup,&[4],2),[0,0,3,0],"A countered learned skill is distinct from having no skill");
        coverage.get_mut(&4).unwrap().levels=[2,0];coverage.get_mut(&4).unwrap().attempts=[2,0];
        assert!(skill_loss(&coverage,&lineup,&[4],2)<skill_loss(&coverage,&lineup,&[4],1),"Uncountered attempts precede raw-level fallback in this research prior");
    }
    #[test]
    fn skill_coverage_uses_keeper_counters_but_not_transient_gate_flags() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut state=crate::preparation_advice::human_perspective(&state).unwrap();let side=simulation_search::human_side(&state).unwrap();
        let keeper=state.scene.players.iter().position(|p|p.team as usize!=side && p.is_goalkeeper()).unwrap();
        let actor=state.scene.players.iter().position(|p|p.team as usize==side && !p.is_goalkeeper()).unwrap();
        state.scene.players[actor].abilities.insert("skill_avoid_trick".into(),3);
        state.scene.players[keeper].abilities.insert("skill_reaction".into(),0);
        let id=state.contact_context.restarts[side].roster.as_ref().unwrap().active.iter().find(|m|m.field_id==state.scene.players[actor].id).unwrap().manage_id as usize;
        let before=skill_coverage(&state).unwrap();assert_eq!(before[&id].attempts[0],3);
        let native=state.contact_context.players.get_mut(&state.scene.players[keeper].id).unwrap();native.luck_bonus=1;native.weak_skill=0;
        assert_eq!(before,skill_coverage(&state).unwrap());
        let native=state.contact_context.players.get_mut(&state.scene.players[keeper].id).unwrap();native.luck_bonus=0;native.weak_skill=1;
        assert_eq!(before,skill_coverage(&state).unwrap());
        state.scene.players[keeper].abilities.insert("skill_reaction".into(),2);
        assert_eq!(skill_coverage(&state).unwrap()[&id].attempts[0],1);
    }
    #[test]
    fn reserve_loss_measures_redundancy_instead_of_individual_shooting_strength() {
        let lineup=(1..=3).map(|manage_id|SetupPlayer{manage_id,placement:[3.,7.],primary_class:None}).collect::<Vec<_>>();
        let a=[[1,99];8];let b=[[40,89];8];let c=[[1,99];8];
        let mut reserve=BTreeMap::from([(1,a),(2,b),(3,c)]);
        assert_eq!(reserve_loss(&reserve,&lineup,1),(0,0));
        assert_eq!(reserve_loss(&reserve,&lineup,2),(0,39));
        reserve.remove(&3);
        assert_eq!(reserve_loss(&reserve,&lineup,1),(10,0));
        assert_eq!(reserve_loss(&reserve,&lineup,2),(0,39));
    }
    #[test]
    fn duty_prior_stays_bounded_and_preserves_policies_opponent_and_private_inputs() {
        for raw in [include_str!("../../tests/fixtures/specialist-kickoff.json"),include_str!("../../tests/fixtures/crossing-ready-away-kickoff.json")] {
            let state:State=serde_json::from_str(raw).unwrap();let state=crate::preparation_advice::human_perspective(&state).unwrap();
            let parent=strategy();let frozen=crate::match_checkpoint::state_digest(&state).unwrap();
            let side=simulation_search::human_side(&state).unwrap();
            let streams=|s:&State|serde_json::to_vec(&(&s.draw_snapshot,&s.native_ai_snapshot,&s.contact_context.restarts[1-side].roster)).unwrap();
            let before=simulation_search::deploy(&state,&parent).unwrap();
            let report=propose_duty_aware(&state,&parent,2).unwrap();assert!(report.inspected<=16 && report.proposals.len()<=2);
            for p in report.proposals {
                let after=simulation_search::deploy(&state,&p.strategy).unwrap();assert_eq!(streams(&before),streams(&after));
                assert_eq!(serde_json::to_vec(&(&parent.policy,parent.objectives,parent.management,&parent.talks)).unwrap(),
                    serde_json::to_vec(&(&p.strategy.policy,p.strategy.objectives,p.strategy.management,&p.strategy.talks)).unwrap());
            }
            assert_eq!(frozen,crate::match_checkpoint::state_digest(&state).unwrap());
        }
    }
    #[test]
    fn credited_duties_change_replacement_order_only_when_the_priority_values_them() {
        let s:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let s=crate::preparation_advice::human_perspective(&s).unwrap();let parent=strategy();
        let frozen=crate::match_checkpoint::state_digest(&s).unwrap();
        let original=propose(&s,&parent,2).unwrap();
        let id=*original.proposals.iter().find_map(|p|p.removed.first()).expect("Exercise reserve replacement");
        let mut metrics=crate::simulation_metrics::TeamMetrics::default();
        metrics.players.push(crate::simulation_metrics::PlayerMetrics{manage_id:id,name:"Duplicate name".into(),goals:2.,..Default::default()});
        let weights=crate::simulation::Objectives::default();
        let changed=propose_contribution_aware(&s,&parent,2,&metrics,&weights).unwrap();
        assert!(!changed.proposals.is_empty());assert!(changed.inspected<=16);
        assert!(changed.proposals.iter().all(|p|!p.removed.contains(&id)));
        let mut ignored=weights;ignored.goals_scored=0.;
        let ignored=propose_contribution_aware(&s,&parent,2,&metrics,&ignored).unwrap();
        let keys=|r:&Report|r.proposals.iter().map(|p|simulation_search::key(&p.strategy).unwrap()).collect::<Vec<_>>();
        assert_eq!(keys(&original),keys(&ignored));
        metrics.players.push(metrics.players[0].clone());
        assert!(propose_contribution_aware(&s,&parent,2,&metrics,&weights).is_err(),"Duplicate stable identity is invalid");
        assert_eq!(frozen,crate::match_checkpoint::state_digest(&s).unwrap());
    }
    #[test]
    fn credited_contributors_remain_eligible_for_replacement() {
        let s:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let s=crate::preparation_advice::human_perspective(&s).unwrap();
        let side=simulation_search::human_side(&s).unwrap();let count=s.contact_context.restarts[side].roster.as_ref().unwrap().players.len();
        let metrics=crate::simulation_metrics::TeamMetrics{players:(0..count).map(|manage_id|crate::simulation_metrics::PlayerMetrics{
            manage_id,name:"Same name".into(),goals:1.,..Default::default()}).collect(),..Default::default()};
        let model=propose_contribution_aware(&s,&strategy(),2,&metrics,&Default::default()).unwrap();
        assert!(model.proposals.iter().any(|p|!p.removed.is_empty()),"A credited scorer is a cost, never a veto");
        for p in model.proposals {
            assert_eq!(p.credited_sacrifice.as_ref().unwrap().historical_value,p.removed.len() as f64*10.);
            let deployed=simulation_search::deploy(&s,&p.strategy).unwrap();
            let lineup=simulation_search::current_lineup(&deployed).unwrap();
            assert!(p.removed.iter().all(|id|!lineup.iter().any(|p|p.manage_id==*id)));
        }
    }
    #[test]
    fn crossing_ready_hypotheses_use_actual_deployed_geometry_in_both_orientations() {
        let mut found=0;
        for raw in [include_str!("../../tests/fixtures/specialist-kickoff.json"),include_str!("../../tests/fixtures/crossing-ready-away-kickoff.json")] {
            let s:State=serde_json::from_str(raw).unwrap();let s=crate::preparation_advice::human_perspective(&s).unwrap();
            let frozen=crate::match_checkpoint::state_digest(&s).unwrap();let p=strategy();let model=propose_crossing_ready(&s,&p,2).unwrap();
            assert!(model.inspected<=16 && model.proposals.len()<=2);
            assert!(!model.proposals.is_empty(),"Exercise both actual fixture orientations");
            for proposal in model.proposals {
                found+=1;let after=simulation_search::deploy(&s,&proposal.strategy).unwrap();
                let side=simulation_search::human_side(&after).unwrap();let roster=after.contact_context.restarts[side].roster.as_ref().unwrap();
                let field=|id|roster.active.iter().find(|m|m.manage_id as usize==id).and_then(|m|after.scene.players.iter().find(|p|p.id==m.field_id)).unwrap();
                let a=field(proposal.members[0].manage_id);let b=field(proposal.members[1].manage_id);
                assert!(crate::crossing::flank(a).is_some());assert!(crate::crossing::receiver_ids(&after.scene,a).contains(&b.id));
                let ready=proposal.crossing_readiness.as_ref().unwrap();assert_eq!(ready.provider_position,[a.x,a.y]);
                assert_eq!(ready.receiver_position,[b.x,b.y]);assert_eq!(proposal.shape_before.iter().sum::<usize>(),proposal.shape_after.iter().sum::<usize>());
            }
            assert_eq!(frozen,crate::match_checkpoint::state_digest(&s).unwrap());
        }
        assert!(found>0,"Exercise actual crossing geometry, not an empty shortlist");
    }
    #[test]
    fn coordinated_attacks_are_bounded_legal_and_preserve_both_orientations() {
        let mut pairs=0;
        for raw in [include_str!("../../tests/fixtures/specialist-kickoff.json"),include_str!("../../tests/fixtures/constructed-away-kickoff.json")] {
            let s:State=serde_json::from_str(raw).unwrap();let s=crate::preparation_advice::human_perspective(&s).unwrap();
            let frozen=crate::match_checkpoint::state_digest(&s).unwrap();let mut parent=strategy();
            let current=simulation_search::current_lineup(&s).unwrap();
            parent.edits.push(crate::simulation_adversarial::LineupEdit::Swap{first:current[1].manage_id,second:current[2].manage_id});
            let model=propose(&s,&parent,2).unwrap();assert!(model.inspected<=16 && model.proposals.len()<=2);
            for p in model.proposals {
                pairs+=usize::from(p.members.len()==2);assert!(p.aligned_before<p.members.len());
                assert!(p.strategy.edits.is_empty());assert_eq!(p.shape_before.iter().sum::<usize>(),p.shape_after.iter().sum::<usize>());
                let next=simulation_search::current_lineup(&simulation_search::deploy(&s,&p.strategy).unwrap()).unwrap();
                assert!(p.members.iter().all(|m|next.iter().any(|p|p.manage_id==m.manage_id && p.placement==m.to)));
                assert_eq!(serde_json::to_vec(&(&parent.policy,parent.objectives,parent.management,&parent.talks)).unwrap(),
                    serde_json::to_vec(&(&p.strategy.policy,p.strategy.objectives,p.strategy.management,&p.strategy.talks)).unwrap());
            }
            assert_eq!(frozen,crate::match_checkpoint::state_digest(&s).unwrap());assert_eq!(propose(&s,&parent,0).unwrap().inspected,0);
        }
        assert!(pairs>0,"Exercise a real provider/finisher setup");
    }
    #[test]
    fn participant_selection_does_not_depend_on_display_names() {
        let s:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut s=crate::preparation_advice::human_perspective(&s).unwrap();let a=propose(&s,&strategy(),2).unwrap();
        assert!(a.proposals.iter().any(|p|p.members.len()==2));
        fn rename(s:&mut State) {
            for r in &mut s.contact_context.restarts {for p in &mut r.roster.as_mut().unwrap().players {p.put("name",Value::Text("Same name".into())).unwrap();}}
            // Managed deployment reloads this immutable source. Rename it too,
            // so the fixture stays consistent across regeneration.
            if let Some(source)=s.manager_motivation.as_mut().and_then(|m|m.preparation.as_mut()) {
                rename(&mut std::sync::Arc::make_mut(source).base);
            }
        }
        rename(&mut s);
        let b=propose(&s,&strategy(),2).unwrap();
        let keys=|r:&Report|r.proposals.iter().map(|p|(p.route.clone(),simulation_search::key(&p.strategy).unwrap(),
            p.members.iter().map(|m|(m.manage_id,m.to)).collect::<Vec<_>>())).collect::<Vec<_>>();
        assert_eq!(keys(&a),keys(&b));
    }
}
