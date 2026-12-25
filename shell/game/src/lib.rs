// The game list, how a game is started, and why it did not start (GX3 of the plan). Three small parts:
//   registry  one JSON file per game in ~/.local/share/neri/games; Steam's library is read for the games it has; a Windows program is added by its path
//   rules     the table of failures: a line of the game's log (or its exit) → what is wrong → what to try (an environment variable) or what to do
//   launch    the environment of a game (the card it runs on, what worked before), the command, and the retry: a game that dies at once with a
//             known cause is started again with that rule's fix, and the fix that worked is remembered in the game's file
// Nothing here downloads, installs or changes the system; it only starts programs the person added or Steam has.

pub mod check;
pub mod gamesdir;
pub mod playlog;
pub mod install;
pub mod guard;
pub mod launch;
pub mod launchers;
pub mod library;
pub mod notify;
pub mod mangolog;
pub mod now;
pub mod tune;
pub mod record;
pub mod runner;
pub mod saves;
pub mod sqlite;
pub mod registry;
pub mod rules;

pub use launch::{env_for, run_with_retry, Outcome};
pub use registry::{slug, Game, Kind};
pub use rules::{diagnose, Finding, Fix};
