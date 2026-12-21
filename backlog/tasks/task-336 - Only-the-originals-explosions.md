---
id: TASK-336
title: Only the original's explosions
status: Done
assignee: []
created_date: '2026-12-20T21:55:00Z'
updated_date: '2026-12-20T22:10:00Z'
labels: []
dependencies: []
ordinal: 534000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The sandbike still blows up in an explosion of ours, not one from the disc. Find every place we draw an explosion of our own and use the original's effect from the models and rules instead.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every place that draws an explosion of our own is listed
- [x] #2 Each uses the original's explosion as GAME.EXE picks it
- [x] #3 Tests cover the choice
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Our own explosions were: Combat::explode's flash disc, glow balls and spark/smoke particles (missile, shell, barrel, saboteur, crash and script detonation), explode_destroyed's extra overkill blasts and blow_up_vehicle's fireball, smoke and sparks. All are gone. What goes up now plays the disc's model of its rules' ExplosionType (units::Explosion, from Rules.txt, followed through bullets such as BarrelBomb/SabotuerDeath, models named by ArtIni.txt): SmExplosion (trike, dust scout), Explosion, MidExplosion, BigExplosion, AerialExplosion. Missiles and shells show only their hit's model. Blast stays as an unseen record, for the light and for blown-up bodies. Not explosions and left as they are: damage flames and smoke on hurt units, a falling aircraft's smoke trail, gun sparks.
<!-- SECTION:FINAL_SUMMARY:END -->
