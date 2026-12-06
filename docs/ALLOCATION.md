# Attribute allocation rules and recommendations

Verified against the installed World Championship build `2026-10-15.r20525 (dlc3 1.1.27)` and fourteen local human squads, covering the base game and all three expansions. All audited players had exactly the budget below. Research only read the original saves.

## Game constraints

The installed `campaign/def/managerMain` table specifies 20 initial points, 3 per additional level, a maximum level of 100 and a maximum of 300 per attribute. `init_footballer.resetParams`, `giveInitialPoints` and `giveOnePoint` confirm the formula and the minimum of 1 in each attribute. Total: **20 + 3 × (level − 1)**, from 20 to 317. Giftedness is not an attribute-budget multiplier.

Accuracy supports normal shots against Defence. Passing supports ordinary passes against interceptions and delivery of crosses. Defence supports normal tackles, interceptions and blocks. Control supports dribbling, retaining possession, Break In and aerial receiving/finishing. Positional class abilities and circumstances modify these challenges.

Skills have their own potential. Increasing Accuracy does not directly strengthen Cannon Shot; ordinary Passing does not directly strengthen Long Pass. Giftedness, learned skill level and campaign rules affect skill potential and progression. The [developer's explanation of skill independence](https://steamcommunity.com/app/375530/discussions/0/3113648183778540773/), [Football Stars description](https://store.steampowered.com/app/1293080/Football_Tactics_Glory_Football_Stars/) and [giftedness/progression explanation](https://creoteam.com/what-to-expect-from-the-next-major-expansion-part-11/) support this distinction. Installed English descriptions in `text.en/skills.w000` supply the class abilities and skill counters used by the tooltips.

The current [World Championship feature list](https://creoteam.com/world-championship-dlc-features-list/) documents further giftedness/skill-potential changes and explicitly corrects AI defensive midfielders to emphasize Defence. The editor does not assume that older expansions' exact potential numbers apply to every campaign.

## Recommendations

Ratios are **editor tactical heuristics**, not extracted game AI weights, a simulation of every opponent or a proof of universally optimal play. They prioritize useful class actions. Each preset previews its exact four integers before application; the explanation states its purpose. Giftedness does not change these ratios because it changes progression/potential, not the role's attribute checks. The player's current level determines every preview's budget.

**Minimum Accuracy policy:** every preset for a primary defensive class (GK, DF, CD, RD, LD, SW, DM) fixes Accuracy at exactly **1**, including versatile and balanced variants. Regular and wide midfielders (MF, CM, RM, LM) also keep Accuracy at 1, except when explicitly choosing a scoring role learned through an attacking secondary class. Defensive role presets and the AM creator/recommended preset likewise use minimum Accuracy. The freed points are distributed over the remaining weighted attributes. Balanced support shares them among Passing, Defence and Control. The base weights below are overridden by this policy; a zero allocation weight means keep the attribute at 1, not give it zero points. Manual edits can still raise Accuracy deliberately.

**Long-range shooter (AM):** every spare point goes to Accuracy until it reaches 300. Only points beyond that cap go to Passing and Control; Defence stays at 1. At level 50 the allocation is 164 / 1 / 1 / 1; at level 100 Accuracy reaches 300 with the remaining 17 points shared across the other three attributes. This preset is offered alongside the more mixed Attacking scorer and the minimum-Accuracy creator. Its large Accuracy priority weight enforces this behavior for all supported level budgets.

| Role | Accuracy | Passing | Defence | Control | Purpose |
|---|---:|---:|---:|---:|---|
| Shot stopper | 1 | 10 | 64 | 25 | Shots with aerial coverage |
| Aerial goalkeeper | 1 | 10 | 49 | 40 | Cross challenges |
| Ball-winning defender | 1 | 15 | 66 | 18 | Tackling, blocks, automatic challenges |
| Defensive distributor | 1 | 33 | 49 | 17 | Secure possession and an outlet |
| Playmaker | 8 | 52 | 17 | 23 | Ordinary passing and possession |
| Ball-winning midfielder | 3 | 29 | 47 | 21 | Interception and restarting play |
| Flank carrier | 14 | 28 | 10 | 48 | Carrying, Break In, delivery |
| Wide creator | 7 | 49 | 12 | 32 | Crosses and possession |
| Attacking creator | 25 | 43 | 5 | 27 | AM passing advantage |
| Attacking scorer | 52 | 19 | 3 | 26 | AM normal-shot distance advantage |
| Normal-shot finisher | 65 | 10 | 2 | 23 | Normal finishing |
| Aerial target | 32 | 10 | 3 | 55 | Aerial Control plus Head play |
| Inside forward | 39 | 16 | 3 | 42 | Break In and normal finishing |
| Balanced | 25 | 25 | 25 | 25 | General use |

Recommended starts with the mean of each trained class's default role. Additional classes are read from the save's actual string list. Generic DF/MF/FW is omitted when specific specializations exist. Primary specialist and alternative role presets remain selectable, including roles from secondary classes. For a primary defensive player, normal-shot scoring presets are omitted because they would conflict with the minimum-Accuracy policy. Other secondary-class priorities remain available. Large sets of roles use pages of six cards to avoid scrolling.

Active Cannon Shot on attackers shifts 45% of Accuracy's weight to Control (three quarters) and Passing (one quarter), retaining normal-shot fallback. Active Long Pass shifts 25% of Passing's weight to Defence on entirely defensive players, otherwise to Control. Attacking Head play shifts 20% of remaining Accuracy weight to aerial Control. These modest adjustments account for skill substitutions without treating ordinary attributes as skill-potential multipliers. Skill levels of zero do not trigger adjustments. Slide Tackle and Rainbow Feint do not remove Defence or Control: automatic interceptions, ordinary tackles, Break In and possession still need them. Class versatility uses class roles without skill substitutions, offering a less skill-dependent alternative.

All presets allocate integers deterministically, minimum 1 and maximum 300 per attribute, with a total matching the level. Manual increases take from the lowest-weight other attribute first, never below 1; ties use the larger donor then attribute order. Manual decreases give points to the highest-weight other attribute, respecting caps. The selected preset controls these priorities. The default is Recommended. Level increases add points toward weighted priorities while preserving existing allocations; decreases remove from the least important attributes first. Class/skill changes update recommendations but do not apply one silently. Opening or cancelling a player leaves their allocation unchanged; resetting restores the opened allocation and level.

The Rust backend independently validates the budget and bounds whenever attributes or level are edited. A direct API level change without a matching allocation is rejected. Unrelated edits preserve an existing atypical allocation rather than silently normalizing a modded save. Additional class lists are preserved as structured data and cannot be overwritten with a numeric class ID.

## Validation

`tests/allocation.cjs` exercises all 100 levels and 16 classes, every offered preset, minimum/maximum clamps, budget conservation, donor order, level changes, learned versus training-only skills, giftedness independence and multi-class roles. Rust tests independently check invalid totals, fractional/non-finite values, bounds and real-save round trips. UI checks cover staging, reset, tooltips and navigation; no original campaign is written by these tests.

## Persistent player profiles and squad allocation

Choose an allocation profile from the selector in each Squad editor row. This saves the choice immediately in Touchline’s local settings without changing attributes. In the player’s Allocation tab, selecting a profile also previews/applies its points to the form; **Stage player changes** remembers that choice, while Cancel leaves the saved choice unchanged.

**Apply squad allocations** stages the chosen profile for every player in the human squad, including players outside the current page, position filter or search. Recommended is the default. Each allocation uses the player’s staged level, class, learned skills and additional classes. If a saved profile is unavailable for the current class, Recommended is used until a supported choice is made. The action changes attributes only and preserves the level budget and attribute caps. Already matching allocations remain unchanged.

Profile choices are stored locally by campaign path and player appearance identity (record ID when appearance is unavailable). They survive reopening Touchline, roster renaming, birthday edits and level changes. Export copy carries saved choices to the exported path. Copies or renamed campaigns opened at other paths are treated separately. Profiles are app preferences, not additional fields inserted into game saves. Discard edits restores staged game data; it does not clear saved profile preferences. Review the attribute changes before saving with backup.

The **Defensive forward** preset is available to FW, CF, RF and LF roles. It prioritizes Accuracy, then Defence, then Control, with Passing fixed at 1. It remains an explicit role choice; the Recommended preset continues to adapt to class, skills and versatility.

## Native class tiers and safe editing

The save’s numeric `class` is a position category, not sufficient to identify the earned class. Touchline uses `class_star` and the earned `class2` list as well: zero progress displays tier 0 `?`; one point without an earned-class list displays tier 1 G/D/M/F; earned tier 2 classes are universal GK/DF/MF/FW or specialist SW/LD/CD/RD/DM/LM/CM/RM/AM/LF/CF/RF. Multiple earned classes are shown together. Allocation uses earned specializations; tier 0/1 players use their position category as a tactical guide without claiming unlocked class abilities.

The Specialization tab performs structured class promotions and tree upgrades with native prerequisite checks and 18-point universal / 21-point specialist caps. Tier 2 grants two levels; completing Dedication grants five, capped at level 100. Talent entitlements, training duration, attribute budgets and class plan variants update together. Optional missing XP is supplied and immediately spent. Up to four adjacent specialist classes can be learned; universal paths remain universal. Raw class/tier replacements and learned-rank downgrades remain blocked. Attribute profiles remain editable at every tier.

Talent controls follow the installed game’s `skill_limits` rules and the saved talent branch: tier 0 has no unlocked talent, tier 1 has one talent capped at level 1, and tier 2 limits depend on the existing tree and universal/specialist format. Locked slots cannot be filled and training requires an unlocked next level. Unsupported tree formats retain existing entitlements without granting new unlocks. Empty numeric slot records and the initialization marker are preserved, because they carry native slot state. Existing save data is preserved on unrelated edits; these checks do not retroactively rebuild a custom or already inconsistent perk tree.

Class ability tooltips also cover basic and advanced classes, including all universal and specialist roles. Descriptions are checked against the installed `text.en/skills.w000` and class-bonus tables. For example, basic M can move two tiles without the ball; MF can do so with or without it. LD/RD reduce adjacent skill Potential and move three tiles along the flank; SW intercepts adjacent shots and automatically repositions opposite the ball in his half.

Learning-rate help is available on both squad presets and player controls. It explains the 1.3×/1.7× experience choices, the 70%/30% remaining talent-duration factors (including rescaling active training), and the match counter for double specialization XP.

Most forward profiles (Recommended for pure forwards, Finisher, Inside forward, Aerial forward and Defensive forward) fix Passing at 1 and redistribute the budget to their other attributes. Crossing profiles and mixed-role recommendations may retain Passing.


## Development decisions

Automatic role suggestions consider learned skills and the player's actual skill draw, available delivery partners, and known goalkeeper counters. An explicit profile choice remains authoritative. Injured or exhausted teammates do not establish a ready delivery partnership.

The next course compares the marginal next level, its native training duration and useful teammate combinations. A level that opens a previously cancelled finishing route or reaches a matching defensive counter receives extra weight; redundant counter upgrades receive less. Comparisons use strongest captured goalkeeper options and neutral nominal skill attempts, not guaranteed goals. Actual placement, temporary effects and rolls belong to Match Advisor. Promotions remain constrained by native class choices and use class bonuses, learned/drawn skills and recorded positional XP; CF Head play and DM Interception bonuses are included.

These are bounded decision heuristics, not a season simulation or proof of optimal career development. Training, attribute and promotion changes still require review before saving.
