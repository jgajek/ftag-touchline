# Contracts & Transfers

Open a campaign save, then **Club overview → Contracts & Transfers**. The default
**Next actions** view highlights renewals, a shared recruitment budget and surplus
players. Apply decisions in the game. This feature does not edit saves, spend
resources, submit offers or advance the campaign.

- **Contracts** recommends added years, estimated fees and whether funds have
  been reserved. Normal renewals add one, two or three years. Exclusive contracts
  spend Glory through retirement. Existing long contracts and loan players are
  excluded. Basic one-year protection comes before optional longer terms.
  The Contracts screen opens on **Needs a decision**, with filters for **Surplus**
  and **All players**. Select a player to see the recommended action, estimated
  fee and funding status beside the list. Surplus players show named long-term
  replacements and current cover without opening another view.
  Successors must be owned and retained, not loan players or other surplus sales.
  Long-term options use the advisor’s age-28 succession horizon. Earned universal and specialist
  classes and learned skill levels are matched explicitly; comparable current
  ability is distinguished from development or partial role cover. Two options
  favor complementary capabilities. Missing skills, absent younger cover and
  unfunded successor renewals remain visible; future training is not assumed.
  Development options are compared within their role using current ability,
  level, useful playing years and the native giftedness XP slowdown. Low
  giftedness does not automatically disqualify a youngster. The plan
  protects younger successors where most owned players in their role are 32 or
  older, gives them priority among equally urgent renewals, and explains the age
  gap. Loan players do not count as owned successors. Affordable three-year terms
  are considered for leading prospects aged 23 or younger only when their quoted
  cost per year is no higher than shorter terms, with short bridge terms for older
  players; basic coverage and the cash/Glory budget remain binding. Future level
  gains and higher future renewal prices are not assumed to justify a premium.

- **Sales** identifies duplicated roles while protecting scoring routes, supply
  partners, defensive counters and usable rotation depth. A reference balanced
  XI is inferred from current squad strength for roster planning; it is not a
  recommended match formation. Each position group needs a spare, with two owned
  goalkeepers, a target of 14 usable outfield players and a 16-player squad floor.
  Injuries and energy below 70 reduce current availability; longer-term owned
  cover is checked separately. The strongest existing reserve is protected even
  below the desired standard, so a weaker youngster does not make him surplus.
  Backup class abilities, scorers, delivery partners and opponent-specific
  counters are protected against an additional absence. Shared providers do not
  count as independent attacking routes. Existing shortages cannot be worsened;
  they are flagged rather than assumed solved. These are conservative planning
  preferences, not guarantees against every combination of absences. Open **Compare
  offers** to see the preferred saved cash/Glory offer. A sale without a saved
  offer remains a review action. Proposed proceeds never fund current purchases.
  Cash paid now and deferred instalments are shown separately; renewal shortfalls
  favor offers that supply spendable cash.
- **Recruitment** distinguishes budgeted targets, alternatives and direct-club
  enquiries. Budgeted targets collectively fit both balances after reserves and
  renewals. Enquiries require a complete quote and an eligibility check in game.
  Recruitment respects the current squad limit without assuming sales happen.
  Filling rotation gaps adds value. An injured or tired signing receives no
  immediate match-ready cover credit; future owned cover is assessed separately.
  Generated extended-market rows are included only after their tier is unlocked
  and scouting is complete; foreign scouting must be complete for the player’s
  league. An uninitialized zero price is not a free player. Base player valuations
  do not substitute for buying quotes. Open the buying dialog, save the campaign,
  and reload to capture a complete quote, including any unpaid negotiation fee.
- **Offer forecasts** reads the running game’s current squads, campaign RNG and
  cached offer factors without requiring a match or Squad → Opponent. From a
  sale decision choose **Predict sale offers now**; from a direct recruitment
  target choose **Predict enquiry now**. The forecast includes sale buyers, cash,
  Glory, deferred payments and any negotiation fee. Existing listed players use
  their market quotes rather than the direct-enquiry path.
- **Youth & development** shows existing young players and training/promotion
  alternatives for specific skill gaps against the current division's squads.
  Unborn graduates are not assumed to replace a specialist. Class suggestions
  follow the same saved/default development profile and promotion as Player
  Development. A team gap cannot silently redirect a player to a different class.
  Development investments use retained owned players; surplus sale candidates and
  loans are excluded. Club and facility advice refresh when development profiles
  change, without requiring a save reload.
- **Budget & priorities** controls the spending reserve, planning emphasis and
  an infrastructure project. Reserving a project recalculates what recruitment
  still fits. An unfunded retained player's renewal blocks optional spending.

Player valuation combines position-relevant attributes, level, earned class and
specialization levels, additional earned classes, and every learned talent.
Development value uses the native giftedness XP thresholds, learned XP/training
perks and time available to develop. The model separately measures current
opponent-specific tactical value, replacement cover and younger succession
options. It does not assume that a low-giftedness teenager is worthless, or that
a high-giftedness beginner can immediately replace a much stronger veteran.

