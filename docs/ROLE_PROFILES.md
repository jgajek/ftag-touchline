# Skills and role adviser

Open **Player development** after loading a save. The page has Individual advice,
Tactical flexibility, Role & recruitment profiles, and Positional XP controls. The player
editor's Skills & talents tab also shows a summary and a link back to the adviser.

Individual advice puts the next course or promotion first. The skill list gives
short purposes and long-term targets; suggested attributes also show current
values. Recruitment uses a skill checklist, named squad candidates and relative
attribute-emphasis bars. Positional XP uses searchable player cards and separate
duration presets and staging controls. Individual bonus edits open the existing
player learning panel. Changing a preset alone does not stage an edit.

## Backup Accuracy and Passing

Cannon finishers, aerial targets, attacking creators and flank carriers no longer
receive fixed fallback Accuracy percentages. Forward flank carriers also start
with minimum Passing; midfield carriers and delivery/crossing roles keep their
main Passing emphasis. Ordinary-shot scorers retain Accuracy as a main attribute.
Cannon, headed finishing, Layoff Pass and Long Pass use independent skill
potentials and do not justify ordinary Accuracy/Passing investment by themselves.

The saved campaign RNG mode and the likely-opponent pool determine minimum
reference targets. Shooting uses a clear two-tile precision shot, full energy,
neutral conditions and each opponent's strongest goalkeeper option, including
reserves. Passing uses one direct ordinary-pass interceptor and the strongest
field-player option per club, including the earned DM Interception-4 Defence
bonus in its class zone. Unblocked passes need no interception contest. These
reference situations do not assess actual formation geometry, weather, multiple
interceptors, manager boosts or national bonuses.

A useful reference target wins at least 25% of independent allowable roll pairs
against at least half the pool. This is an explicit investment preference, not
a measured match success probability or a balanced-RNG forecast. Targets must
cost no more than 10% of weighted relative core attributes. Forward carriers
compare only four alternatives (neither fallback, shooting, passing, both),
sharing that limit; the cheaper single option wins if both are too expensive.
Binary searches, closed-form roll-pair counts and cached player results keep
these checks small. Missing data leaves optional attributes at the minimum.
The match advisor separately checks actual routes and future RNG outcomes.

The displayed explanation says whether a backup earns its points. Refreshing
the assessment never stages changes. Explicit staging, the player allocator
and the squad allocator use exactly the same resulting distribution.

## Individual advice

Choose a player and tactical job. The compatible jobs use earned classes,
including both classes on a multiclass player. An initial default favors jobs
supported by skills the player already has. A manually chosen job is stored as a
local, campaign/player-specific preference, not a save edit. Squad Editor, the
player Allocation tab and Player Development now show the same compatible role
names and share the same selected role. The current allocation preference wins
over the older development-role cache. Bulk allocation uses exactly the same
attribute recommendation as individual advice. Current attributes change only
when explicitly applied or staged.

Older named allocation presets resolve to the closest compatible development
role; generic presets use the skill-based role default. Browsing does not rewrite
the old preference or change attributes. A new explicit choice persists the role.
The old duplicate generic/named preset list is no longer shown in the selectors.

Each profile supplies an attribute distribution, three skill priorities/alternatives, the
mechanical reason for that package and a counter or dependency to consider.
Profiles cover goalkeeper, universal and specialist defenders, holding and
creative midfielders, wing carriers/creators, ordinary finishers, aerial targets
and Cannon specialists. Untrained players receive development guidance, but
locked talent slots remain locked.

Players who have not yet earned an advanced (tier 2) class also receive a
**Recommended advanced class**, its class-ability rationale and alternatives for
the selected job. Basic players are limited to the backend's actual class choices.
Untrained players first see their basic-class step, then a provisional advanced
path within that same family, inferred from learned skills and their native draw.
Recheck after earning the basic class. Recorded positional XP breaks symmetric
left/right ties. The advice explains universal two-talent potential versus the
specialist one-talent limit; these are role-based heuristics, not a season-level
promotion optimization. **Review promotion** opens Specialization with the next
class selected. It does not promote, grant XP or stage changes. The existing native
preview remains authoritative for XP costs and eligibility. Advanced players do
not receive an extra basic-to-advanced promotion recommendation.

