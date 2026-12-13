# Not implemented yet

What the original game has that we don't do yet, or do only partly. Which units and buildings
we are missing is in [units.md](units.md). This list is about everything else. Where each of
these is in the original's executable is in [game-exe.md](game-exe.md).

## Models and their effects

- **Effect helpers in the models**: the parts whose names start with `?` or `#` are not
  drawn, except for lights and for faces with see-through `@` pictures (the tornado, the
  buildings' ground skirts). These include:
  - on the units' own models, muzzle flashes (`?bigflash…`) and tracer bullets
    (`?mgbullet…`): the flashes are drawn instead from the disc's `Explosion` models each
    gun's `TurretMuzzleFlash` names, whose glowing faces all show;
  - the windtraps' wind (`?leftwind`, `?rightwind`);
  - the palace's and the lightning gate's lightning (`?lightning…`);
  - Ordos shields (`?{SHIELD}`);
  - the sandworm's mouth (`?sandymouth`, `?worm02`).

  Many of these have picture slides in the model that would play once they are drawn.
- **The effects block of a model**: we read its animation runs, its picture slides (kind 7),
  its sounds (kind 9), its new pictures for parts (kind 6) and its particle systems with the
  frames its animation starts (kind 3) and stops (kind 4) them at. The models' particle
  systems run as GAME.EXE runs them (see [game-exe.md](game-exe.md#how-the-models-particle-systems-run)):
  the flame infantry's, flame tank's and chemical trooper's fire and gas, the carryalls' engine
  smoke and downwash, the flash and smoke as infantry die, the buildings' smoke, lights and
  flashes, the beacon's flare. Not done yet:
  - its other event kinds: 1, 2 (hiding and showing a part), 5, 8, 10–12;
  - a particle system's first number, its alpha and how its alpha changes, which GAME.EXE
    reads but its particles never use;
  - giving off no particles where the player cannot see, as the original does: ours are given
    off and not drawn there;
  - thinning them out when the game runs slowly, as the original does below 25 frames a
    second;
  - its lights casting light.

  Ours differ on purpose in one way: a building's particle whose picture is marked `%`, light
  of its own, and `@`, and keeps no alpha, is added to what is behind it as much as the alpha
  GAME.EXE makes it shows, where GAME.EXE lays it over by that alpha: as faint, never
  darkening. These are the `@!%Engine` flares on the Ordos buildings, the smelters and the
  Ordos hangar.
- **How the effects block is laid out**: the particle systems and the table of what the
  animation sets off at each frame are read as GAME.EXE reads them. The sounds, new pictures
  and slides are still found by a guess at the table that puts each one frame later than the
  table has it (TASK-262).
- **Animation runs played**: besides standing, moving, firing, deploying, harvesting and
  dying, a machine turning on the spot plays "Turn Left" or "Turn Right"; a soldier standing
  still plays "Idle 0" and "Idle 1" in turn, every 8 seconds (our own timing); on infantry
  rock he plays "Crouch" and "CrouchFire"; what lands plays "Land" and "Takeoff" as far as it
  has come down or gone up; a harvester unloads through "Harv Unload Start", "Hold" and
  "End". Firing on the move, only the parts its "Fire 0" moves and its "Move" does not play
  firing: the rest goes on moving, as a buzzsaw's wheel.
- **Animation runs not played**:
  - starting and stopping ("Move Start", "Move Stop");
  - "Explode", on 32 models: a machine blows apart in our own way;
  - "Leeched", on 17 machines;
  - soldiers lying down and crawling ("Lay Down", "Lay Down Fire", "Crawl", "StandToLayDown",
    "LayDownToStand");
  - aircraft between flying and hovering ("FlyToHover", "HoverToFly");
  - the carryall's pick-up ("StartPickup", "Pickup", "EndPickup");
  - sinking into and coming up out of the sand ("Sink", "SinkHold", "Surface") and "Move
    Special", on the trike, the buzzsaw and the dust scout;
  - the repair vehicle's arms ("Repair Arms Out", "Hold", "In");
  - the Kobra's "Fire 2", the contaminator's "Born".
- **Deaths without the disc**: our ragdoll is commented out, so without the disc's models a
  dead soldier is not shown. A wound comes from the last weapon that hurt the soldier; mines,
  the superweapon and the saw count as shots.
- **Smoke from buildings** comes from the models' particle systems where the disc is read;
  without it, from our own pipe and stack positions on the deployed MCV, the refinery and the
  factory, and a beacon's puffs from the figures of its model's effect 269, taken by hand.
- **Tracks** start their picture from the beginning again whenever a machine stops. The
  original probably keeps them where they were.
- **Firing points** are taken from each model's rest pose, with its aim. The barrel's recoil
  during "Fire" is not taken into account.
- **A deployed Kobra** swings its raised cannon round on the model's `gunpivot` at the
  original's 4° an update and raises it as other guns do. The original's limits of ±190° round
  and −90°…30° up (`ORKobraDeployedGun`) are not kept, nor its 4° an update for raising.
- **Lower-detail models**: only the `_H0` models are read.
- **Invisible units**: their own side sees them painted with the disc's `hackedstealth0–7`
  shimmer, one frame per update and seen through as much as it shows. The original's shimmer
  also wavers a little, which we don't draw. Scouts and the Atreides APC, the rules'
  `StealthedWhenStill`, show while they move and go invisible once still for `StealthDelay`
  (30 updates). After firing, units stay seen for 4 seconds, not the rules'
  `StealthDelayAfterFiring` of 10 updates. The rules make the Atreides sniper
  `StealthedWhenStill` too; ours goes invisible only with all three medals.
- **Debris**: what is destroyed throws 10 pieces of its rules' `Debris` (its art list's
  `Xaf`, `debris.xaf`, `debris1.xaf` or `debris2.xaf`, read as the `.xbf` of that name in
  `debris\`), thrown and moved as the original's `debris.cpp` does (`0x4a15a0`, `0x4a1060`).
  Not done yet: the smoke trail each kind's `MissileTrail` keys give it; a model's parts
  whose names have `%` and no `#`, which the original throws off as pieces of their own
  (`0x4fcab0`, through `0x4a1840`); and a bullet's `Debris`. Our own vehicles' triangles
  still fly apart (`Shatter`) besides.

## Lights

- **Searchlights** light the ground where their beams end: each `?Spotlight` beam of a disc
  model, as posed that moment, and a deployed MCV's sweeping beam, throw a pale pool of light
  there, at full white as a light of the original's Direct3D adds itself, and on top of the
  ground's wash. There are more beams than the 16 lights the backends take: those nearest
  where the camera looks go first, after fire. How bright and wide the original's are is our
  guess, and whether it lights them by day as well: the disc's data does not say.

- **The glow of the original's lights** is drawn: searchlight beams, the spots they throw,
  lamps and flares. They do not light anything around them. Only explosions, fires, eruptions
  and gunfire do.
- **The map's light file**: lines 4 and 5 of `test.lit` light the models, taken as their
  ambient light and sunlight; lines 2 and 3 the ground, wash and all. That is our reading: on
  every map the second pair is darker than the first in the same hue, and the wash (`test.CPT`)
  holds only the colors of the sand and rock, with no shading in it, so it is lit as the
  ground is: blue on a map lit blue, such as the Atreides' first. The names are not on the
  disc.

## Maps

- **The map's edges**: the land fades smoothly to black over the last square to each edge.
  The width is our guess, as the disc gives no figure. Units and buildings standing there are not darkened, and only
  the Metal backend draws it.
- **The sea** (faces painted `sea.tga` or `icesea.tga`) is drawn with our own water shader,
  not the original's picture. The disc's maps have no sea bed, so the sea is drawn as
  `SEA_DEPTH` deep everywhere and doesn't grow shallow near the shore. Its mirror lies at the
  lowest of it, which on a river that falls (Caladan: River Delta) is a little under parts of
  it. Only the Metal backend draws it as water.
- **Campaign map names** come from their folders, such as "Draconis Iv Hw" or "Hk Start". The
  game's text names only three of them.
- **Campaign maps with only one start** are listed, but a skirmish needs more.
- **The map dropdown** doesn't show that there are more columns to scroll to.
- **Bridges**: the land mesh shows them, but the height grid has only their decks, and what is
  under them counts as cliff.

## Units at work

- **Harvesting**: a harvester stops on each spot and eats it for 6 seconds, its scoop going
  down, eating and coming up by its "Harv Eat Start", "Hold" and "End", then drives on to the
  nearest spot a short way ahead. It fills in 30 seconds of eating. Both times are guesses:
  the rules give no rate, and the sand is not used up.
- **Unreachable spice**: a harvester looks for the nearest spice it can drive onto, not the
  nearest it can get to. Spice cut off from it, such as on a rise of its own, keeps drawing
  it back.
- **Groups and the stairs**: a group with any vehicle in it is only sent to spots vehicles can
  reach, even its infantry.

## The rules' general figures

GAME.EXE reads `[General]` into its rules (`CWorldAttrib::GeneralAttributes`, the switch at
0x529387). Of those we had left out, these are now used as it uses them: `RepairRate` with
its own `RepairCostPercent` of 50, `SellCostPercent`'s 50, the `CashDeliveryWhenNoSpice`
figures, `HarvReplacementDelay`, `MaxBuildingPlacementTileDist`, `RepairTileRange` and
`MinCarryTileDist`, `RearmRate` (a shot back for each weapon of what stands on a landing pad every 50 updates), `AdvCarryallPickupEnemyDelay` (an advanced carryall holds an enemy vehicle 60 updates before it lifts it), `HeightRangeBonus` with `HeightBonusLevel1` and `2`, and `BulletGravity`.
`InfDamageRangeBonus` is read but used by nothing in GAME.EXE, so it does nothing in the
original either. Not done yet, each read somewhere in GAME.EXE: `SpiceValue` (GAME.EXE's own
100 against the rules' 200; where it counts was not made out), `FogRegrowRate` and `SuppressionDelay` with `SuppressionProb` (infantry hit
is pinned down, 1 time in 5, for 200 updates: what being pinned does was not made out).

## Weapons

Health, armour and damage are the original's `Rules.txt` ones, divided by six so that its
infantry's 600 are our 100: each unit's `Health` and `Armour`, each turret's bullet `Damage`
and its warhead's share against each armour from `[WarheadTypes]`, and each turret's
`ReloadCount` at 25 updates a second. Not done yet:

- **Salvos and sprays** keep our own rhythm: the missile tank's, ornithopter's, gunship's and
  rocket turret's salvos and the Minotaurus's four cannons, and flame and gas sprays. A spray
  hit is the share of the original's shot that falls in its time. A spray's run of firing,
  with the particles its model gives off, plays again each time its gun has reloaded, as the
  original's continuous fire does.
- **Our own numbers** are still used for the gas a cistern leaves, the Tleilaxu's poison and
  the buzzsaw's saw.
- **The superweapons** take the rules' figures: each charges for its kind's `BuildTime` in
  updates (Death Hand 5184, Hawk Strike 4536, Chaos Lightning 6220) from its palace being
  finished and from each launch; its palace opens for its model's `Move Start`, then it goes
  at its `Speed` (40, `Hawk_B`'s 16, `Beserk_B`'s 32 an update). The Death Hand sets off
  `DeathHandBomb` (5000, `Death_W`, 96 all the way out, sparing its own side) and leaves its
  `DeathHandSplat` for 1000 updates, which sets off `DeathHandSplat_B` (15, 320,
  `DeathHandSplat_W`, friend and foe) each update; a deployed Devastator sets off the same
  bomb without the splat. `Hawk_B` and `Beserk_B` hurt the enemy within 128, up to what
  flies, then mark what the rules give a `HawkEffect` or `ChaosEffect`: the hawk's flee for
  `HawkStrikeDuration` to the nearest edge and leave over it; the lightning's go after their
  own side's nearest within sight for `LightningDuration`. Our readings, as the executable
  reads these keys by table and its code for them is not traced: the missile's arc (as high
  as half the way), the splat's bullet going off every update, `Continuous` taken as
  landing where sent rather than along the way, whether those marked still take the
  bullet's damage, and who the computer fires at (where the enemy's struck things cost the
  most).
- **Sight and reach**: each unit sees as far as the first figure of its rules' `ViewRange`
  (a construction yard 10, as other buildings) and fires as far as its bullet's `MaxRange`;
  ours always sees at least as far as it can fire.
- **High ground**: what stands at GAME.EXE's height 64 or above (`HeightBonusLevel1`), and
  again at 96 (`HeightBonusLevel2`), fires and sees `HeightRangeBonus` (1) tile farther for
  each, as GAME.EXE's `0x4c3920` counts the levels from its own height. Not for what flies,
  nor what the rules say `GetsHeightAdvantage = FALSE` (most turrets, light infantry, quick
  machines). What it lobs gains nothing: a `Trajectory` bullet reaches its `MaxRange`, as
  GAME.EXE takes it.
- **Infantry rock**: only soldiers go onto it. There they take half of what hits them (their
  `Armour`'s `50, InfRock`), reach `InfRockRangeBonus` (2) tiles farther, the contaminator
  aside, and machines cannot run them over. A machine sees onto it as far as the second
  figure of its `ViewRange` (8 for most, a harvester 6, an MCV 14): our reading of a figure
  the rules give only to machines, which never stand there.
- **Projectiles** fly and burst as their bullets: missiles at their `Speed` and `TurnRate`
  per update, straight until their `HomingDelay` and straight for good if not `Homing` (the
  Devastator's plasma); bursts as far as `BlastRadius`, weaker outwards unless
  `ReduceDamageWithDistance` is false, and hurting friends by `FriendlyDamageAmount`. Still
  ours: how fast the Minotaurus's and the Maker's shells fly and the arc they take, the bomb's
  `Speed` of 8 we do not use, `MinRange`, and the bursts of bullets that strike at once (the
  Kindjal's and the Kobra's 64 on its tracks), which hurt only what they hit.
- **Lobbed shots**: a `Trajectory` bullet (the mortar's, inkvine's, deployed Kobra's, gas
  turret's and leech's) leaves at √(`MaxRange` × `BulletGravity`), as fast as carries it its
  reach at 45° on the flat, and falls by `BulletGravity` (1) each update, as GAME.EXE's
  `0x5500d0` and `0x4893a0` have it. Of the two angles that land it on its target (`0x5537a0`),
  it takes one its gun raises to, between its turret joints' `TurretMaxXRotation` and
  `TurretMinXRotation`, the nearer the middle if both are; with neither, it is not fired.
  The Eye in the Sky's bombs fall by the same gravity.
- **How shots look**: each gun's muzzle flash, from its turret's `TurretMuzzleFlash`, and each
  bullet in flight are the disc's models the art list names (`missile`, `shell`,
  `mortarshell`, `trailmissile`, `devplasma`, `gasrocket`…), played as they are made. Bullets
  that strike at once (`Speed = -1`) have nothing in flight but our streak. Where a shot
  hits, its `ExplosionType` model (`mghit`, `shellhit`, `missilehit`, `sniperhit`,
  `deviatehit`, `bloodsplat`) is only boxes marking where its sparks fly, from the model's
  effects block we don't read: our own sparks and flash show there. Only the inkvine's splat
  has faces to draw.
- **Shields**: the deviator's, the laser tank's and the Ordos APC's (`ShieldHealth` 800, 300
  and 500) take every hit until one breaks them, and come back at `CanSelfRepairShield`'s 1 an
  update, going up again only once whole, as GAME.EXE has them; a bar under the health bar
  shows them. Not done: the shield's look on the model (`?{SHIELD}`), and its sounds: the
  rules' `ShieldOn` and `ShieldOff` are in none of the disc's sound tables, so nothing plays.
  While a shield is up, GAME.EXE also spares the unit `HitSlowDownAmount`, which we lack.
  A laser (`IsLaser`: the laser tank's `Laser_B`, the elite Sardaukar's `InfLaser_B`) that
  hits a shield that is up destroys both what it hit and what fired it, as GAME.EXE's damage
  does; both blow up as they die, but the `LaserHit` GAME.EXE puts at each is not drawn.
- **The sonic wave** of the sonic tank and the Fedaykin is `Continuous`: ours flies straight
  at its `Speed` to its `MaxRange` and hurts each unit it goes through once, by its shot's
  `Damage`, friends by `FriendlyDamageAmount`. Its width, half a tile beyond touching, is ours:
  the rules give none, and how GAME.EXE spreads a continuous shot's damage over time was not
  traced. Its model plays from its first frame as it leaves the gun and gives off its own flashes
  and sand, as the disc has them.
- **The worm rider** comes and goes in place of its Fedaykin, the same unit. Not done: the
  worm's rising and sinking runs (GAME.EXE waits for them), the thumper's own look and sound,
  and GAME.EXE's retry when the worm has no room to come up; ours always has.
- **The leech** feeds and breeds as GAME.EXE's (0x488b6e, 0x55ec80). Its larva shows on its
  vehicle as the model's `?~~2{LEECH}` part. Not done: the warnings the player hears of a unit taken, and a
  leech dying once its side is beaten.
- **Cash with no spice**: on a skirmish map with no spice at all, each side gets 10000 to
  20000 now and then, every 4000 to 8000 updates, the rules' `CashDeliveryWhenNoSpice`
  figures, as GAME.EXE gives it (0x53e3c0). Its message, `GenResources`, is in none of the
  disc's text tables, so nothing is shown. Our spice never runs out, so a map that had some
  never comes to this.
- **The deviator** is built and fights as GAME.EXE's, but opponents never build one, nor
  use one as its own `AiUnitDeviator.cpp` would.
- **Difficulty**: in a skirmish the computer's sides build at the rules' `EasyBuildTime` to
  `HardBuildTime` and pay `EasyBuildCost` to `HardBuildCost` shares, the other end of them from
  the player's pick, as the rules' comments say (Hard: 75% of the time, half the cost). GAME.EXE
  takes the figures by each side's own difficulty (0x53c8b0); how it gives a computer's side
  its difficulty was not traced. The player builds at the rules' own figures, and campaign
  battles at normal. The AI's own `ai_difficulty.ini` is not read (TASK-158.3).
- **The repair vehicle** heals by our own rate. The rules' `RepairRate` is the buildings'
  (0x485880); what the repair vehicle mends by was not traced.
- **By house**: the original gives the Harkonnen engineer 600 health (ours 400 for every
  house) and the Atreides outpost 100 (ours 2500). A deployed MCV keeps the MCV's 4500 rather
  than the construction yard's 4000, though it is armoured as the yard.
- **Where these come from**: only `Rules.txt`.

## Power and upgrades

Windtraps make 100 power and buildings use `Rules.txt`'s `PowerUsed`; the barracks, refinery,
factory and outpost need a windtrap; the turrets marked `DisableWithLowPower` stop while
their owner is short. Buildings are upgraded from an Upgrades tab for their `UpgradeCost`,
and what is marked `UpgradedPrimaryRequired` waits for it. A refinery starts with its middle
pad and gains one, with a harvester, for each of its two upgrades (`RefineryDock`). Opponents
build windtraps to stay powered and upgrade once they have a few fighters. Not known or not
done:

- **What else low power does**: ours halves the pace of building, making and upgrading, and
  puts out the outpost's radar. The original's rule is not in its data files, which only
  name sounds and effects for it, `PowerDown`, `LowPower` and `RadarOff`.
- **How long an upgrade takes**: only the refinery pad has an `UpgradeBuildTime` (720); the
  others take as long as building the building.
- **Which building is upgraded**: the original speaks of the *primary* building of a kind.
  Ours upgrades the first one standing that is not, and each building counts for itself: one
  lost takes its upgrade with it.
- **`UpgradeTechLevel` and `TechLevel`** hold nothing back.
- **The pads' look**: a refinery's model slides each side pad out once its upgrade is done,
  the right one first, by its `Refinery Pad` sequences, and harvesters dock on the pads where
  the model has them. The rules' `DeployTile` and `DeployAngle` (45 degrees) are not used:
  the models' side pads stand 54 degrees out.
- **The mini-houses' upgraded units**: each is made at its upgraded building. The Guild's `GUNIABTank` is made at
  an upgraded palace. Deployed, it opens its portal and turns its gun off; sent anywhere
  then, it goes in and comes out there, and cannot be used for its `TeleportSleepTime`. Not done: its bolt hurting all it passes through (it hits its target
  only), its `Land` run, and opponents sending it through its portal.
- **The Ix projector** is made at an upgraded research centre. It turns to face +z before it
  deploys, as GAME.EXE's does, and holds its gun deployed. Sent then at a unit, an enemy with a
  click or anyone's with Control, it projects a replica of it 4 tiles ahead. Not as the
  original, or not known:
  - GAME.EXE checks the room for the replica over the projector's own tiles and those ahead
    by its tiles; ours checks only that the spot ahead is open ground with nobody on it;
  - a replica does nothing special: it neither harvests, deploys, captures, carries nor
    mends, as GAME.EXE's replica, a plain unit, does not. It may still pick up crates;
  - `ReplicaFlickerChanceWhenMoving` and `WhenStill` are 0 in the rules, so replicas never
    flicker; we have no flicker;
  - the original's cursor over what a deployed projector can copy is not known; ours is the
    attack cursor;
  - opponents never build or use a projector.
- **The power gauge** round the minimap shows the share of power to spare and the number;
  the original's bar is its own model (`Power%02d`).

- **Windtraps** blow their wind: the glowing streams (`?leftwind`, `?rightwind`, painted with
  `!%Wind.tga`) flow as their pictures slide, 0.05 a frame. Their turbine does not turn (the
  models give it no animation), and their ambient sound (`ambient6`, `HKAmbient4`,
  `ORAmbient3`) is not played.

## Walls

Walls are placed as the original's are: a click picks the first square, the route to the
cursor shows one square wide, a second click sets it, and a right click lets go of the first
square, then of the wall. The squares then go up one after another, 20 credits and 2.4
seconds each, `Rules.txt`'s `Cost` and `BuildTime` of 60 updates. Each square shows the disc's
piece for how it joins its owner's walls beside it. Not done yet:

- **How the original routes a wall**: the original places walls in a cursor mode of its
  own, which is not known. Ours takes the shortest way
  over free rock the player has seen, turning as few times as it can, and goes up to 12
  squares beyond the box round its two ends to get round what is in the way. Only its first
  square has to be near one of the player's buildings.
- **The placing cursor**: the original shows `placement\build_wall.xbf`; ours colours the
  squares as for other buildings.
- **Going up**: the original's `_HC` model shows a wall rising out of the ground. Ours goes up
  under the same crane as other buildings.
- **Sounds**: the original's `WallThud` as a square goes down.
- **Opponents** never build walls. The original's AI does, with its `MinMoneyToStartBuildingWalls`
  and gives up after a while ("AI has been building walls for %d minutes so aborting").
- **Ix walls**: the disc has `IX_Wall` pieces too, which nothing we have uses.

## Sounds

- **What plays**: the units' answers; every unit's firing, as its model's "Fire" run has it;
  and every unit's death: a soldier's from the run for its wound, a machine's or an
  aircraft's from its "Explode", and a building's or a tower's from its ruin's (`_H3`) model.
  Only what the player sees on the screen is heard.
- **Not played yet**, though the models and tables have them:
  - engines and moving ("Move Start", "Move", "Move Stop": `TrikeMove`, `HKTrackStartMove`…)
    and footsteps;
  - deploying and packing up (`KindjalDeploy`, `MortarDeploy`, `MCVDeploy`), and the
    Kobra's and the pop-up turret's rising;
  - aircraft taking off, flying and landing, and the carryalls picking up;
  - the harvester eating and unloading spice;
  - buildings' own loops (`HKAmbient1`, `ATFactoryNoise1`), their burning once badly
    damaged (`ATBurningLarge` in the `_H2` models), and building and construction sounds;
  - hits and explosions where shots land (`ShellDetonation`, `RocketDetonation`), apart from
    those in a soldier's death;
  - the interface (`UISFX.TXT`, `InterfaceSFX.txt`) and the mentat's speech.
- **Names that lead nowhere**: many models name sounds no loaded table has, such as
  `ATMedium1`, `ATLarge1`, `HKLarge1`, `ORSmall1`, `GunHit`, `Leech` and `Explode2.wav`. Only
  `ImportedSfx.txt` lists most of them, pointing at sounds that are in neither bag. `Sfx.txt`
  doesn't include that file, so the original likely plays nothing for them either, and
  neither do we. This leaves the carryalls, the MCV, the trike, the drone, the Eye in the
  Sky, the dust scout and the Devastator with no death sound.
- **Ruins missing from the disc**: the Ordos buildings, and the Harkonnen hangar, landing pad
  and refinery, have no `_H3` model, so they go up without a sound. So does the Harkonnen
  palace, whose ruin plays none.
- **The tables' settings**: we read `Volume` and `Limit`, and pick among a section's sounds in
  turn. `Range`, `Priority`, `Type`, `MinVolume`, `Delay`, `FShift`, `VShift`, `LoopLimit` and
  `Control`'s `attack` and `decay` are not read.
- **Where a sound is**: every sound plays at its section's volume and in the middle. It
  doesn't fade with distance from the camera or pan to where it is.
- **Radio static**: an aircraft's answers are laid over static in the original (its tables'
  `Control = random attack decay`). Only the speech plays.
