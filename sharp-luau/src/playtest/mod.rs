//! What a playtest measured, and what that says about the game.
//!
//! The plugin's copy inside of a playtest looks at a few numbers of Studio once per second. `recording` keeps them in a
//! fixed amount of room, `trend` says of each one whether it keeps growing, and `report` makes findings and a summary.
//! Nothing here calls growth a leak, because a game can fill something up on purpose.

pub mod fits;
pub mod recording;
pub mod report;
pub mod trend;
