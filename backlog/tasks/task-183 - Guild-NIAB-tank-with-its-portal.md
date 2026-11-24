---
id: TASK-183
title: Guild NIAB tank with its portal
status: Done
assignee: []
created_date: '2026-11-24T15:33:00Z'
updated_date: '2026-11-24T15:33:00Z'
labels: []
dependencies: []
ordinal: 378000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rules' GUNIABTank, made at an upgraded Guild palace: its NiabBullet_B, CanSelfRepair, and deployed, a portal: sent anywhere it goes in and comes out there, then sleeps TeleportSleepTime.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A Guild ally's upgraded palace makes NIAB tanks with the rules' figures
- [x] #2 Deployed, a NIAB tank sent anywhere goes through its portal there at once, playing Enter Portal and Exit Portal, and cannot be used for 93 updates
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::GuNiabTank (rules' figures, NiabBullet_B 1250 HEAT at 9 squares every 100 updates, self-repair 1 per update) from an upgraded GuPalace for a Guild ally. Deploying opens the portal (gun off); a move order then teleports it (Teleport: Leaving 16 frames, Arriving 26, Asleep 93 updates), drawn with its Enter/Exit Portal runs. Model marks (?parts) now show only in the runs their own effects fire in, so the portal and bolt show only when used. Tests in units and game.
<!-- SECTION:FINAL_SUMMARY:END -->
