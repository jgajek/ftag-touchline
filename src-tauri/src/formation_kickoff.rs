//! Bounded native-backed kickoff preparation proposals.
//! A successful opening is a proposal cue, never a completed-match evaluation.
use crate::{format::Result,simulation::State,simulation_adversarial::Strategy,
    simulation_search,formation_matchup::{self,Assessment},play_calculator::Footballer};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Serialize)]
pub struct Delivery {pub receiver:usize,pub receiver_name:String,pub position:[i32;2],pub progress:i32,
    pub baseline:String,pub outcome:String,pub draws:Vec<[u32;2]>}
#[derive(Clone,Serialize)]
pub struct Proposal {pub strategy:Strategy,pub moved:usize,pub moved_name:String,
    pub from:[f32;2],pub to:[f32;2],pub carrier_before:usize,pub carrier_after:usize,
    pub carrier_name:String,pub deliveries:Vec<Delivery>,pub bonus_after:bool,
    pub shape_before:[usize;4],pub shape_after:[usize;4]}
#[derive(Serialize)]
pub struct Report {pub proposals:Vec<Proposal>,pub inspected:usize,pub deployment_limit:usize,
    pub action_probes:usize,pub probes_per_deployment:usize,pub baseline_probes:usize,
    pub unknown_probes:usize,pub illegal:usize,pub rejected:BTreeMap<String,usize>,pub reason:String}
