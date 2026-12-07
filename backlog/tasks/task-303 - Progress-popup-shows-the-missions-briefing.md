---
id: TASK-303
title: Progress popup shows the mission's briefing
status: To Do
assignee: []
created_date: '2026-12-07T11:28:00Z'
labels: []
dependencies: []
ordinal: 499000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE fills the progress popup's ProgressBriefingBox (#text01, Size 0.8, wrapped) at 0x519671 with an entry of the Briefing section, or of Debriefing when not networked, no 0x4b6560 game and side 0's +0x4a clear, indexed by the game's +0x2c (skipped when negative). Which entry that is per mission is to be worked out; we do not read the missions' briefing texts yet.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The popup's middle box shows the text GAME.EXE shows there for each kind of battle
<!-- AC:END -->
