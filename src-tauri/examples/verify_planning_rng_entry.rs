//! Captured planning RNG binding and unchanged explicit virtual initialization.
use ftag_editor::{planning_capture::Snapshot,editor::Session,format};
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

 use ftag_editor::{planning_advisor::{Registry,Request},draw_forecast::Generator};
 let request=|capture:String|->Result<Request,String>{serde_json::from_value(serde_json::json!({"capture":capture,"seeds":{"action_seed":11475,"global_seed":771,"tour":1},"manager_decisions":false})).map_err(|e|e.to_string())};
 let mut registry=Registry::default();let legacy=registry.capture(&original,&observed)?;
 let legacy_request=request(legacy.capture.clone())?;let legacy_job=registry.job(&original,&observed,&legacy_request)?;
 let baseline=legacy_job.prepare()?;let digest=ftag_editor::match_checkpoint::state_digest(&baseline)?;
 if legacy_job.startup_generator().is_ok() || registry.validate_rng_entry(&original,&observed,&legacy.capture).is_ok() {return Err("Legacy snapshot invented a startup generator".into());}
 let mut captured=observed.clone();captured.global_generator=Some(Generator::from_native_seed(2));
 let owned=registry.capture(&original,&captured)?;let owned_request=request(owned.capture.clone())?;
 let job=registry.job(&original,&captured,&owned_request)?;registry.validate_rng_entry(&original,&captured,&owned.capture)?;
 if job.startup_generator()?!=captured.global_generator.as_ref().unwrap() {return Err("Private planning generator was not retained".into());}
 let prepared=job.prepare()?;
 if ftag_editor::match_checkpoint::state_digest(&prepared)?!=digest {return Err("Captured startup RNG replaced chosen virtual roll streams".into());}
 let mut rejections=vec![];
 for change in ["index","word","cursor","missing","invalid"] {
  let mut changed=captured.clone();let g=changed.global_generator.as_mut().unwrap();
  match change {"index"=>g.index+=1,"word"=>g.words[0]^=1,"cursor"=>g.cursor=1,"missing"=>changed.global_generator=None,"invalid"=>g.words.pop().map(|_|()).unwrap(),_=>unreachable!()}
  registry.validate(&original,&changed,&owned.capture)?;
  if registry.validate_rng_entry(&original,&changed,&owned.capture).is_ok() {return Err(format!("Changed startup {change} accepted"));}
  rejections.push(change);
 }
 let mut changed=captured.clone();changed.date.day=if changed.date.day==1 {2}else{1};
 if registry.validate(&original,&changed,&owned.capture).is_ok() {return Err("Changed planning date accepted".into());}
 if job.startup_generator()?!=captured.global_generator.as_ref().unwrap() {return Err("Startup validation mutated the captured entry".into());}
 if original.save.bytes!=original_bytes || original.fingerprint!=original_fingerprint || std::fs::read(&original.path).map_err(|e|e.to_string())?!=source_file_bytes {return Err("Planning RNG test changed its source save".into());}
 println!("{}",serde_json::json!({"legacy_missing_rng_rejected":true,"captured_rng_retained":true,"stale_rng_rejections":rejections,"virtual_state_digest_unchanged":true,"virtual_digest":digest,"source_save_unchanged":true,"synthetic_date_alignment":synthetic_date_alignment,"scheduled_rng_prediction":false}));Ok(())
}
