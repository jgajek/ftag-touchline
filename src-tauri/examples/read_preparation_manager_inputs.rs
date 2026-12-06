//! Read-only owner facts; no planning/halftime boundary is inferred.
fn main(){match ftag_editor::live_match::read_preparation_manager_inputs(){
    Ok(value)=>println!("{}",serde_json::to_string_pretty(&value).unwrap()),
    Err(error)=>{eprintln!("{error}");std::process::exit(1);}
}}
