# Offline match simulation and adversarial refinement

For the consolidated formation and match reasoning, see
[Tactical principles](TACTICAL-PRINCIPLES.md). It separates native rule evidence,
conditional hypotheses, complete-match findings and outstanding validation.

This experimental Rust API and CLI extend the existing seeded action replay into two-half exhibition games. Original saves and game memory are read-only. This is a research engine, not yet a claim of complete native-game fidelity or globally optimal play.

The product deliverable is Touchline's game advisor: squad and formation
preparation, match actions and tactics, substitutions, set-piece placement and
manager decisions. Simulation supports repeated improvement against the native
AI, using known RNG states and balancing wins, positional XP, goals, assists,
saves, tackles, energy, cards/injuries and opponent opportunities. Evaluate
advice quality and computational cost together. Campaign-wide parity is not a
release gate; reproduce match mechanics and preparation/manager behavior where
they affect advice. Do not claim global optimality from a bounded search.

**Native-opponent requirement:** the default `rules.opponent` is `native_ai`. The match runner executes the native controller/runtime one operation at a time and retains private selection draws, armed continuation and ideas in checkpoints. A complete `native_ai_snapshot` is required; missing native state or unsupported callbacks stop explicitly without proxy fallback. Historical diagnostic self-play results cannot establish improvement against the in-game AI. Broad complete-match parity remains unproven. Native planning capture, Important payment and halftime carryover now have direct observations; the specific limits are recorded below.

The normally human side has full visibility of its opponent's squad and saved formation before kickoff. Opponent-aware preparation considers the whole available home squad, including reserves, against that information. The opponent formation stays fixed during that preparation. Native formation scoring, selection and placement provide initial candidates. The adversarial runner can then compare explicit alternative starting lineups and in-match policies.

The offline `manager-duty-research` feature compares timed substitution role
quality with energy-first selection, including native opponent flank/heading
bonuses. Eighteen complete full/retained comparisons improve one early-rest
alternative and tie five paired cases; the best rest result in each of the
three match inputs is unchanged. This feature is absent from the desktop build
and does not change advisor candidate routing. See
[manager-duty-v1-report](../research/manager-duty-v1-report.md).

The follow-up within-outgoing selector changes no choices in eighteen
additional-stream contexts: eighty of ninety unique plan evaluations complete
with independent retained parity, while two Barcelona contexts remain unscored
on the malformed native free-kick command. A guarded research reuse function
certifies thirty-two completed alternative trials as exact duplicates. The
known unequal-energy fixture separately exercises its changed-choice branch.
There is no production ranking or latency improvement claim. See
[manager-duty-v2-report](../research/manager-duty-v2-report.md).

Follow's fast decision search now treats an immediate-substitution-only prefix
as fallback unless an evaluated play/setup continuation supports it. This fixes
a source-bound goalkeeper-slot chain caused by repeatedly retaining an untaken
free-kick asset. Queued changes and native manager mechanics retain their
behavior. Fifty-four fixed plan checks produce forty-eight independently exact
complete results and six unscored outcomes; best-plan quality is mixed, so the
new standalone build remains a test preview. See
[manager-chain-v2-report](../research/manager-chain-v2-report.md).

Manual substitution eligibility was also tested with a lazy domestic-quota
count shared within one immutable enumeration. Six captures preserved ordered
choices/errors and nine complete Follow pairs preserved full reports and
private final states. Although the eligibility microbenchmark improved, full
Follow CPU rose from 26.125 to 26.375 seconds in this small local sample. The
declared promotion gate failed, so production was restored and the prototype
archived. See [manual-quota-reuse-v1-report](../research/manual-quota-reuse-v1-report.md).

## Current native manager validation

The approved disposable Polonia fixture verifies Important's eight-fame payment
before field initialization, one seasonal use, and no second charge at kickoff
or halftime. All eleven starters receive the role-specific Motivation grant;
renewal at halftime matches the predicted human player state. Prospective
checkpoints match through the first-half summary. See
[paid-talk-half-v1-report](../research/paid-talk-half-v1-report.md).

The original second-half-boundary forecast remains a recorded failure. A
source-based retrospective replay now includes the intervening no-edit squad
screen close: it publishes both teams' latest backup indices, which explains
why the third opponent replacement remains pending. Two engine corrections
preserve native typed card tables and consume the card photograph's global RNG
draw. Together these reproduce that recorded checkpoint with zero mechanical
differences under the unchanged comparator. Two fresh prospective native AI
continuations also match through minute72; they contain no new card award and
do not independently validate another halftime or card event. See
[pending-publication-v2-report](../research/pending-publication-v2-report.md).

Use the current field cohort for active players. Campaign replacement links and
placements can already describe a pending change; those alone do not establish
that a substitute is on the field. Future scheduled startup RNG prediction is
still disabled. The local kickoff-reader preview fixes null native loose-ball
scratch at an owned kickoff while retaining the raw null for diagnosis.

## Inputs and RNG boundaries

A match checkpoint contains `scene`, `draw_snapshot`, `contact_context`, physical-side-to-original-club mapping `sides`, `zero_time_passes`, and optional `native_ai_snapshot`. The primary and campaign generators, balanced-roll history and human flags persist. The live reader additionally captures the private AI generator and compact automatic/armed/selected-plan summaries, with a repeated RNG-state consistency check. The live reader retains the private native continuation graph and marks `continuation_complete` true only when its capture has no warnings. Unsupported or partial graph captures remain incomplete; they cannot certify a reply. Candidate replays clone these states. Only the selected action advances the match state. A pre-match lineup is intended for manual application: generating proposals does not consume the supplied kickoff RNG checkpoint.

The input generator must describe the intended kickoff boundary. A generator captured during another match provides a repeatable experiment seed; it does not establish what a future real match will roll after its own initialization. Full-match equivalence requires matching every intervening draw-consuming callback. The present native-derived lifecycle still needs end-to-end observed-game validation.

## Match lifecycle

Both teams use the shared legal action, contact, restart-placement and substitution replay rules. At each decision, a bounded beam searches isolated successor states, including exact seeded outcomes, and executes its selected first decision. Action families share the search budget so large movement/pass menus cannot starve changes or set pieces. Offline policy access is independent of the native human flags that affect random-roll rules.

At halftime the engine swaps physical sides and human flags, mirrors retained player positions and patch references, resets the half-local clock, restores formations, alternates kickoff, and reloads both native cohorts. Original club identities remain stable in scores and statistics. Standard halftime recovery is eight energy, doubled by the native stamina-half perk, capped at 100; players with recovery days are excluded. No extra random draws are synthesized.

Native End turn consumes no clock or energy. Two passive planners can therefore pass forever. After two consecutive zero-time passes, the offline policy must choose a legal play. This policy memory is in the checkpoint, making resume deterministic. Decision-limit or unsupported-state stops report `complete: false`; they cannot win an experiment.

A whole-input native-selection cache was tested and rejected. In controlled
same-binary preparation searches it increased CPU use from 31.422 to 33.797
seconds and from 40.531 to 41.656 seconds. Only four selections were reused in
the first case, and none in the second; keying and retention cost exceeded the
work saved. A speculative-reply variant also regressed the defensive-corner
sample. Advice stayed exact and full-match reports were byte-identical. The
prototype is archived in `research/experiments/native-selection-cache`; none
of that cache or its hashing overhead is compiled into production. Evidence is
in `test-output/candidate-selection-cache-controlled.json` and
`test-output/selection-cache-restoration-verification.json`. The next profiling
target is human action search. These paired samples reject this prototype,
not all possible caching strategies.

Score-only whole-match beam evaluations now skip the pressure and Motivation
components that their scorer does not read. Published line valuations and live
advice still compute both components. Six alternating-order before/after pairs
across three reused fixtures preserve complete reports, private final states,
events, metrics, cup results, RNG and forecast counts exactly; each run also
checks an independent full/retained replay. Across two repetitions per fixture,
process CPU falls about 2.9% for Barcelona and 2.7% for Rome, while Marseille is
effectively unchanged. These small local gains are not a universal latency
claim. The simulation-feature suite passes 1,284 tests with two ignored.
Evidence and exact timing scope are in
`test-output/unscored-assets-v1-benchmark-verification.json`.

The simulation's human action search now shares immutable beam states and the
retained first action with local reference counting. It retains the best
descendant's score rather than another complete copy of both squads and RNG
states. Candidate order, replay budgets, scoring and selected actions are
unchanged. In two paired preparation-advisor samples, process CPU fell from
36.031 to 32.063 seconds and from 42.703 to 35.844 seconds (about 11% and 16%).
Advice was identical after excluding timing/cache metadata, and complete-match
reports were byte-identical. These are two local samples, not a universal speed
guarantee or a claim of better tactics. The frozen binaries, input hashes and
reports are recorded in `test-output/shared-search-states-comparison.json`;
`research/benchmark_shared_search_states.py` reproduces the comparison.

An opt-in `search-profile` build now separates candidate generation, replay and
valuation, then splits movement replay into normalization, validation, preparation,
action, reactions, transitions and roster synchronization. Run the diagnostic
`simulate_match run --search-profile` after building with
`--no-default-features --features search-profile --example simulate_match`.
The normal report stays on stdout and phase timings go to stderr. Phase times
are inclusive wall-clock diagnostics, not additive CPU measurements; normal
advisor builds compile the scopes out. `profile_preparation_search.py` records
two complete fixtures and verifies byte-identical reports across profiling builds.

These profiles identified duplicated squad copies in movement replay. Pressing
normalization already owns a complete working context, so replay now transfers
that context into action preparation instead of cloning it again. Later baseline
reads use only ball/game/restart flags and Motivation presence, which normalization
leaves unchanged. Caller state and late-error rollback remain intact.

Eight sequential fresh-process before/after comparisons, alternating execution
order across two repetitions, retain identical advice and byte-identical complete
reports at unchanged search budgets. Captured full-game CPU falls about 16% in
both repetitions; managed full-game CPU falls about 8–9%. Captured advisor CPU
falls about 15–16%; managed advisor samples vary from about 9% to 34%, so the
larger result is not a general latency claim. Exact inputs, executables and all
samples are in `test-output/owned-replay-benchmark.json`. The change is retained.

Additional controls preserve the ownerless-halftime 0–2 result, a constructed
away-side 2–2 match and the complete failure report for a malformed native
free-kick command (`owned-replay-additional-verification.json`). The latter
remains incomplete; no fallback continuation or result is invented. All 992
library tests and all-feature/all-target compilation pass. The updated standalone
preview is `dist/Touchline-efficient-replay-preview.exe`; it is separate from the
earlier preview and the installed app. Build hashes are recorded in
`test-output/owned-replay-build-verification.json`.

Reserve-replacement proposals are now ordered by the incoming-minus-outgoing
native formation score for the occupied role. Previously a small search batch
tested the first campaign-index starter's replacement first, usually the
goalkeeper. Mutation families still share the same budget, and a seven-match
preparation comparison still tests six alternatives plus its baseline. The
role score only orders proposals; complete native-opponent rollouts select the
advice using all requested objectives. Later generations score the deployed
parent, including its previously promoted classes, rather than the original
saved classes.

The three paired checks in `test-output/role-gain-shortlist-comparison.json`
changed the replacement alternative in each matchup and exactly reproduced
the other six candidates. Overall selected plans and their metrics stayed
unchanged. The replacement itself improved in one Polonia sample and worsened
in the other, so this heuristic does not establish stronger match performance.
Each selected deployment was independently replayed with unchanged opponent
and preparation RNG states. The final parent-aware source reproduces all
initial candidate results and the desktop preparation API/cache through
`research/verify_role_gain_shortlist_final.py`; evidence is in
`test-output/role-gain-shortlist-final-verification.json`. Targeted regressions
cover a weak outfielder and a refinement step that promotes a defensive
midfielder before choosing the next replacement.

Coordinated preparation now complements local edits. `LineupEdit::Setup`
invokes native whole-squad selection and placement on an isolated copy of the
campaign generator. It resolves anew for every scenario, with the observed
opponent unchanged. Opponent-aware top analysis and five ordinary defensive
presets provide proposals; illegal and duplicate deployments are discarded
before match attempts. Coordinated proposals and local moves interleave in
the formation family, preserving the seven-match desktop budget. Setup must
be the first edit; subsequent relative edits can refine its output.

The initial three-case comparison (`coordinated-setup-comparison.json`) kept
the same selected plans and reproduced the six shared candidates exactly.
One new rollout exposed an ownerless-half-end wrapper bug: it tried to select
a loose-ball planning actor after the half was already terminated. The wrapper
now retains its scene marker at terminated boundaries, without inventing
possession, action points or RNG draws. The formerly stopped match completes
0–2; its first 33 events and checkpoint remain exact, and continuation from
that checkpoint produces identical final state, all RNG generators and
remaining events (`coordinated-setup-ownerless-half-verification.json`). This
fixture comes from offline coordinated preparation, not a native UI recording.
The final desktop backend completes all seven captured-kickoff candidates,
retains its previous selected plan, and passes cache and independent replay
checks (`coordinated-setup-final-advisor-verification.json`). Initial comparison
timings predate the halftime fix and do not measure final-source latency.

`research/verify_coordinated_setup_stress.py` constructs a deliberately
misplaced Legia outfield, then uses shared final-engine rollouts to compare
equal seven-plan pools. The best completed coordinated plan loses 0–1 versus
the best completed local plan's 0–3, permits one opponent shot versus four,
and earns 89 positional XP versus 72. It spends 109 energy versus 104. Both
have zero cards/injuries, goals, assists and saves, and two tackles. Each pool
has six completed plans; a shared native free-kick command failure is excluded.
The independent selected-plan replay passes, with preparation preserving the
opponent and all supplied RNG states. This constructed stress case demonstrates
a useful coordinated alternative; it is not a natural-match or held-out
generalization claim. Evidence is `coordinated-setup-stress-verification.json`.
All evidence paths in these paragraphs are under `test-output/`.

## Dressing-room decision rules: staged, not connected

`manager_motivation` now ports native domestic-league AI motivation chances
and the subsequent AI choice using a supplied global generator. Zero chances
still consume the two selection words when a nonempty AI profile exists.
Choosing between Yell and Inspire consumes a third word only when both are
available. Important consumes one selection word, marks its season use and
persists through halftime without new selection draws. Disabled/debug cases
and absent/empty profiles preserve the supplied team and generator. A false
member in a nonempty profile does not make the entire profile absent. The
function returns isolated copies of the team and generator, plus the exact
raw word sequence; it does not optimize the native opponent's choices.

Human option quotes enforce the supplied effective ability levels, campaign
eligibility, existing choice, Important's season/halftime limits and resource
balance. Costs use the native competition table and sequential single-precision
difficulty scaling/ceil operations. National-team quotes use reputation;
club quotes use fame. These facts must come from the applicable game context;
the API does not infer them from a club name or silently grant abilities.

Definitions are extracted directly from the installed archived coach/club
tables by `research/extract_dressing_room.py`. Readable bytecode and raw cost
instructions, source hashes and callback order are reproducible with
`research/audit_dressing_room.py`. The independent verifier
`research/verify_manager_motivation.py` checks 672 AI selections (including
complete RNG state/word sequences), 756 league threshold cases and 272 human
cost/eligibility cases. These 1,700 source-rule comparisons pass
(`test-output/dressing-room-rules-verification.json`); they do not establish
observed native UI parity.

Fresh domestic virtual fixtures now connect these rules and the player-effect
callback through `simulate_match prepare --manager-decisions`. This path captures
the active saved manager's unlocked abilities, fame, national reputation and
Important season counters, together with the opponent's native motivation profile
and domestic table facts. The active profile supplies capabilities even when a
different club is selected as the hypothetical human team. Payments and season-use
changes affect cloned experiment state only. Fame subtraction retains the native
base-1000 digits exactly, including balances beyond 64-bit integers.

The optional request field `kickoff_motivation` selects a legal human talk;
`rules.halftime_motivation` selects the halftime talk. Omitted choices decline.
The native AI chooses its own talks from its saved profile and source rules.
Selections are installed before field loading, including Relax, and effects run
at the source kickoff/halftime boundaries. Serialized checkpoints retain the
account and both teams' effect audits, preventing repeat payments or grants on
resume. Boundary failures retain the last complete state transactionally.
Cup/group AI chances require their native aggregate/table facts; league chances
are not a fallback for them. Source callback evidence is
`test-output/dressing-room-source-audit.json`: kickoff applies both teams'
effects before `field_team.setup_begin`; halftime's `setup_reset` applies them
after both loads/arrangements and `reset_turn_p0`, conditional on `show_changes`.
The legacy unmanaged fixture path retains its original behavior and warning.

`research/verify_manager_account.py` passes 141 independent payment cases and
checks the actual saved profile. That profile has all four talk abilities locked
and 26 fame; the engine rejects paid choices rather than granting capabilities.
`research/verify_managed_fixtures.py` completes two fresh virtual games (0–0 and
3–3), independently checks native AI selection words and verifies exact full-state,
event and all-RNG resume. A separately labeled synthetic unlocked-account variation
checks that a paid halftime Yell is charged once. Evidence is recorded in
`test-output/manager-account-verification.json` and
`test-output/managed-fixture-verification.json`. All 992 library tests pass.

Managed lineup candidates now regenerate from an immutable pre-talk preparation
template. The template is shared across state clones; it retains the native
opponent's prepared squad and the RNG checkpoint before selection/effects.
Candidate edits change the human squad before both field cohorts are initialized
and talks are applied. Serialized templates support the same deployment after
resume. Older managed snapshots without a template require fresh save preparation.
Frozen managed fixtures retain exact kickoff/full-game state, metrics, events and
all generators. Eight unmanaged preparation combinations also match the frozen
pre-refactor executable exactly. Evidence is in
`test-output/managed-preparation-verification.json` and
`test-output/managed-preparation-legacy-initialization.json`.

Strategies can now specify `talks: {kickoff: ..., halftime: ...}`. Explicit null
declines that boundary choice; an omitted `talks` object preserves the input's
kickoff choice and the caller's halftime rule. Legal talk mutations participate
in the bounded search alongside tactics, substitutions and formation changes.
Both payments are checked before a candidate spends a match attempt; locked,
unaffordable and conflicting Important choices are omitted. Unit checks cover
replacement players under all four talk types, one-time costs/grants, serialized
deployment and legal two-boundary mutation generation.

The preparation backend completes a seven-match comparison on a fresh managed
fixture with native AI Inspire, verifies identical-state cache reuse and exactly
replays its selected plan (`managed-preparation-advisor-verification.json`).
A separate explicitly synthetic unlocked-profile study uses 13 attempts across
two refinement generations, including two talk candidates. It selects Preserve
management without a paid talk, improving its training result from 0–0 to 2–1;
independent deployment reproduces every selected metric. The selected plan's
held-out seed stops at the known malformed native free-kick command, so that
comparison remains unknown and the strategy is not promoted. Evidence is in
`test-output/managed-preparation-search-verification.json`; this is not a general
improvement claim or a controlled timing benchmark.

Touchline now exposes this through **Match adviser → Plan from save**. Open a
campaign, choose the human home club and native AI away club, and compare plans.
The form supports country filtering, weather/host league, explicit repeatable roll
sequences and league round. It uses the loaded campaign rather than staged editor
changes. The active saved profile supplies manager abilities/fame even when another
club is selected. A checkbox explicitly excludes manager talks for experiments
without compatible domestic table facts; the engine never silently invents those
facts. Capturing scheduled-fixture startup rolls remains unfinished.

The current native boundary audit is documented in
[STARTUP-RNG-BOUNDARY.md](STARTUP-RNG-BOUNDARY.md). Fresh planning reads preserve
the fixture inputs but reveal that the native generator can advance before a
match starts. Resolved dump file-output calls do not certify the remaining VM
diagnostic callbacks or the complete preparation-to-kickoff stream.

The read-only `saved_preparation_catalog` and `advise_saved_preparation` commands
share immutable loaded sessions and run outside the UI thread. Catalog fingerprints
bind requests to the loaded campaign. Changing the draft, opening/reloading a save
or leaving the view rejects obsolete results. Output includes named XI/bench,
coordinates, all tracked objective metrics, manager policy and kickoff/halftime
costs. Important continuation is displayed without a second charge. Live-match
state and preferences remain separate from virtual match planning.

