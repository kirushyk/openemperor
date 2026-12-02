---
id: TASK-251
title: Light the large windtraps' panels and the smelters' lava
status: Done
assignee: []
created_date: '2026-12-02T00:05:00Z'
updated_date: '2026-12-02T00:05:00Z'
labels: []
dependencies: []
ordinal: 447000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The cut buildings' models never got the original's light marks: their windtrap panels are not ?Spotlight parts and the lava pictures are unmarked, so they are drawn shaded like any surface.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A % picture is drawn unshaded wherever it is
- [x] #2 Every house's large windtrap panels and smelter lava are drawn unshaded
- [x] #3 A disc test checks each house's
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Picture::Painted gains self_lit: a picture marked % (the Harkonnen windtrap panel) or one of SELF_LIT (the AT and OR windtrap panels the small windtraps show lit as ?Spotlight parts, and the three smelters' lava) is drawn as an unshaded veil instead of a lit face. The disc test checks every house's large windtrap and smelter has some.
<!-- SECTION:FINAL_SUMMARY:END -->
