# ADJ-ERR — source precedence and idempotent corrections

Kevin [approved ADJ-ERR](../../../data/rules/adjudications.json) on 2026-12-22.
Apply published corrections once, use consistent July text and distinguish
editorial changes from corrections. The precision example below is an
implementation interpretation, separate from that decision.

## Observations

- `docs/CNAv2.1.0/incorporated errata.txt` attributes its list to “the Sep 79
  Addenda” and says Land rules pp45–46 counter corrections were incorporated.
  This is a module-maintained attribution, not independent proof that each
  listed final value was correctly incorporated.
- July Land p15 §8.37 explicitly says tracks halve terrain costs, correcting
  the original chart's fixed 1 CP. The July text still reproduces the conflicting
  §8.46 sentence on p16. Reading only the later page would restore the error.
- July Land p45 §30.57 retains the old Benghazi percentage example and then
  supplies an “important correction”: 10% of maximum tonnage per incoming SP;
  outgoing SP have no effect. Applying both paragraphs would double-correct it.
- `playnotes.txt` says “Map, counters, charts and rules have all known errata
  applied.” This does not resolve disagreements automatically.
- `changelog.txt`, v2.1, says “There are discrepancies between reinforcement
  listing and org charts. Esp 5th Leicht. Went with org chart.” That is an
  editorial decision, distinct from a published SPI correction. The same entry
  removes first-line truck counters from scenarios because those belong on
  formation sheets; absence of a counter does not prove absence of trucks.
- `Read me.txt` describes a beta module and corrected map/counters. Module
  behavior, convenience counters and map depiction are comparison evidence,
  not automatic authority for simulation rules or historical state.

## Recommended policy

1. Preserve the original rule/chart as the baseline evidence.
2. Apply a source-verified published correction to its named case/cell. It
   overrides the superseded value even if uncorrected prose survives elsewhere.
3. Use July 2021 as an integrated reading copy; verify its final value against
   original plus correction. A July editorial change without that support is
   explicitly identified rather than silently promoted to published errata.
4. Compare VASSAL charts, counters and setup with those sources. Keep editorial
   choices separate from published corrections and from scenario current state.
5. Record a project adjudication when sources genuinely disagree. Bind adopted
   decisions to the game's ruleset/digest so replays cannot change interpretation
   midway through a saved game. The previously approved fuel basis is preserved.
6. Store each correction's **final value**, not an executable additive patch.
   A stable correction ID identifies affected cases/cells, source, final value
   and where it is already applied (July/VASSAL/catalog). Re-reading or importing
   the same source must not apply a correction twice.

For unresolved numeric precision, retain exact fractions until a particular
rule expressly rounds. The draft §6 accounting preserves fractional excess CP
as fractional cohesion; §6.27's combat-average rounding is not applied to every
movement entry. This is a disclosed interpretation of the one-DP-per-excess-CP
rule, not a claim that the source contains an explicit fractional-DP example.

## Alternative: module snapshot is the ruleset

Use July PDFs and the VASSAL v2.1 tables/setup as authoritative final values,
including the module's editorial OOB choices. This reduces reconciliation work
and might reproduce module conventions, but it silently adopts changes not
established by published corrections and does not remove contradictions within
the July text. It conflicts with the project's requirement that VASSAL not be
a rules oracle. **Not recommended.**

## Scope of approval

The decision sets precedence. It does not verify disputed scenario deployments
or establish that missing terrain is clear. CNA-170 still needs a correction
register and a comparison of each entry with the July text.
