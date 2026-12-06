//! Reconstruct scheduled cup context through the observation API at every advice root.
use ftag_editor::{simulation::{self,State,Rules,FirstDecision,Event},simulation_adversarial::Strategy,
    simulation_metrics,match_policy};
use std::io::{self,Read,Write};
fn bridge(context:&ftag_editor::discipline::Captured)->Result<ftag_editor::discipline::Captured,String> {
    use std::process::{Command,Stdio};
    let packet=ftag_editor::match_execution::Snapshot::capture(context)?;
    let payload=serde_json::to_vec(&(context,packet)).map_err(|e|e.to_string())?;
    let mut command=Command::new("node");
    command.args(["-e","let b='';process.stdin.setEncoding('utf8');process.stdin.on('data',x=>b+=x);process.stdin.on('end',()=>process.stdout.write(JSON.stringify(JSON.parse(b))));"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)] {use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
    let mut child=command.spawn().map_err(|e|e.to_string())?;
    let mut input=child.stdin.take().ok_or("No JSON bridge input")?;input.write_all(&payload).map_err(|e|e.to_string())?;drop(input);
    let output=child.wait_with_output().map_err(|e|e.to_string())?;
    if !output.status.success() {return Err(String::from_utf8_lossy(&output.stderr).into());}
    let (public,packet):(ftag_editor::discipline::Captured,ftag_editor::match_execution::Snapshot)=serde_json::from_slice(&output.stdout).map_err(|e|e.to_string())?;
    packet.restore(&public)
}
fn observed_fixture(state:&State)->Result<ftag_editor::live_fixture::Observation,String> {
    use ftag_editor::{live_fixture::{Club,Date,Raw,Cup,Row,Observation},roster::Value};
    let Some(cup)=&state.cup else{return Err("This fidelity cohort declares explicit cup matches".into());};
    if cup.fixture.group.is_some() || cup.shootout.is_some() {return Err("This cohort reconstructs pre-shootout knockout facts".into());}
    let identity=|logical:u8|->Result<Club,String>{
        let side=state.sides.iter().position(|id|*id==logical).ok_or("Invalid setup club")?;
        let fields=&state.contact_context.restarts[side].roster.as_ref().unwrap().team_fields;
        let get=|key|fields.iter().find(|(k,_)|k==key).map(|(_,v)|v).ok_or("Missing fixture identity");
        let country=if let Value::Text(s)=get("country")? {s.clone()}else{return Err("Missing fixture country".into());};
        let id=if let Value::Number(n)=get("id")? {*n as u32}else{return Err("Missing fixture ID".into());};
        Ok(Club{country,id})
    };
    let setup=[identity(cup.setup_clubs[0])?,identity(cup.setup_clubs[1])?];
    let raw=Raw{competition:cup.competition.clone(),match_tour:Value::Text(cup.fixture.round.clone()),
        date:Date{year:2027,month:5,day:7},setup:setup.clone(),cup:Some(Cup{group_progress:None,round:Value::Text(cup.fixture.round.clone()),
            part_count:cup.fixture.part_count,away_goals:cup.fixture.away_goals,group:cup.fixture.group.is_some(),start_date_shared:cup.fixture.part==0,
            teams:setup.to_vec(),rows:vec![Row{teams:[0,1],score0:cup.fixture.first_leg_score,date:None}]})};
    let observation=Observation::capture(raw,&state.contact_context)?;
    let observation:Observation=serde_json::from_slice(&serde_json::to_vec(&observation).unwrap()).unwrap();
    Ok(observation)
}
fn native_projection(state:&State)->Result<State,String> {
 let mut out=ftag_editor::match_ledger::accounting_state(&state.scene,&state.draw_snapshot,&state.contact_context)?;
 for p in out.contact_context.players.values_mut(){p.ability_state=None;}
 out.native_ai_snapshot=state.native_ai_snapshot.clone();out.cup=state.cup.clone();out.cup=observed_fixture(&out)?.for_state(&out)?;Ok(out)
}

fn browser_state(state:&State)->Result<State,String> {
    use std::process::{Command,Stdio};
    let mut command=Command::new("node");command.args(["-e","let b='';process.stdin.setEncoding('utf8');process.stdin.on('data',x=>b+=x);process.stdin.on('end',()=>process.stdout.write(JSON.stringify(JSON.parse(b))));"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)] {use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
    let mut child=command.spawn().map_err(|e|e.to_string())?;let mut input=child.stdin.take().unwrap();
    input.write_all(&serde_json::to_vec(state).unwrap()).map_err(|e|e.to_string())?;drop(input);
    let output=child.wait_with_output().map_err(|e|e.to_string())?;if !output.status.success(){return Err(String::from_utf8_lossy(&output.stderr).into());}
    let mut browser:State=serde_json::from_slice(&output.stdout).map_err(|e|e.to_string())?;
    browser.contact_context=bridge(&state.contact_context)?;Ok(browser)
}
fn fingerprint(s:&State)->Vec<u8> {
    let caches:Vec<_>=s.contact_context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
    serde_json::to_vec(&(s,caches)).unwrap()
}
fn effects(events:&[Event])->Vec<u8> {
    let private:Vec<_>=events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect();
    serde_json::to_vec(&(events,private)).unwrap()
}
fn main()->Result<(),String> {
    let mut text=String::new();io::stdin().read_to_string(&mut text).map_err(|e|e.to_string())?;
    let v:serde_json::Value=serde_json::from_str(&text).map_err(|e|e.to_string())?;
    let initial:State=serde_json::from_value(v["state"].clone()).map_err(|e|e.to_string())?;
    let strategy:Strategy=serde_json::from_value(v["strategy"].clone()).map_err(|e|e.to_string())?;
    let initial=ftag_editor::preparation_advice::human_perspective(&initial)?;
    let prepared=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let h=prepared.sides.iter().position(|s|*s==0).unwrap();
    let club=|side:usize,key:&str|->Result<String,String>{prepared.contact_context.restarts[side].roster.as_ref()
        .and_then(|r|r.team_fields.iter().find(|(k,_)|k==key)).and_then(|(_,v)|if let ftag_editor::roster::Value::Text(s)=v {Some(s.clone())}else{None}).ok_or_else(||format!("Missing club {key}"))};
    let clubs=match_policy::Clubs{human:club(h,"name")?,opponent:club(1-h,"name")?,human_country:Some(club(h,"country")?),opponent_country:Some(club(1-h,"country")?)};
    let policy=match_policy::Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    let requested:simulation::Objectives=serde_json::from_value(v["requested"].clone()).map_err(|e|e.to_string())?;
    let mut early_ledger:Option<ftag_editor::endgame_review::Ledger>=None;
    let mut live_session=ftag_editor::live_review::Session::default();let live_token;
    let mut root=prepared.clone();let mut prefix_xp=[0.;2];let mut prefix_operations=0;
    loop {
        let clock=root.contact_context.turn_state.as_ref().ok_or("Missing clock")?;
        if clock.terminated {
            if clock.period==1 {root=simulation::start_second_half(&root,&rules)?;}else{return Err("No active endgame root".into());}
        }
        let c=&root.contact_context;let clock=c.turn_state.as_ref().unwrap();
        let active=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
        let projection=native_projection(&root)?;
        let (accounting,token)=live_session.observe(17,projection.clone(),observed_fixture(&projection)?,true)?;
        if prefix_operations==0 && !accounting.original_basis_known {return Err("Virtual kickoff is not eligible for original live accounting".into());}
        if root.sides[active as usize]==0 && c.game.duration+clock.duration_base>=80. {live_token=token;break;}
        if root.sides[active as usize]==0 && early_ledger.is_none() {
            let competition=if prepared.cup.is_some() {ftag_editor::match_checkpoint::Competition::Cup}
                else {ftag_editor::match_checkpoint::Competition::League{id:prepared.contact_context.restarts[0].roster.as_ref().unwrap().match_id.clone().ok_or("Missing league")?}};
            let manager=if prepared.manager_motivation.is_some() {ftag_editor::match_checkpoint::ManagerObservation::Managed}
                else {ftag_editor::match_checkpoint::ManagerObservation::Unmanaged};
            let frame=ftag_editor::match_checkpoint::Checkpoint::capture(&prepared,&root,&rules,&policy,requested,competition,manager,prefix_xp)?;
            let early=ftag_editor::endgame_review::evaluate(&root,&policy,&clubs,&frame,early_ledger.as_ref())?;
            if early.review.matches!=0 || early.review.status!=ftag_editor::endgame_review::Status::BeforeThreshold {return Err("Early advice spent a match review".into());}
            early_ledger=Some(serde_json::from_slice(&serde_json::to_vec(&early.ledger).unwrap()).unwrap());
        }
        let one=simulation::run(&root,&Rules{max_decisions:1,..rules.clone()})?;
        if one.failure.is_some() || one.events.is_empty() {return Err("Original prefix failed".into());}
        for i in 0..2 {prefix_xp[i]+=one.metrics[i].positional_xp;}
        prefix_operations+=one.events.len();if prefix_operations>=rules.max_decisions {return Err("Prefix exceeded limit".into());}
        root=one.state;
    }
    let competition=if prepared.cup.is_some() {ftag_editor::match_checkpoint::Competition::Cup}
        else {ftag_editor::match_checkpoint::Competition::League{id:prepared.contact_context.restarts[0].roster.as_ref().unwrap().match_id.clone().ok_or("Missing competition")?}};
    let manager=if prepared.manager_motivation.is_some() {ftag_editor::match_checkpoint::ManagerObservation::Managed}
        else {ftag_editor::match_checkpoint::ManagerObservation::Unmanaged};
    let packet_checks=std::cell::Cell::new(0usize);
    let restore=|state:&State,ledger:[f64;2]|->Result<ftag_editor::match_checkpoint::Checkpoint,String>{
        let mut transported=state.clone();transported.contact_context=bridge(&state.contact_context)?;
        transported.cup=observed_fixture(&transported)?.for_state(&transported)?;
        if fingerprint(&transported)!=fingerprint(state) {return Err("JavaScript execution packet lost public or private state".into());}
        packet_checks.set(packet_checks.get()+1);
        let frame=ftag_editor::match_checkpoint::Checkpoint::capture(&prepared,&transported,&rules,&policy,requested,competition.clone(),manager,ledger)?;
        serde_json::from_slice(&serde_json::to_vec(&frame).map_err(|e|e.to_string())?).map_err(|e|e.to_string())
    };
    let mut native_shape=root.clone();
    for player in native_shape.contact_context.players.values_mut() {player.ability_state=None;}
    ftag_editor::match_execution::Snapshot::from_native_capture(&native_shape.contact_context)?;
    native_shape.contact_context=bridge(&native_shape.contact_context)?;
    let native_control=simulation::run(&native_shape,&rules)?;let memory_control=simulation::run(&root,&rules)?;
    if fingerprint(&native_control.state)!=fingerprint(&memory_control.state) || effects(&native_control.events)!=effects(&memory_control.events)
        || serde_json::to_vec(&native_control.metrics).unwrap()!=serde_json::to_vec(&memory_control.metrics).unwrap()
        || native_control.replays!=memory_control.replays {return Err("Fresh native execution inputs changed the completed continuation".into());}
    let frame=restore(&root,prefix_xp)?;
    let reconstructed=frame.restore_for(&root,&policy)?;
    if fingerprint(&reconstructed)!=fingerprint(&root) {return Err("Root checkpoint lost private facts".into());}
    let reviewed=ftag_editor::endgame_review::evaluate(&root,&policy,&clubs,&frame,early_ledger.as_ref())?;
    let live_root=browser_state(&native_projection(&root)?)?;let live_token=live_token.ok_or_else(||format!("Live producer did not issue an eligible capture; accounting reset: {:?}",live_session.accounting_reset()))?;
    let live_context=bridge(&live_root.contact_context)?;
    let live_advice=live_session.evaluate(Some(&live_token),&live_root.scene,&live_root.draw_snapshot,&live_context,&policy,&clubs,
        live_root.native_ai_snapshot.as_ref().unwrap(),root.zero_time_passes<2,Some(requested))?;
    let live_review=live_advice.endgame_review.clone().ok_or("Live producer fell back at a complete root")?;
    if live_review.selected_alternative!=reviewed.review.selected_alternative || serde_json::to_value(&live_advice.advice.lines).unwrap()!=serde_json::to_value(&reviewed.advice.lines).unwrap() {
        return Err("Live producer chose a different root operation".into());
    }
    let live_repeated=live_session.evaluate(Some(&live_token),&live_root.scene,&live_root.draw_snapshot,&live_context,&policy,&clubs,
        live_root.native_ai_snapshot.as_ref().unwrap(),root.zero_time_passes<2,Some(requested))?;
    if live_repeated.endgame_review.as_ref().unwrap().matches!=0 {return Err("Live capture repeated the match review".into());}
    let mut live_follow_checks=0;

    let unknown_frame=ftag_editor::match_checkpoint::Checkpoint::capture_with_unknown_prefix(&prepared,&root,&rules,&policy,requested,competition.clone(),manager)?;
    if unknown_frame.whole_metrics(&root,[0.;2]).is_ok() {return Err("Unknown prefix supplied absolute XP".into());}
    let unknown=ftag_editor::endgame_review::evaluate(&root,&policy,&clubs,&unknown_frame,None)?;
    if unknown.review.selected_alternative!=reviewed.review.selected_alternative {return Err("Unknown common prefix changed the selected decision".into());}
    if serde_json::to_vec(&unknown.advice.lines).unwrap()!=serde_json::to_vec(&reviewed.advice.lines).unwrap() {return Err("Unknown prefix changed the advised operation or its metadata".into());}
    let repeated_unknown=ftag_editor::endgame_review::evaluate(&root,&policy,&clubs,&unknown_frame,Some(&unknown.ledger))?;
    if repeated_unknown.review.matches!=0 {return Err("Unknown-prefix root repeated a full review".into());}
    for (known,scoped) in reviewed.review.baseline.iter().chain(&reviewed.review.alternatives).zip(unknown.review.baseline.iter().chain(&unknown.review.alternatives)) {
        if known.complete!=scoped.complete || known.failure.is_some()!=scoped.failure.is_some() {return Err("Unknown prefix changed completion support".into());}
        if scoped.metrics.is_some() {return Err("Comparison XP was exposed as absolute metrics".into());}
        if let (Some(a),Some(b))=(&known.metrics,&scoped.comparison_metrics) {
            if b.xp_scope!=ftag_editor::match_checkpoint::XpScope::ContinuationOnly {return Err("Missing explicit XP scope".into());}
            for i in 0..2 {
                let mut expected=a[i].clone();expected.positional_xp-=prefix_xp[i];
                let mut expected=serde_json::to_value(expected).unwrap();let mut actual=serde_json::to_value(&b.metrics[i]).unwrap();
                let xp_a=expected.as_object_mut().unwrap().remove("positional_xp").unwrap().as_f64().unwrap();
                let xp_b=actual.as_object_mut().unwrap().remove("positional_xp").unwrap().as_f64().unwrap();
                if expected!=actual || (xp_a-xp_b).abs()>1e-8 {return Err("Comparison changed another metric or tail XP".into());}
            }
        }
    }

    let choice=FirstDecision::from_step(&reviewed.advice.lines[0].steps[0])?;
    let mut ledger:ftag_editor::endgame_review::Ledger=serde_json::from_slice(&serde_json::to_vec(&reviewed.ledger).unwrap()).unwrap();
    let repeated=ftag_editor::endgame_review::evaluate(&root,&policy,&clubs,&frame,Some(&ledger))?;
    if repeated.review.matches!=0 || serde_json::to_vec(&FirstDecision::from_step(&repeated.advice.lines[0].steps[0])?).unwrap()!=serde_json::to_vec(&choice).unwrap() {
        return Err("Repeated root changed its choice or spent another match budget".into());
    }
    let root_one=simulation::run_with_first_decision(&root,&Rules{max_decisions:1,..rules.clone()},&choice)?;
    let advised=&reviewed.advice.lines[0].steps[0];let actual=&root_one.events[0].step;
    if serde_json::to_vec(&(advised,&advised.native_logic,advised.saved_shots)).unwrap()!=serde_json::to_vec(&(actual,&actual.native_logic,actual.saved_shots)).unwrap() {
        return Err("Automatic root advice contains stale replay metadata".into());
    }
    let before=fingerprint(&root);let reference=simulation::run_with_first_decision(&reconstructed,frame.rules(),&choice)?;
    let mut without_history=root.clone();without_history.manager_motivation=None;
    let stripped=simulation::run_with_first_decision(&without_history,&Rules{halftime_motivation:None,..rules.clone()},&choice)?;
    let mut expected_gameplay=reference.state.clone();expected_gameplay.manager_motivation=None;
    if fingerprint(&stripped.state)!=fingerprint(&expected_gameplay) || effects(&stripped.events)!=effects(&reference.events)
        || serde_json::to_value(&stripped.metrics).unwrap()!=serde_json::to_value(&reference.metrics).unwrap()
        || serde_json::to_value(&stripped.cup_result).unwrap()!=serde_json::to_value(&reference.cup_result).unwrap()
        || serde_json::to_value(&stripped.failure).unwrap()!=serde_json::to_value(&reference.failure).unwrap() {
        return Err("Omitting past manager history changed post-halftime gameplay".into());
    }

    if !reference.complete || reference.failure.is_some() {return Err("Declared intervention did not complete".into());}
    let mut state=root.clone();let mut first=Some(choice.clone());let mut events=vec![];let mut xp=[0.;2];let mut rows=vec![];
    let mut continuation_forecasts=0;
    for _ in 0..rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().unwrap();let finishing=clock.terminated;
        let c=&state.contact_context;
        let active=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
        let human=state.sides[active as usize]==0 && !finishing;
        let one_rules=Rules{max_decisions:if finishing {rules.max_decisions}else{1},..rules.clone()};
        let mut out=if let Some(choice)=first.take() {
            simulation::run_with_first_decision(&state,&one_rules,&choice)?
        }else if human {
            let checkpoint=restore(&state,std::array::from_fn(|i|prefix_xp[i]+xp[i]))?;
            let reconstructed=checkpoint.restore_for(&state,&policy)?;
            if fingerprint(&reconstructed)!=fingerprint(&state) {return Err("Follow checkpoint lost private facts".into());}
            let response=ftag_editor::endgame_review::evaluate(&state,&policy,&clubs,&checkpoint,Some(&ledger))?;
            let captured_native=native_projection(&state)?;let native=browser_state(&captured_native)?;
            let(_,token)=live_session.observe(17,captured_native.clone(),observed_fixture(&captured_native)?,true)?;
            let context=bridge(&native.contact_context)?;
            let actual=live_session.evaluate(token.as_deref(),&native.scene,&native.draw_snapshot,&context,&policy,&clubs,
                native.native_ai_snapshot.as_ref().unwrap(),state.zero_time_passes<2,Some(requested))?;
            if actual.endgame_review.as_ref().is_some_and(|r|r.matches!=0) {return Err("Later live Follow spent a second review".into());}
            if serde_json::to_value(&actual.advice.lines).unwrap()!=serde_json::to_value(&response.advice.lines).unwrap() {return Err("Live producer changed a later Follow operation".into());}
            live_follow_checks+=1;

            if response.review.matches!=0 {return Err("Endgame review spent a second match budget".into());}
            ledger=serde_json::from_slice(&serde_json::to_vec(&response.ledger).unwrap()).unwrap();
            let advice=response.advice;
            let step=advice.lines.first().and_then(|l|l.steps.first()).ok_or("No Follow decision")?;
            let replay=simulation::run_with_first_decision(&reconstructed,&one_rules,&FirstDecision::from_step(step)?)?;
            let direct=simulation::run(&state,&one_rules)?;
            if fingerprint(&replay.state)!=fingerprint(&direct.state) || effects(&replay.events)!=effects(&direct.events)
                || serde_json::to_vec(&replay.metrics).unwrap()!=serde_json::to_vec(&direct.metrics).unwrap()
                || advice.replays!=direct.replays {return Err("Post-intervention Follow differs".into());}
            rows.push(serde_json::json!({"minute":c.game.duration+c.turn_state.as_ref().unwrap().duration_base,"choice":FirstDecision::from_step(step)?,"private_replay_exact":true}));
            direct
        }else{simulation::run(&state,&one_rules)?};
        for i in 0..2 {xp[i]+=out.metrics[i].positional_xp;}
        continuation_forecasts+=out.replays;events.append(&mut out.events);
        let done=out.complete || out.failure.is_some() || finishing;state=out.state;
        if done {break;}
    }
    let mut tail_metrics=simulation_metrics::between(&root,&state)?;
    let mut whole=simulation_metrics::between(&prepared,&state)?;
    for i in 0..2 {tail_metrics[i].positional_xp=xp[i];whole[i].positional_xp=prefix_xp[i]+xp[i];}
    let checkpoint_metrics=frame.whole_metrics(&state,xp)?;
    if serde_json::to_vec(&checkpoint_metrics).unwrap()!=serde_json::to_vec(&whole).unwrap() {return Err("Checkpoint changed whole-match metrics".into());}
    if fingerprint(&state)!=fingerprint(&reference.state) || effects(&events)!=effects(&reference.events)
        || serde_json::to_vec(&tail_metrics).unwrap()!=serde_json::to_vec(&reference.metrics).unwrap()
        || continuation_forecasts!=reference.replays || fingerprint(&root)!=before {return Err("Endgame Follow tail differs from the frozen intervention".into());}
    println!("{}",serde_json::json!({"state":state,"events":events,"metrics":tail_metrics,"whole_metrics":whole,
        "score":reference.score,"cup_result":reference.cup_result,"choice":choice,"prefix_operations":prefix_operations,"prefix_xp":prefix_xp,
        "continuation_forecasts":continuation_forecasts,"follow_decisions":rows.len(),"rows":rows,
        "post_halftime_manager_history_omission_gameplay_exact":true,"manager_history_present_at_root":root.manager_motivation.is_some(),"live_producer_root_choice_exact":true,"live_producer_root_review":live_review,"live_producer_follow_decisions":live_follow_checks,"live_producer_repeated_root_matches":live_repeated.endgame_review.as_ref().unwrap().matches,"live_capture_fixture":if v["export_packet"].as_bool().unwrap_or(false) {Some(serde_json::json!({"scene":live_root.scene,"draw_snapshot":live_root.draw_snapshot,"contact_context":live_root.contact_context,"native_ai_snapshot":live_root.native_ai_snapshot,"execution_snapshot":ftag_editor::match_execution::Snapshot::capture(&live_context)?,"live_review_capture":live_token,"fixture_observation":observed_fixture(&live_root)?,"fixture_epoch":observed_fixture(&live_root)?.epoch(&live_root.contact_context,&live_root.draw_snapshot)?,"source":"Verified native-shaped live capture","notices":[]}))}else{None},"unknown_common_prefix_selection_exact":true,"unknown_prefix_absolute_metrics_rejected":true,"unknown_prefix_trial_scope_explicit":true,"unknown_prefix_repeated_root_matches":repeated_unknown.review.matches,"unknown_prefix_review":unknown.review,"checkpoint_roundtrip_private_exact":true,"requested":frame.requested(),"checkpoint_whole_metrics_exact":true,"root_choice_selected_externally":false,"root_advice_not_integrated":false,"automatic_review":reviewed.review,"same_root_reuse_matches":repeated.review.matches,"one_use_ledger_preserved":true,"fixture_observation_reconstructs_full_context_exact":true,"execution_packet_js_roundtrip_exact":true,"fresh_native_execution_continuation_exact":true,"execution_packet_positions":packet_checks.get(),"packet_fixture":if v["export_packet"].as_bool().unwrap_or(false) {Some(serde_json::json!({"context":root.contact_context,"packet":ftag_editor::match_execution::Snapshot::capture(&root.contact_context)?}))}else{None},"prethreshold_ledger_checked":early_ledger.is_some(),
        "full_state_rng_private_caches_events_metrics_exact":true,"original_root_unchanged":true}));
    Ok(())
}
