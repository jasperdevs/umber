//! `umber next`, `umber set dim 30` and the rest. Everything the window can do.
use crate::{
    NAME, VERSION, catalog,
    engine::Engine,
    ipc,
    ipc::{Answer, Ask},
    settings::{self, ABOUT},
    startup, store, wake,
};
use std::io::{IsTerminal, Write};

const HELP: &str = "\
Umber hangs great paintings on your desktop.

  umber next                      Shows the next painting
  umber previous                  Goes back to the one before
  umber show NAME                 Shows this one: umber show \"starry night\"
  umber now                       Says what hangs there
  umber pause, umber resume       Stops changing, or goes on
  umber list [WORDS]              Lists the paintings, or those with these words
  umber favorite [NAME]           Marks this one, or the one that hangs there. --off takes it back
  umber hide [NAME]               Never shows it again. --off takes it back
  umber settings                  Shows all settings
  umber settings NAME             Shows one, and what it can be
  umber settings NAME VALUE       Changes one: umber settings dim 30
  umber settings reset            Puts all back as they were at the start
  umber restore                   Hangs the wallpaper from before Umber, until you come back
  umber away                      Hangs the wallpaper of your system, until you come back
  umber back                      Hangs the painting again
  umber open                      Opens the window
  umber quit                      Stops Umber until you start it again
  umber update                    Says if there is a newer version
  umber completions SHELL         For powershell, bash, zsh, and fish

Options:
  --json                          One JSON object on each line
  --quiet                         Only results and errors
  -h, --help                      This text
  --version                       The version

It ends with 0 when it is done, 1 when something did not work, and 2 when it did not understand you.
";

const VERBS: &[&str] = &[
    "next", "previous", "show", "now", "pause", "resume", "list", "favorite", "hide", "settings", "restore", "away", "back", "open", "quit", "update", "completions", "help",
];

struct Out {
    json: bool,
    quiet: bool,
}

