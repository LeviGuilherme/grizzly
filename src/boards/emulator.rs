//! A program in the emulator of its chip, or in the board at a serial port
//! (rules 20 and 21 of `specs/037-boards`). The serial port of the chip is the
//! standard input and output of the command. The end of a program is a number
//! in its memory (`grz_board_state`), which the control protocol of QEMU
//! reads.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::image::Elf;
use super::{for_the_board, tools};
use crate::emit::{is_small, KINDS, TRAPS};
use crate::target::{Described, Target};

/// How a program ended.
pub enum End {
    Code(i32),
    /// A trap that only has a number: the line it would write.
    Trap(String),
}

/// What the ROM of the ESP32-S3 writes ends at the line with this start.
const ROM_ENDS: &[u8] = b"entry 0x";

/// A chip that a package describes: the program of its `run` has the place of
/// an emulator, and says how the program ended.
fn by_the_package(d: &Described, elf: &Path, port: Option<&str>) -> Result<End, String> {
    if port.is_some() {
        return Err(format!(
            "`--port` is for a board that comes with `grizzly`: what runs a program for `{}` is of its package",
            d.name
        ));
    }
    let Some(run) = &d.run else {
        return Err(format!(
            "the package of the target `{}` has no `run`, which is what runs a program",
            d.name
        ));
    };
    // Windows runs a file by the end of its name.
    let beside = ["exe", "cmd", "bat"].map(|end| run.with_extension(end));
    let named = beside.iter().find(|p| cfg!(windows) && p.is_file());
    let run = named.unwrap_or(run);
    let status = Command::new(run)
        .arg(elf)
        .status()
        .map_err(|e| format!("could not run `{}`: {e}", run.display()))?;
    Ok(End::Code(status.code().unwrap_or(1)))
}

