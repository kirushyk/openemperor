---
id: TASK-235
title: Script's DisableUI blocks the player's input
status: Done
assignee: []
created_date: '2026-11-30T21:12:00Z'
updated_date: '2026-11-30T21:12:00Z'
labels: []
dependencies: []
ordinal: 431000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A mission script's DisableUI only turned the cursor into an hourglass; the player could still order units and switch tabs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 While a script's scene plays, clicks, keys and the wheel do nothing in the battle
- [x] #2 Escape still opens the menu
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
handle_event drops every event but quitting, focus, resizing, moving the mouse and Escape while a script's scene plays in the battle; test while_a_scripts_scene_plays_the_player_can_neither_order_nor_switch_tabs.
<!-- SECTION:FINAL_SUMMARY:END -->
