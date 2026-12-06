# Planning capture and native kickoff RNG

The advisor's current pre-match comparison uses explicit virtual kickoff rolls.
Reading the native global generator does not yet certify the scheduled match's
kickoff stream. Keep that distinction visible until the intervening native
startup is modeled and observed.

## Live evidence

The restored preparation screen shows Polonia Bytom against Bruk-Bet Termalica
Nieciecza. Two new read-only captures agree exactly at generator index 158136,
cursor 264. The earlier stable entry was index 158128, cursor 256. Every other
captured input agrees, including the generator seed and buffer. The campaign
file remains SHA-256
`9547befce7371a0a803d1ab2c37a16e67d1436c8ef1d337d5bb1dd0e060087d7`.
The cause of these eight intervening draws is unestablished. This is evidence
that the earlier capture became stale, not evidence that SaveRetailDump or any
particular UI action consumed them. No native match was started.

See `test-output/planning-restored-v1-verification.json` and its two captures.
The same-day immutable campaign/profile fixture remains available under
`test-output/native-startup-idle-v1-save-backup`.

## SaveRetailDump audit

All native addresses below refer to game binary SHA-256
`ba1f439291aebd5a851a59bb9f0bff20d57db5a31ec528f18c2a71ecc4acf7f7`.

The dump worker at `0x14032f000` acquires a cooperative thread barrier through
`0x1403e8d30` and `0x14000f4f0`. The main-thread acknowledgement routine
`0x14000ea20` can call a function pointer at barrier offset 152. Initialization
sets it to null. The setter `0x14000eac0` installs a callback, waits for an
event, and clears it. IDA finds no code references to this setter and only its
`.pdata` unwind entry as a data reference. That narrows the investigation; it
does not prove all indirect invocation or aliased writes impossible.

The worker's text output constructs a concrete WinFileStream through
`0x140013da0`. Its vtable is `0x1405792f8`: offset 8 calls WriteFile through
`0x140013a60`; offset 0 destroys it through `0x140004ef0` and `0x140013a10`,
which flushes and closes the handle. These two file-output dispatches are
resolved and contain no game RNG operation. This finding is scoped to that
concrete text-output branch, not the separate zip branch.

The FullDump prepass clears VM markers and can report pending async slices.
Completion clears the pending frame flag through `0x140190610` and releases
the retained frame through `0x1401a7ba0`. Constructing the resume cursor does
not itself execute the resumed script. Conditional destruction reaches
`0x140194ee0`, which removes watches, emits `watch closed` diagnostics, and
can dispatch a VM-context notification through vtable offset 48. The diagnostic
targets and their successful-startup reachability remain unresolved.

A direct-call traversal from the worker and completion reaches 250 functions
with no pending direct nodes and no direct reachability to global FloatRnd
`0x1401c1830`. It retains 143 unresolved indirect call sites. The traversal
does not certify tail jumps, arbitrary virtual callbacks, all random entry
points, or work scheduled outside these roots. Consequently dump RNG neutrality
and the native planning-to-kickoff transition remain unverified.

Run `python research/verify_startup_dump_audit_v1.py` to validate the retained
evidence and its hashes. It produces a conservative report, not a simulation
parity test. Product prediction remains unchanged. The next work is resolving
diagnostic/VM-context and zip-output dispatch, accounting for interleaving,
and observing a disposable native startup transition.

## Ordinary zip output and installed VM handlers

The two-argument script call defaults to zip output. The worker calls
`0x140065db0` with a null password and adds `dump.txt` through memory-input
kind 3. The zip implementation contains an encryption branch that seeds a
stack-local generator and draws twelve bytes; the null password excludes that
branch here. Do not add those twelve draws to the campaign generator.

The header/directory writers call `0x140065a50`, which forwards to the concrete
output stream. Compression installs `0x140065ba0` for input and `0x140065a20`
for output. Input comes from the dump buffer; its file-read and owned-stream
destructor branches are excluded. Output uses the same WinFileStream as the
text branch. Seeking resolves through vtable offset 32 to `0x140013990`, then
offset 40 to `0x140013b20` (SetFilePointerEx). Zip timestamps read the wall
clock; this changes archive bytes, not the game generator. The source-derived
game RNG draw count for this ordinary zip-output path is zero. This does not
certify the surrounding dump worker, diagnostic error paths, or scheduling.

`python research/verify_startup_dump_zip_v1.py` checks the retained arguments,
guards and callback assignments and classifies 135 indirect sites from the
earlier graph. Its report is
`test-output/startup-dump-zip-v1-verification.json`.

The main shell constructor installs ScriptShell2 at `0x14058e0a8` and its
MessageSink2 at `0x140596270`. Shell offset 48 is `0x140190f60`, which formats
a diagnostic through `0x140190e00` and `0x14018e8c0`; sink offset 16 is
`0x1403760d0`. The latter can request an error dump through `0x140338130`.
These identified targets replace the previously unknown main-shell dispatch,
but their complete continuations and other context types still need auditing.

Two identical live read-only metadata probes confirm those exact installed
shell/sink targets. They observe six registered contexts, all sharing the main
shell, with zero entries in their offset-168 collections; the shell watch count
is zero. The barrier callback is null and suspension/acknowledgement flags are
clear. The native generator remains at index 158136, cursor 264 throughout both
probes. These are idle-entry observations, not guarantees about callbacks or
frames created during startup. The per-context field labeled `vtable` in the
raw probe is an offset-0 pointer; it is not used to infer callable targets.

The probe source is `research/probe_startup_vm_v1.py`. It verifies the process's
binary hash, requests only process-query/read rights, bounds all reads, and
never invokes game code. Captures and checks are retained under
`test-output/startup-vm-v1-*`.

## Resume scheduling and linked frames

The completion callback's disassembly confirms it calls only `0x140190610`
and `0x1401a7ba0`, then returns. The linked-frame scheduler is
`0x1401ac1b0`, reached from the main update at `0x1400d2890`. It traverses
contexts in their stored order and linked frames from the head at context
offset 40. A frame's linked-list node is at offset 64; its next pointer is at
node offset 16. This is separate from the offset-168 import collection.

The scheduler's first interpreter pass excludes finished frames (flag 1),
slice-owned frames (offset 24), running frames (flag `0x100000`), frames with
a continuation at offset 192, and pending frames (flag 4). On dispatch it sets
the running bit, clears mask `0x00400002`, invokes `0x1401a8440`, and clears
the running bit. A later drain pass also excludes mask `0x36` and waits for
flag-8 timer deadlines. It repeats eligible work across contexts. These tests
govern interpreter calls; they do not predict what the called scripts do.

