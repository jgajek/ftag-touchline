//! Research-only shortcuts of observed uncontested delivery chains.
//! Static foot-possession routes are hypotheses, not sequential legal plays.
use crate::{format::Result,simulation::State,simulation_adversarial::Strategy,simulation_search,
 formation_matchup::{self,Assessment},formation_progression::{self,DeliveryNetwork}};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet,VecDeque};
const CHECKS:usize=16;
#[derive(Clone,Serialize)]
pub struct Gain {pub manage_id:usize,pub name:String,pub before:usize,pub after:usize}
#[derive(Clone,Serialize)]
pub struct Proposal {pub strategy:Strategy,pub manage_id:usize,pub name:String,pub from:[f32;2],pub to:[f32;2],
 pub gains:Vec<Gain>,pub lengthened:Vec<Gain>,pub lost_uncontested_targets:Vec<usize>,pub lost_uncontested_links:Vec<formation_progression::DeliveryLink>,
 pub bonus_before:bool,pub bonus_after:bool,pub shape_before:[usize;4],pub shape_after:[usize;4],
 pub opponent_openings_before:Vec<formation_matchup::Opening>,pub opponent_openings_after:Vec<formation_matchup::Opening>}
#[derive(Serialize)]
pub struct Report {pub proposals:Vec<Proposal>,pub inspected:usize,pub comparison_limit:usize,pub candidates:usize,
 pub illegal:usize,pub rejected:BTreeMap<String,usize>,pub reason:String}
