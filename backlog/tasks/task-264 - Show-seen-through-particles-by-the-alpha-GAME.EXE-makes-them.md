---
id: TASK-264
title: Show seen-through particles by the alpha GAME.EXE makes them
status: Done
assignee: []
created_date: '2026-12-03T03:10:00Z'
updated_date: '2026-12-03T03:10:00Z'
labels: []
dependencies: []
ordinal: 460000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Particles whose picture is marked @ (smoke !@sm, sand, debris, engines) showed as black squares: their 24-bit pictures have no alpha, which GAME.EXE makes from their brightness (0x408d0d).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A ! picture with no alpha of its own, seen through as a particle, takes the figure after its ! times 17, or a quarter of its brightest channel
- [x] #2 Model parts and added particles showing the same picture are unchanged
- [x] #3 A disc test checks the smoke's black shows nothing
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
make_alpha gives a seen-through particle's picture GAME.EXE's alpha when its file keeps none; such pictures are read apart (MADE_ALPHA key) so model glows and added particles keep theirs. xbf::tga_has_alpha tells. Documented in docs/game-exe.md.
<!-- SECTION:FINAL_SUMMARY:END -->
