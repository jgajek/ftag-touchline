//! Read-only economic inputs. Quoted save values stay separate from estimates.
use crate::{editor::{Session, Skill}, format::{Result, Save, Value}};
use serde::Serialize;
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};

fn rules()->&'static Json {
    static RULES:std::sync::OnceLock<Json>=std::sync::OnceLock::new();
    RULES.get_or_init(||serde_json::from_str(include_str!("../data/club-economy.json")).unwrap())
}
fn num(s:&Save,id:u32,key:&str)->Option<f32>{s.number(s.field(id,key).ok()?).ok().filter(|n|n.is_finite())}
fn text(s:&Save,id:u32,key:&str)->Option<String>{s.string(s.field(id,key).ok()?).ok()}
fn list(s:&Save,id:u32)->Vec<u32>{match s.value(id){Ok(Value::Map(ids,_))=>ids.clone(),_=>vec![]}}
fn field_list(s:&Save,id:u32,key:&str)->Vec<u32>{s.field(id,key).map(|v|list(s,v)).unwrap_or_default()}
const MARKET_LEAGUES:[&str;5]=["amateur","third","second","first","premier"];
// A generated list is not an unlocked market. find_extra_cost falls back to
// direct-club pricing until this tier's scouting countdown reaches zero.
fn extended_access(s:&Save,root:u32,item:u32)->bool {
 let Some(level)=num(s,item,"level").filter(|v|*v>=0.&&v.fract()==0.) else{return false};
 MARKET_LEAGUES.get(level as usize).is_some_and(|key|num(s,root,key)==Some(0.))
}
fn foreign_access(s:&Save,root:u32,item:u32)->bool {
 let Ok(team)=s.field(item,"team").and_then(|v|s.follow(v)) else{return false};
 let Some(country)=text(s,team,"country") else{return false};
 let Ok(scout)=s.field(root,&country) else{return false};
 let Some(world)=s.roots.get("world") else{return false};
 for continent in field_list(s,*world,"continent") {for nation in field_list(s,continent,"country") {
  if text(s,nation,"country").as_deref()!=Some(country.as_str()){continue}
  let Some(team_index)=field_list(s,nation,"teams").iter().position(|v|s.follow(*v).ok()==Some(team)) else{return false};
  let Ok(league)=s.field(nation,"league") else{return false};
  for (index,level) in field_list(s,league,"levels").iter().enumerate(){
   let refs=s.field(*level,"status").and_then(|v|s.field(v,"teamRef")).and_then(|v|s.vector(v)).unwrap_or_default();
   if refs.contains(&(team_index as f32)) {
    let countdown=s.vector(scout).ok().and_then(|v|v.get(index).copied()).or_else(||list(s,scout).get(index).and_then(|v|s.number(*v).ok()));
    return countdown==Some(0.);
   }
  }
 }
 }
 false
}
fn market_items(s:&Save,tr:u32,group:&str)->Vec<u32>{
 let Ok(root)=s.field(tr,group)else{return vec![]};
 if group=="normal"{return field_list(s,root,"list")}
 if group=="extended"{return field_list(s,root,"list").into_iter().filter(|item|extended_access(s,root,*item)).collect()}
 if group!="foreign"{return list(s,root)}
 // data.foreign is a set of scouted countries, not the player list. Native
 // display_transfer_foreign uses their continent.sim.group[*].list rows.
 let mut countries=BTreeSet::new();
 if let Ok(Value::Map(ids,keys))=s.value(root){for (id,key) in ids.iter().zip(keys){if !key.is_empty(){countries.insert(key.clone());}else if let Ok(name)=s.string(*id){countries.insert(name);}}}
 let mut result=vec![];
 for continent in field_list(s,tr,"continent"){
  if let Ok(sim)=s.field(continent,"sim"){for group in field_list(s,sim,"group"){for item in field_list(s,group,"list"){
   let country=s.field(item,"team").ok().and_then(|team|text(s,team,"country"));
   if country.is_some_and(|c|countries.contains(&c))&&foreign_access(s,root,item){result.push(item)}
  }}}
 }
 result
}
fn amount(s:&Save,id:u32,key:&str)->Option<u64>{let id=s.field(id,key).ok()?;
    if let Ok(v)=s.number(id){if v.is_finite()&&v>=0.&&v<=9e12{return Some(v.ceil() as u64)}}
    crate::editor::currency(s,id).ok()
}
fn saved_acquisition_cost(s:&Save,item:u32,group:&str)->Option<Cost>{
 let cash=amount(s,item,"gold").filter(|cash|*cash>0)?;
 let mut glory=if group=="normal"{amount(s,item,"fame").unwrap_or(0)}else{amount(s,item,"fame")?};
 if group=="pick"&&num(s,item,"negotiate").unwrap_or(0.)!=0.&&num(s,item,"negotiate_paid").unwrap_or(0.)==0.{
  glory=glory.checked_add(amount(s,item,"request")?)?;
 }
 Some(Cost{cash,glory})
}
fn date(s:&Save,id:u32)->Option<(i32,i32,i32)>{Some((num(s,id,"year")? as i32,num(s,id,"month")? as i32,num(s,id,"day")? as i32))}
fn date_text(d:(i32,i32,i32))->String{format!("{:04}-{:02}-{:02}",d.0,d.1,d.2)}

