//! Every hand-written case gives its expected answers.

use std::path::Path;

#[test]
fn every_case_gives_its_expected_answers() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
    let mut checked = 0;
    for entry in std::fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "case") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let program =
            risk_analyzer::case::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if program.generate.is_some() {
            continue;
        }
        for line in risk_analyzer::check(&program) {
            assert!(line.ok, "{}: {}", path.display(), line.text);
        }
        checked += 1;
    }
    assert!(checked >= 15, "only {checked} cases");
}
