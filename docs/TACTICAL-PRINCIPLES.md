# Tactical reasoning used by the match advisor

The advisor should propose a small number of opponent-specific plans, then use complete native-AI continuations to check them under the chosen objectives. The principles below guide those hypotheses. They do not establish a global optimum or replace match validation.

## Treat manager choices as ordered match inputs

A talk changes more than a tactical label. Human payment and the native AI's
selection occur before the action seed; player loading and motivation effects
follow later. Relax and Important must already be selected when affected
players are loaded. Preserve the paid account and AI choice into halftime,
including Important's carryover, instead of selecting or charging again during
field reconstruction. Alternative plans need a pristine preparation input;
reusing an already boosted field would bias energy and attribute comparisons.

The explicit initialized-manager path separates those phases and keeps a
pristine preparation template. Formation and human-talk candidates reuse the
fixed native AI selection, quote payment from the unpaid account and reload
players before applying effects. Repeating a candidate must reproduce its
state, and declining a previously tried talk must return to the clean baseline.
Those counterfactuals hold the supplied field-entry streams fixed; they do not
certify the callbacks or timing of a different sequence of game UI inputs.

Treat goalkeeper Motivation as a defensive skill counter, rather than only an
attribute boost. The current native gate can suppress an opponent's Rainbow
Feint or Cannon Shot before a rolled duel occurs. Inspect the actual gate:
Weakness and natural skill counters have their own branches, and an opposing
finisher still needs possession, access and enough actions to reach goal.
Ordinary shooting remains a separate threat. A temporary kickoff modifier is
not a promise about a later attack or a complete-match result.

A static scout over 18 retained contexts, with explicitly synthetic unlocked
rank-three manager abilities, finds current finishing gates closed by both Yell
and Important. All three entry streams are held fixed across those comparisons.
Important has no upfront squad-energy drain but consumes its season-limited
use; Yell spends squad energy, including eligible reserves. These facts motivate
comparisons rather than a universal talk preference. The advisor now explains
the selected state's audited effects and named goalkeeper skill blocks, reusing
its existing finishing assessment. It adds no full-match candidates or forecasts
and removes a duplicate managed deployment during report construction.

Include kickoff energy spending when comparing preparations. Yell drains the
healthy campaign squad, including reserves, before the rollout's initial field
state. A field-to-field continuation delta therefore omits that debit. Ordinary,
Follow and adversarial preparation evaluators add the audited kickoff debit
once, mapping physical teams back to logical clubs before scoring and caching.
Keep generic live/continuation deltas unchanged, and do not add halftime Yell
again: it is already inside those deltas. Sum the native per-player losses in
double precision so the derived squad total does not acquire an extra float32
rounding step. This changes accounting and plan ranking, not gameplay or RNG.

The regression omitted 168 energy in a synthetic unlocked-manager fixture.
Completed retained real-save preparations with an explicitly unlocked Yell
account also expose the error: a 126-energy debit changes reported preparation
energy from 107 to 233 at home and from 75 to 201 away. Ordinary and Follow
evaluation complete; all other tracked metrics remain exact, and warm Follow
reuse does not add the debit a second time. These are accounting checks, not
native paid-talk timing observations or evidence of a stronger winning policy.

## Defend connections, rather than formation labels

A dangerous combination needs a provider, a receiver, useful squares and enough actions to execute it. Compare those dependencies with the actual opposing lineup. Adding a defender helps when that player closes a relevant delivery lane, receiver or finishing route; the defender count alone does not answer the threat.

Match counters to the action. Aerial coverage and goalkeeper Playing Out matter to crossing/header hypotheses; Strong Goalkeeper counters Cannon Shot, and Reaction counters Rainbow Feint. An ordinary-shot screen does not establish protection against those other actions. Native talent and RNG-mode rules belong in the action's actual contest, not in a sum of team stars or invented probability bonuses.

The existing `formation_matchup`, `formation_counterplay` and `formation_participants` modules provide native combination and participant evidence. A recognized route is a hypothesis about an opportunity, not a promise that the AI or human policy will execute that route.

Compare multiple shot screens at the same interception square with a one-to-one
assignment of roll-support bounds. Process required lower bounds in descending
order, then consume the available defender with the least sufficient upper
bound. Pairing by the lowest available lower bound can incorrectly reject a
valid assignment: requirements [5,6] and [4,9] can be covered by [6,6] and [5,9].
Every defender is consumed once; defenders at another square cannot fill the
requirement. The corrected quadratic matcher agrees with exhaustive assignment
on 81,796 bounded interval multisets. Eighteen retained real-save ordinary and
tactical shortlists remain exactly unchanged, including inspection counts and
private kickoff digests. This repairs the static filter without establishing
better match outcomes, a runtime speedup, or an exact future contest result.

