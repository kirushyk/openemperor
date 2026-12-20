---
id: TASK-334
title: >-
  Harkonnen and Ordos campaigns: passable, every script call carried out, every
  movie reached
status: Done
assignee: []
created_date: '2026-12-20T21:28:00Z'
updated_date: '2026-12-20T21:40:00Z'
labels: []
dependencies: []
ordinal: 532000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With the Harkonnen and Ordos discs (EMPEROR3, EMPEROR4) mounted: every battle of both campaigns is won headlessly and both campaigns play through; their .tok scripts call nothing the interpreter ignores (they called SideAIBehaviourAggressive/Retreat/Normal/Defensive F66-68/F77, SideAIEncounterIgnore/Attack F69/F70, Delivery F50, SideAIEnterBuilding F76, SideAIShuffle F79 and GetNeutralExitPoint K141); each movie on the two discs is one the game plays.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 --try-missions harkonnen and ordos win every battle
- [x] #2 --try-campaign harkonnen and ordos win on every route
- [x] #3 No Harkonnen or Ordos script calls a function or keyword the interpreter ignores
- [x] #4 Every movie on EMPEROR3 and EMPEROR4 is reached by the campaign's interludes or its opening
- [x] #5 Tests cover the new script functions
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Discs EMPEROR1-4 mounted. Before: --try-missions won 51/51 Harkonnen and 52/52 Ordos, but the runs warned of F66, F69, F70, F77, F79 ignored; statically the HK/OR scripts also called F50 Delivery, F67/F68, F76 and K141. A throwaway probe running every function named in all 228 scripts through the interpreter now finds none ignored, of any house. Movies.txt names all 30 HK and 17 OR movies; the Movies.txt comments swap the Ordos and Harkonnen house-select movies (I00_F04E is the Baron, I00_F05E the Ordos council), and main.rs already has them right. Harkonnen's long-way defence of territory 24 is still lost by itself in 67 s, as before: the headless player has only an MCV there (TASK-290); the campaign goes on and is won.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
All nine script calls the Harkonnen and Ordos missions made that the interpreter ignored are now carried out: Delivery lands a frigate at the place and lets out the listed kinds for the side (units::Frigate::landing_at); SideAIBehaviourNormal/Aggressive/Defensive give the GetEnemySide computer the Competent/Attacker/Defensive opponent's waves, and Retreat calls its army home; SideAIEncounterAttack/Ignore set or clear a guard post where the side's units are headed; SideAIEnterBuilding sends them into the building, where they are gone; SideAIShuffle steps them about within 2 squares, staying within 16 of their point; GetNeutralExitPoint gives the entrance farthest from where they came in. A new order now clears a side's guard posts, shuffling and entering. Movies: the Harkonnen civil war now opens with H05_F00E (Phase14a) while a side is to be taken, and a Harkonnen loss of the final battle plays H12_F04E and the credits, not the house's loss. --try-campaign prints the movies after each battle and takes a third route, to the last jump point, which reaches the Ordos' Atreides homeworld movies (O09, O10). Results: --try-missions 51/51 HK and 52/52 OR won with no warnings; --try-campaign won on every route (HK 6, OR 3); every HK/OR disc movie decodes and is played by the campaign, the opening, a warning or a loss. Tests: interpreter calls, each game behaviour, both movie fixes.
<!-- SECTION:FINAL_SUMMARY:END -->
