//! The download: puts the plugin into Studio and checks games for it. It has no window on Windows and on a Mac, and runs
//! in a terminal on Linux.
#![cfg_attr(windows, windows_subsystem = "windows")]

use sharp_luau::server::{self, Server};
use sharp_luau::studio;

// Checks ask for memory all the time, on all cores. Here so that the library stays without it, for tests and browsers.
#[cfg(windows)]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The program starts itself with this word, to go on after the person has answered. Only on a Mac.
const BACKGROUND: &str = "background";

fn main() {
    if std::env::args().nth(1).is_some_and(|word| word == BACKGROUND) {
        // Whoever started this one goes on if it can't.
        if let Ok(listeners) = server::take_over(server::PORT) {
            Server::default().run(&listeners, |_| ());
        }
        return;
    }
    let plugin = studio::install_and_tell();
    let listeners = match server::take_over(server::PORT) {
        Ok(listeners) => listeners,
        Err(error) => {
            tell(&format!(
                "{plugin}\n\nThe checker could not start: {error}\n\n\
                 If an older version is open in another window, close that window and open this program again."
            ));
            std::process::exit(2);
        }
    };
    let server = std::thread::spawn(move || Server::default().run(&listeners, |_| ()));
    let keep = ask(&format!(
        "{plugin}\n\nOpen your game in Studio first. Then open the Plugins tab and click \"Check game\".\n\
         You won't see the button before a game is open.\n\n{CHOICE}"
    ));
    if keep {
        #[cfg(target_os = "macos")]
        go_on_in_background();
        let _ = server.join();
    }
}

#[cfg(windows)]
const CHOICE: &str = "OK: keep the checker running in the background. The plugin needs it.\n\
     Cancel: stop the checker. You can also open this program again later to stop it.";
#[cfg(target_os = "macos")]
const CHOICE: &str = "Keep running: the checker goes on in the background. The plugin needs it.\n\
     Stop: end the checker. You can also open this app again later to stop it.";
#[cfg(not(any(windows, target_os = "macos")))]
const CHOICE: &str = "Keep this terminal open while you use the plugin. To stop the checker, press Ctrl+C or close it.";

/// Shows a message with OK and Cancel. Returns whether the answer was OK.
#[cfg(windows)]
fn ask(message: &str) -> bool {
    use win_msgbox::{information, OkayCancel};
    let answer = information::<OkayCancel>(message).title("Chat Rule Checker").set_foreground().show();
    // Without a message there is no way to answer, and then the plugin should still work.
    !matches!(answer, Ok(OkayCancel::Cancel))
}

/// Shows a message with "Keep running" and "Stop". Returns whether to go on.
#[cfg(target_os = "macos")]
fn ask(message: &str) -> bool {
    show(message, "{\"Stop\", \"Keep running\"}") != "Stop"
}

/// Shows a message with these buttons, the last of which is the usual one. Returns the name of the pressed one, or
/// nothing if the message can't be shown. Without a message there is no way to answer, and then the plugin should still
/// work.
#[cfg(target_os = "macos")]
fn show(message: &str, buttons: &str) -> String {
    // The message is an argument and no part of the script, so nothing in it can be taken for a command.
    let script = format!(
        "on run told\n\
         activate\n\
         button returned of (display dialog (item 1 of told) with title \"Chat Rule Checker\" \
         buttons {buttons} default button (count {buttons}))\n\
         end run"
    );
    let answer = std::process::Command::new("/usr/bin/osascript").args(["-e", &script, message]).output();
    answer.map_or(String::new(), |answer| String::from_utf8_lossy(&answer.stdout).trim().into())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn ask(message: &str) -> bool {
    println!("{message}");
    true
}

/// Shows a message that asks nothing.
fn tell(message: &str) {
    #[cfg(target_os = "macos")]
    show(message, "{\"OK\"}");
    #[cfg(not(target_os = "macos"))]
    ask(message);
}

/// While an app runs, a Mac doesn't start it a second time, and then nobody could stop it by opening it again. So a
/// program of its own goes on, and asks this one to stop. If it can't start, this one just stays.
#[cfg(target_os = "macos")]
fn go_on_in_background() {
    use std::os::unix::process::CommandExt as _;
    use std::process::{Command, Stdio};
    let Ok(program) = std::env::current_exe() else { return };
    let nothing = Stdio::null;
    // In a group of its own, because a Mac ends what is left of an app's group together with the app.
    let _ = Command::new(program)
        .arg(BACKGROUND)
        .stdin(nothing())
        .stdout(nothing())
        .stderr(nothing())
        .process_group(0)
        .spawn();
}