/// Runs the program at `elf` until it ends. `dir` is a folder for the files
/// of the way, and `port` the serial port of a board.
pub fn run(target: Target, elf: &Path, dir: &Path, port: Option<&str>) -> Result<End, String> {
    if let Target::Described(d) = target {
        return by_the_package(d, elf, port);
    }
    if let Some(port) = port {
        return on_the_board(target, elf, dir, port);
    }
    let cannot = |what: &str, e: std::io::Error| format!("cannot {what} the emulator: {e}");
    let emulator = tools::emulator(target)?;
    let bytes = std::fs::read(elf).map_err(|e| format!("cannot read `{}`: {e}", elf.display()))?;
    let program = Elf::read(&bytes).ok_or("the program cannot be read")?;
    let state = program.symbols.get("grz_board_state");
    let state = *state.ok_or("the program has no place for its end")?;
    // Its names have no comma, which QEMU takes as the end of a path.
    let file = match target {
        Target::Atmega328p => {
            std::fs::write(dir.join("board.elf"), &bytes).map_err(|e| cannot("prepare", e))?;
            "board.elf"
        }
        _ => {
            let mut image =
                std::fs::read(for_the_board(target, elf)).map_err(|e| cannot("prepare", e))?;
            image.resize(4 << 20, 0xFF);
            std::fs::write(dir.join("board.bin"), image).map_err(|e| cannot("prepare", e))?;
            "board.bin"
        }
    };
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| cannot("talk to", e))?;
    let at = listener.local_addr().map_err(|e| cannot("talk to", e))?;
    // The serial port goes through a connection too: on Windows the emulator
    // loses what is typed in its console before the program reads it.
    let serial = TcpListener::bind("127.0.0.1:0").map_err(|e| cannot("talk to", e))?;
    let serial_at = serial.local_addr().map_err(|e| cannot("talk to", e))?;
    let mut cmd = Command::new(&emulator);
    cmd.current_dir(dir)
        .args(["-nographic", "-monitor", "none", "-serial"])
        .arg(format!("tcp:127.0.0.1:{},nodelay=on", serial_at.port()))
        .arg("-qmp")
        .arg(format!("tcp:127.0.0.1:{}", at.port()));
    match target {
        Target::Atmega328p => cmd.args(["-M", "uno", "-bios", file]),
        _ => cmd
            .args(["-M", "esp32s3", "-drive"])
            .arg(format!("file={file},if=mtd,format=raw")),
    };
    // The suite: each instruction takes 64 ns of the chip, so that what a
    // case does in some milliseconds depends on nothing of this machine.
    if target == Target::Esp32s3 && std::env::var_os("GRIZZLY_BOARD_STEPS").is_some() {
        cmd.args(["-icount", "shift=6,sleep=off"]);
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run `{}`: {e}", emulator.display()))?;
    let said = child.stderr.take().map(|mut from| {
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = from.read_to_string(&mut text);
            text
        })
    });
    let mut shown = None;
    let end = connected(&mut child, &serial).and_then(|port| {
        let from = port.try_clone().map_err(|e| e.to_string())?;
        let to = port.try_clone().map_err(|e| e.to_string())?;
        let (ready, started) = mpsc::channel();
        shown = Some(std::thread::spawn(move || {
            show(from, target == Target::Esp32s3, ready)
        }));
        std::thread::spawn(move || {
            // What is typed waits for the program: the ROM would read it.
            if started.recv().is_ok() {
                send(to);
            }
        });
        let place = State {
            at: state,
            size: if is_small(target) { 'h' } else { 'w' },
            done: program.symbols.get("grz_board_done").copied(),
            then: program.symbols.get("grz_board_then").copied(),
        };
        let end = watch(&mut child, &listener, &place);
        // Everything it sent is taken before it is stopped: a connection that
        // closes with something typed and never read drops the rest.
        let mut quiet = 0;
        let _ = port.set_read_timeout(Some(Duration::from_millis(5)));
        while quiet < 4 {
            quiet = match port.peek(&mut [0]) {
                Ok(1) => 0,
                _ => quiet + 1,
            };
            std::thread::sleep(Duration::from_millis(5));
        }
        end
    });
    let _ = child.kill();
    let _ = child.wait();
    let _ = shown.map(|t| t.join());
    let said = said.and_then(|t| t.join().ok()).unwrap_or_default();
    let number = end.map_err(|e| {
        let said = said.trim_end();
        // What the system says of a program whose libraries it does not have.
        let missing = ["shared libraries", "Library not loaded"];
        let help = match missing.iter().any(|m| said.contains(m)) {
            true if cfg!(target_os = "macos") => {
                "\nthe emulator needs libraries of the system; run: brew install sdl2 pixman libgcrypt"
            }
            true => "\nthe emulator needs libraries of the system: libsdl2-2.0-0, libpixman-1-0, libslirp0 and libpulse0 on Debian and Ubuntu",
            false => "",
        };
        format!("`{}` stopped: {e}\n{said}{help}", emulator.display())
    })?;
    let (first, then) = number;
    Ok(match (ended(target, &program, first), then) {
        // A trap of `on_trap` itself.
        (End::Trap(text), Some(n)) => match ended(target, &program, n) {
            End::Trap(then) => End::Trap(format!("{text}\n{then}")),
            End::Code(_) => End::Trap(text),
        },
        (end, _) => end,
    })
}

/// Where the number of the end of a program is.
struct State {
    at: u32,
    size: char,
    /// Where a chip that writes a number in two steps says how many are
    /// whole, in one (BUG-104).
    done: Option<u32>,
    /// The same for the end after `on_trap`, which runs after a trap.
    then: Option<u32>,
}

/// How long `on_trap` runs before the emulator stops.
const AFTER: Duration = Duration::from_secs(1);

/// What the number that the program left says.
fn ended(target: Target, program: &Elf, number: u32) -> End {
    // The end of a case of the suite: no trap has this number.
    if number & 0xFF00 == 0x100 {
        return End::Code((number & 0xFF) as i32);
    }
    if !is_small(target) || number < 0x1000 {
        // The program wrote its trap, or ended with none.
        return End::Code(101);
    }
    let kind = KINDS.get((number as usize >> 12).wrapping_sub(1));
    let kind = kind.copied().unwrap_or("unknown");
    let places = String::from_utf8_lossy(program.section(TRAPS)).to_string();
    let place = (number as usize & 0xFFF).wrapping_sub(1);
    let place = places.lines().nth(place).unwrap_or("an unknown line");
    End::Trap(match kind {
        "assert" => format!("assert failed at {place}"),
        _ => format!("trap: {kind} at {place}"),
    })
}

