---
id: TASK-318
title: A yard sent somewhere packs up and drives there
status: Done
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-08T04:05:00Z'
labels: []
dependencies: []
ordinal: 514000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: a selected construction yard told to go somewhere should pack up into an MCV and drive there.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Ordering a selected yard to a place packs it up and sends the MCV there
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A selected yard shows the move cursor over open ground; a click there packs it up (units::pack_up_and_go) and keeps where it was sent in the new saved Unit::packing_for, which it sets off for as an MCV once folded. Test: a_yard_sent_somewhere_packs_up_and_drives_there.
<!-- SECTION:FINAL_SUMMARY:END -->
