//! What was read of the headers of a package, kept in its build cache: with
//! the same files, options and names there is nothing to ask of Clang
//! (SC-003 of `specs/040-c-both-ways`).

use std::path::{Path, PathBuf};

use super::{Crossing, Import, Modules, Passed, Side};

/// Changes with what is written of a header.
const FORMAT: u32 = 5;

/// One entry after another, each with its length before it.
#[derive(Default)]
struct Out(String);

impl Out {
    fn put(&mut self, s: &str) {
        self.0 += &s.len().to_string();
        self.0.push(':');
        self.0 += s;
    }

    fn count(&mut self, n: usize) {
        self.put(&n.to_string());
    }

    fn side(&mut self, side: &Side) {
        self.put(&side.include);
        self.count(side.files.len());
        for f in &side.files {
            self.put(&f.to_string_lossy());
        }
        self.count(side.fns.len());
        for (name, c) in &side.fns {
            self.put(name);
            self.put(&c.name);
            self.put(&c.symbol);
            self.put(flag(c.inside));
            self.put(flag(c.more));
            self.passed(&c.ret);
            self.count(c.params.len());
            for p in &c.params {
                self.passed(p);
            }
        }
        for map in [&side.vars, &side.refused, &side.spelled] {
            self.count(map.len());
            for (k, v) in map {
                self.put(k);
                self.put(v);
            }
        }
        self.count(side.texts.len());
        for (k, all) in &side.texts {
            self.put(k);
            self.count(all.len());
            for n in all {
                self.count(*n);
            }
        }
        self.count(side.blind.len());
        for b in &side.blind {
            self.put(b);
        }
        self.count(side.calls.len());
        for (k, more) in &side.calls {
            self.put(k);
            self.put(flag(*more));
        }
        self.count(side.sizes.len());
        for (k, (size, align, header, how)) in &side.sizes {
            self.put(k);
            self.put(&size.to_string());
            self.put(&align.to_string());
            self.count(*header);
            self.put(how);
        }
    }

    fn passed(&mut self, p: &Passed) {
        let (kind, text) = match p {
            Passed::Nothing => ("n", ""),
            Passed::Address => ("a", ""),
            Passed::Number(t) => ("i", t.as_str()),
            Passed::Struct(t) => ("s", t.as_str()),
        };
        self.put(kind);
        self.put(text);
    }
}

fn flag(on: bool) -> &'static str {
    if on {
        "1"
    } else {
        "0"
    }
}

struct In<'a>(&'a str);

impl In<'_> {
    fn take(&mut self) -> Option<String> {
        let (n, rest) = self.0.split_once(':')?;
        let n: usize = n.parse().ok()?;
        let out = rest.get(..n)?.to_string();
        self.0 = &rest[n..];
        Some(out)
    }

    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        self.take()?.parse().ok()
    }

    fn flag(&mut self) -> Option<bool> {
        Some(self.take()? == "1")
    }

    /// As many of something as the entry before says.
    fn many<T, C: FromIterator<T>>(
        &mut self,
        mut one: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<C> {
        let n: usize = self.number()?;
        (0..n).map(|_| one(self)).collect()
    }

    fn side(&mut self) -> Option<Side> {
        Some(Side {
            include: self.take()?,
            files: self.many(|r| r.take().map(PathBuf::from))?,
            fns: self.many(|r| {
                let own = r.take()?;
                let made = Crossing {
                    name: r.take()?,
                    symbol: r.take()?,
                    inside: r.flag()?,
                    more: r.flag()?,
                    ret: r.passed()?,
                    params: r.many(Self::passed)?,
                };
                Some((own, made))
            })?,
            vars: self.many(|r| Some((r.take()?, r.take()?)))?,
            refused: self.many(|r| Some((r.take()?, r.take()?)))?,
            spelled: self.many(|r| Some((r.take()?, r.take()?)))?,
            texts: self.many(|r| Some((r.take()?, r.many(Self::number)?)))?,
            blind: self.many(Self::take)?,
            calls: self.many(|r| Some((r.take()?, r.flag()?)))?,
            sizes: self.many(|r| {
                let own = r.take()?;
                Some((own, (r.number()?, r.number()?, r.number()?, r.take()?)))
            })?,
        })
    }

    fn passed(&mut self) -> Option<Passed> {
        let (kind, text) = (self.take()?, self.take()?);
        Some(match kind.as_str() {
            "n" => Passed::Nothing,
            "a" => Passed::Address,
            "i" => Passed::Number(text),
            "s" => Passed::Struct(text),
            _ => return None,
        })
    }
}