The main update dispatches named `refresh` handlers before this scheduler.
Consequently even an idle entry with no eligible linked frames does not prove
that no work can be created before the resumed startup script executes.
The dump completion's flag transition alone is insufficient to infer ordering
against those handlers.

Two identical live scheduler probes find three retained linked frames across
the same six contexts, while every offset-168 import collection remains empty.
All three frames have flags `0x00800001`: the finished bit is set and none is
eligible for either interpreter pass. The generator stays at index 158136.
This strengthens the idle baseline without claiming that startup-created
frames, timers or refresh handlers are already modeled.

Run `python research/verify_startup_scheduler_v1.py` to check the retained
native ordering, the linked-frame observations, source hashes and unchanged
campaign file. The read-only probe is
`research/probe_startup_scheduler_v1.py`; its captures and report use the
`test-output/startup-scheduler-v1-*` prefix. Runtime product code is unchanged.

## Live refresh targets and music selection

Live capture identifies the application refresh module as `script/ui/init.script`.
Its `refresh` calls crowd noise, music, TV chat, and keyboard-input updates in
that order. The global module has no named refresh handler, and the current
active-window module pointer is null. All six captured modules have their
initializer bit set. These facts apply to this planning entry; startup may
replace modules or create new ones.

The actual imported modules and bytecode were copied read-only and hashed in
`test-output/startup-refresh-v4-live-capture.json`. Every captured module uses
the same execution context as the campaign generator. Crowd noise explicitly
passes `globals.noise_rgen` to its random selection. Automatic music selection
instead calls one-argument `intrnd(22)`. The native implementation at
`0x1401c18f0` draws from the execution-context generator at offset 200 and
uses an exclusive upper bound: it multiplies the raw word by 22, then takes
the upper 32 bits.

Music selection alternates groups `a` and `b`, chooses a track numbered 00–21,
and retries while its candidate is in the recent history. Successful selection
appends to history and keeps the latest ten entries. Consequently an automatic
track change can consume more than one campaign roll. `music.update` can call
this selection after its audio/blender timer finishes. This is a concrete
timing-dependent global RNG consumer, not proof that it caused the previously
observed eight-word advance.

The captured music state is active with repeat mode off; crowd noise is hidden
with no pending start/next event, and TV chat has no connection in progress.
The complete native generator buffer matches the earlier planning snapshot by
hash, at index 158136. Conditional on the next relevant operation being an
automatic music change, the corrected selection replay chooses `musicb_16`
using one word and leaves the generator at index 158137. This matches a later
native before/after observation, including the complete generator and history.
The timing of that change is not predicted.

`startup_rng::automatic_music_choice` now models this conditional selection
step with an explicit draw budget. If the budget ends during rejection, it
returns the exact consumed prefix and no selected track. It does not run audio,
choose when a timer fires, or enable scheduled kickoff prediction. Its only
caller is the research example `verify_startup_music`.

The corrected independent old-MT/native-rule oracle matches all generator
states, histories and selections in 1,722 cases, including every integer-bin
midpoint, exclusive bounds, rejection, partial prefixes, and buffer twists.
Two invalid bound cases are rejected. Four existing startup RNG tests also
pass. Evidence is in `test-output/startup-refresh-music-v2-verification.json`;
rerunning the
research runner requires a fresh output prefix because its artifacts are
immutable. Next account for audio timing and the other refresh/native calls,
then compose startup projection and validate an observed native transition.

### Native validation corrected the first music model

The v1 model and its 1,727-case oracle both used the wrong 23-bucket rule.
Their agreement did not establish native parity. Its predeclared prediction
was `musicb_17`; native history instead recorded `musicb_16`, while the complete
one-word generator advance matched. The failed v1 prediction and raw captures
remain retained as rejected evidence.

The cause was an incorrect interpretation of the registration descriptor's
layout: its callable pointer is 16 bytes before its name. The `IntRnd` name at
`0x140622030` belongs to `0x1401c18f0`, not the subsequent `RoundRnd` at
`0x1401c1960`. The explicit-generator IntRnd binding similarly points to
`0x14036eef0`; both IntRnd variants are exclusive. The v2 native evidence
retains these exact name/pointer pairs. The backend helper and oracle are
corrected, and v1 must not be used to certify the selection rule.

### Music timer observations

The native blender advances double-precision position toward its target using
the supplied time delta and speed (`0x14015d540`). Its `finished` getter
(`0x14015dc60`) returns false for loop/blink modes and otherwise checks exact
position/target equality. The observed music timer uses speed 1 with loop and
blink disabled.

One bounded interval observed its position advance from about 42.39 to 83.03
while the campaign generator stayed at index 158136. A later snapshot recorded
the completed track change and index 158137. That edge occurred between the
two observation windows; it was not continuously sampled. The corrected model
matches that native outcome, but was corrected after observing it.

A fresh corrected prediction (`musica_19`, one word) was then declared before
a separate 60-second observation. Its timer stayed at 89.141 throughout, and
no track/RNG transition occurred. This is a completed observation with no
event, not a failed choice prediction or an active background job. It also
shows why wall-clock elapsed time alone cannot schedule the callback.
Fresh prospective music transition validation and a composed native kickoff
prediction remain outstanding. These music observation helpers use read-only
process access and did not start a match or change settings.

### Disposable native match capture

A later experiment cloned the verified original campaign into previously absent
slot `dlc3_single_2`, loaded it through the native slot UI, and entered its
scheduled match. The original slot 1 campaign and its `.old` and `.r` files
remained byte-identical. Native slot switching changed the shared profile cfg
and old files; the seven original files are backed up under
`test-output/native-parity-kickoff-slot-v1-campaign-backup`. Do not restore those
shared files while the game is running.

Two complete captures agree at minute six, after the AI's opening turn and
before any human gameplay input. They are continuation checkpoints, not pure
kickoff snapshots. The native replay retains three action-apply records
(IDs 8, 22, 13) and seed 26317, but no complete kickoff snapshot.

