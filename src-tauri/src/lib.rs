#[cfg(feature = "desktop")]
pub mod desktop;
#[cfg(feature = "desktop")]
mod match_diagnostics;
pub mod development;
pub mod editor;
pub mod format;
pub mod league;
#[cfg(feature = "desktop")]
pub mod rosters;
#[cfg(feature = "desktop")]
pub mod visuals;

pub mod player_rules;

pub mod sponsor;
pub mod club_advisor;
pub mod transfer_forecast;

pub mod play_calculator;
pub mod simulation;
pub mod opening_forecast;
pub mod scheduled_startup;
pub mod match_policy;
pub mod match_checkpoint;
pub mod match_ledger;
pub mod live_review;
pub mod follow_simulation;
pub mod follow_search;
pub mod match_execution;
pub mod live_fixture;
pub mod cup_group;
pub mod startup_weather;
pub mod startup_rng;
pub mod startup_stadium;
pub mod startup_referee;
pub mod startup_banners;
pub mod startup_repairs;
pub mod junior_generation;
pub mod startup_campaign;
pub mod startup_notes;
pub mod startup_slice;
pub mod startup_network;
pub mod startup_backup;
pub mod startup_host;
pub mod endgame_review;
mod match_notification;
pub mod simulation_failure;
pub mod simulation_context;
pub mod simulation_manager;
#[cfg(feature="manager-duty-research")]
mod simulation_manager_duties;
pub mod manager_motivation;
pub mod manager_account;
pub mod match_motivation;
pub mod motivation_effects;
pub mod simulation_save;
pub mod simulation_study;
pub mod simulation_metrics;
pub mod simulation_adversarial;
pub mod simulation_search;
mod simulation_reuse;
#[cfg(feature="preparation-prefix-reuse")]
pub mod simulation_prefix;
pub mod preparation_advice;
pub mod preparation_follow;
pub mod score_tactics;
pub mod conditional_search;
pub mod preparation_chase;
pub mod preparation_tactics;
pub mod preparation_formation;
pub mod preparation_refinement;
pub mod preparation_specialist;
pub mod preparation_assignment;
pub mod preparation_setpiece;
pub mod preparation_corner;
pub mod preparation_rest;
pub mod preparation_late_rest;
pub mod preparation_manager_changes;
#[cfg(feature="setpiece-no-change-inspection")]
mod preparation_setpiece_inspection;
pub mod preparation_portfolio;
pub mod saved_preparation;
#[cfg(feature="search-profile")]
pub mod search_profile;
pub mod native_ai;
pub mod native_ai_runtime;
pub mod native_ai_forecast;
pub mod native_ai_adapter;
pub mod native_ai_attack;
pub mod native_ai_crossing;
pub mod native_ai_controller;
pub mod native_ai_breach;
pub mod native_ai_kick_out;
pub mod native_ai_out;
pub mod native_ai_out_defense;
pub mod native_ai_corner_defense;
pub mod native_ai_corner;
pub mod native_ai_trick;
pub mod native_ai_values;
pub mod native_ai_dispatch;
pub mod native_ai_trace;
pub mod native_ai_map;
pub mod native_ai_movement;
pub mod native_ai_movement_extra;
pub mod native_ai_menu;
pub mod native_ai_merge;
pub mod native_ai_pass_extra;
pub mod native_ai_flight;
pub mod native_ai_plan;
pub mod native_ai_rank;
pub mod native_ai_reach;
pub mod native_ai_skill;
pub mod native_ai_long_pass;
pub mod native_ai_cannon;
pub mod native_ai_capture;
pub mod native_ai_capture_routes;
pub mod native_ai_capture_map;
pub mod native_ai_isolate;
pub mod native_ai_positioning;
pub mod native_ai_environment;
pub mod native_ai_defense;
pub mod native_ai_pressing;
pub mod native_ai_evade;

#[cfg(feature = "desktop")]
pub mod live_match;
pub mod planning_capture;
pub mod planning_preparation;
pub mod halftime_advice;
pub mod planning_advisor;
pub mod planning_fixture;

pub mod draw_forecast;
pub mod shootout;
pub mod shootout_kick;
pub mod shootout_match;
pub mod cup_fixture;
pub mod cup_match;

mod corner_cover;
pub mod crossing;

pub mod action_progress;
pub mod discipline;
pub mod movement;
pub mod turn_search;
pub mod recommendation_cache;
mod movement_range;
pub mod talent_plan;

pub mod arrangements;
pub mod field_cohort;
pub mod field_match_reload;
pub mod field_player;
pub mod field_projection;
pub mod field_reload;
pub mod formation;
pub mod formation_analysis;
pub mod formation_matchup;
pub mod formation_counterplay;
pub mod opponent_observation;
pub mod kickoff_lineup;
pub mod formation_reinforcement;
pub mod formation_attack;
pub mod formation_progression;
pub mod formation_buildup;
pub mod formation_kickoff;
pub mod formation_finishing;
pub mod formation_parameters;
pub mod formation_participants;
pub mod formation_placement;
pub mod formation_qualification;
pub mod formation_repair;
pub mod opponent_preparation;
pub mod preparation_context;
pub mod formation_selection;
pub mod formation_threat;
pub mod formation_top;
mod free_kicks;
pub mod match_attributes;
mod native_math;
mod penalties;
mod possession;
pub mod possession_support;
pub mod pressing;
pub mod restart_decisions;
pub mod roster;
pub mod roster_history;
pub mod match_performance;
pub mod match_rewards;
pub mod match_experience;
pub mod campaign_statistics;
pub mod player_leveling;
pub mod skill_state;
pub mod sporting_anger;
mod turn_patches;
mod turns;
mod match_delay;

pub mod substitution_decisions;

mod manager_policy;
mod manager_change_opportunity;
mod reserve_choice_opportunity;

pub mod penalty_advice;
pub mod cup_completion;

pub mod retained_values;
pub mod roster_flexibility;

mod possession_exit_opportunity;
