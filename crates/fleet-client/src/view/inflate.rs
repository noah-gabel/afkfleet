//! A live view's message, inflated up to a hard end (ADR-0081).
//!
//! Each message is a zlib stream of its own (RFC 1950), with nothing behind
//! its end. Whatever else came is broken, and gives no part of what it might
//! have been: a stream that goes on past
//! [`LIVE_VIEW_INFLATED_MAX_BYTES`], one that's cut short, bytes behind its
//! end, a checksum that isn't its own, and anything that's no zlib at all, a
//! raw deflate stream included.

use flate2::{Decompress, FlushDecompress, Status};
use fleet_api_types::live_view::LIVE_VIEW_INFLATED_MAX_BYTES;

/// How much is inflated at a time: so much can lie past the end at most.
const STEP: usize = 16 * 1024;

/// Why bytes are no message. It holds none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Broken {
    /// It's longer than [`LIVE_VIEW_INFLATED_MAX_BYTES`].
    TooLong,
    /// Its bytes end before it does.
    CutShort,
    /// Bytes are left behind its end.
    LeftOver,
    /// It's no zlib stream, or its checksum is wrong.
    Damaged,
}

/// `deflated` as it was before, at most [`LIVE_VIEW_INFLATED_MAX_BYTES`].
pub(crate) fn inflate(deflated: &[u8]) -> Result<Vec<u8>, Broken> {
    let mut stream = Decompress::new(true);
    let mut left = deflated;
    let mut step = vec![0; STEP];
    let mut inflated = Vec::new();
    loop {
        let (read, written) = (stream.total_in(), stream.total_out());
        let status = stream
            .decompress(left, &mut step, FlushDecompress::None)
            .map_err(|_| Broken::Damaged)?;
        // Neither is more than the slice it was given.
        let read = usize::try_from(stream.total_in() - read).unwrap_or(usize::MAX);
        let written = usize::try_from(stream.total_out() - written).unwrap_or(usize::MAX);
        left = left.get(read..).unwrap_or_default();
        inflated.extend_from_slice(step.get(..written).unwrap_or_default());
        if inflated.len() > LIVE_VIEW_INFLATED_MAX_BYTES {
            return Err(Broken::TooLong);
        }
        match status {
            Status::StreamEnd if left.is_empty() => return Ok(inflated),
            Status::StreamEnd => return Err(Broken::LeftOver),
            Status::Ok | Status::BufError if read == 0 && written == 0 => {
                return Err(Broken::CutShort);
            }
            Status::Ok | Status::BufError => {}
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write as _;

    use flate2::Compression;
    use flate2::write::{DeflateEncoder, ZlibEncoder};
    use rstest::rstest;

    use super::*;

    /// `message` as an agent sends it.
    pub(crate) fn deflated(message: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(message).unwrap();
        encoder.finish().unwrap()
    }

    /// `count` bytes that can't be made smaller: splitmix64's.
    pub(crate) fn noise(count: usize) -> Vec<u8> {
        let mut seed = 7_u64;
        (0..count.div_ceil(8))
            .flat_map(|_| {
                seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = seed;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                (z ^ (z >> 31)).to_le_bytes()
            })
            .take(count)
            .collect()
    }

    #[rstest]
    #[case::nothing(Vec::new())]
    #[case::a_few_bytes(b"AfkBot1".to_vec())]
    #[case::a_step(noise(STEP))]
    #[case::a_byte_past_a_step(noise(STEP + 1))]
    #[case::the_longest(noise(LIVE_VIEW_INFLATED_MAX_BYTES))]
    #[case::the_longest_of_one_byte(vec![7; LIVE_VIEW_INFLATED_MAX_BYTES])]
    fn a_message_comes_back_as_it_was(#[case] message: Vec<u8>) {
        assert!(inflate(&deflated(&message)).unwrap() == message);
    }

    #[rstest]
    #[case::noise(noise(LIVE_VIEW_INFLATED_MAX_BYTES + 1))]
    #[case::of_one_byte(vec![7; LIVE_VIEW_INFLATED_MAX_BYTES + 1])]
    fn a_byte_past_the_longest_is_broken(#[case] message: Vec<u8>) {
        assert_eq!(inflate(&deflated(&message)), Err(Broken::TooLong));
    }

    /// 200 MiB in 200 KB, so within what a frame may have.
    #[test]
    fn a_bomb_is_left_at_the_longest() {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(9));
        let zeros = vec![0; 1 << 20];
        for _ in 0..200 {
            encoder.write_all(&zeros).unwrap();
        }
        let bomb = encoder.finish().unwrap();

        assert!(bomb.len() <= fleet_api_types::live_view::LIVE_VIEW_MESSAGE_MAX_BYTES);
        assert_eq!(inflate(&bomb), Err(Broken::TooLong));
    }

    #[test]
    fn a_raw_deflate_stream_is_no_message() {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(&noise(500)).unwrap();

        assert_eq!(inflate(&encoder.finish().unwrap()), Err(Broken::Damaged));
    }

    #[test]
    fn a_cut_message_is_broken_wherever_it_was_cut() {
        let whole = deflated(&noise(500));

        for end in 0..whole.len() {
            assert_eq!(inflate(&whole[..end]), Err(Broken::CutShort), "at {end}");
        }
    }

    #[rstest]
    #[case::a_byte(&[0])]
    #[case::another_message(&deflated(b"AfkBot1"))]
    fn bytes_behind_the_end_are_broken(#[case] more: &[u8]) {
        let mut message = deflated(&noise(500));
        message.extend_from_slice(more);

        assert_eq!(inflate(&message), Err(Broken::LeftOver));
    }

    #[test]
    fn a_wrong_checksum_is_broken() {
        let mut message = deflated(&noise(500));
        *message.last_mut().unwrap() ^= 1;

        assert_eq!(inflate(&message), Err(Broken::Damaged));
    }
}
