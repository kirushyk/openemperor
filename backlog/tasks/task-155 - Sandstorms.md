---
id: TASK-155
title: Sandstorms
status: Done
assignee: []
created_date: '2026-11-23T14:32:00Z'
updated_date: '2026-12-28T14:23:00Z'
labels: []
dependencies: []
ordinal: 155000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original's storms: sandstormobject.cpp (path at file 0x21f36c, used at 0x12be08), the rules' [General] StormMinDistance ... StormMaxLife (file 0x21d5e4-0x21de7c, 12 keys), StormDamage (0x219124) and the SandStorm kind (0x21905c), the campaign's CampaignStorms (0x1f1f5c) with the territories' PhaseStormPercentage (0x1fcda8) and its Stormwarning briefing (0x1f2240), and the StormUnit emitter ('Expected to find a storm object', 0x2212ec, used at 0x144302). We have the tornado's look only. Offsets are into GAME.EXE as Game1.cab holds it (2 449 408 bytes); add 0x400000 for the address in memory. The map is docs/game-exe.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Storms come and go on the battlefield as the rules' figures say, moving, turning and hurting what they cross
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Read in GAME.EXE (2026-12-28, addresses in memory):
- Spawner 0x544270 (first wait), 0x5442b0 (each update): one storm at a time; waits rand % StormMaxWait (1500) + StormMinWait (7500) updates, lives rand % StormMaxLife (2500) + StormMinLife (2000), then plays its end and a new wait starts. Only with the battle's option on (+0x48 of 0x7c86dc, on by default) and on a map with HasSpice in MAPINFO.INI (0x4e8680).
- Comes up at tile w/2 + rand % (0.4 w), h/2 + rand % (0.4 h) (0x544354..0x54444b).
- Moves (0x52c01a): place += 3 * way, way from (1,0,1); each update way += 0.1 * a unit vector by chance, then normalised; within 300 of an edge it is put back at 300 and that part of its way set to 1 or -1 inwards.
- Harms every 4th update (0x52c24f): each thing on the 11x11 tiles about it, once each. StormDamage (+0x37f, 1 if none given): the low 6 bits are health lost; value/64, if (rand & StormKillChance 127) is less than it, picks a unit up (0x5646f0: health 0, state 0x3b, taken along). Not picked up: with +0x6e set or vfunc 0xe8 true (neither made out), these only lose health. Aircraft within 160 of it lose the whole StormDamage (0x52c400).
- Campaign: battle option set at 0x491cf3; territories chosen at 0x497000 (0x497070, 0x497150) - not read through yet. Warning: 0x491ec7.
Ours (stir_tornados in src/weapons.rs) is up to three, hurting nobody.

Battle storms done as docs/game-exe.md, Sandstorms. CORRECTION: the campaign's storms are not battle storms; they close territories to attack (0x492240 read by 0x494cd0 and 0x494c10): split off as its own task.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
One storm at a time comes, wanders, hurts and carries off as GAME.EXE's does; docs/game-exe.md, Sandstorms. The criterion on a territory's storm chance was wrong, those storms close territories on the campaign map: moved to TASK-394. Two protecting conditions (+0x6e, vfunc 0xe8) are not made out, and carried-off soldiers turn but do not tumble.
<!-- SECTION:FINAL_SUMMARY:END -->
