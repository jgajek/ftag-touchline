# Manager editor

The Manager editor uses the same staged review, export and backup flow as other edits.

- **Profile:** first name, surname and nationality, selected from the installed game's country identifiers.
- **Career progression:** career level, cumulative experience and career reputation. The experience bar uses the installed coach progression table. Reputation is separate from the club's spendable Glory.
- **Coaching abilities:** 22 native abilities, with English names from the installed game and the rank limits derived from its coach ability definitions. Individual training is required before its dependent training abilities can be learned.

Ability controls show twelve per page, or nine in narrower/shorter windows. Hover or focus the help icons for full ability descriptions and prerequisites. Switching manager tabs or ability pages stages the current controls. Use Change review to inspect the combined edits before writing. Direct progression changes do not replay rewards, achievements, offers or other game events. Editing learned ranks preserves season usage counters and random seeds.

Manager's Journey and World Championship campaigns can omit `level`, `experience` and `ability` before they are first used. When the career reputation field `rep` is present, omitted progression values display as the game's default zero. The editor only creates fields explicitly changed by the user. Campaigns without career data leave those controls unavailable. Legacy `managerLevel` and `managerExp` fields are preserved.

## Nationality perks

Inspected installation: `2026-10-15.r20525 (dlc3 1.1.27)`.

The shipped `script/def/region/nation_skill.table` is empty. Scripts contain nationality skill hooks, including potential and initial skill adjustments, but the stock installation supplies no active nationality perk definitions. Touchline therefore does not assign combat or attribute perks when changing nationality.

The released [World Championship feature list](https://creoteam.com/world-championship-dlc-features-list/) documents nationality flags, domestic youth generation, national-team eligibility and call-ups, Glory rewards, and foreign-player limits. Manager nationality also influences job offers. A mod may supply additional rules; these findings describe the inspected stock build.
