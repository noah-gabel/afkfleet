//! The health check: a knock at the translator's ports.
//!
//! The kernel completes a connection for a program that listens, whether or not the program still runs
//! its loop. So a connection alone proves nothing. The knock says that it has nothing to send, and the
//! translator then closes the connection from its own loop: that close is the answer.

use std::io::{self, Read};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// How long all knocks may take together. The image's health check allows 5 s.
const PATIENCE: Duration = Duration::from_secs(4);

/// Knocks at each of `addresses` and waits for the other side's close.
///
/// # Errors
///
/// Nothing listens at one of them, or not every answer came in time.
pub(crate) fn knock(addresses: &[SocketAddr]) -> io::Result<()> {
    knock_within(addresses, PATIENCE)
}

fn knock_within(addresses: &[SocketAddr], patience: Duration) -> io::Result<()> {
    let end = Instant::now() + patience;
    addresses
        .iter()
        .try_for_each(|address| knock_by(address, end))
}

fn knock_by(address: &SocketAddr, end: Instant) -> io::Result<()> {
    let left = end.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    let mut knock = TcpStream::connect_timeout(address, left)?;
    knock.shutdown(Shutdown::Write)?;
    let mut answer = [0_u8; 512];
    closes_by(end, |left| {
        knock.set_read_timeout(Some(left))?;
        knock.read(&mut answer)
    })
}

/// Waits until `read`, which is told how much time is left, says that the other side closed.
fn closes_by(end: Instant, mut read: impl FnMut(Duration) -> io::Result<usize>) -> io::Result<()> {
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match read(left) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            // A signal cut the wait short, which says nothing about the translator: the wait goes on
            // for the time that's left.
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            // It closed without a goodbye: its loop did that too.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => return Ok(()),
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::{Ipv4Addr, TcpListener};
    use std::thread;

    use super::*;

    /// Long enough for a busy machine where an answer comes, short where none does.
    const LONG: Duration = Duration::from_secs(20);
    const SHORT: Duration = Duration::from_millis(200);

    fn listener() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        (listener, address)
    }

    #[test]
    fn a_program_that_takes_the_connection_and_closes_it_is_well() {
        let (listener, address) = listener();
        let taken = thread::spawn(move || {
            let (mut taken, _) = listener.accept().unwrap();
            let mut heard = Vec::new();
            taken.read_to_end(&mut heard).unwrap();
            // It may say something first.
            taken.write_all(b"bye").unwrap();
            heard
        });

        knock_within(&[address], LONG).unwrap();

        assert_eq!(
            taken.join().unwrap(),
            Vec::<u8>::new(),
            "a knock says nothing"
        );
    }

    #[test]
    fn a_port_that_the_kernel_answers_for_a_program_that_doesnt_is_not_well() {
        let (listener, address) = listener();
        // The connection itself comes about, which is what a bare look at the port would see.
        TcpStream::connect(address).unwrap();

        let error = knock_within(&[address], SHORT).unwrap_err();

        assert!(
            matches!(
                error.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ),
            "{error:?}"
        );
        drop(listener);
    }

    #[test]
    fn a_program_that_talks_on_and_never_closes_is_not_well() {
        let (listener, address) = listener();
        let talks = thread::spawn(move || {
            let (mut taken, _) = listener.accept().unwrap();
            while taken.write_all(b"still here").is_ok() {
                thread::yield_now();
            }
        });

        let error = knock_within(&[address], SHORT).unwrap_err();

        assert!(
            matches!(
                error.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ),
            "{error:?}"
        );
        talks.join().unwrap();
    }

    /// CI met it once: a read that a signal interrupted was taken for a translator that isn't well.
    #[test]
    fn a_wait_that_a_signal_cut_short_goes_on() {
        let mut answers = vec![
            Ok(0),
            Err(io::ErrorKind::Interrupted.into()),
            Err(io::ErrorKind::Interrupted.into()),
        ];

        closes_by(Instant::now() + LONG, |_| answers.pop().unwrap()).unwrap();

        assert!(answers.is_empty(), "it stopped before the close");
    }

    #[test]
    fn a_wait_that_signals_keep_cutting_short_still_ends_in_time() {
        let started = Instant::now();

        let error = closes_by(started + SHORT, |left| {
            thread::sleep(left.min(Duration::from_millis(10)));
            Err(io::ErrorKind::Interrupted.into())
        })
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() >= SHORT, "it gave up early");
    }

    #[test]
    fn a_port_where_nothing_listens_is_not_well() {
        let (listener, address) = listener();
        drop(listener);

        knock_within(&[address], LONG).unwrap_err();
    }

    /// Whichever of the two is silent: a bot needs both.
    #[test]
    fn one_port_that_isnt_well_is_enough() {
        let answers = || {
            let (listener, address) = listener();
            thread::spawn(move || {
                while let Ok((taken, _)) = listener.accept() {
                    drop(taken);
                }
            });
            address
        };
        let (silent, nobody) = listener();
        drop(silent);

        knock_within(&[answers(), answers()], LONG).unwrap();
        knock_within(&[answers(), nobody], LONG).unwrap_err();
        knock_within(&[nobody, answers()], LONG).unwrap_err();
    }
}
