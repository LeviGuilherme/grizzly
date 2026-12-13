//! `risk-analyzer <case or folder> ...`: checks each case against its expected
//! answers; a `generate <n>` case reports the time of the analysis instead.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use risk_analyzer::analysis::Resolution;
use risk_analyzer::{case, check, first_stack, generate};

const SCALE_REPEATS: u32 = 5;
/// Above this size the plain reading is too slow to repeat; it runs once.
const PLAIN_READING_LIMIT: usize = 20_000;

fn best_time(
    program: &case::Program,
    resolution: Resolution,
    repeats: u32,
) -> (f64, case::StackAnswer) {
    let mut best = f64::MAX;
    let mut answer = None;
    for _ in 0..repeats {
        let start = Instant::now();
        answer = Some(first_stack(program, resolution));
        best = best.min(start.elapsed().as_secs_f64());
    }
    (best, answer.expect("ran at least once"))
}

fn case_files(path: &Path) -> Vec<PathBuf> {
    if path.is_dir() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(path)
            .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        files.retain(|f| f.extension().is_some_and(|e| e == "case"));
        files.sort();
        files
    } else {
        vec![path.to_path_buf()]
    }
}

fn run_case(path: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let program = case::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(count) = program.generate {
        let generated = generate::program(count);
        let calls = generated.calls.len();
        let (by_type, answer) = best_time(&generated, Resolution::TypeNodes, SCALE_REPEATS);
        let repeats = if count > PLAIN_READING_LIMIT {
            1
        } else {
            SCALE_REPEATS
        };
        let (per_candidate, plain_answer) =
            best_time(&generated, Resolution::EdgePerCandidate, repeats);
        println!(
            "{}: {count} functions, {calls} calls, stack {answer}; type nodes {:.2} ms (best of {SCALE_REPEATS}), edge per candidate {:.2} ms (best of {repeats})",
            path.display(),
            by_type * 1000.0,
            per_candidate * 1000.0,
        );
        return Ok(answer == plain_answer);
    }
    let lines = check(&program);
    let all_ok = lines.iter().all(|l| l.ok);
    println!(
        "{}: {}",
        path.display(),
        if all_ok { "ok" } else { "DIFFERENT" }
    );
    for line in lines {
        println!("  {} {}", if line.ok { "ok  " } else { "diff" }, line.text);
    }
    Ok(all_ok)
}

fn main() -> ExitCode {
    let paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if paths.is_empty() {
        eprintln!("usage: risk-analyzer <case or folder> ...");
        return ExitCode::from(2);
    }
    let mut all_ok = true;
    for path in paths.iter().flat_map(|p| case_files(p)) {
        match run_case(&path) {
            Ok(ok) => all_ok &= ok,
            Err(message) => {
                eprintln!("error: {message}");
                all_ok = false;
            }
        }
    }
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