`research/verify_native_kickoff_slot_v1.py` verifies that advancing the complete
initial campaign generator by 119 words yields the captured post generator.
Exactly one word in that interval has high 16 bits equal to the native action
seed: the word at index 158189. Initializing seed 26317 and advancing six words
matches the entire primary buffer; its first word yields private AI seed 26224,
whose complete buffer matches after 1,018 words. This establishes RNG
consistency and seed alignment, not complete consuming-callback accounting or
opening-action physics parity. The 60-second journal contains only 15 grouped
edges and ends before the final captured campaign index; sampled frame stacks
must not be treated as exact RNG-call attribution.

The packet-preserving research helper `forecast_captured_native_reply` then
declared a legal kickoff pass (Labojko to Andrzejczak), End Turn, and the native
AI reply before those gameplay inputs were made. Native AI performed the
predicted tackle, pass, and unsuccessful precision shot, reaching minute 14.
`test-output/native-kickoff-slot-v1-reply-c-comparison.json` reports zero
mechanical differences, including all three generators and retained campaign
rosters. Four raw differences fall within the existing selected-input/display
cache exclusions; no new exclusions were added for this experiment. The
ordered native trace is retained alongside the comparison. This is one
prospectively checked continuation, not a composed startup prediction. The game
remains loaded on disposable slot 2 at that checkpoint; the original campaign
has not been restored because its own save files remain unchanged.

### Match-selection UI before campaign startup

The captured `match_select` script distinguishes opening the setup dialog from
pressing Play. `show_campaign` calls `setup_matchInfo`, then `show` selects a
field player and an animation for each physical team. Pressing Play calls
`setup_matchInfo` again before checking field roles and dispatching the campaign
handler. A planning-screen generator must therefore account for this UI route;
it cannot be passed directly to the later campaign startup prefix.

The installed bytecode is retained in
`test-output/startup-preseed-ui-v1-source-index.json`. Its `get_rand_anim`
unconditionally calls `randomSequence(3)`, `rnd(0.5)`, and
`randomSequence(4)`, consuming eight words per invocation. The existing sequence
primitive generates one float key per item and sorts stably. The numeric native
overload and its literal registration slots are retained in
`research/startup-preseed-ui-v4-native-sequence-evidence.json`.

`startup_rng::match_intro_random_inputs` replays just these random inputs:
pose order, greeting fraction, movement order, raw words, and complete resulting
generator. It does not select a portrait, exclude the other portrait's choices,
format an animation, schedule a callback, or certify native texture operations.
The research verifier matches an independent oracle in 41 cases, including
twists, tied keys, and the two observed entry streams. The journal advances
158167–158175 and 158176–158184 correspond to the eight-word blocks; one sampled
frame is at `show`'s return from `get_rand_anim`, and the other has no retained
frame. This corroborates counts, not prospective rendered-choice parity.

A later read of retained setup data yielded zero animation vectors and no
decoded portrait identities. It cannot establish the original choices or their
clearing semantics. The phase's native logo/render callbacks, adjacent single
draws, and refresh interleaving remain outside this replay; do not replace those
unknowns with a fixed draw offset. Product scheduled-match prediction is still
disabled.

### Composed random blocks while opening match selection

`match_preparing.on_button_select` calls `setup_matchInfo` for its legionary
checks before invoking `handler_match`. The handler reaches
`match_select.show_campaign`, which calls `setup_matchInfo` again. This second
weather invocation explains the extra draw that was previously unaccounted for
in the setup-dialog interval. The installed preparation script and extraction
are retained under `test-output/startup-preseed-ui-v10-match_preparing.*`.

`startup_rng::match_selection_blocks` composes these two weather calls, then
each physical team's portrait selection and eight-roll animation block. The
caller supplies eligible on-field non-goalkeepers in native roster order. For
the recorded July fixture, the explicit source blocks consume 20 words and
advance 158164 to 158184, matching the journal interval without padding. Under
the declared candidate order the resulting portrait IDs are 11 and 109
(Durdov and Andrzejczak); those selections were not independently captured.

The independent installed-weather-table/MT oracle matches complete random-block
outputs in 145 cases, and two invalid candidate bounds are rejected. Four
startup RNG tests pass. These are posthoc source/block checks, not prospective
UI execution parity. The local face-generator constructor was already audited
as consuming zero campaign words, so it must not be added as a guessed extra
roll. Native rendering, interleaved refresh callbacks, and the earlier return
from formation remain outside this composition. Keep scheduled-match prediction
disabled until the complete event path is verified.

### Formation return through the recorded action seed

The live `link_back.formation` window points to a main campaign script with
`screen_show` and no `screen_restore` function. Its compiled resource was copied
twice identically through read-only process access and retained under
`test-output/startup-formation-return-v6-live-back.*`. The earlier hypothesis of
an invoked restore hook is rejected for that captured target.

Raw navigation instructions evaluate `back.show` before looking for the optional
restore hook. The pseudocode helper omits that unused property read; therefore
its abbreviated output must not be used to claim that only the optional hook
can run. The campaign `screen_show` calls `view.load_play_mode`; its ordinary
same-day fixture branch calls `load2` (one `setup_matchInfo`), then re-shows an
already visible preparation dialog (a second `setup_matchInfo`). These are the
two explicit weather blocks consistent with the journal's 158162–158164 edges.
Native property/getter dispatch and all side callbacks remain separate audit
obligations.

The research example `verify_formation_seed_blocks` composes the declared route:
those two weather blocks, the 20-word match-selection blocks, the Play-button
fixture check, controlled-club save-preview ordering, campaign weather and
home-AI motivation, then action seeding. It requires the ordinary away-human
route, visible preparation dialog, matching weather inputs and save guards;
these guards are supplied research facts rather than a complete entry producer.

On the recorded journal entry at 158162 the explicit source blocks consume 28
words and produce seed 26317 at generator index 158190. This matches the native
replay seed. Initializing that seed and advancing six words also matches the
complete captured primary buffer, and the campaign buffer continuation remains
consistent. The original planning snapshot at 158160 is earlier and must not
be silently substituted for this entry.

The independent oracle matches all random blocks and complete generators in 33
cases, including twists and one/two controlled-club lists. This is a posthoc
source-block composition, not prospective native callback/scheduler parity.
See `test-output/startup-formation-seed-blocks-v1-verification.json`. The helper
is research-only; it does not enable product scheduled-match prediction.

### Fresh prospective attempt: rejected stale entry

