# Help to make it better

## Report a problem

[Open an issue](https://github.com/Berserker181/chat-rule-checker/issues/new/choose). For a false alarm or a missed problem, please add the few lines of code that show it. Leave out names, keys and anything else that should stay private: issues are public.

## Change the code

1. Install [Node.js](https://nodejs.org) and [Rust](https://rustup.rs).
2. The plugin is in `src`. The checks are in `sharp-luau/src/game`, and their wording is in `rules.rs` there. [docs/design.md](docs/design.md) explains how it fits together.
3. Add a test that fails without your change.
4. Run `node tests/run-all.mjs`. [docs/testing.md](docs/testing.md) has the other kinds of tests.
5. Open a pull request that says what changes for the person who uses the plugin.

What you add gets the license of this project: MIT or Apache-2.0, whichever the user prefers.
