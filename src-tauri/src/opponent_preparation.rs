//! Source-derived NPC recovery, skill progression and energy before squad setup.
//! Pure offline transactions; no game or original save state is modified.
use crate::{draw_forecast::Generator,format::Result,roster::{Capture,Value}};
use serde::{Deserialize,Serialize};
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Parameters {energy_minimum:f32}
fn parameters()->&'static Parameters {
    static DATA:OnceLock<Parameters>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/opponent_initialization.json")).unwrap())
}
#[derive(Deserialize)]
struct FormationDefaults {collision_positions:[Vec<[f32;2]>;4]}
fn formation_defaults()->&'static FormationDefaults {
    static DATA:OnceLock<FormationDefaults>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/formation_preparation.json")).unwrap())
}
fn team_field<'a>(roster:&'a Capture,key:&str)->Option<&'a Value> {
    roster.team_fields.iter().find(|(k,_)|k==key).map(|(_,v)|v)
}
fn put_team(roster:&mut Capture,key:&str,value:Value) {
    if let Some((_,v))=roster.team_fields.iter_mut().find(|(k,_)|k==key) {*v=value;}
    else {roster.team_fields.push((key.into(),value));}
}
fn optional_number(v:Option<&Value>)->Result<f32> {
    match v {None|Some(Value::Null)=>Ok(0.),Some(v)=>v.number()}
}
fn skill_progress(man:&mut Value,days:f32)->Result<()> {
    if man.member("trauma_recover").is_some_and(Value::truthy) {return Ok(());}
    let skills=man.member_mut("skill").ok_or("Missing NPC skill slots")?;
    let (Value::Object(skills)|Value::Table(skills))=skills else {return Err("Invalid NPC skill slots".into());};
    for (_,skill) in skills {
        if !matches!(skill,Value::Object(_)|Value::Table(_)) {continue;}
        let Some(progress)=skill.member_mut("progress") else {continue;};
        let Value::Vector(progress)=progress else {return Err("Invalid NPC skill progress vector".into());};
        if progress.is_empty() || progress.iter().any(|v|!v.is_finite()) {return Err("Invalid NPC skill progress days".into());}
        progress[0]-=days;
        if !progress[0].is_finite() {return Err("Invalid NPC skill progress remainder".into());}
        if progress[0]<=0. {
            let level=(skill.required("level")?.number()?+1.).min(3.);
            skill.put("level",Value::Number(level as f64))?;
            // Native completes one level and discards the progress vector;
            // excess elapsed days never cascade into another level.
            skill.delete("progress")?;
        }
    }
    Ok(())
}
/// simulation.updateEffects. Injury removal happens before skill progression,
/// so newly recovered players receive this update's entire elapsed-day credit.
pub fn update_effects(roster:&mut Capture)->Result<()> {
    let days=optional_number(team_field(roster,"rdays"))?;
    if days<0. {return Err("Invalid NPC elapsed recovery days".into());}
    let mut next=roster.clone();put_team(&mut next,"rdays",Value::Number(0.));
    let mut changed=false;
    for man in &mut next.players {
        if man.member("trauma_recover").is_some() {
            let left=optional_number(man.member("trauma_recover"))?-days;
            if !left.is_finite() {return Err("Invalid NPC injury recovery remainder".into());}
            if left<=0. {
                for key in ["trauma","trauma_recover","trauma_support"] {man.delete(key)?;}
                changed=true;
            } else {man.put("trauma_recover",Value::Number(left as f64))?;}
        }
        skill_progress(man,days)?;
    }
    if changed {put_team(&mut next,"check_squad",Value::Number(1.));}
    *roster=next;Ok(())
}

#[derive(Clone,Copy)]
pub enum Energy {
    /// First tour or the national-team final-stage reset branch.
    Reset,
    /// Exact dayDifference(current day,last_match), absent only if last_match
    /// is absent. Dates are resolved by the caller, never inferred from rdays.
    Generate {days_since_last_match:Option<f32>},
}
/// The supported arbitrary fixtures use domestic league rules. National final
/// group-stage reset selection requires an explicit national-competition port.
pub fn domestic_energy(tour:u32,days_since_last_match:Option<f32>)->Energy {
    if tour==0 {Energy::Reset} else {Energy::Generate{days_since_last_match}}
}

