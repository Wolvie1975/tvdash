//! The Plex screensavers: Now showing, Guess the movie, Stack and Bounce.
//! See `docs/new-screensaver/screensavers-build-spec.md`.
//!
//! The submodules are pure logic with their own tests. Start / stop / tick and
//! the `Saver` global land with each screensaver's UI.

// Wired up screensaver by screensaver (spec §10, commits 4 to 7).
#![allow(dead_code)]

pub mod bounce;
pub mod guess;
pub mod marquee;
pub mod stack;
