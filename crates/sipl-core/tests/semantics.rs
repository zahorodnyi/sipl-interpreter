use std::fs;
use std::path::Path;

#[test]
fn examples_match_golden_terms() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0;
    for entry in fs::read_dir(root.join("../../examples")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "sipl") {
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap();
        let golden = root.join("tests/golden").join(format!("{name}.term"));
        let expected = fs::read_to_string(&golden)
            .unwrap_or_else(|_| panic!("missing golden file {}", golden.display()));
        let program = sipl_core::parse(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            sipl_core::sem_p(&program).to_string(),
            expected.trim_end(),
            "{name}"
        );
        checked += 1;
    }
    assert!(checked >= 3);
}
