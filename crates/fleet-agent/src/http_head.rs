//! A bounded reader for the head of an HTTP/1.1 request: what the agent's
//! two small responders share, the metrics endpoint's and a gate's.
//!
//! It finds where a head ends and knows nothing of what's in it. The caller
//! bounds the time: a client that sends nothing keeps the reader waiting.

use core::fmt;
use std::io;

use tokio::io::{AsyncRead, AsyncReadExt as _};
use zeroize::Zeroizing;

/// A request head as read.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Head {
    /// The whole head.
    Complete {
        /// Everything before the blank line that ends it.
        head: Vec<u8>,
        /// What the reader already had of the bytes behind that line. An
        /// offer's carry a login, so they're wiped, as the reader's own copies
        /// are.
        rest: Zeroizing<Vec<u8>>,
    },
    /// Longer than the limit before it ended.
    TooLarge,
    /// The client closed before it ended.
    Cut,
}

/// How long it is, never what it says: a head can name a query, and a body
/// may stand behind it.
impl fmt::Debug for Head {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Complete { head, rest } => f
                .debug_struct("Complete")
                .field("head_bytes", &head.len())
                .field("rest_bytes", &rest.len())
                .finish(),
            Self::TooLarge => f.write_str("TooLarge"),
            Self::Cut => f.write_str("Cut"),
        }
    }
}

/// The blank line that ends a request head.
const HEAD_END: &[u8] = b"\r\n\r\n";

/// How much is read at once.
const CHUNK: usize = 512;

/// Reads `stream` until the blank line that ends a request head, at most
/// `limit` bytes of it. However the blank line's bytes are split across
/// reads, a head of `limit` bytes is complete: the reading stops only once
/// no blank line can end the head within the limit any more.
///
/// # Errors
/// The stream's own error.
pub(crate) async fn read_head<S: AsyncRead + Unpin>(
    stream: &mut S,
    limit: usize,
) -> io::Result<Head> {
    read_head_after(&[], stream, limit).await
}

/// [`read_head`] for a caller that has read `start` of it already.
///
/// # Errors
/// The stream's own error.
pub(crate) async fn read_head_after<S: AsyncRead + Unpin>(
    start: &[u8],
    stream: &mut S,
    limit: usize,
) -> io::Result<Head> {
    // Room for all it ever holds, so that it never grows and leaves a copy.
    let room = limit.saturating_add(HEAD_END.len() + CHUNK);
    let mut read = Zeroizing::new(Vec::with_capacity(room.saturating_add(start.len())));
    read.extend_from_slice(start);
    let mut chunk = Zeroizing::new([0_u8; CHUNK]);
    loop {
        if let Some(end) = read
            .windows(HEAD_END.len())
            .position(|window| window == HEAD_END)
        {
            if end > limit {
                return Ok(Head::TooLarge);
            }
            let (head, behind) = read.split_at_checked(end).unwrap_or_default();
            return Ok(Head::Complete {
                head: head.to_vec(),
                rest: Zeroizing::new(behind.get(HEAD_END.len()..).unwrap_or_default().to_vec()),
            });
        }
        // A blank line still to come would start at the last three bytes at
        // the earliest, so past the limit once those lie beyond it.
        if read.len() > limit.saturating_add(HEAD_END.len() - 1) {
            return Ok(Head::TooLarge);
        }
        let count = stream.read(chunk.as_mut_slice()).await?;
        if count == 0 {
            return Ok(Head::Cut);
        }
        read.extend_from_slice(chunk.get(..count).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tokio::io::{AsyncWriteExt as _, duplex};

    use super::*;

    /// A limit small enough to reach by hand.
    const LIMIT: usize = 64;

    /// What [`read_head`] makes of `parts`, each written on its own, and of a
    /// client that closes behind them.
    async fn read(parts: &[&[u8]]) -> Head {
        let (mut client, mut server) = duplex(1024);
        let reading = async { read_head(&mut server, LIMIT).await.unwrap() };
        let writing = async {
            for part in parts {
                // A head that's too large isn't read to its end.
                let _ = client.write_all(part).await;
                tokio::task::yield_now().await;
            }
            let _ = client.shutdown().await;
        };
        tokio::join!(reading, writing).0
    }

    fn complete(head: &[u8], rest: &[u8]) -> Head {
        Head::Complete {
            head: head.to_vec(),
            rest: Zeroizing::new(rest.to_vec()),
        }
    }

    #[tokio::test]
    async fn a_head_ends_at_its_blank_line_and_what_follows_is_kept() {
        let head = read(&[b"GET / HTTP/1.1\r\nHost: agent\r\n\r\nv=0"]).await;

        assert_eq!(head, complete(b"GET / HTTP/1.1\r\nHost: agent", b"v=0"));
    }

    #[rstest]
    #[tokio::test]
    async fn the_limit_holds_however_the_end_is_split(
        #[values(0, 1, 2, 3, 4)] split: usize,
        #[values(0, 1)] over: usize,
    ) {
        let head = vec![b'a'; LIMIT + over];
        let (first, last) = HEAD_END.split_at(split);

        let read = read(&[&head, first, last]).await;

        if over == 0 {
            assert_eq!(read, complete(&head, b""));
        } else {
            assert_eq!(read, Head::TooLarge);
        }
    }

    #[tokio::test]
    async fn a_head_that_never_ends_stops_at_the_limit() {
        assert_eq!(read(&[&[b'a'; 200]]).await, Head::TooLarge);
    }

    #[rstest]
    #[case::nothing(b"")]
    #[case::a_part(b"GET / HT")]
    #[case::half_a_blank_line(b"GET / HTTP/1.1\r\n\r")]
    #[tokio::test]
    async fn a_client_that_closes_early_leaves_a_cut_head(#[case] sent: &[u8]) {
        assert_eq!(read(&[sent]).await, Head::Cut);
    }

    /// What was read before belongs to the head, also when it holds all of it.
    #[rstest]
    #[case::a_part(b"GET / HT", b"TP/1.1\r\n\r\n")]
    #[case::half_a_blank_line(b"GET / HTTP/1.1\r\n\r", b"\n")]
    #[case::all_of_it(b"GET / HTTP/1.1\r\n\r\n", b"")]
    #[tokio::test]
    async fn a_start_that_was_read_before_belongs_to_the_head(
        #[case] start: &[u8],
        #[case] sent: &[u8],
    ) {
        let (mut client, mut server) = duplex(1024);
        client.write_all(sent).await.unwrap();

        let head = read_head_after(start, &mut server, LIMIT).await.unwrap();

        assert_eq!(head, complete(b"GET / HTTP/1.1", b""));
    }

    #[test]
    fn its_debug_says_how_long_it_is_and_nothing_it_holds() {
        let head = complete(b"GET /v1/join?id=77 HTTP/1.1", b"v=0");

        assert_eq!(
            format!("{head:?}"),
            "Complete { head_bytes: 27, rest_bytes: 3 }"
        );
    }
}
