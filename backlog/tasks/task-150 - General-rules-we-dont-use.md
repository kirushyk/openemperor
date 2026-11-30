---
id: TASK-150
title: General rules we don't use
status: In Progress
assignee: []
created_date: '2026-11-23T14:32:00Z'
updated_date: '2026-11-30T21:28:00Z'
labels: []
dependencies: []
ordinal: 150000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE reads Rules.txt with a keyword table at file 0x20e79c-0x21ebc4 (333 records of 0xc8 bytes; loader CWorldAttrib::LoadRulesTextFile, its message at file 0x21f2cc, used at 0x12bb2e). Of its [General] keys these are not used: SpiceValue (0x20f804), FogRegrowRate (0x20f8cc), RearmRate (0x20f994), RepairCostPercent (0x20fb24), SellCostPercent (0x20fbec), CashDeliveryWhenNoSpiceAmountMin/Max and FrequencyMin/Max (0x210164-0x2103bc), AdvCarryallPickupEnemyDelay (0x210484), RepairTileRange (0x2109fc), MaxBuildingPlacementTileDist (0x210b8c), MinCarryTileDist (0x210c54), SuppressionDelay/SuppressionProb (0x210d1c, 0x210de4) with CanBeSuppressed, InfDamageRangeBonus (0x210f74), HeightRangeBonus and HeightBonusLevel1/2 (0x21103c-0x2111cc) with GetsHeightAdvantage, BulletGravity (0x211294), HarvReplacementDelay (0x21e4bc). Offsets are into GAME.EXE as Game1.cab holds it (2 449 408 bytes); add 0x400000 for the address in memory. The map is docs/game-exe.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each listed key's figure is used for what its name says, or docs/not-implemented.md says why not
- [x] #2 Selling and repairing cost the rules' percentages
- [ ] #3 Spice pays the rules' SpiceValue a load, and with no spice left cash is delivered as the rules say
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Done (2026-11-30): building repair at RepairRate 12 per 10 updates for RepairCostPercent 50 (GAME.EXE default; 0x485880 pays RepairRate*Cost/MaxHealth*50%); selling was already SellCostPercent's default 50 (0x486f46). Cash with no spice as 0x53e3c0 (skirmish, per side, CashDeliveryWhenNoSpice*). GAME.EXE defaults from its rules constructor (0x525f0e..): SpiceValue 100 (rules 200), RepairRate 10 (rules 12), Repair/SellCostPercent 50. Left: SpiceValue's use (0x56b5e0, 0x4c66d7 unclear), FogRegrowRate, RearmRate, AdvCarryallPickupEnemyDelay, RepairTileRange, MaxBuildingPlacementTileDist, MinCarryTileDist, suppression, InfDamageRangeBonus, height bonus, BulletGravity, HarvReplacementDelay.

HarvReplacementDelay (2026-11-30): a side's replacement harvester waits 1000 updates, run down each update by how many harvesters it lacks for its refineries and only while short, reset after each delivery, as 0x53b406/0x53ed9f; it was 60 s of being short.

MaxBuildingPlacementTileDist (2026-11-30): a building may go up with one of its squares within 6 squares, either way across, of one of its owner's buildings' (0x595c90, called per square from 0x59613e); BUILD_REACH 5 empty squares between, it was 2.

RepairTileRange: an idle repair vehicle goes to the nearest hurt friend within 10 tiles (0x5706f0); it was 543 units.

MinCarryTileDist: a harvester is lifted once its way is longer than 10 tiles (0x56b37c, 0x56b8ae); it was 633.6 units.

InfDamageRangeBonus (+0x230) has no reader in GAME.EXE: documented as doing nothing in the original. Left, each with readers: SpiceValue 0x1a8, FogRegrowRate 0x1ac, RearmRate 0x1b0, AdvCarryallPickupEnemyDelay 0x1f8, SuppressionDelay/Prob 0x224/0x228, HeightRangeBonus 0x234 and HeightBonusLevel1/2 0x238/0x23c, BulletGravity 0x240 (offsets into the rules at [0x7c86ec]).

HeightRangeBonus/HeightBonusLevel1/2 (2026-11-30): 0x4c3920 counts levels from the unit's own y (>=64, >=96) unless GetsHeightAdvantage=FALSE (default TRUE, CanFly clears it); 0x4c3960 adds level*HeightRangeBonus tiles to ViewRange, 0x4c39b0 adds it (with InfRockRangeBonus) to weapon range (0x594d0d). Trajectory bullets take plain MaxRange (0x551350). Our invented high_ground multiplier is gone. BulletGravity: lobbed bullets fall 1.0/update² (0x4893a0), leave at sqrt(MaxRange*g) (0x5500d0), angle from 0x5537a0 within the turret joints' X limits, nearer the middle; none fits → not fired. Suppression (0x563bb9): a hit unit with CanBeSuppressed, 1 in SuppressionProb, gets vfunc 0x134(SuppressionDelay + rand%40); the unit vtables traced have it as a no-op, infantry's not yet found.

RearmRate: 0x442f7b, on a pad, every RearmRate ticks of the game's clock each weapon gets a shot back (0x551020). Ours: a shot every 50 updates from landing.

AdvCarryallPickupEnemyDelay: 0x442ddb counts [unit+0x274] up to it while the advanced carryall holds an enemy (0x597750) before lifting; ours STRUGGLE_SECONDS = 60 updates.

FogRegrowRate: 0x4e61c0, when [[0x7c86dc]+0x4a] is set, every FogRegrowRate ticks one of 16 sides in turn (counter [this+0x54]) runs 0x4e6f90 over its 2-bit-a-cell grid: a cell at 0 becomes 1 if any of its four neighbours has bit 1 set (off the map counts as set). Which state the bits are and what sets 0x4a not made out; not done.
<!-- SECTION:NOTES:END -->
