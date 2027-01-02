//! Git dependencies through the `git` installed on the machine
//! (`specs/019-packages/research.md` R3): a bare copy of each repository in
//! the user's cache, the tags that are versions, and a commit's files taken
//! out into a folder of the cache. `git` is always called with a list of
//! arguments, never through a shell, and never asks for a password.

use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::project::Version;
use crate::sha256::{self, Sha256};

/// Why a Git operation did not happen.
#[derive(Debug)]
pub enum GitError {
    /// No `git` on the `PATH`.
    Missing,
    /// `git` ran and failed: its first line of error.
    Failed(String),
}

/// The cache of Git dependencies: `$GRIZZLY_HOME/cache`, otherwise
/// `~/.grizzly/cache`, or `%LOCALAPPDATA%\grizzly\cache` on Windows.
pub fn cache_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("GRIZZLY_HOME").filter(|h| !h.is_empty()) {
        return PathBuf::from(home).join("cache");
    }
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("grizzly").join("cache");
        }
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    home.join(".grizzly").join("cache")
}

/// The bare copy of the repository at `url`.
pub fn repo_dir(cache: &Path, url: &str) -> PathBuf {
    cache.join("git").join(&sha256::hex(url.as_bytes())[..16])
}

fn git(git_dir: Option<&Path>) -> Command {
    let mut cmd = Command::new("git");
    if let Some(d) = git_dir {
        cmd.arg("--git-dir").arg(d);
    }
    // The same bytes on every system, and no question on the terminal.
    cmd.args(["-c", "core.autocrlf=false", "-c", "core.eol=lf"]);
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

fn run(mut cmd: Command) -> Result<String, GitError> {
    let out = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            GitError::Missing
        } else {
            GitError::Failed(e.to_string())
        }
    })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("git failed")
            .trim()
            .to_string();
        return Err(GitError::Failed(line));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Brings the branches and tags of `url` into the bare copy `dir`, made
/// when missing. `url` may be the repository's or a mirror's.
pub fn fetch(dir: &Path, url: &str) -> Result<(), GitError> {
    if !dir.join("HEAD").is_file() {
        std::fs::create_dir_all(dir).map_err(|e| GitError::Failed(e.to_string()))?;
        let mut init = git(None);
        init.args(["init", "--bare", "--quiet"]).arg(dir);
        run(init)?;
    }
    let mut cmd = git(Some(dir));
    cmd.args(["fetch", "--quiet", "--force", "--tags", "--", url])
        .arg("+refs/heads/*:refs/heads/*");
    run(cmd).map(|_| ())
}

/// The tags of the copy that are versions, `vX.Y.Z`, with their commits.
pub fn versions(dir: &Path) -> Result<Vec<(Version, String)>, GitError> {
    let mut cmd = git(Some(dir));
    cmd.args([
        "for-each-ref",
        "--format=%(refname:strip=2)%09%(objectname)%09%(*objectname)",
        "refs/tags",
    ]);
    let out = run(cmd)?;
    let mut found = Vec::new();
    for line in out.lines() {
        let mut parts = line.split('\t');
        let (Some(tag), Some(obj), peeled) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let Some(v) = tag.strip_prefix('v').and_then(Version::parse) else {
            continue;
        };
        let commit = peeled.filter(|p| !p.is_empty()).unwrap_or(obj);
        found.push((v, commit.to_string()));
    }
    found.sort();
    Ok(found)
}

/// Whether the copy has the commit.
pub fn has_commit(dir: &Path, commit: &str) -> bool {
    if !dir.join("HEAD").is_file() {
        return false;
    }
    let mut cmd = git(Some(dir));
    cmd.args(["cat-file", "-e"])
        .arg(format!("{commit}^{{commit}}"));
    run(cmd).is_ok()
}

