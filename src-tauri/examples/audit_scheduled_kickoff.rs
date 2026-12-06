//! Offline coverage of the full scheduled replay using captured squads. No game inputs.
use ftag_editor::{scheduled_startup::{self,Inputs},planning_capture::Snapshot,editor::Session,
 live_fixture::{Cup,Row},roster::Value};
use serde::Deserialize;
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {planning:Snapshot,inputs:Inputs}
fn main()->Result<(),String>{
 let path=std::env::args().nth(1).ok_or("Save path required")?;
 let session=Session::open(path.clone().into())?;let disk=std::fs::read(&path).map_err(|e|e.to_string())?;
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let original=serde_json::to_vec(&input.planning).map_err(|e|e.to_string())?;
 let mut rows=vec![];
 let actual=scheduled_startup::project(&session,&input.planning,&input.inputs)?;
 rows.push(serde_json::json!({"case":"current_observed_fixture","action_seed":actual.action_seed,
  "fixture":input.planning.fixture.as_ref().unwrap().summary(&input.planning.identities()?)?,
  "stages":actual.stages,"kickoff":actual.kickoff}));
 let clubs=input.planning.identities()?;
 for competition in ["prestige","national","main_cup","extra_cup","third_cup","world_club"] {
  for stage in ["first_leg","second_leg","final","group","semifinal"] {
   if competition=="world_club" && !matches!(stage,"semifinal"|"final") || competition!="world_club" && stage=="semifinal" {continue;}
   if stage=="group" && matches!(competition,"prestige"|"national"|"world_club") {continue;}
   for home in [true,false] {for save in [true,false] {
    let mut planning=input.planning.clone();let mut inputs=input.inputs.clone();inputs.save_before_play=save;
    let settings=Value::Object(vec![("low_random".into(),Value::Number(2.)),("even_rng".into(),Value::Number(0.)),("giftedness".into(),Value::Number(4.))]);
    planning.match_settings=Some(settings);
    planning.competition_hint=competition.into();
    let facts=planning.fixture.as_mut().unwrap();facts.raw.competition=competition.into();facts.raw.setup=if home {clubs.clone()}else{[clubs[1].clone(),clubs[0].clone()]};
    let round=Value::Text(if stage=="final" {"final"}else if stage=="semifinal" {"2"}else if stage=="group" {"group0"}else{"16"}.into());
    facts.raw.match_tour=round.clone();
    facts.raw.cup=Some(Cup{round,part_count:if matches!(stage,"first_leg"|"second_leg") {2}else{1},away_goals:stage=="second_leg",group:stage=="group",start_date_shared:stage!="second_leg",teams:clubs.to_vec(),
     group_progress:if stage=="group" {Some(serde_json::from_value(serde_json::json!({"kind":"matching","teams":4,"played":0.,"points":[0.,0.]})).map_err(|e|e.to_string())?)}else{None},
     rows:vec![Row{teams:if home {[0,1]}else{[1,0]},score0:if stage=="second_leg" {Some([1.,2.])}else{None},date:None}]});
    let weather=planning.startup_weather.as_mut().unwrap();weather.competition=competition.into();weather.home=facts.raw.setup[0].clone();weather.input.country=weather.home.country.clone();weather.input.team=Value::Object(vec![]);
    let projected=scheduled_startup::project(&session,&planning,&inputs)?;
    let state=&projected.kickoff;let human=ftag_editor::simulation_search::human_side(state)?;
    assert_eq!(human,usize::from(!home));assert_eq!(state.draw_snapshot.low_random,2);assert!(!state.draw_snapshot.balanced);assert_eq!(state.scene.genius_factor,4.);
    assert_eq!(projected.stages.iter().any(|s|s.name=="saveGame.demo_team"),save);
    assert!(state.cup.is_some());
    let tail=state.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap().startup_tail.as_ref().unwrap();
    assert_eq!(tail.cup_final,stage=="final"||competition=="world_club");
    rows.push(serde_json::json!({"competition":competition,"stage":stage,"home":home,"one_chance":save,"action_seed":projected.action_seed,"asset":tail.asset,"global_index":state.contact_context.campaign_generator.index}));
   }}
  }
 }
 assert_eq!(serde_json::to_vec(&input.planning).unwrap(),original);
 assert!(session.save.bytes==disk,"The audit changed its in-memory source save");
 let disk_unchanged=std::fs::read(&path).map_err(|e|e.to_string())?==disk;
 println!("{}",serde_json::to_string(&serde_json::json!({"passed":true,"source_unchanged":true,"disk_unchanged":disk_unchanged,"native_transition_verified":false,"rows":rows})).map_err(|e|e.to_string())?);Ok(())
}
