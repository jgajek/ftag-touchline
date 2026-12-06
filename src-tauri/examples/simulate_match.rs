//! Read-only CLI: list clubs, prepare arbitrary opponents, or run a checkpoint.
//! With opponent preparation seeds, --human-away treats the club arguments as
//! HUMAN_RECORD OPPONENT_RECORD and places the advised club on the away side.
use ftag_editor::{
    editor::Session,
    simulation::{self, Rules, State},
    simulation_save,
};
use std::{
    io::{self, Read},
    path::PathBuf,
};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let profile=args.iter().any(|a|a=="--search-profile");
    let review_stats=args.iter().any(|a|a=="--native-review-stats");
    #[cfg(feature="native-reply-review")]
    if review_stats {ftag_editor::turn_search::reset_native_review_stats();}
    #[cfg(not(feature="native-reply-review"))]
    if review_stats {return Err("Build with --features native-reply-review for experimental native review".into());}
    #[cfg(feature="search-profile")]
    if profile {ftag_editor::search_profile::reset();}
    #[cfg(not(feature="search-profile"))]
    if profile {return Err("Build with --features search-profile for diagnostic timings".into());}
    let command = args.first().map(String::as_str).unwrap_or("help");
    if command == "preparation-context" {
        let session=Session::open(PathBuf::from(args.get(1).ok_or("preparation-context SAVE HOME_RECORD AWAY_RECORD")?))?;
        let club=|i:usize|args.get(i).ok_or("Missing club record").and_then(|v|v.parse::<u32>().map_err(|_|"Invalid club record"));
        println!("{}",serde_json::to_string(&ftag_editor::preparation_context::from_save(&session.save,[club(2)?,club(3)?])?).unwrap());
        return Ok(());
    }
    if command == "list" {
        let session = Session::open(PathBuf::from(args.get(1).ok_or("list SAVE")?))?;
        println!(
            "{}",
            serde_json::to_string(&simulation_save::clubs(&session)?).unwrap()
        );
        return Ok(());
    }
    if !matches!(command, "prepare" | "run" | "halftime" | "study" | "refine" | "optimize" | "deploy" | "advise" | "health-probe" | "export-hint" | "setup-choices") {
        return Err("Usage: simulate_match list SAVE | preparation-context SAVE HOME_RECORD AWAY_RECORD | prepare SAVE HOME_RECORD AWAY_RECORD [--saved-lineup] [--exhibition-settings] < RNG_JSON | run < STATE_OR_REQUEST_JSON | study < CANDIDATES_JSON | refine < STRATEGIES_JSON | optimize < SEARCH_JSON | deploy < STATE_STRATEGY_JSON".into());
    }
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let json: serde_json::Value =
        serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    if command == "setup-choices" {
        let state:State=serde_json::from_value(json.get("state").cloned().unwrap_or_else(||json.clone())).map_err(|e|e.to_string())?;
        state.draw_snapshot.validate()?;
        let human=ftag_editor::simulation_search::human_side(&state)?;
        let c=&state.contact_context;
        let clock=c.turn_state.as_ref().ok_or("Setup choices require a captured match clock")?;
        clock.validate()?;
        if clock.terminated {return Err("Setup choices require an active period".into());}
        let phase=c.restarts.iter().find_map(|r|r.phase.as_ref());
        let active=phase.map_or_else(||c.active_team(),|p|p.active_team);
        if active as usize!=human {return Err("Setup choices require the human planning turn".into());}
        let restarts=if phase.is_some() {ftag_editor::restart_decisions::choices(&state.scene,c)?}
            else{vec![]};
        let (substitutions,substitution_error)=match ftag_editor::substitution_decisions::choices(c,active) {
            Ok(choices)=>(choices,None),Err(reason)=>(vec![],Some(reason)),
        };
        let restarts:Vec<_>=restarts.into_iter().map(|choice|simulation::FirstDecision::Restart{choice}).collect();
        let substitutions:Vec<_>=substitutions.into_iter().map(|choice|simulation::FirstDecision::Substitute{choice}).collect();
        println!("{}",serde_json::to_string(&serde_json::json!({"human_side":human,"phase":phase,
            "restarts":restarts,"substitutions":substitutions,"substitution_error":substitution_error,
            "ordinary_plays_included":false})).unwrap());
    }else if command == "export-hint" {
        let strategy=serde_json::from_value(json["strategy"].clone()).map_err(|e|e.to_string())?;
        let hint=if json.get("policy_only").and_then(|v|v.as_bool()).unwrap_or(false) {
            ftag_editor::preparation_portfolio::capture_policy(&strategy)?
        }else{
            let state:State=serde_json::from_value(json["state"].clone()).map_err(|e|e.to_string())?;
            ftag_editor::preparation_portfolio::capture(&state,&strategy)?
        };
        println!("{}",serde_json::to_string(&hint).unwrap());
    }else if command == "health-probe" {
        let state:State=serde_json::from_value(json["state"].clone()).map_err(|e|e.to_string())?;
        let strategy:ftag_editor::simulation_adversarial::Strategy=serde_json::from_value(json["strategy"].clone()).map_err(|e|e.to_string())?;
        let prepared=ftag_editor::simulation_search::deploy(&state,&strategy)?;
        let mut rules=Rules::default();strategy.configure_rules(&mut rules);
        let report=simulation::run(&prepared,&rules)?;
        let evidence=ftag_editor::preparation_refinement::capture(&prepared,&report);
        let proposal=evidence.as_ref().and_then(|e|ftag_editor::preparation_refinement::proposal(&strategy,e));
        println!("{}",serde_json::to_string(&serde_json::json!({"baseline":report,"evidence":evidence,"proposal":proposal})).unwrap());
    }else if command == "advise" {
        let state:State=serde_json::from_value(json.get("state").cloned().unwrap_or_else(||json.clone())).map_err(|e|e.to_string())?;
        let priority=json.get("priority").map(|v|serde_json::from_value(v.clone())).transpose().map_err(|e|e.to_string())?
            .unwrap_or(ftag_editor::turn_search::Priority::Balanced);
        let advice=if json.get("formation_candidate").and_then(|v|v.as_bool()).unwrap_or(false) {
            if json.get("candidate_hints").is_some() || json.get("health_placement").and_then(|v|v.as_bool()).unwrap_or(false) {return Err("Choose formation review, candidate hints or health placement".into());}
            ftag_editor::preparation_advice::advise_with_formation_candidate(&state,priority,json.get("health_candidate").and_then(|v|v.as_bool()).unwrap_or(false))?
        }else if let Some(hints)=json.get("candidate_hints") {
            if json.get("health_placement").and_then(|v|v.as_bool()).unwrap_or(false) {return Err("Choose candidate hints or health placement, not both".into());}
            let hints:Vec<ftag_editor::preparation_portfolio::Hint>=serde_json::from_value(hints.clone()).map_err(|e|e.to_string())?;
            let allocation=json.get("portfolio_allocation").map(|v|serde_json::from_value(v.clone())).transpose().map_err(|e|e.to_string())?.unwrap_or_default();
            ftag_editor::preparation_advice::advise_with_portfolio_allocation(&state,priority,&hints,allocation)?
        }else if json.get("health_placement").and_then(|v|v.as_bool()).unwrap_or(false) {
            ftag_editor::preparation_advice::advise_with_health_placement(&state,priority)?
        }else if json.get("health_candidate").and_then(|v|v.as_bool()).unwrap_or(false) {
            ftag_editor::preparation_advice::advise_with_health_candidate(&state,priority)?
        }else{ftag_editor::preparation_advice::advise(&state,priority)?};
        println!("{}",serde_json::to_string(&advice).unwrap());
    } else if command == "deploy" {
        let state:State=serde_json::from_value(json["state"].clone()).map_err(|e|e.to_string())?;
        let strategy:ftag_editor::simulation_adversarial::Strategy=serde_json::from_value(json["strategy"].clone()).map_err(|e|e.to_string())?;
        let mut rules:Rules=json.get("rules").map(|r|serde_json::from_value(r.clone())).transpose().map_err(|e|e.to_string())?.unwrap_or_default();
        strategy.configure_rules(&mut rules);
        let prepared=ftag_editor::simulation_search::deploy(&state,&strategy)?;
        println!("{}",serde_json::to_string(&serde_json::json!({"state":prepared,"rules":rules,"strategy":strategy})).unwrap());
    } else if command == "optimize" {
        let states:Vec<State>=if let Some(s)=json.get("scenarios"){
            serde_json::from_value(s.clone()).map_err(|e|e.to_string())?
        }else{vec![serde_json::from_value(json.get("state").cloned().unwrap_or_else(||json.clone())).map_err(|e|e.to_string())?]};
        let rules:Rules=json.get("rules").map(|r|serde_json::from_value(r.clone())).transpose().map_err(|e|e.to_string())?.unwrap_or_default();
        let seed=json.get("seed").map(|s|serde_json::from_value(s.clone())).transpose().map_err(|e|e.to_string())?
            .unwrap_or(ftag_editor::simulation_adversarial::Strategy{talks:None,label:"Current squad".into(),policy:rules.policies[0].clone(),objectives:rules.objectives[0],management: rules.management[0], edits:vec![],lineup:None});
        let options=json.get("search").map(|s|serde_json::from_value(s.clone())).transpose().map_err(|e|e.to_string())?.unwrap_or_default();
        println!("{}",serde_json::to_string(&ftag_editor::simulation_search::optimize(&states,&seed,&rules,rules.objectives[0],&options)?).unwrap());
    } else if command == "refine" {
        use ftag_editor::{
            simulation::Objectives,
            simulation_adversarial::{self, Strategy},
            turn_search::{Options, Priority},
        };
        let state: State =
            serde_json::from_value(json.get("state").cloned().unwrap_or_else(|| json.clone()))
                .map_err(|e| e.to_string())?;
        let rules: Rules = json
            .get("rules")
            .map(|r| serde_json::from_value(r.clone()))
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let defaults = || {
            [
                Priority::Win,
                Priority::Balanced,
                Priority::PositionalXp,
                Priority::Energy,
            ]
            .iter()
            .map(|p| Strategy {talks:None,
                label: format!("{p:?}"),
                policy: Options {
                    priority: *p,
                    beam_width: 2,
                    max_actions: 3,
                    replay_budget: 72,
                    ..Default::default()
                },
                objectives: Objectives::default(),
                management: Default::default(), edits: vec![], lineup: None,
            })
            .collect::<Vec<_>>()
        };
        let strategies: [Vec<Strategy>; 2] = json
            .get("strategies")
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| {
                [
                    defaults(),
                    if rules.opponent == simulation::Opponent::NativeAi {
                        vec![Strategy {talks:None,
                            label: "Fixed native AI".into(),
                            policy: Options::default(),
                            objectives: Objectives::default(),
                            management: Default::default(), edits: vec![], lineup: None,
                        }]
                    } else {
                        defaults()
                    },
                ]
            });
        let rounds = json.get("rounds").and_then(|v| v.as_u64()).unwrap_or(3) as usize;
        let budget = json
            .get("match_budget")
            .and_then(|v| v.as_u64())
            .unwrap_or(12) as usize;
        println!(
            "{}",
            serde_json::to_string(&simulation_adversarial::refine(
                &state,
                &strategies,
                rules.objectives,
                &rules,
                rounds,
                budget
            )?)
            .unwrap()
        );
    } else if command == "study" {
        let candidates: Vec<ftag_editor::simulation_study::Candidate> =
            serde_json::from_value(json["candidates"].clone()).map_err(|e| e.to_string())?;
        let perspective = json
            .get("perspective")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        if perspective > 1 {
            return Err("Invalid study perspective".into());
        }
        println!(
            "{}",
            serde_json::to_string(&ftag_editor::simulation_study::compare(
                &candidates,
                perspective as u8
            )?)
            .unwrap()
        );
    } else if command == "prepare" {
        let session = Session::open(PathBuf::from(
            args.get(1).ok_or("prepare SAVE HOME_RECORD AWAY_RECORD")?,
        ))?;
        let ids = [2, 3].map(|i| {
            args.get(i)
                .ok_or("Missing club record")
                .and_then(|s| s.parse::<u32>().map_err(|_| "Invalid club record"))
        });
        let [home, away] = ids;
        let teams = [home?, away?];
        let human_home=!args.iter().any(|a|a=="--human-away");
        if !human_home && json.get("opponent_preparation_seeds").is_none() {return Err("Away virtual preparation requires opponent_preparation_seeds".into());}
        let adapt = !args.iter().any(|a| a == "--saved-lineup");
        let exhibition = args.iter().any(|a| a == "--exhibition-settings");
        let managed=args.iter().any(|a|a=="--manager-decisions");
        if managed && json.get("opponent_preparation_seeds").is_none() {
            return Err("Manager decisions require fresh opponent_preparation_seeds".into());
        }
        if !managed && json.get("kickoff_motivation").is_some() {
            return Err("Kickoff motivation requires --manager-decisions".into());
        }
        if exhibition && args.iter().any(|a| a == "--campaign-settings") {
            return Err("Choose campaign or exhibition settings, not both".into());
        }
        if exhibition && json.get("match_context").is_some() {
            return Err("Campaign match context requires campaign settings".into());
        }
        if let Some(seeds)=json.get("opponent_preparation_seeds") {
            if exhibition || ["kickoff_seeds","draw_snapshot","campaign_generator","contact_context","native_ai_snapshot"]
                .iter().any(|key|json.get(key).is_some()) {
                return Err("Opponent preparation seeds require campaign settings and cannot be mixed with kickoff/captured RNG state".into());
            }
            let seeds=serde_json::from_value(seeds.clone()).map_err(|e|e.to_string())?;
            let context=json.get("match_context").cloned().map(serde_json::from_value)
                .transpose().map_err(|e|e.to_string())?.unwrap_or_default();
            let strategy=if adapt {simulation_save::Preparation::OpponentAware}else{simulation_save::Preparation::Saved};
            let state=if args.iter().any(|a|a=="--manager-decisions") {
                let kickoff=json.get("kickoff_motivation").filter(|v|!v.is_null()).cloned().map(serde_json::from_value)
                    .transpose().map_err(|e|e.to_string())?;
                simulation_save::prepare_managed_opponent_oriented_seeded_match(&session,teams,seeds,strategy,&context,kickoff,human_home)?
            }else {
                if json.get("kickoff_motivation").is_some() {return Err("Kickoff motivation requires --manager-decisions".into());}
                simulation_save::prepare_opponent_oriented_seeded_match(&session,teams,seeds,strategy,&context,human_home)?
            };
            println!("{}",serde_json::to_string(&state).unwrap());return Ok(());
        }
        let seeded = json.get("kickoff_seeds").map(|v|
            serde_json::from_value::<simulation_save::KickoffSeeds>(v.clone()))
            .transpose().map_err(|e| e.to_string())?;
        if seeded.is_some() && ["draw_snapshot", "campaign_generator", "contact_context", "native_ai_snapshot"]
            .iter().any(|key| json.get(key).is_some()) {
            return Err("Choose explicit kickoff_seeds or captured RNG state, not both".into());
        }
        let (snapshot, campaign, initial_ai) = if let Some(seeds) = seeded {
            let (snapshot, campaign, ai) = seeds.initialize()?;
            (snapshot, campaign, Some(ai))
        } else {
        let snapshot = serde_json::from_value(json["draw_snapshot"].clone()).map_err(|e| e.to_string())?;
        let campaign = serde_json::from_value(
            json.get("campaign_generator")
                .cloned()
                .unwrap_or_else(|| json["contact_context"]["campaign_generator"].clone()),
        )
        .map_err(|e| e.to_string())?;
        let ai = json.get("native_ai_snapshot").filter(|v| !v.is_null())
            .map(|v| serde_json::from_value(v.clone())).transpose().map_err(|e|e.to_string())?;
        (snapshot, campaign, ai)
        };
        let mut state = if !exhibition {
            let context=json.get("match_context").cloned().map(serde_json::from_value)
                .transpose().map_err(|e|e.to_string())?.unwrap_or_default();
            simulation_save::prepare_match(&session, teams, &snapshot, &campaign,
                if adapt { simulation_save::Preparation::OpponentAware } else { simulation_save::Preparation::Saved },&context)?
        } else {
            simulation_save::prepare(&session, teams, &snapshot, &campaign, adapt)?
        };
        state.native_ai_snapshot = initial_ai;
        println!("{}", serde_json::to_string(&state).unwrap());
    } else {
        let state: State =
            serde_json::from_value(json.get("state").cloned().unwrap_or_else(|| json.clone()))
                .map_err(|e| e.to_string())?;
        let rules: Rules = json
            .get("rules")
            .map(|r| serde_json::from_value(r.clone()))
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        if command=="halftime" {
            println!("{}",serde_json::to_string(&simulation::start_second_half(&state,&rules)?).unwrap());
        } else {
            let report=if let Some(first)=json.get("first_decision") {
                let first=serde_json::from_value(first.clone()).map_err(|e|e.to_string())?;
                simulation::run_with_first_decision(&state,&rules,&first)?
            }else{simulation::run(&state,&rules)?};
            println!("{}",serde_json::to_string(&report).unwrap());
        }
    }
    #[cfg(feature="search-profile")]
    if profile {eprintln!("{}",ftag_editor::search_profile::snapshot());}
    #[cfg(feature="native-reply-review")]
    if review_stats {eprintln!("{}",ftag_editor::turn_search::native_review_stats());}
    Ok(())
}
