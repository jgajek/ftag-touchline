//! Read-only inventory of actual saved domestic league membership.
use ftag_editor::{editor::Session,format::{Result,Save,Value},simulation_save};
use std::collections::{BTreeMap,BTreeSet};
fn field(s:&Save,id:u32,key:&str)->Result<u32>{s.follow(s.field(s.follow(id)?,key)?)}
fn members(s:&Save,id:u32)->Result<Vec<u32>>{
    let Value::Map(ids,_)=s.value(s.follow(id)?)? else{return Err("Expected saved array".into());};
    ids.iter().map(|id|s.follow(*id)).collect()
}
fn main()->Result<()> {
    let session=Session::open(std::env::args().nth(1).ok_or("league_membership_audit SAVE")?.into())?;
    let s=&session.save;let clubs=simulation_save::clubs(&session)?;
    let mut countries=BTreeMap::new();
    if let Some(world)=s.roots.get("world") {
        for continent in members(s,field(s,*world,"continent")?)? {
            for country in members(s,field(s,continent,"country")?)? {
                countries.insert(s.string(field(s,country,"country")?)?,country);
            }
        }
    }
    if let Some(country)=s.roots.get("player_country") {
        if let Ok(name)=field(s,*country,"country").and_then(|id|s.string(id)) {countries.insert(name,s.follow(*country)?);}
    }
    let mut leagues=vec![];let mut assigned=BTreeSet::new();let mut warnings=vec![];
    for (country,root) in countries {
        let (Ok(teams),Ok(levels))=(field(s,root,"teams").and_then(|id|members(s,id)),field(s,root,"league").and_then(|id|field(s,id,"levels"))) else {
            warnings.push(format!("{country}: no country league snapshot"));continue;
        };
        let Value::Map(levels,names)=s.value(levels)? else{continue;};
        for (level,name) in levels.iter().zip(names) {
            let capacity=s.number(field(s,*level,"capacity")?)?;
            let refs=field(s,*level,"status").and_then(|id|field(s,id,"teamRef"))?;
            let indices=match s.value(refs)? {
                Value::Map(ids,keys) if keys.iter().all(String::is_empty)=>ids.iter().map(|id|s.number(*id)).collect::<Result<Vec<_>>>()?,
                _=>s.vector(refs)?,
            };
            let mut rows=vec![];
            for index in indices {
                if !index.is_finite() || index<0. || index.fract()!=0. {return Err("Invalid saved league index".into());}
                let id=*teams.get(index as usize).ok_or("Saved league index outside country teams")?;
                let club=clubs.iter().find(|c|c.id==id);
                assigned.insert(id);
                rows.push(serde_json::json!({"id":id,"country_index":index,"name":club.map(|c|&c.name),"players":club.map(|c|c.players)}));
            }
            leagues.push(serde_json::json!({"country":country,"country_record":root,"division":name,"capacity":capacity,"clubs":rows}));
        }
    }
    let outside=clubs.iter().filter(|c|!assigned.contains(&c.id)).collect::<Vec<_>>();
    println!("{}",serde_json::to_string(&serde_json::json!({"catalog_clubs":clubs.len(),"assigned_clubs":assigned.len(),"leagues":leagues,"outside_saved_league_tables":outside,"warnings":warnings})).unwrap());
    Ok(())
}
