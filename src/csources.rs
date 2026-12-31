//! The C of the packages (Chapter 30): the files of `c_sources`, each with
//! the options of its package, and the ones that include the headers it
//! imports. Each is compiled again only when it, a file it includes or the
//! options change.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::cache;
use crate::deps::Graph;
use crate::emit::Outward;
use crate::sha256;
use crate::sigs::Sigs;

/// The C of a program.
#[derive(Default)]
pub struct CSources {
    units: Vec<Unit>,
    /// The options for the libraries that it is linked with.
    pub libraries: Vec<String>,
    /// Each name of C that the program uses: in the object file, in C, and
    /// the header that declares it.
    asked: Vec<(String, String, String)>,
    /// The name of each one in the C of the program, and in the object file.
    names: Vec<(String, String)>,
    /// The headers read to compile the program.
    read: Vec<PathBuf>,
    /// Where the objects of a package stay from a build to the next.
    kept: Option<PathBuf>,
}

struct Unit {
    /// The file, or its text for one that the compiler writes.
    source: Result<PathBuf, String>,
    object: String,
    flags: Vec<String>,
    /// For the person.
    shown: String,
}

impl CSources {
    pub fn of(graph: &Graph, sigs: &Sigs, outward: Outward) -> CSources {
        let root = graph.root();
        let mut out = CSources {
            kept: root
                .project
                .as_ref()
                .map(|_| root.root.join("build").join("cache")),
            ..CSources::default()
        };
        for (k, p) in graph.packages.iter().enumerate() {
            let Some(project) = &p.project else { continue };
            for s in &project.c.sources {
                let word = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
                let name: String = s.chars().map(word).collect();
                out.units.push(Unit {
                    source: Ok(p.root.join(s)),
                    object: format!("c{k}_{name}.o"),
                    flags: flags_of(graph, k),
                    shown: p.root.join(s).display().to_string(),
                });
            }
            for l in &project.c.libraries {
                let l = format!("-l{l}");
                if !out.libraries.contains(&l) {
                    out.libraries.push(l);
                }
            }
        }
        for s in outward.shims {
            let shown = s.text.lines().next().unwrap_or_default();
            out.units.push(Unit {
                object: format!("{}.o", s.name.trim_end_matches(".c")),
                flags: flags_of(graph, s.package),
                shown: shown.trim_start_matches("#include ").to_string(),
                source: Err(s.text),
            });
        }
        for a in outward.asked {
            let header = sigs.modules[a.module].key.clone();
            out.names.push((a.own, a.symbol.clone()));
            out.asked.push((a.symbol, a.name, header));
        }
        let sides = sigs.modules.iter().filter_map(|m| m.side.as_ref());
        out.read = sides.flat_map(|s| s.files.iter().cloned()).collect();
        out
    }