## Preserve useful duties, with room for profitable sacrifices

Consider delivery, ordinary finishing, direct finishing skills, defensive coverage, specialist zones and restart taking together. A strong player may be redundant in one duty and unique in another. Historical goals and assists describe what happened in one trajectory; zero credits do not establish low value in a different formation.

Current-square shooting margins are also insufficient. The Hamburg study favours the wrong player if it protects either the credited scorer or the better kickoff margin. The retained forward later scores after free-kick placement and after ordinary delivery. Conversely, protecting all passing links would reject some useful formation changes. Use duty preservation as a proposal prior, not a veto.

The experimental finishing-depth prior measures leave-one-out changes to the team's remaining shooting support, using the native shot kernel at equal distances in open play and at restarts. It holds current energy, attributes and classes fixed. It does not project possession, future class bonuses, blockers or a legal path to goal. Incoming players may replace the lost duty after deployment. Complete comparisons must arbitrate those limitations.

Count incoming and repositioned players before judging which duties a change loses. In the Barcelona diagnosis, deleting Haraculamo alone disconnects Drudi in the static pass graph, but the incoming participants restore Drudi's connection in the deployed alternative. In Marseille, all four compared deployed setups have no uncontested goalkeeper-to-finisher path at the initial snapshot, yet the complete matches contain goals. Connectivity can suggest a missing midfield bridge; it cannot establish that a team will never progress or justify vetoing the formation.

Diagnose the actual route before calling a formation change a repair. Marseille's original parent already has a three-pass path with one contested transition through a different midfielder. Advancing its DM to either tested legal midfield cell does not reduce that bottleneck. The completed alternative loses 0–2 and scores below the original parent and the existing 3–3 cup recommendation; the other legal alternative stops at an unscored native free-kick fault. A visually large gap, a restored specialist zone and an extra midfielder do not establish a better buildup. A path that is possible through contests and a path that is uncontested also answer different questions.

When an uncontested path uses four or more passes, a more specific hypothesis is to relocate one intermediate player so a three-edge segment becomes two edges. Intersect the actual pass-range constraints first, then check legal startup, native pass contests, specialist zones, opposing openings and other lost connections. The shortcut still needs complete-match validation: fewer static passes neither grants possession nor guarantees that defenders stay fixed long enough to execute them.

The first shortcut study checks six proposals across Barcelona and two Rome contexts. One Rome away alternative changes 4–3–3 to 3–4–3 and wins 3–2 against an available completed 1–2 control. It also adds seven injury days and spends 38 more energy. Four proposals score below their available controls, and one remains unscored after a native fault. Barcelona's first shortcut loses Saldana's specialist zone and produces fewer shots despite its shorter static path. The Rome contexts use different streams as well as different orientations; they do not isolate a home/away effect. The positive result needs comparison with the actual product recommendation under a matched computation budget before integration.

The winning Rome trajectory does not prove that the proposed goalkeeper-to-finisher shortcut caused its goals. Ercolessi supplies the first two goals; Romulo later wins a tackle, completes a Nutmeg, retains a power-shot rebound and scores with precision. Inspect actual delivery, possession and continuations before assigning a scoring mechanism to a formation label. A stopped power shot can leave a useful follow-up opportunity, but the next action must use the resulting board, energy, remaining points and RNG rather than assuming every rebound is favourable.

The subsequent actual-product baseline changes the comparison: Rome away already reaches 1–1 and wins the shootout 3–0 without injuries. Its combined utility is 3002.6, above the wider-policy shortcut's 2743.1. The original positive result therefore does not establish an advisor improvement. Keep the healthier product plan as the incumbent, and test any shortcut under the product's selected policy and computation limit before adoption. Both completed outcomes win the cup; their displayed regulation scores alone hide that fact.

That matched residual test preserves the complete existing Broad/coordinated prefix and stays within the same thirty-unit cap in all three contexts. Four new proposals yield one completed result below the incumbent and three unscored native faults; none improves advice. The extra work is seven attempt units, 5,598 decision forecasts and 81 bound forecasts. Keep the current shortcut suffix out of product routing. This rejects this bounded prototype on the declared development cases, not every possible delivery-based formation strategy.

