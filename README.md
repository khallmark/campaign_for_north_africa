# The Campaign for North Africa — Field Command

[Play The Road to Tobruk](https://khallmark.github.io/campaign_for_north_africa/?solo) against the Axis AI, or open the full board for hot-seat play, planning counters, source records and the 111-Game-Turn calendar. The solo battle uses fictional forces and simplified rules. It does not simulate the full historical campaign.

## Rulebook hot-seat play

On an empty board choose **Play / Save** for Graziani’s Offensive (6 weeks) or
The Italian Campaign (20 weeks). Both start with 206 fixed ground counters.
Italy chooses who goes first. Later weeks roll initiative, and each stage rolls
weather. Review the briefing for forces and supplies still tracked by hand.
In detailed logistics, **Move** calculates motorized fuel from segment CP, TOE
and rate. Use the counter ledger or a friendly fixed dump in the starting hex.
**Play / Save → Fixed fuel dumps** shows balances after movement, heat and
weekly losses. Players still resolve captures and other changes off-board.

For a custom game use **Reinforcements** to place counters for both sides, set the starting calendar,
then open **Play / Save**. Name the operation and choose the first player after
adjudicating setup and initiative from the rulebook. This is local, open-information
play for two people sharing a browser, not an AI opponent or certified simulation.

Select an active counter and choose **Plot route** for a march within one map
section. Automatic pricing reads the provisional terrain and crossing for each
step. An unknown side uses terrain alone. Check that no extra costs apply.
Unresolved ground or conflicting crossings stop the whole march. Confirm one
manual surface instead, or use **Move** to adjudicate special cases.
Confirm zones of control, reactions and breakdowns. The game
checks consecutive steps and enemy occupancy, applies regional storm costs,
tracks march CP and charges motorized fuel in detailed logistics.

Choose **Barrage** for one adjacent artillery attack. Confirm eligibility,
ammunition, simultaneous fire, strength and terrain shifts. The game rolls
the §12.6 table, applies TOE losses, pins and eliminations, and reports truck
losses for manual assignment. After barrages, **Anti-armor** resolves a duel
between two adjacent tank units. Both fire at full committed strength before
the game applies damage against armor protection. Track wrecks separately.

Next, choose **Close assault** to commit infantry and tanks from one hex
against a whole adjacent stack. Confirm unit types, ammunition, ratings and
other shifts. Each infantry TOE supports one tank TOE in its hex. The preview
applies pins, unsupported tank penalties and raw superiority before rolling.
Each player chooses infantry or tanks first for casualties. The game rounds
losses once for each force, then removes whole TOE in that priority order,
top to bottom within each kind. Survivors retreat together at their own CP costs.
For the gap at defender +2, rolls 34–36 count as 5% losses. Pass the browser
to the defender to plot a retreat or stand. Skipped steps add 10% each unless
you confirm a major city. The decision survives a reload and blocks new orders.
Apply reported DP, RP, retreat fuel and prisoner or equipment transfers by hand. Retreat CP appear in the
unit detail separately from voluntary marches.

**End combat segment** clears pins and allows movement again. Use **Combat
result** for multi-hex attacks, partial commitments, guns and halftracks. Whole-counter eliminations leave the map;
exact fuel costs debit the entered ledger and reject insufficient stock. Unknown
supplies stay unknown. Dice use the recorded ChaCha8 stream and public setup seed.
Both players complete their portion before the next stage can begin. Preliminary
phases and initiative are confirmed explicitly; they are not silently executed.
Either side can concede during play. For the §64 campaign, open **Play / Save**
to check a full turn of Axis occupation of Alexandria and Cairo, or Axis supply
isolation from turn 35. Both players verify occupation and trace routes. The game
checks the calendar and truck distances. After both portions of turn 111, stage 3,
choose **Score campaign**. Enter eligible city occupants, unused replacements and
voluntary withdrawals. The game totals half-points, applies the §64.76 ratios and
locks the result, including draws. A positive score against zero counts as a
smashing victory. Other scenarios still require player adjudication.

Accepted orders autosave in this browser. **Play / Save** contains the order log
and JSON backup/import; loading validates and replays the orders, including dice.
An invalid import preserves the running game. A new operation clears the browser
save, so export first. The save contains both sides' information and notes: never
enter passwords or private source-save credentials. Review-only counters remain
temporary and separate from a started game.

## Run

Use Node.js 26.15.1 LTS (pinned in `.node-version`) and its bundled npm, plus Rust 1.100.1 and the WebAssembly target (pinned in `rust-toolchain.toml`). Application state, simulation, DOM/SVG rendering, input handling, and sprite motion are authored in Rust. JavaScript is limited to generated Wasm bindings and their loader; Vite serves the browser assets.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm ci
npm run dev
npm test
npm run build
```

`npm run dev` builds Rust/Wasm before starting Vite, which prints the development URL. After editing Rust, run `npm run wasm` and reload the page. `npm run preview` serves the production build. No game account, backend, or API key is needed. Fonts use Google Fonts with local system fallbacks. Rulebook games resume from browser storage; review-only counters reset on reload.

### GitHub Pages

**Validate** publishes pushes to `main` after both platform checks pass. For a
manual **Deploy Pages** run, select the validated ref and enter its full commit
SHA as `expected_sha`. A mismatched head fails before build.

The release builds with `CNA_PUBLIC_BASE=/campaign_for_north_africa/`, exercises
that path in Chromium, and uploads only `dist/`. Existing source-fingerprint and
credential guards run alongside a Pages-specific file allowlist that rejects
private review tiles, PDFs, SQLite, hidden files, links and credential markers.
Original artwork is not hydrated or published. Generated terrain and illustrations
remain available; original-token references show the private-review limitation.
`deployment.json` records the exact source SHA for post-release verification.
To roll back, dispatch the workflow at a previously validated release ref and SHA.

## Validation

Run `npm run check` for fast default checks, then `npm run test:e2e` before review.
`npm run check:ci` runs both, using the same commands as Linux/macOS CI.
Neither needs original artwork, hydrated PDFs, a private review opt-in, or credentials.
See [testing and contribution commands](docs/testing.md) for prerequisites,
unit/integration/functional categories, explicit source checks, and worker ownership.

### Browser tests

```sh
npx playwright install --with-deps chromium  # Also run by .agents/setup
npm run test:e2e -- tests/browser/smoke.spec.ts
```

The harness builds Rust/Wasm and serves a fresh production preview on port 4175,
then stops it when the run ends. Keep that port free; it never reuses an existing
server. Chromium runs at 2458×1358 and 1280×800, each at DPR 1 and 2.
To select one project, append `--project=chromium-1280x800-dpr1`.
Screenshot snapshots live under ignored `tests/browser/__screenshots__/`;
failure screenshots, videos and traces go to ignored `test-results/`.
The smoke suite checks floating controls, selection anchoring at viewport edges, delayed tooltips,
keyboard dialogs, reference calendar boundaries and narrow layout. The map suite
also checks missing artwork, tile budgets, cursor zoom and touch pinch.

## Amp orbs

Amp runs `.agents/setup` when preparing a fresh or stale project snapshot. It installs the pinned Node.js release only when needed, checks the official download checksum, runs `npm ci`, and prepares Rust, the Wasm target, and the matching wasm-bindgen CLI. Matching snapshots skip setup and retain the installed dependencies. The build script makes Rust's user-local tools available to supervised services.

Default setup does not hydrate private sources. For authorized source work, restore
any sparse paths and use `CNA_SETUP_SOURCES=1 .agents/setup`; this retains the
locked source check and prepares the Python schema-test environment.

```sh
.agents/setup             # Safe to rerun manually; installs tools and dependencies
amp orb services ensure   # Starts the supervised Vite server and prints its portal URL
```

The development service is declared in `.amp/services.yaml`; setup does not start it. No resume hook is needed because there are no credentials, tunnels, or databases to refresh. Generated `.amp/portals/` state stays untracked. Setup changes must reach the project's default branch before future orbs can use them.

### Authorized private full-map review

The main full-board map can serve source-derived tiles in an explicitly
authorized review orb without putting them in `public/` or `dist/`:

```sh
cargo run --locked --release -p cna-map --bin cna-map-tiles -- --output /tmp/cna-private-review-map
# Set CNA_PRIVATE_REVIEW_TILES=/tmp/cna-private-review-map in ignored .env.local.
npm run build
amp orb service restart cna
amp orb services ensure
```

The full board opens directly as the main map. The opt-in Vite
development middleware serves only the manifest and numbered PNG tiles at
`/tiles/map/`, with private/no-store responses. It is absent from production
builds and previews. Remove the local environment setting and restart to disable
it; regenerate the pyramid if the temporary directory is lost. Do not commit
the opt-in or copy the tiles into release assets.

The same opt-in serves private PNG/SVG token sources at
`/__source-tokens/<encoded basename>` from `docs/CNAv2.1.0/images/`.
It permits GET/HEAD only, rejects path traversal, sends private/no-store headers
and sandboxes standalone SVG content. These source images are distinct from
generated illustrations; their availability does not clear public redistribution.

Kevin authorized this source artwork for his existing review portal on
2026-10-24. That is not a third-party redistribution grant or public-release
authorization: `docs/map/distribution.json` remains pending, and the default
build still rejects uncleared tiles in public assets. Historical seams, terrain,
scenario identities and official rules remain unverified.

## Review board

- Drag, scroll or pinch the map; with it focused, arrow keys pan, + / − zoom, and Home fits the board.
- **Reinforcements** adds a candidate identity as a planning counter. Click a mapped position, or pan and press Enter to place at the viewport center. No historical position, terrain legality, supplies or combat value is inferred.
- Select a counter from the left order of battle or the map. Information floats on the right; icon actions stay below the counter. Hover tooltips appear after one second; keyboard focus shows them immediately. Reposition and remove affect only this review session. Combat, fortification, supply and End stage explain that no simulation is connected.
- The date chip opens all **111 weekly Game-Turns**, with three Operations Stages each. Labels follow the supplied printed track from September III, 1940 through January I, 1943, using four labelled weeks per month rather than Gregorian date arithmetic. The cursor is reference-only. Track events and reinforcement annotations are not an adjudicated schedule; the calendar links back to the original track on the map.
- **New operation** confirms clearing the review board, not loading a fictional scenario. All work remains session-only.

Canonical identity IDs are preserved. Displayed illustrations are generated artwork, not canonical game-token images. Missing artwork stays labelled. Section-local positions use the map geometry's VASSAL-derived IDs, not certified printed aliases; no cross-section adjacency or occupancy merging is inferred.

## Solo operation

Choose **Play solo** or open `?solo`. The browser saves accepted orders separately from the full board and replays them on reload. You can deploy one optional reinforcement along the eastern edge during the first stage.

- Select a Commonwealth formation on the map or in the order of battle.
- **Move:** choose a highlighted destination. Ground movement costs 1 CP in desert and 2 on ridges. Motorized units use 8 fuel per CP; foot troops and camel scouts do not. Ships stay at sea; aircraft cross land, sea, occupied hexes and ground control for 1 CP per hex, but cannot end on an occupied hex. Entering an armed enemy's adjacent hex in the same ground/naval domain ends movement.
- **Attack:** choose an eligible enemy in the selected role's range and confirm the preview. Costs 2 CP and 20 ammunition. A surviving defender returns fire only if it can engage the attacker at that range. Artillery can bombard; fighters intercept aircraft; bombers attack ground/naval targets; flying boats attack ships; AA can engage aircraft and ground units. Combat is deterministic.
- **Dig in:** spend 1 CP for 10 damage protection until moving or attacking.
- **Resupply:** spend 1 CP within 2 hexes of a stocked truck or the frontier depot. Trucks transfer up to 25 of each resource, limited by recipient capacity; the depot refills all stores. Trucks need at least 25 of each resource to act as a supply source.
- **End stage:** Axis formations move and attack; supply upkeep consumes water and vehicle fuel, then CP refreshes. Every third incoming stage is hot. Units at zero water cannot move/assault and lose strength at upkeep.
- **Reinforcements:** search the candidate-identity inventory or expand the fictional role roster, choose player or enemy control, then place on an empty highlighted hex. All 24 sandbox capability roles are available, including the additional twenty. These values do not come from historical catalog characteristics. AI combat units engage compatible targets; support units do not issue autonomous support orders.
- **Support:** engineers fortify adjacent ground combat units for 1 CP; headquarters spends 2 CP to restore 1 CP to a neighbor; recovery vehicles spend 1 CP and 20 fuel to repair 20 strength on a surviving adjacent ground vehicle. Ground support units transfer stores like supply trucks.
- Move a surviving ground combat formation into Tobruk to win. Aircraft, ships and unarmed support units cannot capture it. Lose after stage 12 or when all player ground combat formations are destroyed.

Map controls toggle the grid and geometric supply range. Zoom centers on the selected formation. All buttons, formations, and highlighted destinations support keyboard activation. Escape cancels the current order or closes a dialog.

**Unit catalog:** search 1,450 source records and 124 characteristic profiles by name, nationality, role, or ID, filter by record type and side, and expand a record for characteristics and source citations. Only individually sourced values are shown, preserving printed notation and conditional restrictions; verified identity does not imply verified stats. These are source rows, not 1,450 unique historical units or deployable formations. The coverage notice describes unfinished scenario data and counter reconciliation. See [catalog provenance and limitations](docs/unit-catalog.md).

**Unit identities:** `public/data/unit-identities.json` links provisional canonical identities to source rows, sandbox roles and individual portrait/atlas paths. Aircraft load configurations may share an identity, while formation aliases still need review; its candidate count is not a certified count of distinct historical units. Reinforcement, battlefield, portrait and catalog views use reviewed identity-specific artwork when available. Missing/candidate art retains an explicitly labeled shared-role placeholder and does not count as unique-art coverage. The original seven scenario formations remain prototype proxies, not falsely matched to headquarters records. Unique artwork for every identity is **not complete**.

## Scope and source material

The supplied rulebook text is in `docs/rules.txt`. This prototype adapts the ideas of operations stages (§5), capability points (§6), hex movement and enemy zones (§8), close assault (§15), fuel loss (§49), and water supply (§52). Three stages represent one week; hexes are nominally 8 km.

**This is not a rules-complete implementation or a historical scenario.** Forces, positions, terrain, timings within stages, values, weather cycle, and combat formulas are invented for a playable demonstration. Air, naval and support actions are simplified sandbox behaviors, not the rulebook's full systems. The simulation omits the full order of battle, stacking, morale/cohesion, breakdowns, detailed logistical networks, stores, replacements, and the Italian pasta rule. Shared fallback artwork is distinguished by labels. Roads are decorative and do not change movement cost. The supply overlay shows distance, not guaranteed stocks or a traced route. Movement animation interpolates endpoints, not every hex of the engine's reachable path.

The 24 shared unit-role sprites in `public/sprites/` were generated with Amp's AI image-generation tool, then cropped and resized with transparency preserved. They are illustrative, not unique portraits, historically exact reconstructions, or extracted rulebook counters. The original four game sprites are unchanged; the catalog adds twenty role illustrations. The retained teaching map is original SVG artwork; the current review map uses the supplied source board under the private opt-in above. The original game and rulebook belong to their respective rights holders; this prototype does not establish a license for commercial distribution.

All 24 shared sprite roles have 18 upright directional views each in `public/sprites/directional/` (432 frames), and all are available as sandbox role units. The renderer completes the shortest-arc turn in place, then moves with a fixed heading. Turns use an even angular cadence at 2 ms per degree (80 ms minimum, 360 ms for a half-turn); travel eases independently over 420–1800 ms by distance. Already aligned units move immediately. Exactly one fully opaque directional view is shown at a time, with no crossfade, double exposure or flat image rotation. Reduced motion snaps immediately. Each atlas has six columns and three rows of 256px cells, ordered clockwise from east. Nominal 20° intervals and ground-contact alignment remain approximate illustrations, not calibrated 3D renders; discrete heading and detail changes remain visible. `public/data/directional-sprites.json` records role-art provenance and limitations, including near-duplicate views and ambiguous AA, engineer and warship bearings. Individual unit artwork uses the same atlas geometry but resolves through the identity inventory, not the shared-role path.

## Code

- `crates/cna-sim/src/sandbox/`: unchanged teaching-game state, geometry, legal moves, combat, supply, AI and outcomes. The crate root re-exports this API for the existing browser. `tests/sandbox_behavior.rs` preserves the sandbox regression assertions. `contract/` defines versioned authoritative-engine envelopes, not implemented official rules; see [command boundary v1](docs/contracts/sim-command-v1.md).
- `crates/cna-sim/build.rs`: conservative compile-time token lint rejects `sandbox` references anywhere under `src/official/`, including comments and unused source files. It is a direct-reference guard, not Rust name resolution; official modules must not use the crate-root compatibility re-exports either.
- `crates/frontend/src/board.rs` and `board/`: full-board review session, floating interface, keyboard dialogs and source-reference calendar. No sandbox state is imported.
- `crates/frontend/src/map/research.rs`: main tiled viewport, pointer/keyboard navigation and screen-space planning overlays.
- `crates/frontend/src/lib.rs`, `view.rs`, `map.rs`: entry point, shared icons and retained unmounted teaching UI/SVG renderer.
- `crates/frontend/src/motion.rs`: shortest-arc sprite turns and movement interpolation, with reduced-motion support.
- `crates/frontend/src/catalog.rs`: source catalog parsing, search, filters, and reference rendering.
- `crates/frontend/src/inventory.rs`: candidate identity search, unique-art readiness and per-unit asset resolution.
- `crates/cna-sim/src/sandbox/roles.rs`: explicitly fictional sandbox capabilities for ground, air, naval and support roles.
- `public/data/unit-catalog.json`: versioned source records, stat verification, and sprite metadata; embedded in the Wasm build, so rebuild after changing it.
- `src/style.css`: responsive field-map interface.
- `scripts/build-wasm.sh`: builds the Rust frontend and generates browser bindings in ignored `public/wasm/`.

`npm test` runs default safety guards, Rust workspace tests and Node functional
tests. `npm run lint` checks native/Wasm Rust strictly and parses authored scripts;
`npm run format:check` checks Rust formatting. Keep the CLI version in setup and
this document aligned with the exact wasm-bindgen dependency in `crates/frontend/Cargo.toml`.

`npm run test:private-review` checks image serving, path/method rejection, opt-in
and production exclusion using temporary synthetic assets; no private artwork is
required. It also runs once as part of `test:functional`.