/// teamRepairs can create campaign players before formation setup. Until that
/// generator is ported, stop at the real branch instead of keeping a depleted
/// squad or synthesizing substitute players. General and native counts use
/// the source's different suspension tests.
pub fn require_existing_squad(roster:&Capture)->Result<()> {
    let competition=roster.match_id.as_deref().ok_or("Missing preparation competition")?;
    let mut available=0;
    for man in &roster.players {
        if !man.member("trauma_recover").is_some_and(Value::truthy)
            && crate::roster::card_status(man,competition)?.recovery==0. {available+=1;}
    }
    if available<11 {return Err(format!("Native opponent preparation requires the junior-generation callback ({} general replacements)",11-available));}
    let nationality=roster.nationality.as_ref().ok_or("Missing native preparation nationality rules")?;
    let Some(minimum)=nationality.minimum_native else {return Ok(());};
    if !minimum.is_finite() || minimum<0. {return Err("Invalid native preparation nationality minimum".into());}
    let country=team_field(roster,"country").and_then(Value::text).ok_or("Missing native preparation country")?;
    let mut selected_native=0;let mut available_native=0;
    for man in &roster.players {
        if man.required("nation")?.text()!=Some(country) {continue;}
        if man.placement()?[1]>=0. {selected_native+=1;}
        if !man.member("trauma_recover").is_some_and(Value::truthy)
            && !crate::roster::card_status(man,competition)?.banned {available_native+=1;}
    }
    if (selected_native as f32)<minimum && (available_native as f32)<minimum {
        return Err(format!("Native opponent preparation requires the junior-generation callback ({} native replacements)",minimum-available_native as f32));
    }
    Ok(())
}
/// formation.fix_collision uses the role of the duplicated square, not the
/// player's class. All original unique squares are reserved before repair.
pub fn fix_collisions(roster:&mut Capture)->Result<()> {
    let mut next=roster.clone();let mut used=vec![];let mut duplicate=vec![];
    for (id,man) in next.players.iter().enumerate() {
        let p=man.placement()?;if p[1]<0. {continue;}
        if used.contains(&p) {duplicate.push(id);} else {used.push(p);}
    }
    for id in duplicate {
        let p=next.players[id].placement()?;
        let role=crate::formation_placement::position(p,0.)?.role;
        if let Some(p)=formation_defaults().collision_positions[role].iter().find(|p|!used.contains(p)) {
            used.push(*p);next.players[id].put("placement",Value::Vector(p.to_vec()))?;
        }
    }
    *roster=next;Ok(())
}

