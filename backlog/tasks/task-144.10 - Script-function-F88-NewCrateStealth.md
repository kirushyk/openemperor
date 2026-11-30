---
id: TASK-144.10
title: Script function F88 NewCrateStealth
status: To Do
assignee: []
created_date: '2026-11-23T15:22:00Z'
updated_date: '2026-11-30T21:45:00Z'
labels: []
dependencies: []
parent_task_id: TASK-144
ordinal: 228000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What the original does (case code at GAME.EXE file offset 0xf3387, 0x6e bytes; +0x400000 in memory): One case for all four (0xf3387), told apart by the token number: makes a "crate" object at pos and sets its crate type: Cash 0, Stealth 1, Bomb 3, Shroud 4 (Unit is 2, F86); health -1. Takes only the position: what a cash crate pays is not given by the script.  No mission script on the disc uses it. Argument passing, results and co-op handling are in docs/tok-format.md, 'How the interpreter runs a function'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The game does what the original's NewCrateStealth does, as described here, in whatever form fits our code (it need not be one function)
- [ ] #2 A test runs a script that calls NewCrateStealth and checks the effect
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Crate pickup is 0x49f110 (crate.cpp): type at +0x80 switches via 0x49f47c: 0 cash (1000 or -[type+0x358]), 1 stealth (0x49f21e, 'StealthCrate' effect), 2 unit, 3 bomb (fires the type's +0x1a8 bullet, the rules' removed 'Resource'), 4 shroud (0x49f38c, 'UnShroudCrate', 0x4e6f60 on the finder's side), 5 (0x49f3e6). No mission script uses this one.
<!-- SECTION:NOTES:END -->
