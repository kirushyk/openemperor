---
id: TASK-283
title: Offer in a campaign's battle only what its tech level has brought
status: Done
assignee: []
created_date: '2026-12-06T07:57:00Z'
updated_date: '2026-12-06T07:57:00Z'
labels: []
dependencies: []
ordinal: 479000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the campaign, what the player can build and upgrade waits for the rules' TechLevel and UpgradeTechLevel to be reached, as in the original: the first battle offers only the basics, and each tech level brings more.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In a campaign battle the build menus offer only roles whose rules TechLevel is at most the side's tech level (one above the campaign's)
- [x] #2 Building upgrades wait for their UpgradeTechLevel (the yard's 4, a refinery's further pad 3)
- [x] #3 Skirmish offers everything as before
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::tech_level and upgrade_tech_level read the rules' TechLevel/UpgradeTechLevel (TECH_LEVELS, taken as GAME.EXE reads the file: the last before the first VeterancyLevel). Game::tech is one above the campaign's in a campaign battle, the level each side's starting forces and reinforcements already use, and the highest elsewhere; can_produce_of and can_upgrade wait for it. Test: a_campaigns_battle_offers_only_what_its_tech_level_has_brought.
<!-- SECTION:FINAL_SUMMARY:END -->
