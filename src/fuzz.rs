//! `grizzly test --fuzz` (Chapter 20, `specs/022-integration-tests-and-fuzzing`
//! R3): supervises the search that the test program runs in one process,
//! with the engine of `rt/grz_fuzz.h`. The search shares the input of the
//! run in progress through a file mapped in memory; when the program stops,
//! or stops answering for a second, that input is the finding. It is reduced
//! by removing pieces while it still fails the same way, and saved among the
//! test's inputs, which every `grizzly test` runs from then on.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long one input may run: past it, the input is a hang.
pub const RUN_LIMIT: Duration = Duration::from_secs(1);

/// The size of the inputs the search makes, unless `--max-len` says another.
pub const DEFAULT_MAX_LEN: usize = 4096;

/// What reduction may spend: runs, and time.
const REDUCE_RUNS: usize = 4000;
const REDUCE_TIME: Duration = Duration::from_secs(60);

/// The header of the shared file: inputs run (8 bytes), size of the corpus
/// (4) and size of the input in progress (4), then the input.
const HEADER: usize = 16;

pub struct Search<'a> {
    /// The test program, built for the search.
    pub exe: &'a Path,
    /// The full name of the test, as `packet.sum_survives_anything`.
    pub test: &'a str,
    /// The folder of its saved inputs, from the package's folder.
    pub inputs: &'a str,
    /// The package's folder.
    pub root: &'a Path,
    /// The saved inputs, by their path from the package's folder.
    pub saved: &'a [String],
    pub seconds: Option<u64>,
    pub max_len: usize,
    /// A folder of its own for the shared files.
    pub scratch: &'a Path,
}

/// The end of one run of the test program.
pub struct End {
    pub code: Option<i32>,
    pub stderr: String,
    /// It ran past its time limit and was stopped.
    pub hang: bool,
}

impl End {
    /// What makes two failures the same: the kind of trap and its place,
    /// the line of a false `assert`, the error returned, the kind of a report
    /// of the sanitizers and its place, or a hang.
    fn signature(&self) -> String {
        if self.hang {
            return "hang".into();
        }
        for line in self.stderr.lines() {
            let line = line.trim();
            if line.starts_with("trap: ")
                || line.starts_with("assert failed at ")
                || line.starts_with("returned ")
                || line.starts_with("panic")
            {
                return line.to_string();
            }
            if let Some(at) = line.find("ERROR: AddressSanitizer: ") {
                let kind = line[at + 25..].split_whitespace().next().unwrap_or("");
                return format!("address: {kind}");
            }
            if let Some(at) = line.find(": runtime error: ") {
                return format!("undefined: {}", &line[..at]);
            }
        }
        format!("exit {:?}", self.code)
    }

    /// What to show of the failure: the report, or the hang.
    fn report(&self) -> String {
        if self.hang {
            return format!("hang: more than {} s on one input", RUN_LIMIT.as_secs());
        }
        let text = self.stderr.trim_end();
        if text.is_empty() {
            return format!("ended with exit code {:?}", self.code);
        }
        text.lines().take(40).collect::<Vec<_>>().join("\n")
    }
}

