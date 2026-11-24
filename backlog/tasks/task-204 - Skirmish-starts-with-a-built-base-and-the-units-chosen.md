---
id: TASK-204
title: Skirmish starts with a built base and the units chosen
status: Done
assignee: []
created_date: '2026-11-24T21:45:00Z'
updated_date: '2026-11-24T21:52:00Z'
labels: []
dependencies: []
ordinal: 399000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The skirmish setup should allow starting with a built base, and with the units the setup selects
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A skirmish set to start with a base gives each side a built base
- [x] #2 Each side starts with the units the setup chose
- [x] #3 Tests cover them
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The setup's Units now gives each skirmish side that many of its house's starting units, from the original's lists (AddSkirmishGameStartingUnits, 0x5f02e0/0x5f0308/0x5f0330), put down 4 to 6 squares on from its start; past ten the list goes round again. 'Prebuilt Base' digs each side's MCV in and puts up two windtraps, a refinery (which brings its harvester), a barracks and a factory about it; the original has no such start, so that set is ours.
<!-- SECTION:FINAL_SUMMARY:END -->