fn paths(state:&State,network:&DeliveryNetwork)->Result<BTreeMap<usize,Vec<usize>>> {
 let side=simulation_search::human_side(state)?;
 let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing buildup identities")?;
 let keeper=state.scene.players.iter().filter(|p|p.team as usize==side && !p.wall)
  .find(|p|state.contact_context.players.get(&p.id).and_then(|n|n.role.as_deref()).map_or_else(||p.is_goalkeeper(),|r|r=="gk"))
  .ok_or("Missing buildup goalkeeper")?;
 let root=roster.active.iter().find(|p|p.field_id==keeper.id).ok_or("Missing buildup goalkeeper identity")?.manage_id as usize;
 let mut edges=BTreeMap::<usize,Vec<usize>>::new();
 for link in &network.uncontested_links {edges.entry(link.source_manage_id).or_default().push(link.receiver_manage_id);}
 for values in edges.values_mut(){values.sort();values.dedup();}
 let mut paths=BTreeMap::from([(root,vec![root])]);let mut queue=VecDeque::from([root]);
 while let Some(a)=queue.pop_front(){for &b in edges.get(&a).into_iter().flatten(){
  if !paths.contains_key(&b){let mut path=paths[&a].clone();path.push(b);paths.insert(b,path);queue.push_back(b);}
 }}
 Ok(paths)
}
fn bonus(roster:&crate::roster::Capture,id:usize,side:usize,tile:[f32;2])->Result<bool> {
 let p=&roster.players[id];let at=if side==0 {[tile[1] as i32,tile[0] as i32]}else{[11-tile[1] as i32,6-tile[0] as i32]};
 Ok(p.required("class_star")?.number()?>=2. && crate::match_attributes::class_zone(&crate::formation_analysis::class_name(p)?,side as u8,at))
}
fn distance(a:[f32;2],b:[f32;2])->i32 {((a[0]-b[0]).abs()+(a[1]-b[1]).abs()) as i32}
pub fn propose(initial:&State,parent:&Strategy,limit:usize)->Result<Report> {
 let mut report=Report{proposals:vec![],inspected:0,comparison_limit:CHECKS,candidates:0,illegal:0,rejected:BTreeMap::new(),
  reason:"Shortcut a four-or-more-pass uncontested delivery chain by repositioning one intermediate player; retain at most sixteen native deployments, no action forecasts".into()};
 if limit==0{return Ok(report);}
 let before=simulation_search::deploy(initial,parent)?;let side=simulation_search::human_side(&before)?;
 let baseline=formation_matchup::assess(&before)?;let delivery=formation_progression::analyse_delivery(&before,&baseline.ordinary_shots)?;
 let range=formation_progression::analyse(&before,&baseline.ordinary_shots)?.ordinary_pass_range as f32;
 let oldpaths=paths(&before,&delivery)?;let lineup=simulation_search::current_lineup(&before)?;
 let roster=before.contact_context.restarts[side].roster.as_ref().ok_or("Missing buildup squad")?;
 let fixed=lineup.iter().map(|p|(p.manage_id,p)).collect::<BTreeMap<_,_>>();
 let mut potential=vec![];let mut seen=BTreeSet::new();
 // A four-node chain a-b-c-d can be shortened to a-m-d by relocating b or c.
 // Intersect the two native pass-range boxes before inspecting any deployment.
 for target in &delivery.from_goalkeeper {
  let Some(path)=oldpaths.get(&target.manage_id).filter(|p|p.len()>4) else{continue;};
  for nodes in path.windows(4){
   let a=fixed.get(&nodes[0]).ok_or("Missing buildup source")?.placement;
   let d=fixed.get(&nodes[3]).ok_or("Missing buildup destination")?.placement;
   let bounds=[[a[0].max(d[0])-range,a[0].min(d[0])+range],[a[1].max(d[1])-range,a[1].min(d[1])+range]];
   if bounds.iter().any(|b|b[0]>b[1]){continue;}
   for &id in &nodes[1..3] {
    let old=fixed.get(&id).ok_or("Missing buildup intermediate")?;
    let mut tiles=vec![];
    // This is a tiny geometric constraint enumeration, not formation replay.
    for width in 0..=6 {for depth in 1..=7 {
     let tile=[width as f32,depth as f32];
     if (0..2).any(|i|tile[i]<bounds[i][0] || tile[i]>bounds[i][1])
      || lineup.iter().any(|p|p.placement==tile)
      || !crate::formation_placement::position(tile,0.).is_ok_and(|p|p.role==1 || p.role==2){continue;}
     tiles.push((!bonus(roster,id,side,tile)?,distance(old.placement,tile),width,depth));
    }}
    tiles.sort();
    for (no_bonus,moved,width,depth) in tiles.into_iter().take(2){
     if seen.insert((id,width,depth)){potential.push((no_bonus,moved,id,[width as f32,depth as f32]));}
    }
   }
  }
 }
 potential.sort_by_key(|(no_bonus,moved,id,t)|(*no_bonus,*moved,*id,t[0] as i32,t[1] as i32));report.candidates=potential.len();
 let original=serde_json::to_vec(&(&before.draw_snapshot,&before.native_ai_snapshot,&before.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())?;
 let mut candidates=Vec::<(Proposal,Assessment)>::new();
 for (_,_,id,tile) in potential.into_iter().take(CHECKS) {
  report.inspected+=1;let old=fixed[&id];let mut strategy=parent.clone();let mut nextlineup=lineup.clone();
  nextlineup.iter_mut().find(|p|p.manage_id==id).unwrap().placement=tile;strategy.lineup=Some(nextlineup);strategy.edits.clear();
  let after=match simulation_search::deploy(initial,&strategy){Ok(s)=>s,Err(error)=>{
   report.illegal+=1;*report.rejected.entry(error).or_default()+=1;continue;
  }};
  if original!=serde_json::to_vec(&(&after.draw_snapshot,&after.native_ai_snapshot,&after.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string())? {
   return Err("Buildup proposal changed opponent preparation or match RNG".into());
  }
  let assessment=formation_matchup::assess(&after)?;let next=formation_progression::analyse_delivery(&after,&assessment.ordinary_shots)?;
  let mut gains=vec![];let mut lengthened=vec![];let mut lost=vec![];
  for target in &delivery.from_goalkeeper {
   if let Some(oldhops)=target.uncontested_hops {
    match next.from_goalkeeper.iter().find(|p|p.manage_id==target.manage_id).and_then(|p|p.uncontested_hops){
     Some(hops) if hops<oldhops=>gains.push(Gain{manage_id:target.manage_id,name:target.name.clone(),before:oldhops,after:hops}),
     Some(hops) if hops>oldhops=>lengthened.push(Gain{manage_id:target.manage_id,name:target.name.clone(),before:oldhops,after:hops}),
     None=>lost.push(target.manage_id),_=>{},
    }
   }
  }
  if gains.is_empty(){*report.rejected.entry("No shorter native uncontested delivery chain".into()).or_default()+=1;continue;}
  let name=roster.players[id].required("name")?.text().unwrap_or("Player").to_string();
  strategy.label=format!("{} / shorten buildup through {name}",parent.label);
  let proposal=Proposal{strategy,manage_id:id,name,from:old.placement,to:tile,gains,lengthened,lost_uncontested_targets:lost,
   lost_uncontested_links:next.lost_uncontested_links(&delivery),bonus_before:bonus(roster,id,side,old.placement)?,bonus_after:bonus(roster,id,side,tile)?,
   shape_before:baseline.shape,shape_after:assessment.shape,opponent_openings_before:baseline.opponent_openings.clone(),opponent_openings_after:assessment.opponent_openings.clone()};
  candidates.push((proposal,assessment));
 }
 candidates.sort_by(|(a,ma),(b,mb)|a.lost_uncontested_targets.len().cmp(&b.lost_uncontested_targets.len())
  .then(a.lengthened.len().cmp(&b.lengthened.len()))
  .then_with(||b.gains.len().cmp(&a.gains.len())).then_with(||ma.compare(mb))
  .then_with(||b.bonus_after.cmp(&a.bonus_after)).then_with(||distance(a.from,a.to).cmp(&distance(b.from,b.to)))
  .then(a.manage_id.cmp(&b.manage_id)));
 report.proposals=candidates.into_iter().take(limit.min(2)).map(|(p,_)|p).collect();Ok(report)
}
