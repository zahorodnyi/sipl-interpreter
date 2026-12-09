use std::fs;
use std::path::{Path, PathBuf};

const INVALID: &[(&str, &str)] = &[
    ("empty_body", "expected statement, found 'end'"),
    ("trailing_semicolon", "expected statement, found 'end'"),
    ("missing_else", "expected 'else', found 'end'"),
    ("missing_do", "expected 'do', found identifier 'X'"),
    ("missing_end", "expected 'end', found end of input"),
    ("missing_begin", "expected 'begin', found identifier 'X'"),
    ("equals_as_assignment", "expected ':=', found '='"),
    ("unsupported_division", "unexpected character '/'"),
    ("unsupported_less_than", "unexpected character '<'"),
    (
        "condition_without_comparison",
        "expected '=' or '>', found 'do'",
    ),
    ("unbalanced_parenthesis", "expected ')', found 'end'"),
    (
        "negated_variable",
        "expected number immediately after '-', found identifier 'Y'",
    ),
];

fn sipl_files(dir: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    let mut files: Vec<_> = fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", root.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sipl"))
        .collect();
    files.sort();
    files
}

fn stem(path: &Path) -> &str {
    path.file_stem().unwrap().to_str().unwrap()
}

#[test]
fn valid_programs_parse() {
    let files = sipl_files("grammar/valid");
    assert!(files.len() >= 10);
    for path in files.iter().chain(&sipl_files("examples")) {
        let source = fs::read_to_string(path).unwrap();
        if let Err(diag) = sipl_core::parse(&source) {
            panic!("{}", diag.render(&source, &path.display().to_string()));
        }
    }
}

#[test]
fn invalid_programs_report_expected_errors() {
    let files = sipl_files("grammar/invalid");
    assert!(files.len() >= 10);
    assert_eq!(files.len(), INVALID.len());
    for path in &files {
        let (_, expected) = INVALID
            .iter()
            .find(|(name, _)| *name == stem(path))
            .unwrap_or_else(|| panic!("no expectation for {}", path.display()));
        let source = fs::read_to_string(path).unwrap();
        let diag = sipl_core::parse(&source).expect_err(stem(path));
        assert_eq!(diag.message, *expected, "{}", stem(path));
    }
}