`test-output/saved-preparation-verification.json` records all 2,066 clubs, exact
agreement with independent CLI preparation, stale/same-club rejection, cache reuse
and independently replayed selected score/metrics. This fixture completes four of
five attempted candidates; the incomplete native command is excluded. Combined
evaluation selects a 0–1 result with no added injury days over a 1–1 baseline with
121 injury days, using 71 less energy and allowing three fewer opponent shots.
This is a trade-off under current objective weights, not improved win performance.

Browser verification covers save opening, team selection, talk cost/Important
presentation, explicit talk opt-out, disabled controls, obsolete results, escaped
names/errors and both supported widths. Existing live-advice/editor flows pass.
See `test-output/saved-preparation-ui-verification.json`. All 992 library tests
pass. The separately compiled preview is
`dist/Touchline-save-planner-preview.exe`; build/hash evidence is in
`test-output/saved-preparation-build-verification.json`. It has not been launched
or installed over the current app. These checks do not establish observed native
game UI parity. Live manager facts at already-paid boundaries, broader strategy
validation and efficient live-phase optimization remain active work.

`motivation_effects::apply` now executes the selected choice atomically on
retained native runtimes and projects the result to the scene/contact models.
It resets the five source fields, reloads training/motivation bonuses, grants
Yell/Important patches immediately and consumes one global integer draw per
active entry for Inspire, including injured entries. Inspire increments the
meter without immediately activating a threshold grant. Yell grants and
updates attributes before draining campaign energy across the squad; its
subsequent field-energy copy deliberately retains cached param/skill values.
Truthy recovery flags exclude campaign energy loss, while injured active
records skip the field-energy copy. Existing statistics aliases follow the
changed runtime. None of these operations chooses a talk or charges resources.

The callback preserves the other team and the primary/private RNG snapshots,
and rolls back the whole operation on a late failure. Five regressions cover
ordering, resets, both-team global RNG order and atomic rollback. The independent
checker `research/verify_motivation_effects.py` passes 78 callback cases,
396 immediate grants and 198 Inspire words with source arithmetic and complete
global RNG equality (`test-output/motivation-effects-verification.json`).
`research/verify_motivation_effects_resume.py` checks serialized Yell/Inspire
states through eight first-half decisions and exact split resume. These are
counterfactual effect injections, not observed native talk timing or legal
paid-choice advice. The previously frozen 0–2 default match retains identical
gameplay/state/RNGs (`motivation-effects-resume-verification.json`), and the
desktop preparation backend passes cache and independent selected-plan replay
checks (`motivation-effects-advisor-verification.json`). These last two evidence
files are also under `test-output/`.

Full-match energy metrics use current healthy active-field energy and campaign
energy for the rest of the squad. Changed/disabled field records are historical;
they must not override later bench recovery or squad-wide drains. Injured field
records likewise must not override the campaign energy assigned by the native
injury callback, which `save_team` preserves. Regressions check both cases.
This corrects the energy objective rather than changing gameplay or RNG rules.
Historical candidate utilities remain specific to their frozen builds; fresh
strategy comparisons must use one current metric definition throughout.

The tactical valuation now also follows current campaign energy for healthy
outgoing players, including historical disabled records. The previous lookup
masked halftime recovery and subsequent drains with the old field snapshot.
Two regressions first failed under the old scorer: after a native manager save,
substitution and half-summary callback, campaign energy was 48 while the scorer
still read the outgoing record's 40. The corrected scorer returns 48, retains
current active-field fallback data and preserves the conservative injury fatigue
floor. Tactical utility and physical postmatch energy metrics remain distinct;
an injury reset cannot erase already observed fatigue. Win-priority controls,
whose energy utility is zero, retain byte-identical complete reports and all RNG
states (`tactical-bench-energy-isolation-verification.json`).

The same refinement exposed invalid local preparation edits. A real saved
Legia setup contains eleven field placements, but native loading excludes one
suspended and one injured player, leaving nine active. Managed edits now resolve
against that actual cohort. Regeneration carries only placement, learned-class
primary tags and order back to the pre-effect template, preserving previous
manual preparation without copying energy, grants or XP. No-op deployment remains
exact, including after a previous replacement. Coordinated setup still considers
the whole eligible squad. The UI's starting lineup now lists actual field IDs,
so unavailable saved placements cannot appear as recommended starters.

Repeating the two-generation, two-opponent search with the same 26-attempt budget
restores previously rejected swaps/replacements: attempts increase from 19 to 22,
and the two invalid-deployment errors disappear. Source facts, frozen fixtures,
before-failure tests and corrected tests are linked from
`test-output/loaded-lineup-advice-coverage-verification.json`. The native opponent
and all initial generators remain fixed. The resulting training strategy is not
promoted: its results worsen on the declared new opponent and new roll sequence.
Complete outcomes, including goals, assists, saves, tackles, positional XP,
health, energy and opportunities, are retained in
`managed-loaded-squad-refinement-verification.json`.

Fresh per-match search on the validation opponent selects a 3–1 virtual win,
compared with the frozen training plan's 0–0. The original 4–2 winning setup has
seven injury days and 206 energy spent; the selected plan has three injury days,
114 energy spent and lower positional XP (37 versus 152). It also earns more
assists, saves and tackles while allowing more shots. Independent deployment
reproduces every selected metric (`match-specific-refinement-verification.json`).
This supports retaining match-specific comparison rather than installing the
training winner as a universal policy; it is not a general win-performance claim.

The saved-preparation API again passes cache and independent replay checks;
browser coverage includes actual nine- and eleven-player recommendations and
the existing live/away preparation flows. All 995 library tests and all-target,
all-feature compilation pass. Current evidence is in
`loaded-lineup-advice-{verification,ui-verification,build-verification}.json` under
`test-output/`. The updated standalone preview is
`dist/Touchline-squad-advice-preview.exe`; the installed app and running game
remain untouched.

## Objectives and measurements

Each team has independently configurable nonnegative weights for winning, goals scored, positional XP, assists, saves, tackles, cards, injury days, energy, and opponent opportunities. Live-adviser priorities are also available as policy variants. These are explicit preferences, not altered game rules.

Reports contain separate team and campaign-player statistics. Assists use the native player `pass` counter, saves use `save`, tackles use `capture`, and player goals use `goal`; ordinary completed passes are not assists. The game's credited tackle category includes native branches such as an outfield shot stop. Team goals include goals credited without an individual scorer. Successful player statistics survive substitutions and physical-side changes. XP comes from each committed decision's native positional-XP gain, including periods whose counters are subsequently saved/reset.

Opponent opportunities currently use native shot and corner counts in experiments; the action planner also penalizes advanced opposing possession. These are measured proxies, not a calibrated expected-goals model. Net energy spent includes halftime recovery. Injury cost counts added recovery days, not pre-existing absence.

`simulation_study::compare` retains a Pareto frontier: a candidate is excluded only when another completed candidate is at least as good in every reported objective and strictly better in one. The first candidate's evaluation weights stay fixed across the experiment; a policy cannot improve its score by changing the judge's weights. Scalar selection uses match-result points (win 3, draw 1, loss 0), then the documented additional benefits and costs in `TeamMetrics::utility`.

`simulation_adversarial::refine` optimizes the human side against one fixed native opponent. It rejects multiple opponent policies in native mode. Explicit diagnostic mode can alternate proxy best responses for both teams. The runner caches tested pairs, retains full objective vectors, and stops at round/match budgets, stable responses within supplied finite candidate sets, or a response cycle. A cycle retains competing candidates and is not reported as convergence. `robust_selected` requires completed coverage against every supplied opponent; untested coverage cannot win a worst-case comparison. Evaluation weights remain fixed while internal tactical preferences vary. This is bounded candidate search, not a global-optimum proof.

## CLI

Build with:

```powershell
cargo build --release --no-default-features --manifest-path src-tauri/Cargo.toml --example simulate_match
```

The executable is `src-tauri/target/release/examples/simulate_match.exe`.

For an arbitrary save matchup without a live RNG capture, supply explicit seeds:

```powershell
'{"kickoff_seeds":{"action_seed":11475,"campaign_seed":522882081}}' |
  .\src-tauri\target\release\examples\simulate_match.exe prepare SAVE HOME_RECORD AWAY_RECORD
```

This creates a repeatable synthetic kickoff with fresh balanced-roll history,
consumes the native one-word action draw to initialize the opponent's private AI
generator, and starts the separate campaign generator at the supplied seed.
Campaign settings still supply random-reduction, action duration and giftedness;
`match_context` can specify weather and competition. The campaign seed denotes
the synthetic kickoff boundary, without pretending to replay presentation or
campaign initialization. Do not mix `kickoff_seeds` with captured RNG fields.
The generated checkpoint can feed `advise`, `optimize`, `deploy` and `run` directly.
The Rust entry point is `simulation_save::prepare_seeded_match`.

To initialize the opposing squad with the connected native preparation path,
use this separate virtual-fixture contract:

```powershell
'{"opponent_preparation_seeds":{"action_seed":11475,"global_seed":771,"tour":1}}' |
  .\src-tauri\target\release\examples\simulate_match.exe prepare SAVE HOME_RECORD AWAY_RECORD
```

Here `global_seed` starts before NPC recovery, energy, collision repair and
formation setup, then continues directly into the simulated match. Tour zero
selects native energy reset; later tours generate energy using the saved date
difference. The human planner sees the newly prepared opponent and can adjust
its entire available squad afterward. The opponent is prepared from the saved
human setup and stays fixed during candidate comparisons. Native in-match AI
and managerial decisions then control it. The Rust entry point is
`simulation_save::prepare_opponent_seeded_match`.

This path stops explicitly if the game would call the unported junior-player
generator; it never keeps a depleted squad as a substitute. The shared stream
includes the supported preparation callbacks, **not campaign/presentation
startup**. It is a repeatable virtual fixture, not an actual scheduled-match
RNG forecast. `kickoff_seeds` retains its separate already-at-kickoff contract;
the two inputs cannot be mixed. Campaign settings are required.
`research/verify_seeded_preparation.py --native-opponent` exercises this path.

These experiments are **not predictions of the next scheduled fixture**. The
save's scalar seed does not contain the complete live generator state. The
`kickoff_seeds` adapter preserves the opponent's saved squad/formation, which can be
short-handed; native pre-match squad repair remains an open validation task.
Subsequent opponent gameplay and managerial decisions use the native AI.
`research/verify_seeded_preparation.py` checks full-match repeatability,
independent replay of selected advice and preservation of the input save.

The native formation stage is now available separately as
`formation_repair::setup`, after campaign effects, energy and roster repair.
It evaluates every roster member with the native non-repair scoring rules,
applies ordinary defense-preset class weights or top-club opponent analysis,
uses the native extra top-club candidates, and rebuilds field/reserve placement
and order. It commits the roster, RNG and draw log together and rejects squads
that cannot provide eleven distinct field players. The ordinary defense preset
must come from the native standings/power calculation; it is not guessed.
Installed parameters and source hashes are regenerated by
`research/extract_formation_preparation.py`.

This component is wired into the opt-in virtual-fixture path above. The earlier
`simulation.setup_opponent` callbacks update effects, reset/generate energy and
generate juniors for depleted rosters before formation setup.
`opponent_preparation::initialize` now ports the first two stages transactionally:
injury recovery, NPC skill progression, and energy initialization. Recovery
finishes before skill progression, which grants at most one skill level per
update and discards excess elapsed days. The reset-energy branch checks recovery
member presence; generation checks truthiness, fills saved reserves to 100 and
consumes one global RNG word per available saved field player even when the
random range is zero. Exact elapsed days from the saved `last_match` must be
supplied; recovery days are not substituted for this date difference. Source
parameters are regenerated by `research/extract_opponent_initialization.py`.

`preparation_context::from_save` now resolves the calendar day, signed Gregorian
elapsed days since the AI club's last match, and its ordinary domestic defense
preset. It rebuilds standings from completed results using the native primary,
head-to-head, card and original-index tie-breaks. A club outside the human club's
division retains the source's missing position `-1`. The separate nonleague
power-preset primitive preserves exact equality tests. Packed row arrays in
league tables/results are decoded with their original framing and ordering.
The read-only `preparation-context SAVE HOME_RECORD AWAY_RECORD` command exposes
these inputs; `research/verify_preparation_context.py` independently checks four
save-derived pairings against Python date arithmetic and result aggregation.
That is a source-rule audit, not a directly observed native pre-match recording.

Domestic reset/generate selection, junior-requirement detection, collision
repair, goalkeeper energy reset and the complete saved day copy are connected
transactionally in that path. Collision defaults are audited immutable imports
from the supported installed game; the read was performed without invoking game
code or changing memory. General junior requirements use absolute card recovery;
native-reserve counts use the different native ban predicate.

Campaign/presentation startup RNG accounting, actual junior generation when
required, observed pre-match comparison and desktop save-matchup integration remain
open before claiming native pre-match preparation. Regression tests cover short-handed saved
formations, recovering starters, reserve placement, top-club extra selection,
repeatability and atomic failure; these are component checks, not an observed
native pre-match parity claim.

| Command | Input | Output |
| --- | --- | --- |
| `list SAVE` | Save path | Club record IDs, names, countries, roster counts |
| `preparation-context SAVE HOME_RECORD AWAY_RECORD` | Save and club IDs; no stdin required | Calendar, last-match elapsed days, sorted domestic standings and defensive preset |
| `prepare SAVE HOME_RECORD AWAY_RECORD` | stdin JSON with `opponent_preparation_seeds`, `kickoff_seeds`, or captured RNG state | Opponent-aware home preparation and kickoff checkpoint; the explicit seed modes have distinct boundaries |
| `prepare ... --saved-lineup` | Same | Both saved formations |
| `run` | stdin checkpoint, or `{state, rules}` | Full match or explicit incomplete stop, events and metrics |
| `study` | `{candidates: [{label, state, rules}], perspective: 0}` | Trial measurements, Pareto frontier, best completed match |
| `refine` | `{state, strategies, rules, rounds, match_budget}` | Cached matchups and alternating best-response history |

`refine` strategies contain `label`, `policy` (beam/search limits and priority), `objectives`, optional `management`, and optional `lineup`. A lineup specifies stable roster `manage_id` and native `[width row, distance from own goal]` placement. It must be applied before kickoff and cannot select injured or suspended players. The runner supports explicit squad/formation proposals independently of in-match substitution choices.

`research/run_simulation_refinement.py SAVE CAPTURE HOME_RECORD AWAY_RECORD --output RESULT.json` prepares saved and opponent-aware human candidates against one fixed native opponent. Until the native dispatcher is complete, trials stop as incomplete. Its default budgets are four refinement rounds and eight matches. `--diagnostic-proxy` explicitly enables development-only proxy self-play; `--expanded` adds cautious-XP and opportunity-denial challengers. The script records engine identity, source/capture hashes and verifies that the original save remains unchanged. The capture can use either `{scene, context, snapshot}` or live-reader field names.

## Native AI port checkpoint

The concrete `native_ai_controller.rs` connects normal-play attack, capture, isolation, positioning, defense and termination to dispatch and private-RNG selection. Save-corpus checks select normal-play commands for either physical side and execute their first command through the shared action engine. The simulation runner now uses the same executor for native operations, including penalty decisions. A regression compares continuous execution with checkpoint resume, including both generators and native plan memory. These checks do not prove complete native-match parity.

`native_ai_breach.rs` implements free-kick attacking and defending placement. It preserves temporary player-position changes without occupancy changes, the native same-passer merge quirk, a two-point attacking planning budget, early defensive-player removal, inverse availability, shot-lane threat projection and placement scoring. `native_ai_kick_out.rs` supplies native possession distribution through direct/relay joins. `native_ai_out.rs` supplies primary attacking throw-in setup, shot-first/retention-second search, receive-header probability, fallback placement and player-ordering helpers. `native_ai_out_defense.rs` supplies defensive cover and ordinary-defense fallback. These policies are connected to the controller. `native_ai_corner.rs` also supplies attacking corner setup, header priorities, direct/pass/crossing branches and persistent ideas; `native_ai_corner_defense.rs` supplies defending placement and marking. A captured-squad test executes all placement phases for both physical sides. Native callback replay bypasses manual UI square filters while retaining phase, identity and coordinate checks. Restart component tests establish ordering, scoring and immutable inputs, not whole-match parity. Capture-risk filtering accepts an off-field restart ball without relaxing ordinary capture-origin validation.

`research/audit_native_ai.py` inventories 22 installed AI scripts containing 259 named functions, records source hashes and import dependencies, and writes `test-output/native-ai-port-inventory.json`. `native_ai.rs` ports `setup_rgen` and noisy ranking/threshold selection. `native_ai_values.rs` ports category value formulas and selection filters from `logic_param`, including the extra private-RNG draw in the kick filter. Ranking/noise happens before that filter draw. `setup_rgen` consumes one primary-game word and seeds the private AI old-MT generator. Ranking uses noisy keys but acceptance tests the original value. These primitives do not constitute complete AI dispatch.

`native_ai_dispatch.rs` ports the normal, non-tutorial `logic_state.execute_advance` call order behind a fallible native host interface. Kickoff, restart move-count boundaries, possession/loose-ball/keeper paths, accepted-but-unarmed isolation, and restart-skip fallthrough are preserved. An unavailable finder is an error, never an empty candidate menu or proxy fallback. The concrete controller is connected to the single-operation simulation executor.

`native_ai_trace.rs` ports `plan_stat` and shared `trace_plan` aggregation behind action-specific map/probability callbacks. It preserves projected-turn termination, bonus/free action timing, select/isolate marker behavior, pressing extras, chance products, kick/bounce fields, and the lofted-pass/precision-shot restriction. This is the native probability trace used to rank plans, separate from exact seeded match-action execution. Ordinary movement, ground passes and ordinary shots are connected below; callbacks for the remaining action families are still needed.

`native_ai_map.rs` supplies an isolated native board imported from synchronized field runtimes. It implements queued projected moves, occupancy identity, partial/all reversion, position/on backups, attribute/skill undo, wall-square removal and the native opposing-sweeper selection/reaction. Strong-flank movement saves exact old attribute floats for reversal and shares the reload engine's zone/factor definitions. No projection consumes game, campaign or private-AI RNG.

`native_ai_movement.rs` generates ordinary native `denum_move`/`denum_move_ball` candidates and joins, preserving x-then-y order, native class/star ranges, keeper-goal insertion, protected keeper restrictions, pressing depth rules and distinct path checks. It supplies `trace_move` and the native CD interception probability estimator, including basic-FW damping. `trace_basic_plan` connects these real callbacks to the shared plan tracer and board/sweeper projection. Ordinary movement alone must never be used as a complete native policy. `research/extract_native_ai_movement.py` records the parameter-source hash and regenerates movement and flank-capture definitions.

`native_ai_movement_extra.rs` implements `denum_bonus_move` for both ball states, native class-zone range checks and running-goal reject/origin callbacks. Bonus enumeration scans y then x, excludes normal-range tiles, and unconditionally checks pressing as depth zero. Only carries require an empty intervening route. Flank estimates reserve nearby opponents once, skip the first route square and merge attack in native leader order. The later native `trace_move` callback deliberately replaces that preliminary flank estimate with CD probability. Running-goal origins depend on the designated keeper leaving goal, accept occupied origin squares and trace occupancy toward the empty goal. Bonus distance grants no extra action point or free trace age. These candidates share `native_ai_plan` tracing and ranking.

`native_ai_menu.rs` supplies all entries of the installed `move_list`, `move_ball_list` and `move_ball_fast_list` in their original order, including bonus moves and evasion skills. Native learned-skill and `enable_skill` checks run before candidate generation; active skill estimates require captured local context. The fast list omits ordinary/bonus carries and ordinary dribbles while retaining feint, winger and Kick Forward. This concrete host connects movement generation to `native_ai_reach::find`, including its private-RNG draws and reversible frontier projections. Its complete `PassHost` supplies ground pass, throw-in, long pass and lofted pass in action/receiver-list order, then Layoff Pass in receiver/x-offset/y-offset order. It preserves opening-move/throw/corner restrictions, receiver restrictions, longitudinal maximums, learned-skill gates and native reach projection rules. The designated thrower (`base.bk`) is explicit and required for throw menus; it is not guessed from a projected receiver. Reach paths can feed shared native ranking, but complete possession and match policy finders remain separate dependencies.

