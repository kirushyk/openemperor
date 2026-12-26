---
id: TASK-359
title: Read the discs' ISO images
status: Done
assignee: []
created_date: '2026-12-22T19:47:00Z'
updated_date: '2026-12-22T19:57:00Z'
labels: []
dependencies: []
ordinal: 557000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A reader for ISO 9660 images, .iso and raw .bin, so discs can be imported with no mounting.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Lists an image's volume name and files
- [x] #2 Copies a file out of a 2048- or 2352-byte-sector image
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
src/iso.rs: Image::open reads an ISO 9660 image, .iso (2048-byte sectors) or raw .bin/.mdf (2352, mode 1 or 2 form 1), its volume name (zero or space padded) and, where it has Joliet's descriptor, its names with their case; files() lists every file, copy() writes one out. Checked against the four real disc images: every file's size matches the mounted disc's, names exactly, copies byte for byte. Tests: cooked and raw, Joliet, non-images.
<!-- SECTION:FINAL_SUMMARY:END -->
