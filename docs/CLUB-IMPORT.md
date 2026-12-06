# Club editing and real-roster imports

Touchline 0.7 imports current real-club surnames into existing players. The Real-club page handles the human squad, while League import covers domestic clubs across all simulated divisions. Neither creates footballers, changes classes, or copies real-world playing attributes.

## League import

Open **League import → Load domestic clubs** to view every simulated division in the human manager's saved country. Soccer Wiki is the default source, with identifiers mapped for all 88 game countries. Its country pages supply league groups and its paginated club directory includes additional domestic clubs. Wikipedia competition sources remain editable, with suggested titles for twelve countries, and local league JSON remains available. Sources and failures are reported per level. Wikipedia current season titles are selected from the computer's date, independently of the campaign date. Soccer Wiki uses its live public directory, with the directory cached for five minutes during the app session.

Load club names, review each assignment, and choose **Stage club names**. Name/city similarity is preferred across divisions, because the game's league membership may differ from today's real pyramid. The optional fill setting assigns other real domestic club names to remaining clubs. Regional club pools can supply multiple game divisions; the optional Wikipedia Polish sources share the III liga pool between the bottom two game levels. Soccer Wiki retains its published league groups where available and offers other domestic clubs for remaining game levels. This changes club names, not league membership or standings. Real-club assignments must be unique and can always be overridden or left unchanged.

**Load mapped club rosters** reads each mapped club's Soccer Wiki squad page or current Wikipedia squad article (or the roster supplied in a local file). Expand each club's surname preview, then choose **Stage surnames**. Names, classes and shirt numbers guide matching; compatible positions are preferred, and other available players fill remaining places. Each real player is used once within their club. Surplus game players and clubs with unavailable rosters keep their names. The source reader retries temporary network errors, and **Retry unavailable rosters** retains successful previews while retrying failed clubs. Each failed row shows its source error. Players without individual encyclopedia articles are still read from the squad table. Bulk League import changes names only; the human squad's separate import still offers optional birthdays and portraits.

All league edits enter Change review and use the existing export/backup flow. The backend restricts every club and player to the manager's saved domestic leagues. Fixtures, club IDs, standings, finances, attributes, and other countries remain unchanged. Merely loading sources or previews never changes a save file.

Local league JSON example (up to 2,000 clubs, 4 MB):

```json
{"country":"poland","clubs":[
  {"name":"Polonia Bytom","level":"first","wiki_title":"Polonia Bytom",
   "players":[{"name":"Jan Kowalski","surname":"Kowalski","position":"DF"}]}
]}
```

Levels are `premier`, `first`, `second`, `third`, and `amateur`. Roster and article fields are optional. Public club names and squad articles are community maintained; inspect the source and preview before staging.

## Sources and matching