The game was closed natively, disposable slot 2's files/profile state were
preserved, and slot 2 was explicitly reloaded. A newly built planning reader
captured the formation screen. A separate read-only guard capture confirmed
slot 2, unlocked saving, debug off, campaign not dirty, one-chance on, hotseat
off, AI motivation on, and controlled clubs `[0]`. `saveGame_icon` explicitly
passes delay zero, so the configured save-delay duration does not bypass that
save callback. The fresh fixture was the ordinary amateur round-zero away-human
fixture. Candidate rows were derived in saved roster order.

`native-prospective-v1-declaration.json` recorded seed **43251** from entry index
24 before any startup input. The declared Back / To the Match / Play sequence
was executed without a lineup or motivation change. Native replay recorded
**61728** instead. This attempt failed and must remain rejected.

The journal started at index 25, already one word after the declaration's entry.
The entire initial journal buffer equals the declared generator advanced by
one word; the cause of that unrecorded transition is not observed. It must not
be attributed to music solely from the draw count. Starting the same explicit
source blocks at the later journal entry yields native seed 61728 at index 53.
That diagnosis is posthoc and does not replace the failed declaration.

The full captured primary buffer and campaign continuation are internally
consistent with the native seed. The journal and raw captures remain retained;
`research/verify_native_seed_prediction_v1.py` reproduces the failed comparison
and staleness check. The next attempt must arm recording before the fresh entry
capture/declaration, retaining any later invalidation as failure rather than
silently shifting the prediction.

The earlier conditional portrait labels (Durdov / Andrzejczak) used match-field
ID order rather than saved roster order. They never established native portrait
parity and should not be used as such. The new captured candidate order, replayed
posthoc from the journal entry, gives Kopacz / Labojko, matching the visible
native setup dialog. The stale original prediction still failed overall.
Product scheduled-match prediction remains disabled. The game is now in the
new disposable match at minute six before human gameplay input; the original
slot 1 campaign files remain protected. The first capture caught minute four
while the AI was still executing; later captures b/c agree exactly at the
settled minute-six checkpoint. The seed mismatch is present in both phases.

### Recorded prospective retry: one ordinary route passed

For `native-prospective-v2`, slot 2 was reloaded and the 90-second read-only
journal was armed before the planning and guard captures. The recorder's start
message was checked before capture. The declaration at generator index 22
predicted action seed **32082**, with the seed step ending at index 50. Back /
To the Match / Play was then executed, without lineup, kit, or motivation edits.

Native replay recorded **32082**. Both journal and declaration start at index
22 with the same complete generator. The native seed value corresponds uniquely
to word index 49 in the checked stream, exactly the modeled seed position. The
complete captured primary buffer agrees with initialization from the predicted
seed and its observed six draws. The declared candidate roster order also
produces Masoero / Wołkowicz, matching the visible native setup dialog.

`research/verify_native_seed_prediction_v2.py native-prospective-v2 native-intro-b`
reproduces the prospective result. The first reader attempt occurred before
match values were initialized and returned `Expected a numeric match value`;
its failed output remains retained. Captures b/c are the later settled
checkpoints and agree exactly at minute six, before human gameplay input.

This validates action-seed prediction for one observed ordinary away-human
fixture and UI route. It does not certify other competition, ownership, save,
notification, manager, or timing branches. In particular the earlier stale-entry
failure remains material: recording must precede capture, and an entry change
must invalidate advice rather than silently adjust a declared seed.

After action seeding, the captured campaign generator advances a further 91
words to index 141. Its complete buffer remains consistent with the predicted
seed-stage output, but those later callbacks are not thereby modeled. The
journal groups are 50–51, 51–78, 78–81, 81–140, and 140–141. Their source
accounting and complete kickoff-state reconstruction remain separate work.
The packaged advisor still uses its explicit virtual kickoff; product scheduled
prediction is not enabled by this research test.

### Spectator background random inputs

The journal's 81–140 interval occurs near stadium model setup, but the installed
`ui/tactic/stadium2.script` contains no direct RNG builtins. Its caller
`ui/tactic/tactic.load_weather` first calls `reset_bg_image`; that function has
the explicit spectator RNG block. The complete extracted sources and raw-opcode
inventory are retained under `test-output/startup-stadium-v1-*`,
`startup-stadium-v2-ui-*`, and `startup-stadium-v3-background-source.txt`.
The nearby sampled stadium frame is not instruction-level RNG attribution.

`reset_bg_image` always samples density, even if `stadiumSeats` replaces it.
A cup final samples two team-colour values and forces full density. Each fan
group then samples its team colour and each `c` head sprite samples a skin
variant. After all groups, every head receives a visibility key. Consequently
the explicit count is `1 + 2*cup_final + groups + 2*heads`, rather than a fixed
59-word offset. Colour masks and other sprite types add no direct skin roll.

`startup_stadium::replay` accepts ordered descriptor head counts and returns
these random inputs, effective density, requested visible count, raw words, and
complete generator. It does not apply textures, native `sort()`, or rendering.
The independent oracle passes 484 cases across modes, densities, cup finals,
empty/tied inputs, descriptor bounds, and buffer twists; six invalid bounds are
rejected. No product caller is enabled.

For supplied groups `[14,14]`, the source block consumes 59 words and advances
the recorded entry from 81 to 140. This is conditional: live inspection confirms
two named background fan groups and 14 visible fan positions, but it does not
independently establish 28 descriptor heads or their distribution. The inspected
`bg_fan` collection contains 35 UI handles, with texture flags unset and no bound
texture resource at the audited fields. Those 35 handles are not a head count;
the reason their sprite identities are unavailable is not established.

Native image lookup/descriptor evidence is retained in
`research/startup-stadium-v1-native-desc-evidence.json` through
`startup-stadium-v3-native-image-evidence.json`. The read-only capture
`startup-stadium-v1-native-assets.json` and its producer remain retained, but
their null sprite identities cannot certify the missing descriptor input.
Resolve asset metadata (or capture it during the actual background setup)
before composing this block into a complete startup prediction.

### Installed spectator descriptors resolved

The missing descriptor input is now independently extracted from installed
`.i000` files. The native ImageInfo loader appends `.i000` to the logical package
name; the relevant files live under `data/graphics/ui`, outside `data/script.c000`.
The decoder follows the retained native `ImageInfo.Desc` layout: 168-byte image
records, 144-byte composite-child records, relative string tables, and external
package/image references. It bounds every read and rejects ambiguous selected
composite names. Unselected duplicate image names are permitted by the format.