`native_ai_pass_extra.rs` adds native lofted-pass/throw joins and traces and Layoff Pass joins/receiver displacement. Lofted preliminary estimates use distance-dependent aim and destination marking; tracing adds only a penultimate-cell aerial interceptor and a receiving contest one square farther toward goal. Header contests use initial skill modifiers; protected keeper contests use passive modifiers and Out talent. Throws retain their distinct fixed attacking potential and designated thrower. Layoff checks range to the receiver rather than the landing square, rejects wall/occupied destinations, combines direct skill-counter interceptions with receiver CD reactions, and retains that join-time estimate while tracing only receiver movement. Shared plan tracing enforces the native lofted-pass/precision-shot restriction through the real action id. The parameter extractor records source provenance. UI-only potential display/fake-value annotations are omitted from these isolated probability calculations.

`native_ai_flight.rs` ports native defender gathering and pass/ordinary-shot probability callbacks. It preserves on-route reservations, off-route support order, merged defence and energy-leader movement, keeper and AM/DM scaling, the initial-breach exception, marking at the destination and along a corner pass, shooting-origin levels, precision-patch expiry and free-kick wall calculations. It imports wall/marking slot references from captured match context. `research/extract_native_ai_flight.py` regenerates the installed parameters with their source hash. These are the AI's own probability estimates, including its original arithmetic and callback order; they do not use the human optimizer's seeded-outcome oracle.

`native_ai_skill.rs` ports scalar and linked-counter skill estimators, including their different potential formulas, talent deductions, ordered attempt vectors, luck-patch expiry, weakness and local fullback damping. Pressing/ball/wall context comes from the capture, and nonempty pressing masks retain player identity across linked contests. The linked estimator uses the native constant ten and unrounded passive defender potential; replacing this with the normal player-potential formula changes AI decisions. Empty attempt vectors are explicitly unsupported until the installed vector-max builtin's empty-input behavior is verified; no value is fabricated.

`native_ai_long_pass.rs` joins long passes using direct route occupants followed by deduplicated corner markers, shared skill-counter and pressing-mask state, destination marking, the native low-chance corner exception and action-point bonuses. The native long-pass callback is `trace_empty`, so its join-time estimate stays attached to the plan without projecting defender movement. `native_ai_cannon.rs` supplies straight/diagonal cannon origin rays, wall/blocker stopping order and the native designated-keeper skill trace. `research/extract_native_ai_skills.py` regenerates skill/counter/fullback definitions with source provenance.

`native_ai_capture.rs` implements the installed capture/keeper-capture/hard-tackle/slide-tackle action family: reject callbacks, native origin enumeration, `find_capture` candidate construction, preliminary estimates and trace callbacks. Normal and slide tackles queue their two-player swaps in opposite orders, with different availability flags; offset slides leave the carrier in place and exclude that carrier from CD reactions. Keeper capture retains its separate point bonus and free-age flag and does not queue a swap. Hard-tackle preparation and trace scoring deliberately retain the native distinctions in luck checks, card penalties, nationality bonuses and preliminary attack boosts. Captured possession, support, keeper-use and red-card state are required. `research/extract_native_ai_capture.py` regenerates the parameter definitions with source provenance. Common availability and the full capture finder's movement/pressing combinations remain separate dependencies.

`native_ai_evade.rs` ports native feint, dribble and Kick Forward joins/denumerators and their trace callbacks, plus goalkeeper-evasion shooting origins and callbacks. It preserves pressing-depth rules, protected keepers, native candidate order, unchanged join-time probabilities, last-blocker displacement, the wall exception and occupied-destination Kick Forward no-op. Winger enumeration and probability/displacement tracing preserve the skipped first probability square, half-strength CD reactions and extra/free-action flags. The installed helper compares numeric route-cell teams against `info.team`, which initialization leaves null. Binary analysis verifies that equality returns false for different value tags, so this check rejects no numeric team, including friendly occupants. `research/native-vm-comparison-evidence.json` records the binary hash, opcode dispatch and comparison/reset addresses. `research/extract_native_ai_evade.py` regenerates the shared parameters and source hash.

`native_ai_plan.rs` connects ordinary move/pass/shot, long-pass, cannon, capture and evasion sequences to one projected board and the shared plan tracer. Regressions cover pass–carry–shot combinations, a supporting defender moving before contesting the next shot, long-pass and keeper-capture action bonuses, required local skill/possession context, keeper-luck expiry after a preceding action, a slide tackle displacing the keeper before a cannon shot, and dribble displacement before shooting. Goal-evasion callbacks contribute kick probability separately from ordinary evasion success, while winger movement contributes its native extra score. Its `rank` adapter supplies action-global identity, destination and installed restart permissions, evaluates competing concrete plans and restores the temporary projection even on error. Remaining action families and full finder integration are still required before this can control an opponent.

`native_ai_rank.rs` ports `trace.sort`, `filter_empty`, `sort_list4`, `filter_list4` and `compare_sequence`. Sorting rejects incompatible restart openings, uses the last command's longitudinal distance from the own goal, removes terminal isolation markers, negates keeper-isolation distance and passes native features to the category value function. For each trick command it traces a copy with that command removed by **index**; the last successful counterfactual supplies the baseline. A positive score differing by strictly less than one receives the native minus-ten penalty. The parameter extractor records the installed table hash. Ordinary rejected traces score minus one hundred; native trace errors skip a counterfactual but abort primary sorting, and unavailable callbacks remain errors. Duplicate filtering compares truncated score, command count and native action-object identities, ignoring player/position arguments; the selected-object exemption does not replace the retained comparison baseline. These are deterministic native ranking primitives, separate from subsequent noisy action selection and its private RNG draws. Terminal-isolation/trick metadata is supported behind the ranking host; their complete generators and callbacks are still dependencies.

`native_ai_attack.rs` implements `kick.gather_kick_actions`, `find_kick`, `refine_kick`, `find_attack_pmax`, staged preliminary origin sorting and the complete `process_man`/`process_man3` branches. Shooting globals retain cannon/feint/precision/power/dribble/run order, learned-skill gates and keeper-luck suppression. Running-kick rejection stays separate from origin availability. Walls and `no_replace` filter points before chance callbacks; refinement rejects the old origin and every occupied replacement. Origin levels are sorted independently before concatenation. Cannon preliminary chance is the native constant one with no bonus, distinct from its later skill trace. Olympic Kick uses its curved three-square skill-counter route and empty trace callback, retaining chance and point bonus. The installed corner enumeration always returns the upper corner and ignores level; the declared `use_corner_kick` argument is unread by the native gather callback. These quirks are preserved. The attack maximum ignores goalkeepers and keeps the first row on equal longitudinal distances.

The three-layer attacking branch reserves one point for shooting, runs the complete carry reach host, and joins only best paths with **exactly three** commands before appending the shot. Opening/restart restrictions suppress this branch at depth zero. It returns the consumed private RNG words and preserves the input board; resulting plans use shared native tracing and ranking. Both short branches and their wrapper are implemented below; crossing and final finder selection still need integration before this can control an opponent.

`native_ai_trick.rs` ports native AM trick eligibility/generation, prefix construction and projected displacement. It retains opponent-list order, the class-zone/once-per-turn/wall restrictions, and the native blocked-first-step behavior: fallback guards inspect the same occupied first step rather than an alternative, so no fallback can succeed. The trace resolves the current target-square occupant, requires an empty destination and disables only the displaced player; it does not repeat generation eligibility checks. Trick prefixes preserve an action point and trace age, and concrete ranking applies the installed counterfactual trick penalty.

`native_ai_attack::same_player_short` implements the complete `man == src` part of `process_man2`: direct, exact one/two-move carry joins, direct free-kick shot flags and AM trick variants at original/projected shooting origins. Both reach searches execute before the opening/restart restriction discards movement plans, preserving private RNG consumption. The native preparation allowance checks learned Layoff Pass even when global skill use is disabled. Reserving points may produce negative projected budgets; native `plan_stat`/reach treats only exact zero as exhausted. Negative projections therefore retain normal expansion and its private draws, while final scoring rejects plans that exceed the actual point budget.

`native_ai_merge.rs` ports direct/offset pass joining and `merge_pass`/`merge_pass2`: direct deliveries precede one-relay alternatives in native teammate order, while offset alternatives replace the first receiver carry. The relay fast-pass gate uses the full suffix's remaining physical action budget as well as its projected budget and first-command bonus. Offset joining deliberately has no kickoff/corner filter; throw state is checked at depth zero even for a relay suffix. The native optional `link_pass_forward` placeholder is not emitted by the current menus and is not represented here.

`native_ai_attack::teammate_short` implements the `man != src` part of `process_man2`, including forced carry/pass reach, direct/relay delivery into receiver shooting plans, off-ball preparation, optional refinement and original/projected AM tricks. Pass-reach commands retain stable native receiving-player identity; result tracing follows the last annotated recipient through later carries. The pass finder leaves native `base.man` pointing at the sender, so the subsequent origin exclusion compares the sender position. Receiver movement after delivery remains permitted at kickoff, and refinement performs its carry reach even when it produces no shooting origins. An unreachable refined origin still invokes pass merging with an empty suffix list, yielding delivery-only alternatives. Both short branches preserve the native trick gate `(initial_enabled && one_step_path) || two_step_path`; a two-step arrival can therefore enable a trick after entering the AM zone. Generation commits private RNG only on success and preserves the supplied board.

`native_ai_attack::process_man` gathers shooting actions, computes the attack maximum, and sorts each level of shooting origins once on the original board. For the current carrier it concatenates the short branch and three-step branch on the same private generator; for another shooter it generates teammate delivery with refinement enabled. Without possession it tests every supplied pickup player in order, uses an exact one-command off-ball reach join, projects that pickup and prefixes the depth-one short branch. It does not regenerate shooting origins, update the native possession marker/local context or invoke the three-step branch after pickup. Late failures preserve the caller's private generator and board. `check_lists` supplies native pickup/shooter ordering: available non-goalkeepers only; Chebyshev pickup distance minus one for MF/FW basic specialists; carrier/FW/MF shooting priority; stable ties. An explicit selected-player override replaces the final shooting list, even for an unavailable goalkeeper.

`native_ai_crossing.rs` implements the installed crossing origin order, preliminary aim/chance estimates, native header probability trace, and complete per-player `crossing.process_man` branch. Its eight ordinary origins retain explicit upper/lower y order on both sides; a designated corner taker gets two corner origins. Native tracing tests near runner, deep runner, then the square occupant, unlike seeded execution's deep/near/occupant order. The deep-run guard's numeric-cell-team versus team-object comparison cannot suppress an allied near runner. Friendly header contributions accumulate without reducing the remaining flight chance; defensive headers reduce that chance. Offside rejection uses projected player positions and `base.corner`, which is distinct from the team's corner restart flag. Corner marking checks the header's original square. These probabilities are not clamped to one and this AI callback does not reproduce the seeded wall-header routine.

Crossing scoring rebuilds a copy of the actual goal-square occupant from that player's retained base, current projected position, environment and ordered patches, then rounds Control before adding the passive Out GK potential. `Map::from_match` now imports the environment and each synchronized runtime's patches. Missing refresh context is an error; scoring does not substitute the current Control value for the native refresh. Concrete crossing commands use shared plan scoring/ranking and export as native `crossing` commands. The per-player planner reuses the short branches with refinement disabled, never invokes the three-step branch, and uses the full pickup reach budget instead of reserving an action point.

Crossing helper insertion now preserves the original plans first and appends one/two-helper variants in native order. Prefix callbacks run directly through `native_ai_plan::trace_item`, without full-plan sweeper/age processing. The fixed destination list contains empty squares in the three heading columns; a helper's second move from that list must advance toward goal. Only ordinary movement has a native join callback here, so bonus runs are not synthesized. The second-helper loop leaves `base.man` changed: later first joins can use that last helper while the speculative projection still moves the first helper. This can generate stale-origin sequences which native final scoring rejects; generation preserves them. `crossing.find` sorts crossers by passing plus the carrier boost, independently sorts helpers by heading talent, and retains nonnegative plans in per-crosser ranked order without a global sort or value cutoff.

`native_ai_attack::find` now implements top-level `kick.find`: reject an unavailable designated carrier, resolve held-ball position from that player, apply the native idea flags (ignored when inverted), build pickup/shooter priorities, run crossing first, then generate/rank ordinary attacks. Only the ordinary shooter scan stops when its best score is strictly above the extracted native maximum; equality continues. Final stable sorting retains crossing-before-shooting tie order. Selection noise remains in the later logic-state selection callback. The full finder commits only its private generator on success; missing callback/context errors leave that generator and the input board unchanged.

The ordinary native finders, restart/penalty paths, armed continuation and three-generator checkpoints are connected. Whole-turn gameplay parity, native pre-match squad/formation preparation, remaining manager/lifecycle branches and the documented undefined restart fallback still require validation. Exact native-game future rolls require matching every intervening initialization/manager callback, not just supplying repeatable exhibition seeds.

The native `execute_action` assist lifecycle was also audited: it retains the prior passer in a local, clears the stored trace, restores it only for empty/movement/swap/AM-feint actions, and credits that passer on a subsequent goal. Crosses suppress that prior passer and use their own crosser-assist callback. Regression coverage checks that movement retains an assist opportunity while a shot consumes it and Hold clears it.

## Current validation and remaining work

Unit regressions cover immutable inputs, exact repeatability and checkpoint resume, opponent control without changing RNG-human semantics, terminal full time, halftime clock/side/score handling, native credited statistics, Pareto tradeoffs, response caching, and budget/convergence reporting. The opt-in `simulation_corpus` test prepares opponents from installed campaign files, imports native AI boards and marking/wall/skill/capture context, traces and reverses ordinary movement/pass/shot candidates plus learned long passes, cannons, immediate capture, evasion, bonus-movement, lofted-pass and Layoff Pass candidates, checks unchanged match/RNG inputs, and checks byte-exact preservation of originals. It generates two-layer concrete movement reach maps in both ball states and multi-player pass reach maps using separate seeded private AI generators, and ranks competing one-command plans. Capture, evasion, bonus-movement and Layoff Pass projections are applied and reversed to check displacement and availability. Callback coverage includes hypothetical normal-play skill menus on save-derived squads; it does not claim every tested candidate is selectable at the original kickoff boundary. These candidate checks are not whole-match native-AI validation.

The corpus also builds staged shooting origins for a hypothetical forward carrier, generates the native same-player short branch followed by the three-layer branch on the same private generator, checks the wrapper's corresponding output/draw count and final private generator, and scores their combined plans. It separately assigns a teammate as carrier and generates/scores the full per-player wrapper with refinement enabled. A nearby empty square then supplies a hypothetical loose ball: the native pickup list drives the full wrapper and its plans are scored for both physical sides. Original board and match/private-RNG separation are checked around generation and scoring. Empty branch results and plans rejected by native scoring remain valid diagnostic outcomes; no replacement tactics are synthesized.

The corpus additionally runs the complete attacking finder with no selected-player restriction, including crossing helper insertion and all eligible shooters, on both sides of each modern save-derived fixture. It checks final ranking order and board/save/RNG separation. The OneDrive run in `test-output/native-ai-full-finder-onedrive-corpus.txt` recorded 284–961 ranked plans and 93–278 ms per finder call; these are local diagnostic timings, not full-game throughput or observed native-play parity.

Exhibition save preparation uses explicit modern-rule assumptions: normal weather, three substitutions, both sides earn positional XP, no domestic nationality quota, no campaign medical staff, no nationality ability table, and no dressing-room motivation changes. It does not yet import every campaign/competition context. Version-14 base-game saves require rule migration and are rejected explicitly. Extra time, shootouts and season/transfer/financial management are not implemented by this driver. The existing single-penalty adviser is separate.

Before treating a learned strategy as native-optimal: validate whole matches and both RNG streams against observed native play, finish context import and missing lifecycle branches, broaden opponent and seed coverage, improve tactical candidate generation and response depth, and measure the frontier under larger search budgets. The initial CLI is not yet wired into the desktop navigation or packaged installer.

## Native exhibition validation

The managerial lifecycle audit corrected the exhibition factory to mark only club zero as human-controlled and club one as automatic, while retaining native `local` status for both clubs. Top-club qualification is cached from the saved lineup before human preparation, using native power/trophy rules. Penalty-manager dispatch uses the source-audited archive policy (disabled because the native emitted/tested mode strings differ). Halftime now copies current non-injured field energy into squad records before recovery, grants the stamina-half extra only when native ordered replacement history sums to exactly one, and sets second-half duration base to 46 for a 45-minute half. Unit regressions cover reserves, substitutes, position changes, pending changes and trauma recovery.

All numerical optimization and exhibition results below predate these lifecycle corrections and are historical diagnostics, not current verified performance. Their serialized requests retain the old control flags and must be regenerated through `prepare` before use. Corrected validation is recorded separately in `test-output/native-games-manager-lifecycle-steam.txt` and `test-output/simulation-manager-lifecycle-unit-tests.txt`; a successful offline run still does not establish observed whole-match native parity.

The first corrected Steam corpus stopped in `dlc2_single_3` after 33 decisions with `Choose running with the ball for the ball carrier`. The isolated request and original report are `test-output/native-manager-movement-repro-request.json` and `native-manager-movement-repro-match.json`. Both roster ball slots are -1, the ball is loose at [9,3], and an automatic centre-forward advance has put field player 10 on that square. Source `action_move_enable` rejects the manual menu entry there, but native selection invokes allocation/execution without that enable predicate. `action_move` acquires only at its destination. Native replay now permits that loose-ball-origin move, retaining the owned-ball guard and manual validation. The isolated replay finishes 1–0 after 50 decisions (`native-manager-movement-fixed-match.json`), and all 14 Steam exhibitions complete with exact checkpoint/resume and immutable-save checks (`native-loose-origin-steam-corpus.txt`). The library suite passed 880 tests at that checkpoint.

The same audit found that `reaction_move` awards positional XP for automatic CF advances and GK returns. Replay now applies that source-derived XP grant and clears its temporary learning badge, with a regression for the doubled GK grant and unchanged campaign RNG. The full library suite passed 881 tests after this correction (`test-output/native-reaction-xp-unit-tests.txt`). All 14 Steam exhibitions also completed (`native-reaction-xp-steam-corpus.txt`). The OneDrive matrix completed five matches, then hit the known free-kick non-placement gap in `dlc2_single_3` after 55 decisions (`native-reaction-xp-onedrive-corpus-direct.txt`); it does not pass the complete matrix. An earlier attempt to build that test while its Steam executable was running failed with a Windows linker lock; the direct run used the existing verified test executable after Steam finished. These remain offline source-derived tests rather than observed native whole-match parity.

A regenerated two-opponent request (`test-output/native-squad-lifecycle-search-request.json`) was evaluated for 20 actual match attempts with the corrected lifecycle, loose-ball native movement, shared aerial rebound rules and reaction XP. Seven candidates completed every supplied scenario. The current-squad baseline remained best among those candidates, drawing 1–1 against both opponents; the run demonstrates no improvement over that baseline. Human positional XP totals were 124 and 94; opponent shots were two and six; the second scenario added eight injury-days. Worst default utility was 658.4. Scores, all credited metrics, all three RNG states at deployment and unchanged opponent campaign players were verified by deploying and replaying the selected strategy. Exact report, executable/request hashes and checks are in `native-reaction-xp-search.json` and `native-reaction-xp-search-summary.json`. The 137.6-second search timing was measured during concurrent builds and corpus runs and is not a controlled throughput benchmark.

Excluded trials expose remaining native gaps: an off-ball command during restricted possession/restart, a strict native card-vector error, and the documented free-kick non-placement command. Budget-incomplete or overlapping-formation candidates were also excluded. These errors are retained in the search report; no fallback policy or guessed placement is used. Further strategy claims require fixing those mechanics and expanding opponent/checkpoint coverage.

The next audit corrected two additional exclusions. `roster::insert_card` now preserves pre-existing three-entry card vectors when the requested competition bucket exists, following native `insertCard`; it still rejects missing buckets transactionally. New card arrays retain the audited four-bucket initialization. A regression covers accumulated domestic yellows, preservation of other saved buckets, and rollback on a missing international bucket. Native off-ball execution also permits repositioning a teammate while its own goalkeeper holds the ball, following the same allocation/execution path that bypasses `action_move_enable`. Manual menu validation and restart setup restrictions remain. The isolated inputs are `native-reaction-xp-failure-5-request.json` (held GK) and `native-reaction-xp-failure-6-request.json` (card vector). Their original failed reports are preserved; new validation uses the `native-card-held-move` prefix. The original held-GK reproducer now reaches full time 1–0 after 56 decisions, and the card reproducer reaches full time 0–3 after 51 decisions. The source-audited executable hash and both results are in `native-card-held-move-regression-summary.json`.

