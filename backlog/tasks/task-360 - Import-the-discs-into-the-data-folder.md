---
id: TASK-360
title: Import the discs into the data folder
status: Done
assignee: []
created_date: '2026-12-22T19:47:00Z'
updated_date: '2026-12-22T20:05:00Z'
labels: []
dependencies: []
ordinal: 558000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Copies what the game reads (disc 1's INSTALL/Game1.cab and INSTALL/DATA, the house discs' RFD/RFH/BAG files) from folders, mounted discs or ISO images into the data folder, then checks it with what needed.rs looks for.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 openemperor --import <path>... imports from folders and images
- [x] #2 Installers, DirectX, autorun and copy protection are left out
- [x] #3 What was imported is checked and what is missing is told
- [x] #4 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
src/import.rs: sources_in takes a disc folder, an image, or a folder of them; import copies only what the game reads (Game1.cab, INSTALL/DATA, house discs' RFD/RFH/BAG) into Discs/<volume>, writing each as .part until whole and keeping files already there whole. openemperor --import PATH (repeatable) shows progress and then checks with needed::missing. Imported the user's four ISOs: 1.9 GB, byte-identical to the mounted discs, and the game runs from them.
<!-- SECTION:FINAL_SUMMARY:END -->