`research/extract_stadium_fan_descriptors_v1.py` extracts 34 background layouts
from five package files and hashes every source package. It never uses observed
RNG counts to select a head count. For `s02.summer`, the background child order
matches the complete live `bg_image` order. Its fan groups are `fan1`, then
`fan0`, both from `graphics/ui/tactic_bg/s01`; each contains 14 `c` head sprites
in descriptor order. Their interspersed `m` mask sprites consume no skin roll.
This resolves the earlier conditional `[14,14]` input independently.

The verified data is bundled as `src-tauri/data/startup_stadium_assets.json`.
`startup_stadium::Input::for_asset` supplies the ordered counts for a known
stock background; unknown assets return an error. Callers must bind the
installed package hashes and modification state before using stock descriptors
as native facts. Modded-resource resolution is not certified by this producer.

The independent oracle passes 137 asset-backed replay cases across all 34
backgrounds and buffer twists, and rejects an unknown asset. On the captured
background entry, source-derived replay now advances 81–140 with exactly 59
words and 14 visible fans. One later fixture-weather word produces the complete
observed campaign buffer at index 141. This is an isolated background/stream
comparison, not a new prospective full-startup test; native colour/skin variants,
native sort/rendering, and complete kickoff-state reconstruction remain open.
Evidence is retained under `test-output/startup-stadium-assets-v1-*`.

### Save-preview controlled-club ordering

The Play handler's one-chance save branch calls `globals.saveGame_icon` before
creating the campaign preparation slice. The extracted `single.do_play` body
is retained in `test-output/startup-preseed-ui-v6-single.txt`; the later call to
`setup_matchInfo` in that function occurs after the preparation slice finishes,
not before the save. Do not use it to explain the save-time edge.

`globals.saveGame` calls `def/region/demo_team.extract` before
`def/region/demo_coach.extract` when its campaign guards hold. The first
statement in `demo_team.extract` is
`randomSequence(def/campaign/campaign.play_team)`, whose first club supplies
the preview. A singleton still consumes one word. That explicit source consumer
is consistent with the recorded 158185–158186 edge sampled later in the coach
preview. A sampled render frame alone does not establish that rendering caused
the advance.

`startup_rng::demo_team_order` replays this ordered-club random block using an
explicit nonempty controlled-club list. It preserves duplicates and stable
ordering for tied keys, and returns the raw words and complete generator. Its
research verifier passes 63 cases and rejects empty/oversized lists. The recorded
entry stream is included as a conditional singleton case; the native club order
was not separately captured. The helper does not decide whether the save guards
hold, supply missing campaign ownership facts, or replay the remaining preview,
serialization, rendering, and scheduling callbacks. Its only caller is the
research harness, and scheduled-match prediction remains disabled.

### Composed post-seed random blocks

`examples/verify_postseed_blocks.rs` now composes the explicit ordinary-route
callbacks from the post-action-seed global generator: winter kit, banner
preparation, referee appearance, asset-backed spectator setup, and the later
`single.do_play` fixture-weather callback. Each stage receives the previous
stage's complete generator and reports its raw words and boundary. There is no
fixed-count padding. Referee overrides, cup colours, stadium descriptors and
weather definitions can change the resulting count.

`research/verify_postseed_blocks_v1.py` passes 307 complete-output oracle
comparisons across all 34 stock backgrounds, buffer twists, alternate referee
profiles, kits, banner settings, cup finals and weather inputs. Three invalid
inputs are rejected. Successful evidence is under `postseed-blocks-v2-*`;
the retained v1 declaration records an initial verifier adapter failure that
passed a mapping to the referee oracle where ordered face rows were required.
The engine did not change to resolve that harness error.

For the previously recorded native match, the composed intervals are
50–51, 51–78, 78–81, 81–140 and 140–141. The full final campaign generator and
all four retained banner sequences agree. A new read-only, repeated native
capture observes an empty resolved referee modification table and English
language. Banner systemInfo was not independently captured: the stock banner
input matches the observed sequence containing 5; the alternate mod sequence
uses 6 instead. These are retrospective comparisons with post-start context,
not a prospective certification of route guards or configuration freshness.

The research executable does not reconstruct the complete field/private
kickoff State, replay the opening AI, certify rendering or scheduler callbacks,
or enable scheduled-match prediction. Those boundaries remain explicit.

### Planning-derived opening comparison

`examples/verify_planning_opening.rs` builds a fresh field from the retained
planning overlay and original same-day save backup, then executes the native AI.
Its explicit research inputs are action seed 32082 and the composed post-seed
campaign generator. It does not borrow the observed minute-six field or AI
continuation. The diagnostic rejects stored kickoff talks and is restricted to
the ordinary amateur opener with zero selection chances audited separately.

The first run (`planning-opening-v1-*`) reproduces pass, movement and precision
shot, reaches the human turn, and matches all three generators, the balanced
history and the entire native AI snapshot. Full-state parity fails with 2,059
reported differences. The strict existing comparator and its exclusions are
unchanged. Differences include counters, retained appearance/tree containers,
campaign roster fields, statistics defaults, warning provenance and replacement
initialization. Matching opening actions does not close those differences.

One real rule defect is independently established: the save adapter hardcoded
three substitutions, while `field_changes.initReplacement` reads
`param.changes.num`, which is five in the installed table and both observed
teams. Campaign-context initialization now reads the extracted native quota.
Context-free historical exhibitions keep their explicit three-substitution
contract. Source and installed-archive checks are retained under
`planning-opening-quota-v1-*`. This changes the resources available to future
substitution/energy planning; it is not merely comparison normalization.

The subsequent `planning-opening-v3-*` comparison reduces the same strict
difference count to 192 (240 raw). Save-backed initialization now uses the live
campaign-player projection, retaining source member order, appearance, complete
development fields and other campaign metadata; the cyclic loan ownership graph
remains excluded. It initializes all eight captured team counters, as established
by `field_team.create_team` and `setup_team_finish`, and preserves the native
`initReplacement` member order. Both complete counter records now match.
The opening actions, three generators, balanced history and entire native AI
snapshot remain exact. The 1,284 library tests pass, with two ignored.

Remaining differences are retained, including schema-table versus object
provenance/defaults, statistics templates, penalty-statistic startup binding,
team-field ordering and explicit virtual-input warning provenance. The comparator
has no new exclusions, full-state equivalence remains false, and no shipped
preview or scheduled-prediction claim follows from this diagnostic.

