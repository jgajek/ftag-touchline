//! Bounded static manager hypotheses over declared real-save contexts.
//! Account unlocks are synthetic; optional bounded Follow rollouts never access the game.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
    simulation_adversarial::{Strategy,Talks},simulation_search,manager_motivation::Kind,movement};
use serde::Deserialize;
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Request {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,
    context:MatchContext,human_home:bool,#[serde(default)]strategy:Option<Strategy>}
#[derive(Deserialize)]struct Job {case:String,request:Request}
#[derive(Deserialize)]struct Input {jobs:Vec<Job>,#[serde(default)]run_matches:bool,
    #[serde(default)]policy:Option<ftag_editor::turn_search::Options>}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let input:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;let mut rows=vec![];
    for job in input.jobs {
        let r=job.request;let source=Session::open(r.path)?;let bytes=source.save.bytes.clone();
        let mut initial=save::prepare_managed_opponent_oriented_seeded_match(&source,r.teams,r.seeds,
            save::Preparation::Saved,&r.context,None,r.human_home)?;
        let manager=initial.manager_motivation.as_mut().ok_or("Missing manager")?;
        let mut template=(**manager.preparation.as_ref().ok_or("Missing preparation template")?).clone();
        template.account.levels=[3;4];template.account.fame=vec![0,1];template.account.important_used=[0.;2];
        manager.account.levels=[3;4];manager.account.fame=vec![0,1];manager.account.important_used=[0.;2];
        manager.preparation=Some(std::sync::Arc::new(template));
        let before=ftag_editor::match_checkpoint::state_digest(&initial)?;
        let mut parent=r.strategy.unwrap_or(Strategy{label:"Manager gate baseline".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],talks:None});
        if let Some(policy)=&input.policy {parent.policy=policy.clone();}
        let mut options=vec![];let mut baseline=None;
        for kickoff in [None,Some(Kind::Yell),Some(Kind::Important)] {
            let mut candidate=parent.clone();candidate.talks=Some(Talks{kickoff,halftime:None});
            let state=simulation_search::deploy(&initial,&candidate)?;let side=simulation_search::human_side(&state)?;
            let profiles=movement::finishing_skill_matchups(&state.scene,&state.contact_context,&state.draw_snapshot,(1-side) as u8)?;
            let manager=state.manager_motivation.as_ref().unwrap();let audit=&manager.boundaries[0].effects[side];
            let streams=serde_json::to_vec(&(&state.draw_snapshot,&state.native_ai_snapshot,&state.contact_context.campaign_generator)).unwrap();
            if let Some(old)=&baseline {assert_eq!(old,&streams);}else{baseline=Some(streams);}
            let rollout=if input.run_matches {
                let mut rules=ftag_editor::simulation::Rules::default();candidate.configure_rules(&mut rules);
                let policy=ftag_editor::match_policy::Policy{label:"Fixed manager comparison".into(),
                    policy:candidate.policy.clone(),objectives:candidate.objectives,management:candidate.management};
                let started=std::time::Instant::now();
                let evaluation=ftag_editor::follow_simulation::run(&state,&rules,&policy,Default::default(),true)?;
                let mut game=evaluation.game;
                // The supplied root already includes kickoff effects. Add their measured
                // debit once for preparation scoring, oriented by stable logical club.
                for (physical,effect) in manager.boundaries[0].effects.iter().enumerate() {
                    game.metrics[state.sides[physical] as usize].energy_spent+=effect.squad_energy_spent;
                }
                let valid=game.complete && game.failure.is_none();
                let points=ftag_editor::cup_match::result_points(game.score,game.cup_result.as_ref(),0);
                let energy=ftag_editor::simulation::Objectives{winning:0.25,goals_scored:0.25,
                    opponent_opportunities:0.5,energy:12.,..Default::default()};
                Some(serde_json::json!({"complete":game.complete,"failure":game.failure,"stop":game.stop,
                    "score":game.score,"cup_result":game.cup_result,"decisions":game.decisions,
                    "replays":game.replays,"elapsed_ms":started.elapsed().as_millis(),
                    "metrics":game.metrics,"events":game.events,"advisor":evaluation.advisor,
                    "balanced_utility":valid.then(||game.metrics[0].utility(&Default::default(),points)),
                    "energy_utility":valid.then(||game.metrics[0].utility(&energy,points)),
                    "benefits":valid.then(||game.metrics[0].benefits(points)),
                    "final_manager":game.state.manager_motivation,"kickoff_debit_added_once":true}))
            }else{None};
            options.push(serde_json::json!({"kickoff":kickoff,"opponent_direct_skills":profiles,
                "squad_energy_debit":audit.squad_energy_spent,"motivated_players":audit.grants.len(),
                "fame_cost":manager.boundaries[0].payment.cost,"rollout":rollout}));
        }
        assert_eq!(before,ftag_editor::match_checkpoint::state_digest(&initial)?);assert_eq!(source.save.bytes,bytes);
        rows.push(serde_json::json!({"case":job.case,"options":options,"all_three_streams_held_fixed":true,
            "synthetic_unlocked_account":true,"source_unchanged":true}));
    }
    println!("{}",serde_json::to_string(&rows).map_err(|e|e.to_string())?);Ok(())
}