Learn-next candidates must come from the player's native skill draw. They must
fit an empty unlocked slot or upgrade the same skill in its existing slot, and
stay within the current native perk-tree cap. A selected skill is never replaced
to make room for an ideal package. An active course prevents a new proposal.
Unavailable target skills and locked upgrades are explained separately. The
profile options do not imply three learnable slots: the native tree can allow
only one or two. Existing selected skills can complete a profile without learning
every alternative. The final empty slot is reserved for the profile's primary
choice when it is available. A Cannon role without a Cannon draw, or a non-CF
aerial role without Head play, asks for a different job instead of training a
support skill for an unavailable core.

Eligible candidates are ordered by a lightweight heuristic: profile priority,
first-level access, current level, training time and an available complementary
teammate. The role values are 12/8/5 by target order, multiplied by 1.6 for a first
level, divided by current level + 1 and the square root of estimated days.
A potential complementary teammate adds 25%. Primary-skill access takes precedence
when the last empty slot would otherwise be used for support. These figures are ordering weights,
not predicted match benefits or calibrated win probabilities.

Training-time estimates reproduce `talent_plan::training_days`, using the saved
draw's months, giftedness, next skill level and current talent-length perk. The
constants in `role-training-data.js` are checked against the native source table.
The **Preview native training** action asks the existing Rust progression code
for the authoritative result. It opens the player editor with a cancellable
draft. Only **Stage player changes** retains it for review. This does not grant
the finished skill immediately or bypass a specialization unlock.

**Stage this allocation** allocates the player's actual level budget, respecting
the existing 1–300 attribute limits. It also chooses that same role allocation in
the existing player/squad allocator so subsequent allocation work uses consistent
weights. Attribute changes remain staged until the normal save/export workflow.

## Season tactical flexibility

The screen begins with three actionable improvements, with further suggestions
collapsed. Related finishing alternatives are grouped. Each improvement names
the skill target and an available player/course, recovery or promotion action;
otherwise it links to the recruitment profile. A single opponent selector shows
named attacking partnerships and threats, with a direct link to plan the lineup.
Opponent-pool controls live under “Change opponents”. The analysis tables and
internal skill-budget terminology are no longer displayed.

**Tactical flexibility** replaces fixed goalkeeper/defender/midfielder/forward
counts. The roster goal is alternative scoring packages and defensive answers
across likely opponents. The default read-only pool contains the current saved
division's rivals. Add known or likely cup rivals explicitly from simulated clubs.
Division membership is evidence of the scenario pool, not a fixture-probability
forecast; all included clubs receive equal weight. No campaign or RNG advances.

Scoring packages name the finisher and a distinct provider, with ordinary, Long
Pass, Layoff or crossing supply. They include ordinary shooting, Cannon Shot,
Rainbow finishes, crosses/headers and conditional Olympic corners. Nutmeg, wing
Break In and AM False Kick are identified as access options for a finisher, rather
than counted as independent ways to score. Ordinary
shooting remains available to untrained players; unlearned native skill draws and
unfinished first courses do not count as learned special finishes. CF Head play
and DM Interception bonuses are conditional on class-zone placement.

Against every opponent, the analysis compares direct skills with the strongest
matching goalkeeper counter in its full roster, including reserves/recovering
players. It uses the native neutral attempt gate: max(skill level - counter level,
0), before spent attempts, manager modifiers, talent contests and RNG. Different
opponent keeper counters may belong to different players: this is a conservative
season-flexibility stress test, not a prediction of the AI's selected goalkeeper.
A remaining attempt is not a successful duel. Ordinary shots show raw Accuracy
and goalkeeper Defence for native comparison; aerial and supply access remain
position-dependent. Skill passes add independent-potential delivery alternatives
when raw ordinary Passing is below opposition outfield Defence; this comparison
identifies a conditional supply weakness, not a proved interception or loss.

