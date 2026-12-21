//! Turns the original's mission scripts, its `.tok` files, back into source to read: each
//! function and keyword by the name GAME.EXE gives it, each kind of unit or building as the
//! rules call it, and each line of speech by its id in the game's table of what is spoken.

#[allow(dead_code)]
#[path = "../archive.rs"]
mod archive;
#[allow(dead_code)]
#[path = "../inflate.rs"]
mod inflate;
#[allow(dead_code)]
#[path = "../tok.rs"]
mod tok;

use std::path::{Path, PathBuf};
use tok::Token;

/// What `--help` prints.
const USAGE: &str = "\
Usage: detok [--disc <PATH>] <SCRIPT>...
       detok [--disc <PATH>] --all <DIR>

Prints the original's mission scripts as source, naming what they call as GAME.EXE does.

Arguments:
  <SCRIPT>        A script by its name on the disc (ATStart, ATStart.tok), or a .tok file

Options:
  --disc <PATH>   The game's first disc [default: /Volumes/EMPEROR1]
  --all <DIR>     Write every script the disc lists into DIR, each as its .txt
  -h, --help      Print this help and quit
";

const DISC: &str = "/Volumes/EMPEROR1";
const CABINET: &str = "INSTALL/Game1.cab";
const MISSIONS: (&str, &str) = ("\\data\\MISSIONS0001.RFH", "\\data\\MISSIONS0001.RFD");
const MISSION_LIST: &str = "missionlist.ini";
const MODELS: (&str, &str) = ("\\data\\MODEL0001.RFH", "\\data\\MODEL0001.RFD");
const RULES: &str = "Rules.txt";
const STRINGS: (&str, &str) = ("\\data\\STRINGS0001.RFH", "\\data\\STRINGS0001.RFD");
const SPOKEN: &str = "E_Output_Pickup.txt";

/// The keywords written between what they join: comparisons, `&&`, `||`, `+`, `-` and `=`.
const OPERATORS: [std::ops::RangeInclusive<u16>; 2] = [168..=175, 178..=180];
const IF: u16 = 165;
const ELSE: u16 = 166;
const ENDIF: u16 = 167;

/// The game's first disc, and what its data names the kinds and lines of speech by.
#[derive(Default)]
struct Disc {
    cabinet: Vec<u8>,
    kinds: Vec<String>,
    speeches: Vec<String>,
}

impl Disc {
    /// The disc at `path`, or one that names nothing if it is not there.
    fn read(path: &Path) -> Self {
        let Ok(cabinet) = std::fs::read(path.join(CABINET)) else {
            return Disc::default();
        };
        let mut disc = Disc {
            cabinet,
            ..Disc::default()
        };
        if let Some(rules) = disc.file(MODELS, RULES) {
            disc.kinds = tok::kinds(&String::from_utf8_lossy(&rules));
        }
        if let Some(spoken) = disc.file(STRINGS, SPOKEN) {
            let spoken = archive::utf16(&spoken);
            disc.speeches = tok::mission_entries(&spoken)
                .map(|(id, _)| id.to_string())
                .collect();
        }
        disc
    }

    /// A file out of one of the data files in the disc's cabinet, by its name in there.
    fn file(&self, (index, data): (&str, &str), name: &str) -> Option<Vec<u8>> {
        let index = archive::in_cabinet(&self.cabinet, index)?;
        let data = archive::in_cabinet(&self.cabinet, data)?;
        archive::read_in(&index, &data, name)
    }

    /// The script of this name on the disc, `.tok` or not, or else the file at that path.
    fn script(&self, name: &str) -> Result<Vec<u8>, String> {
        let file = if name.to_lowercase().ends_with(".tok") {
            name.to_string()
        } else {
            format!("{name}.tok")
        };
        self.file(MISSIONS, &file)
            .map_or_else(|| std::fs::read(name), Ok)
            .map_err(|_| format!("{name}: no such script on the disc, nor such a file"))
    }

