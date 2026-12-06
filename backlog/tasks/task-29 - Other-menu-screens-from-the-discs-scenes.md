---
id: TASK-29
title: Other menu screens from the disc's scenes
status: Done
assignee: []
created_date: '2026-11-16T21:33:00Z'
updated_date: '2026-12-06T05:48:00Z'
labels: []
dependencies: []
ordinal: 29000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Options, house select, skirmish setup, campaign, load/save, credits and popups each have a frontend XBF scene.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each screen shows its disc scene behind our controls
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Options, Credits, faction select (HouseSelect), skirmish setup (SKIRMISH), load and save (LOADSAVE), the campaign map (CAMPAIGN), the briefing (BRIEFING, only the player's house's glows and nebulas), new units (NEWUNIT) and battle statistics (SCORE, without its two house logos, which GAME.EXE sets to the battle's sides) each draw their frontend scene off the disc behind our controls, out of battle, played from when the screen opens; the main and single-player menus keep MAIN.XBF. Checked by rasterising each screen's frame in a scratch test (no screen capture). Our controls keep their own layout, not the scenes' panels: filed as a follow-up.
<!-- SECTION:FINAL_SUMMARY:END -->
