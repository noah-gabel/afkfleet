//! What a server draws over the game: its sidebar, as a player reads it, and
//! one value of it found by its label (Plan.md P18.11; spike S5).
//!
//! Everything here is pure: fleet-mc reads the scoreboard's packets into
//! [`BoardUpdate`]s, and a session answers with the [`Sidebar`] they make.
//!
//! - [`HudText`] is one text a server draws: its [`Piece`]s joined, cleaned
//!   as every server text is, its icons marked.
//! - [`Board`] keeps the objectives, scores, teams and slots a server tells
//!   of, within bounds, and says which lines a player sees. It knows what it
//!   doesn't know: a packet nobody could read ([`BoardPacket`]) puts every
//!   line in doubt that it may have changed.
//! - [`Sidebar`] is what's shown at one moment. [`Sidebar::read`] finds the
//!   one line that begins with a [`Label`], reads what follows as its
//!   [`ValueKind`] says and gives a [`ValueRead`]: the value, the server's
//!   own text, missing, or not known. **Never a guessed number,** and never
//!   by a line's place or its icon (the user's rules, Plan.md P18.3).
//!
//! A server chooses every text here, so none is logged above `debug`.

mod board;
mod coordinates;
mod reader;
mod sidebar;
mod text;

pub use board::{Board, BoardPacket, BoardUpdate, NumberFormat, SidebarSlot, TeamColor, TeamLook};
pub use reader::{Label, LabelError, Value, ValueKind, ValueRead};
pub use sidebar::{Sidebar, SidebarLine};
pub use text::{HudText, Piece};