Persistent Feint/Cannon coverage against the actual keeper is another useful distinction, but a useful distinction need not justify another product calculation. The counter-duty scout includes mandatory incoming participants and ignores temporary Motivation/Weakness for preservation. It produces exactly the existing ordinary finishing-depth proposal in all ten declared cases. Retain that negative result; do not claim improved selection or add work to the advisor without a discriminating hypothesis.

## Choose shots at the actual opportunity

Precision and power can have the same attacking potential while facing different defensive factors. Power's lower base energy cost competes with stronger blocking and rebound consequences. At the checked Hamburg free kick both actions score on the same contest, with power spending less energy. In later open play precision scores and power is blocked. Neither action is universally preferred.

A wall uses a collective contest; an empty individual blocker list at the wall is not zero defence. Restart placement can also change the taker and distance. Starting formation geometry cannot substitute for evaluating the actual restart setup.

Direct skills have an attempt budget separate from the rolled contest. The native kernel subtracts the matching counter level and any already-used linked attempts from the attacker's skill level. Current Weakness or Motivation then overrides that gate. In the checked Barcelona setup, Motivation initially stops Losada's level-three Rainbow Feint despite zero goalkeeper Reaction. The later winning feint loses its first two contests and wins the third. Preserve the distinction between a persistent skill/counter combination and its transient current gate; neither starting Motivation nor raw talent totals establish the finisher's value for the rest of the match.

Roll support bounds are not the next RNG result. Balanced history and intervening actions constrain the actual rolls. Even equal immediate score and RNG leave different future states when energy, XP or other statistics differ. Do not prune a continuation solely on that local equivalence.

## Validate the whole plan and its opportunity cost

Compare with the best completed advice already available, not only with an intermediate parent. A formation can improve on a weak parent while remaining worse than the original full Broad search. Moving players also changes the AI's later choices and the RNG trajectory, so outcome differences are not isolated causal effects of one player.

Keep goals, assists, saves, tackles, positional XP, energy, cards, injuries and opponent opportunities in the comparison. Weighted improvement can spend more energy, lose XP or concede a save. Show those tradeoffs explicitly. A cup qualification result should remain separate from the displayed match score.

An unknown continuation has no completed utility. Unsupported native callbacks and audited native faults cannot become synthetic goals, zero risk or an invented continuation. The non-human opponent continues using the native AI and managerial behavior.

## Preserve assist lineage according to the native action

The displayed dribble choice covers different native actions. Moving with the
ball into an empty square uses `action_move_ball`, which can retain the earlier
passer for a later finish. Dribbling into an occupied square uses `action_evade`,
which does not restore that stored assist chain, whether the duel succeeds or
fails. A goal in the same action can still use the locally retained passer;
clearing the stored chain does not establish that such a goal has no assist.
Evaluate the actual route and action rather than rewarding every displayed
dribble as though it preserved a future assist. The fresh native failed-evade
opening exposed and corrected this distinction in the shared movement kernel.

## Spend computation on discriminating hypotheses

Use native rules to construct bounded placements and shortlist meaningful changes. The current coordinated attacking generator inspects at most sixteen deployments per call and retains at most two proposals; product reviews request one. Static pass connectivity and shooting envelopes can prioritize candidates, but do not prove sequential execution.

Retain a useful defensive-response budget before inserting an attacking experiment. An alternative tested after all existing comparisons can use genuinely unused units without displacing those comparisons, although it still costs computation. The residual finishing experiment tests that arrangement within the same thirty-unit coordinated cap.

Reuse exact same-context preparations through the bounded caller-owned cache. Private state omitted from public JSON, both RNG streams, policy/rules and scoring weights must remain correctly bound. Cache hits reduce repeated work; they do not prove better tactics or native-game parity. Record actual new forecasts and bound inspections separately from historical costs and earlier preparation stages.

## Evidence and remaining limits

Manager decisions require current profile inputs. Planning capture version one
reads ability ranks, prior Important-talk use and selected team motivation in
addition to fame. Its in-memory overlay treats an observed missing field as
absent, clearing stale values from the loaded save; legacy version zero did not
observe these fields and preserves them. Explicit native null remains distinct
from an absent field. Changes to these inputs invalidate the planning capture;
idle global-RNG drift remains ignored only for virtual comparisons.

The separate read-only owner-input reader can inspect those facts during a
match. It does not certify a preparation or halftime boundary.

