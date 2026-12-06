//! Read-only Touchline entry for repeatable save-derived virtual matches.
use crate::{editor::Session,format::Result,simulation_save::{self,OpponentPreparationSeeds},
    simulation_context::MatchContext,preparation_advice::Advice,turn_search::Priority};
use serde::{Deserialize,Serialize};

#[derive(Serialize)]
pub struct Catalog {
    pub fingerprint:String,pub clubs:Vec<simulation_save::Club>,pub profile_team:u32,
    pub profile_club:String,pub manager:String,pub path:String,
}
pub fn fingerprint(session:&Session)->String {
    session.fingerprint.iter().map(|b|format!("{b:02x}")).collect()
}
pub fn catalog(session:&Session)->Result<Catalog> {
    let manager=session.manager_profile();
    Ok(Catalog {fingerprint:fingerprint(session),clubs:simulation_save::clubs(session)?,
        profile_team:session.save.follow(session.team)?,profile_club:session.save.string(session.save.field(session.team,"name")?)?,
        manager:format!("{} {}",manager.name,manager.surname).trim().into(),
        path:session.path.to_string_lossy().into()})
}
fn enabled()->bool {true}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub fingerprint:String,pub teams:[u32;2],pub seeds:OpponentPreparationSeeds,
    #[serde(default)] pub context:MatchContext,
    #[serde(default)] pub priority:Priority,
    #[serde(default="enabled")] pub manager_decisions:bool,
    #[serde(default)] pub health_candidate:bool,
    #[serde(default)] pub formation_candidate:bool,
    #[serde(default,skip_serializing_if="Option::is_none")] pub follow_refinement:Option<crate::preparation_follow::Mode>,
}
#[derive(Serialize)]
pub struct Response {
    pub fingerprint:String,pub advice:Advice,pub manager_decisions:bool,
    pub seeds:OpponentPreparationSeeds,pub warnings:Vec<String>,
}
pub fn prepare(session:&Session,request:&Request)->Result<crate::simulation::State> {
    if request.fingerprint!=fingerprint(session) {return Err("The loaded save changed; choose the clubs again".into());}
    let opener=request.context.league==Some(crate::simulation_context::LeagueFixture::SeasonStart);
    if opener && request.seeds.tour!=0 {return Err("A virtual league opener requires season round zero".into());}
    // Explicit virtual cups can also occur before the first league round.
    // League saved-season requests retain their positive-round requirement.
    let minimum=if request.context.cup.is_some() {0}else{1};
    if !opener && !(minimum..=1000).contains(&request.seeds.tour) {return Err(format!("Choose a simulation league round from {minimum} to 1000"));}
    if request.manager_decisions {
        simulation_save::prepare_managed_opponent_seeded_match(session,request.teams,request.seeds,
            simulation_save::Preparation::Saved,&request.context,None)
    } else {
        simulation_save::prepare_opponent_seeded_match(session,request.teams,request.seeds,
            simulation_save::Preparation::Saved,&request.context)
    }
}
pub fn advise(session:&Session,request:&Request)->Result<Response> {
    let state=prepare(session,request)?;
    let mut warnings=vec!["Virtual match using the loaded save and chosen roll sequences; this does not predict a scheduled match's startup RNG".into()];
    if !request.manager_decisions {warnings.push("Manager talks are excluded from this simulation".into());}
    if request.context.league.is_some() {
        warnings.push("Virtual season opener: saved division membership, no played matches and native first-round energy preparation; the saved league and campaign are unchanged".into());
    }
    let advice=crate::preparation_follow::advise(&state,request.priority,request.health_candidate,
        request.formation_candidate||request.follow_refinement.is_none(),request.follow_refinement.unwrap_or(crate::preparation_follow::Mode::Complete))?;
    Ok(Response {fingerprint:request.fingerprint.clone(),advice,
        manager_decisions:request.manager_decisions,seeds:request.seeds,warnings})
}
