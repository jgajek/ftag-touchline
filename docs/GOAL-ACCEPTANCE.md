# Requested-feature acceptance — Touchline 0.15.0

The three requested changes are implemented for the locally installed game rules. Verification combines the installed script contracts, source-derived branch regressions, observed live draw fixtures and native-backed UI/save tests. Live spot checks continue during ordinary gameplay as requested; this is not a claim about future game versions or developer debug overrides.

Installed script archive SHA-256, rechecked during release packaging: e87ca149d49bb27e21e992ff557e2c77e59feebd0934173b19db7d3d8c669a2b.

| Requirement | Implementation and checked contract | Authoritative verification |
| --- | --- | --- |
| Reject illegal talents | Tier/slot/rank limits, initial marker preservation, legal plan choices, one active training course and supporting training edits are enforced in Rust, not only the UI. | editor.rs native_talent_limits/validate_talent_unlock; player_rules.rs; goal-current-development-constraints.txt; goal-final-player-rules.txt |
| Remove direct rate editing; individual/bulk 2× positional XP | Rust rejects arbitrary rate fields and direct XP/training-perk overrides. The UI exposes only the native positional-XP match counter; bulk edits preserve unrelated player fields. Shipped documentation no longer advertises removed controls. | development.rs Tree::write; RuleAction::Rates; goal-current-positional-xp-flow.txt; goal-current-development-constraints.txt; README.md |
| Basic-class promotion and initial selection | Native prerequisites, specialization XP, class/level supporting edits, weighted three-choice draw, legal selection and training are handled together. Cancelled previews retain the stable repair draw and leave the source unchanged. | initial-talent-audit-native.txt; talent_plan.rs; player_rules.rs; goal-current-talent-training-flow.txt; goal-final-player-rules.txt |
| Inside break-ins | Native class/start/destination rules, allowed intermediate teammate swap, destination-teammate rejection, per-defender fresh draws, failed swap/early stop, half Defence, subsequent CD reaction, energy and free point/time behavior. | special-run-audit-native.txt; mixed-breakin-allocation-native.txt; movement.rs regressions; mixed-breakin-all-tests.txt; linked-special-search-focused.txt |
| Contested multi-tile runs | Native movement zones, route grouping/leader/masks, one shared attacking draw, interceptions, partial deflections, reroutes and blocked-escape fouls; state and fatigue carry into subsequent actions. | xp-action_flank_capture-native.txt; movement.rs; rerouted-run-continuation-audit-tests.txt; goal-final-special-plays-ui.txt |
| Throw-ins | Legal teammate/range/protected-keeper targets, no delivery draw, interception/struggle rebound draws, keeper hand/foot branches, offside exemption, taker return and restart continuation; long-throw versus clearance reception effects are distinct. | clearance-throw-wrapper-native.txt; clearance-shared-lofted-native.txt; aerial.rs; clearance.rs; aerial-continuation-audit-tests.txt; goal-final-special-plays-ui.txt |
| Olympic Kick | Native three-cell path, shared attempt/counter budget, Playing Out, support masking, Motivation/weakness, keeper/blocker rebounds, no invented skip/point bonus, native rewards and corner continuation. | shot-skill_corner_maple-native.txt; shot-trace_corner_maple-native.txt; olympic-bounce-continuation-native.txt; special_skills.rs; olympic-corner-search-focused.txt |
| All seven enabled skills | Rainbow Feint, Slide Tackle, Layoff Pass, Long Pass, Nutmeg, Cannon Shot and Olympic Kick have replay/search handlers. Native geometry, counter talents, retry budgets, possession/movement, availability, energy, patches, contact and rewards are implemented. Disabled native commands are not exposed as missing actions. | recommender-action-inventory-native.txt; duel-core-native.txt; skill-counter-map-native.txt; ball_skills.rs; passing_skills.rs; special_skills.rs; walls.rs; linked-pass-budget-all-tests.txt; goal-final-special-plays-ui.txt |
| Shared completion and continuation | Search and replay share native eligibility. Both RNG streams are cloned; effect expiry, acquisition, offside, point/time accounting and native restart/roster transitions are carried forward. All eight captured team counters were checked against native callbacks; missing special-shot, cross-possession and offside updates were corrected. | RECOMMENDER-COVERAGE.md counter inventory and source records; offside-counter-all-tests.txt; offside-counter-live-evaluation.json; offside-counter-turn-ui.txt |

## Release checks

- 593 backend tests pass; the test scopes above are inspected, not inferred from the count alone.
- Full special-play browser/native regression and player-rule/save-hash regression pass: goal-final-special-plays-ui.txt and goal-final-player-rules.txt.
- Current live-capture recommendation lines are complete and unchanged after the final counter fixes, with zero rejected replays. Bounded search ranks explored sequences, not a mathematically exhaustive optimum.
- Desktop IPC registers the editor, live reader, play/cross/draw/penalty forecasts and evaluator commands.
- Release 0.15.0 is built with custom-protocol, embedding the frontend for standalone use: release-0.15.0-build.txt.
- Installer verification checks an isolated test copy's binary hash, version registration, desktop/Start-menu shortcuts and complete uninstall cleanup: release-0.15.0-installer-roundtrip.txt. Existing installations and game saves are untouched.
- Deliverables: dist/Touchline-Setup-0.15.0.exe and dist/Touchline.exe. The executable's ProductVersion/FileVersion are 0.15.0.
- Installer SHA-256: 81761B5C5DB0317C5A54CF2FA8092110F8DF0D0DCE650236D1607C67FDECFE2B.

The detailed historical source-review and regression record remains in EDITOR-RULES-AUDIT.md and RECOMMENDER-COVERAGE.md. Earlier progress entries there describe the state at that point; this acceptance snapshot records the packaged result.
