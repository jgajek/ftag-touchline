fn print<T:serde::Serialize>(v:Result<T,String>){match v{Ok(v)=>println!("{}",serde_json::to_string_pretty(&v).unwrap()),Err(e)=>{eprintln!("{e}");std::process::exit(1);}}}
fn main(){if std::env::args().any(|v|v=="--startup"){print(ftag_editor::live_match::read_scheduled_planning());}else{print(ftag_editor::live_match::read_planning());}}
