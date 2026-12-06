---
id: TASK-291
title: >-
  El-Sayail Plains attack: false Fremen-outrage warning, no enemy base, phantom
  raiding party
status: To Do
assignee: []
created_date: '2026-12-06T21:30:00Z'
updated_date: '2026-12-06T21:59:00Z'
labels: []
dependencies: []
ordinal: 487000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Attacking El-Sayail Plains in the campaign: the 'Fremen will be outraged, alliance is doomed' line is heard though no Fremen took part; the enemy has no construction yard and no prebuilt base; a note says a raiding party is there but there is none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The Fremen-outrage line is said only when the script's condition for it holds, as in the original
- [ ] #2 The enemy's base on that territory is built as the original's script or GAME.EXE builds it, construction yard included
- [ ] #3 The raiding-party note matches what is on the map
- [ ] #4 Tests cover the mission's start
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Traced ATP1M9GN (Atreides phase 1, El-Sayal = #T9) headlessly. 1) MissionOutcome(TRUE) only marks the objective (GAME.EXE ends nothing; ATP1M1FR calls it at the start), so the battle goes on after the general is rescued; ATallybreak1 ('The Fremen will be outraged...') is the script's own line when the general dies after ATallygain1 offered the Fremen alliance. 2) ATGenRaiderDetect at tick 2025 is said whenever the mission is already won, while the raiders come at 2000 only if the snipers have not joined (v4) - the original script says it with no raiders too. 3) GAME.EXE's AddStartingUnitsToWorld (0x47e9e0) gives a non-human side no MCV or base in any game mode, only a Free Unit Team (0x4284d0) and units worth UnitValueDefender; its base is only what it kept standing there (0x4924c0, computer sides only). All three match the original; nothing to change.
<!-- SECTION:NOTES:END -->
