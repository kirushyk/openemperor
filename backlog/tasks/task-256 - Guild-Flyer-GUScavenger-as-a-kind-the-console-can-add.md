---
id: TASK-256
title: Guild Flyer (GUScavenger) as a kind the console can add
status: Done
assignee: []
created_date: '2026-12-02T04:56:00Z'
updated_date: '2026-12-02T04:58:00Z'
labels: []
dependencies: []
ordinal: 452000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GUScavenger has a rules section and a model on the disc but no map or script puts one down, so it was left out of the extras and add could not put one. The generic Scavenger is commented out with no section and no model, and stays out.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 add GUScavenger puts a Guild Flyer with the rules' figures, drawn with the disc's G_Scavenger model
- [x] #2 It throws the rules' large debris
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GUScavenger added at the end of EXTRAS (a save keeps an extra by its place there) with the rules' figures: aircraft, health 2000, speed 20, turn 0.1, Medium armour, view 4, unarmed, named Guild Flyer as the game's text strings have it. Drawn with Units\\G_Scavenger_H0.xbf, checked on the disc; throws large debris. It flies about as an unarmed aircraft; what AdvancedCarryall = TRUE makes of it is not done. The generic Scavenger has no section or model and is left out.
<!-- SECTION:FINAL_SUMMARY:END -->
