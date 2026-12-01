# Infantry and vehicles a skirmish cannot build

Every unit `Rules.txt` lists under `[UnitTypes]` that no side can build in a skirmish, as
[not-buildable-in-skirmish.md](not-buildable-in-skirmish.md) lists the buildings. A skirmish
side is one of the three great houses. It builds its own house's units, the `Harvester`,
`MCV` and `Carryall` every house has, and, allied with a sub-house, what that sub-house's main
building makes: the Tleilaxu `TLContaminator` and `TLLeech`, the Ix `IXInfiltrator` and
`IXProjector`, the Guild `GUMaker` and `GUNIABTank`, the Imperial `IMSardaukar` and
`IMADVSardaukar`, or the Fremen `FRFremen` and `FRADVFremen`. Everything else is below.
None of these has a `PrimaryBuilding`, the building that makes it, unless the table says
otherwise.

## Infantry

| Rules name | House | Why |
| --- | --- | --- |
| `IMGeneral` | Imperial | A story character |
| `ATGeneral` | Atreides | A story character |
| `HKGeneral` | Harkonnen | A story character |
| `ORGeneral` | Ordos | A story character |
| `DukeAchillus` | Atreides | A story character |
| `IXScientist` | Ix | A story character |
| `TLScientist` | Tleilaxu | A story character |
| `GUAdvisor` | Ix | A story character; the rules give it to Ix, not the Guild |
| `IXSlave` | Ix | Only placed by maps and mission scripts |
| `ATMilitia` | Atreides | Only placed by maps and mission scripts |
| `CubScout` | Incidental | Only placed by maps and mission scripts |
| `StoryFRFremen` | Fremen | The missions' Fremen; the buildable one is `FRFremen` |
| `StoryFRADVFremen` | Fremen | The missions' Fedaykin; the buildable one is `FRADVFremen` |
| `WormRider` | Fremen | No `PrimaryBuilding` and no `TechLevel` |
| `INFemaleCiv`, `INMaleCiv` | Incidental | Civilians |

The list also has `Scout` and `Thumper`, marked "all houses", commented out. Each house's own
scout (`HKScout`, `ATScout`, `ORScout`) is buildable.

## Vehicles and aircraft

| Rules name | House | Why |
| --- | --- | --- |
| `HKDeathHand` | Harkonnen | The palace's superweapon: fired, not built |
| `ATHawkWeapon` | Atreides | The palace's superweapon: fired, not built |
| `ORBeamWeapon` | Ordos | The palace's superweapon: fired, not built |
| `Frigate` | Imperial | Brings what the starport orders |
| `StuntFrigate` | Imperial | A mission's frigate |
| `StuntATADVCarryall` | Atreides | A mission's carryall; the buildable one is `ATADVCarryall` |
| `FakeHarvester` | none | No `PrimaryBuilding` |
| `IMDropShip` | Imperial | Only placed by maps and mission scripts |
| `IMAPC` | Imperial | Only placed by maps and mission scripts |
| `IMTank` | Imperial | Its `PrimaryBuilding = HKFactory` is commented out |
| `TLINFlyer` | Tleilaxu | Only placed by maps and mission scripts |
| `GUNIAP` | Guild | Only placed by maps and mission scripts |
| `GUScavenger` | Guild | Only placed by maps and mission scripts |
| `SmallWorm`, `SurfaceWorm`, `BigWorm` | Incidental | Sandworms |
| `StormUnit` | Incidental | The sandstorm |
| `GUWormCatcher` | Incidental | Scenery that moves |
| `SMQuad` | Incidental | Scenery that moves |
| `INYak`, `INYakHauder`, `INYakRider` | Incidental | Scenery that moves |
| `INSandCrawler`, `INBuggy`, `INMedicalVehicle` | Incidental | Scenery that moves |
| `INTLTransport`, `INIXTransport`, `INTLWalker`, `INFRBiker` | Incidental | Scenery that moves |

The list also has `Scavenger`, marked "all houses", commented out.