Observed planning preserves a purchased human kickoff talk. The native dialog
pays immediately and records Important use before field initialization, so the
planner adopts the captured choice and current balance without another payment,
refund or Important-use increment. Its displayed cost means additional spending;
the historical payment is not reconstructed. Formation regeneration retains the
chosen talk and rebuilds effects from pristine players. Candidate generation
excludes replacement kickoff talks, but can still consider compatible halftime
choices. Important continues into the second half without a new payment.

Fresh hypothetical fixtures retain their separate unpaid-manager contract.
Synthetic paid-input tests verify field-state equivalence, regeneration,
serialization and halftime integration in both orientations; they do not prove
native paid-talk timing or halftime parity. Actual native observations remain
necessary for those claims.

A current replay of the retained uninterrupted run-six recording now matches
24 of 26 checkpoints under the unchanged strict comparator. Halftime and the
second-half opening match, and all three RNG states match through minute 86.
The research adapter transports private execution caches between steps; the
original native kickoff predates that packet format, so its initial private
capture remains limited. This is a replay of existing evidence, not a new match.

The remaining pending-penalty checkpoint differs in the stored keeper cell and
ball reference. Native panel scripts retain the previous keeper selection;
replaying the same explicit next keeper choice from both states produces zero
mechanical differences and identical RNG states. The ball-reference discrepancy
is an older capture projection: its retained team ball slot identifies player
110, while the panel's taker is player 108. Today's reader gives that retained
slot precedence and preserves the taker separately. The shared ownership helper
and real-capture advisor check give identical advice and RNG forecasts for both
scene projections, correctly predicting the observed miss. The terminal observation includes campaign progression;
its 245 mechanical differences are retained. Its action and campaign generators
are exactly 24 and eight words beyond the replay, while private AI state matches.
Those counts do not certify the identities of the terminal callbacks. These
results establish the retained ordinary halftime transition, without claiming
paid-talk parity or complete native match parity.

The finishing-duty, finishing-reserve and residual-finishing experiment reports in `research` retain positive and negative cases. Barcelona's finishing-depth alternative improves the completed recommendation; Marseille's alternative is worse and must be rejected. The nominal aerial Barcelona setup executes no cross, and the retained player's final goal uses a feint. Route names therefore cannot be used as evidence of the scoring mechanism.

Fresh seeds on previously studied clubs are not new-opponent generalization. These experiments do not establish a universal recoverable star-strength gap or prove that an arbitrary one-star team can beat a four-star team. Advice remains specific to the supplied squads, formation, objectives and captured or explicitly virtual initialization.

## Manager protection changes the opponent's route, not just a duel

The declared `manager-matches-v1` study compares no kickoff talk, Yell and
Important in two retained contexts, with the same XI, entry generators and
shallow Follow policy (beam one, two actions, eight replay units). Manager ranks
and funds are synthetic. Five of six full-match runs complete; the Barcelona
no-talk run stops on the retained malformed native free-kick command and has
no completed utility. This is an offline policy experiment, not native paid-talk
validation or a new-opponent benchmark.

Manchester uses Meade's Cannon twice without a talk, including a goal. Paris
uses Angst's Cannon and Bonnissel's Feint before its incomplete no-talk run
stops. Neither opponent executes either direct skill in the corresponding
Yell/Important runs. Their native AI instead takes ordinary shots. Starting
skill protection therefore warrants considering a manager talk, while ordinary
shot screens and delivery denial still need attention.

The Horizonte score changes from 0–3 without a talk to 0–1 with Yell and 0–3
with Important. Opponent shots change from seven to two and three respectively.
This does not isolate the effect of one duel: talk effects also change decisions,
energy and subsequent RNG consumption. In Barcelona, both completed talk plans
lose 2–7 with nine opponent shots. Important spends 72 total squad energy versus
Yell's 100, but earns one assist rather than two. Balanced utilities favor Yell
(-34.3 versus -39.5); the alternate Energy scoring favors Important (-97.7
versus -123.3). The move policy remains Balanced for both scoring lenses.

Include the measured kickoff debit once: Yell spends 69 upfront energy in
Horizonte and 63 in Barcelona, even though later recovery changes the final
net spending. Important also consumes its season-limited use; these match
utilities do not price that future opportunity cost. Do not hard-code a
universal Important preference from its zero upfront energy or a universal
Yell preference from these two shallow-policy cases. Preserve the existing
bounded comparison and show its objective tradeoffs.

