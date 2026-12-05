//! Keys and how they are written for people, with Mac conventions.

/// The key itself, without modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyName {
    /// A letter, digit or symbol key, written in lower case here (`'o'`, `'+'`, `'/'`).
    Char(char),
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Return (Enter).
    Return,
    /// Escape.
    Escape,
    /// Tab.
    Tab,
}

/// A key with its modifiers. "Command" is the Mac's main shortcut key.
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per modifier key, as on the keyboard"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    /// The key.
    pub name: KeyName,
    /// Command held.
    pub command: bool,
    /// Shift held.
    pub shift: bool,
    /// Option held.
    pub option: bool,
    /// Control held.
    pub control: bool,
}

impl Key {
    /// The key on its own.
    #[must_use]
    pub const fn plain(name: KeyName) -> Self {
        Self {
            name,
            command: false,
            shift: false,
            option: false,
            control: false,
        }
    }

    /// The key with Command.
    #[must_use]
    pub const fn command(name: KeyName) -> Self {
        Self {
            command: true,
            ..Self::plain(name)
        }
    }

    /// The same key with Shift added.
    #[must_use]
    pub const fn with_shift(self) -> Self {
        Self {
            shift: true,
            ..self
        }
    }

    /// How a Mac writes it: modifiers in the order Control, Option, Shift, Command, then the key
    /// (`⇧⌘A`, `←`, `Esc`).
    #[must_use]
    pub fn display(self) -> String {
        let mut out = String::new();
        for (held, symbol) in [
            (self.control, '⌃'),
            (self.option, '⌥'),
            (self.shift, '⇧'),
            (self.command, '⌘'),
        ] {
            if held {
                out.push(symbol);
            }
        }
        match self.name {
            KeyName::Char(c) => out.extend(c.to_uppercase()),
            KeyName::Left => out.push('←'),
            KeyName::Right => out.push('→'),
            KeyName::Up => out.push('↑'),
            KeyName::Down => out.push('↓'),
            KeyName::Home => out.push_str("Home"),
            KeyName::End => out.push_str("End"),
            KeyName::Return => out.push_str("Return"),
            KeyName::Escape => out.push_str("Esc"),
            KeyName::Tab => out.push_str("Tab"),
        }
        out
    }
}
