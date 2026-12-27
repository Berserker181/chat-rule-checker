//! Names and places as a person writes them in the settings: `StarterGui.*.Shop`, `Btn*`, PascalCase.

use crate::budget::Steps;

/// Whether a name fits. A `*` stands for any number of letters.
pub fn fits(pattern: &str, name: &str, steps: &Steps) -> bool {
    steps.tick();
    if !pattern.contains('*') {
        return pattern == name;
    }
    let (pattern, name) = (pattern.as_bytes(), name.as_bytes());
    let (mut at, mut place) = (0, 0);
    // The last star, and the first letter that it doesn't stand for yet. Only that one has to be tried again, so the time
    // is at most one length times the other.
    let mut last: Option<(usize, usize)> = None;
    while at < name.len() {
        steps.tick();
        match pattern.get(place) {
            Some(b'*') => {
                last = Some((place, at));
                place += 1;
            }
            Some(symbol) if *symbol == name[at] => {
                place += 1;
                at += 1;
            }
            _ => {
                let Some((star, from)) = last else { return false };
                last = Some((star, from + 1));
                place = star + 1;
                at = from + 1;
            }
        }
    }
    pattern[place..].iter().all(|symbol| *symbol == b'*')
}

/// Whether a thing is at this place or somewhere in it. A `*` stands for a part of one name, and not for a dot.
pub fn is_in(pattern: &str, path: &str, steps: &Steps) -> bool {
    if !pattern.contains('*') {
        steps.tick();
        let rest = path.strip_prefix(pattern);
        return rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
    }
    let mut parts = path.split('.');
    pattern.split('.').all(|wanted| parts.next().is_some_and(|part| fits(wanted, part, steps)))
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