/// Shows what the program sends. With `rom`, without what the ROM of the
/// ESP32-S3 says before it.
fn show(from: impl Read, rom: bool, ready: mpsc::Sender<()>) {
    use std::io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    while rom && !line.starts_with(ROM_ENDS) {
        line.clear();
        match from.read_until(b'\n', &mut line) {
            Ok(n) if n > 0 => {}
            _ => return,
        }
    }
    let _ = ready.send(());
    loop {
        let block = match from.fill_buf() {
            Ok(b) if !b.is_empty() => b,
            // The end sets a limit of time.
            Err(e) if matches!(e.kind(), WouldBlock | TimedOut | Interrupted) => continue,
            _ => return,
        };
        let mut out = std::io::stdout().lock();
        if let Err(e) = out.write_all(block).and_then(|()| out.flush()) {
            crate::out::leave(&e);
        }
        let n = block.len();
        from.consume(n);
    }
}

/// Sends what is typed, as it comes.
fn send(mut to: impl Write) {
    let mut block = [0; 256];
    let mut from = std::io::stdin();
    while let Ok(n) = from.read(&mut block) {
        if n == 0 || to.write_all(&block[..n]).and_then(|()| to.flush()).is_err() {
            break;
        }
    }
    // The port stays open: a program with nothing to read goes on.
    std::mem::forget(to);
}

/// An error when the emulator is not running.
fn gone(child: &mut Child) -> Result<(), String> {
    match child.try_wait() {
        Ok(Some(status)) => Err(format!("{status}")),
        _ => Ok(()),
    }
}