Renewal priority compares this value with quoted renewal costs. Ordinary terms
are compared per added year; an exclusive contract is charged at its full cost
rather than assuming a retirement date. Cash and Glory affordability stays
separate. Recruitment uses the same current-ability and succession comparisons,
with extra weight on succession in Rebuild and less in Promotion. These are
heuristic planning values, not predicted transfer prices or future levels.

The default shared portfolio protects retained-player renewals, then compares
quoted recruitment with useful facility upgrades against the same cash and
Glory balances. Facility bundles include capacity and follow-up staff. Optional
extra contract years use what remains after those decisions. Facility impact and
roster utility use calibrated heuristic weights, not a claimed monetary ROI.
The budget controls allow an explicit facility project or no facility allocation.
Unfunded renewals block optional purchases, and future sale income is excluded.

Advice uses the loaded save, not staged editor changes or unsaved game progress.
Use **Reload save & reassess** after saving purchases, offers or contract changes
in the game. Existing editor edits use the normal discard confirmation.

Recruitment uses populated saved quotes; lazy market prices remain unquoted.
Renewals and infrastructure fees use extracted standard-game definitions and the
save's difficulty. Balance mods, hidden attributes, impending class promotions,
price perks and scouting modifiers can change prices. Confirm price,
availability, transfer restrictions and departure timing in the game. Unquoted
players are never treated as free or counted as funded purchases.

This is a bounded heuristic advisor, not a global optimum or a full-season profit
forecast. It scans saved league players and retains a small direct shortlist per
class and learned skill, limited to players under 34, within 20 levels of the
squad maximum and a plausible base-value range for the balance. It weighs current
strength, opponent-specific skill gates, tactical diversity, rotation and age.
The default reserve protects 10% of cash and 20% of Glory for competing uses such
as staff, scouts, youth and manager abilities. These percentages and the tactical
weights are planning preferences. Cash and Glory are never interchangeable;
the cash-equivalent Glory value compares mixed offers and renewal value; it never changes the available balances.

## Using predicted offers

1. Leave the matching campaign loaded and idle in the game. The reader checks
   the club identity and reads the economic inputs twice for consistency.
2. Add players from Sales or Recruitment. **Offer forecasts** shows an inspection
   order. Reorder or remove entries, then **Read game & refresh** to replay that
   order from the current RNG. Repeated inspections preserve native quote caches.
3. Inspect those players in that order in the game. Other actions, a different
   inspection order, or advancing time can invalidate uncached predictions.
4. Use **Budget scenario** to compare sale options and purchases. This protects
   the chosen reserve, funded renewals and reserved infrastructure project, and
   counts only sale cash paid immediately. It flags insufficient funds at the
   step where they occur and prevents counting the same player twice.
5. After accepting any deal, refresh before forecasting another. Save the campaign
   and reload Touchline to update the roster recommendations after transactions.

The budget scenario is hypothetical, distinct from the inspection replay. It does
not simulate all campaign side effects of accepting a transfer. Quotes can be
recomputed after the seller’s squad changes. Distant market refreshes and future
unsolicited offers are not forecast, because intervening campaign events consume
RNG. Prediction currently requires the source-audited game-script archive; a
changed archive is rejected rather than given guessed rolls. Confirm availability
and the displayed price before accepting a deal. The original-bytecode tests
cover sale-price generation and direct-enquiry arithmetic/roll order; they are
not a claim of whole-transfer-system native parity.


## Stadium & facilities recommendations

Open **Stadium & facilities → Recommendations** for the next useful half-star upgrade. The default view shows the recommendation, expected effect, estimated cost, and protected funds. It considers available players, injuries, young players, position-coach eligibility, tactical needs and supporter demand. Choose Balanced, Match availability or Development to adjust the emphasis.

Buildings that only add capacity are paired with useful follow-up staff and their combined cash and Glory cost. The budget shares the saved roster's renewals, reserves and proposed recruitment with Contracts & Transfers, excluding future income. Use **Review spending priorities** to adjust that plan. When no useful upgrade fits, hold funds or save toward the next useful option.

The physiotherapist reduces injury risk, not fatigue. The doctor changes future injury duration rolls, not existing injuries. Position and youth coaches improve XP; they do not grant immediate attribute increases. Stadium demand uses supporters as a proxy, not an attendance or profit forecast.

Upgrade in the game, save, and reload Touchline to reassess. Recommendations use saved values; staged edits are excluded. **Edit levels** retains the facility editor. Costs and effects assume standard game definitions; confirm the game's quote, especially with balance mods. The priority model is a fast heuristic, not a full-season optimality claim.

Facility XP comparisons now use the native giftedness thresholds (100%, 60%, 30%, 10%), remaining youth eligibility, level caps and useful development years. Players who can help fill identified tactical gaps receive additional emphasis. A larger low-return cohort can rank below a smaller cohort still gaining full XP. Injury prevention considers thin positional cover. Playing schedules and future graduates remain unknown; reserve-coach benefit is discounted for that uncertainty. Protected renewals, recruitment, cash and Glory remain binding.