A prospectively declared repeat at the product move budget (beam two, three
actions, 72 replay units) completes all six matches in 43.9 seconds on the
research machine. The prior low-budget free-kick failure does not recur on the
different trajectory; its failed result remains retained. Horizonte still
favors Yell under Balanced scoring, while Energy now favors no talk. Barcelona
changes materially: no talk loses 3–4, Yell loses 6–8, and Important draws 7–7
then wins the shootout 3–0. Its 3065.4 Balanced utility includes cup qualification,
not an invented eighth field goal. This is evidence that local move-search depth
can change the best manager plan. It is not proof that a higher budget improves
every plan: Horizonte's Yell result worsens from 0–1 to 0–2. The same starting
skill gate alone cannot predict the eventual score or ranking.

Future real-match prediction additionally requires the actual preparation/initialization boundary and every intervening draw-consuming callback. A repeatable virtual experiment is not proof of a future game's RNG or end-to-end native parity. Current live planning and broader opponent validation remain separate requirements.


## Keep manager alternatives eligible until the complete plan is evaluated

The declared manager-holdout-v1 study evaluates the remaining sixteen retained
contexts at the product move budget, with identical entry RNG streams within
each case. Forty-six of forty-eight runs complete; two malformed native
free-kick trajectories remain unknown. Among fourteen fully comparable cases,
replacing the best of no talk/Yell with no talk/Important improves Energy
utility seven times, ties six and regresses once. Balanced utility improves
three times, ties five and regresses six. These are reused formation contexts,
with synthetic manager unlocks and funds, not independent new opponents.

Keep useful Yell plans eligible: one retained away lineup wins 1–0 with Yell,
draws without a talk and loses with Important. Another prepared lineup against
the same club favors Important. Zero upfront energy and immediate goalkeeper
skill suppression therefore cannot determine the preferred talk. Include the
completed trajectory's health, opponent chances and energy, and show the
season-limited use separately. Do not promote a universal talk order from
starting-state features. See research/manager-holdout-v1-report.md.

A subsequent approved disposable native career verifies Important's quoted
8-fame payment before field initialization, one seasonal use, no second payment
at kickoff, and Motivation on all eleven starters. Ordinary roles receive seven
actions and the two forwards eight, with initial energy 100. One prospectively
predicted opening pass matches the native mechanical state exactly. Halftime
carryover and future scheduled startup RNG remain separate unverified claims;
this single action does not certify a complete match.


## Keep counter duties distinct when allocating a shortlist

A larger sum of static opponent-opening reductions is not a reliable replacement
for the current skill-counter ordering. A declared 18-context scout changes seven
two-plan shortlists;33 full Follow plans yield 32 complete outcomes, each verified
through an independent retained continuation. The proposed sum-reduction order
improves two contexts, regresses four and ties one; the shared malformed native
free-kick incumbent remains unscored. Product ordering is unchanged.

Several heading variants can share the same participants, so summing their
ratings can overweight one overlapping delivery combination. The league-home
example discards a flank-response 1–0 win for a 2–2 draw, although that draw also
uses less energy and incurs fewer injury days. Preserve the requested combined
objective and inspect actual native continuations before interpreting static
suppression as better defence. These are position changes within existing role
counts, not evidence for changing the number of defenders. See
[counter-reduction-v1-report](../research/counter-reduction-v1-report.md).


The subsequent two-slot diversity rule also remains out of product. It keeps
one original counter and prefers a second with a different skill family or
participants. On 18 declared additional RNG contexts, seven shortlists differ:
28 plans yield 27 completed outcomes, each independently reproduced through a
retained continuation. Two comparisons improve and five tie. However, reuse of
five known earlier comparisons exposes two regressions, including losing a 3–2
cup-winning option for a 1–3 loss. Different defensive squares and approach
lanes remain meaningful even when the threat's family and players are the same.
Neither summed ratings nor family variety establishes coverage redundancy.
See [counter-diversity-v1-report](../research/counter-diversity-v1-report.md).


## Formation also chooses the opening carrier

Use the actual native kickoff owner when judging an opening delivery. Native
first-kicker selection ranks saved positions and native order; it is not a
nearest-to-centre approximation. In the checked Legia setup, moving Fukuda
changes the carrier to Szymanski. The original carrier's one-tile lofted pass to
Lauryn is unavailable, while Szymanski's two-tile pass succeeds with the same
known entry RNG. The same lineup with only preparation cleanup keeps the original
carrier and reproduces the original match trace. The advisor now names the
opening carrier above its formation pitch.

