fn main(){
 let path=std::env::args_os().nth(1).expect("Read-only save path");let session=ftag_editor::editor::Session::open(path.into()).unwrap();
 let action:ftag_editor::transfer_forecast::Action=serde_json::from_str(&std::env::args().nth(2).expect("Action JSON")).unwrap();
 let request=ftag_editor::transfer_forecast::request(&session,&[action.clone()]).unwrap();
 let result=ftag_editor::live_match::read_transfer_forecast(&request);
 match result {Ok(snapshot)=>{let forecast=ftag_editor::transfer_forecast::replay(&snapshot,&[action]);let output=std::path::PathBuf::from(std::env::args_os().nth(3).expect("Output JSON"));let allowed=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("test-output").canonicalize().unwrap();assert!(output.parent().unwrap().canonicalize().unwrap().starts_with(allowed)&&output.extension().is_some_and(|x|x=="json"));std::fs::write(output,serde_json::to_vec(&serde_json::json!({"snapshot":snapshot,"forecast":forecast})).unwrap()).unwrap();println!("{}",serde_json::to_string(&forecast).unwrap());},Err(e)=>{eprintln!("{e}");std::process::exit(1)}}
}
