//! Replay the ordinary pre-match UI route from an observed campaign generator.
//! A projection is conditional on this route and on no interleaved global draw;
//! callers must bind/refresh the entry and compare it at the native handoff.
use crate::{draw_forecast::Generator,editor::Session,format::Result,planning_capture::Snapshot,
 roster::Value,simulation::State,startup_rng,startup_weather};
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Deserialize,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Route {SquadOpponent,Preparation,MatchSelection}
#[derive(Clone,Deserialize,Serialize)]
pub struct Inputs {
 pub route:Route,pub controlled_clubs:Vec<u32>,pub stadium_level:u8,
 /// Only one-chance careers force saveGame_icon on the Play route.
 #[serde(default="save_before_play_default")]pub save_before_play:bool,
 /// mainSingle.load_play_mode reopens an existing preparation dialog. Opening
 /// it for the first time instead calls campaign.setup.backup_formation,
 /// whose setup_matchInfo performs another weather roll before show().
 #[serde(default="preparation_open_default")]pub preparation_open:bool,
 #[serde(default)]pub referee:crate::startup_referee::Input,
 #[serde(default)]pub banners:crate::startup_banners::Input,
}
fn save_before_play_default()->bool {true}
fn preparation_open_default()->bool {true}
#[derive(Serialize)]
pub struct Stage {pub name:String,pub before:u32,pub after:u32,pub raw:Vec<u32>}
#[derive(Serialize)]
pub struct Projection {pub entry:Generator,pub action_seed:u32,pub stages:Vec<Stage>,pub kickoff:State}
#[derive(Clone,Serialize)]
pub struct Music {pub history:Vec<startup_rng::MusicEntry>,pub remaining:f64,pub random_timer:bool}
#[derive(Clone,Serialize)]
pub struct LiveCapture {pub planning:Snapshot,pub inputs:Inputs,pub music:Music}
#[derive(Serialize)]
pub struct Forecast {
 #[serde(skip_serializing_if="Option::is_none")]pub capture:Option<String>,
 pub fixture:crate::planning_fixture::Summary,pub lineup:Vec<LineupPlayer>,
 pub kickoff_talk:Option<crate::manager_motivation::Kind>,
 pub club:String,pub opponent:String,pub action_seed:u32,pub entry_index:u32,
 pub expires_in_seconds:u32,pub opening:crate::opening_forecast::Forecast,
 pub scope:String,
}
#[derive(Serialize)]
pub struct LineupPlayer {pub manage_id:usize,pub placement:[f32;2],pub primary_class:Option<String>}
impl LiveCapture {
 pub fn lifetime(&self)->Result<u32>{
  if !self.music.remaining.is_finite(){return Err("The music callback timer is unavailable".into());}
  let lifetime=if self.music.random_timer {(self.music.remaining-5.).min(60.)}else{60.};
  if lifetime<15.{return Err("A background music change is due. Refresh the kickoff forecast after the track changes".into());}
  Ok(lifetime as u32)
 }
 pub fn same_entry(&self,next:&Self)->Result<bool>{
  Ok(self.planning.global_generator==next.planning.global_generator
   &&self.planning.virtual_binding_bytes()?==next.planning.virtual_binding_bytes()?
   &&serde_json::to_vec(&self.inputs).map_err(|e|e.to_string())?==serde_json::to_vec(&next.inputs).map_err(|e|e.to_string())?
   &&self.music.history==next.music.history
   &&serde_json::to_vec(&(&self.planning.startup_weather,&self.planning.startup_notes,&self.planning.startup_network,&self.planning.startup_host)).map_err(|e|e.to_string())?
    ==serde_json::to_vec(&(&next.planning.startup_weather,&next.planning.startup_notes,&next.planning.startup_network,&next.planning.startup_host)).map_err(|e|e.to_string())?)
 }
 pub fn forecast(&self,session:&Session,priority:crate::turn_search::Priority)->Result<Forecast>{
  let lifetime=self.lifetime()?;let start=std::time::Instant::now();
  let projected=project(session,&self.planning,&self.inputs)?;
  let mut rules=crate::simulation::Rules::default();rules.policies[0].priority=priority;
  rules.policies[0].beam_width=6;rules.policies[0].replay_budget=600;
  let opening=crate::opening_forecast::evaluate(&projected.kickoff,&rules)?;
  let name=|side:usize|->Result<String>{Ok(self.planning.teams[side].required("name")?.text().ok_or("Missing club name")?.into())};
  let side=crate::simulation_search::human_side(&projected.kickoff)?;
  let roster=projected.kickoff.contact_context.restarts[side].roster.as_ref().ok_or("Missing kickoff squad")?;
  let lineup=roster.active.iter().map(|m|{let id=m.manage_id as usize;let p=&roster.players[id];
   Ok(LineupPlayer{manage_id:id,placement:p.placement()?,primary_class:p.selected_class()?})}).collect::<Result<Vec<_>>>()?;
  let kickoff_talk=projected.kickoff.manager_motivation.as_ref().and_then(|m|m.account.selected[0].map(|m|m.id));
  let fixture=self.planning.fixture.as_ref().ok_or("Missing fixture")?.summary(&self.planning.identities()?)?;
  let forecast=Forecast{capture:None,fixture,lineup,kickoff_talk,club:name(0)?,opponent:name(1)?,action_seed:projected.action_seed,entry_index:projected.entry.index,
   expires_in_seconds:lifetime.saturating_sub(start.elapsed().as_secs() as u32),opening,
   scope:"Predicted from the game's current startup RNG and displayed squads. Start the match through the normal preparation screens. Refresh after lineup changes, manager talks, saving or a music change. The full match plan identifies whether it also used these recorded startup rolls.".into()};
  crate::match_diagnostics::record(crate::match_diagnostics::Kind::Kickoff,&serde_json::json!({"input":self,"projection":projected,"forecast":forecast}));
  Ok(forecast)
 }
}
#[derive(Clone,Deserialize,Serialize)]
pub struct Tail {pub asset:String,pub weather:startup_weather::Input,
 #[serde(default)]pub cup_final:bool}
pub(crate) fn replay_tail(tail:&Tail,global:&mut Generator)->Result<Vec<Stage>>{
 let mut stages=vec![];
 let stadium=crate::startup_stadium::Input::for_asset(crate::startup_stadium::Mode::Campaign,None,tail.cup_final,10,&tail.asset)?;
 let before=global.index;let out=crate::startup_stadium::replay(&stadium,global)?;
 stages.push(Stage{name:"stadium.background".into(),before,after:out.global.index,raw:out.raw});*global=out.global;
 weather(global,&tail.weather,&mut stages,"single.do_play.fixture")?;Ok(stages)
}
fn attach_tail(state:&mut State,tail:Tail)->Result<Vec<Stage>>{
 let preparation=state.manager_motivation.as_mut().and_then(|m|m.preparation.as_mut()).ok_or("Missing source-ordered startup template")?;
 if preparation.startup_tail.is_some(){return Err("Startup presentation callbacks were already applied".into());}
 let out=replay_tail(&tail,&mut state.contact_context.campaign_generator)?;
 std::sync::Arc::make_mut(preparation).startup_tail=Some(tail);Ok(out)
}
fn weather(g:&mut Generator,input:&startup_weather::Input,stages:&mut Vec<Stage>,name:&str)->Result<()> {
 let before=g.index;let out=startup_weather::replay(input,g)?;
 stages.push(Stage{name:name.into(),before,after:out.generator.index,raw:out.raw});*g=out.generator;Ok(())
}
fn navigation(global:&mut Generator,w:&startup_weather::Input,input:&Inputs,
 candidates:&[Vec<u32>;2],stages:&mut Vec<Stage>)->Result<()> {
 if matches!(input.route,Route::SquadOpponent){
  weather(global,w,stages,"mainSingle.fixture")?;
  if !input.preparation_open {weather(global,w,stages,"backup_formation.fixture")?;}
  weather(global,w,stages,"match_preparing.show.fixture")?;
 }
 if !matches!(input.route,Route::MatchSelection){
  let before=global.index;let out=startup_rng::match_selection_blocks(global,w,candidates)?;
  stages.push(Stage{name:"match_selection".into(),before,after:out.global.index,raw:out.raw});*global=out.global;
 }
 Ok(())
}
pub fn project(session:&Session,observed:&Snapshot,input:&Inputs)->Result<Projection>{
 observed.validate()?;
 let fixture=observed.fixture.as_ref().ok_or("Capture the scheduled fixture")?;
 let summary=fixture.summary(&observed.identities()?)?;
 observed.startup_host.as_ref().ok_or("Missing startup host capture")?.require_idle()?;
 if !observed.startup_network.as_ref().ok_or("Missing startup network capture")?.registration_without_teardown()?{
  return Err("Startup network cleanup is not on the ordinary RNG-free route".into());
 }
 if !observed.startup_notes.as_ref().ok_or("Missing startup notifications")?.existing_repairs_without_messages()?{
  return Err("Resolve startup repair notifications before predicting kickoff".into());
 }
 if input.stadium_level>10{return Err("Unsupported stadium level".into());}
 let source=observed.global_generator.as_ref().ok_or("Capture the pre-match global generator")?;
 source.validate()?;let mut global=source.clone();let mut stages=vec![];
 let w=&observed.startup_weather.as_ref().ok_or("Capture startup weather inputs")?.input;
 let mut candidates:[Vec<u32>;2]=Default::default();
 if !matches!(input.route,Route::MatchSelection){
  let physical=if summary.human_home {[0,1]}else{[1,0]};
  for (side,index) in physical.into_iter().enumerate(){
   let Value::Object(players)=observed.teams[index].required("list")? else{return Err("Missing portrait roster".into());};
   for (id,(_,p)) in players.iter().enumerate(){if p.placement()?[1]>0.{candidates[side].push(id as u32);}}
  }
 }
 navigation(&mut global,w,input,&candidates,&mut stages)?;
 weather(&mut global,w,&mut stages,"on_button_play_campaign.fixture")?;
 if input.save_before_play {
  let before=global.index;let out=startup_rng::demo_team_order(&global,&input.controlled_clubs)?;
  stages.push(Stage{name:"saveGame.demo_team".into(),before,after:out.global.index,raw:out.raw});global=out.global;
 }
 weather(&mut global,w,&mut stages,"playNextMatch.fixture")?;
 let binding=crate::planning_preparation::bind(session,observed)?;
 // Cup manager selection uses captured cup round/leg/standings, never a
 // fabricated league round. The numeric argument is unused on that branch.
 let context=summary.context()?;let tour=summary.league_round.unwrap_or(0);
 let before=global.index;
 let selected=crate::simulation_save::select_observed_kickoff_manager(&binding.session,binding.teams,tour,
  &context,summary.human_home,None,&global)?;
 global=selected.campaign_after_selection().clone();
 stages.push(Stage{name:"kickoff.manager_selection".into(),before,after:global.index,raw:vec![]});
 let before=global.index;let seed=startup_rng::action_seed(&global,None)?;
 stages.push(Stage{name:"setup_rgen".into(),before,after:seed.global.index,raw:seed.raw});global=seed.global;
 let season=crate::startup_weather::replay(w,&global)?.season.ok_or("Missing scheduled season")?;
 let before=global.index;let kit=startup_rng::winter_kit(&global,season=="winter",None)?;
 stages.push(Stage{name:"setup_suit".into(),before,after:kit.global.index,raw:kit.raw});global=kit.global;
 let before=global.index;let banners=crate::startup_banners::replay(&input.banners,&global)?;
 stages.push(Stage{name:"banner.prepare_stadium".into(),before,after:banners.global.index,raw:banners.raw});global=banners.global;
 let before=global.index;let referee=crate::startup_referee::replay(&input.referee,&global)?;
 stages.push(Stage{name:"referee".into(),before,after:referee.global.index,raw:referee.raw});global=referee.global;
 let (stadium_level,cup_final)=stadium(&summary,input.stadium_level);
 let asset=format!("s{:02}.{}",stadium_level+1,season);
 let asset=if crate::startup_stadium::asset_group_heads(&asset).is_ok(){asset}else{format!("s{:02}",stadium_level+1)};
 // Native setup_begin applies manager effects after referee generation and
 // before the spectator/background callbacks. Retain that order on every
 // later candidate rebuild as well as on this original field initialization.
 let field_entry=global.clone();
 let streams=crate::simulation_save::InitializedKickoff::from_action_seed(seed.selected_seed,global,summary.human_home)?;
 let mut kickoff=crate::simulation_save::prepare_observed_managed_initialized_match(&binding.session,binding.teams,&streams,&context,&selected)?;
 let mut audit=field_entry.clone();let mut raw=vec![];
 let count=kickoff.contact_context.campaign_generator.index.wrapping_sub(audit.index);
 if count>64{return Err("Unexpected kickoff manager RNG consumption".into());}
 for _ in 0..count{raw.push(audit.next());}
 if audit!=kickoff.contact_context.campaign_generator{return Err("Kickoff manager RNG ancestry changed".into());}
 stages.push(Stage{name:"field.motivation_effects".into(),before:field_entry.index,after:audit.index,raw});
 stages.extend(attach_tail(&mut kickoff,Tail{asset,weather:w.clone(),cup_final})?);
 Ok(Projection{entry:source.clone(),action_seed:seed.selected_seed,stages,kickoff})
}

/// tactic_setup.setup_cup_final/setup_stadiumLevel and param.cup_final.
fn stadium(summary:&crate::planning_fixture::Summary,home:u8)->(u8,bool){
 let final_match=matches!(summary.competition.as_str(),"world_club"|"world_final"|"cont_final")
  ||summary.cup.as_ref().is_some_and(|c|c.round=="final");
 if !final_match{return (home,false);}
 (if summary.competition=="prestige" {6}else{10},true)
}

/// One read-only forecast lease. Validation never extends its deadline.
struct Lease {id:String,fingerprint:String,entry:std::sync::Arc<LiveCapture>,deadline:std::time::Instant}
fn leases()->&'static std::sync::Mutex<Option<Lease>>{
 static LEASE:std::sync::OnceLock<std::sync::Mutex<Option<Lease>>>=std::sync::OnceLock::new();
 LEASE.get_or_init(||std::sync::Mutex::new(None))
}
pub(crate) fn retain(entry:LiveCapture,fingerprint:String,seconds:u32)->Result<String>{
 use std::sync::atomic::{AtomicU64,Ordering};
 static SERIAL:AtomicU64=AtomicU64::new(0);
 let id=format!("kickoff-{}",SERIAL.fetch_add(1,Ordering::Relaxed));
 *leases().lock().map_err(|e|e.to_string())?=Some(Lease{id:id.clone(),fingerprint,entry:std::sync::Arc::new(entry),
  deadline:std::time::Instant::now()+std::time::Duration::from_secs(seconds as u64)});Ok(id)
}
pub(crate) fn leased_entry(id:&str,fingerprint:&str)->Result<(std::sync::Arc<LiveCapture>,u32)>{
 let guard=leases().lock().map_err(|e|e.to_string())?;
 let lease=guard.as_ref().filter(|l|l.id==id&&l.fingerprint==fingerprint).ok_or("Kickoff forecast changed; refresh from game")?;
 let remaining=lease.deadline.saturating_duration_since(std::time::Instant::now()).as_secs() as u32;
 if remaining==0{return Err("Kickoff forecast expired; refresh from game".into());}
 Ok((lease.entry.clone(),remaining))
}
#[derive(Serialize)]
pub struct Validation {pub status:String,pub expires_in_seconds:u32}
pub(crate) fn validate_lease(id:&str,fingerprint:&str,current:&LiveCapture)->Result<Validation>{
 let (entry,remaining)=leased_entry(id,fingerprint)?;
 Ok(Validation{status:if entry.same_entry(current)? {"current"}else{"changed"}.into(),
  expires_in_seconds:remaining.min(current.lifetime()?)})
}

