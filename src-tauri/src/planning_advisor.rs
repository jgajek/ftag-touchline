//! Rust-owned campaign planning captures. Clients choose simulation settings,
//! but cannot replace captured squads, manager data or the bound save.
use crate::{editor::Session,format::Result,planning_capture::Snapshot,
    planning_preparation::{self,Binding},saved_preparation,simulation_save::OpponentPreparationSeeds,
    simulation_context::MatchContext,turn_search::Priority};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::sync::{Arc,Mutex,OnceLock};

#[derive(Clone,Serialize)]
pub struct Capture {
    pub capture:String,pub fingerprint:String,pub preparation_fingerprint:String,pub club:String,pub opponent:String,
    pub date:crate::live_fixture::Date,pub competition_hint:String,
    pub clubs:[crate::live_fixture::Club;2],
    pub manager_inputs_observed:bool,
    #[serde(skip_serializing_if="Option::is_none")] pub fixture:Option<crate::planning_fixture::Summary>,
}
#[derive(Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub capture:String,pub seeds:OpponentPreparationSeeds,
    #[serde(default)] pub context:MatchContext,
    #[serde(default)] pub priority:Priority,
    #[serde(default="enabled")] pub manager_decisions:bool,
    #[serde(default)] pub health_candidate:bool,
    #[serde(default)] pub formation_candidate:bool,
    #[serde(default)] pub follow_refinement:Option<crate::preparation_follow::Mode>,
    #[serde(default)] pub use_observed_fixture:bool,
}
fn enabled()->bool {true}
#[derive(Serialize)]
pub struct Response {
    #[serde(skip_serializing_if="Option::is_none")] pub startup_unavailable:Option<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub startup_rng:Option<StartupRng>,
    pub capture:String,pub fingerprint:String,pub advice:crate::preparation_advice::Advice,
    pub seeds:OpponentPreparationSeeds,pub warnings:Vec<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub observed_fixture:Option<crate::planning_fixture::Summary>,
}
#[derive(Serialize)]
pub struct StartupRng {pub entry_seed:u32,pub entry_index:u32,pub action_seed:u32,pub current:bool}
struct Entry {public:Capture,observed:Vec<u8>,binding:Binding,global_generator:Option<crate::draw_forecast::Generator>,startup_weather:Option<crate::startup_weather::Captured>,startup_notes:Option<crate::startup_notes::Captured>,startup_network:Option<crate::startup_network::Captured>,startup_host:Option<crate::startup_host::Captured>}
#[derive(Default)]
pub struct Registry {serial:u64,current:Option<Arc<Entry>>}
pub fn registry()->&'static Mutex<Registry> {
    static REGISTRY:OnceLock<Mutex<Registry>>=OnceLock::new();
    REGISTRY.get_or_init(||Mutex::new(Registry::default()))
}
/// Immutable job lease, safe to evaluate after releasing the registry lock.
/// Call validate again with a fresh game read before returning its result.
pub struct Job {entry:Arc<Entry>,request:Request}
impl Registry {
    pub fn capture(&mut self,session:&Session,observed:&Snapshot)->Result<Capture> {
        let binding=planning_preparation::bind(session,observed)?;
        let bytes=observed.virtual_binding_bytes()?;
        self.serial=self.serial.checked_add(1).ok_or("Restart Touchline to refresh planning captures")?;
        let fingerprint=binding.original_fingerprint.clone();
        let token=Sha256::digest(serde_json::to_vec(&(&fingerprint,&bytes,self.serial)).map_err(|e|e.to_string())?)
            .iter().map(|b|format!("{b:02x}")).collect();
        let name=|side:usize|->Result<String>{Ok(observed.teams[side].required("name")?.text().ok_or("Missing planning club name")?.into())};
        let preparation_fingerprint=Sha256::digest(&bytes).iter().map(|b|format!("{b:02x}")).collect();
        let public=Capture{capture:token,fingerprint,preparation_fingerprint,club:name(0)?,opponent:name(1)?,date:observed.date.clone(),competition_hint:observed.competition_hint.clone(),clubs:observed.identities()?,manager_inputs_observed:observed.decision_inputs_version==1,
            fixture:observed.fixture.as_ref().map(|f|f.summary(&observed.identities()?)).transpose()?};
        self.current=Some(Arc::new(Entry{public:public.clone(),observed:bytes,binding,global_generator:observed.global_generator.clone(),startup_weather:observed.startup_weather.clone(),startup_notes:observed.startup_notes.clone(),startup_network:observed.startup_network.clone(),startup_host:observed.startup_host.clone()}));
        Ok(public)
    }
    pub fn validate(&self,session:&Session,observed:&Snapshot,token:&str)->Result<()> {
        let entry=self.current.as_ref().filter(|e|e.public.capture==token)
            .ok_or("Refresh campaign planning; this capture is no longer available")?;
        if entry.public.fingerprint!=saved_preparation::fingerprint(session) {
            return Err("The loaded save changed; refresh campaign planning".into());
        }
        if entry.observed!=observed.virtual_binding_bytes()? {
            return Err("The campaign planning screen changed; read its squads again before comparing".into());
        }
        Ok(())
    }
    /// Bind a future startup replay to this exact planning entry stream. This
    /// checks ancestry only; it does not certify complete startup simulation.
    pub fn validate_rng_entry(&self,session:&Session,observed:&Snapshot,token:&str)->Result<()> {
        self.validate(session,observed,token)?;
        let expected=self.current.as_ref().unwrap().global_generator.as_ref().ok_or("Refresh planning to capture its startup generator")?;
        let actual=observed.global_generator.as_ref().ok_or("The planning startup generator is unavailable")?;
        actual.validate()?;
        if expected!=actual {return Err("The planning random stream changed; capture it again before predicting startup".into());}
        Ok(())
    }
    pub fn job(&self,session:&Session,observed:&Snapshot,request:&Request)->Result<Job> {
        self.validate(session,observed,&request.capture)?;
        let entry=self.current.as_ref().unwrap().clone();
        Ok(Job{entry,request:request.clone()})
    }
    pub fn validate_weather_entry(&self,session:&Session,observed:&Snapshot,token:&str)->Result<()> {
        self.validate_rng_entry(session,observed,token)?;
        let expected=self.current.as_ref().unwrap().startup_weather.as_ref().ok_or("Refresh planning to capture weather startup inputs")?;
        let actual=observed.startup_weather.as_ref().ok_or("Weather startup inputs are unavailable")?;
        actual.validate(observed.fixture.as_ref().ok_or("Missing weather startup fixture")?)?;
        if expected!=actual {return Err("The weather startup inputs changed; capture planning again".into());}
        Ok(())
    }
    pub fn validate_campaign_entry(&self,session:&Session,observed:&Snapshot,token:&str)->Result<()> {
        self.validate_weather_entry(session,observed,token)?;
        let expected=self.current.as_ref().unwrap().startup_notes.as_ref().ok_or("Refresh planning to capture repair notifications")?;
        let actual=observed.startup_notes.as_ref().ok_or("Repair notification state is unavailable")?;
        actual.validate()?;
        if expected!=actual {return Err("Startup repair notifications changed; capture planning again".into());}
        Ok(())
    }
    pub fn validate_tactical_entry(&self,session:&Session,observed:&Snapshot,token:&str)->Result<()> {
        self.validate_campaign_entry(session,observed,token)?;
        let expected=self.current.as_ref().unwrap().startup_network.as_ref().ok_or("Refresh planning to capture network-handler state")?;
        let actual=observed.startup_network.as_ref().ok_or("Network-handler startup state is unavailable")?;
        actual.validate()?;
        if expected!=actual {return Err("Startup network-handler state changed; capture planning again".into());}
        Ok(())
    }
    /// Entry readiness only. Empty host queues do not certify callbacks that
    /// the native startup itself will submit later (notably SaveRetailDump).
    pub fn validate_startup_entry(&self,session:&Session,observed:&Snapshot,token:&str)->Result<()> {
        self.validate_tactical_entry(session,observed,token)?;
        let expected=self.current.as_ref().unwrap().startup_host.as_ref().ok_or("Refresh planning to capture host-command queues")?;
        let actual=observed.startup_host.as_ref().ok_or("Startup host-command queues are unavailable")?;
        actual.validate()?;
        if expected!=actual {return Err("Startup host-command queues changed; capture planning again".into());}
        actual.require_idle()
    }
}
impl Job {
    pub fn startup_host(&self)->Option<&crate::startup_host::Captured> {self.entry.startup_host.as_ref()}
    pub fn startup_network(&self)->Option<&crate::startup_network::Captured> {self.entry.startup_network.as_ref()}
    pub fn startup_notes(&self)->Option<&crate::startup_notes::Captured> {self.entry.startup_notes.as_ref()}
    /// Captured entry stream for internal startup replay. Explicit virtual
    /// prepare/advise continues to use Request.seeds and never substitutes it.
    pub fn startup_generator(&self)->Result<&crate::draw_forecast::Generator> {
        self.entry.global_generator.as_ref().ok_or_else(||"No captured planning startup generator".into())
    }
    /// First native startup callback only. Its result is an entry to remaining
    /// manager/repair/UI work, not a predicted kickoff state.
    pub fn replay_startup_weather(&self)->Result<crate::startup_weather::Replay> {
        let weather=self.entry.startup_weather.as_ref().ok_or("No captured weather startup inputs")?;
        crate::startup_weather::replay(&weather.input,self.startup_generator()?)
    }
    fn settings(&self)->Result<(OpponentPreparationSeeds,MatchContext,bool)> {
        let r=&self.request;
        if !r.use_observed_fixture {return Ok((r.seeds,r.context.clone(),true));}
        let fixture=self.entry.public.fixture.as_ref().ok_or("Read the scheduled fixture before using observed settings")?;
        let mut seeds=r.seeds;if let Some(round)=fixture.league_round {seeds.tour=round;}
        Ok((seeds,fixture.context()?,fixture.human_home))
    }
    pub fn prepare(&self)->Result<crate::simulation::State> {
        let r=&self.request;
        let (seeds,context,human_home)=self.settings()?;
        if seeds.tour>1000 {return Err("Choose a simulation league round from 0 to 1000".into());}
        crate::simulation_save::prepare_observed_oriented_seeded_match(&self.entry.binding.session,
            self.entry.binding.teams,seeds,&context,r.manager_decisions,human_home)
    }
    pub fn advise(&self)->Result<Response> {self.advise_state(self.prepare()?,None)}
    pub fn advise_scheduled(&self,session:&Session,startup:&crate::scheduled_startup::LiveCapture)->Result<Response>{
        if !self.request.use_observed_fixture || !self.request.manager_decisions{return Err("Scheduled RNG requires the observed fixture".into());}
        let projected=crate::scheduled_startup::project(session,&startup.planning,&startup.inputs)?;
        let rng=StartupRng{entry_seed:projected.entry.seed,entry_index:projected.entry.index,action_seed:projected.action_seed,current:true};
        self.advise_state(projected.kickoff,Some(rng))
    }
    fn advise_state(&self,state:crate::simulation::State,startup_rng:Option<StartupRng>)->Result<Response> {
        let r=&self.request;
        let advice=crate::preparation_follow::advise(&state,r.priority,r.health_candidate,
            r.formation_candidate||r.follow_refinement.is_none(),r.follow_refinement.unwrap_or(crate::preparation_follow::Mode::Complete))?;
        let mut warnings:Vec<String>=vec!["Uses the displayed campaign squads and manager, with the loaded campaign's remaining context. The opponent's preparation is preserved".into(),
            "Explicit virtual kickoff roll sequences; this does not predict the scheduled match's startup RNG".into()];
        if startup_rng.is_some(){
            warnings.retain(|w|!w.starts_with("Explicit virtual kickoff"));
            warnings.push("Uses the game's recorded pre-match startup rolls. Background activity or later preparation changes can invalidate them; refresh the kickoff forecast immediately before starting".into());
        }
        if !r.manager_decisions && startup_rng.is_none() {warnings.push("Manager talks are excluded from this simulation".into());}
        if r.manager_decisions && !self.entry.public.manager_inputs_observed {
            warnings.push("Manager abilities and previous Important-talk use come from the loaded save; refresh planning to read them from the game".into());
        }
        if r.use_observed_fixture && startup_rng.is_none() {warnings.push("Uses the observed fixture's competition, weather, home/away assignment and available round/leg facts. Roll sequences remain virtual".into());}
        Ok(Response{startup_unavailable:None,startup_rng,capture:self.entry.public.capture.clone(),fingerprint:self.entry.public.fingerprint.clone(),
            advice,seeds:self.settings()?.0,warnings,observed_fixture:r.use_observed_fixture.then(||self.entry.public.fixture.clone()).flatten()})
    }
}