The updated raw-save adapter also passes the retained all-club startup audit:
8,264 cases across 2,066 clubs, each paired with the fixed reference club in
both controller roles and home/away orientations, with zero failures. Source
save/session bytes remain unchanged. Evidence is under
`planning-init-v1-raw-full-*`. This covers startup readiness and generator/
controller checks, not all pairwise matchups or completed-match behavior.

### Native result-statistics schema defaults

`capture_result_stat_template_v1.py` independently reads the schema pointer
behind each native `man_stat` typed array. It reads declared defaults rather
than earned array elements, requires all 15 defaults to be null, checks both
schemas agree, and repeats the read without changing the global generator.
The captured schema also matches both templates in the earlier native packet.
The packaged `match-result-statistics.json` retains that capture's hash.

Fresh save-derived rosters now use this typed template for initial statistics
and later array growth, replacing empty mutable objects. Native field ordering,
null defaults and the declared-field mutation restriction are retained.
`planning-opening-v4-*` reproduces both complete per-player statistics arrays
and templates exactly. The strict comparison now reports 98 remaining
differences (146 raw), with unchanged opening actions, three generators,
balanced history and complete native AI snapshot. The 1,284 library tests pass,
with two ignored. No comparator exclusions were added; full-state equivalence
and scheduled prediction remain unverified.

The rebuilt raw-save startup audit also passes all 8,264 club/controller/
orientation cases with zero failures and unchanged source bytes. Evidence is
under `result-stat-template-v1-raw-full-*`; no full matches were executed by
that audit.

### Campaign-owned penalty history

Fresh campaign fixtures now bind `campaign.penalti_stat` only to the actual
campaign player club, matching the native reader's club-identity test. Other
clubs and context-free exhibitions carry known absence rather than synthetic
empty histories. Physical home/away orientation does not change ownership.

`capture_penalty_history_schema_v1.py` reads the seven declared schema defaults
directly from the running campaign's typed history, twice without changing the
global stream. The independent save decoder confirms the saved packed schema's
field order. `penalty-history.json` packages those null defaults with the capture
hash. Packed values override those defaults; ordinary object histories retain
their object identity. Known history vectors must contain six finite,
nonnegative counters. Unknown packed schemas fail rather than inventing defaults.

`verify_campaign_penalty_history` checks 22 real-save/in-memory cases, including
nonzero vectors in every declared field, club isolation, null history, ordinary
object history and rejection of malformed counters/noncollections. Source bytes
remain unchanged. The 1,284 library tests pass, with two ignored.

`planning-opening-v5-*` reproduces both complete native penalty-history bindings,
all earned player-stat rows and the existing exact action/RNG/AI results. Strict
differences fall from 98 to 95 (143 raw). Schema provenance, team-field ordering
and warning provenance remain unresolved. This retrospective fixture diagnostic
does not enable scheduled prediction or rebuild the shipped preview.

The rebuilt raw-save auditor passes all 8,264 club/controller/orientation
startup cases with zero failures and unchanged source bytes. Evidence is under
`penalty-history-v1-raw-full-*`; this audit executes no full matches.

### Typed planning-overlay transport and cache identity

The planning encoder now records which emitted map records came from native
schema tables. That provenance stays in the Rust-owned in-memory Session;
GameData bytes and source save files are unchanged. `session_value` restores
table identity recursively before squad/manager initialization. Ordinary
objects remain ordinary objects, and ordinary save sessions retain their fast
decode path. No type is inferred from matching field names.

Bound Session fingerprints include the ordered set of table record IDs in a
separate hash domain. `verify_planning_table_transport` demonstrates that equal
GameData payloads with different native table provenance have different cache
identities, repeated bindings are stable, and reloading the bytes alone does not
pretend to retain capture-only provenance. Source save/session bytes and the
original fingerprint remain unchanged.

The save-backed team-field projection also follows saved member order, matching
the native reader's iteration rather than a hardcoded whitelist order.
`planning-opening-v6-*` reduces strict differences from 95 to six (54 raw),
while preserving opening actions, all three generators, balanced history,
earned statistics, penalty histories and the entire AI snapshot. The six
reported differences remain explicit: two empty nation-definition namespace
kinds, one missing human formation-backup field, and three warning-list
differences caused by the research virtual-initialization provenance. The
comparator is unchanged; this remains a retrospective diagnostic, not complete
scheduled initialization or product prediction.

The rebuilt raw-save startup audit passes all 8,264 club/controller/orientation
cases with zero failures and unchanged source bytes. Evidence is under
`planning-tables-v1-raw-full-*`; no full games were executed by that audit.
The 1,284 library tests also pass, with two ignored.

### Nation namespace and retained formation backup

The stock `nation_skill_def` table is empty, and a fresh build-guarded runtime
read confirms that the resolved import is an empty **table**, not a mutable
object. The save-backed reload namespace now preserves that identity. Installed
table/script checks and the independent live observation are retained under
`namespace-backup-v1-*`; other mod configurations are not certified by this read.

Planning captures and save-backed team projections now retain an existing
`formation_backup`. They do not invent a new backup at kickoff. Source
`init_team.backup_formation` also preserves multi-option class backups, and
`playNextMatch` calls it conditionally for hotseat; a synthetic unconditional
call would therefore be wrong for the observed ordinary route.

The original planning capture omitted `formation_backup`, and the original save
backup predates its creation. For the retrospective diagnostic only,
`prepare_namespace_backup_v1.py` freezes the disposable campaign's autosave and
recovers the existing backup from that independent save data. Its 18 positions
agree with the declared no-edit planning fixture. A separate augmented capture
and provenance manifest retain the added field; the original capture and failed/
partial comparisons are unchanged. This is not a fresh prospective capture and
does not import a post-match field from the observed tactical checkpoint.

`planning-opening-v7-*` now matches all gameplay-bearing fields covered by the
existing comparator, after its previously audited input/display-cache exclusions.
The remaining three strict differences are warning-list provenance: research
initialization retains its explicit virtual-input notices, while the native
capture has only the two play-specific override notices. Raw differences remain
51, including those existing presentation/cache differences. The strict
equivalence flag stays false; no new exclusions or warning removal were used.
This is one retrospectively reconstructed opening, not complete scheduled-match
prediction or whole-match validation. The equal-payload/typed-cache transport
regression also passes with the augmented capture.

