---
id: TASK-364
title: The Ix projector copies whatever it is pointed at, as GAME.EXE has it
status: Done
assignee: []
created_date: '2026-12-23T15:43:00Z'
updated_date: '2026-12-23T15:48:00Z'
labels: []
dependencies: []
ordinal: 562000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-224's projector copies only enemies on a plain click, its replica simply appears 4 tiles ahead, and it is drawn as the real thing. GAME.EXE: the cursor offers projecting first of all and only with no modifier held, over any unit, whoever's (0x4ba9d0, vtable +0xd8 at 0x56fd10); the replica comes up right before the projector and, once it is all there, drives out to stand past it (0x570120: spawned at +0x268, sent to +0x25c, 0x56ff30); it is drawn with white vertex colours and no normals, so unshaded (0x4f8260, 0x411fad); it fades once another side's unit is within its Size in tiles (0x55ee70); its own side sees its life run down as its health and Replica on its tip, others a whole unit (0x4c72bc, 0x4bd701).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A deployed projector pointed at any projectable unit on the ground, its own side's included, shows the attack cursor and projects it on a plain click; with Control held it does not; with no room it shows the can't-attack cursor and does nothing
- [x] #2 The replica comes up right before the projector, holds still and fires nothing while it appears or fades, then drives out to where GAME.EXE sends it
- [x] #3 A replica is gone after one hit, once its life has run down, without its projector, or when another side's unit comes within its Size in tiles
- [x] #4 A replica is drawn unshaded; its side sees its life shrink on its health bar and Replica on its tip, while others see a whole unit
- [x] #5 Tests cover each of these and docs are updated
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. units.rs: which units can be projected, room for a replica, where it comes up and goes, held while appearing or fading, fades near another side's unit. 2. game.rs: projecting offered first with no modifier; can't-attack cursor; tip. 3. Drawn unshaded; life shown whole to others. 4. Tests, docs.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A deployed projector pointed at any projectable unit on the ground, whoever's, copies it on a plain click, before all else a click could mean; never with Control held. Without room (its three tiles by three ahead, and where the replica goes on to) the cursor is CU_Cant_attack and a click does nothing. The replica comes up 3 tiles ahead, holds still and its fire while appearing or fading, then drives on to 5 tiles ahead and more by its size. It fades when hit, worn out, without its projector, or with another side's unit within its Size in tiles. Drawn unshaded (object level below 0 in the Metal shader), its see-through parts scaling with it now too; its life shows on its health bar and Replica on its tip to its own side only. Tests: 6 new, others brought up to date. Docs: units.md, game-exe.md. All tests pass but render::original::scratch_measure::measure, which needs a disc mounted at /Volumes/EMPEROR1 and failed before this too. Not looked at on screen.
<!-- SECTION:FINAL_SUMMARY:END -->
