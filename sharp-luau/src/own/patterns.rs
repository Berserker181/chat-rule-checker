//! Names and places as a person writes them in the settings: `StarterGui.*.Shop`, `Btn*`, PascalCase.

use crate::budget::Steps;

/// Whether a name fits. A `*` stands for any number of letters.
pub fn fits(pattern: &str, name: &str, steps: &Steps) -> bool {
    walk(pattern, name, false, steps)
}

/// Whether a thing is at this place or somewhere in it. A `*` stands for a part of one name, and not for a dot.
pub fn is_in(pattern: &str, path: &str, steps: &Steps) -> bool {
    walk(pattern, path, true, steps)
}

/// The same time for each letter, whatever the pattern is: all ways to read it are followed at once.
fn walk(pattern: &str, text: &str, is_place: bool, steps: &Steps) -> bool {
    if !pattern.contains('*') {
        steps.tick();
        let rest = text.strip_prefix(pattern);
        return rest.is_some_and(|rest| rest.is_empty() || is_place && rest.starts_with('.'));
    }
    let pattern = pattern.as_bytes();
    let mut at = vec![false; pattern.len() + 1];
    // A star can stand for nothing.
    let spread = |at: &mut Vec<bool>| {
        for place in 0..pattern.len() {
            if at[place] && pattern[place] == b'*' {
                at[place + 1] = true;
            }
        }
    };
    at[0] = true;
    spread(&mut at);
    for byte in text.bytes() {
        if is_place && byte == b'.' && at[pattern.len()] {
            return true;
        }
        let mut next = vec![false; pattern.len() + 1];
        for (place, symbol) in pattern.iter().enumerate() {
            steps.tick();
            if at[place] && *symbol == b'*' {
                next[place] |= !(is_place && byte == b'.');
            } else if at[place] && *symbol == byte {
                next[place + 1] = true;
            }
        }
        at = next;
        spread(&mut at);
    }
    at[pattern.len()]
}

/// How the words of a name are put together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Pascal,
    Camel,
    Snake,
    Upper,
}

impl Style {
    pub const ALL: [(&'static str, Self); 4] = [
        ("PascalCase", Self::Pascal),
        ("camelCase", Self::Camel),
        ("snake_case", Self::Snake),
        ("UPPER_CASE", Self::Upper),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(_, style)| *style == self).map_or("", |(name, _)| name)
    }

    pub fn fits(self, name: &str) -> bool {
        let first = name.bytes().next().unwrap_or_default();
        let only = |more: fn(u8) -> bool| name.bytes().all(|byte| byte.is_ascii_digit() || more(byte));
        match self {
            Self::Pascal => first.is_ascii_uppercase() && only(|byte| byte.is_ascii_alphabetic()),
            Self::Camel => first.is_ascii_lowercase() && only(|byte| byte.is_ascii_alphabetic()),
            Self::Snake => first.is_ascii_lowercase() && only(|byte| byte.is_ascii_lowercase() || byte == b'_'),
            Self::Upper => first.is_ascii_uppercase() && only(|byte| byte.is_ascii_uppercase() || byte == b'_'),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_and_places() {
        let steps = Steps::default();
        for (pattern, name, wanted) in [
            ("Btn*", "BtnBuy", true),
            ("Btn*", "Btn", true),
            ("Btn*", "MyBtn", false),
            ("*Btn", "MyBtn", true),
            ("*a*b*", "xxaxxbxx", true),
            ("*a*b*", "xxbxxaxx", false),
            ("*", "", true),
            ("a", "a.b", false),
        ] {
            assert_eq!(fits(pattern, name, &steps), wanted, "{pattern} {name}");
        }
        for (pattern, path, wanted) in [
            ("A.B", "A.B", true),
            ("A.B", "A.B.C.D", true),
            ("A.B", "A.Bc", false),
            ("A.*.C", "A.B.C.D", true),
            ("A.*.C", "A.B.X.C", false),
            ("*.C", "A.C", true),
            ("A.B*", "A.Box.C", true),
        ] {
            assert_eq!(is_in(pattern, path, &steps), wanted, "{pattern} {path}");
        }
        // One that takes others minutes.
        assert!(!fits(&"*a".repeat(200), &"a".repeat(199), &steps));
    }

    #[test]
    fn styles() {
        let fitting =
            |name: &str| Style::ALL.iter().filter(|(_, one)| one.fits(name)).map(|(n, _)| *n).collect::<Vec<_>>();
        assert_eq!(fitting("ShopFrame"), ["PascalCase"]);
        assert_eq!(fitting("shopFrame"), ["camelCase"]);
        assert_eq!(fitting("shop_frame"), ["snake_case"]);
        assert_eq!(fitting("SHOP_2"), ["UPPER_CASE"]);
        assert_eq!(fitting("Shop Frame"), [""; 0]);
        assert_eq!(fitting(""), [""; 0]);
    }
}
