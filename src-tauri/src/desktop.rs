use crate::{
    editor::{Edits, Session, Snapshot, WriteResult},
    format::Result,
};
use serde::Serialize;
use std::{fs, path::PathBuf, sync::{Arc,Mutex}};
use tauri::State;
#[derive(Default)]
struct AppState(Mutex<Option<Arc<Session>>>);
#[derive(Serialize)]
struct Slot {
    path: String,
    name: String,
    edition: String,
    source: String,
    size: u64,
    modified: u64,
}
pub(crate) fn registry_value(key: &str, name: &str) -> Option<String> {
    let o = std::process::Command::new("reg")
        .args(["query", key, "/v", name])
        .creation_flags_hidden()
        .output()
        .ok()?;
    String::from_utf8_lossy(&o.stdout).lines().find_map(|l| {
        l.split_once("REG_EXPAND_SZ")
            .or_else(|| l.split_once("REG_SZ"))
            .map(|(_, v)| v.trim().to_string())
    })
}
#[tauri::command]
async fn discover_saves() -> Result<Vec<Slot>> {
    tauri::async_runtime::spawn_blocking(discover_save_slots)
        .await
        .map_err(|e| format!("Save discovery failed: {e}"))
}

fn discover_save_slots() -> Vec<Slot> {
    let profile = registry_value(r"HKCU\Software\Creoteam\Football Tactics", "profile")
        .unwrap_or_else(|| r"Creoteam\Football Tactics".into());
    let mut local = vec![];
    if let Some(p) = std::env::var_os("FTAG_PROFILE_DIR") {
        local.push(PathBuf::from(p).join("saveGame"));
    }
    if let Some(p) = dirs::document_dir() {
        local.push(p.join(&profile).join("saveGame"));
    }
    if let Some(p) = dirs::data_local_dir() {
        local.push(p.join(&profile).join("saveGame"));
    }
    let mut steam = vec![];
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(p) = std::env::var_os(var) {
            steam.push(PathBuf::from(p).join("Steam/userdata"));
        }
    }
    if let Some(p) = std::env::var_os("FTAG_STEAM_ROOT") {
        steam.push(PathBuf::from(p).join("userdata"));
    }
    if let Some(p) = registry_value(r"HKCU\Software\Valve\Steam", "SteamPath") {
        steam.push(PathBuf::from(p).join("userdata"));
    }
    let mut folders: Vec<_> = local.into_iter().map(|p| (p, true)).collect();
    for root in steam {
        if let Ok(users) = fs::read_dir(root) {
            for user in users.flatten() {
                folders.push((user.path().join("375530/remote"), false));
            }
        }
    }
    let mut result: Vec<Slot> = vec![];
    for (folder, active) in folders {
        if let Ok(files) = fs::read_dir(folder) {
            for f in files.flatten() {
                let name = f.file_name().to_string_lossy().to_string();
                if !is_slot(&name) {
                    continue;
                }
                if !active
                    && result
                        .iter()
                        .any(|s| s.name == name && s.source == "Active local profile")
                {
                    continue;
                }
                if let Ok(m) = f.metadata() {
                    let path = fs::canonicalize(f.path())
                        .unwrap_or_else(|_| f.path())
                        .display()
                        .to_string()
                        .trim_start_matches(r"\\?\")
                        .to_string();
                    if result.iter().any(|x| x.path.eq_ignore_ascii_case(&path)) {
                        continue;
                    }
                    let edition = if name.starts_with("dlc3_") {
                        "World Championship"
                    } else if name.starts_with("dlc2_") {
                        "Manager's Journey"
                    } else if name.starts_with("dlc_") {
                        "Football Stars"
                    } else {
                        "Base game"
                    };
                    result.push(Slot {
                        path,
                        name,
                        edition: edition.into(),
                        source: if active {
                            "Active local profile"
                        } else {
                            "Steam copy"
                        }
                        .into(),
                        size: m.len(),
                        modified: m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|t| t.as_secs())
                            .unwrap_or(0),
                    });
                }
            }
        }
    }
    result.sort_by(|a, b| {
        (b.source == "Active local profile")
            .cmp(&(a.source == "Active local profile"))
            .then(b.modified.cmp(&a.modified))
    });
    result
}