The 1,284 library tests pass, with two ignored, and all 8,264 rebuilt raw-save
startup cases pass with zero failures and unchanged source bytes. The latter
audit executes no full matches; evidence is under `namespace-backup-v1-raw-full-*`.

### Explicit initialized-stream field construction

`InitializedKickoff::from_action_seed` derives the fresh primary/private-AI pair
and retains an explicit complete campaign generator supplied by the caller.
`prepare_observed_initialized_match` consumes those inputs before field
population. The research opening runner no longer creates a dummy campaign
seed or replaces its generator after initialization. Ordinary virtual seeded
constructors retain their existing behavior and notices.

The supported field-population path has one human controller and no inherited
kickoff talks. Season-start preparation, hotseat and inherited talks are rejected;
global consumption during field population also fails. The caller must compose
the actual global startup callbacks and establish freshness. This primitive
does not select/pay for talks, attach a later manager continuation, or certify
an executable full-match scheduled-prediction pipeline. Managed source boundaries
and advisor integration remain separate required work.

Research provenance remains in the result envelope, where callback/freshness
certification and product prediction are explicitly false. The new initializer
does not generate virtual-fixture warning strings for explicit initialized
streams; no warnings are cleared afterward. `planning-opening-v8-*` now has
zero mechanical differences under the unchanged comparator, with 48 raw
differences confined to its existing input/display-cache exclusions. This still
uses the explicitly retrospective augmented fixture; it is not a new prospective
native observation or proof of a complete initial VM state before the opening.

`verify_initialized_streams` passes 21 real-save regression cases: both physical
orientations, zero/max action seeds, preserved nonzero global offsets, legacy
field mechanics, invalid generator data and unsupported boundary rejection.
Source bytes remain unchanged. The final 1,284 library tests pass, with two
ignored. Raw startup factories were not changed or re-audited in this step; their
previous 8,264-case evidence remains separately scoped.

### Fresh prospective opening: stale entry and gameplay corrections

`fresh-opening-v1-*` retains a new unaugmented planning capture with its actual
formation backup. The recorder was armed first; the planning/guard entry is
global index 27. Before native Play, the declaration predicts action seed 29273,
the complete postseed stream and AI opening. Native instead uses 41382. Two
settled native captures agree at the first human turn, minute four. The initial
tactical read caught an in-progress transition and failed; its empty output is
retained separately from those settled captures.

The full-buffer journal establishes one 27–28 edge after declaration and before
the Back handler's two weather edges. The model's expected seed word is 54;
the observed seed uniquely identifies word 55. The remaining source blocks and
postseed callbacks account for the resulting stream, but the earlier extra
consumer is not attributed from empty/nearby frames. This prospective attempt
failed. Neither the declaration nor its predicted opening is replaced.

An explicitly posthoc diagnostic using the observed seed location isolated two
gameplay differences. Initial `setup_team` does not materialize result-stat rows;
the later `load_replace` path does. Initial field construction now uses a separate
cohort entry point and leaves the fresh typed array empty, while reload keeps
its existing row materialization. Already materialized pristine preparation
rows remain intact when regenerating a retained plan. An initial prototype
cleared them and failed eight opponent-preservation tests; that prototype and
test log remain retained. The corrected library suite passes all 1,284 tests,
with two ignored.

The second difference was assist lineage: a displayed dribble into an occupied
square dispatches native `action_evade`, which clears the stored pass chain.
The shared movement kernel now distinguishes it from ordinary `action_move_ball`.
The fixed posthoc comparison matches both the fresh failed-evade/no-goal opening
and the retained scored opening, with zero mechanical differences under the
unchanged comparator and 48 existing raw input/display-cache differences each.
These successes do not convert the failed prospective forecast into a pass.

`guard_fresh_opening_entry_v1.py` checks the full current global generator against
the declared before-Back, before-To-Match or before-Play boundary, and rejects
any mismatch before the next input. Replaying the recorded idle word proves
that the stale before-Back state is rejected. This is a current-boundary guard,
not certification that a later timer or host callback cannot intervene.
The disposable game remains at its first human decision, with no human match
action taken. Original slot-one files remain protected; shared profile restoration
is still pending until the disposable game is safely closed.

The final corrected raw startup audit also passes all 8,264 cases across 2,066
clubs and both orientations/roles, with the source save unchanged. This checks
initialization only; it executes no full matches and does not certify RNG timing.

### Capture callback state with the entry boundary

The subsequent read-only refresh probe found the same campaign context at index
147, music inactive during the disposable match, and history ending in
`musica_15`, `musicb_19`, `musica_20`. Given the inferred first two history
entries, the previously verified conditional music selector consumes exactly
the idle word at index 27 and chooses `musica_20`, reaching index 28. This is
compatible with a music transition, but does not prove attribution: the history
before the idle edge was not captured. The original failed forecast remains
failed. See `idle-rng-v2-verification.json` for the explicit posthoc hypothesis.

Future setup-fact and UI-boundary captures now include music history, active/
start/repeat flags, and the native blender state, bound to verified application
and music resource hashes. The reader compares callback metadata twice and the
complete campaign generator before/after, retries bounded concurrent changes,
and rejects unsupported resources. Eight focused checks exercise torn RNG,
history and timer reads, unsupported resources, and declaration freshness gates.
A live read rejects the obsolete index-27 declaration against the current
index-147 match without game input or process writes.

The prospective opening producer now requires a coherent refresh capture at
the same full generator as the planning capture and uses the corrected frozen
opening verifier (hash checked against its retained declaration). It records
the required before-Back, before-To-Match and before-Play checks. The earlier
producer would otherwise still use the verifier with the two gameplay bugs.
These checks do not certify future callbacks between a read and an input;
timer scheduling, a fresh guarded route and later manager continuation remain
unverified. Product scheduled prediction remains disabled.

### Fresh guarded opening: prospective success and observer correction

`guarded-opening-v2` prospectively declares seed 55,265 and the complete native
AI opening from a fresh, unaugmented formation capture, using the frozen verifier
with the statistics and evade fixes. Before Back, To the Match and Play, the
entire native campaign generator matches the declaration at indices 23, 25 and
45. Callback metadata is retained at all three boundaries. The independently
armed journal and native replay confirm the seed at the declared source word
50. Capture `a` was transient with no contact context and remains retained;
consecutive settled captures `b` and `c` are identical. The predicted pass, evade
and precision shot reach the same minute-six first human turn with zero
mechanical differences and 48 existing raw input/display-cache differences.
No human match action was taken. The strict comparator was not changed.