#[derive(Debug,Serialize)]
pub struct Prepared {pub energy_draws:usize,pub formation_draws:usize,pub used_top:bool}
/// Supported setup_opponent path through last_match. The caller resolves the
/// domestic tour, date and defense preset from the intended fixture context.
pub fn prepare(
    roster:&mut Capture,opponent:&Capture,tour:u32,context:&crate::preparation_context::SavedContext,
    rng:&mut Generator,raw:&mut Vec<u32>,
)->Result<Prepared> {
    prepare_with_context(roster,opponent,tour,context,false,rng,raw)
}
/// Cup setup uses the same season-tour energy boundary, but the source's
/// nonleague team-power comparison rather than domestic standings.
pub fn prepare_cup(
    roster:&mut Capture,opponent:&Capture,tour:u32,context:&crate::preparation_context::SavedContext,
    rng:&mut Generator,raw:&mut Vec<u32>,
)->Result<Prepared> {
    prepare_with_context(roster,opponent,tour,context,true,rng,raw)
}
fn power(roster:&Capture)->Result<f32> {
    let national=team_field(roster,"national_power").map(Value::number).transpose()?;
    crate::formation_qualification::team_power(Some(&roster.players),national,
        roster.formation_context.as_ref().ok_or("Missing cup power configuration")?.global_hard)
}
fn prepare_with_context(
    roster:&mut Capture,opponent:&Capture,tour:u32,context:&crate::preparation_context::SavedContext,
    cup:bool,rng:&mut Generator,raw:&mut Vec<u32>,
)->Result<Prepared> {
    let mut next=roster.clone();let mut generator=rng.clone();let mut draws=vec![];
    initialize(&mut next,domestic_energy(tour,context.days_since_last_match),&mut generator,&mut draws)?;
    let energy_draws=draws.len();require_existing_squad(&next)?;fix_collisions(&mut next)?;
    let use_top=next.top_club;
    let defense_preset=if cup {crate::preparation_context::power_preset(power(opponent)?,power(&next)?)?}
        else{context.defense_preset};
    let formation=crate::formation_repair::setup(&mut next,opponent,crate::formation_repair::SetupOptions {
        use_top,defense_preset,..Default::default()
    },&mut generator,&mut draws)?;
    let order=team_field(&next,"order").ok_or("Missing prepared native squad order")?;
    let first=match order {Value::Vector(v)=>v.first().copied(),Value::Object(v)=>v.first().map(|(_,v)|v.number()).transpose()?,_=>None}
        .filter(|id|id.is_finite() && *id>=0. && id.fract()==0.).ok_or("Invalid prepared native squad order")? as usize;
    next.players.get_mut(first).ok_or("Prepared native goalkeeper is absent")?.put("energy",Value::Number(100.))?;
    put_team(&mut next,"last_match",context.day_value.clone());
    let result=Prepared{energy_draws,formation_draws:draws.len()-energy_draws,used_top:formation.used_top};
    *roster=next;*rng=generator;raw.extend(draws);Ok(result)
}
/// Native reset_energy / generate_energy. The reset branch checks member
/// presence; generation checks truthiness. Every available saved field player
/// consumes one global FloatRnd word, including FloatRnd(0) after a long rest.
pub fn initialize_energy(roster:&mut Capture,mode:Energy,rng:&mut Generator,raw:&mut Vec<u32>)->Result<()> {
    rng.validate()?;
    let mut next=roster.clone();let mut generator=rng.clone();let mut draws=vec![];
    match mode {
        Energy::Reset=>for man in &mut next.players {
            if man.member("trauma_recover").is_none() {man.put("energy",Value::Number(100.))?;}
        },
        Energy::Generate{days_since_last_match}=>{
            if days_since_last_match.is_some()!=team_field(&next,"last_match").is_some()
                || days_since_last_match.is_some_and(|d|!d.is_finite()) {
                return Err("NPC energy requires exact elapsed days for the saved last_match".into());
            }
            let national=team_field(&next,"national_team").is_some_and(Value::truthy);
            let minimum=if national || days_since_last_match.is_some_and(|d|d<10.) {parameters().energy_minimum} else {100.};
            for man in &mut next.players {
                if man.member("trauma_recover").is_some_and(Value::truthy) {continue;}
                let energy=if man.placement()?[1]>=0. {
                    crate::native_math::round(minimum+generator.float(100.-minimum,&mut draws))
                } else {100.};
                man.put("energy",Value::Number(energy as f64))?;
            }
        },
    }
    *roster=next;*rng=generator;raw.extend(draws);Ok(())
}