fn say(text: &str) {
    // A pipe that closed early, as with `head`, is no trouble.
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn mistake(text: &str) -> i32 {
    eprintln!("umber: {text}\nSee: umber --help");
    2
}

fn trouble(text: &str) -> i32 {
    eprintln!("umber: {text}");
    1
}

/// The app does it if it runs. Otherwise it is done right here.
fn do_it(ask: Ask) -> Answer {
    ipc::ask(&ask).unwrap_or_else(|| {
        let mut engine = Engine::load();
        let closed = engine.state.closes();
        let a = engine.handle(&ask);
        if closed && !engine.state.closes() {
            let _ = startup::spawn(&["background"]);
        }
        a
    })
}

fn painting_line(p: &catalog::Painting) -> String {
    format!("{}, {}", p.title, p.by())
}

fn show_now(a: &Answer, out: &Out) {
    for id in &a.state.now {
        let Some(p) = catalog::get(id) else { continue };
        if out.json { say(&serde_json::to_string(p).unwrap_or_default()) } else { say(&painting_line(p)) }
    }
}

fn completions(shell: &str) -> Option<String> {
    let verbs = VERBS.join(" ");
    let names = ABOUT.iter().map(|a| a.name).collect::<Vec<_>>().join(" ");
    Some(match shell {
        "bash" => format!(
            "_umber() {{ local c=${{COMP_WORDS[COMP_CWORD]}}; case ${{COMP_WORDS[1]}} in settings) [ $COMP_CWORD = 2 ] && COMPREPLY=($(compgen -W \"{names} reset\" -- \"$c\"));; *) [ $COMP_CWORD = 1 ] && COMPREPLY=($(compgen -W \"{verbs}\" -- \"$c\"));; esac; }}\ncomplete -F _umber umber"
        ),
        "zsh" => format!("#compdef umber\nif (( CURRENT == 2 )); then compadd {verbs}; elif [[ $words[2] == settings && CURRENT == 3 ]]; then compadd {names} reset; fi"),
        "fish" => format!("complete -c umber -f -n __fish_use_subcommand -a '{verbs}'\ncomplete -c umber -f -n '__fish_seen_subcommand_from settings' -a '{names} reset'"),
        "powershell" => format!(
            "Register-ArgumentCompleter -Native -CommandName umber -ScriptBlock {{ param($word, $ast) $all = if ($ast.CommandElements.Count -gt 1 -and $ast.CommandElements[1].Value -eq 'settings') {{ '{names} reset' }} else {{ '{verbs}' }}; $all -split ' ' | Where-Object {{ $_ -like \"$word*\" }} | ForEach-Object {{ [System.Management.Automation.CompletionResult]::new($_) }} }}"
        ),
        _ => return None,
    })
}

/// Whether these words are for the command line and not for the app itself.
pub fn is_for(args: &[String]) -> bool {
    args.first().is_some_and(|a| (VERBS.contains(&a.as_str()) && a != "open") || a.starts_with('-'))
}

pub fn run(args: Vec<String>) -> i32 {
    let mut out = Out { json: false, quiet: false };
    let mut off = false;
    let mut words = Vec::new();
    let mut only_words = false;
    for a in args {
        match a.as_str() {
            _ if only_words => words.push(a),
            "--" => only_words = true,
            "--json" => out.json = true,
            "--quiet" => out.quiet = true,
            "--off" => off = true,
            "-h" | "--help" => {
                say(HELP.trim_end());
                return 0;
            }
            "--version" => {
                say(&format!("{NAME} {VERSION}"));
                return 0;
            }
            o if o.starts_with('-') && o.len() > 1 => return mistake(&format!("There is no option {o}.")),
            _ => words.push(a),
        }
    }
    let Some(verb) = words.first().cloned() else {
        say(HELP.trim_end());
        return 0;
    };
    let rest = words[1..].join(" ");
    let finish = |a: Answer| match &a.error {
        Some(e) => trouble(e),
        None => {
            show_now(&a, &out);
            0
        }
    };
    let note = |text: &str| {
        if !out.quiet {
            eprintln!("{text}");
        }
    };
    match verb.as_str() {
        "help" => {
            say(HELP.trim_end());
            0
        }
        "next" => finish(do_it(Ask::Next)),
        "previous" => finish(do_it(Ask::Previous)),
        "show" if rest.is_empty() => mistake("Say which painting: umber show \"starry night\""),
        "show" => finish(do_it(Ask::Show { id: rest })),
        "now" => {
            let a = do_it(Ask::Status);
            if a.state.now.is_empty() {
                return trouble("No painting hangs there yet. Try umber next.");
            }
            show_now(&a, &out);
            0
        }
        "pause" | "resume" => {
            let a = do_it(Ask::Pause { on: verb == "pause" });
            note(if verb == "pause" { "Paused. This painting stays." } else { "Umber goes on." });
            a.error.map_or(0, |e| trouble(&e))
        }
        "list" => {
            let state = settings::State::load();
            let mut any = false;
            for p in catalog::all().iter().filter(|p| p.matches(&rest)) {
                any = true;
                if out.json {
                    let mut v = serde_json::to_value(p).unwrap_or_default();
                    v["favorite"] = state.favorites.contains(&p.id).into();
                    v["hidden"] = state.hidden.contains(&p.id).into();
                    v["here"] = store::has(&p.id).into();
                    say(&v.to_string());
                } else {
                    say(&painting_line(p));
                }
            }
            if any { 0 } else { trouble("No paintings match these words.") }
        }
        "favorite" | "hide" => {
            let id = if rest.is_empty() { do_it(Ask::Status).state.now.first().cloned().unwrap_or_default() } else { rest };
            let Some(p) = catalog::find(&id) else { return trouble(&format!("There is no painting \"{id}\".")) };
            let on = !off;
            let ask = if verb == "hide" { Ask::Hide { id: p.id.clone(), on } } else { Ask::Favorite { id: p.id.clone(), on } };
            let a = do_it(ask);
            if let Some(e) = a.error {
                return trouble(&e);
            }
            note(&match (verb.as_str(), on) {
                ("hide", true) => format!("{} won't come again.", p.title),
                ("hide", false) => format!("{} may come again.", p.title),
                (_, true) => format!("{} is a favorite.", p.title),
                _ => format!("{} is no longer a favorite.", p.title),
            });
            0
        }
        "settings" => match &words[1..] {
            [] => {
                let s = do_it(Ask::Status).state.settings;
                for a in ABOUT {
                    let v = s.get(a.name).unwrap_or_default();
                    if out.json { say(&serde_json::json!({"name": a.name, "value": v}).to_string()) } else { say(&format!("{:<11} {:<13} {}", a.name, v, a.text)) }
                }
                0
            }
            [n] if n == "reset" => do_it(Ask::Reset).error.map_or(0, |e| trouble(&e)),
            [n] => {
                let (Some(v), Some(list)) = (do_it(Ask::Status).state.settings.get(n), settings::choices(n)) else {
                    return mistake(&settings::Settings::default().set(n, "").unwrap_err());
                };
                if out.json {
                    say(&serde_json::json!({"name": n, "value": v, "choices": list.iter().map(|c| c.0).collect::<Vec<_>>()}).to_string());
                } else {
                    say(&v);
                    note(&format!("It can be {}.", list.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")));
                }
                0
            }
            [n, v] => {
                if let Err(e) = settings::Settings::default().set(n, v) {
                    return mistake(&e);
                }
                do_it(Ask::Set { name: n.clone(), value: v.clone() }).error.map_or(0, |e| trouble(&e))
            }
            _ => mistake("That is one value too many."),
        },
        "restore" => do_it(Ask::Restore).error.map_or(0, |e| trouble(&e)),
        "away" | "back" => {
            let on = verb == "away";
            let a = do_it(Ask::Away { on });
            if let Some(e) = a.error {
                return trouble(&e);
            }
            note(if on { "Umber waits. Come back with: umber back" } else { "The painting hangs again." });
            0
        }
        "open" => startup::spawn(&["open"]).map_or_else(|e| trouble(&e), |_| 0),
        "quit" => {
            let running = ipc::ask(&Ask::Quit).is_some();
            let _ = wake::clear();
            if !running && !settings::State::load().closes() {
                note("Umber isn't running.");
            }
            0
        }
        "update" => match store::newer_version() {
            Ok(Some(v)) => {
                say(&v);
                note(&format!("Umber {v} is out. Get it at {}/releases/latest", crate::REPOSITORY));
                0
            }
            Ok(None) => {
                note("You have the newest version.");
                0
            }
            Err(e) => trouble(&e),
        },
        "completions" => match completions(if rest.is_empty() { "?" } else { &rest }) {
            Some(t) => {
                say(&t);
                if std::io::stdout().is_terminal() {
                    note("Add that to the start file of your shell.");
                }
                0
            }
            None => mistake("Say for which shell: powershell, bash, zsh, or fish."),
        },
        v => mistake(&format!("There is no command {v}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_knows_every_command() {
        for v in VERBS.iter().filter(|v| **v != "help") {
            assert!(HELP.contains(&format!("umber {v}")), "{v}");
        }
    }

    #[test]
    fn completions_for_every_shell() {
        for s in ["bash", "zsh", "fish", "powershell"] {
            assert!(completions(s).unwrap().contains("previous"));
        }
        assert!(completions("cmd").is_none());
    }
}