/// The question that a kept answer is of.
pub fn key(imports: &[Import], how: &str, every: bool) -> String {
    let mut out = Out::default();
    out.count(FORMAT as usize);
    out.put(env!("CARGO_PKG_VERSION"));
    out.put(how);
    out.put(flag(every));
    for i in imports {
        out.put(&i.include);
        out.count(i.names.len());
        for n in &i.names {
            out.put(n);
        }
        out.put(&i.bind.text);
    }
    out.0
}

/// The size and the time of a file, which say whether it changed.
fn state(file: &Path) -> String {
    let Ok(m) = std::fs::metadata(file) else {
        return "gone".into();
    };
    let time = m.modified().ok();
    let time = time.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    format!("{} {}", m.len(), time.map_or(0, |t| t.as_nanos()))
}

/// What is kept in `file`, when it answers `key` and no header changed.
pub fn load(file: &Path, key: &str) -> Option<Modules> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut r = In(&text);
    if r.take()? != key {
        return None;
    }
    let same: Vec<bool> = r.many(|r| Some(state(Path::new(&r.take()?)) == r.take()?))?;
    if same.contains(&false) {
        return None;
    }
    Some(Modules {
        types: (r.take()?, r.side()?),
        headers: r.many(|r| Some((r.take()?, r.side()?)))?,
        wrong: Vec::new(),
    })
}

/// Keeps `made`. Without a place to write, the next reading asks again.
pub fn save(file: &Path, key: &str, made: &Modules) {
    let mut out = Out::default();
    out.put(key);
    out.count(made.types.1.files.len());
    for f in &made.types.1.files {
        out.put(&f.to_string_lossy());
        out.put(&state(f));
    }
    out.put(&made.types.0);
    out.side(&made.types.1);
    out.count(made.headers.len());
    for (text, side) in &made.headers {
        out.put(text);
        out.side(side);
    }
    let Some(dir) = file.parent() else { return };
    let beside = file.with_extension(std::process::id().to_string());
    let done = std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&beside, out.0))
        .and_then(|()| std::fs::rename(&beside, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_comes_back() {
        let dir = std::env::temp_dir().join(format!("grizzly-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let header = dir.join("a.h");
        std::fs::write(&header, "int f(int);").unwrap();
        let int = Passed::Number("int".into());
        let mut side = Side {
            include: "\"a.h\"".into(),
            ..Side::default()
        };
        let f = Crossing {
            name: "f".into(),
            symbol: "_f".into(),
            inside: true,
            ret: Passed::Nothing,
            params: vec![int, Passed::Address, Passed::Struct("struct s".into())],
            more: true,
        };
        side.fns.insert("f".into(), f);
        side.refused
            .insert("g".into(), "a `long double`: no".into());
        let size = (8, 4, 0, "struct s".to_string());
        side.sizes.insert("s".into(), size.clone());
        let types = Side {
            files: vec![header.clone()],
            ..Side::default()
        };
        let made = Modules {
            types: ("struct S {}\n".into(), types),
            headers: vec![("pub void f();\né".into(), side)],
            wrong: Vec::new(),
        };
        let file = dir.join("kept");
        save(&file, "k", &made);
        assert!(load(&file, "other").is_none());
        let got = load(&file, "k").expect("kept");
        assert_eq!(got.types.0, made.types.0);
        assert_eq!(got.headers[0].0, made.headers[0].0);
        let s = &got.headers[0].1;
        assert_eq!((s.fns["f"].params.len(), s.fns["f"].more), (3, true));
        assert_eq!(s.fns["f"].params[2], Passed::Struct("struct s".into()));
        assert_eq!(s.refused["g"], "a `long double`: no");
        assert_eq!(s.sizes["s"], size);
        std::fs::write(&header, "int f(long, int);").unwrap();
        assert!(load(&file, "k").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
