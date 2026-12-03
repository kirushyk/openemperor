# Units

Every unit and building the original game has, next to ours, to keep track of what is still
missing. The original's names are the ones in its `Rules.txt`, from its `[UnitTypes]` and
`[BuildingTypes]` lists, and its models are the ones its `ArtIni.txt` names. Ours are the
English names the original shows, from its `Text strings.txt`, without the house in front.
In our code each one is named after the original's name in Rust case, as `Role::HkBuzzsaw` for
`HKBuzzsaw`; what every house shares goes without a house, as `Role::Scout` or `Role::Helipad`.

The **Drawn as** column says what is drawn while the original disc is mounted:

- **Disc**: the original's model, with its own textures and animations;
- **Ours**: our own model, because the disc has no model for it or we don't use it yet;
- **—**: we don't have the unit at all.

Without the disc, everything we have is drawn with our own models.

## Infantry

| Original | House | Ours | Built by (ours) | Drawn as | Notes |
| --- | --- | --- | --- | --- | --- |
| ATScout | Atreides | Scout | every house | Disc | Each house gets its own scout model. |
| HKScout | Harkonnen | Scout | every house | Disc | |
| ORScout | Ordos | Scout | every house | Disc | |
| ATEngineer | Atreides | Engineer | every house | Disc | Each house gets its own engineer model. |
| HKEngineer | Harkonnen | Engineer | every house | Disc | |
| OREngineer | Ordos | Engineer | every house | Disc | |
| ATInfantry | Atreides | Infantry | Atreides | Disc | |
| ATSniper | Atreides | Sniper | Atreides | Disc | |
| ATKindjal | Atreides | Kindjal Infantry | Atreides | Disc | Plays its deployed actions while dug in. |
| HKLightInf | Harkonnen | Light Infantry | Harkonnen | Disc | |
| HKTrooper | Harkonnen | Trooper | Harkonnen | Disc | |
| HKFlamer | Harkonnen | Flamethrower Infantry | Harkonnen | Disc | |
| ORChemical | Ordos | Chemical Trooper | Ordos | Disc | |
| ORSaboteur | Ordos | Saboteur | Ordos | Disc | |
| ORMortar | Ordos | Mortar Infantry | Ordos | Disc | Plays its deployed actions while dug in. |
| ORAATrooper | Ordos | AA Trooper: the trooper's homing `HEATInf_B`, every 40 updates, at the ground and the air | Ordos | Disc | |

## Vehicles

| Original | House | Ours | Built by (ours) | Drawn as | Notes |
| --- | --- | --- | --- | --- | --- |
| Harvester | all | Harvester | every house | Disc | |
| MCV | all | MCV | every house | Disc | Deployed, it is drawn as its house's construction yard. |
| HKAssault | Harkonnen | Assault Tank | Harkonnen | Disc | |
| HKBuzzsaw | Harkonnen | Buzzsaw | Harkonnen | Disc | |
| HKFlame | Harkonnen | Flame Tank | Harkonnen | Disc | |
| HKInkVine | Harkonnen | Inkvine Catapult | Harkonnen | Disc | |
| HKMissile | Harkonnen | Missile Tank | Harkonnen | Disc | |
| HKDevastator | Harkonnen | Devastator | Harkonnen | Disc | |
| ATTrike | Atreides | Sand Bike | Atreides | Disc | |
| ATMongoose | Atreides | Mongoose | Atreides | Disc | |
| ATMinotaurus | Atreides | Minotaurus | Atreides | Disc | |
| ATAPC | Atreides | APC | Atreides | Disc | |
| ATRepairUnit | Atreides | Repair Vehicle | Atreides | Disc | |
| ATSonicTank | Atreides | Sonic Tank: its sonic wave (`Sound_B`, 10 tiles) flies straight to its range and hurts everyone it passes through once, friends by half | Atreides | Disc | Factory and starport |
| ORDustScout | Ordos | Dust Scout | Ordos | Disc | |
| ORLaserTank | Ordos | Laser Tank | Ordos | Disc | |
| ORKobra | Ordos | Kobra | Ordos | Disc | |
| ORAPC | Ordos | APC | Ordos | Disc | |
| ORDeviator | Ordos | Deviator: its gas (`Deviate_B`, 8 tiles) turns a machine it hits to its side for `DeviateDuration` (500 updates, 20 s) and does it no harm; soldiers and buildings it hurts. Shielded (`ShieldHealth` 800) | Ordos | Disc | Factory and starport |

