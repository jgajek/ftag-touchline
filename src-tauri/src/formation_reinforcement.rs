//! Research-only, bounded reserve-plus-shape responses to concrete threats.
//! Static rankings propose hypotheses; completed games must select a plan.
use crate::{format::Result,simulation::State,simulation_adversarial::Strategy,simulation_search,
    formation_matchup::{self,Assessment},formation_progression::{self,DeliveryLink},roster::Value};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet};
const CHECKS:usize=16;
#[derive(Clone,Serialize)]
pub struct Proposal {
    pub strategy:Strategy,pub outgoing:usize,pub incoming:usize,pub outgoing_name:String,pub incoming_name:String,
    pub from:[f32;2],pub to:[f32;2],pub shape_before:[usize;4],pub shape_after:[usize;4],
    pub removed_opening_participant:bool,pub removed_shooter:bool,
    pub outgoing_effective:[f64;4],pub incoming_effective:[f64;4],
    pub suppressed_routes:Vec<String>,pub added_shot_contests:usize,pub lost_uncontested_links:Vec<DeliveryLink>,
}
#[derive(Serialize)]
pub struct Report {pub proposals:Vec<Proposal>,pub inspected:usize,pub comparison_limit:usize,
    pub illegal:usize,pub rejected:BTreeMap<String,usize>,pub reason:String}
