# Movement source comparison — §§8.1–8.4, with stacking/breakdown constraints

Source research for automatic orders, **not an implemented movement engine or
geographic certification**. Original chart and rule pages were visually compared
with the July text and VASSAL charts. O means one-based physical PDF page in
`docs/The Campaign for North Africa.pdf`; L21 means one-based physical PDF page
in `docs/CNAv2.1.0/Rules_Land_07-2021.pdf`.

The original Terrain Effects Chart is **O p70**, not p71. VASSAL `images/TEC.png`
agrees with its numeric entries except the explicit track and footnote corrections
below. `buildFile.xml` registers that image; registration is not a rules engine.

## Entry costs from §8.37

There are two movement columns, nonmotorized and motorized. Trucks use the latter
with subtype restrictions; partial truck assignment does not motorize an entire
infantry unit (§8.91–.92, O p16 / L21 p17).

| Terrain | Nonmotorized CP | Motorized CP | Breakdown points | Terrain stacking |
| --- | ---: | ---: | ---: | ---: |
| Clear | 2 | 2 | 4 | 6 |
| Gravel | 2 | 2 | 6 | 6 |
| Salt marsh | 3 | 2, restricted | 6 | 6 |
| Heavy vegetation | 3 | 3 | 3 | 6 |
| Rough | 3 | 4 | 8 | 6 |
| Mountain | 4 | 6 | 12 | 3 |
| Delta | 2 | 4 | 2 | 6 |
| Desert | 3 | 4, restricted | 24 | 6 |
| Major city | 1 | 1/2 | 1/2 | 8 |
| Swamp | Road/railroad only | Road/railroad only | No independent number | 6 |

Village/bir/oasis and fortifications use underlying terrain, not an invented
default entry cost. Swamp's railroad permission supplies no independent ordinary
movement cost: the railroad row itself says to use underlying terrain.

| Crossing / route | Nonmotorized CP | Motorized CP | Breakdown points |
| --- | ---: | ---: | ---: |
| Connected road | 1 | 1/2 | 1/2 |
| Connected track | Half terrain cost | Half terrain cost | Half hex/hexside BP, with descent exception |
| Ridge / uphill slope | +2 | +4 | +2 |
| Downhill slope | +1 | +2 | +2 |
| Uphill escarpment | +6 | Prohibited | — |
| Downhill escarpment | +4 | +8, track required | +6 |
| Wadi | +1 | +4 | +8 |
| Major river | +8 | Prohibited without road/rail crossing | — |
| Minor river | +3 | +6 | +1 |

Original §21.23 (O p33) proves that ridge BP add to destination terrain even
though the chart omits a plus sign: two road hexes (1 BP total), Rough (8), Ridge
(2), Clear (4) total **15 BP**. CP and BP are separate quantities.

## Corrections and restrictions that routing must preserve

- **Track is not a fixed 1 CP.** September addenda as transcribed in
  `incorporated errata.txt`, and L21 p15 §8.37, explicitly replace that printed
  chart value with note 8's halving rule. L21 p16 §8.46 still contains the old
  sentence. Track discounts include hexside costs, except motorized descent:
  track descent into Clear is **9 CP / 8 BP**, not 5 CP / 5 BP.
- Road benefit requires a connected road across the actual traversed side,
  §8.33 (O p14 / L21 p15). A road somewhere in a destination is insufficient.
  Road note 6 negates ordinary hexside costs, but does not erase the express
  vehicle-escarpment prohibition in §§8.33/.42 and note 9.
- Salt marsh restricts vehicles other than light trucks, recce and motorcycle
  infantry to entering/leaving via road or track (§8.44, O p15 / L21 p16).
  TEC note 2 says track only; road permission is an explicit prose/chart
  reconciliation, not an unnoticed conversion of swamp to salt marsh.
- Light trucks, motorcycle reconnaissance and motorcycle infantry cannot enter
  desert, even by track (§8.45 and note 3). No generic road/track override may
  make every vehicle legal on every terrain.
- Unconstructed rail is ignored; unconstructed road is treated as track (§8.47).
  This requires scenario construction state. Unresolved scan depictions do not
  establish operational links or current completion.
- Minefields add to terrain: friendly +1/+4 CP, enemy +4/+CPA for nonmotorized/
  motorized; engineer exceptions require §26 eligibility. Original §6.3 (O p96)
  explicitly prints “+ TEC”. Do not turn +CPA into “remaining CP”.
- Voluntary nonmotorized movement cap is **150% CPA**, not original §8.17's
  misprinted 50%; L21 p15 corrects it and original examples are 8→12 and 10→15.
  Convoys separately may not overrun CPA (§8.98). Reaction/forced movement need
  their own restrictions, not one universal voluntary-route limit.

## Stacking and breakdown are stage state, not per-hex decorations

O p17 / L21 p18 §§9.29–.35 and O p97 §9.4: road/track space is **5 SP at that
time**, not aggregate throughput. Passing over capacity requires legal off-route
movement at terrain costs. Attached first-line trucks add no road space;
unattached convoy trucks count for road space, not normal terrain stacking.
Convoys use **1/2 SP per five Truck Points or fraction**, not truck points / 10.
Normal terrain stacking usually applies when movement ceases; involuntary retreat
has stricter transit limits. Splitting/recombining to evade road limits is barred.

O pp33–34 / L21 pp35–36 §§21.24–.37: check breakdown on ceasing movement, not
after every hex; accumulate BP through both players' portions of the stage.
An earlier check does not erase BP; check again only on reaching a higher column.
No check at 3 BP or less. Round BP upward for column lookup (20.5→21), and losses
upward, except an exactly one-TOE unit ignores a 10% result. Trucks have BAR 2
Left; this shifts the table column, not the accumulated cost. Separate types,
BARs and accumulated columns. Detailed instructions use two sequential dice;
do not add them despite contradictory general wording. HQ TOE is exempt under
the original addenda (O p45). Not every motorized unit type has breakdown checks.

## Unresolved decisions remain explicit

1. Rainstorm road deterioration (§21.37(c)) conflicts with the explicit flooded
   wadi road crossing statement “still 1/2 BP” (§8.41). Specific-vs-general
   precedence must be recorded. Flooded wadis otherwise require road/railroad
   and add 2 CP; this does not grant a universal railroad-as-road rule.
2. Salt-marsh motorized assault restrictions conflict with §8.94's motorized
   infantry assault example. Movement permission does not settle combat legality.
3. Swamp/railroad ordinary movement has no independent numeric entry value.
4. Fractional CP must not be rounded per step. Preserving fractional excess CP
   as cohesion is the draft accounting interpretation; §6.27 rounds combat
   averages only, and §21 rounding applies to breakdown only.
5. Overlapping terrain, mines and engineering need their specific sections;
   this matrix is not a blanket rule for every combination.

The movement producer must reject unresolved required inputs, rather than infer
terrain from pixels, construction from depiction, or legality from calibrated
geometry membership. This comparison does not complete §§8.5–8.9, all of §9,
all of §21, or the global rule ledger, and does not resolve those decisions.
