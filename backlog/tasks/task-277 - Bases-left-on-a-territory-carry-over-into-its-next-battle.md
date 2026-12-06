---
id: TASK-277
title: Bases left on a territory carry over into its next battle
status: To Do
assignee: []
created_date: '2026-12-06T04:39:00Z'
labels: []
dependencies: []
ordinal: 473000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE keeps the buildings standing on a territory's map after its battle and gives them back to the side defending it the next time it is fought over ('Map has been played on, but no carryover buildings for defending side %d', 0x5f6668, at 0x4b6202; the defender's list of carried-over objects +0x68/+0x6c places its start at the nearest base point, 0x4b5fee). Ours starts every territory battle from the map and script alone.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After a territory battle, the buildings standing there are kept with the campaign, by territory and owner
- [ ] #2 The next battle on that territory puts the holder's kept buildings back where they stood, built
- [ ] #3 Kept bases are saved with the campaign
- [ ] #4 Tests cover keeping, restoring and saving
<!-- AC:END -->
