//! Where something is used: a variable, what a module gives, a thing in the game, an attribute.
//!
//! Nothing of this is kept, and there is no second index. [`crate::game::session`] knows which scripts there are and
//! which module each `require` leads to. When somebody asks, the scripts that can matter are read again ([`read`]).
//!
//! Each place says how sure it is ([`Sure`]). Text that only looks the same is never a place. What nobody can follow is
//! a place too, because a list that hides it would look complete.

pub mod change;
pub mod local;
pub mod read;
pub mod sides;
pub mod written;

use std::sync::Arc;

use crate::diag::Span;
use crate::gives::Need;

/// How sure it is that a place means the thing that was asked for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Sure {
    /// It is written there.
    Exact,
    /// It follows from other lines or other scripts.
    WorkedOut,
    /// It has this name, and can be the one. Nobody can say.
    Possible,
    /// Something is picked here in a way that is only known while the game runs, and it can be this one.
    Unknown,
}

impl Sure {
    pub const ALL: [Self; 4] = [Self::Exact, Self::WorkedOut, Self::Possible, Self::Unknown];

    pub fn name(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::WorkedOut => "worked out",
            Self::Possible => "possible",
            Self::Unknown => "can't be followed",
        }
    }
    /// Whether a change can rely on it.
    pub fn is_clear(self) -> bool {
        self <= Self::WorkedOut
    }
}

/// What a place does with it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Does {
    Defines,
    /// `require`
    Loads,
    Reads,
    Writes,
    Calls,
    /// Connects a function to it.
    Listens,
    /// Goes on from it to something that is in it.
    Passes,
}

impl Does {
    pub fn name(self) -> &'static str {
        match self {
            Self::Defines => "defines",
            Self::Loads => "loads",
            Self::Reads => "reads",
            Self::Writes => "writes",
            Self::Calls => "calls",
            Self::Listens => "listens",
            Self::Passes => "goes through",
        }
    }
}

/// What a call hands over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Given {
    pub count: usize,
    /// The last one can be several values.
    pub is_open: bool,
    pub colon: bool,
}

/// A place in a script.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    /// The number of the script.
    pub script: usize,
    pub at: Span,
    pub line: u32,
    pub does: Does,
    pub sure: Sure,
    /// Why it isn't certain, as a sentence.
    pub why: Option<&'static str>,
    /// Where the name itself stands, if it does. Without it the place gets there over a variable or another name.
    pub name_at: Option<Span>,
    pub given: Option<Given>,
    /// For a thing in the game: what is done with it, such as "Transparency".
    pub member: Option<Arc<str>>,
    /// An error here is caught, or the script looks first whether it is there.
    pub is_careful: bool,
    /// The name is put together from other texts, or written in another way than it reads.
    pub is_built: bool,
}

/// What somebody can ask about. Scripts are named by their numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum About {
    /// A variable, by any place in the text where it stands.
    Variable {
        script: usize,
        at: u32,
    },
    /// What a module gives, and what is in there: `["Stats", "Damage"]`.
    Field {
        script: usize,
        path: Vec<Arc<str>>,
    },
    /// A thing in the game, by the names on the way. A script is one as well.
    Thing(Thing),
    /// An attribute, of one thing or of any.
    Attribute {
        name: Arc<str>,
        of: Option<Thing>,
    },
    Tag(Arc<str>),
    /// `_G.name` and `shared.name`
    Shared(Arc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// From the service on.
    pub names: Vec<Arc<str>>,
    /// Another thing on the way has the same name as the one next to it, so a way can mean either.
    pub has_twin: bool,
    /// Its number, if it is a script.
    pub script: Option<usize>,
}

/// The answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Uses {
    /// In the order of the scripts, and from top to bottom.
    pub places: Vec<Use>,
    /// How many places take a name out of something unknown that is only known while the game runs. They can mean
    /// anything, so they aren't in the list.
    pub elsewhere: usize,
    /// Scripts that couldn't be read, because they are broken or take too long.
    pub unread: Vec<usize>,
}

impl Uses {
    pub fn count(&self, sure: Sure) -> usize {
        self.places.iter().filter(|place| place.sure == sure).count()
    }
    /// Whether every place is known.
    pub fn is_clear(&self) -> bool {
        self.places.iter().all(|place| place.sure.is_clear()) && self.unread.is_empty()
    }
    /// The scripts with places, each once.
    pub fn scripts(&self) -> Vec<usize> {
        let mut all: Vec<usize> = self.places.iter().map(|place| place.script).collect();
        all.dedup();
        all
    }
}

/// What a `require` leads to.
#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    Is(usize),
    /// One of these, or something else.
    Maybe(Vec<usize>),
    /// Surely no script.
    Nothing,
}

/// A script that is read for an answer.
#[derive(Clone, Debug)]
pub struct Text {
    pub number: usize,
    pub source: Arc<str>,
    /// Its own place, from the service on.
    pub names: Vec<Arc<str>>,
    /// What each `require` leads to, by where that word stands. One that isn't here can load anything.
    pub loads: Vec<(u32, Load)>,
    pub needs: Vec<Need>,
}
