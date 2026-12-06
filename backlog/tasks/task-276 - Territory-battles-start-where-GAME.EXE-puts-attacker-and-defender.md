---
id: TASK-276
title: Territory battles start where GAME.EXE puts attacker and defender
status: Done
assignee: []
created_date: '2026-12-06T04:39:00Z'
updated_date: '2026-12-06T04:46:00Z'
labels: []
dependencies: []
ordinal: 472000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE's side start positions (0x4b5f70, read by AddStartingUnitsToWorld 0x47e9e0 through 0x4b6280): in a campaign battle the attacking side (side flag +0x4a, set by CCampaignManager::CreateGame 0x490260 for the house attacking) starts at the map entrance whose number is the territory it attacks from (+0x4c; 'ENTRY POINT for side %d: Attacker starting at entrance from territory %d'), or at entrance 0 in a jump mission; the defending side starts at the map's Default base point ('Defender starting at default base position'), or, if it has buildings carried over on the map, at the Primary or Default base point nearest them (0x4b62b0). Entrance records keep their number less one (0x4b53b2). The attacker gets the MCV, whoever is the player. Ours always put the player at Default and the enemy at Primary.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tests cover attack and defence
- [x] #2 In a territory battle the player starts at the entrance toward the territory the attack comes from (theirs when attacking, the enemy's when defending), or at the first entrance when there is none
- [x] #3 The enemy's side starts at the Default base point, or at the base point nearest its carried-over buildings
- [x] #4 The scripts' side base points and the starting forces follow those starts
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Pre-existing failure, not from this change: game::tests::faction_screen_and_message_box_fit fails on master too.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Terrain keeps each entrance's number and every point of its named lists; Terrain::player_start puts the player at the entrance from the territory the attack comes from (or the first entrance), Terrain::computer_start the enemy at Default (or the Primary/Default point nearest a kept base, for TASK-277). Campaign::attacked_from gives the first neighbour the attacker holds (the player's when attacking, the enemy's when defending). fight() sets Game::side_starts for territory battles; add_starting_forces and the scripts' base point for side 0 use them. Which of several neighbouring territories the original attacks from is not made out (likely where the reserves stand); ours takes the lowest-numbered. Tests: battlefield, campaign and game.
<!-- SECTION:FINAL_SUMMARY:END -->
