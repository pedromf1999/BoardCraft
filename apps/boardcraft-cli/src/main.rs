//! BoardCraft without a window, for scripts and for AI agents.

mod commands;
mod fetched;
mod mcp;

use std::process::ExitCode;

use board_core::{APP_NAME, VERSION};

const HELP: &str = "\
Usage: boardcraft-cli <command> ...

Reading a board, which is never changed by it:
  pages BOARD                      its pages
  list BOARD [--page NAME]         every element, one JSON object on a line
  read BOARD                       everything written on it, by page and group
  overview BOARD                   its groups, how much is in each, and when
  find BOARD WORDS...              the elements with these words
  timeline BOARD [--from DAY] [--to DAY]
                                   what was made and changed, the latest first
  pdfs BOARD                       its PDFs, each once: the numbers of the
                                   elements that show it, its pages, its name
  export BOARD OUT.svg [--page NAME]
                                   a page as a drawing. A sketch page also as
                                   OUT.png
  export-pictures BOARD FOLDER [--page NAME] [--only NUMBER]
                                   its pictures and PDFs, as they came, or one
                                   of them, with its number in the list

Changing a board. Close it in every window first:
  add-note BOARD TEXT [--title T] [--page NAME] [--at X,Y]
  add-picture BOARD FILE... [--page NAME] [--at X,Y]
                                   on a sketch page, each is a new layer
  add-sketch BOARD NAME [--size W,H]
                                   a new page to paint on, in pixels
  duplicate-page BOARD NAME        a copy of a page, beside it
  change BOARD CHANGES.json        makes a list of changes, all or none: new
                                   notes, groups and arrows, other words, tasks
                                   done, elements moved. - reads the list from
                                   standard input. It is what edit_board of the
                                   server below takes
  convert BOARD [NEW]              the same board as a new file: a .blk for
                                   Blackboard becomes a .bcraft, and back.
                                   The old file stays as it is
  compact BOARD                    gives back the room of what was deleted

Without a board:
  calculate SUM                    one thing after the other, as they stand:
                                   \"2 + 3 * 4\" is 20, and \"200 + 10 %\" is 220
  percent A of B | A in B | A to B A percent of B, how many percent A is of B,
                                   and how many percent more B is than A
  rule-of-three A B C [inverse]    A is to B as C is to the answer
  units NUMBER UNIT UNIT           from one unit to another: 3 in mm is 76.2

For AI agents:
  mcp --automation-read-root FOLDER --automation-write-root FOLDER
      [--allow-editing]            a server on standard input and output that
                                   reads the boards in the first folder, and
                                   puts pictures of them in the second when it
                                   is asked to. Only with --allow-editing it
                                   also changes boards, those that are open
                                   in a window, which does not save them
  ai-apps                          the AI apps on this computer, and the folder
                                   that each one reads
  connect FOLDER --app NAME [--allow-editing]
                                   lets one of them read the boards in a folder.
                                   Its old settings are kept beside the new
  connect FOLDER [--allow-editing] what to paste in the settings of any other
  disconnect NAME                  takes the connection out of an app

Without --at, new elements go under everything else. A day is written
2026-12-22.
";

fn main() -> ExitCode {
    let mut words = Vec::new();
    for word in std::env::args_os().skip(1) {
        match word.into_string() {
            Ok(word) => words.push(word),
            Err(word) => {
                eprintln!("boardcraft-cli: cannot read {}", word.to_string_lossy());
                return ExitCode::from(2);
            }
        }
    }
    let Some((command, rest)) = words.split_first() else {
        print!("{APP_NAME} {VERSION}\n\n{HELP}");
        return ExitCode::SUCCESS;
    };
    let result = match command.as_str() {
        "--version" | "-V" => {
            println!("{APP_NAME} {VERSION}");
            Ok(())
        }
        "--help" | "-h" | "help" => {
            print!("{APP_NAME} {VERSION}\n\n{HELP}");
            Ok(())
        }
        "mcp" => mcp::run(rest),
        command => commands::run(command, rest),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(commands::Failure::Usage(message)) => {
            eprintln!("boardcraft-cli: {message}\nSee boardcraft-cli --help.");
            ExitCode::from(2)
        }
        Err(commands::Failure::Work(message)) => {
            eprintln!("boardcraft-cli: {message}");
            ExitCode::FAILURE
        }
    }
}