- **The volume options**: Music Volume sets the music and the movies, Voice Volume the units'
  answers, and Sound Volume the battlefield's sounds. Movies play at the music's level, and
  the options are not kept between runs.
- **Many sounds at once**: the macOS backend plays up to 16 battlefield sounds together. Past
  that, a new one takes the place of the one that would end soonest.

## Camera

- **What follows the original**: its `CAMERA.INI`. The camera stands 1290 from what it looks
  at, divided by its zoom, which goes from 0.5 out to 1.25 in. It looks 50° down, turned 45°,
  and a battle opens from 0.35 out, turning 45° on its way in over 4 seconds. Its field of
  view is the original's own (GAME.EXE 0x575d39, 0x41ff2f): a focal length of 1000 pixels on
  a 640-wide screen, scaled with the width, so it sees about 35.5° across on any screen, and
  down that angle scaled by the screen's height over its width.
- **Not known yet**:
  - the keys the original turns and resets the camera with. Its commands are Rotate Left,
    Rotate Right and Reset Camera, but their default keys are not in a text file. We use `,`
    and `.` to turn by 15° and `/` to reset, and two fingers turning on a trackpad;
  - how far a wheel notch zooms. Ours moves a twentieth of the way;
  - `MinTilt`, `MaxTilt` and the inertia settings. With `InertiaAngle 0` the inertia does
    nothing, and nothing else is known to change the tilt.