- **Soccer Wiki (default):** reads the public [country directory](https://pl-pl.soccerwiki.org/country.php), domestic club pages and current squad tables. Club search is limited to the manager’s country; a direct Soccer Wiki squad link or numeric club ID can also be entered. Explicit surname sort fields preserve compound surnames, while displayed names retain their original case. Positions guide flexible matching. Available portraits come from Soccer Wiki’s CDN. Squad pages supply age rather than a full birthdate, so birthdates remain unavailable unless supplied by another source; the editor does not invent them. This is a community-maintained database, so inspect the preview before staging.

- **ESPN:** choose a competition, search its clubs, then preview the current squad returned by ESPN. Birthdates come from its athlete records. Headshots use the supplied image or ESPN's standard player-image URL; missing images are reported without replacing an existing portrait.
- **Wikipedia:** enter the exact English club article title. The importer reads its football squad table and looks up linked player articles for available birthdates and thumbnails. The article's roster date is displayed where available. Community-maintained pages may lag transfers; inspect the source season/date and assignments before staging.
- **Local JSON or CSV:** use your own current roster for any club, including clubs outside the online providers. Files are limited to 1 MB and 256 players. Positions accept GK/DF/MF/FW, common specialized abbreviations and recognized English/Polish role names.

Automatic matching prefers compatible primary/additional positions, then existing names and shirt numbers. Other available real players fill remaining positions. Each real player is assigned at most once. Surplus game players retain their identities. You can override every suggestion, including retaining the current player. Duplicate assignments are rejected before any names or images are imported. Cross-position suggestions are marked as flexible matches. Names written to the save are surnames: explicit provider `lastName`, `surname`, or `familyName` fields take priority; otherwise the final name and preceding surname particles are retained. Mononyms are preserved. A local roster can provide an explicit surname for ambiguous compound names.

Choose club name, birthdates/age and portraits independently. Names and dates appear in Change review and are only written through the existing backup/export flow. Portraits are immediate local-library imports; cancelling staged save edits does not remove them. No original save is modified when merely loading or previewing a roster. Online sources receive public club/player identifiers; the save file is not uploaded. Local-file import and normal save editing work offline.

## Birthdates and portraits

The game stores age plus a leap-year day index, rather than a full ISO birthdate. Jan 1 is 0, Feb 29 is 59 and March 1 is 60. Imported ages are calculated at the campaign's date, not the computer's date. Ages outside the editor's 14–60 range and unavailable birthdates are skipped and reported; existing dates are retained. A future campaign can therefore produce a different age from the real-world current roster.

Portraits are downloaded only from supported public image hosts, decoded and normalized to PNG with the existing size/image limits, and stored under `%LOCALAPPDATA%\Touchline\images`. They do not replace the game's 3D face data. New portrait keys use campaign path plus the saved player record, so name, age and birthdate edits retain the image. Existing appearance-based imports are migrated when read. Exported copies at a different path may need their portraits imported again. If a photograph is unavailable, the old image is preserved and the app reports the failed download.

## Stadium and facilities

Stadium levels 0–10 correspond to 100, 500, 1,000, 2,000, 5,000, 10,000, 20,000, 30,000, 45,000, 60,000 and 80,000 seats. The saved stadium level lives in the human manager's fan object. Facility/staff levels live in the human team's `trainers` object. Unsupported fields are omitted for older editions.

Training base, scouting centre, youth academy and medical centre, plus their available coaches/support upgrades, can be edited from 0–10. Staff upgrade totals must fit their building: five points per training-base level; two per scouting, youth or medical level. Raise the building first or reduce its staff upgrades. Edits set completed levels directly and do not charge purchase costs. The game's installed club balance tables supply these limits. Unknown facility fields and other teams' original objects are preserved.

## Displays and quick additions

Resource buttons add money in 1K/10K/100K/1M steps, glory in 1/10/100/1K steps and fans in 10/100/1K/10K steps, with no per-click amount above the requested maximum. Balances are clamped to the existing save limits. These actions stage edits immediately.

Energy bars use 100%. Talent training bars show elapsed versus total days. Experience bars use the installed game's per-level XP volumes; level 100 is complete. Specialisation position bars explicitly show each position's share of recorded position XP, **not class-unlock completion**. Learning-rate bars show the native modifier and remaining double-specialisation match count.

The numeric leading entry in a talent array is the game's initialization marker. It is preserved by reference, hidden from talent editors and excluded from visible talent numbering. The first actual talent is Talent 1. Empty real slots remain editable. Changing training rates cannot replace the marker or shift the real slots.

## Local file examples

```json
{
  "club": "Example FC",
  "season": "2026/27",
  "source": "https://your-club.example/first-team",
  "players": [
    {"name": "Example Goalkeeper", "position": "GK", "number": 1,
     "birthdate": "2000-02-29"},
    {"name": "Example Midfielder", "position": "CM", "number": 8}
  ]
}
```

```csv
name,position,number,birthdate,portrait_url,club
Example Goalkeeper,GK,1,2000-02-29,,Example FC
Example Midfielder,MF,8,,,Example FC
```

UTF-8 names and quoted CSV fields are supported. Optional photo URLs must use a supported official/ESPN/Wikimedia image host; other images can use the player profile's ordinary file-import control.

Facility and stadium ratings use a five-star scale in half-star steps. Each half-star maps to one native save upgrade step (0–10). Drag/click the stars or use the focused control’s arrow keys; Clear resets to zero. Staff capacity and change review use stars too. Hover or focus each help icon for the upgrade’s purpose.