fn is_slot(n: &str) -> bool {
    ["single_", "dlc_single_", "dlc2_single_", "dlc3_single_"]
        .iter()
        .any(|p| {
            n.strip_prefix(p)
                .map(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
                .unwrap_or(false)
        })
}
trait HiddenCommand {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}
impl HiddenCommand for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(0x08000000);
        }
        self
    }
}
#[tauri::command]
async fn open_save(path: String, state: State<'_, AppState>) -> Result<Snapshot> {
    let session = tauri::async_runtime::spawn_blocking(move || Session::open(PathBuf::from(path)))
        .await
        .map_err(|e| e.to_string())??;
    let snapshot = session.snapshot()?;
    *state.0.lock().map_err(|e| e.to_string())? = Some(Arc::new(session));
    Ok(snapshot)
}
#[tauri::command]
fn list_substitutions(
    scene: crate::play_calculator::Scene,
    context: crate::discipline::Captured,
    team: u8,
) -> Result<Vec<crate::substitution_decisions::OptionView>> {
    crate::substitution_decisions::options(&scene, &context, team)
}
#[tauri::command]
fn preview_substitution(
    scene: crate::play_calculator::Scene,
    context: crate::discipline::Captured,
    choice: crate::substitution_decisions::Choice,
) -> Result<crate::substitution_decisions::Preview> {
    crate::substitution_decisions::preview(&scene, &context, &choice)
}
#[tauri::command]
fn preview_restart(
    scene: crate::play_calculator::Scene,
    context: crate::discipline::Captured,
    choice: crate::restart_decisions::Choice,
    snapshot: Option<crate::draw_forecast::Snapshot>,
) -> Result<crate::restart_decisions::Preview> {
    crate::restart_decisions::preview_with_snapshot(&scene, &context, &choice, snapshot.as_ref())
}
#[tauri::command]
async fn advise_match_preparation(
    state:crate::simulation::State,
    priority:Option<crate::turn_search::Priority>,
    health_candidate:Option<bool>,
    formation_candidate:Option<bool>,
    follow_refinement:Option<crate::preparation_follow::Mode>,
    fixture_observation:Option<crate::live_fixture::Observation>,
    execution_snapshot:Option<crate::match_execution::Snapshot>,
)->Result<crate::preparation_advice::Advice> {
    tauri::async_runtime::spawn_blocking(move||{
    let mut state=state;
    if let Some(packet)=execution_snapshot {state.contact_context=packet.restore(&state.contact_context)?;}
    if let Some(fixture)=fixture_observation {state.cup=fixture.for_state(&state)?;}
    crate::preparation_follow::advise(&state,priority.unwrap_or(crate::turn_search::Priority::Balanced),
        health_candidate.unwrap_or(true),formation_candidate.unwrap_or(true)||follow_refinement.is_none(),
        follow_refinement.unwrap_or(crate::preparation_follow::Mode::Complete))})
        .await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn club_advisor_inputs(state:State<'_,AppState>)->Result<crate::club_advisor::AdviceInputs> {
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open a save first")?;
    tauri::async_runtime::spawn_blocking(move||crate::club_advisor::read(&session))
        .await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn club_advisor_forecast(actions:Vec<crate::transfer_forecast::Action>,state:State<'_,AppState>)->Result<crate::transfer_forecast::Forecast> {
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open a save first")?;
    tauri::async_runtime::spawn_blocking(move||{
        let request=crate::transfer_forecast::request(&session,&actions)?;
        let snapshot=crate::live_match::read_transfer_forecast(&request)?;
        crate::transfer_forecast::replay(&snapshot,&actions)
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn roster_flexibility_opponents(additional:Vec<u32>,state:State<'_,AppState>)->Result<crate::roster_flexibility::Pool> {
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open a save first")?;
    tauri::async_runtime::spawn_blocking(move||crate::roster_flexibility::opponents(&session,&additional))
        .await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn saved_preparation_catalog(state:State<'_,AppState>)->Result<crate::saved_preparation::Catalog> {
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open a save first")?;
    tauri::async_runtime::spawn_blocking(move||crate::saved_preparation::catalog(&session))
        .await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn capture_campaign_preparation(state:State<'_,AppState>)->Result<crate::planning_advisor::Capture> {
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open the current campaign save first")?;
    let capture=tauri::async_runtime::spawn_blocking(move||{
        let observed=crate::live_match::read_planning()?;
        crate::planning_advisor::registry().lock().map_err(|e|e.to_string())?.capture(&session,&observed)
    }).await.map_err(|e|e.to_string())??;
    let guard=state.0.lock().map_err(|e|e.to_string())?;
    if guard.as_ref().is_none_or(|s|crate::saved_preparation::fingerprint(s)!=capture.fingerprint) {
        return Err("The loaded save changed while reading campaign planning; read it again".into());
    }
    Ok(capture)
}
#[tauri::command]
async fn forecast_campaign_kickoff(priority:Option<crate::turn_search::Priority>,state:State<'_,AppState>)
    ->Result<crate::scheduled_startup::Forecast>{
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open the current campaign save first")?;
    let fingerprint=crate::saved_preparation::fingerprint(&session);
    let lease_fingerprint=fingerprint.clone();
    let result=tauri::async_runtime::spawn_blocking(move||{
        for _ in 0..2{
            let observed=crate::live_match::read_scheduled_planning()?;
            let mut forecast=observed.forecast(&session,priority.unwrap_or_default())?;
            let current=crate::live_match::read_scheduled_planning()?;
            if observed.same_entry(&current)?{
                forecast.expires_in_seconds=forecast.expires_in_seconds.min(current.lifetime()?);
                forecast.capture=Some(crate::scheduled_startup::retain(current,lease_fingerprint,forecast.expires_in_seconds)?);
                return Ok(forecast);
            }
        }
        Err("Background activity changed the startup RNG; refresh the kickoff forecast".to_string())
    }).await.map_err(|e|e.to_string())??;
    if state.0.lock().map_err(|e|e.to_string())?.as_ref().is_none_or(|s|crate::saved_preparation::fingerprint(s)!=fingerprint){
        return Err("The loaded save changed while predicting kickoff; refresh the forecast".into());
    }
    Ok(result)
}
#[tauri::command]
async fn validate_campaign_kickoff(capture:String,state:State<'_,AppState>)->Result<crate::scheduled_startup::Validation>{
    let fingerprint=state.0.lock().map_err(|e|e.to_string())?.as_ref().map(|s|crate::saved_preparation::fingerprint(s)).ok_or("Open the current campaign save first")?;
    let check_fingerprint=fingerprint.clone();
    let result=tauri::async_runtime::spawn_blocking(move||{
        crate::scheduled_startup::leased_entry(&capture,&fingerprint)?;
        match crate::live_match::read_scheduled_planning(){
            Ok(current)=>crate::scheduled_startup::validate_lease(&capture,&fingerprint,&current),
            Err(error) if error.starts_with("A tactical match is active")=>Ok(crate::scheduled_startup::Validation{status:"in_match".into(),expires_in_seconds:0}),
            Err(error)=>Err(error),
        }
    }).await.map_err(|e|e.to_string())??;
    if state.0.lock().map_err(|e|e.to_string())?.as_ref().is_none_or(|s|crate::saved_preparation::fingerprint(s)!=check_fingerprint){
        return Err("The loaded save changed; refresh from game".into());
    }
    Ok(result)
}
#[tauri::command]
async fn advise_campaign_preparation(request:crate::planning_advisor::Request,state:State<'_,AppState>)
    ->Result<crate::planning_advisor::Response> {
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open the current campaign save first")?;
    let response=tauri::async_runtime::spawn_blocking(move||{
        let observed=crate::live_match::read_planning()?;
        let job=crate::planning_advisor::registry().lock().map_err(|e|e.to_string())?.job(&session,&observed,&request)?;
        let startup_read=if request.use_observed_fixture && request.manager_decisions {crate::live_match::read_scheduled_planning()}
            else{Err("Current game startup requires the observed fixture and manager effects".into())};
        let unavailable=startup_read.as_ref().err().cloned();let startup=startup_read.ok();
        let mut response=if let Some(startup)=startup.as_ref(){
            crate::planning_advisor::registry().lock().map_err(|e|e.to_string())?.validate(&session,&startup.planning,&request.capture)?;
            match job.advise_scheduled(&session,startup){
                Ok(response)=>response,
                Err(error)=>{let mut fallback=job.advise()?;fallback.startup_unavailable=Some(error);fallback}
            }
        }else{let mut fallback=job.advise()?;fallback.startup_unavailable=unavailable;fallback};
        let current=crate::live_match::read_planning()?;
        if let Some(rng)=&mut response.startup_rng{
            rng.current=startup.as_ref().is_some_and(|s|s.planning.global_generator==current.global_generator);
            if !rng.current{response.warnings.push("Startup RNG changed during the full comparison. Its recorded-roll scenarios remain available; refresh the upcoming-kickoff forecast for the current opening".into());}
        }
        crate::planning_advisor::registry().lock().map_err(|e|e.to_string())?.validate(&session,&current,&request.capture)?;
        Ok::<_,String>(response)
    }).await.map_err(|e|e.to_string())??;
    let guard=state.0.lock().map_err(|e|e.to_string())?;
    if guard.as_ref().is_none_or(|s|crate::saved_preparation::fingerprint(s)!=response.fingerprint) {
        return Err("The loaded save changed during the comparison; refresh campaign planning".into());
    }
    Ok(response)
}
#[tauri::command]
async fn advise_saved_preparation(request:crate::saved_preparation::Request,state:State<'_,AppState>)
    ->Result<crate::saved_preparation::Response> {
    let session=state.0.lock().map_err(|e|e.to_string())?.as_ref().cloned().ok_or("Open a save first")?;
    tauri::async_runtime::spawn_blocking(move||crate::saved_preparation::advise(&session,&request))
        .await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn evaluate_turn(
    scene: crate::play_calculator::Scene,
    snapshot: crate::draw_forecast::Snapshot,
    context: crate::discipline::Captured,
    options: Option<crate::turn_search::Options>,
    native_ai_snapshot: Option<crate::native_ai::Snapshot>,
    execution_snapshot:Option<crate::match_execution::Snapshot>,
) -> Result<crate::turn_search::Evaluation> {
    tauri::async_runtime::spawn_blocking(move || {
        let input=serde_json::json!({"scene":&scene,"snapshot":&snapshot,"context":&context,"options":&options,
            "nativeAiSnapshot":&native_ai_snapshot,"executionSnapshot":&execution_snapshot});
        let result=(||{let ai=native_ai_snapshot.as_ref().ok_or("AI reply prediction is unavailable for this game capture. Refresh the match; if it persists, the installed game scripts need compatibility verification.")?;
        let context=match execution_snapshot {Some(packet)=>packet.restore(&context)?,None=>context};
        crate::recommendation_cache::evaluate_with_ai(
            &scene,
            &snapshot,
            &context,
            options.unwrap_or_default(),
            Some(ai),
        )})();
        crate::match_diagnostics::record(crate::match_diagnostics::Kind::Prediction,
            &serde_json::json!({"command":"evaluate_turn","input":input,"output":&result}));
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn evaluate_match_policy(
    scene:crate::play_calculator::Scene,snapshot:crate::draw_forecast::Snapshot,
    context:crate::discipline::Captured,plan:crate::match_policy::Policy,clubs:crate::match_policy::Clubs,
    native_ai_snapshot:crate::native_ai::Snapshot,allow_end_turn:Option<bool>,
    execution_snapshot:Option<crate::match_execution::Snapshot>,
    live_review_capture:Option<String>,requested:Option<crate::simulation::Objectives>,
)->Result<crate::live_review::Advice> {
    tauri::async_runtime::spawn_blocking(move||{
        let input=serde_json::json!({"scene":&scene,"snapshot":&snapshot,"context":&context,"plan":&plan,"clubs":&clubs,
            "nativeAiSnapshot":&native_ai_snapshot,"executionSnapshot":&execution_snapshot,"allowEndTurn":&allow_end_turn});
        let result=(||{let context=match execution_snapshot {Some(packet)=>packet.restore(&context)?,None=>context};
        let _=(live_review_capture,requested); // Full-match review remains a separate checkpoint operation.
        Ok(crate::live_review::Advice{advice:crate::match_policy::evaluate_live(
            &scene,&snapshot,&context,&plan,&clubs,&native_ai_snapshot,allow_end_turn.unwrap_or(true))?,endgame_review:None})})();
        crate::match_diagnostics::record(crate::match_diagnostics::Kind::Prediction,
            &serde_json::json!({"command":"evaluate_match_policy","input":input,"output":&result}));
        result
        }).await.map_err(|e|e.to_string())?
}
/// Complete, explicitly supplied virtual/live-producer checkpoint. The ordinary
/// live command cannot call this until its producer supplies the missing facts.
#[tauri::command]
async fn evaluate_checkpoint_policy(
    checkpoint:crate::match_checkpoint::Checkpoint,plan:crate::match_policy::Policy,
    clubs:crate::match_policy::Clubs,ledger:Option<crate::endgame_review::Ledger>,
)->Result<crate::endgame_review::Response> {
    tauri::async_runtime::spawn_blocking(move||{
        let current=checkpoint.restore()?;
        crate::endgame_review::evaluate(&current,&plan,&clubs,&checkpoint,ledger.as_ref())
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn forecast_play(
    scene: crate::play_calculator::Scene,
    snapshot: crate::draw_forecast::Snapshot,
    context: crate::discipline::Captured,
) -> Result<crate::movement::Replay> {
    crate::movement::forecast(&scene, &snapshot, &context)
}
#[tauri::command]
fn forecast_cross(
    scene: crate::play_calculator::Scene,
    snapshot: crate::draw_forecast::Snapshot,
    context: Option<crate::discipline::Captured>,
) -> Result<crate::crossing::Replay> {
    crate::crossing::forecast_with_context(&scene, &snapshot, context.as_ref())
}
#[tauri::command]
fn forecast_penalty(
    scene: crate::play_calculator::Scene,
    snapshot: crate::draw_forecast::Snapshot,
    penalty: crate::penalty_advice::State,
) -> Result<crate::penalty_advice::Advice> {
    crate::penalty_advice::recommend(&scene, &snapshot, &penalty)
}
#[tauri::command]
fn forecast_draws(
    snapshot: crate::draw_forecast::Snapshot,
    duel: crate::draw_forecast::Duel,
) -> Result<crate::draw_forecast::Forecast> {
    crate::draw_forecast::forecast(&snapshot, &duel)
}
#[tauri::command]
fn calculate_play(
    scene: crate::play_calculator::Scene,
) -> Result<crate::play_calculator::Analysis> {
    crate::play_calculator::calculate(&scene)
}
#[tauri::command]
fn preview_player_action(
    edits: Edits,
    player: u32,
    action: crate::player_rules::RuleAction,
    state: State<'_, AppState>,
) -> Result<Snapshot> {
    let lock = state.0.lock().map_err(|e| e.to_string())?;
    let session = lock.as_ref().ok_or("Open a save first")?;
    let (bytes, _) = session.edited(&edits)?;
    let current = Session::from_bytes(session.path.clone(), bytes)?;
    crate::player_rules::apply(&current, player, &action)?.snapshot()
}
#[tauri::command]
async fn choose_file(save: bool) -> Result<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || file_dialog(save, false))
        .await
        .map_err(|e| e.to_string())?
}
#[cfg(windows)]
fn file_dialog(save: bool, image: bool) -> Result<Option<String>> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buffer = vec![0u16; 32768];
    let filter: Vec<u16> = if image {
        "Images (PNG, JPEG, WebP, TGA)\0*.png;*.jpg;*.jpeg;*.webp;*.tga\0\0"
    } else {
        "Game saves (all files)\0*\0\0"
    }
    .encode_utf16()
    .collect();
    let title: Vec<u16> = if image {
        "Import portrait or club logo\0"
    } else if save {
        "Export edited game save\0"
    } else {
        "Open Football, Tactics & Glory save\0"
    }
    .encode_utf16()
    .collect();
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.lpstrTitle = title.as_ptr();
    dialog.Flags = OFN_EXPLORER
        | OFN_NOCHANGEDIR
        | OFN_PATHMUSTEXIST
        | if save { 0 } else { OFN_FILEMUSTEXIST };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if ok == 0 {
        let code = unsafe { CommDlgExtendedError() };
        if code == 0 {
            return Ok(None);
        }
        return Err(format!("Windows file dialog error {code}"));
    }
    let n = buffer.iter().position(|x| *x == 0).unwrap_or(buffer.len());
    Ok(Some(String::from_utf16_lossy(&buffer[..n])))
}
#[cfg(not(windows))]
fn file_dialog(_: bool, _: bool) -> Result<Option<String>> {
    Err("Use the path field to choose a save".into())
}
#[tauri::command]
fn preview_edits(edits: Edits, state: State<'_, AppState>) -> Result<usize> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let s = guard.as_ref().ok_or("Open a save first")?;
    Ok(s.edited(&edits)?.1)
}
#[tauri::command]
fn write_save(
    edits: Edits,
    destination: Option<String>,
    state: State<'_, AppState>,
) -> Result<WriteResult> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    let s = guard.as_ref().ok_or("Open a save first")?;
    let overwrite = destination.is_none();
    let path = destination
        .map(PathBuf::from)
        .unwrap_or_else(|| s.path.clone());
    let result = s.write(&edits, &path, overwrite)?;
    if overwrite {
        *guard = Some(Arc::new(Session::open(path)?));
    }
    Ok(result)
}
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let mut window =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
            if let Some(dir) = std::env::var_os("FTAG_WEBVIEW_DATA") {
                window = window.data_directory(PathBuf::from(dir));
            }
            window.build()?;
            Ok(())
        })
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            advise_match_preparation,
            saved_preparation_catalog,
            roster_flexibility_opponents,
            club_advisor_inputs,
            club_advisor_forecast,
            capture_campaign_preparation,
            advise_campaign_preparation,
            forecast_campaign_kickoff,
            validate_campaign_kickoff,
            advise_saved_preparation,
            evaluate_turn,
            evaluate_match_policy,
            evaluate_checkpoint_policy,
            discover_saves,
            open_save,
            choose_file,
            preview_edits,
            write_save,
            preview_player_action,
            calculate_play,
            forecast_draws,
            forecast_penalty,
            forecast_cross,
            forecast_play,
            preview_restart,
            preview_substitution,
            list_substitutions,
            read_live_match,
            load_visuals,
            import_visual,
            remove_visual,
            app_version,
            fetch_roster,
            load_league,
            import_roster_portrait
        ])
        .run(tauri::generate_context!())
        .expect("Could not start Touchline");
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").into()
}
#[tauri::command]
async fn fetch_roster(source: String, key: String, league: String) -> Result<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || crate::rosters::fetch(&source, &key, &league))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn import_roster_portrait(
    player: u32,
    url: String,
    path: String,
    state: State<'_, AppState>,
) -> Result<String> {
    {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let session = guard.as_ref().ok_or("Open a save first")?;
        if session.path.display().to_string() != path || !session.roster.contains(&player) {
            return Err("The open campaign changed. Reopen the roster import.".into());
        }
    }
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        crate::rosters::download(&url, 16 * 1024 * 1024)
    })
    .await
    .map_err(|e| e.to_string())??;
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let session = guard.as_ref().ok_or("Open a save first")?;
    if session.path.display().to_string() != path {
        return Err("The open campaign changed during import".into());
    }
    crate::visuals::import_bytes(session, Some(player), bytes)?;
    crate::visuals::load(session)
        .portraits
        .remove(&player)
        .ok_or("Portrait import did not produce an image".into())
}
#[tauri::command]
fn load_visuals(state: State<'_, AppState>) -> Result<crate::visuals::Visuals> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    Ok(crate::visuals::load(
        guard.as_ref().ok_or("Open a save first")?,
    ))
}
#[tauri::command]
async fn import_visual(
    player: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Option<crate::visuals::Visuals>> {
    let path = tauri::async_runtime::spawn_blocking(|| file_dialog(false, true))
        .await
        .map_err(|e| e.to_string())??;
    let Some(path) = path else { return Ok(None) };
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let session = guard.as_ref().ok_or("Open a save first")?;
    crate::visuals::import(session, player, std::path::Path::new(&path))?;
    Ok(Some(crate::visuals::load(session)))
}
#[tauri::command]
fn remove_visual(
    player: Option<u32>,
    state: State<'_, AppState>,
) -> Result<crate::visuals::Visuals> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let session = guard.as_ref().ok_or("Open a save first")?;
    crate::visuals::remove(session, player)?;
    Ok(crate::visuals::load(session))
}

#[tauri::command]
fn load_league(state: State<'_, AppState>) -> Result<crate::league::League> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    guard.as_ref().ok_or("Open a save first")?.domestic_league()
}

#[tauri::command]
async fn read_live_match(priority:Option<crate::turn_search::Priority>) -> Result<crate::live_match::LiveMatch> {
    tauri::async_runtime::spawn_blocking(move||{
        let result=crate::live_match::read_for_priority(priority.unwrap_or_default());
        crate::match_diagnostics::record(crate::match_diagnostics::Kind::Observation,&result);
        result
    })
        .await
        .map_err(|e| e.to_string())?
}
