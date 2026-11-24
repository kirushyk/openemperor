---
id: TASK-208
title: Every building plays its animations
status: Done
assignee: []
created_date: '2026-11-24T22:24:00Z'
updated_date: '2026-11-24T22:48:00Z'
labels: []
dependencies: []
ordinal: 403000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Some buildings play their model animations and some do not
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every building plays its model's runs as the original
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Buildings whose models have Move Start / Move / Move Stop runs now play them as they let out what they made (barracks, factories, the flesh vat) and palaces as their superweapon launches: open, hold, shut, then their Stationary loop. Towers other than the Ordos rising ones now play their Fire run as they fire. Buildings with only a Stationary run (windtraps, hangars, starports, refineries...) already looped it.
<!-- SECTION:FINAL_SUMMARY:END -->
