//! Bounded mixed ground/lofted pass-and-shot probes at immutable, exactly replayed human turn roots.
use ftag_editor::{editor::Session,simulation::{self,State,Rules,FirstDecision},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 match_checkpoint,movement,match_policy::{self,Policy,Clubs}};
use serde::{Deserialize,Serialize};use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Replay {event_index:usize,before_digest:String,after_digest:String,expected_events:serde_json::Value,choice:Option<FirstDecision>}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,replay:Vec<Replay>,targets:Vec<usize>}
#[derive(Serialize)]struct Probe {path:Vec<FirstDecision>,score:[f32;2],owner:Option<u32>,outcome:String,failure:Option<String>,final_digest:Option<String>}
#[derive(Serialize)]struct Root {event_index:usize,digest:String,side:usize,points:f32,original:match_policy::Advice,
 attempts:usize,native_replays:usize,probes:Vec<Probe>,scoring_lines:Vec<usize>,source_unchanged:bool}
fn owner(state:&State,side:usize)->Option<u32> {
 if state.contact_context.ball_head || state.contact_context.ball_hand || state.contact_context.restarts[1-side].ball_slot>=0 {return None;}
 let r=&state.contact_context.restarts[side];let slot=usize::try_from(r.ball_slot).ok()?;
 r.roster.as_ref()?.active.get(slot).map(|p|p.field_id)
}
fn ready(state:&State,side:usize)->bool {state.contact_context.active_team() as usize==side && state.contact_context.restarts[side].turns_remaining>0. && owner(state,side).is_some() && state.contact_context.restarts.iter().all(|r|r.phase.is_none())}
fn passes(state:&State,side:usize,second:bool)->Result<Vec<(FirstDecision,u32)>,String> {
 let Some(actor)=owner(state,side) else{return Ok(vec![])};
 let routes=movement::ground_routes(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?;
 let shots=movement::precision_routes(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?;
 let value=|id|shots.iter().find(|s|s.actor==id && s.can_beat_contest_floors).map(|s|s.rolls[1]);
 let players=state.scene.players.iter().filter(|p|p.team as usize==side && !p.wall
  && !state.contact_context.players.get(&p.id).is_some_and(|p|p.unavailable || p.injured || p.card==2)).collect::<Vec<_>>();
 let mut edges=routes.iter().filter(|r|r.can_beat_contest_floors).map(|r|(r.actor,r.receiver,r.target,"pass",r.uncontested)).collect::<Vec<_>>();
 // Installed ordinary lofted delivery: distance 2..=5, automatic recipient.
 // No on-target, interception or offside success is inferred before execution.
 for a in &players {for b in &players {
  if a.id==b.id {continue;}let d=(a.x-b.x).abs().max((a.y-b.y).abs());
  let keeper=b.goalkeeper.unwrap_or(matches!(b.class.as_str(),"GK"|"G"));let own=if side==0 {0}else{11};let inner=if side==0 {1}else{10};
  if !(2..=5).contains(&d) || keeper && ([b.x,b.y]==[own,3] || b.x==inner && (2..=4).contains(&b.y)) {continue;}
  edges.push((a.id,b.id,[b.x,b.y],"lofted",false));
 }}
 let mut candidates=edges.iter().filter(|r|r.0==actor).filter_map(|r|{
  let best=if second {value(r.1)}else{value(r.1).into_iter().chain(edges.iter().filter(|p|p.0==r.1).filter_map(|p|value(p.1))).max()};
  best.map(|best|(best,r))
 }).collect::<Vec<_>>();
 candidates.sort_by(|a,b|b.0.cmp(&a.0).then_with(||b.1.4.cmp(&a.1.4)).then(a.1.1.cmp(&b.1.1)).then(a.1.3.cmp(b.1.3)));
 // Preserve two recipient identities and both available delivery types.
 // At most four first deliveries and four second deliveries reach execution.
 let mut recipients=vec![];let mut selected=vec![];
 for (_,r) in candidates {
  if !recipients.contains(&r.1) {if recipients.len()==2 {continue;}recipients.push(r.1);}
  selected.push((FirstDecision::Play{actor,action:r.3.into(),target:r.2,receiver:None},r.1));
 }
 Ok(selected)
}
fn attempt(state:&State,path:Vec<FirstDecision>,rules:&Rules,side:usize,root:&mut Root)->Result<Option<State>,String> {
 if root.attempts>=64 {return Ok(None);}root.attempts+=1;
 let frozen=match_checkpoint::state_digest(state)?;
 let result=simulation::run_with_first_decision(state,rules,path.last().unwrap());
 if frozen!=match_checkpoint::state_digest(state)? {return Err("Delivery probe mutated branch input".into());}
 let next=match result {
  Err(e)=>{root.probes.push(Probe{path,score:simulation::score(state),owner:owner(state,side),outcome:"Unavailable operation".into(),failure:Some(e),final_digest:None});return Ok(None);},
  Ok(r)=>r,
 };
 root.native_replays+=next.replays;
 let valid=next.failure.is_none() && !next.events.is_empty() && next.events.iter().all(|e|e.team==0);
 let failure=next.failure.as_ref().map(|f|f.message.clone()).or_else(||(!valid).then(||"No isolated human operation".into()));
 let index=root.probes.len();
 if valid && next.score[0]>simulation::score(state)[0] {root.scoring_lines.push(index);}
 root.probes.push(Probe{path,score:next.score,owner:owner(&next.state,side),outcome:next.events.last().map_or_else(||next.stop.clone(),|e|e.step.outcome.clone()),failure,final_digest:Some(match_checkpoint::state_digest(&next.state)?)});
 Ok(valid.then_some(next.state))
}
fn shots(state:&State,path:&[FirstDecision],rules:&Rules,root:&mut Root)->Result<(),String> {
 if !ready(state,root.side) {return Ok(());}let actor=owner(state,root.side).unwrap();
 let at=state.scene.players.iter().find(|p|p.id==actor && p.team as usize==root.side).ok_or("Missing shot actor")?;
 let goal=[if root.side==0 {11}else{0},3];let distance=(at.x-goal[0]).abs().max((at.y-goal[1]).abs());
 if !(1..=4).contains(&distance) {return Ok(());}
 for action in ["precision","power"] {
  let mut p=path.to_vec();p.push(FirstDecision::Play{actor,action:action.into(),target:goal,receiver:None});attempt(state,p,rules,root.side,root)?;
 }
 Ok(())
}
fn inspect(state:&State,strategy:&Strategy,event_index:usize)->Result<Root,String> {
 let frozen=match_checkpoint::state_digest(state)?;let side=simulation_search::human_side(state)?;
 if !ready(state,side) {return Err("Declared root is not an ordinary human foot-possession turn".into());}
 let text=|side:usize,key:&str|state.contact_context.restarts[side].roster.as_ref().and_then(|r|r.team_fields.iter().find(|(k,_)|k==key)).and_then(|(_,v)|match v.as_value(){ftag_editor::roster::Value::Text(s)=>Some(s.as_str()),_=>None}).unwrap_or("Unknown").to_string();
 let clubs=Clubs{human:text(side,"name"),opponent:text(1-side,"name"),human_country:Some(text(side,"country")),opponent_country:Some(text(1-side,"country"))};
 let policy=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
 let original=match_policy::evaluate(&state.scene,&state.draw_snapshot,&state.contact_context,&policy,&clubs,state.native_ai_snapshot.as_ref().ok_or("Missing native AI")?,state.zero_time_passes<2)?;
 let mut root=Root{event_index,digest:frozen.clone(),side,points:state.contact_context.restarts[side].turns_remaining,original,attempts:0,native_replays:0,probes:vec![],scoring_lines:vec![],source_unchanged:false};
 let mut rules=Rules{max_decisions:1,..Default::default()};strategy.configure_rules(&mut rules);
 shots(state,&[],&rules,&mut root)?;
 for (first,receiver) in passes(state,side,false)? {
  let Some(a)=attempt(state,vec![first.clone()],&rules,side,&mut root)? else{continue;};
  if owner(&a,side)!=Some(receiver) || !ready(&a,side) {continue;}
  shots(&a,&[first.clone()],&rules,&mut root)?;
  for (second,receiver) in passes(&a,side,true)? {
   let Some(b)=attempt(&a,vec![first.clone(),second.clone()],&rules,side,&mut root)? else{continue;};
   if owner(&b,side)==Some(receiver) {shots(&b,&[first.clone(),second],&rules,&mut root)?;}
  }
 }
 root.source_unchanged=frozen==match_checkpoint::state_digest(state)?;if !root.source_unchanged {return Err("Macro probe mutated root".into());}Ok(root)
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let source=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&source,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let mut current=simulation_search::deploy(&initial,&i.strategy)?;let mut rules=Rules{max_decisions:1,..Default::default()};i.strategy.configure_rules(&mut rules);let mut roots=vec![];
 for e in i.replay {
  if match_checkpoint::state_digest(&current)?!=e.before_digest {return Err("Immutable replay before-digest changed".into());}
  if i.targets.contains(&e.event_index) {roots.push(inspect(&current,&i.strategy,e.event_index)?);}
  let next=match e.choice {Some(c)=>simulation::run_with_first_decision(&current,&rules,&c)?,None=>simulation::run(&current,&rules)?};
  if next.failure.is_some() || serde_json::to_value(&next.events).map_err(|e|e.to_string())?!=e.expected_events || match_checkpoint::state_digest(&next.state)?!=e.after_digest {return Err("Immutable chosen event replay changed".into());}
  current=next.state;
 }
 if roots.len()!=i.targets.len() || source.save.bytes!=bytes || std::fs::read(&i.source.path).map_err(|e|e.to_string())?!=bytes {return Err("Missing declared root or changed source".into());}
 println!("{}",serde_json::to_string(&roots).map_err(|e|e.to_string())?);Ok(())
}
