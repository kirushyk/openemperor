# Buildings a skirmish cannot build

Every building `Rules.txt` lists under `[BuildingTypes]` that no side can build in a skirmish.
A skirmish side is one of the three great houses. It builds its own house's buildings, and,
allied with a sub-house, only that sub-house's main building: the Tleilaxu `TLFleshVat`, the
Ix `IXResCentre`, the Guild `GUPalace`, the Imperial `IMBarracks` or the Fremen `FRCamp`.
The rest are below, by why they cannot be built.

## The great houses' own, not built from the menu

| Rules name | Why |
| --- | --- |
| `HKConYard`, `ATConYard`, `ORConYard` | No `PrimaryBuilding`: a construction yard comes from deploying an MCV |
| `HKFactoryFrigate`, `ATFactoryFrigate`, `ORFactoryFrigate` | No `PrimaryBuilding` |
| `HKRefineryDock`, `ATRefineryDock`, `ORRefineryDock` | No `Cost`: a refinery's extra dock, which comes with its upgrade |

The list also has these commented out, so they are not buildings at all: `HKSmelter`,
`HKLaWindtrap`, `ATSmelter`, `ATLaWindtrap`, `ORSmelter`, `ORLaWindtrap` and `TLDoom`.
Our `--large-windtraps` and `--smelters` let a side build the large windtraps and the smelters
all the same, from their commented-out sections and the disc's models of them. The rules give
a smelter no work, so it only stands and uses power.

## The sub-houses' others

They belong to a sub-house, and an ally gets only its main building. The Ix three name the
construction yards as their `PrimaryBuilding`, as a great house's buildings do; the others
name none.

| Rules name | House |
| --- | --- |
| `IXWindtrap` | Ix |
| `IXRefinery` | Ix |
| `IXWall` | Ix |
| `IXMegaCannon` | Ix |
| `TLTurret` | Tleilaxu |
| `GUMegaCannon` | Guild |
| `GURefinery` | Guild |
| `GUWormhead` | Guild |
| `GUbubble` | Guild |
| `GUpyramid` | Guild |
| `Guglasstank` | Guild |

## Incidental

`House = Incidental`, with no `PrimaryBuilding`: scenery, props and effects that maps and
mission scripts put down.

- **Markers and effects**: `BeaconFlare`, `GPINSpotlight`, `GPSFXLavasmoke`,
  `GPSFXLavasmokeNL`, `GPSFXGreensmoke`, `GPSFXGreensmokeNL`
- **Generic**: `INHouse`, `INMartHouse`, `INMartHouse2`, `INPalace`, `INStore`, `INStore2`,
  `INWorkshop`, `INBarrel1`, `INBarrel2`, `INCrash`, `SMStarport`
- **In the sub-houses' style**: `INIXTower`, `INIXTower2`, `INIXDome`, `INFRCampFire`,
  `INFRTent`, `INFRTent2`, `INGUCyclopseHouse`, `INGUJackelHouse`, `INIMShed`, `INIMShed2`,
  `INTLWindtrap`, `TLINGreenhouse`, `IMMonument`, `IXTransport`, `TLTransport`
- **Arrakis**: `AKINhungfigure`, `AKINhungfigure2`, `AKINhungfigure3`, `AKINhungfigure4`,
  `AKINSilo`, `AKINDrKynes`, `AKINNoddingDonkey`
- **Caladan**: `CNINATTree`, `CNINATTree2`, `CNINATTree3`, `CNINATTree4`, `ATINSultan`,
  `ATINBrancastle`, `ATINEagleHouse`, `ATINStPauls`, `ATINHouse2`, `ATINHouse3`,
  `ATINHouse4`
- **Creatures and ships**: `BirdBuilding`, `Seaguls`, `Whale`, `PenguinRock`, `Ship`
- **Giedi Prime**: `HKINTrafford`, `HKINTYower`, `HKINTwafford`, `HKINStepHouse`,
  `HKINRockHouse`, `HKINPyramid`, `HKINMossPalace`, `HKINHut`, `HKINHexhouse`,
  `HKINHammock`, `HKINApartments`, `HKINTennament`, `HKINTennament2`, `HKINTownhall`,
  `HKINSultan`, `HKINHouse`, `HKINHouse2`, `HKINHouse3`, `HKINHouse5`, `HKINGiediRef`
- **Draconis IV**: `ORINBubbleHouse`, `ORINIndi`, `ORINOuthouse`, `ORINSnakehouse`,
  `ORINTower`, `ORINTower2`, `ORINTownhall`, `ORINhall`
- **Heighliner**: `HLINLighGate`, `HLINMhut`, `HLINMHut2`, `HLINOxygen`, `HLINElectricVent`
- **Wrecks**: `INBuggyWreck`, `INHarvesterWreck`, `INMedicalWreck`, `INSandCrawlerWreck`
