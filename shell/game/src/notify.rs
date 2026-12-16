// Tell the person, on the desktop, that a game did not start and why. Through the standard notification service (the one Neri's shell
// runs, or any other), asked with `busctl` so that this program carries no D-Bus code of its own. A game that ran and ended well says nothing.

use crate::rules::{text, Finding};
use std::process::{Command, Stdio};

/// the arguments of `busctl --user call … Notify` for a failed game: a title and a body (the sentences of the findings, at most three), an
/// action to open the log is not offered here (a notification of this kind has no safe program to start)
pub fn notify_args(game: &str, findings: &[Finding], lang: &str, log: &str) -> Vec<String> {
    let mut body: Vec<String> = findings.iter().filter(|f| !text(f.id, lang).is_empty()).take(3).map(|f| text(f.id, lang).to_string()).collect();
    if body.is_empty() {
        body.push(match lang {
            l if l.starts_with("ru") => "Игра не запустилась.".to_string(),
            l if l.starts_with("pt") => "O jogo não iniciou.".to_string(),
            _ => "The game did not start.".to_string(),
        });
    }
    body.push(log.to_string());
    let title = match lang {
        l if l.starts_with("ru") => format!("{game}: не запустилась"),
        l if l.starts_with("pt") => format!("{game}: não iniciou"),
        _ => format!("{game}: did not start"),
    };
    [
        "--user", "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify",
        "susssasa{sv}i", "neri-game", "0", "applications-games", &title, &body.join("\n"), "0", "1", "urgency", "y", "2", "0",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// a game that could not even be started (no program, no runner, Steam missing): the reason is already a sentence
pub fn cannot_start(game: &str, why: &str) -> bool {
    let args: Vec<String> = ["--user", "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify",
        "susssasa{sv}i", "neri-game", "0", "applications-games", &format!("{game}: cannot start"), why, "0", "1", "urgency", "y", "2", "0"].iter().map(|s| s.to_string()).collect();
    Command::new("busctl").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// a game the memory guard stopped (it ran, it did not "fail to start"): its own title and the sentence of `guard::stopped_text`
pub fn stopped(game: &str, why: &str, lang: &str) -> bool {
    let title = match lang {
        l if l.starts_with("ru") => format!("{game}: остановлена"),
        l if l.starts_with("pt") => format!("{game}: parado"),
        _ => format!("{game}: stopped"),
    };
    let args: Vec<String> = ["--user", "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify",
        "susssasa{sv}i", "neri-game", "0", "applications-games", &title, why, "0", "1", "urgency", "y", "2", "0"].iter().map(|s| s.to_string()).collect();
    Command::new("busctl").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// send it; false when there is no `busctl` or no session bus (the terminal message is then all there is)
pub fn failed(game: &str, findings: &[Finding], lang: &str, log: &str) -> bool {
    Command::new("busctl").args(notify_args(game, findings, lang, log)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{diagnose, Fix};

    #[test]
    fn the_notification_names_the_game_the_causes_and_the_log() {
        let f = diagnose("DXVK: Failed to create D3D11 device\nerr:module:import_dll Library X.dll (which is needed by y) not found", Some(1), 3.0);
        let a = notify_args("Being a DIK", &f, "en_US", "/home/me/.local/state/neri/games/dik.log");
        assert_eq!(a[5], "Notify");
        assert_eq!(a[6], "susssasa{sv}i", "the signature of Notify");
        assert!(a.contains(&"Being a DIK: did not start".to_string()));
        let body = &a[11];
        assert!(body.contains("WineD3D") && body.contains("Visual C++"), "{body}");
        assert!(body.ends_with("dik.log"), "the body ends with the log path");
        // urgency critical (2) so that it is not lost in a full-screen game
        assert!(a.windows(3).any(|w| w == ["urgency", "y", "2"]));
        let _ = Fix::Advice;
    }

    #[test]
    fn with_no_finding_there_is_still_a_sentence_in_the_persons_language() {
        assert!(notify_args("G", &[], "ru_RU.UTF-8", "/l")[11].starts_with("Игра не запустилась"));
        assert!(notify_args("G", &[], "pt_BR", "/l")[11].starts_with("O jogo não iniciou"));
        assert!(notify_args("G", &[], "C", "/l")[11].starts_with("The game did not start"));
    }
}
