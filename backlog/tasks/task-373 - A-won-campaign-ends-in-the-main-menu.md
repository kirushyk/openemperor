---
id: TASK-373
title: A won campaign ends in the main menu
status: Done
assignee: []
created_date: '2026-12-24T12:45:00Z'
updated_date: '2026-12-24T12:47:00Z'
labels: []
dependencies: []
ordinal: 571000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Once the campaign's last battle is won and its movies have played, the strategic map has nothing left to offer: go to the main menu instead.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 After the last battle's statistics and victory movies the main menu opens, not the strategic map
- [x] #2 A victory earlier in the campaign still leads to the map
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Game::back_to_campaign goes to the main menu once Campaign::next is Won, through leave_campaign, which the map's Main Menu button uses too. Victories before the last still open the map. Tested by a_won_campaign_ends_in_the_main_menu and the existing campaign tests. Not checked by eye in the running game.
<!-- SECTION:FINAL_SUMMARY:END -->