/// Runs a command with standard error kept and a time limit.
pub fn run_limited(cmd: &mut Command, limit: Duration) -> std::io::Result<End> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut pipe = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = pipe.as_mut() {
            let _ = p.read_to_end(&mut s);
        }
        String::from_utf8_lossy(&s).replace("\r\n", "\n")
    });
    let start = Instant::now();
    let (code, hang) = loop {
        if let Some(status) = child.try_wait()? {
            break (status.code(), false);
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break (None, true);
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let stderr = reader.join().unwrap_or_default();
    Ok(End { code, stderr, hang })
}

/// One run of the test with one input, as `grizzly test` makes it.
fn run_input(s: &Search, input: &[u8], file: &Path) -> std::io::Result<End> {
    std::fs::write(file, input)?;
    run_limited(Command::new(s.exe).arg(s.test).arg(file), RUN_LIMIT)
}

/// The search. Exits with 1 when an input fails, and with 0 when
/// `--seconds` pass first.
pub fn run(s: &Search) -> i32 {
    match search(s) {
        Ok(code) => code,
        Err(e) => {
            errln!("error: the search stopped: {e}");
            2
        }
    }
}

fn search(s: &Search) -> std::io::Result<i32> {
    let shared = s.scratch.join("shared");
    let seeds = s.scratch.join("seeds");
    std::fs::write(&shared, [0u8; HEADER])?;
    let mut all = Vec::new();
    for path in s.saved {
        let bytes = std::fs::read(s.root.join(path))?;
        all.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        all.extend_from_slice(&bytes);
    }
    std::fs::write(&seeds, &all)?;
    match s.seconds {
        Some(n) => outln!("fuzzing {} for {n} s", s.test),
        None => outln!("fuzzing {}", s.test),
    }
    let mut child = Command::new(s.exe)
        .arg("--grz-fuzz")
        .arg(s.test)
        .arg(&shared)
        .arg(s.max_len.to_string())
        .arg(&seeds)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut pipe = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = pipe.as_mut() {
            let _ = p.read_to_end(&mut s);
        }
        String::from_utf8_lossy(&s).replace("\r\n", "\n")
    });
    let start = Instant::now();
    let mut last_runs = 0u64;
    let mut moved = Instant::now();
    let mut shown = 0u64;
    let (code, hang) = loop {
        std::thread::sleep(Duration::from_millis(20));
        if let Some(status) = child.try_wait()? {
            break (status.code(), false);
        }
        let (runs, corpus) = header(&shared);
        if runs != last_runs {
            last_runs = runs;
            moved = Instant::now();
        }
        // The first input waits for the program to start.
        let limit = if runs == 0 { 10 * RUN_LIMIT } else { RUN_LIMIT };
        if moved.elapsed() > limit + Duration::from_millis(100) {
            let _ = child.kill();
            let _ = child.wait();
            break (None, true);
        }
        let secs = start.elapsed().as_secs();
        if secs >= shown + 10 {
            shown = secs - secs % 10;
            if let Err(e) = crate::out::try_write(format_args!(
                "  {shown} s: {runs} inputs, {corpus} in the corpus\n"
            )) {
                let _ = child.kill();
                let _ = child.wait();
                crate::out::leave(&e);
            }
        }
        if s.seconds
            .is_some_and(|n| start.elapsed() >= Duration::from_secs(n))
        {
            let _ = child.kill();
            let _ = child.wait();
            outln!(
                "no input made it fail: {runs} inputs in {} s, {corpus} in the corpus",
                start.elapsed().as_secs()
            );
            return Ok(0);
        }
    };
    let stderr = reader.join().unwrap_or_default();
    let found = End { code, stderr, hang };
    let bytes = std::fs::read(&shared)?;
    let (runs, _) = header(&shared);
    let len = bytes
        .get(12..16)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .unwrap_or(0);
    let input = bytes
        .get(HEADER..HEADER + len)
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    let file = s.scratch.join("input");
    let first = run_input(s, &input, &file)?;
    let (input, end) = if first.signature() == found.signature() {
        reduce(s, input, &file, first)?
    } else {
        // The input fails only after the runs before it in the same process:
        // it is kept whole, with what the search saw.
        (input, found)
    };
    let saved = save(s, &input)?;
    outln!("{}", end.report());
    outln!(
        "  found after {runs} inputs, reduced to {} byte{}",
        input.len(),
        if input.len() == 1 { "" } else { "s" }
    );
    outln!("  input saved to {saved}");
    Ok(1)
}

/// The inputs run and the size of the corpus, from the shared file.
fn header(shared: &Path) -> (u64, u32) {
    let mut b = [0u8; HEADER];
    let ok = std::fs::File::open(shared)
        .and_then(|mut f| f.read_exact(&mut b))
        .is_ok();
    if !ok {
        return (0, 0);
    }
    (
        u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
    )
}

/// Removes pieces of the input, of half its size and then smaller ones down
/// to single bytes, keeping each removal after which it still fails the same
/// way.
fn reduce(
    s: &Search,
    mut input: Vec<u8>,
    file: &Path,
    mut end: End,
) -> std::io::Result<(Vec<u8>, End)> {
    let want = end.signature();
    let start = Instant::now();
    let mut runs = 0;
    let mut chunk = input.len() / 2;
    while chunk >= 1 {
        let mut at = 0;
        while at < input.len() {
            if runs >= REDUCE_RUNS || start.elapsed() > REDUCE_TIME {
                return Ok((input, end));
            }
            let mut candidate = input[..at].to_vec();
            candidate.extend_from_slice(&input[(at + chunk).min(input.len())..]);
            runs += 1;
            let e = run_input(s, &candidate, file)?;
            if e.signature() == want {
                input = candidate;
                end = e;
            } else {
                at += chunk;
            }
        }
        chunk /= 2;
    }
    Ok((input, end))
}

/// Saves the input as the next number of the test's folder: `001`, `002`...
fn save(s: &Search, input: &[u8]) -> std::io::Result<String> {
    let dir: PathBuf = s.root.join(s.inputs);
    std::fs::create_dir_all(&dir)?;
    let next = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    let name = format!("{next:03}");
    std::fs::write(dir.join(&name), input)?;
    Ok(format!("{}/{name}", s.inputs))
}

#[cfg(test)]
mod tests {
    use super::End;

    fn end(stderr: &str) -> End {
        End {
            code: Some(1),
            stderr: stderr.into(),
            hang: false,
        }
    }

    #[test]
    fn a_failure_is_known_by_its_kind_and_place() {
        assert_eq!(
            end("trap: bounds at p.grz:11\n").signature(),
            "trap: bounds at p.grz:11"
        );
        assert_ne!(
            end("trap: bounds at p.grz:11\n").signature(),
            end("trap: bounds at p.grz:12\n").signature()
        );
        assert_eq!(
            end("==1==ERROR: AddressSanitizer: heap-buffer-overflow on address 0x1\n").signature(),
            end("==2==ERROR: AddressSanitizer: heap-buffer-overflow on address 0x2\n").signature()
        );
        assert_eq!(
            End {
                code: None,
                stderr: String::new(),
                hang: true
            }
            .signature(),
            "hang"
        );
    }
}
