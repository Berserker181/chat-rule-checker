//! Patterns for paths, as in a project file: "**/*.spec.luau". `*` stays in one folder, `**` goes through all of them, `?`
//! is one sign, and `{a,b}` is one of these.

/// So many patterns can come from one with `{a,b}` in it.
const MOST: usize = 64;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Is(char),
    One,
    Any,
    /// `**/`: any number of folders.
    Folders,
    Everything,
}

/// A pattern that was read.
pub struct Glob(Vec<Vec<Part>>);

impl Glob {
    /// Nothing if it has something in it that isn't understood, such as `[a-z]`.
    pub fn new(pattern: &str) -> Option<Self> {
        let mut open = vec![pattern.trim_start_matches("./").to_owned()];
        let mut done = Vec::new();
        while let Some(one) = open.pop() {
            let Some(start) = one.find('{') else {
                done.push(parts(&one)?);
                continue;
            };
            let end = start + one[start..].find('}')?;
            let choices = &one[start + 1..end];
            if choices.contains('{') || open.len() + done.len() > MOST {
                return None;
            }
            open.extend(choices.split(',').map(|choice| format!("{}{choice}{}", &one[..start], &one[end + 1..])));
        }
        Some(Self(done))
    }

    /// `path` has "/" between its folders.
    pub fn fits(&self, path: &str) -> bool {
        self.0.iter().any(|parts| fits(parts, path))
    }
}

fn parts(pattern: &str) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    let mut rest = pattern;
    while let Some(first) = rest.chars().next() {
        let (part, length) = match first {
            '*' if rest.starts_with("**/") => (Part::Folders, 3),
            '*' if rest.starts_with("**") => (Part::Everything, 2),
            '*' => (Part::Any, 1),
            '?' => (Part::One, 1),
            '[' | ']' | '}' | '\\' => return None,
            _ => (Part::Is(first), first.len_utf8()),
        };
        parts.push(part);
        rest = &rest[length..];
    }
    Some(parts)
}

/// Goes through the path once and keeps all ways to read it, so no pattern takes long.
fn fits(parts: &[Part], path: &str) -> bool {
    // Whether the first parts can end here.
    let mut now = vec![false; parts.len() + 1];
    now[0] = true;
    let skip = |now: &mut Vec<bool>| {
        for (at, part) in parts.iter().enumerate() {
            now[at + 1] |= now[at] && matches!(part, Part::Any | Part::Folders | Part::Everything);
        }
    };
    skip(&mut now);
    // In "**/a" the "a" can only come after a "/".
    let mut inside = vec![false; parts.len()];
    for sign in path.chars() {
        let mut next = vec![false; parts.len() + 1];
        for (at, part) in parts.iter().enumerate() {
            match part {
                Part::Is(one) => next[at + 1] |= now[at] && *one == sign,
                Part::One => next[at + 1] |= now[at] && sign != '/',
                Part::Any => next[at] |= now[at] && sign != '/',
                Part::Everything => next[at] |= now[at],
                Part::Folders => {
                    let is_in = now[at] || inside[at];
                    inside[at] = is_in && sign != '/';
                    next[at] |= is_in && sign == '/';
                }
            }
        }
        // What `*` and `**` have eaten stays with them, and can also be all.
        now = next;
        skip(&mut now);
    }
    now[parts.len()]
}

#[cfg(test)]
mod tests {
    use super::Glob;

    #[test]
    fn patterns() {
        for (pattern, path, is_right) in [
            ("**/*.spec.luau", "a/b/c.spec.luau", true),
            ("**/*.spec.luau", "c.spec.luau", true),
            ("**/*.spec.luau", "a/c.luau", false),
            ("src/*", "src/a", true),
            ("src/*", "src/a/b", false),
            ("src/**", "src/a/b", true),
            ("**/node_modules", "x/node_modules", true),
            ("**/node_modules", "xnode_modules", false),
            ("**/node_modules", "a/xnode_modules", false),
            ("a/**/b", "a/b", true),
            ("a/**/b", "a/x/y/b", true),
            ("a/**/b", "ab", false),
            ("*.{lua,luau}", "x.lua", true),
            ("*.{lua,luau}", "x.txt", false),
            ("a?c", "abc", true),
            ("a?c", "a/c", false),
            ("", "", true),
            ("", "a", false),
        ] {
            assert_eq!(Glob::new(pattern).expect(pattern).fits(path), is_right, "{pattern} {path}");
        }
        assert!(Glob::new("[a-z]").is_none() && Glob::new("{a").is_none());
        assert!(!Glob::new(&"**/*a".repeat(200)).expect("a long one").fits(&"a/".repeat(5000)));
    }
}
