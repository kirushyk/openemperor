---
id: TASK-146.13
title: Script function F77 SideAIBehaviourDefensive
status: In Progress
assignee: []
created_date: '2026-11-23T15:22:00Z'
updated_date: '2026-12-20T21:40:00Z'
labels: []
dependencies: []
parent_task_id: TASK-146
ordinal: 219000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What the original does (case code at GAME.EXE file offset 0xf3f50, 0x6a bytes; +0x400000 in memory): SideAIBehaviourDefensive(side): behaviour 2 (defensive), through the same SetAiSideBehaviour tail (0x4f3fa3). Every SideAI order first checks the side exists, then (if the AI manager, game 0x808d14 field +0x5c, says the side is not AI-run, 0x4285b0) hands it to the AI (0x4283f0(side, 1)), then calls CAiSide's mission command. Each mission command (CAiStrategyManager 0x44ebd0-0x44eea2) clears the side's running tactics (0x45c000), sets its mission mode (+0x34) and starts one tactic for all its units; mode numbers: 6 aggressive, 7 move, 8 attack object, 9 guard object, 10 exit map, 11 enter building, 12 headless chicken, 13 shuffle. Used 2 times in 2 of the 228 mission scripts. Argument passing, results and co-op handling are in docs/tok-format.md, 'How the interpreter runs a function'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The game does what the original's SideAIBehaviourDefensive does, as described here, in whatever form fits our code (it need not be one function)
- [x] #2 A test runs a script that calls SideAIBehaviourDefensive and checks the effect
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
TASK-334 carries it out approximately, so no script call is ignored: behaviours set our opponent's waves (Normal=Competent, Aggressive=Attacker, Defensive=Defensive) rather than GAME.EXE's ai.ini personality fields +0x3f8/+0x3fc (0x431f70); encounters set or clear a guard post where the side is headed rather than the tactic's own encounter flag (0x44f630); GetNeutralExitPoint gives the entrance farthest from the place rather than going through the sides' mission positions (0x4ed380). Criterion #1 stays open until each matches the original.
<!-- SECTION:NOTES:END -->
