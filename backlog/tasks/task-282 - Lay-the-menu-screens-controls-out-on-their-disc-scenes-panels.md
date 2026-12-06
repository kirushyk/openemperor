---
id: TASK-282
title: Lay the menu screens' controls out on their disc scenes' panels
status: To Do
assignee: []
created_date: '2026-12-06T05:48:00Z'
labels: []
dependencies: []
ordinal: 478000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Each menu screen now draws its frontend scene behind our controls (TASK-29), but the controls keep our own layout: the scenes' blue panels, button strips and the wiring to them (OPTIONS, LOADSAVE, SKIRMISH, BRIEFING, NEWUNIT, SCORE) stand where the original puts its controls, not where ours are.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each screen's buttons and fields stand on its scene's own panels and strips, at the places the scene gives them
- [ ] #2 The SCORE scene's logos show the battle's sides
<!-- AC:END -->
