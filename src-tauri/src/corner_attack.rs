//! Attacking corners: compare completed setups through native defensive setup,
//! a bounded human delivery search, and the native reply. All states are copies.
use super::*;
use crate::restart_decisions::Choice;
#[derive(Clone,Serialize)]
pub struct Analysis {
    pub defensive_setup:Vec<Step>,
    pub continuation:Vec<Step>,
    pub delivery_evaluated:bool,
    pub setups_tested:usize,
}
struct Tested {prefix:Node,ranked:Ranked,analysis:Analysis}
fn phase(n:&Node)->Option<&crate::arrangements::Phase> {
    n.context.restarts.iter().find_map(|r|r.phase.as_ref())
}
fn proposals(n:&Node,human:u8)->Result<Vec<Choice>> {
    let mut choices=crate::restart_decisions::choices(&n.scene,&n.context)?;
    let first=phase(n).is_some_and(|p|p.move_count==0);
    let goal=if human==0 {10}else{1};
    let score=|c:&Choice|match c {
        Choice::Skip=>1e6,
        Choice::Place{player,position}=>n.scene.players.iter().find(|p|p.id==*player).map_or(-1e6,|p|{
            let a=crate::play_calculator::effective_attributes(p,&n.scene.weather);
            if first {p.abilities.get("skill_corner_maple").copied().unwrap_or(0) as f64*100.+a[1]}
            else {crate::crossing::head_level(p) as f64*50.+a[0]*0.15
                -((position[0]-goal).abs() as f64*20.)-((position[1]-3).abs() as f64*8.)}
        }),
        _=>-1e6,
    };
    choices.sort_by(|a,b|score(b).total_cmp(&score(a)));
    if !first {
        // Preserve different players and destinations instead of spending the
        // entire allowance on adjacent squares for one header specialist.
        let mut actors=std::collections::BTreeMap::new();let mut tiles=std::collections::BTreeMap::new();
        choices.retain(|c|if let Choice::Place{player,position}=c {
            let a=actors.entry(*player).or_insert(0);let t=tiles.entry(*position).or_insert(0);
            if *a>=2 || *t>=2 {false}else{*a+=1;*t+=1;true}
        }else{true});
    }
    // Skip is separately completed for every prefix; spend proposals on moves.
    choices.retain(|c|!matches!(c,Choice::Skip));choices.truncate(6);Ok(choices)
}
fn test(prefix:&Node,baseline:&Captured,human:u8,options:&Options,ai:&crate::native_ai::Snapshot,
    managed:Option<LivePolicy>,work:&mut usize)->Result<Tested> {
    let mut setup=prefix.clone();
    if phase(&setup).is_some_and(|p|p.active_team==human) {
        *work+=1;setup=advance(&setup,Decision::Restart(Choice::Skip),human,baseline)?;
    }
    let mut projected_ai=ai.clone();for step in &setup.steps {step.native_logic.apply(&mut projected_ai);}
    let defensive=crate::native_ai_forecast::forecast(&setup.scene,&setup.snapshot,&setup.context,&projected_ai,1-human)?;
    *work+=defensive.steps.len();
    // Native forecast must have finished the opposing placements. A second
    // unresolved choice cannot be treated as a tested delivery.
    if defensive.contact_context.restarts.iter().any(|r|r.phase.is_some()) {
        return Err("Attacking corner forecast did not reach the kick".into());
    }
    let mut kick=Node{scene:defensive.scene,snapshot:defensive.draw_snapshot,context:defensive.contact_context,
        steps:vec![],owner:None,score:0.,stop:None,complete:false};
    kick.owner=owner(&kick.scene,&kick.context)?;
    let nested=Options{beam_width:options.beam_width.min(4),replay_budget:(options.replay_budget/48).clamp(16,80),
        results:1,max_actions:options.max_actions,..options.clone()};
    let evaluated=evaluate_managed_inner(&kick.scene,&kick.snapshot,&kick.context,nested,false,
        Some(&defensive.native_ai_snapshot),managed.map(|p|LivePolicy{allow_end_turn:true,..p}))?;
    *work+=evaluated.replays+evaluated.simplification_replays+evaluated.finishing_replays+evaluated.continuation_replays;
    let line=evaluated.lines.first().filter(|l|l.complete).ok_or("No complete corner delivery found within the search allowance")?;
    let played=simplify::replay(&kick,&line.steps,baseline,human,work).ok_or("Corner delivery replay failed")?;
    let (mut end,value,reply)=simplify::assess_with_ai(played,baseline,human,options.priority,Some(&defensive.native_ai_snapshot));
    *work+=reply.as_ref().map_or(0,|r|r.replays);
    let continuation=end.steps.clone();
    // The actionable script contains only placements. Kick instructions remain
    // a conditional preview until the actual defensive setup is read again.
    end.steps=setup.steps;
    Ok(Tested{prefix:prefix.clone(),ranked:(end,value,reply),analysis:Analysis{
        defensive_setup:defensive.steps,continuation,delivery_evaluated:true,setups_tested:0}})
}
fn order(values:&mut Vec<Tested>,baseline:&Captured,human:u8) {
    let mut ranked=values.iter().map(|v|v.ranked.clone()).collect();sort_ranked(&mut ranked,baseline,human);
    let keys=ranked.iter().map(|r|simplify::key(&r.0.steps)).collect::<Vec<_>>();
    values.sort_by_key(|v|keys.iter().position(|key|*key==simplify::key(&v.ranked.0.steps)).unwrap_or(usize::MAX));
}
pub(super) fn evaluate(root:Node,baseline:&Captured,human:u8,options:&Options,ai:&crate::native_ai::Snapshot,
    managed:Option<LivePolicy>)->Result<Evaluation> {
    let mut work=0;let mut tested=0;let mut failures=BTreeSet::new();let mut ranked=vec![];
    let mut frontier=vec![root];let mut seen=BTreeSet::new();let mut exhausted=false;
    // The taker plus up to two other attacking placements. Every prefix is
    // finished and tested before pruning, including the no-extra-move baseline.
    for depth in 0..3 {
        let mut next=vec![];
        for parent in frontier {
            let mut prefixes=vec![];
            if depth==0 && phase(&parent).is_some_and(|p|p.move_count>0) {prefixes.push(parent.clone());}
            for choice in proposals(&parent,human)? {
                work+=1;
                match advance(&parent,Decision::Restart(choice),human,baseline) {
                    Ok(n)=>prefixes.push(n),Err(e)=>{failures.insert(e);}
                }
            }
            for prefix in prefixes {
                if work>=options.replay_budget {exhausted=true;break;}
                let key=serde_json::to_vec(&(&prefix.context.restarts,&prefix.scene.players)).unwrap();
                if !seen.insert(key) {continue;}
                tested+=1;
                match test(&prefix,baseline,human,options,ai,managed,&mut work) {
                    Ok(value)=>next.push(value),Err(e)=>{failures.insert(e);}
                }
            }
            if exhausted {break;}
        }
        order(&mut next,baseline,human);
        frontier=next.iter().filter(|v|phase(&v.prefix).is_some_and(|p|p.active_team==human))
            .take(options.beam_width.min(2)).map(|v|v.prefix.clone()).collect();
        ranked.extend(next);order(&mut ranked,baseline,human);ranked.truncate(options.results.max(6));
        if exhausted || frontier.is_empty(){break;}
    }
    order(&mut ranked,baseline,human);let mut unique=BTreeSet::new();
    ranked.retain(|v|unique.insert(simplify::key(&v.ranked.0.steps)));ranked.truncate(options.results);
    let lines=ranked.into_iter().map(|v|{
        let (n,value,reply)=v.ranked;let a=scores(&n.context);let b=scores(baseline);
        Line{corner_attack:Some(Analysis{setups_tested:tested,..v.analysis}),
            positional_xp_gain:reply.as_ref().map_or_else(||valuation::positional_xp_gain(&n.context,baseline,human),|r|r.positional_xp_gain),
            defensive_priority:a[human as usize]<=b[human as usize],reply_goal_risk_upper_bound:reply.as_ref().map_or(1.,Reply::native_goal_risk_upper_bound),
            steps:n.steps,score:value.total(),goals:[a[0]-b[0],a[1]-b[1]],ball_owner:n.owner,
            stop:"Refresh after the opponent places defenders".into(),complete:true,valuation:value,opponent_reply:reply}
    }).collect();
    Ok(Evaluation{cache_hit:false,elapsed_ms:0,priority:options.priority,human_team:human,
        initial_points:baseline.restarts[human as usize].turns_remaining,initial_phase:Some("corner".into()),lines,
        replays:work,tactical_replays:work,positioning_replays:0,simplification_replays:0,finishing_replays:0,
        continuation_replays:0,continuation_reviews:tested,rejected_replays:failures.len(),red_card_exclusions:0,
        rejected_reasons:failures.into_iter().collect(),pruned:0,budget_exhausted:exhausted||work>=options.replay_budget,
        warnings:vec![format!("Compared {tested} attacking setups through the captured native AI defensive placements, a bounded kick/remaining-turn search, and the native reply unless your turn scores. Failed or incomplete deliveries are excluded."),
            "Selective search tests up to six takers or placement proposals per retained prefix and keeps two leading prefixes. The best explored setup is not a global optimum. Delivery searches have fixed small allowances; one completed comparison may finish beyond the outer replay target.".into(),
            "Make only the listed setup changes. Finish placements, wait for the AI defense, then refresh before taking the kick. The kick preview depends on following this setup and on the predicted AI placements.".into()]})
}

