//! The calls of Clang that read a header.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use super::types::Widths;
use crate::json::Json;
use crate::target::Target;

/// The Clang that comes with Grizzly, and the options of the target.
pub type Compiler = fn(Target) -> Result<(PathBuf, Vec<String>), String>;

static COMPILER: OnceLock<Compiler> = OnceLock::new();

/// Says who finds the compiler: the phase that knows the toolchain.
pub fn set_compiler(find: Compiler) {
    let _ = COMPILER.set(find);
}

/// What reads the headers of a package.
pub struct Clang {
    program: PathBuf,
    args: Vec<String>,
}

impl Clang {
    /// With the folders and the options of the package.
    pub fn new(target: Target, include: &[PathBuf], flags: &[String]) -> Result<Clang, String> {
        let find = COMPILER.get().ok_or("there is no Clang to read a header")?;
        let (program, mut args) = find(target)?;
        args.extend(flags.iter().cloned());
        for dir in include {
            args.push(format!("-I{}", dir.display()));
        }
        args.extend(["-std=gnu11", "-w", "-fsyntax-only"].map(String::from));
        Ok(Clang { program, args })
    }

    /// All that says how a header is read.
    pub fn how(&self) -> String {
        format!("{} {}", self.program.display(), self.args.join(" "))
    }

    /// The tree of a file of C. With `only`, of the declarations whose name
    /// has it. The files that it read, and what Clang said.
    pub fn tree(&self, file: &Path, only: Option<&str>) -> Result<Tree, String> {
        let files = file.with_extension("d");
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args).args(["-Xclang", "-ast-dump=json"]);
        match only {
            Some(name) => {
                cmd.args(["-ferror-limit=0", "-Xclang"]);
                cmd.arg(format!("-ast-dump-filter={name}"));
            }
            None => {
                for x in ["-sys-header-deps", "-MT", "x", "-dependency-file"] {
                    cmd.args(["-Xclang", x]);
                }
                cmd.arg("-Xclang").arg(&files);
            }
        }
        let run = cmd.args(["-x", "c"]).arg(file).output();
        let run = run.map_err(|e| format!("could not run `{}`: {e}", self.program.display()))?;
        let said = String::from_utf8_lossy(&run.stderr).to_string();
        let text = String::from_utf8_lossy(&run.stdout);
        let read = std::fs::read_to_string(&files).unwrap_or_default();
        Ok(Tree {
            ok: run.status.success(),
            text: text.into_owned(),
            files: files_of(&read),
            said,
        })
    }
}

/// What a call of Clang gave.
pub struct Tree {
    pub ok: bool,
    pub text: String,
    pub files: Vec<PathBuf>,
    pub said: String,
}

impl Tree {
    pub fn json(&self) -> Result<Json, String> {
        Json::parse(&self.text)
    }

    /// The first error, with its place: `a.h:3:5: error: ...`.
    pub fn error(&self) -> Option<&str> {
        self.said.lines().find(|l| l.contains("error: "))
    }
}

/// The files of the rule for `make` that Clang writes: `x: a.h b\ c.h \`.
pub fn files_of(rule: &str) -> Vec<PathBuf> {
    let Some((_, list)) = rule.split_once(": ") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut name = String::new();
    let mut chars = list.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if matches!(chars.peek(), Some(' ' | '#')) => name.extend(chars.next()),
            '\\' if matches!(chars.peek(), Some('\n' | '\r')) => {}
            '$' if chars.peek() == Some(&'$') => name.extend(chars.next()),
            c if c.is_whitespace() => {
                if !name.is_empty() {
                    out.push(PathBuf::from(std::mem::take(&mut name)));
                }
            }
            c => name.push(c),
        }
    }
    if !name.is_empty() {
        out.push(PathBuf::from(name));
    }
    out
}

impl Widths {
    pub fn of(target: Target) -> Widths {
        let address = target.usize_bits() as u8;
        Widths {
            int: if address == 16 { 16 } else { 32 },
            // A `long` of 32 bits beside an address of 64 is only of Windows,
            // and not of a chip that it compiles for.
            long: match address {
                64 if !(cfg!(windows) && target == Target::Host) => 64,
                _ => 32,
            },
            address,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_with_spaces() {
        let rule = "x: /a/b\\ c.h \\\n  C:\\inc\\d.h \\\n";
        let want = ["/a/b c.h", "C:\\inc\\d.h"].map(PathBuf::from);
        assert_eq!(files_of(rule), want);
    }
}