/// The connection that the emulator makes when it starts.
fn connected(child: &mut Child, listener: &TcpListener) -> Result<TcpStream, String> {
    let text = |e: std::io::Error| e.to_string();
    listener.set_nonblocking(true).map_err(text)?;
    let started = Instant::now();
    let stream = loop {
        if let Ok((s, _)) = listener.accept() {
            break s;
        }
        gone(child)?;
        if started.elapsed() > Duration::from_secs(60) {
            return Err("it did not start in 60 seconds".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    stream.set_nonblocking(false).map_err(text)?;
    let _ = stream.set_nodelay(true);
    Ok(stream)
}

/// Waits for the number of the end and, when `on_trap` runs, for its end: the
/// number that comes after, if one does.
fn watch(
    child: &mut Child,
    listener: &TcpListener,
    state: &State,
) -> Result<(u32, Option<u32>), String> {
    let text = |e: std::io::Error| e.to_string();
    let stream = connected(child, listener)?;
    let mut talk = Talk {
        from: BufReader::new(stream.try_clone().map_err(text)?),
        to: stream,
    };
    talk.line()?;
    talk.ask(r#"{"execute":"qmp_capabilities"}"#)?;
    // The number at `at`, when it is whole: the `n`th that the program writes.
    let mut number = |at: u32, n: u32| {
        let there = match state.done {
            Some(done) => talk.memory(child, done, 'b')? >= n,
            None => true,
        };
        match there {
            true => talk.memory(child, at, state.size),
            false => Ok(0),
        }
    };
    let pause = || std::thread::sleep(Duration::from_millis(10));
    let first = loop {
        match number(state.at, 1)? {
            0 => pause(),
            n => break n,
        }
    };
    // The end of a case of the suite is no trap.
    let Some(then) = state.then.filter(|_| first & 0xFF00 != 0x100) else {
        return Ok((first, None));
    };
    let since = Instant::now();
    while since.elapsed() < AFTER {
        match number(then, 2)? {
            0 => pause(),
            n => return Ok((first, Some(n))),
        }
    }
    Ok((first, None))
}

/// The control protocol of QEMU: a line of JSON for each question and each
/// answer.
struct Talk {
    from: BufReader<TcpStream>,
    to: TcpStream,
}

impl Talk {
    fn line(&mut self) -> Result<String, String> {
        let mut line = String::new();
        match self.from.read_line(&mut line) {
            Ok(n) if n > 0 => Ok(line),
            Ok(_) => Err("it closed the connection".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// What is at a place of the memory of the chip: a byte (`b`), two (`h`)
    /// or four (`w`).
    fn memory(&mut self, child: &mut Child, at: u32, size: char) -> Result<u32, String> {
        let question = format!(
            r#"{{"execute":"human-monitor-command","arguments":{{"command-line":"xp /1x{size} {at:#x}"}}}}"#
        );
        // `{"return": "3fc8c004: 0x00000000\r\n"}`
        let Ok(answer) = self.ask(&question) else {
            // The person closed it, or it failed.
            std::thread::sleep(Duration::from_millis(50));
            gone(child)?;
            return Err("it closed the connection".into());
        };
        let Some((_, n)) = answer.rsplit_once("0x") else {
            return Err(format!("it answered {}", answer.trim_end()));
        };
        let n: String = n.chars().take_while(char::is_ascii_hexdigit).collect();
        Ok(u32::from_str_radix(&n, 16).unwrap_or_default())
    }

    fn ask(&mut self, question: &str) -> Result<String, String> {
        let sent = self.to.write_all(format!("{question}\n").as_bytes());
        sent.map_err(|e| e.to_string())?;
        loop {
            // What it tells by itself is no answer.
            let line = self.line()?;
            if !line.contains(r#""event""#) {
                return Ok(line);
            }
        }
    }
}

/// Writes the program to the board and talks to it until the command is
/// stopped.
fn on_the_board(target: Target, elf: &Path, dir: &Path, port: &str) -> Result<End, String> {
    let writer = tools::writer(target)?;
    let file = for_the_board(target, elf);
    // In its own folder: `avrdude` takes a `:` as the end of a name.
    let name = format!("board.{}", super::suffix(target));
    std::fs::copy(&file, dir.join(&name))
        .map_err(|e| format!("cannot copy `{}`: {e}", file.display()))?;
    let mut cmd = Command::new(&writer);
    match target {
        Target::Atmega328p => cmd
            .args(["-p", "atmega328p", "-c", "arduino", "-b", "115200", "-D"])
            .args(["-P", port, "-U"])
            .arg(format!("flash:w:{name}:i")),
        _ => cmd
            .args(["--chip", "esp32s3", "--port", port, "write_flash", "0x0"])
            .arg(&name),
    };
    // What it says is no output of the program.
    let out = cmd
        .current_dir(dir)
        .output()
        .map_err(|e| format!("could not run `{}`: {e}", writer.display()))?;
    if !out.status.success() {
        return Err(format!(
            "`{}` could not write to the board at `{port}`\n{}{}",
            writer.display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let failed = |e: std::io::Error| format!("cannot open the serial port `{port}`: {e}");
    let path = match cfg!(windows) {
        true => format!(r"\\.\{port}"),
        false => port.to_string(),
    };
    if cfg!(windows) {
        let set = format!("{port}:");
        let how = ["BAUD=115200", "PARITY=n", "DATA=8", "STOP=1"];
        let _ = Command::new("mode").arg(set).args(how).output();
    }
    let open = || {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
    };
    let from = open().map_err(failed)?;
    if cfg!(unix) {
        // The speed of the port that is open, which is its standard input.
        let same = from.try_clone().map_err(failed)?;
        let how = ["115200", "raw", "-echo", "cs8", "-cstopb", "-parenb"];
        let _ = Command::new("stty").args(how).stdin(same).output();
    }
    let to = from.try_clone().map_err(failed)?;
    std::thread::spawn(move || send(to));
    let (ready, _started) = mpsc::channel();
    // The board began when it was written, so what the ROM says may be gone.
    show(from, false, ready);
    Err(format!("the serial port `{port}` closed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An emulator that answers with these, one for each question, and the
    /// last one from there on.
    fn watched(answers: &'static [u32], then: Option<u32>) -> (u32, Option<u32>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut to = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        std::thread::spawn(move || {
            let mut asked = BufReader::new(to.try_clone().unwrap()).lines();
            let _ = to.write_all(b"{\"QMP\": {}}\n");
            asked.next();
            let _ = to.write_all(b"{\"return\": {}}\n");
            let mut left = answers.iter().copied();
            let mut last = 0;
            while let Some(Ok(_)) = asked.next() {
                last = left.next().unwrap_or(last);
                let _ = writeln!(to, "{{\"return\": \"00800100: {last:#x}\\r\\n\"}}");
            }
        });
        let this = std::env::current_exe().unwrap();
        let mut child = Command::new(this)
            .arg("--list")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let state = State {
            at: 0x800100,
            size: 'h',
            done: Some(0x800102),
            then,
        };
        let end = watch(&mut child, &listener, &state).unwrap();
        let _ = child.wait();
        end
    }

    #[test]
    fn half_of_a_number_is_no_end() {
        // The byte that says how many are whole, and then the number. One
        // that is not whole is not read, however long the chip stops there.
        assert_eq!(watched(&[0, 0, 0, 1, 0x101c], None), (0x101c, None));
        let both = &[0, 1, 0x101c, 1, 1, 2, 0x2003];
        assert_eq!(watched(both, Some(0x800104)), (0x101c, Some(0x2003)));
    }
}
