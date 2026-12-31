//! The keeper's own lines, the only ones that leave the container. A line is made of parts that are
//! texts written in this program or numbers, so that nothing the translator wrote can become one.

use std::fmt;
use std::io::{self, Write};

use crate::lines::Level;

/// A part of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// A text of this program's.
    Text(&'static str),
    /// A number.
    Count(u64),
}

/// One line: how loud it is, and its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Said {
    level: Level,
    parts: Vec<Part>,
}

impl Said {
    /// A line of these parts.
    pub(crate) const fn new(level: Level, parts: Vec<Part>) -> Self {
        Self { level, parts }
    }

    /// A line of one text.
    pub(crate) fn text(level: Level, text: &'static str) -> Self {
        Self::new(level, vec![Part::Text(text)])
    }

    /// Writes the line, with its end, in one go.
    ///
    /// # Errors
    ///
    /// What the output says.
    pub(crate) fn to(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(format!("{self}\n").as_bytes())?;
        out.flush()
    }
}

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.level.word())?;
        for part in &self.parts {
            match part {
                Part::Text(text) => f.write_str(text)?,
                Part::Count(count) => write!(f, "{count}")?,
            }
        }
        Ok(())
    }
}
