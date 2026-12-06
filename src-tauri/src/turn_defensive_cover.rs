//! Review coordinated cover as complete scripts, before judging either move.
//! Geometry proposes a few layouts; the captured native reply decides safety.
use super::*;
const REPLY_LIMIT:usize=8;
const LAYOUTS:usize=12;
#[derive(Default)]
pub(super) struct Work {pub human_replays:usize,pub trials:usize}
fn distance(a:[i32;2],b:[i32;2])->i32 {(a[0]-b[0]).abs().max((a[1]-b[1]).abs())}
fn defenders(root:&Node,human:u8,target:[i32;2])->Vec<u32>{
 let mut candidates:Vec<_>=root.scene.players.iter().filter(|p|p.team==human&&!p.wall&&!p.is_goalkeeper()
  && (matches!(p.class.as_str(),"D"|"DF"|"CD"|"SW"|"LD"|"RD")||crate::crossing::head_level(p)>0)
  && root.owner!=Some(p.id)
  && root.context.players.get(&p.id).is_some_and(|m|!m.injured&&m.card!=2&&(!m.unavailable||point(p)==target))
  && (point(p)==target || crate::movement_range::in_range(p,target,false)
   && !root.scene.players.iter().any(|q|!q.wall&&point(q)==target))).collect();
 candidates.sort_by(|a,b|distance(point(a),target).cmp(&distance(point(b),target))
  .then_with(||crate::play_calculator::effective_attributes(b,&root.scene.weather)[2]
   .total_cmp(&crate::play_calculator::effective_attributes(a,&root.scene.weather)[2])).then(a.id.cmp(&b.id)));
 candidates.into_iter().take(4).map(|p|p.id).collect()
}
fn scripts(root:&Node,human:u8)->Vec<Vec<Scene>>{
 let front=if human==0 {1}else{10};let back=if human==0 {2}else{9};
 let patterns=[[[front,2],[front,4]],[[front,2],[front,3]],[[front,3],[front,4]],
  [[back,2],[back,4]],[[front,2],[back,4]],[[back,2],[front,4]]];
 let mut scripts=vec![];let mut seen=BTreeSet::new();
 for (pattern,targets) in patterns.into_iter().enumerate() {
  let mut pairs=vec![];
  for a in defenders(root,human,targets[0]){for b in defenders(root,human,targets[1]){if a!=b {
   let cost=[a,b].into_iter().zip(targets).map(|(id,t)|distance(point(root.scene.players.iter().find(|p|p.id==id).unwrap()),t)).sum::<i32>();
   let cover_loss=[a,b].into_iter().filter(|id|root.scene.players.iter().find(|p|p.id==*id).is_some_and(|p|p.x==back&&(2..=4).contains(&p.y))).count();
   let strength=[a,b].into_iter().map(|id|crate::play_calculator::effective_attributes(root.scene.players.iter().find(|p|p.id==id).unwrap(),&root.scene.weather)[2]).sum::<f64>();
   pairs.push((cost,cover_loss,strength,a,b));
  }}}
  pairs.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(||b.2.total_cmp(&a.2)).then((a.3,a.4).cmp(&(b.3,b.4))));
  let mut selected=pairs.first().copied().into_iter().collect::<Vec<_>>();
  // Keep rear-row coverage as well as the new front-row blockers. The
  // nearest defenders can be precisely the supporting players worth keeping.
  if pattern==0 {if let Some(p)=pairs.iter().min_by(|a,b|a.1.cmp(&b.1).then(a.0.cmp(&b.0)).then_with(||b.2.total_cmp(&a.2))) {
   if !selected.iter().any(|q|q.3==p.3&&q.4==p.4){selected.push(*p);}
  }}
  // Both action orders matter: movement and its RNG consumption can change
  // which pass, cross or other move the native AI chooses next.
  for (_,_,_,a,b) in selected {for reverse in [false,true]{
   let mut assignments=vec![(a,targets[0]),(b,targets[1])];if reverse {assignments.reverse();}
   let mut script=vec![];
   for (id,target) in assignments {
    if root.scene.players.iter().find(|p|p.id==id).is_some_and(|p|point(p)==target){continue;}
    let mut s=root.scene.clone();s.actor=id;s.action="move".into();s.target=target;s.receiver=None;script.push(s);
   }
   let key=script.iter().map(|s|(s.actor,s.target)).collect::<Vec<_>>();
   if !script.is_empty()&&seen.insert(key){scripts.push(script);}
  }}
 }
 scripts.truncate(LAYOUTS);scripts
}
pub(super) fn review(ranked:&mut Vec<Ranked>,root:&Node,human:u8,options:&Options,
 ai:Option<&crate::native_ai::Snapshot>,managed:Option<LivePolicy>)->Work {
 let mut work=Work::default();let Some(ai)=ai else{return work};
 if root.context.restarts.iter().any(|r|r.phase.is_some()) {return work;}
 sort_ranked(ranked,&root.context,human);
 let threatened=ranked.first().is_some_and(|(n,_,r)|scores(&n.context)[human as usize]==scores(&root.context)[human as usize]
  && r.as_ref().is_some_and(|r|r.native_ai.available&&r.native_ai.opponent_scores==Some(true)));
 if !threatened{return work;}
 let mut seen=ranked.iter().map(|(n,_,_)|simplify::key(&n.steps)).collect::<BTreeSet<_>>();
 // Separate fixed supplement: at most 36 human transitions and 96 native
 // operations. Small explicit budgets reduce the number of reviewed layouts.
 for script in scripts(root,human).into_iter().take((options.replay_budget/(3+REPLY_LIMIT)).min(LAYOUTS)) {
  let mut node=root.clone();let mut valid=true;
  for mut s in script {
   if node.complete {valid=false;break;}
   let (actor,target)=(s.actor,s.target);s=node.scene.clone();s.actor=actor;s.target=target;s.action="move".into();s.receiver=None;
   work.human_replays+=1;
   match advance(&node,Decision::Play(s),human,&root.context){Ok(next)=>node=next,Err(_)=>{valid=false;break;}}
  }
  if !valid||valuation::new_red_card(&node.context,&root.context,human){continue;}
  let Some(node)=simplify::finish(node,&root.context,human,&mut work.human_replays)else{continue};
  if node.steps.len()>options.max_actions||!seen.insert(simplify::key(&node.steps))
   || managed.is_some_and(|p|!p.allow_end_turn&&node.steps.first().is_some_and(|s|s.action=="end_turn")){continue;}
  work.trials+=1;
  let Some(reply)=reply::assess_native_bounded(&node,&root.context,human,options.priority,ai,Some(REPLY_LIMIT))else{continue};
  // An interrupted reply is not proof that a coordinated defense works.
  if reply.native_ai.available&&reply.native_ai.opponent_scores.is_some(){
   let value=reply.valuation.clone();ranked.push((node,value,Some(reply)));
  }
 }
 work
}
#[cfg(test)]
mod tests {
 use super::*;
 fn input(v:&serde_json::Value)->(Node,crate::native_ai::Snapshot){
  let mut context:Captured=serde_json::from_value(v["contact_context"].clone()).unwrap();
  if !v["execution_snapshot"].is_null(){let packet:crate::match_execution::Snapshot=serde_json::from_value(v["execution_snapshot"].clone()).unwrap();context=packet.restore(&context).unwrap();}
  let scene:Scene=serde_json::from_value(v["scene"].clone()).unwrap();
  (Node{owner:owner(&scene,&context).unwrap(),scene,context,snapshot:serde_json::from_value(v["draw_snapshot"].clone()).unwrap(),steps:vec![],score:0.,stop:None,complete:false},serde_json::from_value(v["native_ai_snapshot"].clone()).unwrap())
 }
 fn relocate(n:&mut Node,id:u32,at:[i32;2]){
  let p=n.scene.players.iter_mut().find(|p|p.id==id).unwrap();p.x=at[0];p.y=at[1];
  n.context.players.get_mut(&id).unwrap().position=at;
  let identity=n.context.restarts[p.team as usize].roster.as_mut().unwrap().active.iter_mut().find(|m|m.field_id==id).unwrap();identity.position=at;
  if let Some(rt)=identity.runtime.as_mut(){rt.values.put("p",crate::roster::Value::Vector(at.map(|x|x as f32).to_vec())).unwrap();}
 }
 fn fixture()->(Node,crate::native_ai::Snapshot){input(&serde_json::from_str(include_str!("../../tests/fixtures/coordinated-cross-defense.json")).unwrap())}
 fn ordinary(root:&Node,ai:&crate::native_ai::Snapshot)->Ranked{
  let mut cost=0;let end=simplify::finish(root.clone(),&root.context,1,&mut cost).unwrap();
  simplify::assess_with_ai(end,&root.context,1,Priority::Balanced,Some(ai))
 }
 #[test]
 fn reported_ground_pass_combination_is_defended_with_a_complete_native_reply(){
  let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/reported-pass-shot-defense.json")).unwrap();
  let (root,ai)=input(&v);let human=0;
  let mut cost=0;let end=simplify::finish(root.clone(),&root.context,human,&mut cost).unwrap();
  let baseline=simplify::assess_with_ai(end,&root.context,human,Priority::Win,Some(&ai));
  assert_eq!(baseline.2.as_ref().unwrap().native_ai.opponent_scores,Some(true));
  let before=crate::match_execution::fingerprint(&root.context).unwrap();
  let mut ranked=vec![baseline];let work=review(&mut ranked,&root,human,&Options::default(),Some(&ai),None);
  sort_ranked(&mut ranked,&root.context,human);
  assert!(work.trials>0);
  assert_eq!(ranked[0].2.as_ref().unwrap().native_ai.opponent_scores,Some(false),"{}",serde_json::to_string(&ranked.iter().map(|(n,_,r)|(&n.steps,r)).collect::<Vec<_>>()).unwrap());
  let full=evaluate_with_ai(&root.scene,&root.snapshot,&root.context,serde_json::from_value(v["options"].clone()).unwrap(),Some(&ai)).unwrap();
  let selected=&full.lines[0];assert_eq!(selected.opponent_reply.as_ref().unwrap().native_ai.opponent_scores,Some(false));
  let replayed=simplify::replay(&root,&selected.steps,&root.context,human,&mut cost).unwrap();
  let independent=reply::assess_native(&replayed,&root.context,human,Priority::Win,&ai).unwrap();
  assert_eq!(serde_json::to_value(&independent.example).unwrap(),serde_json::to_value(&selected.opponent_reply.as_ref().unwrap().example).unwrap());
  assert_eq!(before,crate::match_execution::fingerprint(&root.context).unwrap());
 }
 #[test]
 fn exact_reported_position_replays_the_goal_and_recovers_the_users_double_cover(){
  let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/reported-cross-defense.json")).unwrap();
  let (root,ai)=input(&v);let before=serde_json::to_vec(&(&root.scene,&root.snapshot,&root.context,crate::match_execution::Snapshot::capture(&root.context).unwrap(),&ai)).unwrap();
  let baseline=ordinary(&root,&ai);let r=baseline.2.as_ref().unwrap();
  assert_eq!(r.native_ai.opponent_scores,Some(true));assert!(r.example.iter().any(|s|s.action=="cross"&&s.outcome.contains("Bielewicz")));
  let mut node=root.clone();for (actor,target) in [(106,[10,2]),(102,[10,4])]{
   let mut play=node.scene.clone();play.actor=actor;play.action="move".into();play.target=target;play.receiver=None;
   node=advance(&node,Decision::Play(play),1,&root.context).unwrap();
  }
  let mut used=0;let node=simplify::finish(node,&root.context,1,&mut used).unwrap();
  let manual=reply::assess_native(&node,&root.context,1,Priority::Balanced,&ai).unwrap();
  assert!(manual.native_ai.available);assert_eq!(manual.native_ai.opponent_scores,Some(false));
  let mut ranked=vec![baseline];let work=review(&mut ranked,&root,1,&Options::default(),Some(&ai),None);assert!(work.trials>0);
  assert!(ranked.iter().any(|(n,_,r)|n.steps.iter().any(|s|s.actor==Some(106)&&s.target==[10,2])
   &&n.steps.iter().any(|s|s.actor==Some(102)&&s.target==[10,4])
   &&r.as_ref().is_some_and(|r|r.native_ai.available&&r.native_ai.opponent_scores==Some(false))));
  sort_ranked(&mut ranked,&root.context,1);assert_eq!(ranked[0].2.as_ref().unwrap().native_ai.opponent_scores,Some(false));
  // Exercise the same full search and Win-focused options used by the app,
  // rather than only inserting proposals into a hand-built shortlist.
  let options:Options=serde_json::from_value(v["options"].clone()).unwrap();
  let full=evaluate_with_ai(&root.scene,&root.snapshot,&root.context,options,Some(&ai)).unwrap();
  assert_eq!(full.lines[0].opponent_reply.as_ref().unwrap().native_ai.opponent_scores,Some(false));
  assert!(full.warnings.iter().any(|s|s.starts_with("Coordinated defensive cover reviewed ")&&!s.starts_with("Coordinated defensive cover reviewed 0 ")));
  assert_eq!(serde_json::to_vec(&(&root.scene,&root.snapshot,&root.context,crate::match_execution::Snapshot::capture(&root.context).unwrap(),&ai)).unwrap(),before);
 }
 #[test]
 fn joint_cover_includes_both_named_defenders_without_removing_the_rear_row(){
  let (root,_)=fixture();let proposals=scripts(&root,1);assert!(proposals.len()<=LAYOUTS);
  let pair=|s:&Vec<Scene>|s.len()==2&&s.iter().any(|p|p.actor==106&&p.target==[10,2])&&s.iter().any(|p|p.actor==102&&p.target==[10,4]);
  let pairs=proposals.iter().filter(|s|pair(s)).collect::<Vec<_>>();assert_eq!(pairs.len(),2,"both orders of Calavera K3 / Kuchcinski K5 must survive proposal pruning");
  assert_ne!(pairs[0][0].actor,pairs[1][0].actor);
  assert!(proposals.iter().all(|s|s.len()<=2&&s.iter().map(|p|p.actor).collect::<BTreeSet<_>>().len()==s.len()));
 }
 #[test]
 fn native_cross_goal_is_replaced_by_an_independently_replayed_non_scoring_reply(){
  let (root,ai)=fixture();let before=serde_json::to_vec(&(&root.scene,&root.snapshot,&root.context,crate::match_execution::Snapshot::capture(&root.context).unwrap(),&ai)).unwrap();
  let baseline=ordinary(&root,&ai);let r=baseline.2.as_ref().unwrap();
  assert_eq!(r.native_ai.opponent_scores,Some(true));assert!(r.example.iter().any(|s|s.action=="cross"&&s.goal_delta[0]>0.));
  let mut ranked=vec![baseline];let work=review(&mut ranked,&root,1,&Options::default(),Some(&ai),None);
  assert!(work.trials>0&&work.trials<=LAYOUTS);assert!(work.human_replays<=3*LAYOUTS);
  sort_ranked(&mut ranked,&root.context,1);let best=&ranked[0];let predicted=best.2.as_ref().unwrap();
  assert!(predicted.native_ai.available);assert_eq!(predicted.native_ai.opponent_scores,Some(false));
  let mut cost=0;let replayed=simplify::replay(&root,&best.0.steps,&root.context,1,&mut cost).unwrap();
  let independent=reply::assess_native(&replayed,&root.context,1,Priority::Balanced,&ai).unwrap();
  assert_eq!(serde_json::to_value(&independent).unwrap(),serde_json::to_value(predicted).unwrap());
  assert_eq!(serde_json::to_vec(&(&root.scene,&root.snapshot,&root.context,crate::match_execution::Snapshot::capture(&root.context).unwrap(),&ai)).unwrap(),before);
 }
 #[test]
 fn compound_only_variants_are_not_pruned_after_the_first_move(){
  let (mut root,ai)=fixture();relocate(&mut root,106,[9,0]);relocate(&mut root,102,[9,6]);
  let baseline=ordinary(&root,&ai);assert_eq!(baseline.2.as_ref().unwrap().native_ai.opponent_scores,Some(true));
  let mut ranked=vec![baseline];review(&mut ranked,&root,1,&Options::default(),Some(&ai),None);
  assert!(ranked.iter().any(|(n,_,r)|n.steps.iter().filter(|s|s.action=="move").count()==2
   &&r.as_ref().is_some_and(|r|r.native_ai.available&&r.native_ai.opponent_scores==Some(false))));
 }
 #[test]
 fn limited_or_unknown_replies_are_not_certified_safe_and_safe_incumbents_skip_review(){
  let (root,ai)=fixture();let baseline=ordinary(&root,&ai);
  let unknown=reply::assess_native_bounded(&baseline.0,&root.context,1,Priority::Balanced,&ai,Some(0)).unwrap();
  assert!(!unknown.native_ai.available);assert_eq!(unknown.native_goal_risk_upper_bound(),1.);
  let mut ranked=vec![baseline];let options=Options{replay_budget:1,..Default::default()};
  let work=review(&mut ranked,&root,1,&options,Some(&ai),None);assert_eq!((work.trials,work.human_replays),(0,0));assert_eq!(ranked.len(),1);
  let work=review(&mut ranked,&root,1,&Options::default(),None,None);assert_eq!((work.trials,work.human_replays),(0,0));
  review(&mut ranked,&root,1,&Options::default(),Some(&ai),None);sort_ranked(&mut ranked,&root.context,1);ranked.truncate(1);
  let work=review(&mut ranked,&root,1,&Options::default(),Some(&ai),None);assert_eq!((work.trials,work.human_replays),(0,0));
 }
}
