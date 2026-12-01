---
id: TASK-250
title: Take each kind's cost, health and build time from Rules.txt, per house
status: Done
assignee: []
created_date: '2026-12-01T23:20:00Z'
updated_date: '2026-12-01T23:32:00Z'
labels: []
dependencies: []
ordinal: 446000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Our Role::cost, max_health and build_seconds are hand figures, scaled or the most houses', and do not vary by house; 48 costs differ from Rules.txt. Take Cost, Health and BuildTime (in updates, 25 a second) from each kind's own section for its house, a repeated key's last value standing, as GAME.EXE reads the file line by line.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A kind's cost, health and build time are its house's section's Cost, Health and BuildTime/25 s
- [x] #2 A test checks figures that differ between houses
- [x] #3 Docs no longer say these figures are scaled
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::cost, max_health and build_seconds now take the house and look up FIGURES: each section's Cost, Health and BuildTime from Rules.txt (106 sections; the last of a repeated key before the first VeterancyLevel, whose keys are the level's). BuildTime is in updates at 25 a second; a smelter takes a refinery's. 48 costs and most build times changed, e.g. barracks 300->225, outpost 750->400, factory 20->34.56 s; the Harkonnen engineer has 600 health. Unit::join_house gives a placed unit its house's full health. Tests: per-house figures; two tests given more battle time or made robust to the menu changing while building.
<!-- SECTION:FINAL_SUMMARY:END -->