## Aircraft

| Original | House | Ours | Built by (ours) | Drawn as | Notes |
| --- | --- | --- | --- | --- | --- |
| Carryall | all | Carryall | every house | Disc | |
| ATADVCarryall | Atreides | Advanced Carryall | every house | Disc | Each house gets its own model. |
| HKADVCarryall | Harkonnen | Advanced Carryall | every house | Disc | |
| ORADVCarryall | Ordos | Advanced Carryall | every house | Disc | |
| ATOrni | Atreides | Ornithopter | every house | Disc | Only House Atreides has it in the original. |
| HKGunship | Harkonnen | Gunship | Harkonnen | Disc | |
| ATADP | Atreides | Air Drone | Atreides | Disc | |
| HKADP | Harkonnen | Air Defense Platform | every house | Disc | Only House Harkonnen has it in the original. |
| ORADP | Ordos | Anti-Aircraft Mine | Ordos | Disc | |
| OREITS | Ordos | Eye in the Sky | Ordos | Disc | |

## Superweapons

| Original | House | Ours | Drawn as | Notes |
| --- | --- | --- | --- | --- |
| ATHawkWeapon | Atreides | Hawk Strike | Disc | ATPalaceBeam at the palace, ATHawkStrike where it lands, HawkHit over what flees. |
| HKDeathHand | Harkonnen | Death Hand | Disc | The HK_Deathhand missile from the palace's raised warhead, DHBigExplosion, the deathhandhit2 stain. |
| ORBeamWeapon | Ordos | Chaos Lightning | Disc | ORPalaceLightning at the palace, OrdosLightning where it lands, SFX_Chaos_0–2 over what turns. |

## Towers

| Original | House | Ours | Drawn as | Notes |
| --- | --- | --- | --- | --- |
| ATPillbox | Atreides | Machinegun Post | Disc | |
| ATRocketTurret | Atreides | Rocket Turret | Disc | |
| HKFlameTurret | Harkonnen | Flame-Turret | Disc | |
| HKGunTurret | Harkonnen | Gun-Turret | Disc | |
| ORGasTurret | Ordos | Gas Turret | Disc | |
| ORPopUpTurret | Ordos | Pop-up Turret | Disc | |

## Buildings

Each house has its own model of each of these.

A building takes up the squares its rules' `Occupy` rows give it, front row first, and keeps
what is on the ground off only those marked `b`. Squares marked `n` are open ground, `d` and
`p` the decks and pads machines drive onto, and `s` room kept clear: no other building may go
up on the rows of it in front of a building's plot, which is where harvesters come round to
back onto a refinery's pads. Its plan, shown and checked as it is placed, is those squares
less the open ground, as the original's: not always a rectangle. Nobody is sent to stand on a
deck or pad. The incidental
buildings and scenery with such rows have them too. How the original reads the letters is in
[game-exe.md](game-exe.md).

| Original | Ours | Drawn as | Notes |
| --- | --- | --- | --- |
| ConYard | the deployed MCV | Disc | |
| Barracks | Barracks | Disc | |
| Factory | Factory | Disc | |
| Hanger | Hangar | Disc | |
| Helipad | Landing Pad | Disc for Atreides and Harkonnen, ours for Ordos | The original gives House Ordos no landing pad. We give it one, drawn with our model. |
| Refinery | Refinery | Disc | Harvesters dock on the model's pads. |
| RefineryDock | a Refinery's upgrade: its second and third pad | part of the Refinery's model | Each brings a harvester, as the original's, and its pad slides out of the model once done. |
| Outpost | Outpost | Disc | |
| Palace | Atreides Palace, Harkonnen Palace, Ordos Palace | Disc | |
| SmWindtrap | Windtrap | Disc | Makes 100 power. |
| Wall | Wall | Disc | Each house's six pieces (alone, end, middle, corner, T, cross), turned to join the walls beside it. |
| Starport | Starport | Disc | Orders units from off the planet at moving prices. |
| FactoryFrigate | — | — | |
| Smelter | — | — | Left out of the original's own build list (commented out). |

