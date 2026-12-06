//! Make a deliberately older disposable save for the advisor's refresh test.
use ftag_editor::{editor::Session,format};
use std::{collections::BTreeMap,path::PathBuf};
fn main()->Result<(),String>{
 let args=std::env::args().collect::<Vec<_>>();
 if args.len()!=3{return Err("Expected source save and new workspace fixture path".into());}
 let source=PathBuf::from(&args[1]).canonicalize().map_err(|e|e.to_string())?;
 let output=PathBuf::from(&args[2]);
 if output.exists(){return Err("Fixture output already exists".into());}
 let parent=output.parent().ok_or("Fixture needs a parent directory")?.canonicalize().map_err(|e|e.to_string())?;
 let workspace=std::env::current_dir().map_err(|e|e.to_string())?.canonicalize().map_err(|e|e.to_string())?;
 if !parent.starts_with(workspace.join("test-output")){return Err("Fixture must stay in workspace test-output".into());}
 let session=Session::open(source)?;let s=&session.save;
 let calendar=s.field(*s.roots.get("campaign").ok_or("Missing campaign")?,"calendar")?;
 let date=s.field(calendar,"world")?;let day=s.follow(s.field(date,"day")?)?;
 let current=s.number(day)?;if current<=1.{return Err("Test requires a non-first day".into());}
 let bytes=s.rebuild(&BTreeMap::from([(day,format::number_value(current-1.))]),&[])?;
 std::fs::write(output,bytes).map_err(|e|e.to_string())
}