The repeated 20-attempt search completed nine candidates across both scenarios, up from seven before these two corrections. The current-squad baseline remains best among those completed, with two 1–1 draws and worst utility 658.4; this does not show a strategy improvement. Selected deployment and replay reproduce both scores and all human credited metrics exactly and preserve all three RNG states and opponent campaign players at deployment. Reports and hashes are `native-card-held-move-search.json` and `native-card-held-move-search-summary.json`, with selected requests/replays under the same prefix. The 64.8-second timing is a local diagnostic, not a controlled comparison with earlier concurrent runs. Remaining rollout errors are the known free-kick non-placement gap; overlapping formations and budget-incomplete trials are also excluded.

The full-library run at this checkpoint reports 882 passing tests and one failing defensive-corner fixture, which lacks the attacking-AI capture now required by the concurrently changing corner recommender (`native-card-held-move-unit-tests.txt`). Both new focused regressions pass. No all-library-green or all-save native-parity claim is made.



The opt-in `simulation_native_games` integration test runs two arbitrary club pairs per modern campaign with explicit private AI checkpoints, normal 45-minute halves and fixed native opponent control. The initial matrix completed 8 OneDrive and 14 Steam exhibitions, including an exact checkpoint/resume comparison and score-to-credited-goal checks. Original saves remain byte-identical. These are reproducible offline exhibitions, not native-game parity recordings. An initial five-policy optimization sweep exposed an empty free-kick defense fallback that selects a normal-play command during setup; it remains an explicit failure and incomplete rollouts are excluded from recommendations. The same sweep exposed and led to correction of the native held-goalkeeper-ball capture filter and direct skip-turn replay, which bypasses the manual End Turn button predicate without changing clock/RNG semantics.

The first fixed-native-opponent optimization experiment compared a 24-replay baseline with four two-action, 48-replay policies (Win, Balanced, Positional XP and Energy) at the same explicit checkpoints. Four completed; Win encountered the documented empty free-kick fallback. Under the default multi-objective utility, Positional XP was selected among completed candidates (990.7 versus baseline 984.8): both drew 1–1, but opponent shots fell from five to three. This is a single-checkpoint candidate-set result, not a general recommendation. The Energy policy won 5–4 but accumulated 377 injury-days, demonstrating why winning alone is insufficient. Full payoff/metric records are in `test-output/native-adversarial-after-native-skip-fix.json`.

## Bounded squad and formation search

`simulation_search::optimize` and the `simulate_match optimize` command evolve the human deployment against fixed native opponents. Inputs are one or more pre-kickoff `scenarios` with the same human roster and explicit primary, campaign and private-AI checkpoints. Optional `seed` supplies an initial strategy; otherwise the current lineup and first policy are used. `rules` controls full-match replay, and `search` contains `generations`, `candidates_per_generation`, `elites` and `match_budget`.

Each generation interleaves priority and search-depth changes, learned-primary-class changes, reserve replacements, neighboring formation tiles, position swaps and human substitution policies across the elite deployments. Reserve order uses native formation role scores on an isolated planning generator; this prioritizes candidates without advancing any match checkpoint. Starter count is retained. Class promotion preserves every learned class, and deployment validation rejects invalid native tiles and conflicting kickoff positions. Only the human side changes. Opponent setup and native decision policy remain fixed.

Selection maximizes the worst completed supplied-scenario utility, then mean utility; equal utility prefers fewer seeded replays. Evaluation weights stay fixed while candidate priorities and replay settings vary. A candidate must complete every supplied scenario before it can be selected or enter the Pareto frontier. Partial budgets and unsupported native callbacks retain unknown scores. Canonical deployment/policy keys prevent repeat evaluation across generations. Identical prepared scenarios reuse a match result, including when the remaining match budget is zero. Reported `matches` counts actual attempts, `reused_matches` counts reused scenario outcomes, and failed attempts also consume budget.

The CLI accepts a request such as `test-output/native-squad-search-request.json`:

```powershell
Get-Content -Raw -Encoding utf8 test-output/native-squad-search-request.json | .\src-tauri\target\release\examples\simulate_match.exe optimize
```

The initial two-opponent, 20-match experiment found a learned-class plus Win-policy combination that won 3–0 and drew 2–2, compared with the baseline's 1–1 draw and 0–2 loss. Its worst-case default utility rose from -38.0 to 983.1. This demonstrates composition across generations, not global optimality or transfer to unseen opponents/seeds. The first experiment is retained in `test-output/native-squad-search-first.json` with its exact request. These research changes are separate from the packaged Touchline 0.19.0 recommender artifact.


`simulation_search::deploy` applies a selected strategy to a cloned pre-match state. The `deploy` CLI command accepts `state`, `strategy` and optional `rules`, and returns a ready-to-run request with the selected human policy. It refuses stale armed/native match ideas and preserves all three RNG streams and the opponent's campaign players. Selected requests and complete replays for the two benchmark opponents are stored as `test-output/native-squad-selected-request-0.json` / `-1.json` and `native-squad-selected-match-0.json` / `-1.json`. Their scores and credited metrics exactly reproduce the search outcomes; `native-squad-deployment-verification.json` records the executable hash and checks.

The final 20-attempt run took about 47 seconds on this machine. The best candidate remained the learned-class/Win combination, with worst utility 983.1; incomplete and overlapping-position candidates were excluded. The opt-in `simulation_search_corpus` test verifies a seven-game budget across two opponents, exclusion of incomplete candidates, unchanged input/save bytes, and reuse of duplicate scenarios even with a one-match budget. Search results are model- and checkpoint-specific and must be revalidated after native mechanic corrections.


## Native malformed free-kick command audit

The exact failing full-match request/report are `test-output/native-free-kick-nonplacement-request.json` and `native-free-kick-nonplacement-match.json` (18 decisions, first-half minute 30, human kick team 0, defending native team 1, setup move count 1). Normal AI finders can overwrite `select_skip` after free-kick placement candidates are exhausted. The resulting ordinary command has no `param` member, while `input_logic.select_logic_breach_action` reads `item.param.p`.

Read-only decompilation of `game64-current.exe` (SHA-256 `ba1f439291aebd5a851a59bb9f0bff20d57db5a31ec528f18c2a71ecc4acf7f7`) establishes that missing table-member and invalid array-index reads reset their destination to null and report an error. The named-member setter does not turn a null local into a campaign player. Evidence, addresses and complete getter/setter/error-handler decompilations are in `research/native-vm-null-member-evidence.json`; script source is in `test-output/native-free-kick-null-execution-source.txt`.

This does not justify a guessed skip or placement. With a null origin, `search_map` returns team/man -1; `breach_mode_move` then selects physical team1, reads `team1.list[-1]`, attempts invalid player writes, decrements team1's action points and advances the setup counter. The error reporter also has a debugger-dependent callback branch. Animation processing and live runtime error/debugger behavior have not been validated. The simulator retains the explicit unsupported error and excludes the rollout from recommendations. A live observation of that malformed branch is still needed before claiming faithful continuation, particularly when native AI occupies physical side zero after halftime.


## Expanded search and held-out preparation checks

The source-audited `native-adversarial-expanded` run used four generations, twelve candidates per generation and 64 attempted matches at two fixed opponent/RNG scenarios. Twenty-nine candidates completed all scenarios. A deeper 2x3/72 policy with the fixed current squad was selected in generation two, winning 2–0 and drawing 1–1 versus the fixed baseline's two 1–1 draws. Worst default utility rose from 658.4 to 960.5; mean utility rose from 827.1 to 1822.1. This is a tradeoff: total positional XP fell from 218 to 214, net energy expenditure rose from 306 to 332, and opponent shots rose from eight to nine. Both had zero cards and eight added injury-days across the two matches. Selected deployment preserves all three RNG snapshots and opponent players, and exact score/credited-metric replay checks pass. Reports, selected requests/replays and hashes are under `test-output/native-adversarial-expanded-*`. Timing was 190 seconds on this machine; this is a local checkpoint experiment, not a general performance guarantee.

Three held-out scenarios expose lack of transfer for that fixed deployment. Against Zagłębie Lubin (private AI seed 101), opponent-aware/shallow preparation won 1–0, opponent-aware/deep lost 0–2, fixed/shallow drew 0–0, and fixed/deep lost 0–1. Against TSV Hartberg (seed 202), the same configurations gave 1–0, 1–1, 0–1 and 0–1. Against ŁKS Łódź at new AI seed 303 they gave 2–1, 2–0, 2–1 and 2–0; deeper play added eight injury-days in that last case. All twelve full-match trials completed. Exact-state assertions verify that each shallow/deep pair starts from identical match and RNG state; `native-adversarial-factorial-summary.json` retains every credited metric. These results do not support deploying the training winner as a generally stronger strategy.

This experiment exposed a search canonicalization bug: an absent lineup override was converted into scenario zero's lineup and then applied to all opponents. Policy-only candidates now preserve each scenario's prepared squad/formation, as `simulation_adversarial::Strategy.lineup=None` already specifies. Explicit formation/class/reserve mutations still create fixed deployments. Deployment without a lineup override preserves the entire state byte-for-byte and rejects an already-started match. Focused regressions cover different prepared formations, policy-only versus explicit mutation families, and pre-match enforcement. Old fixed-lineup benchmark requests/reports remain historical evidence; new adaptive searches must be run with the corrected canonicalization before comparison. The corrected search passes all 885 library tests and the opt-in two-opponent search corpus (seven native matches plus duplicate-scenario reuse), with unchanged input checkpoints and original save bytes; see `test-output/native-adaptive-preparation-tests.txt`.


## Adaptive cohort and computation experiment

A cold, sequential A/B experiment tested an experimental 128-entry exact-state LRU around single native decisions. The key included the entire scene, match/campaign context, three RNG checkpoints and native queue/ideas. On a 20-attempt, five-scenario search it found zero hits in 545 native decisions. Uncached runtime was 45.89 seconds; caching took 48.64 seconds. Search results, scores, metrics, exclusions and selected candidates were identical after removing timing fields. The unsuccessful cache and CLI profiling controls were removed from production source. `test-output/native-decision-cache-ab-summary.json` retains executable hash and counters; this experiment does not show that less complete cache keys would be safe.

With policy-only preparation preserved, the five-scenario baseline draws 1–1 against each original opponent, then wins the three held-out cases 1–0, 1–0 and 2–1. Worst default utility is 978.4, compared with 658.4 in the old fixed-lineup experiment. This difference comes from preserving each scenario's prepared formation, not a new learned tactic. A 64-attempt refinement on this expanded cohort uses the `native-adaptive-five` artifact prefix. The 64-attempt refinement completed eight candidates across every supplied scenario, kept the adaptive baseline as best, and verified all five selected replays against their exact scores and credited metrics. Deployment preserved all three RNG states and opponent campaign players; the selected policy-only deployment also preserved each full prepared state exactly. Worst utility remains 978.4. The 204.5-second search duration overlapped a library test run and is diagnostic only. Exact reports, requests, selected replays and hashes are `native-adaptive-five-search.json` and `native-adaptive-five-summary.json`. The experiment supports retaining the incumbent over the tested alternatives; it establishes no new tactic improvement or global optimum.

Additional excluded trials exposed `Precision Shot is unavailable while the lofted-pass effect is active` and `Invalid native evasion actor`. Their exact requests and failed checkpoints are `native-adaptive-new-error-2-*` and `native-adaptive-new-error-4-*`. These failures require source/execution audits; they are not treated as losses or assigned a proxy continuation. The final uncached library run passes 885 tests (`native-adaptive-final-unit-tests.txt`).


## Displaced evasion actor and policy-board patch metadata

The saved `native-adaptive-new-error-4` checkpoint was narrowed to an evasion trace of a candidate whose origin held field player 2 (team zero) while the AI board belonged to team one. Native trace callbacks resolve the current occupant without the ownership check used during generation. In this case the native callback returns chance -1 and rejects that plan; the port instead aborted the whole finder with `Invalid native evasion actor`. Trace-only ownership validation was removed; generation/join checks remain. Native Kick Forward also returns immediately when its destination is occupied, before looking up the origin; replay now preserves that order. Two regressions cover a displaced actor rejecting the plan without mutation and an occupied-destination no-op with no actor at the old origin. Source and hash are in `test-output/native-evasion-trace-ownership-source.txt`.

After that fix the same full-match request passed the old evasion failure, then hit the precision-shot restriction. The independent precision reproducer had a `lofted_pass` entry with action_age=1 in the authoritative runtime patch ledger while retained `values.patch` was empty. Native shot estimation already rejects precision while that effect is active. The parallel accuracy correction reconstructs only id/action_age metadata on the isolated `native_ai_map::Map::from_match` board, preserving the retained runtime snapshot. No precision eligibility bypass was added. Motivation age checks and pressing restrictions use the same restored metadata.

With both corrections, the original precision request completes 1–0 and the original evasion request completes 0–1, each after 53 decisions. Exact reports and executable hash are `native-evasion-metadata-fixed-summary.json` and `native-evasion-metadata-fixed-{2,4}-match.json`. All fourteen Steam and eight OneDrive exhibitions now complete, including the corpus's exact checkpoint/resume, score/credited-goal and immutable-input/save checks. Corpus logs are `native-evasion-metadata-steam-corpus.txt` and `native-evasion-metadata-onedrive-corpus.txt`. The harness now collects incomplete reports across the entire corpus before failing, so a first fault cannot hide later fixture coverage.

The original free-kick non-placement request still fails at decision 18 under the corrected metadata (`native-free-kick-post-metadata-summary.json`). Its former OneDrive baseline failure no longer occurs, but that does not establish the malformed-branch continuation. The audit remains open. All earlier optimization payoff tables predate the restored AI patch metadata and must be regenerated before making current strategy recommendations; opponent plans and their subsequent RNG consumption can change. These remain reproducible offline validations, not observed native whole-match parity.


## Searchable human substitution management

`simulation_manager::Policy` is serialized as a tagged `management` object on each strategy. `rules.management` contains two original-club policies and defaults to `[{"mode":"tactical"},{"mode":"tactical"}]`. Native-opponent runs reject any override of the second club's management. Default `tactical` retains the existing bounded search over legal bench choices. `preserve` filters voluntary healthy replacements while retaining injured-player choices. Neither filtering policy forces an injured player off the pitch.

A timed policy such as `{"mode":"rest","earliest_minute":60,"below_energy":65,"minimum_gain":10}` requests a legal replacement once the native absolute match minute reaches the threshold, an active outfield player is below the energy threshold, and an eligible reserve offers the specified energy gain. It chooses the largest energy relief, then native formation score for the outgoing player's basic role. Scores use an isolated planning generator; actual player class is preserved. This is a searchable heuristic, not a native manager rule or a proof of optimal reserve assignment. It spends no rest replacement while an active player is injured, skips the native penalty pending-only window, respects captured manager access and delegates eligibility/quota/pending-change mechanics to `substitution_decisions`. Unknown manager access fails explicitly.

Search mutations include Tactical, Preserve, and Rest presets 46/80/10, 60/65/10 and 75/50/15 (minute/energy/minimum gain). Management belongs to the canonical strategy key, deployment and match rules. Policy-only mutations retain a null lineup, preserving each opponent-aware prepared formation. The opposing native controller and manager are unchanged.

Four manager tests cover legal deterministic requests, clock/RNG purity, actual simulator pending-choice commitment, injury choice availability, threshold/access rejection and prevention of native opponent overrides. The full library suite passes 892 tests (`test-output/native-manager-policy-final-unit-tests.txt`). The opt-in search corpus completes seven native games, four deployments and duplicate-scenario reuse (`native-manager-policy-search-corpus.txt`). An intentionally aggressive Rest policy (0/100/1) completes a full match with three human replacements; splitting after 17 decisions reproduces the exact final state (`native-manager-rest-validation-summary.json`). That execution test loses 0–1 and does not establish strategy quality.

`research/benchmark_simulation_management.py` compares all five presets on both the adaptive prepared squads and the previously selected fixed class/formation, using five identical explicit checkpoints per setup. It records all 50 trials, groups by setup/policy, excludes portfolios containing incomplete games, ranks by worst utility then mean utility, and replays every selected case to verify score and all credited metrics. Executable/checkpoint hashes, opponent player records and all three RNG checkpoints are checked. The study's best single match is deliberately ignored for portfolio selection. This is fixed-checkpoint research; native whole-game parity remains unverified.


The manager ablation completed 45 of 50 trials. All five incomplete games reproduce the same known free-kick non-placement command failure; exact reports are `native-manager-policy-ablation-incomplete-match-{33,36,38,43,48}.json`. Incomplete portfolios have null worst/mean ranking values and cannot be selected. No policy failure is interpreted as a loss or free win. Full inputs/results, binary/checkpoint hashes and grouped metrics are `test-output/native-manager-policy-ablation-{request,study,summary}.json`. The comparison took 125.75 seconds including five exact selected-case replays; supplementary failure replays are recorded separately. Timing was measured on a shared machine and is not an isolated speed benchmark.

| Squad setup / manager | W–D–L across five cases | Worst utility | Added injury days | Energy spent | Positional XP |
| --- | --- | ---: | ---: | ---: | ---: |
| Adaptive / Tactical | 3–2–0 | -2612.1 | 140 | 834 | 569 |
| Adaptive / Preserve | 0–3–2 | -330.1 | 24 | 788 | 565 |
| Adaptive / Rest 46/80/10 | 0–3–2 | -341.7 | 24 | 786 | 579 |
| Adaptive / Rest 60/65/10 | 0–3–2 | -330.1 | 24 | 790 | 577 |
| Adaptive / Rest 75/50/15 | 0–3–2 | -330.1 | 24 | 788 | 565 |
| Fixed incumbent / Tactical | 1–4–0 | 658.4 | 40 | 883 | 673 |

The fixed incumbent with Tactical management remains selected; all five deployments exactly reproduce scores and credited metrics. It has fewer wins than the adaptive Tactical baseline but a better worst supplied-case health-adjusted utility. No manager preset is promoted as a better default. Rest presets issued 13, four and two substitution requests respectively on adaptive squads. Filtering healthy substitutions can change bounded tactical search allocation even when no substitution is ultimately selected, so differences from Tactical cannot be attributed solely to executed bench changes. Adaptive Preserve used 3200 seeded replays versus Tactical's 3354, but its poorer results prevent treating that small compute reduction as a useful strategy improvement. The remaining four fixed-incumbent manager portfolios are incomplete and excluded from this table. Source/native-game AI parity remains a separate open requirement.


## Campaign global settings during preparation

`simulate_match prepare SAVE HOME_RECORD AWAY_RECORD` (campaign settings by default) and `simulation_save::prepare_with_campaign_settings` resolve four global campaign settings before creating field players: action duration (native saved seconds divided by 60), giftedness multiplier, low-random mode and balanced-roll option. Native `campaign/config.init_config` initializes known options from its default table then overwrites those present in the loaded config; the importer uses that rule for these four fields. Present invalid values fail explicitly. `campaign_settings` exposes the resolved values for inspection. The input generator words/cursor, duel history, human RNG flags, campaign generator and supplied private AI checkpoint are retained; saved RNG mode/balance metadata replaces the input mode metadata for this explicit preparation path. The scene RNG display/analysis mode is synchronized where it has an equivalent. Mode 2's human-favourable behavior remains in the seeded snapshot rather than a generic unseeded scene mode.

Source is `test-output/native-campaign-match-context-source.txt` (`setup_campaign`, lines 630–635) and `native-campaign-context-audit.txt` (`init_config`). The extracted installed default table is `src-tauri/data/campaign-match-settings.json`, regenerated by `research/extract_campaign_match_settings.py`; source table SHA-256 is recorded there. Its defaults are 120-second actions, giftedness 2, low-random mode 0 and balanced rolls enabled. Missing options in old modern-format saves therefore use those current installed defaults rather than arbitrary exhibition values. This does not resolve a different mod's overridden defaults.

The low-level exhibition `simulation_save::prepare` / `prepare_with_strategy` APIs retain action duration 2 minutes and giftedness 3 for explicit exhibition research. The CLI now selects campaign settings by default; `--exhibition-settings` requests the historical assumptions, and `--campaign-settings` remains an accepted explicit alias. Conflicting flags are rejected. Campaign-aware preparation is explicitly different: the tested Steam `dlc2_single_1` stores 90-second actions and resolves giftedness 2. Consequently earlier exhibition tactical/manager payoff tables do not establish performance under this save's actual global settings. The new settings reach initial field attributes as well as later actions/substitutions; applying them only after field initialization would leave incorrect native skill potential.

