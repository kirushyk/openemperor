---
id: TASK-400
title: Gunships and ornithopters land where GAME.EXE has them land
status: To Do
assignee: []
created_date: '2026-12-28T23:31:00Z'
labels: []
dependencies: []
ordinal: 598000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Ours fly on to a free pad whenever they have nothing to do (TASK-206). GAME.EXE (addresses in memory): sent somewhere (state 6, 0x4431da) one comes down right there (state 0x17, 0x56a45f), if the ground can take it, and sits (state 5, 0x442e91). It goes to a pad (state 0xa, 0x56a1eb) from there only once its rockets are not all there, or when it was sent to a certain point of its side's (0x53b530, not yet known what), or after an attack (0x569f29, 0x56a15c). With no pad to go to it returns to where it last sat (+0x264, 0x56a650). Still to find: whether one sitting on the ground goes up by itself for an enemy near it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Sent somewhere with all its rockets, it sits down there and stays
- [ ] #2 After an attack, or short of rockets, it goes to a free pad, or with none to where it last sat
- [ ] #3 Whether one on the ground goes up by itself for an enemy is as in GAME.EXE
- [ ] #4 Tests cover it, and all missions are won as before
<!-- AC:END -->
