---
id: TASK-358
title: Find the original's data wherever it is
status: Done
assignee: []
created_date: '2026-12-22T19:47:00Z'
updated_date: '2026-12-22T20:05:00Z'
labels: []
dependencies: []
ordinal: 556000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
One data-source layer: the game looks for its discs in our own data folder first, then on discs and images mounted on macOS, Linux or Windows, and in a folder named with --data.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Discs imported into the data folder are found first
- [x] #2 Mounted discs are found under /Volumes, /media/USER, /run/media/USER and Windows drive letters
- [x] #3 --data takes a folder holding the discs or one disc
- [x] #4 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
discs::found takes the discs in a --data folder first, then those imported into platform::discs_folder (beside the saved games), then every mounted volume that is one of the game's discs (platform::mounted_volumes: /Volumes; /run/media/USER, /media/USER, /media, /mnt; Windows drive letters), each disc once and the installing one first. A disc is known by what it holds (INSTALL, or a house's MOVIES0001.RFH), not its volume name. Ran the game from the imported copy with --data. Linux and Windows mount lookups are unit-tested, not yet run on those systems.
<!-- SECTION:FINAL_SUMMARY:END -->