The first capture attempt (`guarded-opening-v1`) stopped before declaration or
kickoff input. It exposed an observer mistake: runtime script resources contain
mutable VM dispatch caches, so their whole-resource hashes vary as calls run.
The observer now validates the resource name, function count, execution context
and expected globals schema, while retaining actual raw hashes as provenance.
It explicitly does not certify source semantics. Eleven focused consistency,
schema and freshness checks pass, including different observed cache contents
and rejection of wrong resource names/function counts. Earlier claims of a
stable resource-hash identity should be read with this correction.

During that aborted capture, a continuous journal recorded a single idle edge
22 to 23. Unlike the earlier inferred-history hypothesis, an actual pre-edge
capture retained history containing only `musica_20`. Replaying the unchanged
conditional music model selects `musicb_17` with one word and matches both the
complete later native generator and the complete later history. This accounts
for the new idle transition retrospectively; it does not prove the cause of
the older failed `fresh-opening-v1` forecast or schedule future callbacks.

This is one ordinary away-human fixture, one preparation route and one opening,
not later manager or full-match validation. The original failed forecasts remain
retained. The current disposable game is at minute six, PID 23324. Source slot
one remains unchanged; shared profile restoration is pending while the game is
open. Next attach source-ordered manager selection/payment/effects and later
continuation before routing scheduled prediction into the advisor. Product
scheduled prediction remains disabled.

### Selected manager phases at initialized kickoff

`select_observed_kickoff_manager` resolves payment and native AI selection from
an explicit pre-selection campaign generator. Its opaque result binds the
planning session fingerprint, logical clubs, controller orientation and match
context. `prepare_observed_managed_initialized_match` consumes that selection
after the externally resolved startup callbacks. It checks the immediate next
action-seed word and full campaign-stream ancestry (a bounded maximum of 4,096
intervening words), installs the choices before player loading, then applies
their effects without selecting or charging again. These checks establish
stream continuity, not callback provenance or future timer timing.

The manager account, AI choice/profile, selection rolls and effect audits remain
in the simulated State for halftime. A serialized native-field-projection flag
keeps campaign-only motivation metadata out of field roster `team_fields` at
both halves; choices still exist in reload and the manager context. Existing
virtual fixture metadata is preserved for compatibility. The live field capture
projection and strict comparison exclusions are unchanged.

The new path deliberately has no formation-regeneration template yet. Existing
advice validation rejects it for preparation optimization instead of silently
reusing paid or boosted inputs. It is a source-ordered continuation primitive,
not an enabled scheduled advisor route. A compatible pristine template and
candidate evaluation remain necessary for integration into the advisor.

The initial integration retained one extra `ai_motivation` entry in the field
capture projection (49 raw differences, one mechanical difference). This was
a representation mismatch, not a changed AI action or RNG result. The corrected
projection retains the same information in the manager context and reload.
The generic strict comparator has not acquired any new exclusions. The final
library suite passes 1,289 tests, with two ignored; intermediate failed test and
integration outputs remain retained under their original prefixes.

The final `initialized-manager-v2` integration reuses the previously declared
seed 55,265 and full startup streams. Native AI-selection words match that
declaration exactly, and the resulting opening matches the settled native
checkpoint with zero mechanical differences and the same 48 raw input/cache
differences. This is a posthoc integration check, not a new prospective test.
Four mismatched-input/stream cases are rejected. A fifth check serializes the
initialized state and exercises second-half continuation at a synthetic
completed-half boundary, retaining the paid first-half audit and native roster
projection. No played first half, paid-talk native parity or native halftime
parity is claimed by that check. Product routing remains disabled.

### Pristine templates for source-selected preparation

The subsequent initialized-template work adds the regeneration template missing
from the first initialized-manager integration. The opaque selection retains the
unpaid human account. The template stores pristine pre-load rosters, field-entry
streams, the already selected native AI profile/choice and its roll audit.
Candidate regeneration commits only the human choice from the unpaid account;
it never selects the AI again. It loads players before applying effects, using
the same native field projection and retaining the template for another trial.
Legacy virtual templates keep their previous selection behavior.

The existing preparation validator, deployment and formation/talk candidate
paths now accept this template. Tests cover both physical orientations,
repeated Yell/Inspire/Relax/Important trials, returning from a boosted/paid trial
to the no-talk baseline, and a midfield-to-defense position change while
preserving the opponent and all three RNG streams. The final library suite
passes 1,292 tests with two ignored.

The first roundtrip test incorrectly used plain State JSON, which deliberately
omits private execution caches. Its public before/after JSON is identical but
its full execution digests differ; those diagnostic files and failed logs are
retained. The corrected test transports the existing `match_execution::Snapshot`
and restores it before checking the full digest, then proves that equivalent
deployment preserves that digest. No comparison fields or exclusions changed.

Counterfactual plans hold the externally supplied field-entry streams and
selected AI fixed. This does not certify the presentation callbacks or timer
timing of a different sequence of game UI inputs. Native observations of paid
talks and halftime, broader match checks and product routing remain outstanding.

The real-save integration also exposed an existing deployment normalization
error that the earlier virtual fixture did not exercise. The human squad has
six substitutes at bench widths 1 through 6. Applying an identical XI reset
those widths to zero, changing six campaign placements and six replacement
backup placements. The retained `initialized-template-real-v1` pair isolates
exactly those 12 public differences. Deployment now preserves coordinates for
players who were already benched and remain benched. A player newly removed
from the XI still receives the existing default bench placement. Regression
fixtures now include distinct bench coordinates in both physical orientations;
neither the strict comparator nor its exclusions were changed.

The final `initialized-template-v3` integration passes eight checks on the
retained real planning fixture, including identical-XI full execution digest,
a supported move adding a defensive position, unchanged opponent/streams for
that move, the existing overlap guard, input/stream binding failures and
serialized synthetic halftime continuation. The depth-three trial intersects
an opposing forward and is rejected under the current deployment model; the
supported shape check uses a free own-goal-side square. The original native
opening comparison remains zero mechanical differences and 48 raw input/cache
differences. AI-selection words match the original prospective declaration.
This remains posthoc integration validation with fixed field-entry streams;
native paid-talk and halftime parity and product routing are not certified.
