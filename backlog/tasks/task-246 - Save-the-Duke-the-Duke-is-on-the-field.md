---
id: TASK-246
title: 'Save the Duke: the Duke is on the field'
status: Done
assignee: []
created_date: '2026-12-01T23:11:00Z'
updated_date: '2026-12-01T23:11:00Z'
labels: []
dependencies: []
ordinal: 442000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Atreides homeworld defence (DAT Save The Duke) starts with no Duke: the script's kind 390 did not name DukeAchillus, as GAME.EXE numbers kinds over all the rules' lists of things on the map, and the Duke had no kind of ours.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A script's kinds count the rules' explosion, spice mound, splat, crate, debris, bullet, building and unit lists in file order, as GAME.EXE does, so 138 is ATConYard, 300 MCV and 390 DukeAchillus
- [x] #2 The Duke is put down for the player at the start of Save the Duke, with his rules' health and the Atreides general's model
- [x] #3 The decoded scripts change only where kinds after the rules' late bullets are named; docs/tok-format.md says how kinds are numbered
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Script kinds are now places among all the rules' lists of things on the map (explosions, spice mounds, splats, crates, debris, bullets, buildings, units) in file order: the only set of lists that puts ATConYard at 138, MCV at 300 and DukeAchillus at 390. The Duke is an extra kind of his own (rules health 3500, the Atreides general's model, kept last for saves). Re-decoding every script changes only the Duke, a StuntFrigate in ATP2M11SM, GUMegaCannon in the end missions and ObjectDetonate's explosions. Headless, Save the Duke now starts with the Duke as the player's.
<!-- SECTION:FINAL_SUMMARY:END -->