    /// The names of the scripts the disc lists, without their `.txt`.
    fn script_names(&self) -> Vec<String> {
        let list = self.file(MISSIONS, MISSION_LIST).unwrap_or_default();
        String::from_utf8_lossy(&list)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| line.strip_suffix(".txt").unwrap_or(line).to_string())
            .collect()
    }

    /// The script's lines as source, each `if` and `else` indenting what it holds.
    fn source(&self, lines: &[Vec<Token>]) -> String {
        let mut depth = 0usize;
        let mut source = String::new();
        for line in lines {
            let opens = match line.first() {
                Some(Token::Keyword(IF)) => true,
                Some(Token::Keyword(ELSE)) => {
                    depth = depth.saturating_sub(1);
                    true
                }
                Some(Token::Keyword(ENDIF)) => {
                    depth = depth.saturating_sub(1);
                    false
                }
                _ => false,
            };
            if !line.is_empty() {
                source.push_str(&"\t".repeat(depth));
                source.extend(line.iter().map(|token| self.word(token)));
            }
            source.push('\n');
            depth += usize::from(opens);
        }
        source
    }

    /// What a token is written as.
    fn word(&self, token: &Token) -> String {
        match *token {
            Token::Function(n) => match tok::NAMES.get(usize::from(n)) {
                Some(name) => name.to_string(),
                None => format!("F{n}"),
            },
            Token::Keyword(n) => match tok::NAMES.get(usize::from(n)) {
                Some(name) if OPERATORS.iter().any(|range| range.contains(&n)) => {
                    format!(" {name} ")
                }
                Some(name) if n == IF => format!("{name} "),
                Some(name) => name.to_string(),
                None => format!("K{n}"),
            },
            Token::Variable(n) => format!("v{n}"),
            Token::Kind(n) => self
                .kinds
                .get(usize::from(n))
                .cloned()
                .unwrap_or_else(|| format!("<kind {n}>")),
            Token::Speech(n) => n
                .checked_sub(tok::FIRST_SPOKEN)
                .and_then(|at| self.speeches.get(usize::from(at)))
                .cloned()
                .unwrap_or_else(|| format!("<speech {n}>")),
            Token::Tip(n) => format!("<tip {n}>"),
            Token::Text(ref text) => text.clone(),
        }
    }

    /// The source of the script given, by name or path.
    fn decompile(&self, name: &str) -> Result<String, String> {
        let lines = tok::read(&self.script(name)?).ok_or(format!("{name}: not a script"))?;
        Ok(self.source(&lines))
    }
}

/// What the command line asks for.
#[derive(Debug, Default, PartialEq)]
struct Options {
    help: bool,
    disc: Option<PathBuf>,
    all: Option<PathBuf>,
    scripts: Vec<String>,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Self, String> {
        let mut options = Options::default();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("-h" | "--help") => options.help = true,
                Some("--disc") => {
                    options.disc = Some(args.next().ok_or("--disc needs a path")?.into());
                }
                Some("--all") => {
                    options.all = Some(args.next().ok_or("--all needs a folder")?.into());
                }
                Some(other) if other.starts_with('-') => {
                    return Err(format!("Unknown option {other}; see --help"));
                }
                _ => options.scripts.push(arg.to_string_lossy().into_owned()),
            }
        }
        Ok(options)
    }
}

fn run(options: Options) -> Result<(), String> {
    let disc = Disc::read(options.disc.as_deref().unwrap_or(Path::new(DISC)));
    if let Some(folder) = options.all {
        let names = disc.script_names();
        if names.is_empty() {
            return Err("No scripts found: is the game's first disc mounted?".to_string());
        }
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for name in names {
            let path = folder.join(format!("{name}.txt"));
            let source = disc.decompile(&name)?;
            std::fs::write(&path, source).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    for name in options.scripts {
        print!("{}", disc.decompile(&name)?);
    }
    Ok(())
}

fn main() {
    let options = match Options::parse(std::env::args_os().skip(1)) {
        Ok(options) if !options.help && (options.all.is_some() || !options.scripts.is_empty()) => {
            options
        }
        Ok(_) => {
            print!("{USAGE}");
            return;
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    if let Err(error) = run(options) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Token::{Function as F, Keyword as K, Variable as V};

    fn text(text: &str) -> Token {
        Token::Text(text.to_string())
    }

    #[test]
    fn a_script_comes_out_named_with_its_ifs_indented() {
        let disc = Disc {
            kinds: vec!["ATConYard".to_string()],
            speeches: vec!["ATstart1".to_string()],
            ..Disc::default()
        };
        let lines = vec![
            vec![K(162), text("("), V(0), text(")")],
            vec![],
            vec![K(IF), text("("), F(0), text("()"), K(168), text("550)")],
            vec![
                V(0),
                K(180),
                K(139),
                text("(0,"),
                Token::Kind(0),
                text(",1)"),
            ],
            vec![K(ELSE)],
            vec![F(45), text("("), Token::Speech(502), text(")")],
            vec![F(45), text("("), Token::Speech(9), text(")")],
            vec![K(ENDIF)],
            vec![F(999), K(999), Token::Kind(5), Token::Tip(15)],
        ];
        assert_eq!(
            disc.source(&lines),
            "int(v0)\n\nif (ModelTick() == 550)\n\
             \tv0 = NewObjectOffsetOrientation(0,ATConYard,1)\nelse\n\
             \tMessage(ATstart1)\n\tMessage(<speech 9>)\nendif\n\
             F999K999<kind 5><tip 15>\n"
        );
    }

    #[test]
    fn the_command_line_takes_scripts_a_disc_and_a_folder_for_all() {
        let parse = |args: &[&str]| Options::parse(args.iter().map(Into::into));
        let options = parse(&["--disc", "/d", "ATStart", "x.tok", "--all", "out"]).unwrap();
        assert_eq!(options.disc, Some("/d".into()));
        assert_eq!(options.all, Some("out".into()));
        assert_eq!(options.scripts, ["ATStart", "x.tok"]);
        assert!(parse(&["--disc"]).is_err());
        assert!(parse(&["--what"]).is_err());
    }
}
