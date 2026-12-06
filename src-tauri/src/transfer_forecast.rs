//! Read-only, source-derived immediate transfer forecasts. Every replay owns its RNG.
use crate::{draw_forecast::Generator, format::Result, roster::Value};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap,BTreeSet};
fn rules()->&'static Json {static R:std::sync::OnceLock<Json>=std::sync::OnceLock::new();R.get_or_init(||serde_json::from_str(include_str!("../data/transfer-rules.json")).unwrap())}
fn economy()->&'static Json {static R:std::sync::OnceLock<Json>=std::sync::OnceLock::new();R.get_or_init(||serde_json::from_str(include_str!("../data/club-economy.json")).unwrap())}
fn j(v:&Json)->f32 {v.as_f64().unwrap_or(0.) as f32}
fn n(v:&Value,key:&str)->f32 {v.member(key).and_then(|v|v.number().ok()).unwrap_or(0.)}
fn t<'a>(v:&'a Value,key:&str)->&'a str {v.member(key).and_then(Value::text).unwrap_or("")}
fn entries(v:&Value)->&[(String,Value)] {match v{Value::Object(v)|Value::Table(v)=>v,_=>&[]}}
fn vector(v:&Value)->Vec<f32>{match v{Value::Vector(v)=>v.clone(),_=>entries(v).iter().filter_map(|(_,v)|v.number().ok()).collect()}}
fn items<'a>(v:&'a Value,key:&str)->Vec<&'a Value>{v.member(key).map(|v|entries(v).iter().map(|(_,v)|v).collect()).unwrap_or_default()}
fn key(v:&Value)->String{t(v,"key").to_string()}
fn integer(v:f32)->Result<u64>{if !v.is_finite()||v<0.||v>9e12{return Err("Unsupported transfer amount".into())}Ok(v as u64)}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Club {pub key:String,pub name:String,pub fields:Value,pub players:Vec<Value>,pub league:usize,pub universal:bool,pub intercept:bool}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Snapshot {
 pub generator:Generator,pub date:String,pub owner:String,pub config:Value,pub player:Value,
 pub clubs:Vec<Club>,pub levels:Vec<Vec<usize>>,pub league_ids:Vec<String>,pub power:String,pub pos_group:usize,
 pub selected:Vec<(u32,String,String)>,pub picks:Vec<Value>,pub incoming:Value,
 pub transfer_end:[i32;2],pub year:i32,pub month:i32,pub window:bool,pub season:f32,
 pub negotiation:BTreeSet<String>,pub boosted:BTreeSet<String>,pub money:u64,pub glory:u64,
}
#[derive(Clone,Serialize,Deserialize,Debug)]
#[serde(tag="kind",rename_all="snake_case")]
pub enum Action {Enquire{player_id:u32},InspectSale{player_id:u32}}
#[derive(Clone,Serialize,Deserialize,Debug,PartialEq)]
pub struct SaleOption {pub cash:u64,pub glory:u64,pub cash_now:u64,pub cash_later:u64,pub buyer:Option<String>,pub cached:bool}
#[derive(Clone,Serialize,Deserialize,Debug)]
pub struct Quote {pub cash:u64,pub glory:u64,pub negotiation_glory:u64,pub total_glory:u64,pub cached:bool}
#[derive(Serialize,Debug)]
pub struct Step {pub player_id:u32,pub name:String,pub kind:String,pub offers:Vec<SaleOption>,pub quote:Option<Quote>,pub rolls:usize,pub affordable:bool}
#[derive(Serialize,Debug)]
pub struct Forecast {pub date:String,pub steps:Vec<Step>,pub cash:u64,pub glory:u64,pub notices:Vec<String>,pub rolls:usize}
fn round_price(v:f32)->Result<u64>{let mut temp=v;let mut mask=1_f32;while temp>1.{temp/=10.;mask*=10.;}let mask=(mask/1000.).floor();integer(if mask>0.{(v/mask).ceil()*mask}else{v.ceil()})}
fn class_tier(p:&Value,cfg:&Value)->Result<usize>{
 let mut star=n(p,"class_star") as usize;
 let Some(exp)=p.member("class_exp") else{return Ok(star)};
 let class=n(p,"class") as usize;let primary=crate::editor::CLASSES.get(class).ok_or("Unknown transfer class")?.to_lowercase();
 let special=star!=0&&!(star>1&&p.member("class2").is_none());let d=&rules()["param"];let x=&d["class_exp"];
 let max=j(&x[if special{"max_special"}else{"max_generic"}]) as usize;
 if star>=max{return Ok(star)}
 let xp=vector(exp);let names=x["version1"].as_array().ok_or("Missing class XP rules")?;
 if xp.len()!=names.len(){return Err("Unsupported transfer class XP layout".into())}
 let best=if special{xp.iter().copied().fold(0.,f32::max)}else{
  let mut family=BTreeMap::<String,f32>::new();
  for (id,v) in names.iter().zip(xp){let id=id.as_str().unwrap();let base=d["class"][id]["base"].as_str().unwrap_or(id);*family.entry(base.into()).or_default()+=v;}
  if star>1{family.get(&primary).copied().unwrap_or(0.)}else{family.into_values().fold(0.,f32::max)}
 };
 let mut rate=1.;for r in d["class_exp_rate"].as_array().unwrap(){rate=j(&r["rate"]);if n(cfg,"action_duration")>=j(&r["action_duration"]){break}}
 let threshold=(j(&x["upgrade"][star])*rate).round();if threshold!=0.&&best>=threshold{star+=1}Ok(star)
}
/// trade_util.footballer_cost; unlike the shortlist estimate, includes perks and pending promotion.
fn price(p:&Value,state:&Snapshot,selling:bool)->Result<(u64,usize)>{
 if p.member("team").is_none(){return Ok((0,0))}
 let m=&economy()["manager"];let skills=items(p,"skill").iter().map(|s|n(s,"level") as usize).sum::<usize>().min(m["skill_cost"].as_array().unwrap().len()-1);
 let level=n(p,"level") as usize;let genius=n(p,"genius") as usize;
 let tier=class_tier(p,&state.config)?.min(m["class_star_cost"].as_array().unwrap().len()-1);
 let level=j(m["level_cost"].get(level).and_then(|v|v.get(1)).ok_or("Unsupported transfer level")?);
 let star=j(&m["class_star_cost"][tier][0]);let skill=j(&m["skill_cost"][skills]["cost"]);
 let age=m["age_cost"].as_array().unwrap().iter().find(|r|j(&r["age"])>=n(p,"age")).map(|r|j(&r["cost"])).unwrap_or(0.);
 let genius=j(m["genius_cost"].get(genius).and_then(|r|r.get("cost")).ok_or("Unsupported transfer potential")?);
 let mut value=((level+skill)+star)*age;value*=genius;
 let rank=p.member("tree").map(|v|n(v,"cost")).unwrap_or(0.);let bonus=if rank==1.{j(&rules()["favorite"]["cost1"]["value"])}else if rank==2.{j(&rules()["favorite"]["cost2"]["value"])}else{0.};value*=1.+bonus;
 let mut interest=0;
 if selling {
  let owner=state.clubs.iter().find(|c|c.key==state.owner).ok_or("Owner club unavailable")?;
  let mut score=n(p,"value");if n(&owner.fields,"config_easy_trade")!=0.{score=15.}if state.boosted.contains(&key(p)){score+=5.}
  let mut rate=1.;for (i,r) in rules()["man_value"].as_array().unwrap().iter().enumerate(){if j(&r["value"])<=score{rate=j(&r["rate"]);interest=i;}}
  value*=rate;
  let cr=p.member("circlesRemain").map(|_|n(p,"circlesRemain")).unwrap_or(((j(&economy()["progress"]["age"]["death"])-n(p,"age"))*2.)+1.);
  let remain=((state.transfer_end[0]-state.year) as f32*12.+state.transfer_end[1] as f32)-state.month as f32+if cr>0.{(cr/2.).trunc()*12.+(cr%2.)*6.}else{0.};
  if remain<6.{
   let mode=if n(&state.config,"easy_start")!=0.{"easy_mode"}else if n(&state.config,"difficult_start")!=0.{"hard_mode"}else{"normal_mode"};
   let factor=j(&economy()["economy"][mode]["contract_cost"]);
   let sk=if n(p,"class_star")>=2.&&p.member("class2").is_none(){"contract_skill2_cost"}else{"contract_skill_cost"};let si=skills.min(m[sk].as_array().unwrap().len()-1);
   let raw=((j(&m["contract_level_cost"][n(p,"level") as usize][1])+j(&m["contract_class_star_cost"][n(p,"class_star") as usize][1]))+j(&m[sk][si][1]))*genius;
   value=(value-(raw*factor).ceil()).max(0.);
  }
 }
 Ok((round_price(value)?,interest))
}
fn range(g:&mut Generator,bounds:&Json,raw:&mut Vec<u32>)->f32{let lo=j(&bounds[0]);let hi=j(&bounds[1]);g.float(hi-lo,raw)+lo}
fn sale_option(g:&mut Generator,cost:u64,league:&str,raw:&mut Vec<u32>)->Result<SaleOption>{
 let d=&rules()["transfer"];let r=g.float(1.,raw);let option=d["sell_param"].as_array().unwrap().iter().find(|v|r<j(&v["v"])).ok_or("Transfer roll outside native sale thresholds")?;
 let mut gold=if option.get("gold").is_some(){(cost as f32*range(g,&option["gold"],raw)).round()}else{0.};
 if option.get("instant").is_some(){let mut x=gold.max(2.);let mut digits=0;while x>=1.{digits+=1;x/=10.;}let zeros=digits/2;for _ in 0..zeros{gold/=10.}gold=gold.trunc();for _ in 0..zeros{gold*=10.}}
 let fame=if option.get("fame").is_some(){(j(&d["sell_fame"][league]["fame"])*range(g,&option["fame"],raw)).ceil()}else{0.};
 let cash=integer(gold)?;let now=if option.get("instant").is_some(){integer(gold*j(&option["instant"]))?}else{cash};
 Ok(SaleOption{cash,glory:integer(fame)?,cash_now:now,cash_later:cash-now,buyer:None,cached:false})
}
fn q(p:&Value)->f32{let v=&rules()["transfer"]["simulation"]["value"];((n(p,"level")*j(&v["level"]))+(n(p,"age")*j(&v["age"])))+(n(p,"genius")*j(&v["genius"]))}
fn classes(p:&Value)->Vec<String>{if let Some(v)=p.member("class2"){entries(v).iter().filter_map(|(_,v)|v.text().map(str::to_owned)).collect()}else{crate::editor::CLASSES.get(n(p,"class") as usize).map(|v|vec![v.to_lowercase()]).unwrap_or_default()}}
fn thresholds(s:&Snapshot,c:&Club)->Result<(f32,f32)>{
 let mut total=0.;let mut count=0.;for p in &c.players{if p.placement()?[1]>=0.{total+=n(p,"level");count+=1.;}}
 if count==0.{return Err("Buyer has no starting formation".into())}
 let d=&rules()["transfer"]["simulation"];let avg=total/count;
 Ok(((avg*j(&d["purchase_level"][&s.power]))+(j(&d["purchase_threshold"])+j(&d["country_purchase_threshold"][s.pos_group])),(avg*j(&d["own_level"][&s.power]))+(j(&d["own_threshold"])+j(&d["country_own_threshold"][s.pos_group]))))
}
fn buyer_accepts(s:&Snapshot,c:&Club,p:&Value,cost:u64)->Result<bool>{
 let funds=if c.fields.member("transfer_gold").is_some(){c.fields.required("transfer_gold")?}else{c.fields.required("gold")?};if currency(funds)?<cost{return Ok(false)}
 let (req,own)=thresholds(s,c)?;if q(p)<req{return Ok(false)}
 let mut people=c.players.clone();if t(&s.incoming,"club")==c.key{if let Some(man)=s.incoming.member("man"){people.push(man.clone());}}
 let power=crate::formation_qualification::team_power(Some(&c.players),c.fields.member("national_power").and_then(|v|v.number().ok()),n(&s.config,"difficult_start")!=0.)?;
 if crate::formation_qualification::is_top_club(power,n(&c.fields,"trophy")!=0.){
  let kind=crate::formation_qualification::definition(c.universal,c.intercept);let rows=crate::formation_qualification::rows(kind);let rank=if power>=5.{3.}else if power>=3.{2.}else{1.};
  let mut occupied=BTreeSet::new();for man in &people{for row in rows{if crate::formation_qualification::test_vacancy(man,row,rank)?{occupied.insert(row.slot.as_str());}}}
  let empty:Vec<_>=rows.iter().filter(|r|!occupied.contains(r.slot.as_str())).collect();if !empty.is_empty(){for row in empty{if crate::formation_qualification::test_vacancy(p,row,rank)?{return Ok(true)}}return Ok(false)}
 }
 let d=&rules()["transfer"]["simulation"][if c.universal{"best_team_universal"}else{"best_team"}];let mut needs:BTreeMap<String,i32>=d.as_object().unwrap().iter().map(|(k,v)|(k.clone(),j(v) as i32)).collect();
 for man in &people{if n(man,"class_star")<2.||q(man)<own{continue}for class in classes(man){*needs.entry(class).or_default()-=1;}}
 Ok(classes(p).iter().any(|class|needs.get(class).copied().unwrap_or(0)>0))
}
pub(crate) fn currency(v:&Value)->Result<u64>{
 if let Value::Number(_)=v{return integer(v.number()?)}let mut amount=0_u64;let mut factor=1_u64;for limb in vector(v){if !limb.is_finite()||limb<0.||limb.fract()!=0.{return Err("Invalid transfer currency".into())}amount=amount.checked_add((limb as u64).checked_mul(factor).ok_or("Transfer currency overflow")?).ok_or("Transfer currency overflow")?;factor=factor.checked_mul(1000).ok_or("Transfer currency overflow")?;}Ok(amount)
}
fn assign_buyer(s:&mut Snapshot,p:&Value,cost:u64,variant:usize,reset:bool,raw:&mut Vec<u32>)->Result<Option<String>>{
 let owner=s.clubs.iter().position(|c|c.key==s.owner).ok_or("Owner unavailable")?;let league=s.clubs[owner].league;
 let id=if variant==0{"to_purchase".into()}else{format!("to_purchase{}",variant+1)};
 if !reset {if let Some(k)=p.member(&id).and_then(Value::text){if !s.clubs.iter().any(|c|c.key==k){return Err("A cached buyer is outside the captured leagues; this offer cannot be predicted safely".into())}}}
 let cached=if reset{None}else{p.member(&id).and_then(Value::text).and_then(|k|s.clubs.iter().position(|c|c.key==k))};
 if let Some(i)=cached{let c=&s.clubs[i];let cash=c.fields.member("transfer_gold").or_else(||c.fields.member("gold")).ok_or("Buyer funds unavailable")?;if currency(cash)? >=cost{return Ok(Some(c.key.clone()))}}
 let mut used=BTreeSet::new();for (i,f) in ["to_purchase","to_purchase2","to_purchase3"].iter().enumerate(){if i!=variant{if let Some(k)=p.member(f).and_then(Value::text){used.insert(k.to_string());}}}if !t(&s.incoming,"club").is_empty(){used.insert(t(&s.incoming,"club").into());}
 let order=std::iter::once(league).chain(league+1..s.levels.len()).chain((0..league).rev());
 for l in order{let indices:Vec<_>=s.levels[l].iter().copied().filter(|i|*i!=owner).collect();let shuffled=s.generator.random_sequence(&indices,raw);for i in shuffled{let c=&s.clubs[i];if !used.contains(&c.key)&&buyer_accepts(s,c,p,cost)?{return Ok(Some(c.key.clone()))}}}
 if let Some(i)=cached{return Ok(Some(s.clubs[i].key.clone()))}
 let mut candidates=vec![];for l in 0..=league{for &i in &s.levels[l]{if i!=owner&&!used.contains(&s.clubs[i].key){candidates.push((i,thresholds(s,&s.clubs[i])?.0));}}}
 candidates.sort_by(|a,b|a.1.total_cmp(&b.1));let keep=(candidates.len() as f32/3.).max(1.);let mut list=vec![];for (i,req) in candidates{if req>q(p)&&list.len() as f32>=keep{break}list.push(i)}
 if list.len() as f32>keep{let discard=(list.len() as f32-keep) as usize;list.drain(..discard);}
 Ok(s.generator.random_sequence(&list,raw).first().map(|&i|s.clubs[i].key.clone()))
}
fn inspect_sale(s:&mut Snapshot,club:usize,man:usize,raw:&mut Vec<u32>)->Result<Vec<SaleOption>>{
 if s.clubs[club].key!=s.owner{return Err("Only your club's players can be sold".into())}if !s.window{return Err("The transfer window is closed".into())}
 let mut p=s.clubs[club].players[man].clone();if p.member("loan").is_some(){return Err("Loan players cannot be sold".into())}if n(&p,"age")>=j(&economy()["progress"]["age"]["limit"]){return Err("This player has reached the retirement-sale limit".into())}
 if let Some(last)=items(&p,"transfer").last(){let purchased=n(last,"year")+if n(last,"month")>=6.{0.5}else{0.};let current=(s.year-2000) as f32+if s.month>=6{0.5}else{0.};if n(last,"loan")!=2.&&purchased>=current{return Err("This player was purchased this half-season and cannot be sold yet".into())}}
 let (base,interest)=price(&p,s,true)?;let stored:Vec<Value>=items(&p,"purchase_param").into_iter().cloned().collect();let reset=stored.first().is_some_and(|v|n(v,"gold")!=base as f32);
 if reset{for name in ["to_purchase","to_purchase2","to_purchase3"]{p.put(name,Value::Null)?;}}
 let mut offers=if p.member("purchase_param").is_some()&&!reset{stored.iter().map(|v|{let cash=integer(n(v,"gold"))?;let now=if v.member("instant").is_some(){integer(n(v,"gold")*n(v,"instant"))?}else{cash};Ok(SaleOption{cash,glory:integer(n(v,"fame"))?,cash_now:now,cash_later:cash-now,buyer:None,cached:true})}).collect::<Result<Vec<_>>>()?}else{
  let mut v=vec![SaleOption{cash:base,glory:0,cash_now:base,cash_later:0,buyer:None,cached:false}];let league=s.league_ids.get(s.clubs[club].league).ok_or("Sale league unavailable")?.clone();for _ in 0..interest{v.push(sale_option(&mut s.generator,base,&league,raw)?)}v
 };
 let mut params=vec![];
 for (i,o) in offers.iter_mut().enumerate(){let buyer=assign_buyer(s,&p,o.cash,i,reset,raw)?;if let Some(b)=buyer{p.put(&if i==0{"to_purchase".into()}else{format!("to_purchase{}",i+1)},Value::Text(b.clone()))?;o.buyer=s.clubs.iter().find(|c|c.key==b).map(|c|c.name.clone());}
  let mut fields=vec![("gold".into(),Value::Number(o.cash as f64)),("fame".into(),Value::Number(o.glory as f64))];if o.cash_later>0{fields.push(("instant".into(),Value::Number(o.cash_now as f64/o.cash as f64)));}params.push((String::new(),Value::Object(fields)));
 }
 p.put("purchase_param",Value::Object(params))?;s.clubs[club].players[man]=p;Ok(offers)
}
fn direct_quote(g:&mut Generator,base:u64,value:f32,level:&str,config:&Value,negotiate:bool,cache:&Value,raw:&mut Vec<u32>)->Result<(Quote,[f32;4])>{
 let d=&rules()["transfer"];let league_base=j(&d["extra_fame2"][level]);let suffix=if n(config,"easy_start")!=0.{"_easy"}else if n(config,"difficult_start")!=0.{"_hard"}else{""};let table=&d[format!("{}{}",if negotiate{"negotiate"}else{"extra"},suffix)];
 let bounds=&d["negotiate_request"][format!("rate{suffix}")];
 let mut factors=[n(cache,"r_request"),n(cache,"r_gold"),n(cache,"r_fame2"),n(cache,"r_fame")];let cached=factors.iter().all(|v|*v!=0.);
 if factors[0]==0.{factors[0]=range(g,bounds,raw)}let request=(league_base*factors[0]).ceil();
 if factors[1]==0.{factors[1]=range(g,&table["gold"],raw)}let gold=(base as f32*factors[1]).ceil();
 if factors[2]==0.{factors[2]=range(g,&table["fame2"],raw)}let fame2=league_base*factors[2];
 if factors[3]==0.{factors[3]=range(g,&table["fame"],raw)}let mut fame=((value*factors[3])+fame2).ceil();if gold==0.{fame*=j(&d["free_agent"]["fame_factor"])}
 let fee=if negotiate{integer(request)?}else{0};let glory=integer(fame)?;
 Ok((Quote{cash:integer(gold)?,glory,negotiation_glory:fee,total_glory:glory+fee,cached},factors))
}
fn enquire(s:&mut Snapshot,club:usize,man:usize,raw:&mut Vec<u32>)->Result<Quote>{
 if s.clubs[club].key==s.owner{return Err("Choose a player from another club".into())}
 let p=&s.clubs[club].players[man];let pk=key(p);let cache=s.picks.iter().find(|v|t(v,"man")==pk).cloned();let empty=Value::Object(vec![]);let c=cache.as_ref().unwrap_or(&empty);
 if p.member("loan").is_some(){return Err("The selected player is on loan".into())}
 let negotiate=s.negotiation.contains(&pk)&&n(c,"negotiate_paid")==0.;
 let level=if t(&s.clubs[club].fields,"country")==t(&s.clubs.iter().find(|c|c.key==s.owner).ok_or("Owner unavailable")?.fields,"country"){s.league_ids.get(s.clubs[club].league).map(String::as_str).unwrap_or("premier")}else{"premier"};
 let base=price(p,s,false)?.0;
 let mut ranks=s.clubs[club].players.iter().enumerate().map(|(i,p)|price(p,s,false).map(|v|(i,v.0))).collect::<Result<Vec<_>>>()?;ranks.sort_by(|a,b|b.1.cmp(&a.1));let rank=ranks.iter().position(|(i,_)|*i==man).unwrap();let value=j(&rules()["transfer"]["fame"][level][if rank<3{"top3"}else if rank<11{"top11"}else{"other"}]);
 let (quote,factors)=direct_quote(&mut s.generator,base,value,level,&s.config,negotiate,c,raw)?;
 // Native only populates all factors when r_request is absent. A present zero
 // is redrawn on every visit and deliberately does not become a stable cache.
 if c.member("r_request").is_none(){let mut next=c.clone();for (k,v) in [("r_request",factors[0]),("r_gold",factors[1]),("r_fame2",factors[2]),("r_fame",factors[3])]{next.put(k,Value::Number(v as f64))?;}next.put("man",Value::Text(pk.clone()))?;if let Some(i)=s.picks.iter().position(|v|t(v,"man")==pk){s.picks[i]=next}else{s.picks.push(next)}}
 Ok(quote)
}
/// Replays ordered dialog inspections, not independent alternatives. It never
/// spends money or modifies the original capture or the running campaign.
pub fn replay(snapshot:&Snapshot,actions:&[Action])->Result<Forecast>{
 if actions.is_empty()||actions.len()>12{return Err("Choose between one and twelve transfer inspections".into())}snapshot.generator.validate()?;
 let mut s=snapshot.clone();let mut raw=vec![];let mut steps=vec![];
 for action in actions{let (id,sale)=match action{Action::Enquire{player_id}=>(*player_id,false),Action::InspectSale{player_id}=>(*player_id,true)};
  let (_,club_key,player_key)=s.selected.iter().find(|(i,_,_)|*i==id).ok_or("Player was not captured")?;let club=s.clubs.iter().position(|c|&c.key==club_key).ok_or("Captured club unavailable")?;let man=s.clubs[club].players.iter().position(|p|key(p)==*player_key).ok_or("Captured player unavailable")?;let name=t(&s.clubs[club].players[man],"name").to_string();let before=raw.len();
  let offers=if sale{inspect_sale(&mut s,club,man,&mut raw)?}else{vec![]};let quote=if sale{None}else{Some(enquire(&mut s,club,man,&mut raw)?)};let affordable=quote.as_ref().is_some_and(|q|q.cash<=s.money&&q.total_glory<=s.glory);
  steps.push(Step{player_id:id,name,kind:if sale{"inspect_sale"}else{"enquire"}.into(),offers,quote,rolls:raw.len()-before,affordable});
 }
 Ok(Forecast{date:s.date,steps,cash:s.money,glory:s.glory,rolls:raw.len(),notices:vec!["Predictions apply to these inspections in this order from the captured game state. Refresh after other game actions or time advances.".into(),"Inspecting does not reserve or spend funds. Accepting a deal changes the campaign; read the game again before predicting the next deal. Deferred sale cash is unavailable until paid.".into(),"Future market refreshes are not forecast: intervening campaign events consume RNG.".into()]})
}
#[derive(Clone,Debug)]
pub struct Selector {pub player_id:u32,pub country:String,pub club_id:u32,pub name:String,pub birthday:Option<f32>}
#[derive(Clone,Debug)]
pub struct Request {pub owner_country:String,pub owner_id:u32,pub selectors:Vec<Selector>,pub sales:bool}
pub fn request(session:&crate::editor::Session,actions:&[Action])->Result<Request>{
 if actions.is_empty()||actions.len()>12{return Err("Choose between one and twelve inspections".into())}
 let save=&session.save;let owner_country=save.string(save.field(session.team,"country")?)?;let owner_id=save.number(save.field(session.team,"id")?)? as u32;
 let clubs=crate::simulation_save::clubs(session)?;let mut selectors=vec![];let mut seen=BTreeSet::new();
 for a in actions{let id=match a{Action::Enquire{player_id}|Action::InspectSale{player_id}=>*player_id};if !seen.insert(id){continue}
  let wanted=save.follow(id)?;let club=clubs.iter().find(|c|save.field(c.id,"list").ok().is_some_and(|l|match save.value(l){Ok(crate::format::Value::Map(ids,_))=>ids.iter().any(|i|save.follow(*i).ok()==Some(wanted)),_=>false})).ok_or("This player no longer belongs to a saved club")?;
  selectors.push(Selector{player_id:id,country:club.country.clone(),club_id:save.number(save.field(club.id,"id")?)? as u32,name:save.string(save.field(wanted,"name")?)?,birthday:save.field(wanted,"birthday").and_then(|i|save.number(i)).ok()});
 }
 Ok(Request{owner_country,owner_id,selectors,sales:actions.iter().any(|a|matches!(a,Action::InspectSale{..}))})
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn sale_prices_and_roll_order_match_original_bytecode(){
  let fixture:Json=serde_json::from_str(include_str!("../../tests/fixtures/transfer-sale-bytecode.json")).unwrap();
  for c in fixture["cases"].as_array().unwrap(){let mut g=Generator::from_native_seed(c["seed"].as_u64().unwrap() as u32);let mut raw=vec![];let option=sale_option(&mut g,c["cost"].as_u64().unwrap(),c["league"].as_str().unwrap(),&mut raw).unwrap();
   assert_eq!(option.cash,c["option"]["cash"].as_u64().unwrap(),"{c}");assert_eq!(option.glory,c["option"]["glory"].as_u64().unwrap(),"{c}");assert_eq!(option.cash_now,c["option"]["cash_now"].as_u64().unwrap(),"{c}");assert_eq!(option.cash_later,c["option"]["cash_later"].as_u64().unwrap(),"{c}");assert_eq!(serde_json::to_value(raw).unwrap(),c["raw"],"{c}");assert_eq!(g.index,c["next_index"].as_u64().unwrap() as u32);
  }
 }
}
#[cfg(test)] mod enquiry_tests {
 use super::*;
 #[test]fn enquiry_prices_fees_and_draw_order_match_original_bytecode(){
  let fixture:Json=serde_json::from_str(include_str!("../../tests/fixtures/transfer-enquiry-bytecode.json")).unwrap();
  for c in fixture["cases"].as_array().unwrap(){let mut g=Generator::from_native_seed(c["seed"].as_u64().unwrap() as u32);let mut raw=vec![];let mode=c["mode"].as_str().unwrap();let config=Value::Object(vec![("easy_start".into(),Value::Number(if mode=="easy"{1.}else{0.})),("difficult_start".into(),Value::Number(if mode=="hard"{1.}else{0.}))]);
   let cache=Value::Object(c["cached"].as_array().map(|a|["r_request","r_gold","r_fame2","r_fame"].iter().zip(a).map(|(k,v)|(k.to_string(),Value::Number(v.as_f64().unwrap()))).collect()).unwrap_or_default());
   let (quote,_)=direct_quote(&mut g,c["base"].as_u64().unwrap(),j(&c["rank_value"]),c["level"].as_str().unwrap(),&config,c["negotiate"].as_bool().unwrap(),&cache,&mut raw).unwrap();
   assert_eq!(quote.cash,c["quote"]["cash"].as_u64().unwrap(),"{c}");assert_eq!(quote.glory,c["quote"]["glory"].as_u64().unwrap(),"{c}");assert_eq!(quote.negotiation_glory,c["quote"]["negotiation_glory"].as_u64().unwrap(),"{c}");assert_eq!(quote.total_glory,c["quote"]["total_glory"].as_u64().unwrap(),"{c}");assert_eq!(serde_json::to_value(raw).unwrap(),c["raw"],"{c}");assert_eq!(g.index,c["next_index"].as_u64().unwrap() as u32);
  }
 }
 fn capture()->Snapshot{serde_json::from_str(include_str!("../../tests/fixtures/transfer-campaign.json")).unwrap()}
 #[test]fn repeated_enquiry_caches_factors_without_mutating_capture(){
  let s=capture();let original=serde_json::to_vec(&s).unwrap();let a=Action::Enquire{player_id:111003};let f=replay(&s,&[a.clone(),a]).unwrap();assert_eq!(f.steps[0].rolls,4);assert_eq!(f.steps[1].rolls,0);let q=f.steps[0].quote.as_ref().unwrap();let cached=f.steps[1].quote.as_ref().unwrap();assert_eq!((q.cash,q.total_glory),(cached.cash,cached.total_glory));assert!(!q.cached&&cached.cached);assert_eq!(original,serde_json::to_vec(&s).unwrap());
 }
 #[test]fn sale_inspection_changes_the_next_uncached_enquiry(){
  let mut s=capture();let owner=s.clubs.iter().position(|c|c.key==s.owner).unwrap();let p=s.clubs[owner].players[0].clone();s.selected.push((1997,s.owner.clone(),key(&p)));s.levels=vec![vec![owner],vec![1-owner]];s.clubs[1-owner].fields.put("gold",Value::Vector(vec![0.,1000.])).unwrap();
  let enquiry=Action::Enquire{player_id:111003};let before=replay(&s,&[enquiry.clone()]).unwrap();let after=replay(&s,&[Action::InspectSale{player_id:1997},enquiry]).unwrap();assert!(after.steps[0].rolls>0);assert_ne!(before.steps[0].quote.as_ref().unwrap().cash,after.steps[1].quote.as_ref().unwrap().cash);
 }
 #[test]fn sale_options_and_buyers_are_cached_on_repeated_inspection(){
  let mut s=capture();let owner=s.clubs.iter().position(|c|c.key==s.owner).unwrap();let p=s.clubs[owner].players[0].clone();s.selected.push((1997,s.owner.clone(),key(&p)));s.levels=vec![vec![owner],vec![1-owner]];s.clubs[1-owner].fields.put("gold",Value::Vector(vec![0.,1000.])).unwrap();for p in &mut s.clubs[1-owner].players{p.put("level",Value::Number(1.)).unwrap();}let a=Action::InspectSale{player_id:1997};let f=replay(&s,&[a.clone(),a]).unwrap();assert!(f.steps[0].rolls>0);assert_eq!(f.steps[1].rolls,0);assert_eq!(f.steps[0].offers[0].buyer,f.steps[1].offers[0].buyer);assert_eq!(f.steps[0].offers[0].cash,f.steps[1].offers[0].cash);assert!(f.steps[1].offers[0].cached);
 }
 #[test]fn empty_and_excessive_inspections_are_rejected(){let s=capture();assert!(replay(&s,&[]).is_err());assert!(replay(&s,&vec![Action::Enquire{player_id:111003};13]).is_err());}
}
#[cfg(test)] mod price_tests {
 use super::*;
 fn p(star:f64,class:f64,xp:&[(usize,f32)],class2:Option<&[&str]>)->Value{let mut exp=vec![0.;13];for &(i,v) in xp{exp[i]=v;}let mut p=Value::Object(vec![("class_star".into(),Value::Number(star)),("class".into(),Value::Number(class)),("class_exp".into(),Value::Vector(exp))]);if let Some(classes)=class2{p.put("class2",Value::Object(classes.iter().map(|c|(String::new(),Value::Text(c.to_string()))).collect())).unwrap();}p}
 #[test]fn pending_promotions_use_family_pools_or_best_specialization(){let cfg=Value::Object(vec![("action_duration".into(),Value::Number(120.))]);assert_eq!(class_tier(&p(0.,1.,&[(1,35.),(2,35.)],None),&cfg).unwrap(),1);assert_eq!(class_tier(&p(1.,1.,&[(1,60.),(2,60.)],Some(&[])),&cfg).unwrap(),1);assert_eq!(class_tier(&p(1.,1.,&[(2,120.)],Some(&[])),&cfg).unwrap(),2);assert_eq!(class_tier(&p(2.,1.,&[(1,85.),(2,85.),(6,500.)],None),&cfg).unwrap(),3);}
 #[test]fn short_turns_raise_the_pending_promotion_threshold(){let cfg=Value::Object(vec![("action_duration".into(),Value::Number(60.))]);assert_eq!(class_tier(&p(0.,1.,&[(2,70.)],None),&cfg).unwrap(),0);assert_eq!(class_tier(&p(0.,1.,&[(2,126.)],None),&cfg).unwrap(),1);}
}
