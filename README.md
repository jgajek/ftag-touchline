# Touchline

**Match advice, player development and club planning for Football, Tactics & Glory.**

Touchline is a Windows desktop companion and save editor. It combines advice from
your saved campaign with read-only analysis of the running game, including seeded
RNG forecasts for your moves and the opponent's reply.

[Download a release](https://github.com/jgajek/ftag-touchline/releases) ·
[Report an issue](https://github.com/jgajek/ftag-touchline/issues) ·
[Release notes](releases/0.23.27.md)

## Major features

| Feature | What it helps you do |
| --- | --- |
| **Live Match Advisor** | Compare move sequences and predicted AI replies on a named-player pitch. Inspect goals, possession, cards, injuries, energy, positional XP and unobtrusive duel rolls. Get phase-specific advice for open play and set pieces. |
| **Squad & formation planning** | Read the squads displayed in the game's Opponent screen and recommend an XI, formation, reserves, tactical priorities and manager talks. Refresh after changes to rebuild the plan and opening forecast. |
| **Player development** | Choose attribute profiles, skill-learning priorities and advanced-class promotions. Identify missing scoring routes, supply options, defensive counters and squad flexibility. |
| **Contracts & transfers** | Assess player value, age, development potential, replacement coverage and bench depth. Compare renewals, sales and recruitment while reserving cash and Glory for other needs. Read available offers and forecast supported sale or recruitment enquiries. |
| **Stadium & facilities** | Rank the next upgrade against immediate squad needs, available resources and performance or development benefits. |
| **Save editing** | Edit club resources, manager abilities, squad attributes, development settings and facilities. Review staged changes before writing a save. |
| **Real-world import** | Import real-club and league rosters from supported online providers or local JSON/CSV, review player matches and apply selected names and images. |
| **Simulation tools** | Run offline matches between clubs from a save and inspect goals, assists, saves, tackles, development, discipline, injuries and energy use. |

## Screenshots

Examples from recorded campaign data, rendered with the current app UI. Click an image to view it full size.

<table>
  <tr>
    <td width="50%"><a href="docs/screenshots/match-advisor.png"><img src="docs/screenshots/match-advisor.png" alt="Match Advisor showing named players, a recommended defensive move and predicted alternatives"></a><br><b>Match Advisor</b> — Follow moves on the pitch and compare their predicted outcomes.</td>
    <td width="50%"><a href="docs/screenshots/squad-planning.png"><img src="docs/screenshots/squad-planning.png" alt="Squad planning showing the recommended formation, starting XI, reserves and opponent opening forecast"></a><br><b>Squad &amp; formation planning</b> — Prepare your lineup, reserves and tactics, with a forecast of the opening AI turn.</td>
  </tr>
  <tr>
    <td width="50%"><a href="docs/screenshots/player-development.png"><img src="docs/screenshots/player-development.png" alt="Player development showing Cannon finisher skills and recommended attribute emphasis"></a><br><b>Player development</b> — Choose useful roles, skills and attribute profiles for your squad.</td>
    <td width="50%"><a href="docs/screenshots/contracts-transfers.png"><img src="docs/screenshots/contracts-transfers.png" alt="Contracts and Transfers showing renewal and recruitment recommendations alongside the shared club budget"></a><br><b>Contracts &amp; transfers</b> — Plan renewals and recruitment while protecting squad depth and your budget.</td>
  </tr>
</table>

## Get started

1. Download the Windows installer from **[Releases](https://github.com/jgajek/ftag-touchline/releases)**, or extract the portable ZIP.
2. Open a campaign using automatic save discovery or **Open save**.
3. Choose **Player development**, **Club overview → Contracts & Transfers**, or
   **Stadium & facilities** for campaign advice.
4. For match preparation, open **Squad → Opponent** in FTG, then use
   **Match Advisor → Game squads** in Touchline. Apply the recommended lineup and
   tactics in the game; use **Refresh from game** after making changes.
5. During a match, use **Live match** and request fresh advice for the current
   phase. Make the displayed moves and placements in FTG, then refresh.

Advice does not play moves, submit offers, spend resources or advance your
campaign. Save edits are a separate, explicit workflow: stage changes, inspect
**Change review**, then write or export the save. Touchline creates a timestamped
backup when writing an existing save. Close the game before editing its save,
then reload the edited save in FTG.

## Forecast accuracy

Match forecasting is **experimental**. Touchline replays captured match and AI
random generators; it does not infer outcomes from a probability percentage.
Forecasts depend on the captured lineup, placements, tactics, game state and RNG
remaining applicable. Refresh after changes and follow the complete sequence,
including any final Hold or End turn.

Native AI and set-piece parity are still incomplete. A known defensive free-kick
case forecasts a different AI setup or first play and misses a rebound goal.
Kickoff and other supported forecasts also have limits. Offline full-match
simulations are useful comparisons, but are not a guarantee that an entire
scheduled match will unfold identically. Recommendations use selective search
and tactical heuristics; they do not prove a global optimum.

## Requirements

- Windows x64 and Microsoft Edge WebView2 Runtime.
- A supported FTG campaign save. Live analysis also requires the compatible
  Windows game running on the same computer.
- Internet access for online roster imports; local save tools work offline.

Touchline supports the base game and supported DLC save formats (14 and 15).
Game badges are read from your local installation. The repository does not
include the game executable, extracted scripts, IDA databases or save files.

## Build and test

The backend is Rust with Tauri 2. The frontend is plain HTML, CSS and JavaScript;
there is no frontend bundling step or npm install required to build the app.

Install Rust stable for Windows MSVC, Visual Studio C++ Build Tools with a
Windows SDK, and WebView2. See the official
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).
Install Node.js 22 or later for the JavaScript tests and NSIS for installers.

```powershell
# Development app
cargo run --locked --manifest-path src-tauri/Cargo.toml --bin ftag-editor

# Rust library tests
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib

# Advisor tests without browser dependencies
node tests/allocation.cjs
node tests/allocation-profiles.cjs
node tests/club-advisor-engine.cjs
node tests/facility-advisor.cjs

# Release app, installer, portable archive and checksums
./scripts/package-release.ps1 -NsisPath 'C:/Program Files (x86)/NSIS/makensis.exe'
```

Browser suites additionally use Playwright and Microsoft Edge; some research or
live-game suites require local captures. They are separate from the portable CI
checks. Build output is written to `src-tauri/target/` and `dist/`.

## Documentation

- [Match Advisor and live-reader behavior](docs/PLAY-CALCULATOR.md)
- [Contracts, transfers and shared budgeting](docs/CLUB-ADVISOR.md)
- [Attribute allocation](docs/ALLOCATION.md) and [role profiles](docs/ROLE_PROFILES.md)
- [Manager abilities](docs/MANAGER.md)
- [Real-world imports](docs/CLUB-IMPORT.md)
- [Simulation tools and limits](docs/MATCH-SIMULATION.md)
- [Creating versioned releases](docs/RELEASING.md)
- [Visual asset provenance](src/assets/README.md)

Touchline is an unofficial companion project and is not affiliated with the
creators of Football, Tactics & Glory.
