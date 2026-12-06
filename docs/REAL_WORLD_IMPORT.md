# Real-world import

The sidebar has one **Real-world import** feature. Choose **My club** or
**Domestic leagues**. Both flows load a source, show editable matches and stage
identity changes for the normal Change review screen. Switching scope preserves
both previews. Legacy internal roster/league links open the appropriate scope.

## My club

1. Search Soccer Wiki or ESPN, open a Wikipedia club article, or choose a local
   roster JSON/CSV file.
2. Review each game player's proposed real player and resulting surname. Choose
   **Keep current identity** to exclude a player. Suggestions prefer positions;
   different-position suggestions are labelled **Check position**.
3. Choose whether to include the club name, birthdates/ages or portraits, then
   **Stage my club import**. Use **Review changes** before saving names and dates.

Birthdates and portraits are off by default. Ages use the campaign date. Missing
or out-of-range dates keep the saved values. Portrait downloads are immediate
local-library imports when staging and are labelled accordingly. Extra game
players retain their identities. Importing does not transfer real players or
change attributes, skills or classes.

## Domestic leagues

1. Load saved domestic clubs, then find real clubs through Soccer Wiki,
   Wikipedia competition articles or a local league JSON file.
2. Choose a saved division and review the real club assigned to each saved slot.
   The default suggests name/city matches; unmatched slots remain unchanged.
   Arbitrary filling is available under **More matching options & file help**.
3. **Stage club names** applies all mapped clubs across all divisions.
   Optionally **Load mapped squads**, expand the player surname previews and
   **Stage player surnames**. Missing rosters can be retried; loaded ones are
   cached. Changing a club mapping clears its old squad preview.

A real club or player cannot be assigned twice. Club IDs and division membership
stay as saved. The human club's staged names stay synchronized between both
scopes, including when domestic clubs are loaded after a My club import.

## Validation

`tests/unified-import-flow.cjs` covers local imports, read-only previews,
duplicate prevention, scope switching, optional defaults, cached rosters,
cross-division staging, identity synchronization, review handoff and both 1366
and 1050 pixel layouts. Existing Soccer Wiki, Wikipedia HTML, roster parser and
league tests remain in use. The native smoke test loads actual domestic clubs
and validates staged edits through the save backend without writing the source.
