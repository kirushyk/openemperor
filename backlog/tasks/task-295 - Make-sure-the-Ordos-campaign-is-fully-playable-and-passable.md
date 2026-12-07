---
id: TASK-295
title: Make sure the Ordos campaign is fully playable and passable
status: Done
assignee: []
created_date: '2026-12-07T01:14:00Z'
updated_date: '2026-12-07T01:37:00Z'
labels: []
dependencies: []
ordinal: 491000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Play the Ordos campaign through headlessly on the real disc, every battle and the campaign route, and fix whatever stops it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every Ordos battle is won by --try-missions ordos
- [x] #2 --try-campaign ordos wins the campaign on every route it can take
- [x] #3 Whatever stopped it is fixed and tested
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Every Ordos battle (52/52) is won by --try-missions ordos, none lost by itself within three minutes. --try-campaign now plays each campaign twice, once jumping where it may and once the long way; Ordos is won both ways (12 and 46 battles), as are Atreides (11, 46) and Harkonnen (30, 47 on each civil-war side). Nothing in the Ordos campaign needed fixing. Harkonnen's long way loses one defence of territory 24 to the Atreides because the headless player has only an MCV there (no kept base, TASK-290); the campaign carries on and is won.
<!-- SECTION:FINAL_SUMMARY:END -->
