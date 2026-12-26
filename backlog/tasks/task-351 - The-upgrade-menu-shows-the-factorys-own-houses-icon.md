---
id: TASK-351
title: The upgrade menu shows the factory's own house's icon
status: Done
assignee: []
created_date: '2026-12-22T19:36:00Z'
updated_date: '2026-12-22T20:22:00Z'
labels: []
dependencies: []
ordinal: 549000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Upgrading a factory of another house shows the icon of the starting house's factory.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 It is as GAME.EXE does it, by its rules, data and disassembly
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Upgrades menu's button showed, and checked the tech level of, the player's own house. Now Game::upgrade_house(role) gives the house of the building it upgrades (the one being upgraded, else the one units::start_upgrade takes), and the icon and can_upgrade go by it. Test: the_upgrades_menu_upgrades_and_shows_the_house_of_the_building_it_upgrades.
<!-- SECTION:FINAL_SUMMARY:END -->
