fn main()->Result<(),String>{
 let mut args=std::env::args().skip(1);
 let path=std::path::PathBuf::from(args.next().ok_or("Provide a save path")?);
 let additional=args.map(|s|s.parse::<u32>().map_err(|e|e.to_string())).collect::<Result<Vec<_>,_>>()?;
 let session=ftag_editor::editor::Session::open(path)?;
 println!("{}",serde_json::to_string(&ftag_editor::roster_flexibility::opponents(&session,&additional)?).map_err(|e|e.to_string())?);
 Ok(())
}