Defensive priorities name opponent finishers/providers and missing matching
counter levels. Aerial answers distinguish cross contests from receiver coverage.
Interception talent counters **Long Pass**, not Layoff Pass: Layoff needs delivery
and receiving-square coverage. The analysis flags when no single available
keeper supplies all required direct counters, preserving the real choice between
keeper selection and field denial. It does not combine talents from different
keepers into an imaginary universal answer.

Training/recruitment priorities aggregate the clubs affected by each gap. An
ordinary-only squad receives new finishing-route alternatives when its best raw
Accuracy trails opposing keeper raw Defence; proposed direct skills must have an
attainable level above the matching counter. This is a conditional comparison,
not a proved ordinary-shot failure. Existing skill upgrades can cross a counter
gate too. Equal-breadth priorities prefer known legal next-course costs; the
listed routes are alternative investments, not a requirement to learn them all. Internal
courses respect the native draw, occupied slots, caps and active training; they
show the next legal course separately from the longer-term counter requirement.
A separate absence check identifies loss of specific scoring-and-supply package
types. An ordinary passing fallback does not hide the loss of the sole Layoff
provider. Recovering trained answers are distinguished from structural gaps before suggesting
recruitment. These suggestions are read-only. **Compare formation against [club]**
opens the existing saved-match planner for that opponent without running any
simulation or changing the game. The planner uses the saved roster; this
roster-development view includes Touchline's staged edits.

This is an inexpensive roster screening and prioritization layer. It does not
claim that every displayed package is executable from a particular formation,
that every counter guarantees a stop, or that route diversity is an optimal
season roster. Native formation/match comparisons remain the validation step for
geometry, coverage, energy, skill potential, manager effects and actual RNG.

## Recruitment profiles and squad connections

Recruitment profiles describe an ideal package independently of a particular
player's current draw or unlocks. Their sample attributes use level 40; individual
advice scales to the actual player. Every skill has a long-term learned target
of level 3, subject to native unlocks. Supporting level 2 skills remain eligible
for level 3 training and do not count as complete. Learn next ranks the next
legal course separately: training time, access to another useful skill and squad
connections can justify postponing an upgrade. Class bonuses are additional.
Alternatives do not require extra slots, and a long-term target does not mean
every upgrade is worth pursuing immediately.

Cannon profiles look for another player with learned Layoff Pass; Layoff providers
look for Cannon/Nutmeg receivers. Aerial targets show possible midfield/wing
crossing providers using their class and Passing emphasis. These are potential
squad partners, including reserves, not proof that a delivery is currently legal.
The pair still needs selection, compatible positions, range, possession and
enough actions. Use the Match Advisor to inspect those conditions and counters.

Current-squad recruitment fits rank target skills already learned, then available
in the native draw, then player level. They are a skill-coverage shortlist, not a
transfer-price, age-adjusted investment or overall-strength ranking. Higher
giftedness supports potential and progression but adds no extra attribute points
per level; no universal giftedness threshold is asserted.

## Evidence and limits

Mechanics come from the existing class/skill rules, allocation implementation,
native skill-plan constants and progression backend. New tests cover all earned
roles, legal training constraints, squad pairs, multiclass compatibility and
profile persistence. The browser integration uses the actual Rust backend for
class unlocking, native training estimates, cancellation, staging and final
replay, and checks both supported desktop widths.

The primary attribute ratios, backup investment thresholds and ordering weights are starting templates.
They have not been optimized across a season or proved globally optimal. The
feature makes no new claim about full-match improvement, transfer profitability
or scheduled-match RNG prediction. It performs no save writes while browsing,
does not automatically choose paid abilities, and preserves the existing match
adviser and positional-XP workflow.