#[derive(Clone,Serialize)]
pub struct Footballer {
 pub id:u32,pub name:String,pub age:f32,pub level:f32,pub giftedness:f32,pub class:f32,
 pub class_star:f32,pub class2:Option<f32>,pub secondary_classes:Vec<String>,pub attributes:Vec<f32>,
 pub skills:Vec<Skill>,pub energy:f32,pub health:crate::player_rules::Health,
}
fn footballer(s:&Save,id:u32)->Result<Footballer>{
 let skills=field_list(s,id,"skill").into_iter().filter_map(|slot|Some(Skill{
    id:text(s,slot,"id")?,level:num(s,slot,"level")?,progress:s.field(slot,"progress").and_then(|p|s.vector(p)).ok(),
 })).collect();
 Ok(Footballer{id:s.follow(id)?,name:text(s,id,"name").ok_or("Missing player name")?,age:num(s,id,"age").ok_or("Missing age")?,
  level:num(s,id,"level").ok_or("Missing level")?,giftedness:num(s,id,"genius").unwrap_or(0.),class:num(s,id,"class").ok_or("Missing class")?,
  class_star:num(s,id,"class_star").unwrap_or(0.),class2:num(s,id,"class2"),
  secondary_classes:field_list(s,id,"class2").into_iter().filter_map(|i|s.string(i).ok()).collect(),
  attributes:s.vector(s.field(id,"param")?)?,skills,energy:num(s,id,"energy").unwrap_or(100.),health:crate::player_rules::health(s,id)})
}
#[derive(Clone,Serialize,Debug)]
pub struct Cost {pub cash:u64,pub glory:u64}
#[derive(Serialize)]
pub struct Renewal {pub years:Option<u8>,pub cost:Cost,pub label:String}
fn row(table:&Json,index:usize,column:usize)->Option<f64>{table.get(index)?.get(column)?.as_f64()}
// trade_util.footballer_cost without the optional selling-team interest factor.
// This estimate does not claim active-mod, fake-parameter or pending-promotion parity.
fn base_market_cost(p:&Footballer)->Option<u64>{
 let m=&rules()["manager"];let skills=p.skills.iter().map(|s|s.level as usize).sum::<usize>().min(m["skill_cost"].as_array()?.len()-1);
 let age=m["age_cost"].as_array()?.iter().find(|r|r["age"].as_f64().unwrap_or(0.)>=p.age as f64).and_then(|r|r["cost"].as_f64()).unwrap_or(0.);
 let v=(row(&m["level_cost"],p.level as usize,1)?+m["skill_cost"].get(skills)?["cost"].as_f64()?+row(&m["class_star_cost"],p.class_star as usize,0)?)*age*m["genius_cost"].get(p.giftedness as usize)?["cost"].as_f64()?;
 let mut temp=v;let mut mask:f64=1.;while temp>1.{temp/=10.;mask*=10.;}let mask=(mask/1000.).floor();
 let rounded=if mask>0.{(v/mask).ceil()*mask}else{v.ceil()};
 (rounded.is_finite()&&rounded>=0.&&rounded<=9e12).then_some(rounded as u64)
}
pub fn renewal_cost(level:usize,tier:usize,skills:usize,advanced_single:bool,genius:usize,years:usize,factor:f64)->Option<u64>{
 let m=&rules()["manager"];let key=if advanced_single{"contract_skill2_cost"}else{"contract_skill_cost"};
 let points=skills.min(m[key].as_array()?.len().checked_sub(1)?);
 let v=row(&m["contract_level_cost"],level.min(100),years)?+row(&m["contract_class_star_cost"],tier,years)?+row(&m[key],points,years)?;
 let n=(v*m["genius_cost"].get(genius)?["cost"].as_f64()?*factor).ceil();
 (n.is_finite()&&n>=0.&&n<=9e12).then_some(n as u64)
}
#[derive(Clone,Serialize)]
pub struct Offer {pub id:String,pub buyer:String,pub cash:u64,pub glory:u64,pub immediate:bool,pub cash_now:u64,pub cash_later:u64,pub source:String}
#[derive(Serialize)]
pub struct Contract {pub player_id:u32,pub renewals:Vec<Renewal>,pub renewal_block:Option<String>,pub sale_block:Option<String>,pub offers:Vec<Offer>}
#[derive(Clone,Serialize)]
pub struct Target {pub player:Footballer,pub club:String,pub source:String,pub cost:Option<Cost>,pub price_kind:String,pub block:Option<String>}
#[derive(Clone,Serialize)]
pub struct Investment {pub id:String,pub name:String,pub cost:Cost,pub current:f32,pub benefit:String,#[serde(skip_serializing_if="Option::is_none")] pub xp_bonus_delta:Option<f32>}
#[derive(Serialize)]
pub struct AdviceInputs {
 pub path:String,pub fingerprint:String,pub date:String,pub window_open:Option<bool>,pub window_end:Option<String>,
 pub resources:crate::editor::Resources,pub contracts:Vec<Contract>,pub targets:Vec<Target>,pub investments:Vec<Investment>,pub facility_upgrades:Vec<Investment>,
 pub opponents:Vec<crate::roster_flexibility::Opponent>,pub academy_level:f32,pub youth:Vec<Footballer>,pub warnings:Vec<String>,pub scanned_players:usize,pub roster_limit:usize,
}
fn renewal_options(s:&Save,p:&Footballer,factor:f64,window:Option<bool>)->(Vec<Renewal>,Option<String>){
 let r=rules();let limit=r["progress"]["age"]["limit"].as_f64().unwrap();let death=r["progress"]["age"]["death"].as_f64().unwrap();
 let exclusive=s.field(p.id,"exclusive").is_ok();
 let remain=num(s,p.id,"circlesRemain");
 let block=if s.field(p.id,"loan").is_ok(){Some("Loan player: contract belongs to the parent club".into())}
  else if exclusive {Some("Already on an exclusive contract".into())}
  else if p.age as f64>=death {Some("Retirement age reached".into())}
  else if remain.is_none(){Some("No renewable contract recorded".into())}
  else if remain.unwrap() as f64>r["progress"]["contracts"]["extendFrom"].as_f64().unwrap(){Some("Wait until one half-season remains".into())}
  else {None};
 if block.is_some(){return(vec![],block)}
 let mut options=vec![];
 if (p.age as f64)<limit {
  for years in 1..=3 {if let Some(cash)=renewal_cost(p.level as usize,p.class_star as usize,p.skills.iter().map(|s|s.level as usize).sum(),
   p.class_star>=2.&&s.field(p.id,"class2").is_err(),p.giftedness as usize,years,factor){
   options.push(Renewal{years:Some(years as u8),cost:Cost{cash,glory:0},label:format!("Add {years} year{}",if years==1{""}else{"s"})});
  }}
 }
 let ex=&r["progress"]["contract_exclusive"];
 let extra=if p.age as f64>=limit {0.}else{(ex["age_max"].as_f64().unwrap()-p.age as f64).max(0.)};
 let n=((ex["cost_min"].as_f64().unwrap()+extra*ex["cost_year"].as_f64().unwrap())*factor).ceil() as u64;
 let glory=ex["currency"].as_u64()==Some(1)||ex["currency"].as_f64()==Some(1.);
 options.push(Renewal{years:None,cost:Cost{cash:if glory{0}else{n},glory:if glory{n}else{0}},label:"Exclusive · through retirement".into()});
 (options,if window==Some(true){None}else{Some("Renew when the transfer window is open".into())})
}
fn sale_block(s:&Save,p:&Footballer,today:Option<(i32,i32,i32)>)->Option<String>{
 if s.field(p.id,"loan").is_ok(){return Some("Loan player: cannot sell".into())}
 let transfer=field_list(s,p.id,"transfer");if let (Some(t),Some(now))=(transfer.last(),today){
  if num(s,*t,"loan")!=Some(2.) {if let (Some(y),Some(m))=(num(s,*t,"year"),num(s,*t,"month")){
   let bought=(y as i32+2000,if m>=6.{1}else{0});let current=(now.0,if now.1>=6{1}else{0});
   if bought>=current{return Some("Purchased this half-season: cannot sell yet".into())}
  }}
 }
 None
}
pub fn read(session:&Session)->Result<AdviceInputs>{
 let snap=session.snapshot()?;let s=&session.save;let campaign=*s.roots.get("campaign").ok_or("Missing campaign")?;
 let today=s.field(campaign,"calendar").and_then(|i|s.field(i,"world")).ok().and_then(|i|date(s,i));
 let transfer=s.field(campaign,"transfer_data").ok();
 let info=transfer.and_then(|i|s.field(i,"info").ok());
 let end=info.and_then(|i|s.field(i,"end").ok()).and_then(|i|date(s,i));
 // Native isTransferWindowNow reads the first future transferEnd/circleStart event.
 let events=s.field(campaign,"association").map(|a|field_list(s,a,"events")).unwrap_or_default();
 let window=today.and_then(|now|events.iter().find_map(|event|{
  let d=date(s,s.field(*event,"date").ok()?)?;if d<=now{return None}
  match text(s,*event,"event")?.as_str(){"transferEnd"=>Some(true),"circleStart"=>Some(false),_=>None}
 }));
 let cfg=*s.roots.get("config").ok_or("Missing campaign settings")?;
 let mode=if num(s,cfg,"easy_start").unwrap_or(0.)!=0.{"easy_mode"}else if num(s,cfg,"difficult_start").unwrap_or(0.)!=0.{"hard_mode"}else{"normal_mode"};
 let factor=rules()["economy"][mode]["contract_cost"].as_f64().unwrap();
 let mut warnings=vec!["Renewal and infrastructure costs are estimates from standard game rules and this save’s difficulty. Confirm the game’s quote before spending; balance mods can change prices.".into(),
  "Recruitment uses saved purchase quotes from unlocked markets. Unpriced players and direct enquiries are not funded. Open their buying dialog and save/reload to capture the full quote. Sale proceeds are unavailable until received.".into()];
 if window.is_none(){warnings.push("Transfer-window status is unavailable. Check the game before acting.".into());}
 let roster=snap.players.iter().map(|p|footballer(s,p.id)).collect::<Result<Vec<_>>>()?;
 let mut contracts=vec![];
 for p in &roster {
  let (renewals,renewal_block)=renewal_options(s,p,factor,window);
  let offers=field_list(s,p.id,"purchase_param").into_iter().enumerate().filter_map(|(index,item)|{
   let cash=amount(s,item,"gold")?;let buyer=s.field(p.id,&format!("to_purchase{}",if index==0{String::new()}else{(index+1).to_string()})).ok().and_then(|id|text(s,id,"name")).unwrap_or_else(||format!("Sale option {}",index+1));
   Some(Offer{id:format!("{}-option-{index}",p.id),buyer,cash,glory:amount(s,item,"fame").unwrap_or(0),immediate:true,cash_now:(cash as f32*num(s,item,"instant").unwrap_or(1.)) as u64,cash_later:cash.saturating_sub((cash as f32*num(s,item,"instant").unwrap_or(1.)) as u64),source:"Saved sale option".into()})
  }).collect();
  contracts.push(Contract{player_id:p.id,renewals,renewal_block,sale_block:sale_block(s,p,today),offers});
 }
 if let Some(offer)=transfer.and_then(|i|s.field(i,"offer").ok()){
  if let (Ok(man),Some(cash))=(s.field(offer,"man").and_then(|i|s.follow(i)),amount(s,offer,"value")){
   if let Some(c)=contracts.iter_mut().find(|c|c.player_id==man){c.offers.push(Offer{id:format!("{man}-incoming"),buyer:s.field(offer,"club").ok().and_then(|i|text(s,i,"name")).unwrap_or("Incoming club offer".into()),cash,glory:0,immediate:true,cash_now:cash,cash_later:0,source:"Saved incoming offer".into()});}
  }
 }
 let human=s.follow(session.team)?;let clubs=crate::simulation_save::clubs(session)?;
 let mut market=BTreeMap::new();
 if let Some(tr)=transfer {for (group,label) in [("normal","Transfer market"),("extended","Extended market"),("foreign","Foreign market"),("pick","Direct approach quote")] {
  if s.field(tr,group).is_ok(){let entries=market_items(s,tr,group);
   for item in entries {if num(s,item,"done").unwrap_or(0.)!=0.{continue}
    if let Ok(id)=s.field(item,"man").and_then(|i|s.follow(i)){
     // gold=0 is also the native lazy-price sentinel. A player valuation is
     // not a purchase quote: hidden stats, promotion, perks, scouts and the
     // acquisition route can change it. Never fund that approximation.
     let cost=saved_acquisition_cost(s,item,group);
     market.entry(id).or_insert((label.to_string(),cost,item));
    }
   }
  }
 }}
 let mut targets=vec![];let mut direct: BTreeMap<String,Vec<(f32,Target)>>=BTreeMap::new();let mut seen=BTreeSet::new();let mut scanned=0;
 let max_level=roster.iter().map(|p|p.level).fold(1.,f32::max);
 for club in clubs {if club.id==human{continue}
  for raw in field_list(s,club.id,"list") {let id=s.follow(raw)?;if !seen.insert(id)||roster.iter().any(|p|p.id==id){continue}scanned+=1;
   // All market rows are retained. Direct shortlist spans all saved leagues, with
   // bounded per-role lists to avoid shipping tens of thousands of player rows.
   let listed=market.get(&id);if listed.is_none()&&(num(s,id,"level").unwrap_or(100.)>max_level+20.||num(s,id,"age").unwrap_or(40.)>=34.){continue}
   let p=match footballer(s,id){Ok(p)=>p,Err(_)=>continue};
   let block=if s.field(id,"loan").is_ok(){Some("Currently on loan".into())}else if s.field(id,"to_purchase").is_ok(){Some("Pending transfer: confirm availability".into())}else{None};
   let target=Target{player:p.clone(),club:club.name.clone(),source:listed.map(|x|x.0.clone()).unwrap_or("Direct club enquiry".into()),cost:listed.and_then(|x|x.1.clone()),price_kind:if listed.is_some_and(|x|x.1.is_some()){"Saved purchase quote"}else{"Purchase quote needed"}.into(),block};
   if listed.is_some(){targets.push(target);continue}
   let mut keys=vec![format!("class-{}",p.class)];keys.extend(p.skills.iter().filter(|s|s.level>0.).map(|s|s.id.clone()));
   let ability=p.skills.iter().map(|s|s.level).sum::<f32>();
   let base=base_market_cost(&p).unwrap_or(u64::MAX);
   if base>snap.resources.money.saturating_mul(3).saturating_add(5000){continue}
   let value=(ability*10.+p.level.min(max_level+5.)+p.giftedness*3.-(p.age-22.).max(0.)*2.-(p.level-max_level-5.).max(0.)*2.)/(1.+(base as f32/1000.).sqrt());
   for key in keys {let rows=direct.entry(key).or_default();rows.push((value,target.clone()));rows.sort_by(|a,b|b.0.total_cmp(&a.0).then(a.1.player.id.cmp(&b.1.player.id)));rows.truncate(8);}
  }
 }
 // Generated/free-agent market players need not belong to a club's saved list.
 for (id,(source,cost,item)) in &market {if targets.iter().any(|t|t.player.id==*id){continue}
  if let Ok(p)=footballer(s,*id){targets.push(Target{player:p,club:s.field(*item,"team").ok().and_then(|i|text(s,i,"name")).unwrap_or("Market player".into()),source:source.clone(),cost:cost.clone(),price_kind:if cost.is_some(){"Saved purchase quote"}else{"Purchase quote needed"}.into(),block:None});}
 }
 let mut ids: BTreeSet<_>=targets.iter().map(|t|t.player.id).collect();
 for rows in direct.into_values(){for (_,t) in rows{if ids.insert(t.player.id){targets.push(t)}}}
 let facility_upgrades=facility_investments(&snap.facilities,mode);
 let investments=facility_upgrades.iter().filter(|i|matches!(i.id.as_str(),"stadium"|"junior_school"|"base"|"scout_center"|"infirmary")).cloned().collect();
 let pool=crate::roster_flexibility::opponents(session,&[])?;warnings.extend(pool.warnings);
 Ok(AdviceInputs{path:snap.path,fingerprint:crate::saved_preparation::fingerprint(session),date:snap.date,window_open:window,window_end:end.map(date_text),resources:snap.resources,
  contracts,targets,investments,facility_upgrades,opponents:pool.opponents,academy_level:snap.facilities.improvements.get("junior_school").copied().unwrap_or(0.),
  youth:roster.into_iter().filter(|p|p.age<=20.).collect(),warnings,scanned_players:scanned,roster_limit:rules()["roster_limit"].as_u64().unwrap() as usize})
}

// view_upgrades.updateData prices staff from the combined staff level,
// and buildings from the current building level. Staff spend Glory.
fn upgrade_price(value:f32)->u64 {
 let mut temp=value;let mut mask=1_f32;
 while temp>1. {temp/=10.;mask*=10.;}
 let mask=(mask/1000.).floor();
 (if mask>0. {(value/mask).ceil()*mask} else {value.ceil()}) as u64
}
fn facility_investments(f:&crate::editor::Facilities,mode:&str)->Vec<Investment> {
 let r=rules();let club=&r["club"];let economy=&r["economy"][mode];let mut result=vec![];
 for (id,table,name,cost_key,benefit) in [
  ("junior_school","junior","Youth academy","school_cost","Improves future graduates and adds youth-staff capacity; it does not fill a specific role immediately."),
  ("base","training_base","Training base","training_base_cost","Adds coach capacity. Hire a coach afterwards to gain extra XP."),
  ("scout_center","scout_center","Scouting centre","scout_center_cost","Adds scout capacity. Hire scouting staff afterwards to improve searches."),
  ("infirmary","infirmary","Medical centre","infirmary_cost","Adds medical-staff capacity. Hire staff afterwards for a recovery or prevention benefit."),
  ("stadium","stadium_size","Stadium","stadium_cost","More seats can earn ticket income when supporter demand exceeds current capacity."),
 ] {
  let current=if id=="stadium"{f.stadium_level}else{f.improvements.get(id).copied()};
  if let Some(current)=current.filter(|v|v.fract()==0. && (0. ..10.).contains(v)) {
   if let Some(k)=club[table].get(current as usize).and_then(|v|v["upCostK"].as_f64()).filter(|v|*v>=0.) {
    result.push(Investment{id:id.into(),name:name.into(),current,cost:Cost{cash:upgrade_price(k as f32*economy[cost_key].as_f64().unwrap() as f32),glory:0},benefit:benefit.into(),xp_bonus_delta:None});
   }
  }
 }
 let staff=["gk","df","mf","fw","reservers","deep_scout","wide_scout","junior_exp","junior_param","medic","massagist"];
 let total: f32=staff.iter().map(|k|f.improvements.get(*k).copied().unwrap_or(0.)).sum();
 for (id,name,table,cost_key) in [
  ("gk","Goalkeeper coach","trainer_gk","trainer_cost"),("df","Defensive coach","trainer_df","trainer_cost"),
  ("mf","Midfield coach","trainer_upgrades","trainer_cost"),("fw","Attacking coach","trainer_upgrades","trainer_cost"),
  ("reservers","Reserve coach","reservers_trainer","trainer_cost"),("junior_exp","Youth experience","junior_exp","junior_cost"),
  ("junior_param","Youth attributes","junior_param","junior_cost"),("medic","Doctor","medic","medic_cost"),
  ("massagist","Physiotherapist","massagist","medic_cost"),("deep_scout","Scout depth","","scout_cost"),("wide_scout","Scout coverage","","scout_cost"),
 ] {
  let Some(current)=f.improvements.get(id).copied().filter(|v|v.fract()==0. && (0. ..10.).contains(v)) else {continue;};
  let Some(base)=club["trainer_cost"].get(total as usize).and_then(|v|v["cost"].as_f64()).filter(|v|*v>=0.) else {continue;};
  let delta=if table.is_empty(){0.} else {club[table][current as usize+1]["bonus"].as_f64().unwrap()-club[table][current as usize]["bonus"].as_f64().unwrap()};
  let benefit=match id {
   "medic"=>format!("Lowers the maximum recovery-duration roll for future injuries by {delta:.0} days; existing injuries are not shortened."),
   "massagist"=>format!("Subtracts another {delta:.0} percentage points from the injury-chance check; does not restore energy."),
   "junior_param"=>format!("Adds {:.0} percentage points to the attribute bonus for future academy graduates.",delta*100.),
   "deep_scout"=>"Searches for younger transfer targets; does not improve the current squad immediately.".into(),
   "wide_scout"=>"Adds two players to transfer searches; recruitment still needs cash and possibly Glory.".into(),
   "junior_exp"=>format!("Adds {delta:.0} percentage points to the XP bonus for players aged 16–20."),
   "reservers"=>format!("Adds {delta:.0} percentage points to the reserve XP bonus."),
   _=>format!("Adds {delta:.0} percentage points to this position's match XP bonus; it does not increase attributes immediately."),
  };
  result.push(Investment{id:id.into(),name:name.into(),current,cost:Cost{cash:0,glory:upgrade_price(base as f32*economy[cost_key].as_f64().unwrap() as f32)},benefit,xp_bonus_delta:matches!(id,"gk"|"df"|"mf"|"fw"|"reservers"|"junior_exp").then_some(delta as f32)});
 }
 result
}

#[cfg(test)]mod tests{
 use super::*;
 fn empty_save()->Save {Save{bytes:vec![],version:15,payload:0,count_pos:0,records_start:0,records:vec![],roots:BTreeMap::new(),schemas:vec![]}}
 fn node(s:&mut Save,v:Value)->u32{let id=s.records.len() as u32;s.records.push(crate::format::Record{span:0..0,value:v});id}
 fn number(s:&mut Save,v:f32)->u32{node(s,Value::Number(v))}
 fn object(s:&mut Save,fields:&[(&str,u32)])->u32{node(s,Value::Map(fields.iter().map(|v|v.1).collect(),fields.iter().map(|v|v.0.to_string()).collect()))}
 fn string(s:&mut Save,v:&str)->u32{let start=s.bytes.len();s.bytes.extend_from_slice(v.as_bytes());node(s,Value::Bytes(2,start..start+v.len()))}
 fn vector(s:&mut Save,v:&[f32])->u32{let start=s.bytes.len();for n in v{s.bytes.extend_from_slice(&n.to_le_bytes())}node(s,Value::Bytes(4,start..start+v.len()*4))}
 #[test]fn generated_extended_rows_require_completed_tier_access(){
  let mut s=empty_save();let zero=number(&mut s,0.);let seven=number(&mut s,7.);let invalid=number(&mut s,0.5);
  let item=object(&mut s,&[("level",zero),("gold",zero)]);let rows=object(&mut s,&[("",item)]);
  for (flag,expected) in [(None,false),(Some(seven),false),(Some(zero),true)]{
   let mut fields=vec![("list",rows)];if let Some(flag)=flag{fields.push(("amateur",flag))}
   let root=object(&mut s,&fields);let tr=object(&mut s,&[("extended",root)]);
   assert_eq!(market_items(&s,tr,"extended"),if expected{vec![item]}else{vec![]});
  }
  let root=object(&mut s,&[("amateur",zero)]);let bad=object(&mut s,&[("level",invalid)]);assert!(!extended_access(&s,root,bad));
 }
 #[test]fn foreign_quotes_require_completed_scouting_for_the_players_league(){
  let mut s=empty_save();let country=string(&mut s,"poland");let team=object(&mut s,&[("country",country)]);
  let teams=object(&mut s,&[("",team)]);let refs=vector(&mut s,&[0.]);let status=object(&mut s,&[("teamRef",refs)]);
  let level=object(&mut s,&[("status",status)]);let levels=object(&mut s,&[("",level)]);let league=object(&mut s,&[("levels",levels)]);
  let nation=object(&mut s,&[("country",country),("teams",teams),("league",league)]);let countries=object(&mut s,&[("",nation)]);
  let cont=object(&mut s,&[("country",countries)]);let continents=object(&mut s,&[("",cont)]);let world=object(&mut s,&[("continent",continents)]);s.roots.insert("world".into(),world);
  let item=object(&mut s,&[("team",team)]);
  for (days,expected) in [(vec![],false),(vec![4.],false),(vec![0.],true)]{
   let scout=vector(&mut s,&days);let root=object(&mut s,&[("poland",scout)]);assert_eq!(foreign_access(&s,root,item),expected);
  }
 }
 #[test]fn purchase_budget_requires_a_populated_complete_quote_and_unpaid_fees(){
  let mut s=empty_save();let zero=number(&mut s,0.);let one=number(&mut s,1.);let cash=number(&mut s,17474.);let glory=number(&mut s,2.);let fee=number(&mut s,11.);
  let lazy=object(&mut s,&[("gold",zero),("fame",glory)]);assert!(saved_acquisition_cost(&s,lazy,"extended").is_none());
  let missing=object(&mut s,&[("gold",cash)]);assert!(saved_acquisition_cost(&s,missing,"pick").is_none());
  assert_eq!(saved_acquisition_cost(&s,missing,"normal").unwrap().cash,17474);
  let incomplete=object(&mut s,&[("gold",cash),("fame",glory),("negotiate",one)]);assert!(saved_acquisition_cost(&s,incomplete,"pick").is_none());
  let quote=object(&mut s,&[("gold",cash),("fame",glory),("negotiate",one),("request",fee)]);
  let cost=saved_acquisition_cost(&s,quote,"pick").unwrap();assert_eq!((cost.cash,cost.glory),(17474,13));
  let paid=object(&mut s,&[("gold",cash),("fame",glory),("negotiate",one),("request",fee),("negotiate_paid",one)]);
  assert_eq!(saved_acquisition_cost(&s,paid,"pick").unwrap().glory,2);
 }
 #[test]fn facility_staff_quotes_use_combined_staff_level_and_glory() {
  let mut f=crate::editor::Facilities::default();
  for key in ["base","infirmary","gk","df","medic","massagist"] {f.improvements.insert(key.into(),0.);}
  f.improvements.insert("gk".into(),2.);f.improvements.insert("medic".into(),1.);
  let q=facility_investments(&f,"normal_mode");
  for key in ["gk","df","medic","massagist"] {
   let item=q.iter().find(|q|q.id==key).unwrap();
   assert_eq!((item.cost.cash,item.cost.glory),(0,20));
  }
  let hard=facility_investments(&f,"hard_mode");
  assert_eq!(hard.iter().find(|q|q.id=="df").unwrap().cost.glory,30);
  assert!(q.iter().find(|q|q.id=="medic").unwrap().benefit.contains("existing injuries are not shortened"));
  assert!(q.iter().find(|q|q.id=="massagist").unwrap().benefit.contains("does not restore energy"));
  assert_eq!(q.iter().find(|q|q.id=="base").unwrap().cost.cash,30000);
  f.improvements.insert("gk".into(),10.);
  assert!(!facility_investments(&f,"normal_mode").iter().any(|q|q.id=="gk"));
 }
 #[test]fn contract_terms_use_native_year_columns_and_difficulty(){
  let m=&rules()["manager"];let base=row(&m["contract_level_cost"],2,1).unwrap()*m["genius_cost"][0]["cost"].as_f64().unwrap();
  assert_eq!(renewal_cost(2,0,0,false,0,1,1.5),Some((base*1.5).ceil() as u64));
  assert!(renewal_cost(2,0,0,false,0,3,1.).unwrap()>renewal_cost(2,0,0,false,0,1,1.).unwrap());
 }
 #[test]fn advanced_single_uses_separate_skill_table(){
  assert_ne!(renewal_cost(20,2,3,true,2,2,1.),renewal_cost(20,2,3,false,2,2,1.));
  assert_eq!(renewal_cost(20,2,99,false,2,2,1.),renewal_cost(20,2,3,false,2,2,1.));
 }
 #[test]fn market_base_handles_named_skill_cost_rows(){
  let p=Footballer{id:0,name:"Test".into(),age:30.,level:1.,giftedness:0.,class:0.,class_star:0.,class2:None,secondary_classes:vec![],attributes:vec![2.,2.,7.,9.],skills:vec![],energy:100.,health:crate::player_rules::Health{injured:false,recovery_days:0.,treatment:false}};
  assert_eq!(base_market_cost(&p),Some(60));
 }
}