- **The minimap** stays as it is when the camera turns.

## Interface

- **Build menus** list what can be made now, packed from the first cell in the order of the
  original's `[UnitTypes]` and `[BuildingTypes]`. Not done yet:
  - tech levels (`TechLevel`): nothing is held back by them;
  - the original's Next and Prev buttons, for a menu of more than 15: none of ours has that
    many;
  - the "New construction options" line when something new can be made.

- **The build menu's tabs** show the disc's symbols (the sidebar model's `infantrybody`,
  `vehiclebody` and `buildingbody`), glowing in their own pictures and turning round as their
  model's 100-frame runs play. A tab lights its own glow (`glowinfantry`, `glowtank`,
  `glowbuilding`) while something waits in it: a building ready to put down, or the charged
  superweapon among the vehicles. Not known: whether GAME.EXE turns them all the time or only
  at times, and what else lights a glow (its sidebar reads each icon's `GlowMesh` and
  `FlareMesh`, 0x4d0c5e, but what sets them off was not traced). Not done: the flares over the
  selected tab. The Upgrades tab shows its `upgradebuildings`; its Starport tab is our wide
  Starport button.

## What the battlefield says

The player hears the original's spoken messages off the first disc's `DIALOG.BAG`, the lines
its `UI_Comp.txt` gives: unit ready, training, construction started, ready to place,
construction complete, unit and building lost, building sold, base and harvester under
attack, low power, insufficient funds, upgrading, guard on and off, waypoints placed and
added, retreat, a superweapon launched and ready, an enemy's superweapon coming, victory and
defeat. The same line is not said again
within three seconds, an attack or low power within twenty. Not done yet:

