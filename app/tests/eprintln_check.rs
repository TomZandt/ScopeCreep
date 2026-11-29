//! The eprintln check (#277, spec #264, ADR 0054), like `style_check.rs`: the app's code logs through `tracing`,
//! so a bare `eprintln!` in `src/` fails here. A line in the log reaches the report; a line on stderr does not.
//! Tests, examples and tools print as they like; so does everything from `#[cfg(test)]` on.

/// The lines of `source` that call `eprintln!` or `eprint!` in code (not in a comment).
fn bare_prints(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        let code = line.split("//").next().unwrap_or("");
        if code.contains("eprintln!") || code.contains("eprint!") {
            found.push(format!("line {}: {}", n + 1, line.trim()));
        }
    }
    found
}

fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn the_app_holds_no_bare_eprintln() {
    let mut files = Vec::new();
    rust_files(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty());
    for file in files {
        let found = bare_prints(&std::fs::read_to_string(&file).unwrap());
        assert!(
            found.is_empty(),
            "{} prints with eprintln, use tracing::warn! or tracing::info!:\n{}",
            file.display(),
            found.join("\n")
        );
    }
}

#[test]
fn the_check_fails_on_a_planted_eprintln_and_passes_comments() {
    assert_eq!(bare_prints("    eprintln!(\"oops {e}\");").len(), 1);
    assert_eq!(bare_prints("eprint!(\"x\");").len(), 1);
    assert!(bare_prints("// the bare eprintln! calls").is_empty());
    assert!(bare_prints("tracing::warn!(\"fine\");").is_empty());
    assert!(bare_prints("#[cfg(test)]\nmod t { fn f() { eprintln!(\"ok\"); } }").is_empty());
}