That successful opening appears in three placements ending 2–3, 1–0 and 2–2, so
it cannot select the full formation by itself. Keep the later defensive and
managerial consequences in complete-plan comparisons. A source-bound trace
review also finds 16 improving responses without a matching baseline skill
activation, and 18 with no moved-player actions or event credits. Neither missing
baseline activation nor zero event credits is a safe pruning rule in these data.
See [kickoff-possession-v1-report](../research/kickoff-possession-v1-report.md).


The bounded kickoff-delivery prototype confirms that execution is insufficient
as a shortlist valuation. It inspects at most eight carrier moves and three
receivers per deployment under exact entry RNG, then retains two full-plan
hypotheses. Across 18 additional-stream contexts, five shortlists differ; 22
Follow plans produce 21 complete independently reproduced outcomes, and all five
best-plan comparisons tie. Seven of nine cue plans use the intended opening as
their first play. An extra-defender alternative changes 5–2–3 to 6–1–3 but is not
selected. A known prior context loses its available 1–0 win under the proposed
ordering. Keep the rule out of product routing; consider the subsequent delivery,
defensive duties and managerial responses together. See
[kickoff-delivery-v1-report](../research/kickoff-delivery-v1-report.md).

A misplaced winger can require a paired repair. Check the native opening owner
after moving both players: restoring a specialist's flank alone may leave the
same central midfielder taking kickoff. The bounded paired proposal moves that
midfielder into the winger's vacated central position, verifies the winger's
specialist zone and actual kickoff ownership, and checks an opening flank run
against the visible opposing formation. The match policy still chooses its plays.

In the saved Podbeskidzie–Gornik comparison, moving Takac alone loses 1–3. Pairing
his flank placement with Pietraszkiewicz's central relocation keeps the 1–1 draw,
spends 15 less energy and reduces opponent shots from six to three. XP falls by
eight and tackles by three. The public Broad advisor selects that complete plan
under its declared Balanced weights; it is not a universal winger instruction.
Five other public queries retain their original results and forecast work, as
does the four-query fatigue/priority-switching workflow.

Limit the extra match comparison to one proposal using unused broader-review
budget. The positive case spends 26 of 30 attempt units rather than 22, and about
29% more forecasts; it is a quality/resource tradeoff rather than a CPU speedup.
Cheap reserve-only review is unchanged. See
[paired wing kickoff evidence](../research/wing-kickoff-v1-report.md).

Reconsider an existing tactic after a useful formation change. Rejecting it on
the old shape does not reject the new combination: the paired Gornik formation
benefits from the existing shots-under-pressure option even though that option
was poor on its original shape. The verified combination first differs at the
minute-40 exposed carrier, retaining a draw with more goals and assists but
worse energy, XP and opponent-shot metrics. Hold at the same exact point loses.
Neither a generic halftime Hold rule nor a generic early-shot rule follows.
Allocation still has to fit the caller's budget; a promising deferred prefix is
not a scored completed plan. See
[formation/tactic coordination evidence](../research/gornik-interval-v1-report.md).

Schedule that coordination around completed knowledge. The unconditional
prototype added 1,335 forecasts to Win-focused review without changing its
selected advice. The delivered guard defers the tactic only when a previously
completed, selected wing trial matches the current match/priority's selected
strategy and value. Other reviews retain their original ordering. In the warm
development workflow this reuses Broad's wing replay and tests the tactic on
that formation: Coordinated uses 23 rather than 24 attempt units and 13,910
rather than 16,960 forecasts. A fresh Win-focused replay preserves its original
21 units/13,442 forecasts. This is a measured reduction in forecast work, not a
CPU latency claim or a guarantee for every ordering of requests. See
[guarded coordination results](../research/coordinated-tactic-order-v1-report.md).

Timed rest must balance replacement quality with sufficient energy relief.
In the fixed manager-duty-v1 comparison, maximizing relief chooses Wszolek
over Zmrzly for Deziel Jr. because of one extra energy point, despite the
lower native role score. Role-first ranking improves that early-rest trajectory
by avoiding 25 added injury days and spending 21 less energy, with the same
0–0 score. It does not beat the later-rest 2–1 win. Five other comparisons tie;
opponent heading bonuses activate without changing selections. These results
support examining the tradeoff, not a universal ranking override. The early
change occurs at minute 48 in period 1: inspect the period before assuming
halftime recovery has happened. See
[manager-duty-v1-report](../research/manager-duty-v1-report.md).