- **The house's own voice**: the original's lines differ by house in a few places (the
  table gives Atreides their own "Structure ready to place"); most of ours are shared.
- **Priority and interrupting** (`Priority`, `Interrupt`, `TimeOut` in `Dialog.txt`): a new
  line cuts off the one playing.
- **Messages we have no event for**: buildings
  captured or stolen, leech and contamination, carryall under attack, reinforcements, the
  T-minus countdown, new construction options, "cannot build here", game loaded and saved.
- **Unit descriptions** (`UI-B…`) said when a unit is first shown.
- **The Mentat's mission lines** (`ScriptDialog.txt`, a house disc's `DIALOG.BAG`), which
  need the mission scripts to run.

## The campaign

Confirming a house plays its opening movie off its own disc (`A00_F00E` for the Atreides,
`O00_F00E` for the Ordos, `H01_F00E` for the Harkonnen, as `MOVIES.TXT` names them), or goes
straight on without the disc, then starts its first battle on the original's map for it
(`#u1`, `#u2`, `#u3`) with the 10 000 credits its script gives. Not done yet:

- **The first battle's script** (`ATStart.tok`, see `tok-format.md`) runs: both bases as it
  builds them, its reinforcements and attack waves when it brings them, the Mentat's lines,
  and its victory once the palace, outpost and hangar are destroyed. Its barrels blow up
  when shot (the original's `BarrelBomb`). Not yet: what its unknown functions do (the camera
  pointing at a wave, the attack orders of the waves, the veterancy it gives units), and how
  long an update is (taken as 0.1 s).