fn owner(s:&State)->Option<(usize,&Footballer)> {
    let mut owners=s.contact_context.restarts.iter().enumerate().filter(|(_,r)|(0..=10).contains(&r.ball_slot));
    let (side,r)=owners.next()?;if owners.next().is_some(){return None;}
    let id=side as u32*100+r.ball_slot as u32+1;
    s.scene.players.iter().find(|p|p.id==id && !p.wall && p.team as usize==side).map(|p|(side,p))
}
fn manage(s:&State,side:usize,field:u32)->Option<usize> {
    s.contact_context.restarts[side].roster.as_ref()?.active.iter().find(|m|m.field_id==field).map(|m|m.manage_id as usize)
}
fn lofted(s:&State,actor:&Footballer,recipient:usize)->Option<(bool,String,Vec<[u32;2]>)> {
    let side=actor.team as usize;
    let Some(man)=s.contact_context.restarts[side].roster.as_ref().and_then(|r|r.active.iter().find(|m|m.manage_id as usize==recipient))
        else{return None};
    let mut scene=s.scene.clone();scene.actor=actor.id;scene.action="lofted".into();scene.target=man.position;scene.receiver=Some(man.field_id);
    if !crate::play_calculator::legal(&scene).ok()? {
        return Some((false,"Lofted delivery is not legal in this setup".into(),vec![]));
    }
    match crate::movement::forecast(&scene,&s.draw_snapshot,&s.contact_context) {
        Err(_)=>None,
        Ok(f)=>{
            let owned=f.ball_owner.and_then(|id|f.contact_context.restarts[side].roster.as_ref()
                .and_then(|r|r.active.iter().find(|m|m.field_id==id)).map(|m|m.manage_id as usize))==Some(recipient);
            Some((f.success && owned,f.outcome,f.stages.iter().filter_map(|s|s.rolls).collect()))
        }
    }
}
fn bonus(class:&str,side:usize,tile:[f32;2])->bool {
    let p=if side==0 {[tile[1] as i32,tile[0] as i32]}else{[11-tile[1] as i32,6-tile[0] as i32]};
    crate::match_attributes::class_zone(&class.to_lowercase(),side as u8,p)
}
pub fn propose(initial:&State,parent:&Strategy,limit:usize)->Result<Report> {
    let mut report=Report{proposals:vec![],inspected:0,deployment_limit:8,action_probes:0,
        probes_per_deployment:3,baseline_probes:0,unknown_probes:0,illegal:0,rejected:BTreeMap::new(),
        reason:"At most eight carrier moves using opponent threat cells and adjacent legal cells; three lofted receivers per deployment, then at most two full-plan hypotheses".into()};
    if limit==0{return Ok(report);}
    let before=simulation_search::deploy(initial,parent)?;let side=simulation_search::human_side(&before)?;
    let Some((ball_side,old))=owner(&before) else{report.reason="No unique opening owner".into();return Ok(report)};
    if ball_side!=side {report.reason="Opponent has opening possession; no first-half carrier trial".into();return Ok(report);}
    if old.is_goalkeeper(){report.reason="Do not relocate the starting goalkeeper for this trial".into();return Ok(report);}
    let moved=manage(&before,side,old.id).ok_or("Missing opening carrier identity")?;
    let baseline=formation_matchup::assess(&before)?;let lineup=simulation_search::current_lineup(&before)?;
    let from=lineup.iter().find(|p|p.manage_id==moved).ok_or("Missing opening carrier placement")?.placement;
    let threats=crate::formation_counterplay::skill_targets(&baseline);
    let mut targets=threats.iter().copied().map(|tile|(true,tile)).collect::<Vec<_>>();
    for dx in [-1.,0.,1.] {for dy in [-1.,0.,1.] {
        if dx!=0. || dy!=0. {targets.push((false,[from[0]+dx,from[1]+dy]));}
    }}
    let mut seen=BTreeSet::new();
    targets.retain(|(_,p)|crate::formation_placement::position(*p,0.).is_ok_and(|p|p.role!=0)
        && !lineup.iter().any(|q|q.placement==*p) && seen.insert([p[0] as i32,p[1] as i32]));
    let distance=|t:[f32;2]|(t[0]-from[0]).abs()+(t[1]-from[1]).abs();
    targets.sort_by(|(ta,a),(tb,b)|tb.cmp(ta).then_with(||bonus(&old.class,side,*b).cmp(&bonus(&old.class,side,*a)))
        .then_with(||distance(*a).total_cmp(&distance(*b))).then_with(||a[0].total_cmp(&b[0])).then_with(||a[1].total_cmp(&b[1])));
    let unchanged=serde_json::to_vec(&(&before.draw_snapshot,&before.contact_context.campaign_generator,&before.native_ai_snapshot,
        &before.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())?;
    let mut prior=BTreeMap::new();let mut accepted=Vec::<(Proposal,Assessment)>::new();
    for (_,to) in targets.into_iter().take(report.deployment_limit) {
        report.inspected+=1;let mut strategy=parent.clone();let mut fixed=lineup.clone();
        fixed.iter_mut().find(|p|p.manage_id==moved).unwrap().placement=to;
        strategy.lineup=Some(fixed);strategy.edits.clear();
        let after=match simulation_search::deploy(initial,&strategy) {Ok(s)=>s,Err(error)=>{
            report.illegal+=1;*report.rejected.entry(error).or_default()+=1;continue;}};
        if unchanged!=serde_json::to_vec(&(&after.draw_snapshot,&after.contact_context.campaign_generator,&after.native_ai_snapshot,
            &after.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())? {
            return Err("Kickoff trial changed entry RNG or opponent".into());
        }
        let Some((next_side,next))=owner(&after) else{continue};
        if next_side!=side {continue;}
        let next_id=manage(&after,side,next.id).ok_or("Missing revised opening owner")?;
        if next_id==moved {*report.rejected.entry("Carrier unchanged".into()).or_default()+=1;continue;}
        let progress=|p:&Footballer|if side==0 {p.x-next.x}else{next.x-p.x};
        let mut receivers=after.scene.players.iter().filter(|p|p.team as usize==side && !p.wall && p.id!=next.id
            && progress(p)>=0 && (2..=5).contains(&(p.x-next.x).abs().max((p.y-next.y).abs()))).collect::<Vec<_>>();
        receivers.sort_by_key(|p|(std::cmp::Reverse(progress(p)),p.id));
        let mut deliveries=vec![];
        for receiver in receivers.into_iter().take(report.probes_per_deployment) {
            let id=manage(&after,side,receiver.id).ok_or("Missing delivery recipient")?;
            report.action_probes+=1;
            let Some((success,outcome,draws))=lofted(&after,next,id) else {report.unknown_probes+=1;continue;};
            if !success {continue;}
            let baseline_result=prior.entry(id).or_insert_with(||{
                report.baseline_probes+=1;let result=lofted(&before,old,id);
                if result.is_none(){report.unknown_probes+=1;}result
            });
            let Some(baseline_result)=baseline_result else{continue;};
            if baseline_result.0 {continue;}
            deliveries.push(Delivery{receiver:id,receiver_name:receiver.name.clone(),position:[receiver.x,receiver.y],
                progress:progress(receiver),baseline:baseline_result.1.clone(),outcome,draws});
        }
        if deliveries.is_empty(){*report.rejected.entry("No newly successful opening delivery".into()).or_default()+=1;continue;}
        let assessment=formation_matchup::assess(&after)?;
        strategy.label=format!("{} / open {} delivery by relocating {}",parent.label,next.name,old.name);
        accepted.push((Proposal{strategy,moved,moved_name:old.name.clone(),from,to,
            carrier_before:moved,carrier_after:next_id,carrier_name:next.name.clone(),deliveries,
            bonus_after:bonus(&old.class,side,to),shape_before:baseline.shape,shape_after:assessment.shape},assessment));
    }
    accepted.sort_by(|(a,ma),(b,mb)|{
        let progress=|p:&Proposal|p.deliveries.iter().map(|d|d.progress).max().unwrap_or(0);
        progress(b).cmp(&progress(a)).then_with(||ma.compare(mb)).then(b.deliveries.len().cmp(&a.deliveries.len()))
            .then(b.bonus_after.cmp(&a.bonus_after)).then_with(||distance(a.to).total_cmp(&distance(b.to)))
            .then_with(||a.to[0].total_cmp(&b.to[0])).then_with(||a.to[1].total_cmp(&b.to[1]))
    });
    report.proposals=accepted.into_iter().take(limit.min(2)).map(|(p,_)|p).collect();Ok(report)
}

#[derive(Clone,Serialize)]
pub struct WingPair {
    pub strategy:Strategy,pub winger:usize,pub winger_name:String,pub winger_from:[f32;2],pub winger_to:[f32;2],
    pub provider:usize,pub provider_name:String,pub provider_from:[f32;2],pub provider_to:[f32;2],pub opening_run_to:[i32;2],
}
#[derive(Serialize)]
pub struct WingPairs {pub proposals:Vec<WingPair>,pub inspected:usize,pub illegal:usize,pub rejected:BTreeMap<String,usize>}
/// Native first-kicker ranking makes depth-five midfielders eligible ahead of
/// depth-six providers. Couple the flank repair with the central relocation;
/// moving a winger alone does not establish an improved opening.
pub fn propose_wing_pair(initial:&State,parent:&Strategy,limit:usize)->Result<WingPairs> {
    let mut out=WingPairs{proposals:vec![],inspected:0,illegal:0,rejected:BTreeMap::new()};
    if limit==0{return Ok(out);}
    let before=simulation_search::deploy(initial,parent)?;let side=simulation_search::human_side(&before)?;
    let Some((ball_side,old))=owner(&before) else{return Ok(out)};
    if ball_side!=side || !matches!(old.class.as_str(),"MF"|"CM") || before.contact_context.ball_head || before.contact_context.ball_hand {return Ok(out);}
    let carrier=manage(&before,side,old.id).ok_or("Missing wing-kickoff provider")?;
    let lineup=simulation_search::current_lineup(&before)?;
    let from=lineup.iter().find(|p|p.manage_id==carrier).ok_or("Missing wing-kickoff provider position")?.placement;
    if from[1]!=5. {return Ok(out);}
    let roster=before.contact_context.restarts[side].roster.as_ref().ok_or("Missing wing-kickoff roster")?;
    let streams=|s:&State|serde_json::to_vec(&(&s.draw_snapshot,&s.contact_context.campaign_generator,&s.native_ai_snapshot,
        &s.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string());
    let original_streams=streams(&before)?;
    let mut seen=BTreeSet::new();
    for candidate in &lineup {
        if out.inspected>=2 || out.proposals.len()>=limit.min(2) {break;}
        let class=crate::formation_analysis::class_name(&roster.players[candidate.manage_id])?;
        if !matches!(class.as_str(),"lm"|"rm") || roster.players[candidate.manage_id].required("class_star")?.number()?<2.
            || bonus(&class,side,candidate.placement) || !(2. ..=4.).contains(&candidate.placement[0])
            || crate::formation_placement::position(candidate.placement,0.)?.role!=2 {continue;}
        let to=[if class=="lm" {0.}else{6.},from[1]];
        if lineup.iter().any(|p|p.manage_id!=candidate.manage_id && p.placement==to)
            || (bonus(&old.class,side,from) && !bonus(&old.class,side,candidate.placement)) {continue;}
        out.inspected+=1;
        let mut strategy=parent.clone();let mut fixed=lineup.clone();
        fixed.iter_mut().find(|p|p.manage_id==carrier).unwrap().placement=candidate.placement;
        fixed.iter_mut().find(|p|p.manage_id==candidate.manage_id).unwrap().placement=to;
        strategy.lineup=Some(fixed);strategy.edits.clear();
        let after=match simulation_search::deploy(initial,&strategy) {Ok(s)=>s,Err(error)=>{
            out.illegal+=1;*out.rejected.entry(error).or_default()+=1;continue;}};
        if streams(&after)?!=original_streams {return Err("Wing kickoff changed opponent or entry RNG".into());}
        let actual=simulation_search::current_lineup(&after)?;
        if !actual.iter().any(|p|p.manage_id==carrier && p.placement==candidate.placement)
            || !actual.iter().any(|p|p.manage_id==candidate.manage_id && p.placement==to) {
            *out.rejected.entry("Native preparation did not retain paired positions".into()).or_default()+=1;continue;
        }
        let Some((new_side,wing))=owner(&after) else{continue};
        if new_side!=side || manage(&after,side,wing.id)!=Some(candidate.manage_id) || !bonus(&class,side,to) {
            *out.rejected.entry("Natural winger is not the native opening owner".into()).or_default()+=1;continue;
        }
        let target=[wing.x+if side==0 {3}else{-3},wing.y];
        let mut run=after.scene.clone();run.actor=wing.id;run.action="flankrun".into();run.target=target;run.receiver=None;
        if !crate::play_calculator::legal(&run)? {
            *out.rejected.entry("Visible opposing formation prevents the opening run".into()).or_default()+=1;continue;
        }
        let key=simulation_search::key(&strategy)?;if !seen.insert(key){continue;}
        strategy.label=format!("{} / wing kickoff for {} with {} central",parent.label,wing.name,old.name);
        out.proposals.push(WingPair{strategy,winger:candidate.manage_id,winger_name:wing.name.clone(),winger_from:candidate.placement,winger_to:to,
            provider:carrier,provider_name:old.name.clone(),provider_from:from,provider_to:candidate.placement,opening_run_to:target});
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state()->State {serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap()}
    fn strategy()->Strategy {Strategy{label:"Kickoff research".into(),policy:Default::default(),objectives:Default::default(),
        management:Default::default(),talks:None,lineup:None,edits:vec![]}}
    #[test]
    fn actual_misplaced_winger_pair_preserves_streams_and_native_kicker_contract() {
        let frame:crate::match_checkpoint::Checkpoint=serde_json::from_str(include_str!("../../tests/fixtures/gornik-wing-kickoff-before.json")).unwrap();
        let s=frame.restore().unwrap();let before=crate::match_checkpoint::state_digest(&s).unwrap();
        let empty=propose_wing_pair(&s,&strategy(),0).unwrap();assert_eq!(empty.inspected,0);
        let model=propose_wing_pair(&s,&strategy(),1).unwrap();assert_eq!(model.proposals.len(),1);assert!(model.inspected<=2);
        let p=&model.proposals[0];assert_eq!((p.winger,p.provider),(12,13));assert_eq!(p.winger_to,[0.,5.]);assert_eq!(p.provider_to,[3.,6.]);
        let next=simulation_search::deploy(&s,&p.strategy).unwrap();let (side,carrier)=owner(&next).unwrap();assert_eq!(manage(&next,side,carrier.id),Some(p.winger));
        assert!(propose_wing_pair(&s,&p.strategy,1).unwrap().proposals.is_empty(),"An already repaired setup is not proposed again");
        assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
    }
    #[test]
    fn disabled_and_opposing_possession_spend_no_deployments_or_action_probes() {
        let mut s=state();let p=strategy();let empty=propose(&s,&p,0).unwrap();
        assert_eq!((empty.inspected,empty.action_probes,empty.baseline_probes),(0,0,0));
        s.contact_context.restarts[0].ball_slot=-1;s.contact_context.restarts[1].ball_slot=0;
        let before=crate::match_checkpoint::state_digest(&s).unwrap();
        let empty=propose(&s,&p,2).unwrap();assert_eq!(empty.inspected,0);assert!(empty.proposals.is_empty());
        assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
    }
    #[test]
    fn proposals_are_bounded_carrier_changes_with_real_new_deliveries() {
        let s=state();let before=crate::match_checkpoint::state_digest(&s).unwrap();
        let report=propose(&s,&strategy(),2).unwrap();
        assert!(report.inspected<=8 && report.action_probes<=24 && report.baseline_probes<=11);
        assert!(report.proposals.len()<=2);
        for p in report.proposals {
            assert_ne!(p.carrier_before,p.carrier_after);assert!(!p.deliveries.is_empty());
            let deployed=simulation_search::deploy(&s,&p.strategy).unwrap();
            let (side,carrier)=owner(&deployed).unwrap();assert_eq!(manage(&deployed,side,carrier.id),Some(p.carrier_after));
            for d in p.deliveries {assert!(lofted(&deployed,carrier,d.receiver).unwrap().0);}
        }
        assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
    }
}
