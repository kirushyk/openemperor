---
id: TASK-290
title: A campaign's defence starts with the player's base built
status: To Do
assignee: []
created_date: '2026-12-06T21:28:00Z'
updated_date: '2026-12-06T21:59:00Z'
labels: []
dependencies: []
ordinal: 486000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When the enemy attacks a territory the player holds, the battle should open with the player's base standing: the buildings left from an earlier battle there, or one put down automatically as the original does.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Defending a held territory opens with the player's base built
- [ ] #2 Buildings kept from an earlier battle on the territory come back; without them a base is put down as the original's scripts or GAME.EXE do
- [ ] #3 A test covers a defence with and without kept buildings
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE 0x4924c0 puts a territory's kept buildings (28-byte records via 0x497960) back only for sides whose human flag (+0x4a) is clear, so the original does not rebuild the player's base on a defended territory. Waiting on the user: follow the original, or restore the player's kept buildings (and/or put down a base) anyway.
<!-- SECTION:NOTES:END -->