- **A script's sides** are sides of their own, each standing one way towards the others as
  the script says. Not yet: what a side a script makes starts with but money (none here),
  the point a headless chicken keeps to (the computer's `Holding Point`, taken as where the
  side's units stand round when told), how often its units run off again (taken as once a
  second), and a side's threats beyond whether it has any: the original's computer swaps a
  defender of its base of 30 or less for one of more out of its reserve (0x45e104), and it
  keeps no defence or reserve here.
- **What a map has standing on it**, listed in part `0xa0000007` of its `test.xbf` (name,
  square, facing), is put down for a scripted battle: walls, buildings and units of the
  sides by house, money crates, and of the rest the barrels, wrecks, spotlights, green smoke,
  a hanged figure and the Harkonnen factory frigate of the first battle. The rest of the
  campaign maps' kinds (towns, trees, the Fremen camps' tents, other crates such as the
  Sardaukar's, which hold a unit) are left out, and battles without a script get none. The
  two bytes after a square's column say whose a thing is, as GAME.EXE reads them (0x4e65c1):
  0 the player's, 1 the first computer player's, 2 and 3 nobody's (its sides 15 and 14).
  Barrels, wrecks and the like stay nobody's whatever the map says, though the Heighliner's
  barrels are the computer's there. A building stands with
  its front row on its point and its squares running to one side, a construction yard to
  both; worked out from the first battle's yard and frigate and their walls.