Two unit tests verify native default merging, seconds-to-minutes conversion, explicit overrides and rejection of invalid present values. The opt-in `simulation_campaign_settings` regression verifies read-only save handling, preserved RNG checkpoints/history, initialized attribute changes, full-time completion (2–0 after 73 decisions in the recorded Steam case), score/goal counters, and exact final-state equality across a split after 17 decisions. Logs are `test-output/native-campaign-settings-{unit-tests,steam-test,full-unit-tests}.txt`; the full library suite passes 898 tests at this build checkpoint. The release CLI build log is `native-campaign-settings-release-build.txt`.

This extends global match context only. Arbitrary fixtures still need a competition/weather choice; native nationality tables, domestic quotas, campaign manager/staff effects and complete initialization RNG alignment remain open. It does not turn exhibition preparation into a captured campaign fixture. Source `native-save-legacy-source.txt` also confirms that current native migration rejects campaign versions below 123; the installed base-format `single_1` has campaign version 109. Removing the version-14 guard would therefore require a source-supported legacy-rules path, not merely renaming its format/version or adding modern fields.


`research/benchmark_campaign_settings.py SAVE` re-prepares the original five-opponent cohort under exhibition and campaign global settings, then compares the former selected fixed squad under the same campaign settings. All 15 games complete under one hash-pinned executable; saved bytes, primary generator/history, campaign/private generators and opponent player records are verified. The re-prepared exhibition checkpoint is byte-for-byte equivalent as serialized JSON to the original case; its changed outcome relative to older reports reflects intervening native-controller source revisions. Only within-build comparisons below support settings/lineup conclusions. Artifacts are `test-output/native-campaign-settings-five-{request,study,summary,optimize-request}.json`.

| Current build preparation | W–D–L | Worst utility | Mean utility | Added injury days | Energy spent | Positional XP |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Exhibition / adaptive | 1–3–1 | -2612.1 | -0.54 | 148 | 831 | 624 |
| Campaign settings / adaptive | 2–1–2 | -40.15 | 1323.10 | 8 | 764 | 799 |
| Campaign settings / old fixed incumbent | 1–2–2 | -359.75 | 856.39 | 16 | 739.75 | 749 |

This is a context-correction experiment, not evidence that changing the game's global settings is itself an optimized tactic. It invalidates transferring the old fixed-squad selection to the campaign context; future search must use the freshly prepared campaign checkpoints. `research/run_simulation_optimization.py REQUEST_JSON OUTPUT_PREFIX` runs a bounded search, preserves complete per-scenario outcomes and verifies deployment against every selected-case score/credited metric with executable/request hashes.


The campaign-global Steam matrix completes all 14 games across seven modern saves, including saved and opponent-aware formations, distant foreign-league club pairs, credited-goal checks and unchanged source bytes. Per-game requests/reports and source settings are retained as `test-output/native-campaign-settings-steam-corpus-*`; its summary includes the exact executable hash. This matrix is independent of the older exhibition corpus and does not prove native whole-match parity.


The OneDrive campaign-global matrix also completes all eight games (four modern saves), bringing the new-context corpus to 22/22. `native-campaign-settings-onedrive-corpus-summary.json` records per-save giftedness/action-duration settings, scores, immutable-source checks and the exact binary hash. Unlike the test Steam save, some OneDrive saves explicitly use giftedness 3, which the importer retains.

The first campaign-global optimization consumes 64 match attempts across five scenarios, with ten fully evaluated candidates. It selects `Current squad / move 7 to 5,5`: worst supplied-case utility improves from -40.15 to -32.925, and mean utility from 1323.10 to 1585.64. Baseline scores are 2–0, 0–2, 1–0, 1–2 and 0–0 (two wins, one draw, two losses); selected scores are 0–0, 1–4, 1–1, 1–0 and 1–0 (two wins, two draws, one loss). All five selected deployments reproduce their score and credited player metrics exactly, with unchanged RNG streams and opponent campaign players. Search plus deployment verification takes 186.33 seconds on the shared machine. Full evaluations and replay requests/reports are `test-output/native-campaign-settings-optimization-*`.

The selected candidate is a weighted tradeoff: injury-days fall from eight to zero and yellow cards from one to zero; saves rise from five to thirteen. However, positional XP falls from 799 to 776, tackles from 25 to 19, energy spent rises from 764 to 784, and opponent shots rise from 19 to 24. Goals and assists remain four and one. It is therefore neither a component-wise improvement nor a demonstrated general optimum. It requires held-out opponent/checkpoint validation before a default recommendation. The native opponent remains fixed throughout; the search changes only the human deployment/policy/management.


### Revalidation after the automatic goalkeeper-return planner correction

A subsequent default-CLI rebuild incorporated a concurrent change in `turn_search` automatic goalkeeper-return handling. It changed match trajectories and metrics, so the immediately preceding 64-attempt optimization is historical evidence for its recorded binary, not a current deployment recommendation. This is distinct from changing campaign settings. `test-output/native-campaign-settings-default-cli-validation.json` verifies the CLI default equals explicit campaign preparation, explicit exhibition preparation reproduces the historical initialized state, and conflicting flags fail.

Under binary `9774dba3da4a20bd168b9311eafc195b6645443171bc1fe6b310037ad53cce01`, all 22 campaign-global corpus games again complete (`native-campaign-settings-current-{steam,onedrive}-corpus-summary.json`). The library suite passes 898 tests (`native-campaign-settings-current-full-unit-tests.txt`). The 15-match context comparison completes 14 games: adaptive campaign case 3 reaches the known free-kick non-placement command at decision 70, so that portfolio has null ranking values and is excluded. Its exact failure report is `native-campaign-settings-current-five-incomplete-match-10.json`; request and full trial table are retained beside it. This is not scored as a loss or a win.

The corresponding executable is preserved as `test-output/simulate_match-campaign-settings-9774dba3da4a.exe`. Research benchmark, corpus and optimization runners accept `FTAG_SIMULATION_EXE` to select a preserved executable; all record/check its full SHA-256. This allows replay of frozen research evidence while native planner/XP boundary audits continue in the shared worktree. Neither a frozen binary nor a completed offline corpus proves actual game parity.


The repeated frozen-build optimization consumes 64 match attempts and fully evaluates ten candidates. It selects an adaptive strategy (`lineup: null`) combining Win priority, the original 1×1/24 bounded tactical search, and Rest 46/80/10 management. Scores across the five supplied scenarios are 5–1, 1–1, 2–2, 3–0 and 3–0: three wins, two draws, no losses. Worst utility is 986.475 and mean 2203.715. All five deployments preserve their original prepared lineups/RNG checkpoints/opponent players and replay exactly. Total search plus five deployment replays takes 282.65 seconds while the shared machine also runs corpus checks. Inputs, full candidate evaluations, selected requests/reports and binary hash are `test-output/native-campaign-settings-current-optimization-*`.

Its aggregate model metrics are 14 goals, eight assists, thirteen saves, 23 tackles, 353 positional XP, zero yellow/red cards, zero added injury-days, 657.25 energy spent, 29 opponent shots and two opponent corners. These retain the competing objectives rather than presenting wins alone. The seed portfolio hits the known free-kick branch, so its worst/mean utilities remain unknown; no numerical improvement against a complete baseline is claimed. The adaptive candidate remains a research result for this executable and checkpoint cohort, not a new default. A subsequent shared-source correction adds the missing native `reset_turn_p0` boundary, affecting positional XP; the candidate must be revalidated on a build containing that correction before any current recommendation. Source/native whole-game parity and held-out generalization remain open.


## XP-boundary validation and held-out execution corrections

The native `reset_turn_p0` correction is present in the validation build. The recorded native opponent-turn regression checks selected actions, seeded rolls, every player's final position/energy, positional XP, `turn_p0` and complete primary/private RNG snapshots. The first full library run passes 900 tests (`test-output/native-xp-boundary-full-unit-tests.txt`). This is direct evidence for that captured turn, not whole-game parity.

`research/validate_adaptive_manager_candidate.py SAVE` freezes the previously selected adaptive Win/Rest 46/80/10 candidate before testing. Its manifest predeclares five new-seed checkpoints and five new opponents (first eligible catalog clubs in England, Germany, Spain, Italy and France), excluding training opponents. All three generators are explicitly initialized using the native old-MT recurrence, and balanced-roll history is reset for these synthetic initial checkpoints. These are controlled synthetic roll streams, not claims to know unobserved native game state. Each scenario compares Balanced/Tactical, Win/Tactical, Balanced/Rest and Win/Rest on the same initialized state. No held-out outcome selects or mutates the tested candidate. Null-lineup deployment is asserted byte-equivalent as serialized state. Every incomplete match and all five original candidate games are replayed and retained.

The first 60-match validation (`native-xp-boundary-candidate-*`, binary SHA-256 `70b8a38cf188db295fd0b938cb57ebab2fa14414884e9865bfedb1f701e5ae07`) completes 51 games. Seven stop in the known malformed free-kick branch. Two expose additional manual-selection predicates incorrectly imposed on native execution:

- Training case 2 / Win-Tactical stops on a friendly destination during inside break-in at decision 61. Native `action_evade2` swaps with friendly occupants, including the destination; manual allocation rejects that destination. `field_action.execute_action` calls allocation, gather and completion without branching on the allocation result.
- New English opponent / Win-Rest stops on control after corner setup at decision 69. `action_control_enable` hides manual control during a corner; native direct completion still applies the control patch, energy, availability and XP through the ordinary action pipeline.

Source chains are `test-output/native-heldout-{execution,input-dispatch}-source.txt`. Native replay now has an explicit control/break-in entry point. It bypasses the relevant manual context predicate for control and only the specific friendly-destination analysis rejection for break-in. Shared actor/possession/structural validation and manual restrictions remain. The friendly-destination exemption cannot bypass an unrelated scene error: its regression rejects invalid weather. Regression tests verify actual end-square swaps, possession, energy/clock/control patch, unchanged inputs, and retained manual rejections. Both original full requests now finish: the break-in game ends 0–1 after 73 decisions; the corner/control game ends 4–1 after 82 decisions (`native-selected-ball-action-fixed-summary.json`).

The full suite passes 903 tests after these corrections (`native-selected-ball-action-full-unit-tests.txt`). The repeated 60-match factorial validation completes 53 games, with all seven remaining failures explicitly in the known free-kick branch. Artifacts are `native-selected-ball-action-validation-{manifest,request,study,summary}.json`; exact incomplete reports are `-replay-{12,21,23,25,36,44,46}.json`, and all five candidate training replays are exact. Its executable is preserved as `test-output/simulate_match-native-ball-actions-a4affa79f749.exe` with full hash in the summary. The initial validation executable is preserved as `simulate_match-xp-boundary-70b8a38cf188.exe`.

| Cohort / policy | Complete portfolio | W–D–L (completed five-game portfolio only) | Worst utility | Mean utility |
| --- | --- | --- | ---: | ---: |
| Training / Win-Tactical | yes | 3–1–1 | -19.15 | 1869.65 |
| Training / Balanced-Rest | yes | 2–2–1 | -51.825 | 1587.855 |
| Training / frozen Win-Rest | yes | 3–2–0 | 986.475 | 2203.695 |
| New RNG seeds / Balanced-Rest | yes | 3–0–2 | -4991.175 | -559.10 |
| New opponents / Win-Tactical | yes | 3–0–2 | -54.25 | 1781.995 |
| New opponents / frozen Win-Rest | yes | 1–2–2 | -70.425 | 977.450 |

All other portfolios contain a free-kick failure and have null worst/mean ranking values. Their partial scores and counters are diagnostics, not completed-game performance. The candidate's training scores remain 5–1, 1–1, 2–2, 3–0 and 3–0 after the XP correction; its positional XP is now 352 rather than 353. Against new opponents it loses the utility comparison to Win-Tactical. Win-Rest earns 334 XP and spends 601.5 energy versus 399 XP / 549.25 energy for Win-Tactical; both add zero injury-days. Thus the old training winner is not promoted to a general default. New-seed transfer remains unverified because that portfolio stops in the known free-kick branch. Worst-case health matters: the completed Balanced-Rest new-seed portfolio incurs 293 injury-days despite winning three games.

### Native error dispatch evidence

Read-only IDA analysis of the native interpreter (`research/native-vm-member-op-dispatch.txt`, entry `0x1401a8440`) shows that member/index-getter and named-setter return values are ignored by opcode dispatch, which advances its program counter at `LABEL_251`. The loop separately checks execution flags and continuation state. This narrows the earlier uncertainty: a getter return value alone does not abort the interpreter. However, the error reporter invokes a scheduler handshake using `SetEvent`/`WaitForSingleObject` and an external virtual error callback. Evidence is `research/native-vm-error-{callback-evidence,continuation-audit}.json`. Callback effects, debugger behavior and malformed-placement animation continuation remain unverified. No guessed skip or null-player continuation is implemented.


Final shared-worktree verification passes all 905 library tests, including both observed-reply regressions and the two native-selection execution regressions (`test-output/native-selected-ball-action-final-full-unit-tests.txt`). The final focused guard checks also pass (`native-selected-ball-action-final-tests.txt`). A wrapper-only cleanup retains the common manual restriction helper in production and removes the introduced unused-function warning; it does not change execution semantics. The frozen 60-match reports retain their own binary hash rather than claiming source-build identity after additive adviser display changes.


## Conditional native fatal path for malformed free-kick commands

The free-kick audit now identifies the active native error callback through read-only runtime pointers. `research/read_native_error_callback.py` requires the exact audited game executable hash, opens only query/read process access, follows the build-guarded module group and engine pointers, and takes two matching snapshots. It verifies that the complete live code ranges for the error reporter, member getter, logger error callback and crash routine equal the audited file bytes. It invokes no callback, attaches no debugger, suspends no process and writes no game memory. Capture time, callback addresses, flags and code hashes are `test-output/native-error-callback-runtime.json`.

The observed group flags are `0x4000`. Its debug before-error method is `0x14018ec40` (no-op), and its after-error method is `0x140190f60`. The logger's error method is `0x1403760d0`, and the logger's abort-context pointer is non-null. With error flags 1, that method formats/logs the script error then calls `0x140338130` (`SystemCrash`). Decompilation and direct instruction inspection establish an intentional null write at `0x14033953b`: `mov [r14], r14d`, with r14 zero on that path. The handler first assembles a crash report and sets the crash flag. Source evidence is `research/native-vm-live-error-logger-decompilation.json`, `native-vm-live-debug-dispatch-decompilation.json`, `native-vm-fatal-null-store-instructions.json` and `native-vm-fatal-r14-dataflow.json`.

The malformed free-kick command's shape is independently rechecked in `test-output/native-free-kick-command-payload-source.txt`: ordinary capture/Roll-Up constructors create root p/p1/chance/bonus/item fields, and their action-definition parameters are nested under item. They do not provide the root `param` player member required by `select_logic_breach_action`. Final `set_action` retains the selected command list. Consequently, if that command is selected with the audited runtime configuration, the first missing-member read enters the fatal error path before the hypothetical null-player movement/animation continuation. This supersedes treating that hypothetical continuation as the next implementation task for this particular callback configuration. Whole-match AI command-selection parity, other runtime configurations and an actual triggered fault remain unverified. The fault was never invoked to obtain this evidence.

`simulation_failure::Failure` now distinguishes `malformed_native_free_kick_command` from generic `execution_error`. Match reports, common-RNG study trials, bounded-search outcomes and adversarial-refinement matchups carry optional `failure` metadata. Existing stop text is retained; completed and decision-limited reports omit the field. The malformed-command evidence explicitly says its fatal-path prediction is conditional and records `live_fault_invoked: false`. It includes required runtime conditions and the audited native binary hash (`src-tauri/data/native-script-faults.json`). An offline State does not implicitly claim to capture those runtime conditions.

Stopped rollouts retain the last successful simulation checkpoint and remain incomplete and ineligible for recommendations. The new diagnostics do not award a win/loss, change native AI selection, invent a skip/placement, or consume action RNG. This keeps source-predicted script faults distinct from unimplemented callbacks while preserving the completeness constraint. Other execution errors, human-side errors and a matching error string outside native free-kick setup cannot receive this classification.

The full library suite passes 908 tests at this build checkpoint (`test-output/native-script-fault-full-unit-tests.txt`). Two focused tests verify the conditional evidence and narrow classification. `research/validate_native_script_fault_reporting.py` replays all seven prior malformed-command cases, verifies duplicate study-result reuse retains failure metadata, ensures only a completed study candidate can win, checks failed bounded-search/adversarial candidates remain unselected, and verifies completed reports omit failure metadata. All checks pass (`native-script-fault-reporting-summary.json`); reports, study, search and refinement artifacts share that prefix. The exact executable is preserved as `test-output/simulate_match-native-script-faults-0e637dda1ccd.exe`. These diagnostic changes do not establish whole-game native parity or a general strategy improvement.


## Native league preparation checkpoint and optimization readiness

Campaign-aware preparation now accepts `match_context` with weather (`normal`, `rain`, `snow`, `hot`) and competition (`auto`, `amateur`, `third`, `second`, `first`, `premier`). Auto resolves the home club's saved domestic tier; this does not infer a scheduled fixture. Explicit competition selects a hypothetical hosting league when the save lacks that club's league table. Unsupported cup formats remain rejected. The historical low-level exhibition preparation remains separate.

The new context applies the native league profile XP gate (human profile only), campaign difficulty and formation flags, native weather before field initialization, medical staff/context and available nationality rules. It preserves supplied RNG checkpoints. Definitions and extraction provenance are in `src-tauri/data/simulation-context.json` and `research/extract_simulation_context.py`. The pre-association-fix library checkpoint passed 911 tests; save integration passed full-game/resume equality and weather/profile initialization checks (`test-output/native-league-context-save-tests.txt`). These checks do not establish whole-game native parity.

The active-profile weather corpus completed 30/32 matches (`test-output/native-league-context-onedrive-weather-corpus-summary.json`); two known malformed native free-kick commands remain incomplete and excluded from performance comparisons. The Steam corpus exposed older saves whose domestic league is stored under campaign.association.levels with indices into campaign.teams. The resolver now supports that exact saved membership layout. Foreign tiers absent from those older saves still require an explicit supported competition. No tier is guessed from club IDs, pool order or names. The opt-in regression compares every domestic club's resolved tier against the existing save league reader.

Optimization remains active, but comparisons must regenerate preparation states under the same context. Historical exhibition training states and new campaign-context held-out states must not be mixed. Broad optimization claims additionally require completing the remaining context audit (including source-derived home/away Motivation rates) and broader original-engine parity evidence. Earlier held-out results did not establish a universally better management policy.


Campaign league preparation also now uses the source-derived home/away Motivation rate via `sporting_anger::rate(true, competition, original_home)`: 100 home and 50 away for the five supported leagues. The old adapter's constant 50 was an away-rate assumption and remains only in the explicit historical exhibition API. The corrected build passes all 911 library tests and three save-context integration tests (`native-league-motivation-full-unit-tests.txt`, `native-league-motivation-save-tests.txt`), including exact full-match resume and every saved domestic club's tier across modern-format Steam campaigns. The frozen executable is `test-output/simulate_match-native-league-motivation.exe`.

The corrected weather corpus completes 54/56 fixtures from seven Steam saves (`native-league-motivation-steam-weather-corpus-summary.json`). Its hosting competition is explicitly Premier for all fixtures so older foreign clubs without saved tier tables can be tested without inventing membership. Each club pair shares its initial primary, campaign and private AI RNG checkpoints across four weather conditions. Two known malformed native free-kick commands remain incomplete. This corpus uses the installed current rules with imported older squads, and does not establish older-version engine parity.

The corrected 60-match policy factorial completes 53 matches (`native-league-motivation-candidate-summary.json`). All fifteen training/held-out states are freshly prepared under the same native league context, preserve all supplied RNG checkpoints and verify profile XP/Motivation rates. Incomplete matches have null summary scores and are excluded from W/D/L and completed metric totals. Full-group utility is available only when all five matches finish. Win/Rest wins four and draws one training match; Win/Tactical wins three and draws two. On new opponents Win/Tactical is three wins/two losses versus Win/Rest two wins/one draw/two losses. This is evidence against promoting one management policy from training results alone. Held-out seeds with native faults remain inconclusive.