Within one outgoing role, unequal eligible bench energy is necessary for a
quality-first incoming choice to differ from energy-first: equal relief already
uses quality as the tie-breaker. In eighteen additional-stream contexts, all
126 traced requests agree; sixteen best-plan comparisons tie and two remain
unresolved. A snapshot-bound equivalence certificate verifies thirty-two
complete alternative trajectories as exact duplicates and rejects the known
unequal-energy changed choice. Use this condition to avoid redundant research
rollouts, not to claim improved advice where no selection changes. Existing
rest timing still changes results substantially and has no universal winner.
See [manager-duty-v2-report](../research/manager-duty-v2-report.md).

Do not mistake retaining an untaken restart for improving it. The immediate
manager-chain diagnosis finds five healthy bench players, starting with an RF,
cycled through goal while each shallow substitution-only choice retains the
same free-kick asset score. The final Follow safeguard evaluates immediate
prefixes through a continuation, with a no-play fallback; queued changes keep
their timing value. All 32 adjacent immediate links in the checked plans
disappear, but one best-plan family improves and one declines. Future tactical
priors must use the actual field slot and opponent duties: native legality and
fresh energy alone do not make a replacement useful. See
[manager-chain-v2-report](../research/manager-chain-v2-report.md).

A better local manager heuristic can still lose a better complete match.
Keep distinct rest schedules and complete incumbents when comparing the two
immediate-change policies. Allocate comparisons from the full decision trace,
including hypothetical review tails and cached advice: played substitutions
alone miss a case with identical final gameplay but 619 different review
forecasts. In the fixed six-plan pool, conditional full Follow comparison
recovers a 3–2 regulation win from a 2–2 cup win on penalties, trading some XP
and a tackle for an extra goal and fewer opponent chances. The declared default
weights favor that trade by 15.3 utility; it is not a universal policy rule.
Avoid duplicating the comparison in ordinary preparation: four product checks
spent six extra matches without changing advice. The final Follow stage now
uses only existing unused budget and records unknown alternatives honestly.
See [follow-manager-v1-report](../research/follow-manager-v1-report.md).

Use an earned extra action to consider an actual forward outlet. A successful
Rainbow Feint can refund its action while still spending clock and energy;
repeating it between the same two midfield cells can crowd a short search's
useful passes out of its budget. Rank existing forward ground-pass receivers
within shooting distance by their effective shooting attribute before allocating
the unchanged pass-family slots. Native reception, opponent coverage and the
receiver's next action still require exact forecasts. In particular, an open
destination does not establish that a carry can beat a centre back.

In one fixed Arka–Motor fixture this reusable prior changes the first return
Feint into a completed pass to a forward, then a normal rebounding power shot.
The complete plan wins 2–1 instead of drawing 1–1. Its public workflow also wins
2–1 and uses 36,867 rather than 39,198 forecasts across the three modes; Broad
alone costs more. Goals and assists rise and energy use falls, while XP falls
and opponent shots rise. Nine other selected plans retain their metrics, and
six Win/Energy/XP public queries retain their advice and work exactly. This
supports a bounded allocation prior, not a ban on training cycles, an instruction
to always pass, or a deeper-search default. See
[forward-outlet evidence](../research/refunded-outlet-v1-report.md).

Prove supply before moving a trained finisher forward. Native ground passes
reach one to three tiles, so a low-Shooting Feint specialist four tiles away is
not a competing recipient that a shooting-based prior has overlooked. Rainbow
Feint contests Reaction rather than ordinary keeper Defence, but the keeper's
missing counter does not establish possession, action points or a route past
the outfield defenders. In the fresh Ruch-away/Legia study, one advanced-caster
setup loses and its proposed direct feed is out of range. A simpler central RF
move also loses. A final range-connected provider/caster setup still loses and
does not produce a Feint attempt: connectivity alone is insufficient without
actual native reception, available actions and defensive coverage. Keep the
complete coordinated draw instead of turning these ideas into a universal rule.

Read formation effects through the actual opposing sequence. Ruch's selected
5-3-2 → 5-2-3 setup produces no human shot or cross, despite its heading-route
label. It changes the receiving identity/square, the native tackle sequence and
the opponent's next attack. The highest-Heading opponent becomes the crosser
while another CF scores in the losing trajectory. Static route ratings alone
do not identify the eventual finisher or prove why a match improves. See
[Ruch–Legia evidence](../research/ruch-legia-v1-report.md).