fn field(s:&State,side:usize,id:usize)->Option<&crate::play_calculator::Footballer> {
    let r=s.contact_context.restarts[side].roster.as_ref()?;
    let slot=r.active.iter().find(|p|p.manage_id as usize==id)?.field_id;
    s.scene.players.iter().find(|p|p.id==slot)
}
fn effective(s:&State,side:usize,id:usize)->Result<[f64;4]> {
    let p=field(s,side,id).ok_or("Missing reinforcement player")?;
    Ok(crate::play_calculator::effective_attributes(p,&s.scene.weather))
}
fn targets(lineup:&[crate::simulation_adversarial::SetupPlayer],side:usize,a:&Assessment)->Vec<[f32;2]> {
    let mut tiles=crate::formation_counterplay::skill_targets(a);
    for shot in a.opponent_ordinary_shots.iter().filter(|s|s.can_beat_contest_floors) {
        for p in crate::play_calculator::route(shot.origin,shot.goal) {
            tiles.push(if side==0 {[p[1] as f32,p[0] as f32]}else{[(6-p[1]) as f32,(11-p[0]) as f32]});
        }
    }
    let mut seen=BTreeSet::new();
    tiles.into_iter().filter(|p|crate::formation_placement::position(*p,0.).is_ok_and(|p|p.role==1)
        && !lineup.iter().any(|q|q.placement==*p) && seen.insert([p[0] as i32,p[1] as i32])).take(4).collect()
}
fn counter_fit(p:&Value,side:usize,tile:[f32;2],aerial:bool)->Result<(f32,bool,f32)> {
    let header=if aerial {crate::formation_analysis::skills(p,true)?.get("skill_head_play")}else{0.};
    let at=if side==0 {[tile[1] as i32,tile[0] as i32]}else{[11-tile[1] as i32,6-tile[0] as i32]};
    let bonus=p.required("class_star")?.number()?>=2.
        && crate::match_attributes::class_zone(&crate::formation_analysis::class_name(p)?,side as u8,at);
    let Value::Vector(v)=p.required("param")? else{return Err("Missing reinforcement reserve attributes".into());};
    Ok((header,bonus,*v.get(2).ok_or("Missing reserve Defence")?))
}
pub fn propose(initial:&State,parent:&Strategy,limit:usize)->Result<Report> {
    let mut report=Report{proposals:vec![],inspected:0,comparison_limit:CHECKS,illegal:0,rejected:BTreeMap::new(),
        reason:"At most two reserve defenders by counter fit, two low-duty midfielders/forwards and four threat cells; no match simulation".into()};
    if limit==0 {return Ok(report);}
    let before=simulation_search::deploy(initial,parent)?;let side=simulation_search::human_side(&before)?;
    let baseline=formation_matchup::assess(&before)?;
    let delivery=formation_progression::analyse_delivery(&before,&baseline.ordinary_shots)?;
    let critical=formation_matchup::attacking_participants(&before)?;
    let lineup=simulation_search::current_lineup(&before)?;
    let roster=before.contact_context.restarts[side].roster.as_ref().ok_or("Missing reinforcement squad")?;
    let starters=lineup.iter().map(|p|p.manage_id).collect::<BTreeSet<_>>();
    let shooters=baseline.ordinary_shots.iter().map(|p|p.actor).collect::<BTreeSet<_>>();
    let shooter=|id|field(&before,side,id).is_some_and(|p|shooters.contains(&p.id));
    let outgoing=lineup.iter().filter(|p|crate::formation_placement::position(p.placement,0.).is_ok_and(|p|p.role>=2))
        .map(|p|Ok((p,effective(&before,side,p.manage_id)?))).collect::<Result<Vec<_>>>()?;
    let mut outgoing=outgoing;
    outgoing.sort_by(|(a,ea),(b,eb)|critical.contains(&a.manage_id).cmp(&critical.contains(&b.manage_id))
        .then_with(||shooter(a.manage_id).cmp(&shooter(b.manage_id)))
        .then_with(||{
            let links=|id|delivery.uncontested_links.iter().filter(|l|l.source_manage_id==id).count();
            links(a.manage_id).cmp(&links(b.manage_id))
        }).then_with(||ea[1].total_cmp(&eb[1])).then(a.manage_id.cmp(&b.manage_id)));
    outgoing.truncate(2);
    let mut reserves=vec![];
    for (id,p) in roster.players.iter().enumerate() {
        if starters.contains(&id) || p.basic_class()?!=1 || p.member("trauma").is_some_and(Value::truthy)
            || crate::roster::card_status(p,roster.match_id.as_deref().unwrap_or(""))?.banned {continue;}
        reserves.push(id);
    }
    let aerial=baseline.opponent_openings.iter().any(|o|o.route.starts_with("head_play"));
    let mut candidates=vec![];
    let original_streams=serde_json::to_vec(&(&before.draw_snapshot,&before.native_ai_snapshot,
        &before.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())?;
    for tile in targets(&lineup,side,&baseline) {
        let mut defenders=reserves.iter().map(|&id|Ok((id,counter_fit(&roster.players[id],side,tile,aerial)?))).collect::<Result<Vec<_>>>()?;
        defenders.sort_by(|(a,fa),(b,fb)|fb.0.total_cmp(&fa.0).then(fb.1.cmp(&fa.1))
            .then_with(||fb.2.total_cmp(&fa.2)).then(a.cmp(b)));
        for &(incoming,_) in defenders.iter().take(2) {for (old,old_attributes) in &outgoing {
            if report.inspected>=CHECKS {break;}
            report.inspected+=1;
            let mut strategy=parent.clone();let mut fixed=lineup.clone();
            let slot=fixed.iter_mut().find(|p|p.manage_id==old.manage_id).ok_or("Missing reinforcement slot")?;
            slot.manage_id=incoming;slot.placement=tile;slot.primary_class=roster.players[incoming].selected_class()?;
            strategy.lineup=Some(fixed);strategy.edits.clear();
            let after=match simulation_search::deploy(initial,&strategy) {Ok(s)=>s,Err(e)=>{
                report.illegal+=1;*report.rejected.entry(e).or_default()+=1;continue;
            }};
            let streams=serde_json::to_vec(&(&after.draw_snapshot,&after.native_ai_snapshot,
                &after.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())?;
            if original_streams!=streams {return Err("Reinforcement changed opponent or match RNG".into());}
            let next=formation_matchup::assess(&after)?;
            if next.shape[1]!=baseline.shape[1]+1 || next.shape.iter().sum::<usize>()!=baseline.shape.iter().sum::<usize>() {
                *report.rejected.entry("Preparation did not retain the extra defender".into()).or_default()+=1;continue;
            }
            let suppressed=baseline.opponent_openings.iter().filter(|o|next.opponent_openings.iter().find(|n|n.route==o.route).map_or(0.,|n|n.rating)<o.rating)
                .map(|o|o.route.clone()).collect::<Vec<_>>();
            let contests=|a:&Assessment|a.opponent_ordinary_shots.iter().map(|s|s.blockers.len()).sum::<usize>();
            let added=contests(&next).saturating_sub(contests(&baseline));
            if suppressed.is_empty() && added==0 {
                *report.rejected.entry("No weakened opening or added shot contest".into()).or_default()+=1;continue;
            }
            let passing=formation_progression::analyse_delivery(&after,&next.ordinary_shots)?;
            let name=|id:usize|roster.players[id].required("name").map(|v|v.text().unwrap_or("Player").to_string());
            let incoming_name=name(incoming)?;let outgoing_name=name(old.manage_id)?;
            strategy.label=format!("{} / reinforce threat cells with {incoming_name} for {outgoing_name}",parent.label);
            candidates.push((Proposal{strategy,outgoing:old.manage_id,incoming,outgoing_name,incoming_name,
                from:old.placement,to:tile,shape_before:baseline.shape,shape_after:next.shape,
                removed_opening_participant:critical.contains(&old.manage_id),removed_shooter:shooter(old.manage_id),
                outgoing_effective:*old_attributes,incoming_effective:effective(&after,side,incoming)?,
                suppressed_routes:suppressed,added_shot_contests:added,lost_uncontested_links:passing.lost_uncontested_links(&delivery)},next));
        }}
    }
    candidates.sort_by(|(a,ma),(b,mb)|ma.compare(mb)
        .then(a.removed_opening_participant.cmp(&b.removed_opening_participant))
        .then(a.lost_uncontested_links.len().cmp(&b.lost_uncontested_links.len()))
        .then_with(||b.incoming_effective[2].total_cmp(&a.incoming_effective[2])));
    if !candidates.is_empty() {
        report.proposals.push(candidates.remove(0).0);
        if limit>1 && !candidates.is_empty() {
            // A second alternative explicitly considers delivery sacrifices;
            // they are ranked tradeoffs, never a blanket preservation veto.
            let i=candidates.iter().enumerate().min_by_key(|(_, (p,_))|
                (p.removed_opening_participant,p.removed_shooter,p.lost_uncontested_links.len())).unwrap().0;
            report.proposals.push(candidates.remove(i).0);
        }
    }
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn strategy()->Strategy {Strategy{label:"Reinforcement research".into(),policy:Default::default(),objectives:Default::default(),
        management:Default::default(),talks:None,lineup:None,edits:vec![]}}
    #[test]
    fn joint_reserve_and_shape_proposals_are_bounded_and_keep_private_match_inputs() {
        let mut found=0;
        for raw in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),
            include_str!("../../tests/fixtures/constructed-away-kickoff.json")] {
            let s:State=serde_json::from_str(raw).unwrap();let s=crate::preparation_advice::human_perspective(&s).unwrap();
            let before=crate::match_checkpoint::state_digest(&s).unwrap();let mut p=strategy();
            // Materializing a parent must not apply its existing edits twice.
            let current=simulation_search::current_lineup(&s).unwrap();
            p.edits.push(crate::simulation_adversarial::LineupEdit::Swap{first:current[1].manage_id,second:current[2].manage_id});
            let report=propose(&s,&p,2).unwrap();
            assert!(report.inspected<=16 && report.proposals.len()<=2);
            for proposal in report.proposals {
                found+=1;assert_eq!(proposal.shape_before[0],proposal.shape_after[0]);
                assert_eq!(proposal.shape_after[1],proposal.shape_before[1]+1);
                assert_eq!(proposal.shape_after[2]+proposal.shape_after[3]+1,proposal.shape_before[2]+proposal.shape_before[3]);
                assert!(proposal.strategy.edits.is_empty());
                assert_eq!(serde_json::to_value((&p.policy,p.objectives,p.management,&p.talks)).unwrap(),
                    serde_json::to_value((&proposal.strategy.policy,proposal.strategy.objectives,proposal.strategy.management,&proposal.strategy.talks)).unwrap());
                simulation_search::deploy(&s,&proposal.strategy).unwrap();
            }
            assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
            assert_eq!(propose(&s,&p,0).unwrap().inspected,0);
        }
        assert!(found>0);
    }
    #[test]
    fn opening_participant_identity_is_independent_of_duplicate_names() {
        let s:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut s=crate::preparation_advice::human_perspective(&s).unwrap();
        let old=formation_matchup::attacking_participants(&s).unwrap();
        assert!(old.len()>=2,"Exercise a real provider and finisher, not an empty identity set");
        for r in &mut s.contact_context.restarts {for p in &mut r.roster.as_mut().unwrap().players {
            p.put("name",Value::Text("Same name".into())).unwrap();
        }}
        assert_eq!(old,formation_matchup::attacking_participants(&s).unwrap());
    }
}
