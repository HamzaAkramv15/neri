//! Updates, one model (plan UPD, `specs/UPDATES-REBUILD.md`): what is waiting for the desktop, the apps, the system and the firmware,
//! said in one sentence. The readers (PackageKit over D-Bus for the system) live in their own modules; this file is pure and tested.
//! Runs as its own process (`neri-updates`): a PackageKit transaction can take minutes and must never hold the shell's event loop.

pub mod local;
pub mod model;
pub mod pk;
pub mod progress;