    /// The objects of the C, made again where something changed. `base` is
    /// the compiler and the options that every file takes, and `scratch` is
    /// for a program with no package.
    pub fn objects(&self, base: &[String], scratch: &Path) -> Result<(Vec<PathBuf>, bool), String> {
        if self.units.is_empty() {
            return Ok((Vec::new(), true));
        }
        let place = self.place(base, scratch);
        std::fs::create_dir_all(&place)
            .map_err(|e| format!("cannot create `{}`: {e}", place.display()))?;
        let next = AtomicUsize::new(0);
        let made = AtomicUsize::new(0);
        let wrong = Mutex::new(Vec::new());
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|scope| {
            for _ in 0..threads.min(self.units.len()) {
                scope.spawn(|| {
                    while let Some(u) = self.units.get(next.fetch_add(1, Ordering::Relaxed)) {
                        match u.compile(base, &place) {
                            Ok(fresh) => {
                                made.fetch_add(usize::from(!fresh), Ordering::Relaxed);
                            }
                            Err(e) => wrong.lock().unwrap_or_else(|e| e.into_inner()).push(e),
                        }
                    }
                });
            }
        });
        let wrong = wrong.into_inner().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = wrong.into_iter().next() {
            return Err(e);
        }
        let objects = self.units.iter().map(|u| place.join(&u.object)).collect();
        Ok((objects, made.into_inner() == 0))
    }

    /// The name in the C of the program of each function of C, and in the
    /// object file.
    pub fn names(&self) -> impl Iterator<Item = (&str, &str)> {
        self.names.iter().map(|(a, b)| (a.as_str(), b.as_str()))
    }

    /// What each file has after the preprocessor.
    pub fn texts(&self, base: &[String], scratch: &Path) -> Result<Vec<String>, String> {
        let place = self.place(base, scratch);
        let text = |u: &Unit| {
            let mut cmd = u.command(base, &u.at(&place));
            let out = cmd.args(["-E", "-P"]).output();
            let out = out.map_err(|e| format!("could not run the C compiler: {e}"))?;
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        };
        self.units.iter().map(text).collect()
    }

    fn place(&self, base: &[String], scratch: &Path) -> PathBuf {
        match &self.kept {
            Some(dir) => {
                let how = sha256::hex(base.join("\0").as_bytes());
                dir.join(format!("c-{}", &how[..12]))
            }
            None => scratch.join("outside"),
        }
    }

    /// Every file that the C and the headers came from, for the next build to
    /// know whether one changed.
    pub fn files(&self, base: &[String], scratch: &Path) -> Vec<PathBuf> {
        let place = self.place(base, scratch);
        let mut out = self.read.clone();
        for u in &self.units {
            out.extend(u.source.iter().cloned());
            let rule = place.join(&u.object).with_extension("d");
            let rule = std::fs::read_to_string(rule).unwrap_or_default();
            out.extend(crate::cheader::files_of(&rule));
        }
        out.sort();
        out.dedup();
        out.retain(|f| !f.starts_with(&place));
        out
    }

    /// The message for a name of C that no file has, from what the linker
    /// said (rule 15 of `specs/040-c-both-ways`).
    pub fn missing(&self, said: &str) -> Option<String> {
        let lines = said.lines().filter(|l| {
            ["undefined", "unresolved", "Undefined", "referenced from"]
                .iter()
                .any(|w| l.contains(w))
        });
        let words: Vec<&str> = lines
            .flat_map(|l| l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
            .collect();
        // The linker of macOS writes the names with one `_` more.
        let said = |s: &str| {
            words
                .iter()
                .any(|w| *w == s || w.strip_prefix('_') == Some(s))
        };
        let mut gone: Vec<_> = self.asked.iter().filter(|(s, ..)| said(s)).collect();
        let header = &gone.first()?.2;
        gone.retain(|(_, _, h)| h == header);
        let names: Vec<String> = gone.iter().map(|(_, n, _)| format!("`{n}`")).collect();
        let what = match names.len() {
            1 => "function or variable",
            _ => "functions or variables",
        };
        Some(format!(
            "no file has the C {what} {}, which the header `{header}` declares\n  \
             help: name the C file in `c_sources`, or the library in `libraries`, in the `[build]` section of grizzly.toml",
            names.join(", ")
        ))
    }
}

/// The options of the C of a package, after the ones of every build.
fn flags_of(graph: &Graph, package: usize) -> Vec<String> {
    let mut out = vec!["-std=gnu11".to_string()];
    let p = &graph.packages[package];
    let Some(project) = &p.project else {
        return out;
    };
    out.extend(project.c.flags.iter().cloned());
    for dir in &project.c.include {
        out.push(format!("-I{}", p.root.join(dir).display()));
    }
    out
}

impl Unit {
    /// The file with the text.
    fn at(&self, place: &Path) -> PathBuf {
        match &self.source {
            Ok(file) => file.clone(),
            Err(_) => place.join(&self.object).with_extension("c"),
        }
    }

    fn command(&self, base: &[String], source: &Path) -> Command {
        let mut cmd = Command::new(&base[0]);
        cmd.args(&base[1..]).args(&self.flags).arg("-w").arg(source);
        cmd
    }

    /// `true` when the object of the last time is still good.
    fn compile(&self, base: &[String], place: &Path) -> Result<bool, String> {
        let object = place.join(&self.object);
        let (rule, key) = (object.with_extension("d"), object.with_extension("key"));
        let source = self.at(place);
        if let Err(text) = &self.source {
            if std::fs::read_to_string(&source).ok().as_deref() != Some(text) {
                cache::write(&source, text)?;
            }
        }
        let how = format!(
            "{}\0{}\0{}\0{}",
            env!("CARGO_PKG_VERSION"),
            base.join("\0"),
            self.flags.join("\0"),
            source.display()
        );
        if object.is_file() && std::fs::read_to_string(&key).is_ok_and(|k| k == print(&how, &rule))
        {
            return Ok(true);
        }
        let run = self
            .command(base, &source)
            .args(["-c", "-MD", "-MF"])
            .arg(&rule)
            .arg("-o")
            .arg(&object)
            .output()
            .map_err(|e| format!("could not run the C compiler `{}`: {e}", base[0]))?;
        if !run.status.success() {
            let _ = std::fs::remove_file(&key);
            return Err(format!(
                "the C compiler refuses `{}`\n{}{}",
                self.shown,
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            ));
        }
        cache::write(&key, &print(&how, &rule))?;
        Ok(false)
    }
}

/// What an object was made from: the options, and every file read, as the
/// rule for `make` lists them.
fn print(how: &str, rule: &Path) -> String {
    let mut h = sha256::Sha256::default();
    h.update(how.as_bytes());
    let rule = std::fs::read_to_string(rule).unwrap_or_default();
    for f in crate::cheader::files_of(&rule) {
        h.update(f.display().to_string().as_bytes());
        h.update(&std::fs::read(&f).unwrap_or_default());
    }
    sha256::to_hex(&h.finish())
}