`research/optimize_campaign_context.py` runs a fresh bounded best response on only those five training states, retains the multi-objective frontier and freezes the selected strategy before baseline comparison on the ten declared held-outs. It preserves the fixed native AI opponent and excludes incomplete candidates from selection. Requests, manifests, selected strategies and validation outputs are retained separately from historical experiments.

Nationality definition evidence is now narrower and explicit: the installed script archive contains an empty `nation_skill.table`, and two matching read-only observations of the running game's resolved transfer-config import57 also show an empty definition (`native-nationality-motivation-archive-inventory.json`, `native-nationality-definition-runtime.json`). `research/read_native_nationality_definition.py` guards the executable hash and never writes memory or invokes game code. The empty adapter definition matches that observed configuration; DLC/mod overrides in other configurations remain unverified.


The league-context bounded search is complete (`native-league-motivation-optimized-search.json`): 64 full-match attempts, 16 evaluated strategies, nine retained Pareto candidates. Its training-only winner uses Win/Tactical with a fixed lineup replacing campaign player 0 with player 16 on the goalkeeper tile. It completes all five training matches with four wins/one draw, worst utility 1006.7 and mean 2505.625, versus the adaptive Win/Tactical control's three wins/two draws, worst 986.425 and mean 2059.965. All five selected training reports reproduce the search scores and full metrics. Thirty frozen selected/baseline validation matches are retained in `native-league-motivation-optimized-validation-study.json`.

The winner is not promoted. `research/compare_campaign_search_control.py` reuses factorial Win/Tactical outcomes only after exact prepared-state/rules and binary-hash equality checks. `native-league-motivation-optimized-adaptive-win-control.json` separately records each full cohort and pairs only scenarios where both strategies complete. Across the four mutually completed new-opponent fixtures, adaptive Win/Tactical is two wins/two losses with utility sum 5960.175; the selected fixed lineup is one win/one draw/two losses with sum 3872.525. The fifth selected fixture stops at the known native command fault, so no full held-out opponent score is available. Only one new-seed fixture completes for both policies, which is inadequate generalization evidence. Partial scores and unmatched completed cohorts do not justify a strategy comparison.

The next structural optimization task is to represent scenario-relative pregame changes rather than freezing the first training opponent's entire lineup for every scenario. Current policy-only candidates keep opponent-aware preparation, but formation/reserve mutations use a fixed lineup. Evidence does not yet isolate this as the cause of poor generalization; targeted adaptive edits require their own legal-deployment, RNG preservation and held-out checks. Full objective completion and native whole-game parity remain unproven.

## Advisor optimization checkpoint: bounded native lookahead

The current product target is Touchline's advisor across squad and formation
preparation, match tactics, substitutions, set pieces and manager decisions.
Simulation supports that target. Postmatch campaign bookkeeping parity is not
a release gate requested by the user. The native opponent retains its own
selection, tactics and management; human candidates use cloned known RNG.

The original `native-reply-review` build feature enabled an offline experiment.
Two unrestricted candidate replies produced mixed results at approximately
twice the CPU cost. A revised goal veto allocates native replays using a cheap
exposure prior, tests an alternative only when the incumbent concedes, and
requires improved projected goal difference and weighted tactical utility.
Unknown projections retain the incumbent. Across six declared fixtures it
improves two scores and leaves four unchanged, with 25–55% added local CPU.
Neither held-out result improves, so this policy is not promoted.

Separate `native-map-cow` experiments share untouched hypothetical player data
and detach values on mutation. A revision skips identical backup writes while
preserving float bits. It passes 998 library tests and all-target/all-feature
compilation. Six normal-policy full-match reports remain byte-identical to
the frozen baseline, including all metrics and resulting RNG state. The
revised advisor comparison preserves all eight results and improves CPU in
all four preparation samples (19–58% locally). Full-match captured timings
include an outlier regression; baseline timings vary substantially. Sharing
is retained for the desktop build with these timing limits recorded. The
extra native goal-veto policy remains disabled. End Turn admission also now
uses the same read-only validation without a disposable full-match clone.

Source, limits, frozen binaries and timing/report evidence are indexed in
`research/experiments/native-reply-review/README.md`. Normal-policy and revised
sharing benchmarks use separate prefixes and preserve earlier results. These
experiments do not update the installed app, launch the preview, or touch the
live match or original save.

## Conditional native response advice

Native goal-veto review is now a per-human-policy option
(`native_reply_review`, false and omitted by default). The identically named
Cargo feature only exposes diagnostic counters. Native opponent policy
overrides and use with the diagnostic proxy opponent are rejected. An
explicitly opted-in optimizer can compare on/off descendants under one
binary. It retains the cheaper baseline when combined results tie.

Runtime checks reproduce twelve frozen full reports. Four new scenarios were
declared before preparation: three complete, with Widzew improving 1–1 to
1–0 and two new-seed results unchanged. Raków lacks required domestic-table
facts and remains unavailable, with no simulated score. This narrower result
does not establish a general strategy improvement.

Preparation advice retains its initial seven-match pool, then allocates at
most one further match to reviewing its selected plan when that plan
concedes. A clean sheet skips this work. The candidate changes only the
human tactical flag on the selected preparation. Completed combined utility
and the existing replay-count tie break select between plans; inferior or
incomplete reviews cannot replace the earlier recommendation.

Five development checks independently replay the product's final selected
plans: two utility improvements, one skipped clean-sheet review, one equal
review rejected, and one cleaner score rejected because its combined utility
is worse. Lineup and manager configuration remain identical to the original
selected plan. The synthetic managed Inspire case changes 3–3 to 2–1; it is
not an observed native manager fixture or a broad win-rate claim.

The final source passes 1,000 library tests and all-target/all-feature checks.
The saved-game API verifies cache reuse, manager quotes, immutable input save
and exact independent selected replay. Eleven browser cases include native
review advice and both tested layouts. Six default-policy full reports
remain byte-identical. Evidence and the unlaunched standalone preview are
bound in `test-output/native-review-advice-build-verification.json`.

## Preparation outcome priorities

Preparation previously used the requested priority for simulated move search
but always ranked finished plans with Balanced outcome weights. Requested
priority now also selects the final comparison weights. Tactical objectives
remain unchanged, so the existing move-level priority scales are not applied
twice. Both the initial search and the conditional native review use the same
outcome preferences. Match limits remain seven initial attempts plus at most
one follow-up.

The coefficients are preferences, not native rules or win probabilities:

| Priority | Changes from Balanced outcome weights |
| --- | --- |
| Balanced | All objective multipliers remain 1 |
| Positional XP | XP ×50, winning and goals ×0.25, opponent opportunities ×0.5 |
| Conserve energy | Energy ×12, winning and goals ×0.25, opponent opportunities ×0.5 |
| Win-focused | No separate XP, energy, card or career-injury reward/penalty; their effects on actual match play remain simulated |

The response reports `priority` and `scoring_objectives`. The interface shows
the requested goal and, when different, the recommended priority for live
moves. Old response fixtures without this metadata retain their prior labels.
Utilities from different priorities are not directly comparable.

On one actual saved Legia–Lech matchup, Balanced retains the previous 0–1,
89 XP, 109 energy spent and zero added injury days. Win-focused selects 1–1
with 108 added injury days; XP selects 146 XP in a 0–2 loss; energy selects
35 energy spent in a 0–5 loss. These are explicit trade-offs under selected
preferences, not uniform improvements in score or health. All four selected
plans independently replay, their cold/warm cached results match, and their
tactical objective multipliers remain one. Two additional Balanced advice
regressions retain identical plans and metrics.

The source passes 1,001 library tests and all-target/all-feature checks.
Fifteen saved-advisor browser cases cover actual priority results and a
requested-goal/live-priority mismatch; five existing live/away flows also
pass. Saved API checks preserve the original save and verify quotes, caching
and selected replay. The unlaunched preview and evidence are bound in
`test-output/preparation-priority-build-verification.json`.

## Cross-division preparation and native cup rules

An independent raw-save decoder and the read-only Rust inventory agree on all
2,066 catalog clubs: each belongs to one of 435 saved divisions in 87
countries, with matching club-country identity. No clubs are outside the
saved league tables. Raków is in Second Division (capacity 14), while Legia
and Widzew are in Premier (capacity 18). Evidence is retained in
`test-output/league-membership-verification.json`.

The native `init_team.apply_ai_motivation` league branch reads both point
totals from `matchInfo.leagueLevel.status.table`. Looking up the opponent's
points in a different division would change native behavior. Of 2,133,145
unordered catalog pairs, 16,361 share a saved league table; this measures
availability of shared standings, not successful simulation coverage.

`manager_motivation::cup_chances` now ports the native domestic, continental
and world cup probability branches, including knockout round, prior-leg
loss, halftime loss and group progress. Group tours normalize their native
prefix, reset prior-leg/Important bonuses, and use the final-group rule only
with one match left and the source score-gap threshold. Uncaptured group
progress errors explicitly; a verified lack of a matching group yields zero
chances. Existing seeded talk selection and human cost/effect modules remain
separate. All probabilities use native f32 arithmetic.

The independent oracle passes 1,142 probability cases and 976 seeded
selection/generator/input-preservation cases. The full core suite passes
1,003 tests and all-target/all-feature checks. Sources, hashes and limits are
bound in `test-output/cross-division-cup-progress.json`; readable/raw native
evidence is in `cross-division-cup-source-audit.txt` and
`native-cup-completion-source.txt` under `test-output`.

This does not enable cross-division cup games yet. Native `needPenalti` skips
groups and nonfinal legs; a deciding knockout leg calls `get_winner`, which
uses aggregate score and optional away goals before an unresolved tie needs
penalties. Cup fixture initialization, native nonleague formation preset,
manager boundary dispatch and deciding-leg shootout execution still require
integration. Existing league fixtures retain their rules. The latest product
preview remains the priority-advice build; the cup work is not packaged into
an enabled format, and neither the live game nor original save was accessed
or modified.

## Cup completion helpers and shootout audit

`cup_completion::winner` and `need_penalties` now port the native cup result
precedence, single/two-leg boundaries, aggregate/away goals, and normalization
of reversed current-team order. They are standalone helpers; cup fixtures
remain disabled until the match lifecycle dispatch is integrated.

The first implementation misread a branch around an empty `penalti` field.
Real saved cup rows exposed the mistake: an empty penalty member is ignored,
while a present but empty `score1` still means an unresolved second leg. Only
a nonempty penalty result overrides regular scores. The incorrect version
and its same-mistake synthetic oracle are explicitly archived as rejected
under `research/experiments/cup-completion-v1` and
`test-output/native-cup-completion-v1-rejected-verification.json`.

The corrected oracle passes 3,060 winner cases and 6,144 completion boundaries,
then checks 581 actual saved cup items across six cup tables. Of those items,
183 resolve a winner while their penalty member is empty. Raw branch offsets also confirm that missing and empty penalty checks share the same continuation (`test-output/cup-winner-branch-audit.json`). Input save and
fixture values remain unchanged. The full core suite passes 1,005 tests and
all-target/all-feature checks (`native-cup-completion-verification.json`,
`native-cup-completion-library-tests.txt` and
`native-cup-completion-all-target-check.txt` under `test-output`).

The shootout source audit identifies the primary-generator coin toss, private
AI target generator, primary-generator accuracy check after both selections,
equal-roster truncation, kicker rotation, early termination and sudden death.
It also shows restoration of regulation scores into the match state and a
separate `penalty_score`. Mode two suppresses ordinary goal/save credit but
still calls positional-XP logic. Gain gates, persistence and animation/model
RNG consumption must be preserved when executing the series; the audit does
not establish a training exploit or a full shootout replay yet. Sources are
retained in `cup-shootout-controller-source.txt`,
`cup-shootout-kick-source.txt`, `cup-shootout-progress-source.txt` and
`cup-shootout-start-raw.txt` under `test-output`.

## Shootout series controller

`shootout::Series` now ports the mode-two series lifecycle: primary-generator
coin toss, slot-zero precision override, descending stable taker order, equal
roster truncation, original goalkeeper references, alternating kicks, cyclic
kicker rotation, early termination and paired sudden death. It accepts resolved
goal/save/miss outcomes and preserves regulation scores separately. It does not
yet execute kicks, award XP or update penalty history; those remain the penalty
resolver's responsibility before cup-format integration.

`research/verify_shootout_controller.py` checks 5,880 scoring paths across both
coin outcomes and 242 long-series/roster combinations against an independent
scoreboard oracle, including all roster sizes 1–11 and four invalid requests.
Generator states/raw coin draws and every scheduled kick are compared. Raw
controller bytecode also confirms that early termination compares each side's
lead against the other side's remaining kicks, despite the readable dumper
giving both return values the same label. Proof is in
`test-output/shootout-controller-verification.json` and raw source in
`test-output/cup-shootout-update-raw.txt`. This is source-rule verification,
not observed full-match parity, and does not enable cup advice in the app.
The updated core passes all 1,008 library tests and the all-target/all-feature
compile check (`shootout-controller-library-tests.txt` and
`shootout-controller-all-target-check.txt` under `test-output`).

## Seeded shootout gameplay

`shootout_kick` now executes native mode-two accuracy, penalty history, separate
miss/save trace counters and positional-XP callbacks. `play` reuses the existing
perfect-roll penalty advisor for the human choice and native private-generator
selection for the opposing choice. `resolve_selected` accepts already-selected
cells without redrawing AI input. Both stage callbacks in copied state, so an
invalid history/XP capture cannot partially change caller-owned state or RNG.
No ordinary turn, restart, goal/save/rating award or energy use is synthesized.

`shootout_match::Runner` connects those kicks to the series controller. It
requires completed regulation and an explicit mapping from original native
setup-team objects to current physical sides; logical human role alone cannot
establish native coin-toss order after halftime or an away preparation. Reports
keep logical-club penalty scores/winners separate from regulation scores.
Budgets stop with `complete:false` and no winner, and the retained runner can
continue in process. Portable serialized cup checkpoint support is still needed
when this is wired into the ordinary match lifecycle.

`research/verify_shootout_gameplay.py` independently checks 108 complete
counterfactual series from three existing offline full-time cohorts, across
primary/private seeds, both setup mappings, both human roles and XP modes 0/1/2.
It compares every target, roll, XP grant, history/trace update, complete retained
state and generator. Its 666 resolved kicks include 324 goals, 288 saves and 54
misses. Another 36 prefixes remain incomplete at their one-kick budget, and 36
in-process split-budget runs equal uninterrupted runs. Four missing-context
requests are rejected. These are source-rule tests, not observed native cup
matches or evidence that the originating league fixtures needed shootouts.

The model/texture/head/animation/sound audit separates primary/private gameplay
randomness from model/noise and local appearance generators. Rendering generator
states are outside this gameplay projection. Source finalization also shows that
retained field class XP is saved after the series. Evidence is in
`test-output/shootout-gameplay-verification.json` and
`test-output/shootout-gameplay-source-audit.json`; both verifier scripts are in
`research`. All 1,012 library tests and all-target/all-feature checks pass.
Cup fixture, manager, checkpoint, result-scoring and advisor integration remain
unfinished; the installed app and latest priority-advice preview are unchanged.

## Explicit cup preparation and manager context

`MatchContext` now accepts the six native club cups (`prestige`, `national`,
`main_cup`, `extra_cup`, `third_cup`, `world_club`) only with an explicit `cup`
fixture. The source extractor includes each cup's native game type and five-kick
rule. `cup_fixture::Fixture` validates round, zero-based leg, leg count, optional
group progress and the required second-leg prior result. Prior/current scores
use logical club order; prior scores are normalized into native first-leg pair
order before aggregate/away-goal evaluation. The fresh virtual human club hosts
the current fixture and was away in its preceding leg. This does not infer a
scheduled fixture or enable national-team tournament formats.

Native opponent setup retains the season-tour energy/reset boundary while
selecting the nonleague defense preset from team powers, with the saved hard
configuration. It does not borrow standings from another division. The manager
context retains cup family/round/prior-leg/group facts instead of domestic table
facts. Kickoff/halftime selection uses the existing native RNG selector, including
Important persistence and Inspiration's later effect draws. Candidate rebuild
templates retain the same cup facts. Existing league states omit all new optional
cup fields when serialized.

An independent oracle verifies 42 preparations across all six cups and two
opponents, including 21 Legia–Rakow cross-division cases, plus 126 halftime talk
selections and 514 typed leg-result cases. Six inconsistent/missing-fact requests
are rejected. One complete league match and one eight-decision prefix compare
exactly with the previous frozen product engine. The original save hash remains
unchanged. All 1,015 library tests and all-target/all-feature checks pass.
Evidence: `test-output/cup-context-verification.json`,
`cup-context-legacy-verification.json`, `cup-context-library-tests.txt`, and
`cup-context-all-target-check.txt`.

Prepared states carry `cup_fixture::StateContext`, including the original
setup-team/logical-club mapping. This preparation-only milestone initially gated
cup execution. That historical gate is superseded by the integrated lifecycle
below; its original rejection is retained as earlier evidence.

## Integrated cup advisor preview

Cup matches now execute through regulation and, when required, a native seeded
shootout. `cup_match` keeps regular scores/statistics separate from aggregate
qualification and penalty scores. Group/first-leg draws finish without a coin
toss; an unresolved deciding leg stays incomplete until its series ends. Every
kick counts against the remaining simulation decision budget, including the
case where regulation used the last decision and the shootout must wait.

Portable checkpoints retain original setup identities, primary/private RNG
origins, participant order and a kick/XP ledger. Resume reconstructs only the
small series controller, verifies draw/callback identities and current generator
states, and never repeats regulation or XP/stat callbacks. The runner remains
in memory while a budget is executing. Missing native cup facts permit bounded
action replay but cannot yield a completed cup result; preparation advice asks
for explicit context instead of fabricating a knockout draw.

Search, adversarial comparison, experiment studies and preparation advice now
score a known qualifier as a win even if the current leg was drawn or lost.
Shootout XP is counted once per continuation and does not inflate regular goals,
assists or saves. Reporting-role changes preserve original fixture order for
aggregate/away-goal calculations. Managed virtual cups retain their original
human assignment; scheduled/live cup fixture capture remains unfinished.

The saved-match planner exposes all six club cups, single/first/second-leg/group
formats, stage, prior-leg scores, away goals and group facts. The result table
shows aggregate/penalty scores and advancement separately from match goals. Cup
controls retain their expanded setup state when rerendered; all fields use the
existing stale-save/result protections and read-only source contract.

Verification includes:

- A fresh Legia–Rakow virtual national-cup final: 62 regulation decisions, 0–0,
  then six shootout kicks and a 3–0 penalty win. Every one of its seven portable
  boundaries has exact final state/RNG and additive, nonduplicated XP.
- 108 independent source-oracle series and 108 serialized checkpoint resumes,
  both setup mappings, both human roles and XP modes 0/1/2. Corrupt draw/XP/club
  ledgers are rejected. Group/leg/away-goal boundaries and qualification-aware
  study utility are checked independently; two old league reports stay exact.
- Seven completed advisor comparisons, exact cache reuse, manual qualification
  utility and an independent selected-plan replay. The selected regulation win
  is 2–0 versus the baseline's 0–0/3–0 penalty win. It earns two more goals, two
  assists and three tackles and allows one fewer shot, at 31 extra energy and
  11 less positional XP. Neither plan adds cards or injury days. This is one
  explicit virtual matchup, not a broad performance or global optimality claim.
- All 1,020 library tests, all-target/all-feature checks, 20 saved-planner UI
  cases and five live UI cases. Screenshots were inspected; no live game or
  original save was changed.

The standalone build is `dist/Touchline-cup-advice-preview.exe`, compiled but
not launched or installed. Its binary/source bindings and evidence are in
`test-output/cup-lifecycle-build-verification.json`; reproducible lifecycle,
checkpoint and advisor verifiers are in `research/verify_cup_*.py`. The only
native cup game-type differences from league play are IDs, postmatch level-XP
rows and the five-kick rule (`cup-lifecycle-rule-differences.json`). Observed
native cup parity, live cup-context capture, some depleted-squad callbacks and
broader multi-opponent quality/CPU optimization remain open.

## Runtime synchronization cost reduction

The advisor's action replay now creates one staged native-runtime copy instead
of cloning before a second transactional clone. The public synchronization API
keeps its atomic commit behavior. A late invalid player role regression verifies
that both captured rosters, native players and the input scene remain unchanged
on failure. Tactical policy, native AI and the eight-match advice cap are unchanged.