## The small factions

In a skirmish, the player can put up the main building of each mini-house they are allied
with. It is in the Buildings menu after the palace, and it needs a construction yard and,
as `Rules.txt` says, a factory or a barracks. It costs what `Rules.txt` says. It is drawn with
the disc's model, or without the disc with our plain block.

Each main building makes its mini-house's first unit, which is in the Infantry menu after the
house's own five (the Vehicles menu has no room left). Their cost, health, build time and
speed come from `Rules.txt`, as every kind's do: its own house's section's `Cost`, `Health`
and `BuildTime`. They are drawn with
the disc's models; without the disc, soldiers are our plain soldier, the Infiltrator our
Atreides APC, and the Maker our Inkvine. The other units need an upgraded main building, and
we have no upgrades yet (TASK-16). The drop ship is called in, not built.

| Faction | Original units | Ours | Original building | Ours | Needs |
| --- | --- | --- | --- | --- | --- |
| Ix | IXInfiltrator | Ixian Infiltrator: unseen and unarmed; deployed, it blows up with a saboteur's bomb | IXResCentre | House of Ix | Factory |
| Ix | IXProjector | Projector: a machine gun; deployed, it projects a replica of a unit it is sent at, 4 tiles ahead, which lasts 240 s, fades when hit, and fires shots of 100 | IXResCentre (upgraded) | House of Ix | Factory |
| Tleilaxu | TLContaminator | Tleilaxu Contaminator: stabs up close; doesn't turn whom it kills yet | TLFleshVat | Tleilaxu Flesh Vat | Factory |
| Tleilaxu | TLLeech | Leech: lobs a leech (`Leech_B`, 7 tiles) that feeds on an enemy vehicle, 2 an update, until it dies and a new leech comes out of it; its own side's fire wears the leech out | TLFleshVat (upgraded) | Tleilaxu Flesh Vat | Factory |
| Sardaukar | IMSardaukar | Imperial Sardaukar: a heavy machine gun | IMBarracks | Sardaukar Barracks | Barracks |
| Sardaukar | IMADVSardaukar | Elite Sardaukar: an infantry laser (`InfLaser_B`, 10 tiles, at the air too), and his knife (`Stab_B`) on soldiers within 5 tiles | IMBarracks (upgraded) | Sardaukar Barracks | Barracks |
| Sardaukar | IMDropShip | — | | | |
| Fremen | FRFremen | Fremen Warrior: unseen until it fires, with a sniper's rifle | FRCamp | Fremen Camp | Barracks |
| Fremen | FRADVFremen | Fremen Fedaykin: unseen until it fires, with the weaker, shorter sonic wave (`SoundInf_B`, 5 tiles) | FRCamp (upgraded) | Fremen Camp | Barracks |
| Fremen | WormRider | Worm Rider: deployed on sand, a Fedaykin's thumper calls a worm after 100 and up to 2100 updates, its sign showing 100 before; he rides it through the sand only, biting (`Worm_b`), for `WormRiderLifespan` (40 s), then walks again where it sank | — | | |
| Guild | GUMaker | Guild Maker: lobs a heavy shell far off | GUPalace | Guild Palace | Factory |
| Guild | GUNIABTank | NIAB Tank: an electrical bolt; deployed, a portal to anywhere | GUPalace (upgraded) | Guild Palace | Factory |

## Campaign, neutral and scenery units

These appear in the original's missions or as scenery, not in a skirmish. We have none of them.

| Kind | Original |
| --- | --- |
| Campaign characters | IMGeneral, ATGeneral, HKGeneral, ORGeneral, IXScientist, TLScientist, IXSlave, CubScout, ATMilitia, StoryFRFremen, StoryFRADVFremen |
| Sandworms | SmallWorm, SurfaceWorm, BigWorm |
| Neutral vehicles and people | INYak, INYakHauder, INYakRider, INSandCrawler, INBuggy, INMedicalVehicle, INFemaleCiv, INMaleCiv, INTLTransport, INIXTransport, INTLWalker, INFRBiker, GUWormCatcher, SMQuad |
| Used by the game itself | Frigate, FakeHarvester, StuntATADVCarryall |
| Left out of the original's own list (commented out) | Scout (shared by every house), Thumper, Scavenger |
