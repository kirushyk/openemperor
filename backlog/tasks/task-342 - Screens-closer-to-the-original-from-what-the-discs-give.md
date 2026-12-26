---
id: TASK-342
title: Screens closer to the original, from what the discs give
status: In Progress
assignee: []
created_date: '2026-12-21T11:07:00Z'
updated_date: '2026-12-21T11:32:00Z'
labels: []
dependencies: []
ordinal: 540000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the other screens look closer to the original, using less of our made-up textures or graphics and more of what the discs or GAME.EXE provide.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each front-end screen is compared with the original's, and what is drawn from our own graphics is listed
- [ ] #2 What the discs or GAME.EXE have is used in place of ours, as GAME.EXE lays it out
- [ ] #3 Tests pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE's credits screen (CREDITS.TXT: Credits.xbf with a CreditsManager) plays the movie named Credits (0x55ade0, MOVIES.TXT: CREDITS.BIK); ours showed a 'Credits placeholder' text. Now the Credits tab plays that movie and returns to Options. Still ours: the 'Main Options'/'Choose Faction' titles, the in-battle Paused/Victory/Defeat texts (DEFEAT.TXT, InGameOpt.txt have the original's), the options panel.

Next: questions on GAME.EXE's popup.xbf (POPUPBOX.TXT: popuptext01, button01x/02x/03x); it is seen through its camera with animated parts, unlike progress.xbf's flat #screen, so its parts' places need projecting.
<!-- SECTION:NOTES:END -->