/// Takes the files of `commit` out into `dest`, which must not exist yet:
/// they go to a folder beside it first, so a build never sees half of them.
pub fn extract(dir: &Path, commit: &str, dest: &Path) -> Result<(), GitError> {
    let fail = |e: std::io::Error| GitError::Failed(e.to_string());
    let parent = dest.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(fail)?;
    let tmp = parent.join(format!(
        ".tmp-{}-{}",
        std::process::id(),
        dest.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(fail)?;
    let index = parent.join(format!(".index-{}", std::process::id()));
    let mut cmd = git(Some(dir));
    cmd.arg("--work-tree")
        .arg(&tmp)
        .env("GIT_INDEX_FILE", &index)
        .args(["checkout", "--force", commit, "--", "."]);
    let r = run(cmd);
    let _ = std::fs::remove_file(&index);
    if let Err(e) = r {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    if std::fs::rename(&tmp, dest).is_err() {
        // Another build took the same commit out first.
        let _ = std::fs::remove_dir_all(&tmp);
        if !dest.is_dir() {
            return Err(GitError::Failed(format!(
                "cannot write `{}`",
                dest.display()
            )));
        }
    }
    Ok(())
}

/// What a package's folder has at a path.
enum Entry {
    File(PathBuf),
    /// A link, by its target written with `/`.
    Link(PathBuf, String),
}

/// Why a package's folder has no hash.
#[derive(Debug)]
pub enum TreeError {
    /// A link, by its path from the root, whose target is not in the package.
    LinkOut(String),
    /// A file that cannot be read.
    Failed(std::io::Error),
}

impl From<std::io::Error> for TreeError {
    fn from(e: std::io::Error) -> TreeError {
        TreeError::Failed(e)
    }
}

/// Everything in a package's folder, by its path from the root with `/`, in
/// byte order. Nothing is left out: what the compiler can read and the hash
/// does not cover could change with the lock still valid. A link that leaves
/// the package is refused, because no hash covers its target.
fn files(root: &Path) -> Result<Vec<(String, Entry)>, TreeError> {
    let whole = root.canonicalize()?;
    let mut out = Vec::new();
    let mut stack = vec![(String::new(), root.to_path_buf())];
    while let Some((rel, dir)) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            let r = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            let kind = entry.file_type()?;
            if kind.is_dir() {
                stack.push((r, path));
            } else if kind.is_symlink() {
                let target = std::fs::read_link(&path)?.to_string_lossy().to_string();
                let target = if cfg!(windows) {
                    target.replace('\\', "/")
                } else {
                    target
                };
                let inside = match path.canonicalize() {
                    Ok(to) => to.starts_with(&whole),
                    Err(_) => stays_inside(&rel, &target),
                };
                if !inside {
                    return Err(TreeError::LinkOut(r));
                }
                out.push((r, Entry::Link(path, target)));
            } else {
                out.push((r, Entry::File(path)));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Whether the target of a link in the folder `rel` of a package, which leads
/// to nothing now, is a path of the package.
fn stays_inside(rel: &str, target: &str) -> bool {
    let mut depth = rel.split('/').filter(|p| !p.is_empty()).count();
    for c in Path::new(target).components() {
        match c {
            Component::CurDir => {}
            Component::Normal(_) => depth += 1,
            Component::ParentDir if depth > 0 => depth -= 1,
            _ => return false,
        }
    }
    true
}

/// The content hash of a package's folder, `sha256:<hex>`: each file as its
/// path, a zero byte, its length, a zero byte and its bytes. A link is a file
/// whose bytes are its target, which is what Git writes where the system has
/// no links, so the hash is the same on every system.
pub fn hash_tree(root: &Path) -> Result<String, TreeError> {
    let mut h = Sha256::default();
    for (rel, entry) in files(root)? {
        let data = match entry {
            Entry::File(path) => std::fs::read(&path)?,
            Entry::Link(_, target) => target.into_bytes(),
        };
        h.update(rel.as_bytes());
        h.update(&[0]);
        h.update(data.len().to_string().as_bytes());
        h.update(&[0]);
        h.update(&data);
    }
    Ok(format!("sha256:{}", sha256::to_hex(&h.finish())))
}

/// Copies what a hash covers from `from` into `to`, made fresh.
pub fn copy_tree(from: &Path, to: &Path) -> Result<(), TreeError> {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to)?;
    for (rel, entry) in files(from)? {
        let dest = to.join(&rel);
        if let Some(d) = dest.parent() {
            std::fs::create_dir_all(d)?;
        }
        match entry {
            Entry::File(path) => {
                std::fs::copy(&path, &dest)?;
            }
            Entry::Link(path, target) => link(&path, &target, &dest)?,
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(_: &Path, target: &str, dest: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, dest)
}

/// The link again, or the file Git writes in its place when the system
/// refuses links to who is not an administrator.
#[cfg(windows)]
fn link(from: &Path, target: &str, dest: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    let native = target.replace('/', "\\");
    let made = if from.is_dir() {
        symlink_dir(native, dest)
    } else {
        symlink_file(native, dest)
    };
    made.or_else(|_| std::fs::write(dest, target))
}

/// Whether a text is the whole name of a commit, in SHA-1 or in SHA-256.
pub fn is_commit(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
