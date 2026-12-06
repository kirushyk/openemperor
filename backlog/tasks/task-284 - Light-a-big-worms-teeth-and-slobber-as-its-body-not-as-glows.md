---
id: TASK-284
title: Light a big worm's teeth and slobber as its body, not as glows
status: Done
assignee: []
created_date: '2026-12-06T08:02:00Z'
updated_date: '2026-12-06T08:02:00Z'
labels: []
dependencies: []
ordinal: 480000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The worm that comes up out of the sand drew its teeth and slobber (!@ pictures) added on as glows, unshaded, because any bending part was taken for a light.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Only a mark (?) that bends glows, as a NIAB tank's portal; a body that bends, as the big worm's, is lit
- [x] #2 A !@ picture on a part that is no light and no mark is seen through and lit by the models' light: the big worm's teeth and slobber, glass, the NIAB's canopy
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
gather takes only a bending mark for a light; Picture::Glow keeps whether it is also marked @, and such a picture on a part that is no light and no mark becomes a lit see-through veil. Disc test: a_big_worms_teeth_and_slobber_on_the_disc_are_lit_as_its_body_not_glowing.
<!-- SECTION:FINAL_SUMMARY:END -->
