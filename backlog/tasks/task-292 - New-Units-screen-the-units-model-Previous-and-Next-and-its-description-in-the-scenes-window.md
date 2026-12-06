---
id: TASK-292
title: >-
  New Units screen: the unit's model, Previous and Next, and its description in
  the scene's window
status: Done
assignee: []
created_date: '2026-12-06T21:41:00Z'
updated_date: '2026-12-06T21:41:00Z'
labels: []
dependencies: []
ordinal: 488000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The new units screen shows one unit at a time as the original's NEWUNIT.XBF lays it out.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The unit's own FRONTEND model stands on the scene's turning thing, swinging round to face the eye as it comes
- [x] #2 Previous and Next on the scene's last and Next bars go through the tech level's units, round from the last to the first; Exit on its Exit bar goes back
- [x] #3 The unit's name is at the scene's title and its description fills the text window
- [x] #4 Tests cover browsing and the buttons
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
NewUnit keeps its model file; original.rs reads every FRONTEND model NEWUNITS.INI lists (painted solid, not as lights) and the scene's turning thing as a frontend::Stand; Scene::draw_placed shades faces by a light. game.rs lays Exit/Previous/Next on the scene's marks and browses with Action::BrowseNewUnits; render.rs draws the name at #title and the description fitted to the text window. Checked with an offscreen render.
<!-- SECTION:FINAL_SUMMARY:END -->
