---
id: TASK-252
title: Give the not-buildable table each kind's full name
status: Done
assignee: []
created_date: '2026-12-02T00:06:00Z'
updated_date: '2026-12-02T00:06:00Z'
labels: []
dependencies: []
ordinal: 448000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Add the name the game's text strings give each kind (STRINGS0001: Text strings.txt, E_Output_Text_Pickup.txt and the others, by rules name) as a column of docs/not-buildable-in-skirmish.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each row has the game's name for it, or — where the strings have none
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Name column from the game's string tables, keyed by rules name; DukeAchillus by its ATDuke string. 137 of 167 named; the rest (commented-out kinds, worms, creatures, some scenery) have no string.
<!-- SECTION:FINAL_SUMMARY:END -->