- **Mission scripts** of later battles are not run either: each is fought on the
  original's map for it as a skirmish is, against the house it is against.

Between battles there is the strategic battle map: Arrakis's 33 territories with the
shapes, neighbours and first owners of the original's `campaign.xbf` and campaign data, its
homeworlds, the phases and tech levels of `PhaseRules.txt`, the Heighliner, homeworld
defence (or the Harkonnen's Copec or Gunseng side), homeworld attack and last missions they
jump to, the other houses' attacks with the question to defend or give up, the Mentat's
briefing and the new units screen of `NEWUNITS.INI`. Not like the original yet:

- **The map is drawn flat** in the houses' colours, not as the original's 3D scene with its
  planet, zoom, rings and Heighliners, and without its music.
- **The other houses' turns** are by chance: each attacks half the time, and between
  themselves wins half the time. The original works it out of the armies' reserves
  (`Difficulty.txt`, reserves and reinforcements), which are not kept.
- **Reserves**, moving them and retreated units, are not there.
- **Which script and briefing text** goes with a territory is not known: the briefing shows
  the battle, the enemy and the map, not the Mentat's words.
- **Which side's mission is which** for the Harkonnen (`#v1` for Copec, `#c1` for Gunseng)
  is a guess, as are the enemies of the missions off Arrakis (the house holding most).
- **The tech level** does not yet limit what can be built in battle.
- **Saving the campaign**: leaving it for the main menu ends it.
- **The end mission** with the Emperor Worm (task 34).

## Sandworms

Surface worms, worms from below and their wormsigns follow the original's worm manager
(`units::Worms`). Not done yet:

- **Shooting a worm**: a surface worm has a body among the units (`Role::SurfaceWorm`), as
  the original's worm is a unit, nobody's: everyone fires on it by themselves and can be sent
  at it, and what hurts the body hurts the worm, which goes below once under the rules'
  `SurfaceWormDisappearHealth` (25%). Its armour is our guess, `None`, the rules giving it
  none; whether the original's units fire on it unprompted, as ours do, was not traced
  (GAME.EXE's side relations, 0x53b480). Worms from below, `CanDie = FALSE`, cannot be hurt.
- **What a worm eats leaves no wreck or body** in the original; ours die as if shot.
- **The surface worm's wormsign trail**: its timings beyond the one-in-30 chance each update
  are a guess.
- **Where a surface worm surfaces**: the original places it near its random square if that
  square is not sand (0x5953e0); ours then waits for another roll.

## The other discs

The game looks for its four discs as `/Volumes/EMPEROR1` to `4`. The one that installs it has
what every house shares; a house's own (the second is the Atreides') has that house's music,
movies and briefings. Battle music plays the long tracks of every music bag found, one bag
after another, round and round. Not done yet:

- **A house disc's menu, map and score music** (`AT_Menu1`, `AT_Map1`, `AT_Score1a`) is not
  used: the menus play the first disc's `IN_Menu`.
- **Which music a mission asks for**: every long track plays in turn, whatever the house.
- **A house disc's dialogue bag** (`DIALOG.BAG`, 1163 lines on the Atreides') is not read.
- **Discs mounted under other names**, or copied to a folder, are not found.