A successful Feint can land under another defender's automatic CD coverage.
In Olimpia–Zaglebie, Cichon swaps with Kunysz and Janiszewski then wins the
automatic CD tackle, 48–9. Targeting a CD disables that target after success;
it does not disable every other covering CD. This class reaction is separate
from learned Reaction. Forecast the landing square and overlapping cover as
well as the direct skill contest. A trained Feint may instead create an
ordinary shot: both selected plans in this fixture score Precision goals.

Keep injury avoidance tied to the full result and the action budget. Releasing
to an eligible AM before a known four-day foul removes the injury in two
declared timings, but both draw 1–1 instead of winning 2–1. The earlier feed
is the first native-range-legal handoff and retains an action; that alone does
not preserve the goal. The completed win remains preferred under Balanced
weights. Unknown native policy continuations must not be counted as healthier
completed alternatives. See [Olimpia–Zaglebie evidence](../research/olimpia-zaglebie-v1-report.md).

Separate the keeper's finishing counter from outfield coverage, then check the
post-feed board. In Ząbkovia–Katowice, Strong GK 2 removes Mach's Cannon 2
attempts while Kobylarz's Cannon 3 retains one. The opening feed moves the
opposing sweeper into a tempting later Cannon line. The winning plan instead
uses ordinary Power/Precision goals and a better supplying midfielder. An
unused trained skill is not proof that a formation failed to use its player;
read his actual contribution and the native reaction after delivery.

Possession recovery needs a safe continuation. One legal own-box rebound
collection preserves a win but exposes the collecting RD to a known later foul,
adding 32 injury days and 41 energy spent versus the selected plan. Ending the
turn permits an equalizer, yet the completed selected trajectory wins with no
own injuries. Do not turn empty-square geometry into an unconditional recovery
rule or award it a health benefit without the actual continuation. Only one
collector was tested here, not every possible recovery/release sequence. See
[Ząbkovia–Katowice evidence](../research/zabkovia-katowice-v1-report.md).

Treat the first goal and class-bonus recovery as proposal evidence. Motor's
misplaced RM can run from his natural flank and score at minute 2, and a
midfielder can legally score Cannon despite native formation selectors naming
CF/FW finishers. Both studied setups still lose while the existing 5–3–2 wins.
One paired 5–2–3 also loses, so adding an advanced attacker is not automatically
an improvement. Native opposition, goal resets, later possession, squad use and
the full injury/energy/XP consequences still decide the plan.

Test formation and management explanations separately. Keeping the same
natural-wing setup but preserving its squad removes discretionary queued
changes and reduces work, yet still loses 2–3. That rules out a simple keeper
substitution explanation here. Do not promote a class-label restriction, an
unconditional side correction or Preserve policy from an attractive opening.
See [midfield-finisher evidence](../research/midfield-cannon-v1-report.md).

Defend the actual delivery and skill contest. A nearby CD that can react to a
dribble landing is not automatically a counter to a goalkeeper-facing Rainbow
Feint. In Piast's declared defensive turn, moving Twumasi next to Walemark
changes the native lofted feed to a ground pass, but Walemark still scores.
The complete result also worsens. Ending a turn with actions unused is a useful
review trigger; it does not establish that any available covering move improves
the plan. See [active-defence evidence](../research/piast-defensive-turn-v1-report.md).

Evaluate a tactical proposal from the XI and policy that actually reach its
planning stage. In the observed-counter experiment, a second defensive screen
saved forecasts when tested from the final XI, but used more forecasts in the
app's earlier comparison and left the final recommendation unchanged. A better
intermediate candidate or a cheaper isolated shortlist does not establish a
better or cheaper complete planning workflow. See
[public-entry evidence](../research/observed-counter-public-v1-report.md).

When an opponent owns the ball, compare the actual available challenger with a
stronger defender who can approach in one move and still tackle. In the current
Stomil draw, an adjacent midfielder has Defence 8 while a fresh DF with Defence
47 can approach, win possession and release the ball within the three-action
turn. A generic existing-move prior recovers this sequence and improves the
complete combined result, with more energy/work and one fewer save. This is a
bounded proposal cue, not an automatic pursuit rule or a guaranteed tackle.
See [defensive-pursuit evidence](../research/defensive-pursuit-v1-report.md).