All 1,021 library tests and all-target/all-feature checks pass. Exact-output
comparisons cover five completed default-policy fixtures and one Manchester
fixture that preserves the existing native free-kick command failure. Three
before/after advice comparisons remain exact apart from timing/cache metadata;
four selected plans independently replay exactly, including an additional
Manchester advice request. Foreign fixtures use explicit virtual cup facts and
the saved clubs Barcelona, Manchester and Anderlecht; they do not predict actual
scheduled-fixture startup rolls.

The first timing sweep overlapped unrelated compiler processes and is excluded
from CPU claims. Subsequent compiler-quiescent alternating pairs, including a
Lech follow-up, retain every accepted sample and the slower outlier. Across
14 completed-match pairs, aggregate process CPU is 49.078125 versus 46.59375
seconds, about a 5.06% reduction. Two incomplete Manchester pairs are reported
separately. This small local study establishes neither statistical significance
nor universal latency gains. Evidence: `runtime-staging-cost-summary.json`,
`runtime-staging-idle-benchmark.json`, `runtime-staging-lech-followup-benchmark.json`
and the rejected-timing/exact-output `runtime-staging-benchmark.json`, all under
`test-output/`. Reproduction scripts are `research/benchmark_runtime_staging.py`
and `research/benchmark_runtime_staging_idle.py`.

This change improves cost without changing decisions. On the new Barcelona
fixture, the existing advisor selects 0–2 versus a 0–3 baseline, gaining 17
positional XP and two tackles while allowing two fewer shots, at eight extra
energy and two fewer saves. Neither plan adds cards or injuries. Manchester's
selected legal alternative completes at 0–0/3–0 penalties but adds 61 injury
days; it is not a clean health outcome. Three bounded energy/preserve/rest
probes all lose 0–1 and fail to reduce injury days (one adds 109). None is
promoted. A next experiment is bounded injury/card-aware evaluation of native
replies on owned RNG copies, with full-outcome validation across opponents.
The opponent must continue making its own native decisions.

The standalone `dist/Touchline-runtime-update-preview.exe` is compiled, not
launched or installed. `test-output/runtime-staging-build-verification.json`
binds sources, frozen CLI/advisor binaries, tests, exact-output checks and CPU
evidence. Existing UI sources are unchanged from the cup preview. The original
save and live game remain untouched; the full advisor goal remains active.

## Experimental native injury/card response review

The separate `native-reply-risk` Cargo feature broadens an explicitly enabled
human native-response review to new own injuries/extended absences and red
cards. It projects at most two retained human plans through eight native
operations each, keeping all RNG updates in owned copies. Errors/limits keep
the incumbent. The ordinary desktop goal-review implementation and its four-
operation bound remain unchanged when this feature is absent.

Three experimental revisions establish that a longer horizon can detect an
injury hidden behind native free-kick placement, but that detection alone does
not ensure a useful human alternative. Six of seven development cases complete;
the final variant improves two combined utilities, worsens one and preserves
three. The incomplete original Manchester case supplies no quality claim; the
completed selected Manchester plan still adds 61 injury days. A victim-aware
alternative prior slightly improves Lech but does not fix Manchester.

On three predeclared unused validation scenarios, the broader review preserves
one outcome, improves one combined utility by avoiding 145 injury days at the
cost of a win becoming a draw, and worsens another by trading a win for a draw
to avoid one injury day. This rejects enabling it globally. Health review should
next be tested as an optional complete-match advisor candidate, with inferior,
incomplete or equal-costlier candidates rejected, rather than replacing every
selected tactical policy. No product search-budget change is retained here.

The experiment passes 1,023 all-feature tests and all-target compilation.
Fourteen feature-off reports match the prior engine exactly, including the old
goal-review policy. Twelve checkpoint splits reproduce final state, all RNG,
events and replay counts exactly, with additive metrics. Ten source-bound final
experimental reports reproduce both cohorts. Verification timings are excluded
from cost claims. The packaged runtime-update preview remains unchanged.
See `research/experiments/native-health-review/README.md` and
`test-output/native-health-review-verification.json` for versions, trade-offs,
source hashes and reproducible checks. The native opponent is unchanged, and
neither the live game nor original save was modified.

## International cup nationality-rule correction

Fresh virtual preparations now apply the native `init_team.legionary_limit`
competition gate: the five domestic league tiers plus Prestige and National
keep their country quota; Main Cup, Extra Cup, Third Cup and World Club bypass
it. `formation.test_legionary_limit` and `legionary_changes` use the same gate.
The extractor records `nationality_quota` from actual `match_type.leagueLevel`
membership and the two explicit domestic cup exceptions. It is distinct from
the shared tactic game-type fields. Prior virtual international preparations
incorrectly assigned domestic quotas to both clubs.

The corrected rules reach both prepared rosters and the pre-talk template used
to rebuild human squad/formation proposals. This removes an incorrect human
substitution restriction and prevents a spurious native-reserve generation
requirement when country reserves are insufficient. Ordinary league/domestic
cup behavior is unchanged. Stored checkpoints retain their explicit captured
rules; historical international virtual states with the old domestic quota
must be regenerated before further native-context optimization.

Verification covers 23 successful old/new preparations: five league tiers in
Belgium and six cup formats against three opponents. Eleven domestic setups
remain exactly equal; twelve international setups have disabled quotas in both
the match state and rebuild template. All sampled AI starting XIs and initial
generators happen to remain equal; this does not establish that nationality
rules never affect other squads. Three stored full reports remain exact as
checkpoint-compatibility evidence.

Fresh saved-planner advice for National Cup/Rakow, Main Cup/Barcelona and Main
Cup/Manchester passes identical-input cache checks and independent deployment/
full-match replay, including metrics and qualification. The first retains a
0–0/3–0 penalty win, Barcelona selects 0–2, and Manchester retains a 0–0/3–0
penalty win with 61 injury days. These establish consistency under corrected
rules, not general strategy improvement. Native-command failures leave only
four, eight and two completed plans respectively; excluded attempts remain
unknown. Domestic-cup advice also compares exactly with the previous engine.
The eight-match advice cap and native opponent policy are unchanged.

The independent read-only save audit checks 2,066 clubs across seven competition
contexts (14,462 rows) after source-style recovery. None requires general or
native-reserve generation at this backup boundary. This supersedes treating
junior generation as a demonstrated blocker for this particular saved roster
inventory; the callback itself remains unsupported for depleted future/input
squads. Availability counts do not prove formation or full-match completion.
An initial Albanian Premier sample has null standings table/results under both
engine versions and is explicitly retained as unsupported domestic context.
No league points, table or manager facts are invented for it. Initialized
Belgian Premier supplies the completed tier check; international virtual cup
preparation continues to use native team-power facts instead of a league table.

The extra health-review candidate was separately tested against actual full
preparation winners on the three prior unused domestic scenarios. It is worse
on Widzew and Pogon, and equal on Lech. Existing squad/formation selection
already avoids the large injury costs there; no extra health match or global
risk policy is added to Touchline.

All 1,024 all-feature library tests and all-target checks pass. The standalone
`dist/Touchline-cup-rules-preview.exe` is compiled but not launched or installed;
UI sources are unchanged from the verified cup UI. Source/binary bindings are
in `test-output/cup-quota-build-verification.json`. Reproduction scripts are
`research/verify_cup_quota_*.py`, `audit_saved_junior_requirements.py` and
`probe_health_preparation_candidates.py`. This work makes no CPU speed claim.
The live game and original save remain untouched; broader efficient advisor
optimization, uninitialized domestic facts and full input coverage remain open.

## Virtual openers and cups independent of domestic tables

The native continent model deliberately leaves minimal countries without a
played domestic table. Source `association.generateTable` initializes zero
counters, while `continent.resetLeagueSeason` bypasses minimal countries.
Saved-season mode continues to reject missing current standings. Touchline's
saved planner now offers **Simulation setup → League state → Virtual season
opener** for a separate, explicit first fixture with saved division membership
and no played league matches. This is not a reconstruction of that country's
current season or a simulation of campaign startup/promotion/scheduling.

The request adds `context.league: "season_start"` and requires `seeds.tour: 0`.
Both clubs must share the same saved division. Zero-counter standings preserve
native initial ordering, supply zero-point manager facts and use the existing
native first-tour opponent energy reset. Current saved players, availability
and coach capabilities are retained. The original table/results are never
changed. Opener state/response warnings identify the virtual context; duplicate
membership, invalid capacity, nonzero rounds, cup/opener combinations and
kickoff-only seed paths are rejected. The UI locks round zero for an opener,
restores the previous saved-season round on switching back or selecting a cup,
and clears stale results.

Cup preparation also no longer calls domestic `sortTable`. It reads the shared
calendar and the opponent's last-match date, then follows native team-power
defense presets and explicit cup stage/leg/group manager facts. Domestic points
remain unavailable (`None`); cup manager contexts and rebuild templates have
no league facts. This enables a minimal-country human club against arbitrary
other saved clubs without fabricating standings. Existing initialized league
and cup preparations remain exactly equal in three controls.

Final-source public saved-planner coverage contains 4,132 declared preparations:
one same-division human partner for each of 2,066 AI clubs, plus a cross-country
cup permutation covering every club as both human and AI. All pass across 127
populated divisions and 87 countries. Checks include eleven unique AI starters,
initial native AI state, native league-opener manager facts or absent cup league
facts, correct nationality gates and unchanged source-save hash. This is setup
coverage; it does not exhaust all possible pairwise complete games.

A formerly unsupported Tirana–Durres opener completes an eight-attempt advisor
comparison (seven complete) with exact cache reuse, independent selected replay
and unchanged rebuild facts. The selected 0–2 result retains zero injury days;
compared with baseline it gains 32 positional XP and allows three fewer shots,
at 33 extra energy and two fewer tackles. Brazil, Nigeria and Australia default
fixtures also complete with exact second-half checkpoint continuation and
additive metrics. Japan's default fixture hits the known malformed native
free-kick command; its incomplete 1–3 is not a scored quality result. Bounded
advice finds five complete alternatives in eight attempts and selects a
replay-verified 2–1 with 26 injury days. A fresh Albania–Brazil virtual cup
produces eight complete comparisons and a cache/replay-verified 1–2 selection
with no injury days. These are local bounded-search outcomes, not optimality
or general strategy-superiority proofs. The native opponent policy is unchanged.

The final compiled source reproduces five complete opener reports exactly;
the original opener state/advice also remains exact after splitting cup date
resolution from league facts. All 1,025 all-feature library tests, all-target
checks and 22 saved-planner UI cases pass. Setup and result screenshots were
inspected, including 1366/1050 layout checks. The preview is
`dist/Touchline-virtual-matches-preview.exe`, built but not launched/installed.
`test-output/virtual-match-build-verification.json` binds sources, binaries and
evidence; reproduction scripts are `research/verify_league_opener*.py` and
`research/verify_virtual_*.py`.

The eight-match advice cap remains intact. No CPU-speed improvement is claimed
from these verification runs. Scheduled fixture startup/paid live-boundary
facts, native junior generation for depleted inputs, some native-command fault
paths and broader efficient adversarial optimization remain open. The campaign
and original save are untouched; campaign-wide parity is not a prerequisite.

### Preparation review allocation

The next advisor preview keeps the same seven ordinary plans and maximum of
eight match attempts, allocating the optional native-response review using
one-goal result opportunity rather than always reviewing the incumbent. The
prior respects cup aggregate/away-goal rules and the requested priority. Only
actual completed match outcomes select advice; the native opponent and RNG are
unchanged. All earlier ordinary plans remain available.

Twenty-one paired balanced comparisons improve two selected combined utilities
and leave nineteen unchanged. Japan keeps its 2–1 win and avoids 26 injury days,
with eight more positional XP and one more save, at 48 more energy, two more
opponent shots, one fewer assist and one fewer tackle. The additional Argentina
seed changes 5–3 to 2–0 and gains 33 combined utility. This is corpus-specific
model selection, not global optimality or a CPU-speed result. Broader swap and
review priors were rejected after regressions; details and immutable evidence
are in `research/experiments/review-allocation/README.md`.

All 1,029 library tests and all-target checks pass. Four requested priorities
pass exact cold/warm cache checks and independent selected-plan replays on
Japan. The final build also reproduces balanced Argentina, cup and constructed
away advice and selected replays, and the immutable saved public API matches
the prepared input and balanced advice exactly. UI sources are unchanged from
the prior 22-case verification. The source-bound standalone preview is
`dist/Touchline-review-selection-preview.exe`, built but not launched or
installed; `test-output/review-selection-build-verification.json` records the
evidence. The live game and original save remain untouched. Broader strategy
quality and controlled CPU-cost validation remain active work.

### Cost follow-up and conditional health experiment

The frozen review-allocation preview has eight accepted local CPU pairs: its
aggregate CPU is 1.2% higher on four chosen fixtures, with substantial
fixture/run variation. Brazil reviews the same plan with identical work under
both versions; a separate identical-match A/B check is −0.3% with same-binary
A/A variation −2.3%. These samples do not establish a speed improvement or an
allocation-caused slowdown. Eight new predeclared virtual pairings/seeds all
complete with unchanged advice and exact independent selected replays for both
versions. Combined with the earlier model-selection corpus, there are two
improvements and 27 unchanged results, not 29 blind validation cases. Evidence:
`test-output/review-allocation-followup-verification.json`.

That new cohort exposed a 0–0 Canada–Mexico cup plan which wins 3–0 on penalties
but incurs 71 injury days. An opt-in backend health candidate retains the win,
avoids those days and spends 68 less energy, with 20 less positional XP and
three fewer ordinary saves. It gains two tackles and denies one shot and one
corner. Balanced utility rises 117.0→2968.8. This observed case is now
development evidence. The experimental API keeps every normal candidate and
can add one ninth full match when the selected weighted injury/red-card cost
is at least one result point. Only actual completed full-match utility selects
advice. Win priority skips this trial; mode-specific cache keys keep it separate
from ordinary advice. The existing eight-match product command is unchanged.

The new runtime health flag reproduces the frozen risk match exactly while the
rejected global risk feature stays off. Normal advice/full reports remain exact
in three other regression/gating cases. All 1,031 current-source library tests
and all-target checks pass. This is not yet enabled in Touchline: preparation
currently transfers the requested priority to live advice, and full tactical
policy continuity remains to be implemented. The live evaluator explicitly
rejects the new health flag. The last packaged preview remains the 1,029-test
review-selection build, uninstalled. See
`research/experiments/advisor-health-candidate/README.md` for the experiment.

Two same-binary CPU pairs per affected fixture measure about 5.10 extra seconds
for the Canadian health improvement (+17.2%) and 4.12 for the unchanged
Manchester trial (+39.5%). These are local development-case costs, not a speed
improvement or aggregate workload estimate. The gate selects two of the 29
historical balanced plans; other priorities were not scanned across that
corpus. `test-output/advisor-health-candidate-build-verification.json` binds
the experimental sources, harness binaries, checks and timing evidence.

### Follow the selected match policy in Touchline

Preparation results now offer **Use plan for live advice**. This transfers the actual
selected search limits, tactical objectives, native-response/health flags and
substitution policy into a dedicated next-decision endpoint. It calls the same
human decision functions as the full simulator, without the ordinary live
adviser's different search budget or later reranking. The requested match
objective stays separate from the chosen move priority: a Balanced plan can
use Positional XP moves. Ordinary advice remains available after stopping the
plan or choosing a manual priority.

The retained preparation checklist includes names, roles, bench changes and
talk instructions. Squares reorient to the current human side after a fresh
read, including halftime. The game still receives changes manually; this
feature does not apply formations, substitutions, talks or game actions.
Both club names/countries are checked before following a policy. A club change
or observed clock rollback stops the plan. Every recommendation uses fresh
captured match/campaign/private-AI RNG; no virtual rollout state is injected
into the live game. Incomplete opponent captures are rejected explicitly.

Ordinary penalty advice preserves the followed policy's selected cell and
shows its independently predicted current outcome. This matters even when a
different immediate-predictor aim also scores. A manager step before the kick
can be inspected on the match board. Shootouts retain the shared captured-RNG
predictor used by `shootout_kick`. Penalty refresh now updates private AI state,
verifies the capture again and retries a changed state once. It clears passive
end-turn history; the live cycle guard is based on observed followed decisions
and clock changes, not a claim to know arbitrary intervening manual history.

The GUI now requests the conditional health candidate. The underlying legacy
API still defaults to eight matches; the new GUI can spend one ninth trial
only when the selected weighted injury/red-card cost reaches one result point.
All earlier plans remain eligible. The public saved planner also accepts
explicit virtual cups at league round zero, matching the existing CLI native
preparation contract. Saved-season league requests still require positive
rounds, and virtual league openers still require zero; standings are not
invented to satisfy a cup request.

Final-source policy checks cover 122 human choices in four complete portable
games: the Canadian health plan, Japanese goal review, Brazilian Preserve plan
and constructed away case. Every next decision and replay count, exact-cache
reuse, complete final state/RNG, events and objective metrics match the full
simulator. Both halves, ordinary penalties, placements and immediate
substitutions occur in these traces. The browser cycle guard matches all 122
reference control choices. A separate legal minute-60 Rest boundary queues the
same native substitution as simulation. An aggressive synthetic Rest game
hits the known malformed native free-kick command and remains an unknown
reference, not a completed parity or quality result. These checks use portable
states; they are not new observations of the native game UI.

The standalone preview is `dist/Touchline-match-policy-preview.exe`, built but
not launched or installed. `test-output/match-policy-build-verification.json`
binds its source hashes, frozen binaries, 1,035 passing library tests,
all-target checks, saved/live preparation and current policy/penalty UI suites.
The older `tests/penalty-selection-flow.cjs` still uses removed entry selectors
and was not migrated; this is not a claim that every historical UI harness passes.
Original save and live game were untouched.

At four local policy checkpoints (health review, second half, ordinary penalty
and substitution), 12 uncached requests each have median backend times of
182, 139.5, 6 and 202 ms respectively; maximum 229 ms across these samples.
Forty warm requests per checkpoint retain exact advice, with medians below
the millisecond counter resolution. These measurements exclude capture and UI
and establish no universal latency or optimality bound. Evidence is retained
in `test-output/match-policy-latency-verification.json`. Preparation cost and
broader strategy quality remain separate optimization targets.

### Formation refinement from predicted injury events

An unpromoted development experiment now finds a Legia–Manchester plan that
retains 0–0/PK 3–0 while avoiding 61 injury days. A one-width move of the
opening receiver saves 46 energy, costs 6 positional XP and 3 tackles, and
adds one save; combined balanced utility improves by 2441. All 27 live-policy
decisions and the full report independently reproduce. Two other healthy
formations lose, so completed combined outcomes remain the acceptance rule.

A frozen supplier-lane proposal skips all extra matches in six new fixtures
whose selected plans are already healthy. That does not prove efficacy when
the rule triggers. Historical Canadian/Japanese sensitivity checks respectively
reject an illegal placement and find no applicable delivery. The median local
cost of the additional full-match evaluation is 2.6875 CPU seconds over three
alternating pairs, excluding deployment, trace extraction and UI. This is
additional computation, not a speed improvement. No product policy or preview
changed. See `research/experiments/health-placement/README.md` and
`test-output/health-placement-refinement-verification.json`.

### What the special cases teach the advisor

The goal is reusable decision rules, not club-specific exceptions. The source
rules use match state, predicted native replies, roster abilities, objective
weights and remaining search budget. A particular formation or pass is still
conditional on the current opponent and roll sequence. Exact replay validates
the calculation; it does not establish that a learned proposal is generally
useful or optimal.