#[cfg(test)]
mod lease_tests {
 use super::*;
 #[test]
 fn native_cup_navigation_distinguishes_first_open_from_returning_to_preparation(){
  #[derive(Deserialize)]struct Case {entry:Generator,weather:startup_weather::Input,
   candidates:[Vec<u32>;2],preparation_open:bool,expected:Generator}
  let cases:Vec<Case>=serde_json::from_str(include_str!("../data/scheduled-startup-navigation.json")).unwrap();
  for c in cases {
   let mut input=fixture().inputs;input.preparation_open=c.preparation_open;
   let mut g=c.entry.clone();let mut stages=vec![];
   navigation(&mut g,&c.weather,&input,&c.candidates,&mut stages).unwrap();
   assert_eq!(g,c.expected);
   assert_eq!(stages.iter().any(|s|s.name=="backup_formation.fixture"),!c.preparation_open);
   // Both routes start here after the same two weather checks and portraits.
   input.route=Route::Preparation;let mut direct=c.entry.clone();let mut direct_stages=vec![];
   navigation(&mut direct,&c.weather,&input,&c.candidates,&mut direct_stages).unwrap();
   assert_eq!(direct.index,c.entry.index+20);
   input.route=Route::MatchSelection;let before=direct.clone();
   navigation(&mut direct,&c.weather,&input,&c.candidates,&mut vec![]).unwrap();assert_eq!(direct,before);
   // This is a weather callback, not a fixed one-word compensation: other
   // countries/seasons can consume two words or none at all.
   for (month,draws) in [(1,2),(6,0)] {
    let mut w=c.weather.clone();w.country="australia".into();w.month=month;w.team=Value::Object(vec![]);w.modification=None;
    input.route=Route::SquadOpponent;input.preparation_open=false;
    let mut closed=c.entry.clone();let mut audit=vec![];
    navigation(&mut closed,&w,&input,&c.candidates,&mut audit).unwrap();
    assert_eq!(audit.iter().find(|s|s.name=="backup_formation.fixture").unwrap().raw.len(),draws);
    input.preparation_open=true;let mut open=c.entry.clone();
    navigation(&mut open,&w,&input,&c.candidates,&mut vec![]).unwrap();
    assert_eq!(closed.index,open.index+draws as u32);
   }
  }
 }
 #[test]
 fn cup_finals_use_native_neutral_stadium_and_extra_spectator_draws(){
  for competition in ["prestige","national","main_cup","extra_cup","third_cup"] {
   let mut summary=crate::planning_fixture::Summary{competition:competition.into(),date:crate::live_fixture::Date{year:2027,month:10,day:8},round:Value::Text("final".into()),human_home:false,league_round:None,weather:Some(crate::simulation_context::Weather::Normal),
    cup:Some(crate::cup_fixture::Fixture{round:"final".into(),part:0,part_count:1,away_goals:false,first_leg_score:None,group:None})};
   assert_eq!(stadium(&summary,2),(if competition=="prestige" {6}else{10},true));
   summary.cup.as_mut().unwrap().round="16".into();
   assert_eq!(stadium(&summary,2),(2,false));
  }
  let mut g=Generator::from_native_seed(771);let before=g.clone();
  let mut tail=Tail{asset:"s07.autumn".into(),cup_final:false,weather:startup_weather::Input{country:"poland".into(),month:10,team:Value::Object(vec![]),modification:None,finals_override:false,default_only:false}};
  let ordinary=replay_tail(&tail,&mut g).unwrap();
  tail.cup_final=true;let mut other=before.clone();let final_match=replay_tail(&tail,&mut other).unwrap();
  assert_eq!(final_match[0].raw.len(),ordinary[0].raw.len()+2);
  assert_eq!(other.index,g.index+2);assert_eq!(before.index,0);
 }
 fn fixture()->LiveCapture{
  let mut planning:Snapshot=serde_json::from_value(serde_json::json!({"process_id":1,"date":{"year":2027,"month":8,"day":15},"competition_hint":"amateur","profile":{"country":"poland","id":0},
   "teams":[{"kind":"object","value":[["name",{"kind":"text","value":"Home"}]]},{"kind":"object","value":[["name",{"kind":"text","value":"Away"}]]}]})).unwrap();
  planning.global_generator=Some(Generator::from_native_seed(23));
  LiveCapture{planning,inputs:Inputs{route:Route::SquadOpponent,controlled_clubs:vec![0],stadium_level:0,save_before_play:true,preparation_open:true,referee:Default::default(),banners:Default::default()},
   music:Music{history:vec![],remaining:120.,random_timer:false}}
 }
 #[test]
 fn forecast_lease_rejects_changed_rng_squads_save_and_expiry_without_renewal(){
  let entry=fixture();let id=retain(entry.clone(),"save-a".into(),60).unwrap();
  let deadline=leases().lock().unwrap().as_ref().unwrap().deadline;
  assert_eq!(validate_lease(&id,"save-a",&entry).unwrap().status,"current");
  assert_eq!(leases().lock().unwrap().as_ref().unwrap().deadline,deadline);
  let mut next=entry.clone();next.planning.global_generator.as_mut().unwrap().next();
  assert_eq!(validate_lease(&id,"save-a",&next).unwrap().status,"changed");
  next=entry.clone();next.planning.teams[0].put("formation",Value::Number(2.)).unwrap();
  assert_eq!(validate_lease(&id,"save-a",&next).unwrap().status,"changed");
  next=entry.clone();next.inputs.save_before_play=false;
  assert_eq!(validate_lease(&id,"save-a",&next).unwrap().status,"changed");
  next=entry.clone();next.inputs.preparation_open=false;
  assert_eq!(validate_lease(&id,"save-a",&next).unwrap().status,"changed");
  next=entry.clone();next.planning.match_settings=Some(Value::Object(vec![("low_random".into(),Value::Number(2.))]));
  assert_eq!(validate_lease(&id,"save-a",&next).unwrap().status,"changed");
  assert!(leased_entry(&id,"save-b").is_err());
  let expired=retain(entry,"save-a".into(),0).unwrap();
  assert!(leased_entry(&id,"save-a").is_err());assert!(leased_entry(&expired,"save-a").is_err());
 }
}
