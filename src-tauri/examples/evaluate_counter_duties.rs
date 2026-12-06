//! Bounded persistent skill-coverage prior versus unchanged native/ordinary arms.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,formation_attack,match_checkpoint,follow_simulation,match_policy::Policy};
use serde::{Serialize,Deserialize};use std::{io::{self,Read},path::PathBuf,collections::{BTreeMap,BTreeSet}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,#[serde(default)] strategy:Option<Strategy>,#[serde(default)] expected_native:Option<serde_json::Value>,
 #[serde(default)] expected_ordinary:Option<serde_json::Value>,#[serde(default)] replay:bool,#[serde(default)] requested:Objectives}
#[derive(Serialize)]struct Trial {kind:&'static str,strategy:Strategy,evaluation:Option<follow_simulation::Evaluation>,private_digest:Option<String>,replay_exact:bool,error:Option<String>}
#[derive(Serialize)]struct Output {parent:Strategy,native:formation_attack::Report,ordinary:formation_attack::Report,counter:formation_attack::Report,
 coverage:BTreeMap<usize,formation_attack::SkillCoverage>,changed:bool,trials:Vec<Trial>,source_unchanged:bool,elapsed_ms:f64}
fn semantic(s:&Strategy)->Result<Vec<u8>,String> {serde_json::to_vec(&(&s.policy,s.objectives,s.management,&s.talks,&s.lineup,&s.edits)).map_err(|e|e.to_string())}
fn canonical<T:Serialize>(x:&T)->Result<serde_json::Value,String> {serde_json::from_str(&serde_json::to_string(x).map_err(|e|e.to_string())?).map_err(|e|e.to_string())}
fn run(initial:&State,strategy:&Strategy,w:Objectives,kind:&'static str)->Result<Trial,String> {
 let result=(||->Result<_,String>{
  let deployed=simulation_search::deploy(initial,strategy)?;let mut rules=Rules::default();strategy.configure_rules(&mut rules);
  let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
  let e=follow_simulation::run(&deployed,&rules,&plan,w,true)?;let hash=match_checkpoint::state_digest(&e.game.state)?;
  let exact=if e.game.complete && e.game.failure.is_none() {
   let r=follow_simulation::prepare_to_review(&deployed,&rules,&plan,w)?.review(w)?.evaluation;
   let evidence=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,&e.game.cup_result,e.utility,e.game.replays)).map_err(|e|e.to_string());
   if hash!=match_checkpoint::state_digest(&r.game.state)? || evidence(&e)?!=evidence(&r)? {return Err("VALIDATION: private full/retained replay differs".into());}true
  }else{if e.utility.is_some(){return Err("VALIDATION: unknown outcome has utility".into());}false};
  Ok((e,hash,exact))
 })();
 match result {
  Ok((e,h,exact))=>Ok(Trial{kind,strategy:strategy.clone(),evaluation:Some(e),private_digest:Some(h),replay_exact:exact,error:None}),
  Err(e) if e.starts_with("VALIDATION:")=>Err(e),
  Err(error)=>Ok(Trial{kind,strategy:strategy.clone(),evaluation:None,private_digest:None,replay_exact:false,error:Some(error)}),
 }
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let parent=i.strategy.unwrap_or(Strategy{label:"Saved setup under Balanced Follow".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],talks:None});
 let before=simulation_search::deploy(&state,&parent)?;let original=match_checkpoint::state_digest(&before)?;let start=std::time::Instant::now();
 let coverage=formation_attack::skill_coverage(&before)?;
 let native=formation_attack::propose(&state,&parent,1)?;let ordinary=formation_attack::propose_duty_aware(&state,&parent,1)?;let counter=formation_attack::propose_counter_aware(&state,&parent,1)?;
 for (expected,report) in [(i.expected_native,&native),(i.expected_ordinary,&ordinary)] {
  if expected.is_some_and(|v|canonical(&report.proposals).ok().as_ref()!=Some(&v)){return Err("VALIDATION: existing native/ordinary proposals changed".into());}
 }
 let key=|r:&formation_attack::Report|r.proposals.first().map(|p|semantic(&p.strategy)).transpose();let changed=key(&ordinary)?!=key(&counter)?;
 let elapsed_ms=start.elapsed().as_secs_f64()*1000.;let mut trials=vec![];
 if i.replay {
  let mut seen=BTreeSet::new();seen.insert(semantic(&parent)?);trials.push(run(&state,&parent,i.requested,"parent")?);
  for (kind,report) in [("native",&native),("ordinary",&ordinary),("counter",&counter)] {
   if let Some(p)=report.proposals.first() {if seen.insert(semantic(&p.strategy)?) {trials.push(run(&state,&p.strategy,i.requested,kind)?);}}
  }
 }
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && original==match_checkpoint::state_digest(&before)? && session.save.bytes==bytes && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("VALIDATION: skill prior changed source save/private input".into());}
 println!("{}",serde_json::to_string(&Output{parent,native,ordinary,counter,coverage,changed,trials,source_unchanged,elapsed_ms}).map_err(|e|e.to_string())?);Ok(())
}