| Reusable rule | Current evidence and limits |
| --- | --- |
| Select by completed combined match outcomes, retaining all earlier plans. | Used by preparation. Healthy formations can lose; the Manchester experiments retain both losing healthy alternatives. A good short projection alone cannot replace an incumbent. |
| Allocate additional defensive search to a possible result-changing goal. | The optional eighth trial uses one-goal opportunity. Earlier development comparisons improve two outcomes; eight subsequent diverse cases preserve advice. This is a computation prior, not a scoring guarantee. |
| Spend health-search effort only on material weighted injury/card cost. | Touchline's conditional ninth trial improves the Canadian cup development case. A failed or worse trial keeps the prior plan; healthy inputs and Win priority do not allocate that work. |
| Keep tactical and managerial policy consistent from preparation into live advice. | Use plan for live advice transfers the actual settings, substitution policy and objective weights. It rereads current RNG rather than reusing a virtual future after intervening actions. |
| Use the complete eligible squad and legal scenario-relative edits. | Formation setup, replacements and role changes resolve against each actual prepared roster. Legality and captured manager resources constrain proposals before match computation. |
| Prefer state sharing and exact reuse over reducing decision quality to save time. | Retained core changes reproduce full reports; rejected native-selection memoization remains archived after increasing CPU. Cache keys include the entire state, AI capture and policy. Local cost results are not universal speed guarantees. |
| Move an endangered receiver toward the supplying lane. | Experimental only. It improves one Manchester development plan. A later 24-sequence fixed-incumbent cohort contains four substantial injuries but zero applicable immediate-delivery events, so this rule has inadequate demonstrated coverage. |

The last result changes the next experiment: retain threat/possession history
across moves, swaps and intervening native actions, and use it to guide bounded
tactical alternatives. Another hard-coded direction or formation for the
failing club would not address that coverage problem. Candidate changes must
still be legal, face the unchanged native AI, and win a completed comparison
under the user's competing objectives before being selected. Fresh rule
validation must be declared after freezing each hypothesis; already-inspected
fixtures remain development evidence.

The first engine-level coverage test confirms that distinction. All 24 new
fixed-incumbent games finish, including four material injuries, but none
triggers the immediate-delivery formation proposal. Applying the existing
general native health review to the four injured incumbents avoids all 236
injury days and improves combined utility, with two losses becoming penalty
wins. Those four were selected post-hoc. The actual full advisor already
outperforms two of them; it misses one penalty win and one 2.9-utility gain.
This points to candidate-pool and response-review allocation work, not a
general endorsement of the formation rule. The isolated API, default/cache
checks and 1,038 all-feature tests are bound in
`test-output/health-placement-engine-build-verification.json`; Touchline's
normal policy and packaged preview remain unchanged.

### Reusing learned plans across matchups

An explicit offline portfolio now accepts up to four versioned, squad-bound
candidate hints and permits one additional legal, distinct full-match trial.
The existing advisor's candidates stay eligible. A fingerprint binds indexed
formation/player edits to their source squad; source RNG and opponent state
are not exported. Exact-state base-search summaries can be reused when only
the hint list changes. Normal advice and GUI eight/nine-match modes are unchanged.

All 1,041 tests and all-target checks pass. A frozen twelve-case prospective
cohort improves one result, retains eleven and regresses none. Eleven extra
attempts include one incomplete native-command case; a duplicate is skipped.
The transferred improvement changes a 1–2 loss to 0–0/PK 3–0 against a different
opponent, with more XP/tackles and fewer opponent shots at higher energy and
fewer ordinary goals/assists/saves. The known recovered gap and new transferred
winner match 33 and 27 live decisions respectively, including exact final
state, RNG, events and metrics.

Cold local CPU costs rise about 11–13% in two cases. A subsequent changed-hint
request on an identical match uses 4.11 CPU seconds after an already-paid
28.84-second base search; that reuse does not make the first query faster.
The feature remains explicit and unpromoted. Broader policy-only transfer,
opportunity-based computation allocation and Touchline archive integration
remain work. See `research/experiments/preparation-portfolio/README.md` and
`test-output/preparation-portfolio-build-verification.json`.

The v2 offline experiment adds player-free policy hints across squads and
optional `portfolio_allocation: "result_or_health"` (default `"always"`).
Portable hints cannot contain indexed squad/formation edits or paid talks;
historical hints keep strict squad binding. Both allocation modes reuse the
same exact-state base comparisons. The gate can skip an additional trial
after an existing maximum-result plan without material requested health cost;
this may miss secondary-objective gains and does not prove optimality.

All 1,044 library tests and all-target checks pass. Eight predeclared new
human squads show no improvement from one transferred response-aware XP
policy: seven extra candidates complete and one duplicate is skipped. The
gate adds zero matches and misses no observed gain. Every selected result
and metric replays exactly; the known recovered winner retains 33 exact
live decisions. This negative transfer result keeps automatic product reuse
disabled. The current preview, installed app and original save are unchanged.
See `test-output/portable-policy-build-verification.json` for source-bound
quality, compatibility and local incremental CPU evidence.

The health-priority correction restores the requested non-Win tactical
priority for a material-health trial whose incumbent uses Win moves. Win
valuation intentionally ignores health, so retaining that tactical priority
made the previous health flag ineffective. It keeps the original squad,
formation and managerial choices, the seven ordinary candidates and goal
review, and the same eight/nine-match caps. Complete combined utility still
selects advice; explicit Win requests and ordinary API advice are unchanged.

One known injured 1–0 winner becomes a healthy 0–0/shootout winner, avoiding
56 injury days and gaining 2223.7 combined utility. Eight predeclared fresh
paired cases retain all previous outputs exactly; there is no held-out gain
claim. All 1,045 library tests and all-target checks pass. The corrected plan
reproduces 26 live decisions and exact final state/RNG/events/metrics; the
desktop public saved API and eight final-feature selected replays also pass.
The source-bound `dist/Touchline-health-priority-preview.exe` is built but
not installed. See `research/experiments/health-priority/README.md` and
`test-output/health-priority-build-verification.json` for scope and CPU costs.

Strength-gap research now independently indexes all 2,066 saved league clubs
and records sixteen predeclared underdog cases using actual selected-XI native
power. The six two-unit-gap cases include one regulation and one shootout win;
the ten larger-gap cases produce no wins. These convenience counts establish
no upset rate, display-star mapping or impossibility limit. Elche's 54.1-level
selected XI beats 74.3 opposition through a CF header: its skill/depth-based
heading contest attacks goalkeeper Control/Out GK rather than the keeper's
much larger Defence statistic. A static CF-placement prior nevertheless fails
its full-match trials; coordinated delivery and defensive coverage matter.

An existing complementary policy diagnostically recovers another 0–1 loss
into a penalty win, with 24 exact live decisions. A new eight-case transfer
cohort adds no wins and one small utility gain, so automatic policy reuse
stays disabled. Generic 25/17-match follow-ups and kickoff-substitution
promotion do not recover further wins. Source hashes remain identical to the
1,045-test preview; no app behavior, save or live game changes in this research
turn. See `research/experiments/strength-gap/README.md` and
`test-output/strength-gap-work-verification.json`.

An offline `heading-support-review` experiment now checks at most three exact
support/cross routes using only unused ordinary replay budget. It recovers a
constructed two-operation goal that the old small policy misses, at 72 versus
70 ordinary replays. The fixture explicitly uses an altered three-action
allowance before a legal setup move; it is not a replayed native-game position.
Both subsequent public-policy operations and their cached results are exact.

All 1,048 library tests and all-target checks pass, with one ignored research
finder. Eight predeclared full-match comparisons show no utility or selected
trajectory change; 25 public decisions in one complete match also reproduce
state/RNG/events/metrics and replay counts. The active constructed query costs
about 5.3% more CPU in two alternating pairs, so the feature stays off by default
and the current preview is unchanged. A dedicated probe also verifies eleven
receiver metadata variants produce identical crossing physics and RNG, giving
a concrete deduplication target. See `research/experiments/heading-support/README.md`
and `test-output/heading-support-build-verification.json`.


The automatic-recipient cross experiment now verifies receiver tags preserve
full successors at 24 RNG offsets (display metadata excepted). All 1,050
library tests pass. Eight old selected trajectories remain exact; eight fresh
advisor comparisons give seven equal utilities and one −1.7 regression at
unchanged score. The local warm crossing query saves 26.46% CPU, while two
whole-match samples have mixed timing. `canonical-crosses` stays off;
legality-result reuse preserving the ordered candidate stream is the next
experiment. See `research/experiments/canonical-crosses/README.md` and
`test-output/canonical-cross-build-verification.json`. Native AI, published
preview, save and live game are unchanged.


Cross-legality reuse is enabled in the new source-bound
`dist/Touchline-cross-legality-preview.exe`. It retains every original
receiver-tagged candidate and its ordering. All 1,051 library tests and
all-target checks pass; sixteen complete match reports and eight full
advisor outputs are identical to controls, including replay work. Public
continuation and desktop saved API/cache checks pass. Local CPU timing is
near flat and mixed, so no latency gain is claimed. Candidate allocation
and cloning are the next efficiency target. The previous preview remains
available; nothing is installed or launched. See
`research/experiments/cross-legality/README.md` and
`test-output/cross-legality-build-verification.json`.


The offline shared-cross candidate experiment preserves sixteen full reports,
eight advisor outputs and all targeted public operations; 1,053 library tests
pass. The local warm-query timing is mixed and whole-match samples show
small reductions, so the feature remains off and the preview unchanged.
Two exact current-build diagnostic profiles put 62–75% of human-decision
wall time in replay and 7–8% in generation. Repeated movement normalization
and roster synchronization are the next efficiency targets. See
`research/experiments/shared-cross/README.md`,
`test-output/shared-cross-build-verification.json` and
`test-output/shared-cross-profile-verification.json`.


Retained runtime values now use copy-on-write in desktop defaults, preserving
native serialization, validation, synchronization, float calculations and
RNG. All 1,055 library tests pass; sixteen full match reports and eight
complete advisor outputs remain exact. Desktop saved advice/cache and all
26 public decisions in the known health-review game reproduce, with eight
selected-plan replays exact. Local alternating samples use about 14% less
CPU for a complete nine-match advice request, 17% less for the crossing
query and 20%/7.5% less for two whole-match cases; capture/UI are excluded.
The new source-bound preview is `dist/Touchline-runtime-values-preview.exe`.
The prior preview remains available and nothing is installed or launched.
See `research/experiments/runtime-cow/README.md` and
`test-output/runtime-cow-delivery-build-verification.json`. Search-changing
experiments remain disabled; native AI and all requested objectives remain
unchanged. Goal work continues with strategy refinement and match coverage.


Full-state continuations now accept a validated `simulation::FirstDecision`
(or CLI `run` request `first_decision`) for an ordinary human play, restart
placement or substitution. Later policy/native AI choices remain configured
normally; cup/manager facts, side mapping and all RNGs are retained. All
1,062 library tests pass and sixteen normal full reports stay exact. A
controlled minute-88 fork reproduces the known XP/tackle/energy tradeoff,
while native free-kick faults remain unknown. Before automatic endgame
ranking, audit non-acting-side XP in full-match aggregation: native shot
mechanics award defender XP beyond the acting Step scalar. See
`research/experiments/first-decision/README.md` and
`test-output/first-decision-build-verification.json`. Current preview is
unchanged and goal work remains active.

Full-match positional XP accounting is now corrected: accumulate both physical
sides after every completed ordinary operation, then map to logical clubs before
halftime changes sides. This includes goalkeeper/defender XP during native AI
actions and preserves the separate once-only shootout ledger. In the minute-88
fork both branches earn 44 XP; the cross leads by 2.2 Balanced utility, and the
earlier XP-heavy preference for dribbling disappears. Earlier tables retain
historical XP totals and should not be compared directly with corrected builds.

All 1,063 library tests pass (one research scan ignored), and all-target checks
pass. Sixteen fixed-policy matches retain exact state/RNG/events and every
metric except positional XP. Nine fresh advice requests replay their selected
score, metrics and utility; all eight Balanced recommendations retain their
strategies. Desktop saved-game preparation/cache and a 26-decision live-policy
continuation also pass. The new source-bound preview is
`dist/Touchline-defensive-xp-preview.exe`; the previous preview is retained.
See `research/experiments/passive-xp/README.md` and
`test-output/passive-xp-build-verification.json`. No app was installed or
launched, and the immutable save and native AI policy remain unchanged.

The XP-priority request also exposes a candidate-neighborhood gap: an
already-tested Balanced plan has higher corrected XP-weighted utility than
the cold XP search winner. Accurate metrics alone do not establish an optimal
recommendation. Next retain exactly matched completed candidates across
objective priorities and rescore them without repeating full matches.
An explicit squad-bound portfolio already recovers that plan with one extra
match: 145 to 188 XP and +229.9 XP-weighted utility, with an exact selected
replay. Automatic cross-priority reuse remains disabled. See
`test-output/passive-xp-warm-start-verification.json`.

Automatic exact-state candidate retention is now enabled in Touchline.
Changing priorities preserves the fresh search's candidates and rescales
completed retained outcomes using the requested weights. It does not change
their tactical policies or rerun those retained plans. State keys include
all squads, geometry, RNG, AI, manager and cup facts; incomplete outcomes
remain unknown. Storage is bounded and process-local. Completed base
searches are reusable, and stale final advice is reranked after the
portfolio grows. Optional `reused_candidates` and `reused_base_matches`
fields report reuse; zero values are omitted from cold responses.

All 1,068 library tests and all-target checks pass. Eight cold Balanced
outputs remain exact; twelve selected continuations across those cases
and four priority switches replay. Two saved-game continuations also
replay. The XP switch retains the 188-XP plan with eight new trials, avoiding
the explicit portfolio's ninth match. Returning to Balanced uses no new
full matches and improves the saved case's weighted utility by 5.8; its
30-decision live continuation reproduces state/RNG/events/metrics. The
source-bound preview is `dist/Touchline-priority-reuse-preview.exe`.
See `research/experiments/priority-reuse/README.md` and
`test-output/priority-reuse-build-verification.json`. Further work includes
avoiding repeated individual candidate evaluations during a new priority
search and improving cold candidate coverage. The goal remains active.

Preparation advice now also reuses individual completed match evaluations.
The key combines the existing deployed-State digest, effective simulation
Rules and requested injury-evidence mode. State/rules validation runs before
lookup; actual human tactics and all RNG, AI, manager and cup facts remain
keyed. Unused native opponent policy/objective fields are neutralized only
for the key. Original rules still drive the native simulation on a miss.
The bounded 128-entry process cache is enabled only during preparation advice;
failed, incomplete and nonfinite outcomes are excluded. Raw metrics are
rescored, and original replay costs remain intact for selection tie-breaks.

All 1,073 library tests and all-target checks pass. Twelve matched advice
choices preserve their strategies, metrics, cup results, lineups and manager
plans. Fourteen selected full matches replay, and the saved plan reproduces
all 30 human decisions through the independent live driver. A full priority
history drops from 32 to 23 actual match simulations. Two alternating local
Balanced-to-XP CPU pairs use 21.5% less CPU (mean 46.9 to 36.8 seconds), with
compiler checks and identical choices. This is a matched local workload,
not a universal latency claim. The known native free-kick fault stays unknown.

The UI now uses explicit `excluded_candidates` rather than subtracting
completed comparisons from actual simulation attempts, so reuse cannot hide
unfinished candidates. Legacy responses retain a fallback. Optional
`reused_match_evaluations` records avoided full simulations. The source-bound
preview is `dist/Touchline-evaluation-reuse-preview.exe`; its predecessor is
retained. See `research/experiments/evaluation-reuse/README.md` and
`test-output/evaluation-reuse-build-verification.json`. Next test bounded
combinations of promising squad edits and tactical policies, using the saved
computation while retaining the original complete-match candidates.

A bounded forward-specialist trial now improves cold-start preparation.
Generic component combinations were rejected after a sixteen-pair study:
the best isolated parts combined poorly, and the revised generic role-order
rule improved only its known design case. The implemented cue instead uses
native deployment and `crossing::head_level` to detect a forward replacement
that opens a heading option at kickoff. It tests that replacement with
Balanced moves while preserving the original objectives, talks and manager.
The cue does not predict the goal mechanism; the fresh winning goal is a
power shot. Every original candidate remains eligible, and incomplete native
outcomes remain unknown. Applicable requests spend at most one additional
full match; Balanced already tests the original replacement and adds none.

The design XP plan rises from 145 to 188 XP (+229.9 requested utility).
In a frozen fresh sequence, cold XP advice changes from a simulated 0–3
loss to a 1–0 win (+486.4 utility), despite earning less XP. Two worse fresh
trials and one unsupported native callback keep the prior recommendations.
The same winning plan improves Win and Energy requests under their own
weights. These results cover one human club and three opponents, not a
population success rate. Original failed rules and harness repairs are
preserved separately from the promoted cue.

The specialist trial is included in cached base-search metadata, so even an
incomplete trial is not repeated on a cached priority return. Full-match
failures disqualify evaluations independently of terminal-clock flags.
All 1,079 library tests and all-target checks pass. Eight Balanced outputs
stay exact; nine selected full-match continuations replay. The winning
plan reproduces all 32 human decisions through live-policy advice, including
final state/RNG/events/metrics. The source-bound preview is
`dist/Touchline-specialist-trial-preview.exe`. See
`research/experiments/squad-policy-combinations/README.md` and
`test-output/specialist-build-verification.json`. The next coverage gaps
include other reserves, learned-class/formation changes and native-response
policies; the overall optimization goal remains active.


## Execution-readiness allocation cost

The readiness guard now checks retained ability-refresh fields by reference,
without cloning the complete match context or building disposable ability
objects. Differential tests preserve the original errors and first usable
source for duplicate identities. Three complete Follow contexts, each repeated
in three alternating before/after pairs, retain identical full report bytes
and private final-state digests. Aggregate local process CPU time falls from
28.3125 to 27.9375 seconds (1.3245%); one of the nine individual pairs regresses.
This is a small local cost reduction, not an advice-quality or population-speed
claim. It leaves search budgets, candidate ordering and game mechanics unchanged.
See [borrowed-readiness-v1-report](../research/borrowed-readiness-v1-report.md).


## Counter shortlist diversity and inspection reuse

The fixed family/participants diversity shortlist is not promoted. Across 18
additional RNG contexts, seven differing shortlists run 28 declared Follow plans;
27 complete and independently reproduce private retained continuation. Two
comparisons improve and five tie. Reusing five available earlier comparisons
exposes two regressions, including losing a cup-winning plan. Family labels and
participant names do not establish equivalent coverage at different squares.
See [counter-diversity-v1-report](../research/counter-diversity-v1-report.md).

Static counter inspection now resolves baseline human field identities and
effective Defence once per call. All 36 ordinary/skill report comparisons remain
byte-identical, including private initial digests and proposal order. All 1,306
library tests pass. Eighteen alternating timing pairs reduce aggregate local
process CPU from 65.453125 to 65.171875 seconds (about 0.43%), with nine pairs
regressing. This is a small variable local result, not a demonstrated general
advisor latency benefit. Search budgets and tactical ranking stay unchanged.
See [counter-index-v1-report](../research/counter-index-v1-report.md).


## Explain native opening possession

Selected-plan matchup metadata now includes optional kickoff_possession with
club ownership, campaign identity, name and class. The UI shows it above the
formation pitch, including a changed comparison carrier. The native team.ball
slot is authoritative; ambiguous, absent or late possession is omitted. Nominal
scene.ball can be stale and is not used to name the carrier.

This follows a source-bound audit of 61 prior deployments, one independent
same-lineup full-match control and immediate delivery probes. All starting
cohorts, opponents and entry RNGs remain fixed in the checked alternatives.
Fukuda-to-Szymanski ownership explains a newly legal two-tile lofted delivery,
but three setups sharing that opening have different full outcomes. Tactical
ranking and search budgets are unchanged. All 1,307 library tests and focused
renderer/legacy checks pass; the new display was visually inspected. See
[kickoff-possession-v1-report](../research/kickoff-possession-v1-report.md).

## Compare immediate-change policies after full Follow scoring

`Options.immediate_changes` defaults to `continuation`; explicit `setup_value`
retains the earlier shallow-prefix ranking. Exported candidates selecting it
require schema 7. Both share legal candidates and local forecast limits, with
the native opponent unchanged. Private disagreement evidence propagates through
nested review tails, warm advice caches and retained Follow prefixes.

The product compares at most three relevant policy alternatives after its
existing full Follow refinements. It covers distinct rest schedules, retains
all completed incumbents, and uses only unused units within the existing
15/30-attempt limits. It reports the prior incumbent, attempts, trials and
deferrals; failed native continuations remain unknown. Ordinary preparation no
longer runs the comparison separately. Two product contexts pass all three
modes, cached return, independent replay and kickoff-binding checks. Four
declared-parent checks improve one weighted result and preserve three, within
thirty attempts; this does not establish population-wide or globally optimal
advice. See [follow-manager-v1-report](../research/follow-manager-v1-report.md)
and the [test preview notes](../dist/Touchline-follow-manager-preview-notes.md).