/// First two setup_opponent callbacks, committed together. Squad repair and
/// formation selection must still follow before loading a playable cohort.
pub fn initialize(roster:&mut Capture,mode:Energy,rng:&mut Generator,raw:&mut Vec<u32>)->Result<()> {
    let mut next=roster.clone();let mut generator=rng.clone();let mut draws=vec![];
    update_effects(&mut next)?;
    initialize_energy(&mut next,mode,&mut generator,&mut draws)?;
    *roster=next;*rng=generator;raw.extend(draws);Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(fields:Vec<(&str,Value)>)->Value {Value::Object(fields.into_iter().map(|(k,v)|(k.into(),v)).collect())}
    fn skill(left:f32,level:f64)->Value {object(vec![("id",Value::Text("skill_cannon_kick".into())),
        ("level",Value::Number(level)),("progress",Value::Vector(vec![left,100.]))])}
    fn man(left:f32,level:f64,placement:[f32;2])->Value {object(vec![("energy",Value::Number(17.)),
        ("placement",Value::Vector(placement.to_vec())),("skill",object(vec![("",skill(left,level)),("",Value::Null)]))])}
    fn roster(players:Vec<Value>)->Capture {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut r=state.contact_context.restarts[1].roster.clone().unwrap();
        r.players=players;r.team_fields=vec![("rdays".into(),Value::Number(3.))];r
    }
    fn recovery(man:&mut Value,days:f64) {for (key,value) in [("trauma",6.),("trauma_recover",days),("trauma_support",1.)] {
        man.put(key,Value::Number(value)).unwrap();
    }}
    fn first_skill(man:&Value)->&Value {let Value::Object(v)=man.required("skill").unwrap() else {panic!()};&v[0].1}
    fn energy(man:&Value)->f32 {man.required("energy").unwrap().number().unwrap()}
    fn rng()->Generator {Generator{seed:1,index:0,cursor:0,words:vec![0;624]}}
    fn context()->crate::preparation_context::SavedContext {
        use crate::preparation_context::{Date,SavedContext,Standings};
        SavedContext {day:Date{year:2027,month:3,day:7},last_match:Some(Date{year:2027,month:3,day:5}),
            days_since_last_match:Some(2.),defense_preset:1,
            day_value:object(vec![("year",Value::Number(2027.)),("month",Value::Number(3.)),
                ("day",Value::Number(7.)),("dayOfWeek",Value::Number(77.))]),
            standings:Standings{division:"amateur".into(),capacity:8.,sorted_country_indices:vec![],human_position:0,ai_position:1,native_points:[Some(0.),Some(0.)]}}
    }
    fn captured()->[Capture;2] {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        state.contact_context.restarts.map(|r|r.roster.unwrap())
    }
    #[test]
    fn collisions_reserve_later_unique_tiles_and_use_square_role_in_native_order() {
        let tiles=[[3.,2.],[3.,2.],[2.,2.],[3.,4.],[3.,4.],[0.,-1.]];
        let mut r=roster(tiles.into_iter().map(|p|man(7.,1.,p)).collect());
        fix_collisions(&mut r).unwrap();
        assert_eq!(r.players.iter().map(|p|p.placement().unwrap()).collect::<Vec<_>>(),
            [[3.,2.],[4.,2.],[2.,2.],[3.,4.],[2.,5.],[0.,-1.]]);
    }
    #[test]
    fn junior_requirements_keep_general_recovery_and_native_ban_tests_distinct() {
        let mut r=roster((0..15).map(|i|{
            let mut p=man(7.,1.,[i as f32,-1.]);
            p.put("nation",Value::Text(if i<3 {"pl"} else {"de"}.into())).unwrap();p
        }).collect());
        put_team(&mut r,"country",Value::Text("pl".into()));
        r.nationality=Some(crate::roster::NationalityRules{minimum_native:Some(3.),formation_enabled:Some(true)});
        r.players[1].put("card",object(vec![("recover",Value::Vector(vec![-1.,0.,0.,0.]))])).unwrap();
        recovery(&mut r.players[2],2.);
        let error=require_existing_squad(&r).unwrap_err();assert!(error.contains("1 native replacements"),"{error}");
        // Native legionary_limit counts current field natives even if injured;
        // when it reports enough, teamRepairs does not enter native_reserve.
        for (i,p) in r.players.iter_mut().take(3).enumerate() {p.put("placement",Value::Vector(vec![i as f32,2.])).unwrap();}
        require_existing_squad(&r).unwrap();
        r.players.truncate(11);
        assert!(require_existing_squad(&r).unwrap_err().contains("general replacements"));
    }
    #[test]
    fn cup_preparation_ignores_league_standings_and_keeps_season_tour_energy_boundary() {
        let [human,ai]=captured();let mut context=context();context.defense_preset=usize::MAX;
        let before=serde_json::to_value(&ai).unwrap();
        let mut g=Generator::from_native_seed(771);let mut r=ai.clone();
        let result=prepare_cup(&mut r,&human,1,&context,&mut g,&mut vec![]).unwrap();
        assert!(result.energy_draws>0);
        let mut reset=ai.clone();
        let result=prepare_cup(&mut reset,&human,0,&context,&mut Generator::from_native_seed(771),&mut vec![]).unwrap();
        assert_eq!(result.energy_draws,0);
        let mut league=ai.clone();
        assert!(prepare(&mut league,&human,1,&context,&mut Generator::from_native_seed(771),&mut vec![]).is_err());
        assert_eq!(serde_json::to_value(&league).unwrap(),before);
    }
    #[test]
    fn prepared_opponent_has_eleven_unique_players_full_keeper_energy_and_complete_day_copy() {
        let [human,mut ai]=captured();let before=serde_json::to_value(&human).unwrap();
        let context=context();let mut generator=Generator::from_native_seed(771);let mut raw=vec![];
        let result=prepare(&mut ai,&human,1,&context,&mut generator,&mut raw).unwrap();
        assert!(result.energy_draws>0 && result.formation_draws>0);
        assert_eq!(generator.index as usize,raw.len());
        let placed:Vec<_>=ai.players.iter().filter_map(|p|{
            let pos=p.placement().unwrap();(pos[1]>=0.).then_some(pos)
        }).collect();
        assert_eq!(placed.len(),11);assert!(placed.iter().enumerate().all(|(i,p)|!placed[..i].contains(p)));
        let keeper=ai.players.iter().find(|p|p.placement().unwrap()==[3.,0.]).unwrap();assert_eq!(energy(keeper),100.);
        assert_eq!(team_field(&ai,"last_match"),Some(&context.day_value));
        assert_eq!(serde_json::to_value(human).unwrap(),before);
        let [human,mut ai]=captured();let mut generator=Generator::from_native_seed(771);
        let result=prepare(&mut ai,&human,0,&context,&mut generator,&mut vec![]).unwrap();assert_eq!(result.energy_draws,0);
    }
    #[test]
    fn unsupported_junior_branch_rolls_back_the_entire_preparation_pipeline() {
        let [human,mut ai]=captured();ai.players.truncate(7);
        let before=serde_json::to_value(&ai).unwrap();let mut generator=Generator::from_native_seed(771);
        let rng_before=serde_json::to_value(&generator).unwrap();let mut raw=vec![9];
        let error=prepare(&mut ai,&human,1,&context(),&mut generator,&mut raw).unwrap_err();
        assert!(error.contains("junior-generation"),"{error}");
        assert_eq!(serde_json::to_value(ai).unwrap(),before);
        assert_eq!(serde_json::to_value(generator).unwrap(),rng_before);assert_eq!(raw,[9]);
    }
    #[test]
    fn recovered_player_gets_skill_credit_while_still_injured_player_does_not() {
        let mut healed=man(2.,0.,[3.,1.]);recovery(&mut healed,3.);
        let mut injured=man(2.,0.,[3.,2.]);recovery(&mut injured,4.);
        let mut r=roster(vec![healed,injured,man(8.,1.,[3.,3.]),man(1.,3.,[3.,4.])]);
        update_effects(&mut r).unwrap();
        for key in ["trauma","trauma_recover","trauma_support"] {assert!(r.players[0].member(key).is_none());}
        assert_eq!(first_skill(&r.players[0]).required("level").unwrap().number().unwrap(),1.);
        assert!(first_skill(&r.players[0]).member("progress").is_none());
        assert_eq!(r.players[1].required("trauma_recover").unwrap().number().unwrap(),1.);
        assert_eq!(first_skill(&r.players[1]),&skill(2.,0.));
        assert_eq!(first_skill(&r.players[2]),&skill(5.,1.));
        assert_eq!(first_skill(&r.players[3]).required("level").unwrap().number().unwrap(),3.);
        assert!(first_skill(&r.players[3]).member("progress").is_none());
        assert_eq!(team_field(&r,"rdays"),Some(&Value::Number(0.)));
        assert_eq!(team_field(&r,"check_squad"),Some(&Value::Number(1.)));
    }
    #[test]
    fn reset_checks_recovery_member_presence_but_generation_checks_truthiness() {
        let mut zero=man(7.,1.,[3.,1.]);recovery(&mut zero,0.);
        let mut injured=man(7.,1.,[3.,2.]);recovery(&mut injured,2.);
        let mut r=roster(vec![zero,injured,man(7.,1.,[3.,3.]),man(7.,1.,[0.,-1.])]);
        put_team(&mut r,"last_match",Value::Object(vec![]));
        let mut generator=rng();let mut raw=vec![];
        initialize_energy(&mut r,Energy::Reset,&mut generator,&mut raw).unwrap();
        assert_eq!(r.players.iter().map(energy).collect::<Vec<_>>(),[17.,17.,100.,100.]);
        assert!(raw.is_empty());assert_eq!(generator.index,0);
        initialize_energy(&mut r,Energy::Generate{days_since_last_match:Some(9.)},&mut generator,&mut raw).unwrap();
        assert_eq!(r.players.iter().map(energy).collect::<Vec<_>>(),[80.,17.,80.,100.]);
        assert_eq!(raw,[0,0]);assert_eq!(generator.index,2);
    }
    #[test]
    fn long_rest_zero_range_consumes_one_global_word_per_available_field_player() {
        for elapsed in [None,Some(10.),Some(40.)] {
            let mut r=roster(vec![man(7.,1.,[3.,1.]),man(7.,1.,[3.,2.]),man(7.,1.,[0.,-1.])]);
            if elapsed.is_some() {put_team(&mut r,"last_match",Value::Object(vec![]));}
            let mut generator=rng();let mut raw=vec![];
            initialize_energy(&mut r,Energy::Generate{days_since_last_match:elapsed},&mut generator,&mut raw).unwrap();
            assert_eq!(r.players.iter().map(energy).collect::<Vec<_>>(),[100.,100.,100.]);
            assert_eq!(raw,[0,0]);assert_eq!((generator.index,generator.cursor),(2,2));
        }
    }
    #[test]
    fn national_team_uses_minimum_even_after_long_rest() {
        let mut r=roster(vec![man(7.,1.,[3.,1.])]);
        put_team(&mut r,"last_match",Value::Object(vec![]));put_team(&mut r,"national_team",Value::Number(1.));
        initialize_energy(&mut r,Energy::Generate{days_since_last_match:Some(40.)},&mut rng(),&mut vec![]).unwrap();
        assert_eq!(energy(&r.players[0]),80.);
    }
    #[test]
    fn initialization_failure_rolls_back_prior_recovery_skill_energy_and_rng_changes() {
        let mut healed=man(2.,0.,[3.,1.]);recovery(&mut healed,3.);
        let mut invalid=man(8.,1.,[3.,2.]);invalid.put("placement",Value::Null).unwrap();
        let mut r=roster(vec![healed,invalid]);
        let before=serde_json::to_value(&r).unwrap();let mut generator=rng();let mut raw=vec![9];
        assert!(initialize(&mut r,Energy::Generate{days_since_last_match:None},&mut generator,&mut raw).is_err());
        assert_eq!(serde_json::to_value(&r).unwrap(),before);
        assert_eq!(serde_json::to_value(&generator).unwrap(),serde_json::to_value(rng()).unwrap());
        assert_eq!(raw,[9]);
        r.players[1].put("skill",object(vec![("",object(vec![("progress",Value::Null)]))])).unwrap();
        let before=serde_json::to_value(&r).unwrap();
        assert!(update_effects(&mut r).is_err());assert_eq!(serde_json::to_value(&r).unwrap(),before);
    }
    #[test]
    fn explicit_elapsed_days_are_required_for_saved_last_match() {
        let mut r=roster(vec![man(7.,1.,[3.,1.])]);
        assert!(initialize_energy(&mut r,Energy::Generate{days_since_last_match:Some(2.)},&mut rng(),&mut vec![]).is_err());
        put_team(&mut r,"last_match",Value::Object(vec![]));
        assert!(initialize_energy(&mut r,Energy::Generate{days_since_last_match:None},&mut rng(),&mut vec![]).is_err());
        assert!(initialize_energy(&mut r,Energy::Generate{days_since_last_match:Some(f32::NAN)},&mut rng(),&mut vec![]).is_err());
    }
}
