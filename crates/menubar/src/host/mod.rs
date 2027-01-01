//! The shell the bar is hosted by, on stdin and stdout. It knows the screen
//! and the windows, and does to them what is chosen in a menu.
mod wire;

use std::io::{BufRead, BufReader, Read, Write};

use async_channel::{Receiver, Sender};

use crate::log;
pub use wire::{Facts, FromShell, ToShell, WindowAct, VERSION};

/// How large the monitor is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub width: f32,
    pub height: f32,
}

/// What the bar hears of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Screen(Screen),
    /// The window with the focus: 0 is none.
    Window(u32, Option<Facts>),
    /// The overview is up, or no longer.
    Overview(bool),
    /// Red, green and blue of the wallpaper behind the bar, on the whole.
    Backdrop([u8; 3]),
    /// The shell is gone, and the bar should be.
    End,
}

#[allow(clippy::cast_precision_loss)]
fn screen(width: u32, height: u32) -> Screen {
    Screen { width: width as f32, height: height as f32 }
}

/// Whom to ask, and what is said. The first thing said is the screen, which
/// this waits for. An error is why there is no host.
pub fn start(input: impl Read + Send + 'static, mut output: impl Write + Send + 'static) -> Result<(Sender<ToShell>, Receiver<Said>, Screen), String> {
    let mut lines = BufReader::new(input).lines().map_while(Result::ok);
    write(&mut output, &ToShell::Hello { version: VERSION }).map_err(|e| format!("cannot write to the shell: {e}"))?;
    match lines.next().map(|l| serde_json::from_str(&l)) {
        Some(Ok(FromShell::Hello { version: VERSION })) => {}
        Some(other) => return Err(format!("the shell does not speak version {VERSION}: {other:?}")),
        None => return Err("the shell said nothing".into()),
    }
    let (ask, asked) = async_channel::unbounded();
    let (tell, told) = async_channel::unbounded();
    std::thread::spawn(move || {
        while let Ok(message) = asked.recv_blocking() {
            if let Err(e) = write(&mut output, &message) {
                // The reader hears of the end as well.
                return log::line(format_args!("cannot write to the shell: {e}"));
            }
        }
    });
    let pong = ask.clone();
    // Answers pings from the start, whatever the bar is doing.
    std::thread::spawn(move || {
        for line in lines {
            let said = match serde_json::from_str(&line) {
                Ok(FromShell::Ping { id }) => {
                    let _ = pong.send_blocking(ToShell::Pong { id });
                    continue;
                }
                Ok(FromShell::Screen { width, height }) => Said::Screen(screen(width, height)),
                Ok(FromShell::Window { id, facts }) => Said::Window(id, facts),
                Ok(FromShell::Overview { shown }) => Said::Overview(shown),
                Ok(FromShell::Backdrop { red, green, blue }) => Said::Backdrop([red, green, blue]),
                Ok(FromShell::Hello { .. }) => continue,
                Err(e) => {
                    log::line(format_args!("the shell makes no sense: {e}"));
                    continue;
                }
            };
            if tell.send_blocking(said).is_err() {
                return;
            }
        }
        let _ = tell.send_blocking(Said::End);
    });
    loop {
        match told.recv_blocking() {
            Ok(Said::Screen(screen)) => return Ok((ask, told, screen)),
            Ok(Said::Window(..) | Said::Overview(_) | Said::Backdrop(_)) => {}
            Ok(Said::End) | Err(_) => return Err("the shell went before it said how large the screen is".into()),
        }
    }
}

fn write(output: &mut impl Write, message: &ToShell) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    struct Shell(BufReader<UnixStream>);

    impl Shell {
        fn say(&mut self, line: &str) {
            writeln!(self.0.get_mut(), "{line}").unwrap();
        }
        fn hear(&mut self) -> String {
            let mut line = String::new();
            self.0.read_line(&mut line).unwrap();
            line.trim_end().into()
        }
    }

    type Started = Result<(Sender<ToShell>, Receiver<Said>, Screen), String>;

    /// Starts one against a shell that says `lines` first.
    fn started(lines: &[&str]) -> (Shell, std::thread::JoinHandle<Started>) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let mut shell = Shell(BufReader::new(theirs));
        lines.iter().for_each(|l| shell.say(l));
        (shell, std::thread::spawn(move || start(ours.try_clone().unwrap(), ours)))
    }

    const HELLO: &str = r#"{"type":"hello","version":1}"#;
    const SCREEN: &str = r#"{"type":"screen","width":800,"height":600}"#;

    #[test]
    fn greets_waits_for_the_screen_and_answers_pings() {
        let (mut shell, bar) = started(&[HELLO, SCREEN]);
        assert_eq!(shell.hear(), HELLO);
        let (ask, told, screen) = bar.join().unwrap().unwrap();
        assert_eq!(screen, Screen { width: 800.0, height: 600.0 });
        shell.say(r#"{"type":"ping","id":4}"#);
        assert_eq!(shell.hear(), r#"{"type":"pong","id":4}"#);
        shell.say("nonsense");
        shell.say(r#"{"type":"window","id":3,"facts":null}"#);
        assert_eq!(told.recv_blocking().unwrap(), Said::Window(3, None), "nonsense is passed over");
        shell.say(r#"{"type":"backdrop","red":1,"green":2,"blue":255}"#);
        assert_eq!(told.recv_blocking().unwrap(), Said::Backdrop([1, 2, 255]));
        ask.send_blocking(ToShell::Act { window: 3, act: WindowAct::Minimize }).unwrap();
        assert!(shell.hear().contains("minimize"));
        shell.0.get_ref().shutdown(std::net::Shutdown::Both).unwrap();
        assert_eq!(told.recv_blocking().unwrap(), Said::End);
    }

    #[test]
    fn a_shell_that_does_not_fit_is_an_error() {
        for lines in [&[r#"{"type":"hello","version":2}"#][..], &["what"], &[SCREEN]] {
            assert!(started(lines).1.join().unwrap().is_err(), "{lines:?}");
        }
        let (shell, bar) = started(&[HELLO]);
        drop(shell);
        assert!(bar.join().unwrap().is_err(), "gone before the screen");
    }
}
