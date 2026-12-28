//! Functions that only call themselves, and web requests without an address.

fn errors(source: &str) -> Vec<(u32, &'static str)> {
    let lines = |at: u32| source[..at as usize].matches('\n').count() as u32 + 1;
    sharp_luau::lint::check_errors(source.as_bytes())
        .iter()
        .map(|found| (lines(found.span.start), found.rule))
        .collect()
}

fn is_right(source: &str) {
    assert_eq!(errors(source), [], "{source}");
}

#[test]
fn a_function_that_starts_by_calling_itself() {
    let wrong = |source: &str| assert_eq!(errors(source), [(3, "InfiniteLoop")], "{source}");
    wrong("local Section = {}\nfunction Section:Destroy()\n\tSection:Destroy()\nend\nreturn Section");
    wrong("local Section = {}\nfunction Section.Clear(all)\n\treturn Section.Clear(all)\nend\nreturn Section");
    wrong("local count = 0\nlocal function step(by)\n\tstep(by + count)\nend\nreturn step");
    wrong("print(1)\nfunction refresh()\n\trefresh()\nend\nrefresh()");
}

#[test]
fn a_function_that_can_stop_calling_itself() {
    // The object can have its own Destroy.
    is_right("local Section = {}\nfunction Section:Destroy()\n\tself:Destroy()\nend\nreturn Section");
    is_right("local Section = {}\nfunction Section:Destroy()\n\tSection.Frame:Destroy()\nend\nreturn Section");
    is_right("local function step(by)\n\tif by > 0 then\n\t\tstep(by - 1)\n\tend\nend\nreturn step");
    is_right("local function step(by)\n\tby -= 1\n\tif by > 0 then\n\t\tstep(by)\n\tend\nend\nreturn step");
    // Waiting between the calls takes days to fill the stack.
    is_right("local function step()\n\ttask.wait(1)\n\tstep()\nend\nreturn step");
    is_right("local function step()\n\tstep(task.wait(1))\nend\nreturn step");
    is_right("local function step()\n\ttask.spawn(step)\nend\nreturn step");
    // Another function takes its place later.
    is_right(
        "local Section = {}\nfunction Section.Clear()\n\tSection.Clear()\nend\nSection.Clear = print\nreturn Section",
    );
    is_right("local step\nlocal old = function() end\nstep = old\nreturn step");
}

#[test]
fn a_web_request_without_an_address() {
    let ask = |table: &str| {
        format!("local HttpService = game:GetService(\"HttpService\")\nlocal url = \"https://example.com\"\nreturn HttpService:RequestAsync({table})")
    };
    assert_eq!(errors(&ask("{ url = url, method = \"PUT\" }")), [(3, "UnknownMember")]);
    assert_eq!(errors(&ask("{ Method = \"GET\" }")), [(3, "UnknownMember")]);
    is_right(&ask("{ Url = url, Method = \"PUT\" }"));
    is_right(&ask("{ [\"Url\"] = url }"));
    is_right(&ask("{ [url] = url }"));
    is_right("local options = {}\noptions.Url = \"https://example.com\"\nreturn game:GetService(\"HttpService\"):RequestAsync(options)");
    // Programs that aren't Roblox have their own words for it.
    is_right("local http = require(\"./http\")\nreturn http:RequestAsync({ url = \"https://example.com\" })");
}