## Starport

A starport (1500, needing a hangar; the palace needs it) opens the Starport menu: what the
original marks `Starportable` among what we have, each at a price that moves every 60
seconds by up to 40% either way, with a stock that has a 90% chance of one more every 40
seconds. Up to six go on an order, paid at once, and the frigate brings them 100 seconds
later, as the original's `[General]` rules say. Not as the original, or not known:

- **The frigate** is not seen: what it brings appears by the starport as from a factory. The
  original's flies in (`Frigate`), lands and can be shot at; `FrigateTimeout` is unused.
- **Stock**: how much the merchants start with and the most they hold are ours (up to 3, and
  6). Units the house could not build yet are sold all the same, as we believe the original
  does.
- **Purchase and Cancel** are the menu's last two cells; the original has buttons of its own.
- **Opponents** never order from a starport, nor build one.
- **The sonic tank, the Imperial and Guild units** on the original's list: we have none.

## Sidebar buttons

The five small buttons are the original's, each with its symbol from the sidebar's model:
Repair, Sell, Waypoint, Retreat and Guard. The two wide ones open the Upgrades and Starport
menus, as its tabs of those names do. Not as the original, or not known:

- **Repair** mends a building at the rules' `RepairRate`, 12 every 10 updates, and a whole
  repair costs half its price, GAME.EXE's own `RepairCostPercent` of 50 (0x485880). The
  original pays and mends in steps every 10 updates and waits while a step's price is short;
  ours goes on smoothly, a credit at a time.
