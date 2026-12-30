# ADJ-SHIP — shipping executes once, in a category-specific window

Kevin [approved ADJ-SHIP](../../../data/rules/adjudications.json) on 2026-12-22.
Plan weekly, move Axis coastal cargo and Commonwealth troop transports in
truck convoy, and move other tactical cargo in organization. Charge capacity
once per handling operation. The implementation notes below support CNA-169.

Page numbers below are one-based physical PDF pages. L21 is
`docs/CNAv2.1.0/Rules_Land_07-2021.pdf`; AL21 is
`docs/CNAv2.1.0/Rules_Air&Logistics_07-2021.pdf`.

## Conflicting instructions

| Source | Passage | Consequence |
| --- | --- | --- |
| L21 p12 §5.2 II.B | “Both Players plan the transport of cargo between African ports.” | Weekly planning is not itself loading, movement or receipt of cargo. |
| AL21 p3 §33 Organization, Tactical Shipping | “Both Players execute the transport of cargo between African ports.” | Air-game overview places execution before land movement. |
| AL21 p20 §48 Organization, segment 7 | “Both players execute the transport of cargo between African ports.” | Detailed-logistics overview also places execution before land movement. |
| L21 p45 §30.52 | “Naval Transport and Transfer of troops takes place in the Truck Convoy Movement Phase.” | Commonwealth personnel transfer has a specific, later window; one transfer per port per stage. |
| L21 p45 §30.55 | Units must start the stage in the port; transfer costs their CPA. The correction exempts barrage/bombardment from the prior-expenditure restriction. | Cannot use the overview to transfer troops early, move them on land, then transfer again. |
| AL21 p26 §56.32 | “Axis coastal shipping moves in the Truck Convoy Phase, and only in that Phase.” | Unambiguous exclusive wording contradicts generic overview execution. |
| AL21 p26 §56.34 | “loads supplies (no personnel) ... at the Beginning of the Truck Convoy Phase (at a cost of 5 CPs)” | Loading and movement belong to the same window; unloading costs another 5 CP. |
| AL21 p25 §56.25 | “The Axis Player may allocate his arriving tonnage to any OpStage within that turn, unless it has already been so designated elsewhere.” | Strategic convoy arrival is scheduled separately from coastal movement. |

## Recommendation: specific shipping cases override the overview

Use §48 as the detailed-logistics sequence, omitting Air Game Only phases when
using §58. Apply the following category-specific exceptions. The word “shipping”
must not select one generic handler that executes every category twice.

| Category | Planning / assignment | Loading, movement, unloading | Capacity and availability |
| --- | --- | --- | --- |
| Axis strategic convoys | Weekly naval-convoy planning; next-week tonnage and immutable lane/destination, §§56.21–.25 | Resolve convoy hazards in their applicable window; credit surviving cargo once in its scheduled Naval Convoy Arrival phase | Reserve against destination capacity and planned arrival stage; cancellation, losses and scheduled-reinforcement exemptions remain distinct. |
| Axis coastal ships | Orders may be planned earlier, without moving cargo | Only Axis Truck Convoy phase; initial load 5 CP, sea-hex movement 1 CP, unload 5 CP, total CPA 50, §§56.31–.35 | Enforce ship tonnage, one cargo type, no personnel/equipment and eligible destination. Supplies enter port stock at unloading, not at planning. |
| Commonwealth personnel | Select eligible troops and reserve port capacity before affected supply receipts | Only Commonwealth Truck Convoy phase, §30.52; eligible unit pays its CPA, §30.55 | One operation per port per stage. Use corrected §30.57, not the superseded percentage example. |
| Commonwealth abstract coastal supply | Stage organization tactical-shipping orders | Organization Tactical Shipping segment, where no more-specific execution window has been found | No invented ship counters or unlimited port throughput. Receipt is a single conserved transfer, limited by the relevant port capacities. |

The reservation step above is an **implementation recommendation**, not quoted
rulebook timing. Its purpose is to validate a stage's combined troop/supply plan
before crediting early supplies. A later change must not retrospectively make
already-spent supplies disappear. Scheduled reinforcements retain the §55.15
exemption; ordinary transfers do not acquire it.

## Alternative: overview controls all tactical shipping

Execute Axis coastal supply, Commonwealth supply and Commonwealth personnel
transfers in Organization Tactical Shipping. Apply their category restrictions
and capacities there; suppress their later Truck Convoy execution entirely.
This gives one uniform early window, but explicitly overrides §56.32's “only”
and §30.52. It changes when troops and supplies can influence that stage's land
actions. **Not recommended.** Neither option permits both windows.

## Remaining limits and acceptance evidence

- §55.16 (AL21 p24) distinguishes strategic-only ports and stage-usable ports;
  capacity accounting must use the actual §55.3 chart period, not reset every
  phase. This note does not complete that chart transcription.
- Corrected §30.57 (L21 p45) reduces incoming supply tonnage by 10% per incoming
  personnel SP; outgoing SP have no effect. Its reciprocal supply/personnel
  restriction and rounding require dedicated fixtures. Do not reuse the obsolete
  Benghazi 25% example as the final rule.
- §55.14 efficiency reductions round upward to tons. That does not establish a
  generic rounding rule for personnel or every port calculation.
- VASSAL provides manually placed coastal-ship counters and charts; it is not
  an independent scheduler or a source resolving this contradiction. A complete
  section-by-section VASSAL comparison remains outstanding.
- Required integration traces: no cargo credited twice; no early coastal/troop
  movement; capacity shared across categories; rejected over-capacity order
  leaves stock, commitments and RNG unchanged; save/replay preserves the chosen
  cadence. These are requirements, **not passing tests**.
