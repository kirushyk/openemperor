//! The original's mission scripts as they are kept, the `.tok` files: tokenised source, a line a
//! statement. `docs/tok-format.md` describes them.

/// How long the head of a script is: the size of what follows, and how many lines.
const HEAD: usize = 8;
/// What a token starts with, by what it is.
const WORD: u8 = 0x80;
const VARIABLE: u8 = 0x81;
const KIND: u8 = 0x82;
const SPEECH: u8 = 0x83;
const TIP: u8 = 0x84;
/// From this number up a word is a keyword or an operator; below it, a function.
const FIRST_KEYWORD: u16 = 128;

/// One piece of a statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    /// A function, by its number.
    Function(u16),
    /// A keyword or an operator, by its number.
    Keyword(u16),
    /// A variable, by its number.
    Variable(u16),
    /// A kind of thing on the map, by its place among the entries of the rules' lists of such
    /// things in the order of the file.
    Kind(u16),
    /// A line of speech, by its number.
    Speech(u16),
    /// The text a thing shows under the cursor, by its number: only `ObjectToolTip` is given
    /// one.
    Tip(u16),
    /// What is written as it is: digits, commas, brackets.
    Text(String),
}

/// Reads a script into its lines, each the tokens of one statement: empty for a blank line
/// of the source. `None` if it is not a script.
pub fn read(script: &[u8]) -> Option<Vec<Vec<Token>>> {
    let field = |at: usize| {
        let bytes = script.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    let (size, lines) = (field(0)?, field(4)?);
    let body = script.get(HEAD..HEAD + size)?;
    let read: Vec<Vec<Token>> = body.split(|&byte| byte == 0).map(tokens).collect();
    // The last line's zero leaves an empty piece after it.
    (read.len() == lines + 1).then(|| read[..lines].to_vec())
}

/// The tokens of one line.
fn tokens(line: &[u8]) -> Vec<Token> {
    // A number kept seven bits to a byte, lowest first, in bytes with their top bit set.
    let number = |bytes: &[u8]| {
        bytes
            .iter()
            .rev()
            .fold(0, |sum, &byte| sum << 7 | u16::from(byte & 0x7f))
    };
    let mut read = Vec::new();
    let mut at = 0;
    while at < line.len() {
        let long = match line[at] {
            WORD | KIND | SPEECH | TIP => 2,
            VARIABLE => 1,
            _ => 0,
        };
        let marked = line
            .get(at + 1..at + 1 + long)
            .filter(|bytes| long > 0 && bytes.iter().all(|&byte| byte >= 0x80));
        match marked {
            Some(bytes) => {
                let n = number(bytes);
                read.push(match line[at] {
                    WORD if n < FIRST_KEYWORD => Token::Function(n),
                    WORD => Token::Keyword(n),
                    VARIABLE => Token::Variable(n),
                    KIND => Token::Kind(n),
                    SPEECH => Token::Speech(n),
                    _ => Token::Tip(n),
                });
                at += 1 + long;
            }
            None => {
                let end = line[at + 1..]
                    .iter()
                    .position(|&byte| byte >= 0x80)
                    .map_or(line.len(), |far| at + 1 + far);
                read.push(Token::Text(
                    String::from_utf8_lossy(&line[at..end]).into_owned(),
                ));
                at = end;
            }
        }
    }
    read
}

/// The original's name for each function and keyword, by its number, as GAME.EXE's table at
/// file offset 0x1fe0b0 has them.
pub const NAMES: [&str; 181] = [
    "ModelTick",
    "Random",
    "Multiplayer",
    "GetUnusedBasePoint",
    "GetSideBasePoint",
    "GetScriptPoint",
    "GetEntrancePoint",
    "GetExitPoint",
    "GetNeutralEntrancePoint",
    "GetEntrancePointByIndex",
    "GetEntranceNearToPos",
    "GetEntranceFarFromPos",
    "GetSidePosition",
    "GetObjectPosition",
    "GetPlayerSide",
    "GetSecondPlayerSide",
    "GetEnemySide",
    "GetObjectSide",
    "CreateSide",
    "GetSideCash",
    "GetSideSpice",
    "NewObject",
    "ObjectValid",
    "ObjectDestroyed",
    "ObjectNearToSide",
    "ObjectNearToSideBase",
    "ObjectNearToObject",
    "ObjectVisibleToSide",
    "ObjectTypeVisibleToSide",
    "ObjectGetHealth",
    "ObjectMaxHealth",
    "SideVisibleToSide",
    "SideNearToSide",
    "SideNearToSideBase",
    "SideNearToPoint",
    "SideUnitCount",
    "SideBuildingCount",
    "SideObjectCount",
    "SideAIDone",
    "EventObjectDelivered",
    "EventObjectConstructed",
    "EventObjectTypeConstructed",
    "EventSideAttacksSide",
    "EventObjectAttacksSide",
    "EventObjectDestroyed",
    "Message",
    "GiftingMessage",
    "TimerMessage",
    "TimerMessageRemove",
    "CarryAllDelivery",
    "Delivery",
    "StarportDelivery",
    "BuildObject",
    "ObjectChangeSide",
    "ObjectSetHealth",
    "ObjectInfect",
    "ObjectDetonate",
    "ObjectChange",
    "ObjectToolTip",
    "SideFriendTo",
    "SideEnemyTo",
    "SideNeutralTo",
    "AddSideCash",
    "SideAIControl",
    "SideAIAggressive",
    "SideAIAggressiveTowards",
    "SideAIBehaviourAggressive",
    "SideAIBehaviourRetreat",
    "SideAIBehaviourNormal",
    "SideAIEncounterIgnore",
    "SideAIEncounterAttack",
    "SideAIMove",
    "SideAIStop",
    "SideAIAttackObject",
    "SideAIGuardObject",
    "SideAIExitMap",
    "SideAIEnterBuilding",
    "SideAIBehaviourDefensive",
    "SideAIHeadlessChicken",
    "SideAIShuffle",
    "SideAttractsWorms",
    "SideRepelsWorms",
    "ForceWormStrike",
    "MissionOutcome",
    "EndGameWin",
    "EndGameLose",
    "NewCrateUnit",
    "NewCrateBomb",
    "NewCrateStealth",
    "NewCrateCash",
    "NewCrateShroud",
    "SideChangeSide",
    "SetReinforcements",
    "SideNuke",
    "SideNukeAll",
    "RadarEnabled",
    "RadarAlert",
    "RemoveShroud",
    "ReplaceShroud",
    "RemoveMapShroud",
    "CameraLookAtPoint",
    "CameraPanToPoint",
    "CameraScrollToPoint",
    "CameraZoomTo",
    "CameraViewFrom",
    "CameraStartRotate",
    "CameraStopRotate",
    "CameraTrackObject",
    "CameraStopTrack",
    "CameraIsPanning",
    "CameraIsScrolling",
    "CameraIsSpinning",
    "CameraStore",
    "CameraRestore",
    "PIPCameraLookAtPoint",
    "PIPCameraPanToPoint",
    "PIPCameraScrollToPoint",
    "PIPCameraZoomTo",
    "PIPCameraViewFrom",
    "PIPCameraStartRotate",
    "PIPCameraStopRotate",
    "PIPCameraTrackObject",
    "PIPCameraStopTrack",
    "PIPCameraIsPanning",
    "PIPCameraIsScrolling",
    "PIPCameraIsSpinning",
    "PIPCameraStore",
    "PIPCameraRestore",
    "PIPRelease",
    "FreezeGame",
    "UnFreezeGame",
    "DisableUI",
    "EnableUI",
    "ObjectDeploy",
    "ObjectUndeploy",
    "ObjectSell",
    "ObjectRemove",
    "NewObjectInAPC",
    "ObjectIsCarried",
    "NewObjectOffsetOrientation",
    "GetNeutralSide",
    "GetNeutralExitPoint",
    "PlaySound",
    "Neg",
    "SetValue",
    "GetIsolatedEntrance",
    "GetHideOut",
    "GetConvoyWayPointFunction",
    "GetValley",
    "GetIsolatedInfantryRock",
    "SetSideColor",
    "GetSideColor",
    "SetSideCash",
    "AirStrike",
    "AirStrikeDone",
    "SetThreatLevel",
    "SetVeterancy",
    "FireSpecialWeapon",
    "SetTilePos",
    "CentreCursor",
    "BreakPoint",
    "NormalConditionLose",
    "int",
    "obj",
    "pos",
    "if",
    "else",
    "endif",
    "==",
    "!=",
    ">=",
    "<=",
    ">",
    "<",
    "&&",
    "||",
    "FALSE",
    "TRUE",
    "+",
    "-",
    "=",
];

/// The lists of the rules whose entries the kinds of a script are, by their place: those of
/// the things on the map, as GAME.EXE numbers them.
const KIND_LISTS: [&str; 8] = [
    "[ExplosionTypes]",
    "[SpiceMoundTypes]",
    "[SplatTypes]",
    "[CrateTypes]",
    "[DebrisTypes]",
    "[BulletTypes]",
    "[BuildingTypes]",
    "[UnitTypes]",
];

/// The kinds of the rules' lists of things on the map, in the order of the file: the lists
/// come several times, and each time count on from all that came before.
pub fn kinds(rules: &str) -> Vec<String> {
    let mut listing = false;
    let mut kinds = Vec::new();
    for line in rules.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        if line.starts_with('[') {
            listing = KIND_LISTS.contains(&line);
        } else if listing && let Some(kind) = line.split_whitespace().next() {
            kinds.push(kind.to_string());
        }
    }
    kinds
}