- **Retreat** asks with a line of chat and gives the battle up on a second click within five
  seconds. The original asks in a pop-up (`RetreatPopUp`), and takes the units off the map in
  a campaign.
- **Guard mode** sends a unit after enemies within the original's `GuardTileRange` of 12
  tiles of where it was put on guard, and back. What else the original's does is not known.
- **Waypoints** show as flags. The original has its own markers (`Waypoints\WP_*.xbf`) and
  can close a route into a loop.
- **The buttons' look**: flat symbols on our buttons; the original's glow and spin
  (`AnimMesh`), with flares.
- **Deploy** has no button any more: the D key, or a click on the unit, as before.

## Menus

The main menu and the single player menu show the original's own scene off the disc,
`frontend\main.xbf`: its ring frame, title, Arrakis turning, glows, nebulas, horizons and the
tunnel of glyphs, drawn flat from where its camera stands, with our buttons where its own
are. Not done yet:

- **The storm clouds over Arrakis** (the scene's `cloud`) are left out: with what we read of
  them they come out as blocks.
- **The buttons** are ours, with our font. The original's are text in its own font
  (`FONT\STANDARD.MAP`) with a box and a highlight (`@button_64.tga`), and sounds
  (`NavButtonClick`, `NavButtonRollOver`).
- **Every other screen** has its own scene we do not show yet: `Options.xbf`,
  `HouseSelect.XBF`, `Wol_SetupSkirmish.XBF` (the skirmish setup), `campaign.xbf`,
  `Credits.xbf`, `ingameoptions.xbf`, `popup.xbf` and the score screens. The load and save
  screen has its parts where `loadsave.xbf` puts them once open, drawn as flat boxes of
  ours, not the scene itself.
- **The stars** (`#star…`) and whatever else its marked objects stand for.
- **How it moves between menus**: the original's buttons slide (their meshes are animated).
- **Pictures** are cut to 128-pixel tiles, at most four a side: the 512-pixel title and
  rings are whole, anything larger would be shrunk.
- **Wide screens**: the original's view is 4:3; ours fills the height and shows what the
  scene has beyond its sides.

## Saved games

A battle, a skirmish's or a campaign's, is saved from the battlefield's menu and the
campaign from its map between battles, and loaded from the single player menu or the
battlefield's. The campaign saves itself as a chapter opens, under the original's names for
them (`ATREIDES Chapter 1`). Each save is an `.igs` file laid out as the original's: its
header, its table of tags, its zlib block and its closing tag. Saves live in the folder each
system keeps a user's data in, not in the game's own `SAVED_GAMES`. Not done yet:

- **The original's saved games** are listed but cannot be loaded: their tags hold the
  original's objects as they lay in its memory (`CWorld::Save` at 0x596ff0 writes them so),
  which only the original's own classes could make sense of. Nor can the original read ours.
- **What the original's header holds** that we do not know the meaning of, the number of its
  build at +0x0c and the kind of game at +0x10, we write as 0.
- **A saved game of an older version of ours**: what is in our tags changes as the game does,
  and one saved before is not read.
- **Dragging the list's scroll bar**: its arrows and the mouse wheel scroll it.
- **"Game saved"** is written in the chat, not said (`GameSaved` in `UISPOKEN.TXT`).
- **The co-op campaign's autosave** (`CoopCampaignAutoSave.igc`), as there is no co-op.

## Other platforms

- **Windows and Linux**: their backends (`shim/windows_d3d11.c`, `shim/linux_vulkan.c`) draw
  only the flat picture. They have no lit 3D world, so no model pictures, map wash, decals,
  glows or spice on the ground. Their picture, wash and sound calls do nothing, the
  battlefield's sounds too.
