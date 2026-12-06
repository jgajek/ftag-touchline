fn main(){
 let path=std::env::args_os().nth(1).expect("Read-only save path");
 let session=ftag_editor::editor::Session::open(path.into()).unwrap();
 let now=std::time::Instant::now();
 let inputs=ftag_editor::club_advisor::read(&session).unwrap();
 eprintln!("Read {} players; {} targets in {:?}",inputs.scanned_players,inputs.targets.len(),now.elapsed());
 let output=std::path::PathBuf::from(std::env::args_os().nth(2).expect("Output JSON path"));
 let allowed=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("test-output").canonicalize().unwrap();
 assert!(output.parent().unwrap().canonicalize().unwrap().starts_with(allowed)&&output.extension().is_some_and(|x|x=="json"),"Write research JSON only under test-output");
 std::fs::write(output,serde_json::to_vec(&serde_json::json!({"inputs":inputs,"snapshot":session.snapshot().unwrap()})).unwrap()).unwrap();
}