/// The number of the first line of speech a script can name: the first entry of the
/// `MISSION_MESSAGES` sections of the game's table of what is spoken, `E_Output_Pickup.txt`.
pub const FIRST_SPOKEN: u16 = 502;
/// What the table's sections of what missions say start with, and what every section ends with.
const MISSION_MESSAGES: &str = "MissionMessages";
const SECTION_END: &str = "[END]";

/// The entries of the sections of what missions say of a table of what is spoken, in order:
/// each its name and what follows it.
pub fn mission_entries(spoken: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut inside = false;
    spoken
        .lines()
        .map(|line| {
            let (id, rest) = line.split_once('\t').unwrap_or((line, ""));
            (id.trim(), rest)
        })
        .filter(|(id, _)| !id.is_empty() && !id.starts_with(';'))
        .filter(move |&(id, _)| {
            if id.eq_ignore_ascii_case(MISSION_MESSAGES) {
                inside = true;
            } else if id.eq_ignore_ascii_case(SECTION_END) {
                inside = false;
            } else {
                return inside;
            }
            false
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A script of these lines, with its head.
    fn script(lines: &[&[u8]]) -> Vec<u8> {
        let body: Vec<u8> = lines
            .iter()
            .flat_map(|line| line.iter().copied().chain([0]))
            .collect();
        let mut script = (body.len() as u32).to_le_bytes().to_vec();
        script.extend((lines.len() as u32).to_le_bytes());
        script.extend(body);
        script
    }

    #[test]
    fn a_script_reads_into_lines_of_functions_keywords_variables_kinds_and_text() {
        let lines: [&[u8]; 5] = [
            // v6 = F5(1)
            &[
                0x81, 0x86, 0x80, 0xb4, 0x81, 0x80, 0x85, 0x80, b'(', b'1', b')',
            ],
            &[],
            // K139(v0,<kind 138>,v13,0,0,1)
            b"\x80\x8b\x81(\x81\x80,\x82\x8a\x81,\x81\x8d,0,0,1)",
            // F45(<speech 642>)
            b"\x80\xad\x80(\x83\x82\x85)",
            // F58(v16,<tip 15>), as the Atreides' defence of Bilar Slopes has it
            &[
                0x80, 0xba, 0x80, b'(', 0x81, 0x90, b',', 0x84, 0x8f, 0x80, b')',
            ],
        ];
        let read = read(&script(&lines)).unwrap();
        assert_eq!(read.len(), 5);
        assert_eq!(
            read[0],
            [
                Token::Variable(6),
                Token::Keyword(180),
                Token::Function(5),
                Token::Text("(1)".to_string()),
            ]
        );
        assert!(read[1].is_empty(), "a blank line of the source");
        assert_eq!(read[2][0], Token::Keyword(139));
        assert_eq!(read[2][2], Token::Variable(0));
        // 138: the rules' lists' entry 138, counting from 0, the Atreides construction yard.
        assert_eq!(read[2][4], Token::Kind(138));
        assert_eq!(read[2].last(), Some(&Token::Text(",0,0,1)".to_string())));
        assert_eq!(read[3][0], Token::Function(45));
        assert_eq!(read[3][2], Token::Speech(642));
        assert_eq!(read[4][4], Token::Tip(15));
    }

    #[test]
    fn what_is_not_a_script_is_not_read() {
        assert_eq!(read(&[1, 2, 3]), None);
        let mut cut = script(&[b"1", b"2"]);
        cut.truncate(cut.len() - 1);
        assert_eq!(read(&cut), None, "shorter than it says");
        let mut wrong = script(&[b"1", b"2"]);
        wrong[4] = 5;
        assert_eq!(read(&wrong), None, "not as many lines as it says");
    }

    #[test]
    fn kinds_are_the_rules_lists_entries_in_the_order_of_the_file() {
        assert_eq!(
            kinds("[UnitTypes]\nA\n[Other]\nB\n[BulletTypes]\nC // c\n[UnitTypes]\nD\n"),
            ["A", "C", "D"]
        );
    }
}
