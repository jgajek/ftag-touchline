//! Captured planning RNG binding and unchanged explicit virtual initialization.
use ftag_editor::{planning_capture::Snapshot,editor::Session,format,roster::Value};
use std::{path::PathBuf,io::{self,Read,BufRead,Write}};
fn main()->Result<(),String>{
 if std::env::args().any(|a|a=="--decode") {
  let mut out=io::BufWriter::new(io::stdout());
  for line in io::stdin().lock().lines() {
   let result=serde_json::from_str::<Vec<u8>>(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())
    .and_then(|bytes|ftag_editor::draw_forecast::Generator::from_execution_context_bytes(&bytes));
   writeln!(out,"{}",serde_json::to_string(&result).unwrap()).map_err(|e|e.to_string())?;out.flush().map_err(|e|e.to_string())?;
  }
  return Ok(());
 }
 let path=PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?);let mut original=Session::open(path)?;
 let source_file_bytes=original.save.bytes.clone();
 let mut text=String::new();io::stdin().read_to_string(&mut text).map_err(|e|e.to_string())?;
 let observed:Snapshot=serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 // Test-only same-day fixture. The actual mismatched-date read is retained
 // separately as a rejection; never describe this branch as native parity.
 let synthetic_date_alignment=std::env::args().any(|a|a=="--align-date-for-test");
 if synthetic_date_alignment {
  let s=&original.save;let campaign=*s.roots.get("campaign").ok_or("Missing campaign")?;
  let day=s.field(s.field(campaign,"calendar")?,"world")?;let mut changes=std::collections::BTreeMap::new();
  for (key,n) in [("year",observed.date.year),("month",observed.date.month as i32),("day",observed.date.day as i32)] {changes.insert(s.follow(s.field(day,key)?)?,format::number_value(n as f32));}
  original=Session::from_bytes(original.path.clone(),s.rebuild(&changes,&[])?)?;
 }
 let original_bytes=original.save.bytes.clone();let original_fingerprint=original.fingerprint.clone();


 use ftag_editor::{planning_advisor::{Registry,Request},draw_forecast::Generator,startup_weather::{self,Captured,Input},planning_fixture::Facts,live_fixture::Raw};
 let mut cases=vec![];
 for human_home in [true,false] {for modification in [false,true] {
  let mut with=observed.clone();with.competition_hint="amateur".into();let participants=with.identities()?;let mut setup=participants.clone();if !human_home {setup.swap(0,1);}
  with.fixture=Some(Facts::capture(Raw{competition:"amateur".into(),match_tour:Value::Number(0.),date:with.date,setup:setup.clone(),cup:None},Some(&Value::Text("snow".into())),&participants)?);
  with.global_generator=Some(Generator::from_native_seed(2));
  let mut registry=Registry::default();let baseline=registry.capture(&original,&with)?;
  let request=|capture:String|->Result<Request,String>{serde_json::from_value(serde_json::json!({"capture":capture,"seeds":{"action_seed":11475,"global_seed":771,"tour":999},"manager_decisions":false,"use_observed_fixture":true})).map_err(|e|e.to_string())};
  let baseline_request=request(baseline.capture)?;let baseline_job=registry.job(&original,&with,&baseline_request)?;
  if baseline_job.replay_startup_weather().is_ok() {return Err("Missing weather inputs invented a replay".into());}
  let baseline_state=baseline_job.prepare()?;let digest=ftag_editor::match_checkpoint::state_digest(&baseline_state)?;
  let month=["jan","feb","mar","apr","may","jun","jul","aug","sep","oct","nov","dec"][with.date.month as usize-1];
  let object=|v:Vec<(&str,Value)>|Value::Object(v.into_iter().map(|(k,v)|(k.into(),v)).collect());
  let preset=|key:&str|object(vec![(month,object(vec![("season",Value::Text("summer".into())),(key,Value::Number(1.))]))]);
  let weather=Captured{competition:"amateur".into(),date:with.date,home:setup[0].clone(),stored_weather:Some("snow".into()),input:Input{country:setup[0].country.clone(),month:with.date.month,
   team:object(vec![("weather_preset",Value::Number(if human_home {0.}else{1.}))]),
   modification:modification.then(||object(vec![("weather_preset",Value::Object(vec![(String::new(),object(vec![("weather",preset("hot"))])),(String::new(),object(vec![("weather",preset("rain"))]))]))])),finals_override:false,default_only:false}};
  with.startup_weather=Some(weather.clone());let owned=registry.capture(&original,&with)?;let req=request(owned.capture.clone())?;
  let job=registry.job(&original,&with,&req)?;registry.validate_weather_entry(&original,&with,&owned.capture)?;
  let replay=job.replay_startup_weather()?;let expected=startup_weather::replay(&weather.input,with.global_generator.as_ref().unwrap())?;
  if serde_json::to_value(&replay).unwrap()!=serde_json::to_value(expected).unwrap() {return Err("Private weather replay changed its entry stream or inputs".into());}
  let prepared=job.prepare()?;
  if prepared.scene.weather!="snow" || ftag_editor::match_checkpoint::state_digest(&prepared)?!=digest {return Err("Discarded weather replaced stored weather or virtual rolls".into());}
  let mut rejections=vec![];
  for change in ["month","home","preset","mod","stored","missing","rng"] {
   let mut changed=with.clone();let w=changed.startup_weather.as_mut().unwrap();
   match change {"month"=>w.input.month=if w.input.month==12 {1}else{w.input.month+1},"home"=>w.home.id+=1,
    "preset"=>w.input.team=object(vec![("weather_preset",Value::Number(9.))]),"mod"=>w.input.modification=Some(Value::Null),
    "stored"=>w.stored_weather=Some("rain".into()),"missing"=>changed.startup_weather=None,"rng"=>changed.global_generator.as_mut().unwrap().index+=1,_=>unreachable!()}
   registry.validate(&original,&changed,&owned.capture)?;
   if registry.validate_weather_entry(&original,&changed,&owned.capture).is_ok() {return Err(format!("Changed startup weather {change} accepted"));}
   rejections.push(change);
  }
  if with.startup_weather.as_ref()!=Some(&weather) {return Err("Weather replay mutated the observation".into());}
  cases.push(serde_json::json!({"human_home":human_home,"modification":modification,"captured_weather":weather,"replay":replay,"virtual_digest_exact":true,"stored_weather":"snow","stale_rejections":rejections}));
 }}
 if original.save.bytes!=original_bytes || original.fingerprint!=original_fingerprint || std::fs::read(&original.path).map_err(|e|e.to_string())?!=source_file_bytes {return Err("Weather startup test changed source save".into());}
 println!("{}",serde_json::json!({"cases":cases,"source_save_unchanged":true,"synthetic_date_alignment":synthetic_date_alignment,"scheduled_rng_prediction":false}));Ok(())
}