#[cfg(test)]
mod tests {
 use super::*;
 #[derive(Deserialize)]
 #[serde(rename_all="camelCase")]
 struct Capture {scene:Scene,snapshot:Snapshot,context:Captured,native_ai_snapshot:crate::native_ai::Snapshot,
     execution_snapshot:crate::match_execution::Snapshot}
 #[test]
 fn live_attack_compares_setup_through_native_defense_and_delivery_without_mutating_capture(){
  let c:Capture=serde_json::from_str(include_str!("../../tests/fixtures/attacking-corner-live.json")).unwrap();
  let context=c.execution_snapshot.restore(&c.context).unwrap();
  let original=serde_json::to_value((&c.scene,&c.snapshot,&context,&c.native_ai_snapshot)).unwrap();
  let r=evaluate_with_ai(&c.scene,&c.snapshot,&context,Options::default(),Some(&c.native_ai_snapshot)).unwrap();
  eprintln!("corner setups {} work {} lines {} failures {:?}",r.continuation_reviews,r.replays,r.lines.len(),r.rejected_reasons);
  assert!(!r.lines.is_empty());
  assert!(r.lines[0].goals[r.human_team as usize]>0.,"the recorded corner has an explored scoring placement");
  assert!(r.lines[0].steps.iter().any(|s|s.action=="restart_place"));
  assert!(r.continuation_reviews>6,"placements beyond taker choices must be evaluated");
  for l in &r.lines {
   let a=l.corner_attack.as_ref().unwrap();assert!(a.delivery_evaluated);assert!(!a.defensive_setup.is_empty());
   assert!(!a.continuation.is_empty());assert!(a.continuation.iter().any(|s|s.restart_choice.is_none()));
   assert!(l.steps.iter().all(|s|s.restart_choice.is_some()));
   assert!(l.opponent_reply.as_ref().is_some_and(|r|r.native_ai.available || r.ending.as_ref().is_some_and(|e|e.kind=="human_goal")));
  }
  assert_eq!(original,serde_json::to_value((&c.scene,&c.snapshot,&context,&c.native_ai_snapshot)).unwrap());
  std::fs::write("../test-output/corner-attack-evaluation.json",serde_json::to_vec_pretty(&r).unwrap()).unwrap();
 }
}
