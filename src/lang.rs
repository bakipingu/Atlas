// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::path::Path;

pub struct Lang {
    pub name: &'static str,
    extensions: &'static [&'static str],
    filenames: &'static [&'static str],
    pub line_comment: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
}

const C_BLOCK: Option<(&str, &str)> = Some(("/*", "*/"));

const fn lang(
    name: &'static str,
    extensions: &'static [&'static str],
    line_comment: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
) -> Lang {
    Lang {
        name,
        extensions,
        filenames: &[],
        line_comment,
        block_comment,
    }
}

pub static LANGS: &[Lang] = &[
    lang("Rust", &["rs"], &["//"], C_BLOCK),
    lang("C", &["c", "h"], &["//"], C_BLOCK),
    lang(
        "C++",
        &["cpp", "cc", "cxx", "hpp", "hh", "hxx"],
        &["//"],
        C_BLOCK,
    ),
    lang("C#", &["cs"], &["//"], C_BLOCK),
    lang("Go", &["go"], &["//"], C_BLOCK),
    lang("Java", &["java"], &["//"], C_BLOCK),
    lang("Kotlin", &["kt", "kts"], &["//"], C_BLOCK),
    lang("Scala", &["scala", "sc"], &["//"], C_BLOCK),
    lang("Swift", &["swift"], &["//"], C_BLOCK),
    lang("Dart", &["dart"], &["//"], C_BLOCK),
    lang("Zig", &["zig"], &["//"], None),
    lang("JavaScript", &["js", "mjs", "cjs", "jsx"], &["//"], C_BLOCK),
    lang("TypeScript", &["ts", "mts", "cts", "tsx"], &["//"], C_BLOCK),
    lang("PHP", &["php"], &["//", "#"], C_BLOCK),
    lang("CSS", &["css", "scss", "less"], &[], C_BLOCK),
    lang("Python", &["py", "pyi"], &["#"], Some(("\"\"\"", "\"\"\""))),
    lang(
        "Ruby",
        &["rb", "rake", "gemspec"],
        &["#"],
        Some(("=begin", "=end")),
    ),
    lang("Perl", &["pl", "pm"], &["#"], None),
    lang("R", &["r", "R"], &["#"], None),
    lang("Julia", &["jl"], &["#"], Some(("#=", "=#"))),
    lang("Elixir", &["ex", "exs"], &["#"], None),
    lang("Nim", &["nim"], &["#"], Some(("#[", "]#"))),
    lang("Shell", &["sh", "bash", "zsh", "fish"], &["#"], None),
    lang("PowerShell", &["ps1", "psm1"], &["#"], Some(("<#", "#>"))),
    lang("TOML", &["toml"], &["#"], None),
    lang("YAML", &["yaml", "yml"], &["#"], None),
    lang("Nix", &["nix"], &["#"], C_BLOCK),
    lang("Haskell", &["hs"], &["--"], Some(("{-", "-}"))),
    lang("Elm", &["elm"], &["--"], Some(("{-", "-}"))),
    lang("Lua", &["lua"], &["--"], Some(("--[[", "]]"))),
    lang("SQL", &["sql"], &["--"], C_BLOCK),
    lang("Clojure", &["clj", "cljs", "cljc", "edn"], &[";"], None),
    lang("Lisp", &["lisp", "el", "scm", "rkt"], &[";"], None),
    lang("Erlang", &["erl", "hrl"], &["%"], None),
    lang("OCaml", &["ml", "mli"], &[], Some(("(*", "*)"))),
    lang("F#", &["fs", "fsi", "fsx"], &["//"], Some(("(*", "*)"))),
    lang("Tcl", &["tcl"], &["#"], None),
    lang("Vim script", &["vim"], &["\""], None),
    lang("HTML", &["html", "htm"], &[], Some(("<!--", "-->"))),
    lang("XML", &["xml", "svg", "xsd"], &[], Some(("<!--", "-->"))),
    lang("Vue", &["vue"], &["//"], Some(("<!--", "-->"))),
    lang("Svelte", &["svelte"], &["//"], Some(("<!--", "-->"))),
    lang("Markdown", &["md", "markdown"], &[], Some(("<!--", "-->"))),
    lang("JSON", &["json", "jsonc"], &["//"], None),
    Lang {
        name: "Make",
        extensions: &["mk"],
        filenames: &["Makefile", "makefile", "GNUmakefile"],
        line_comment: &["#"],
        block_comment: None,
    },
    Lang {
        name: "Docker",
        extensions: &["dockerfile"],
        filenames: &["Dockerfile", "Containerfile"],
        line_comment: &["#"],
        block_comment: None,
    },
];

pub fn detect(path: &Path) -> Option<&'static Lang> {
    let file_name = path.file_name()?.to_str()?;
    if let Some(lang) = LANGS.iter().find(|l| l.filenames.contains(&file_name)) {
        return Some(lang);
    }
    let ext = path.extension()?.to_str()?;
    LANGS.iter().find(|l| l.extensions.contains(&ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_by_extension_and_by_name() {
        assert_eq!(detect(Path::new("src/main.rs")).unwrap().name, "Rust");
        assert_eq!(detect(Path::new("a/b/Makefile")).unwrap().name, "Make");
        assert!(detect(Path::new("photo.jpeg")).is_none());
        assert!(detect(Path::new("LICENSE")).is_none());
    }

    #[test]
    fn no_extension_is_claimed_twice() {
        let mut seen = std::collections::HashSet::new();
        for ext in LANGS.iter().flat_map(|l| l.extensions) {
            assert!(seen.insert(ext), "duplicate extension {ext}");
        }
    }
}
