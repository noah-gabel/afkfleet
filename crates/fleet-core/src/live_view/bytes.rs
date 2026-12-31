//! Writing and reading the form's bytes. Whole numbers of one byte are written as they are,
//! codes and counts as LEB128 (seven bits a byte, the lowest first), numbers with a sign
//! zigzagged first, and decimals and indices little-endian.

use super::{FormError, Part};

/// Writes a message's bytes.
#[derive(Default)]
pub(super) struct Writer(Vec<u8>);

impl Writer {
    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    pub(super) const fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn byte(&mut self, value: u8) {
        self.0.push(value);
    }

    pub(super) fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    pub(super) fn var(&mut self, mut value: u32) {
        loop {
            let [low, ..] = value.to_le_bytes();
            value >>= 7;
            if value == 0 {
                self.0.push(low & 0x7f);
                return;
            }
            self.0.push(low | 0x80);
        }
    }

    /// How many of something follow. Every list is bounded far below `u32::MAX`.
    pub(super) fn count(&mut self, count: usize) {
        self.var(u32::try_from(count).unwrap_or(u32::MAX));
    }

    pub(super) fn signed(&mut self, value: i32) {
        self.var(((value << 1) ^ (value >> 31)).cast_unsigned());
    }

    pub(super) fn text(&mut self, text: &str) {
        self.count(text.len());
        self.bytes(text.as_bytes());
    }
}

/// Reads a message's bytes. It's total: any bytes give a value or an error.
pub(super) struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub(super) const fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// Everything was read.
    pub(super) const fn end(&self) -> Result<(), FormError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(FormError::LeftOver {
                bytes: self.0.len(),
            })
        }
    }

    pub(super) fn take(&mut self, count: usize) -> Result<&'a [u8], FormError> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(FormError::CutShort)?;
        self.0 = rest;
        Ok(taken)
    }

    pub(super) fn array<const N: usize>(&mut self) -> Result<[u8; N], FormError> {
        let (taken, rest) = self.0.split_first_chunk::<N>().ok_or(FormError::CutShort)?;
        self.0 = rest;
        Ok(*taken)
    }

    pub(super) fn byte(&mut self) -> Result<u8, FormError> {
        self.array::<1>().map(|[byte]| byte)
    }

    pub(super) fn var(&mut self) -> Result<u32, FormError> {
        let mut value = 0_u32;
        for shift in [0, 7, 14, 21, 28] {
            let byte = self.byte()?;
            let bits = u32::from(byte & 0x7f);
            if shift == 28 && bits > 0x0f {
                break;
            }
            value |= bits << shift;
            if byte < 0x80 {
                return Ok(value);
            }
        }
        Err(FormError::NotAllowed { part: Part::Number })
    }

    /// A number of two bytes, written as [`Writer::var`] writes it.
    pub(super) fn short(&mut self) -> Result<u16, FormError> {
        u16::try_from(self.var()?).map_err(|_| FormError::NotAllowed { part: Part::Number })
    }

    pub(super) fn signed(&mut self) -> Result<i32, FormError> {
        let value = self.var()?;
        Ok((value >> 1).cast_signed() ^ -(value & 1).cast_signed())
    }

    /// How many `part`s follow: at most `most`, and at most as many as the bytes that are left
    /// can hold at `least` bytes each. So a list is never given more room than its bytes
    /// justify.
    pub(super) fn count(
        &mut self,
        part: Part,
        most: usize,
        least: usize,
    ) -> Result<usize, FormError> {
        let count = self.var()?;
        let wanted = usize::try_from(count).unwrap_or(usize::MAX);
        if wanted > most {
            return Err(FormError::TooMany { part, count });
        }
        if wanted > self.0.len() / least.max(1) {
            return Err(FormError::CutShort);
        }
        Ok(wanted)
    }

    /// `count` things that `read` reads.
    pub(super) fn list<T>(
        &mut self,
        part: Part,
        most: usize,
        least: usize,
        mut read: impl FnMut(&mut Self) -> Result<T, FormError>,
    ) -> Result<Vec<T>, FormError> {
        let count = self.count(part, most, least)?;
        // `collect` would grow by doubling; the count is already held against the bytes.
        let mut list = Vec::with_capacity(count);
        for _ in 0..count {
            list.push(read(self)?);
        }
        Ok(list)
    }

    /// A text of at most `most` bytes.
    pub(super) fn text(&mut self, part: Part, most: usize) -> Result<&'a str, FormError> {
        let count = self.count(part, most, 1)?;
        core::str::from_utf8(self.take(count)?).map_err(|_| FormError::NotAllowed { part })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    fn var(value: u32) -> Vec<u8> {
        let mut writer = Writer::default();
        writer.var(value);
        writer.into_bytes()
    }

    #[rstest]
    #[case::nothing(0, &[0])]
    #[case::the_last_of_one_byte(127, &[0x7f])]
    #[case::the_first_of_two(128, &[0x80, 1])]
    #[case::the_largest(u32::MAX, &[0xff, 0xff, 0xff, 0xff, 0x0f])]
    fn a_number_takes_seven_bits_a_byte(#[case] value: u32, #[case] bytes: &[u8]) {
        assert_eq!(var(value), bytes);
        assert_eq!(Reader::new(bytes).var(), Ok(value));
    }

    #[rstest]
    #[case::cut_short(&[0x80], FormError::CutShort)]
    #[case::one_bit_too_many(&[0xff, 0xff, 0xff, 0xff, 0x1f], FormError::NotAllowed { part: Part::Number })]
    #[case::a_byte_too_many(&[0xff, 0xff, 0xff, 0xff, 0x8f, 0], FormError::NotAllowed { part: Part::Number })]
    fn a_number_that_is_none_is_refused(#[case] bytes: &[u8], #[case] error: FormError) {
        assert_eq!(Reader::new(bytes).var(), Err(error));
    }

    #[test]
    fn a_short_number_ends_at_two_bytes() {
        assert_eq!(Reader::new(&var(65_535)).short(), Ok(65_535));
        assert_eq!(
            Reader::new(&var(65_536)).short(),
            Err(FormError::NotAllowed { part: Part::Number })
        );
    }

    /// A list that claims more than its bytes can hold is refused before any room is made.
    #[test]
    fn a_count_is_held_against_its_bound_and_the_bytes_left() {
        let mut bytes = var(5);
        bytes.extend([0; 9]);

        assert_eq!(Reader::new(&bytes).count(Part::Cell, 5, 1), Ok(5));
        assert_eq!(
            Reader::new(&bytes).count(Part::Cell, 4, 1),
            Err(FormError::TooMany {
                part: Part::Cell,
                count: 5
            })
        );
        assert_eq!(
            Reader::new(&bytes).count(Part::Cell, 5, 2),
            Err(FormError::CutShort)
        );
    }

    #[test]
    fn a_text_is_utf8_within_its_bound() {
        let mut writer = Writer::default();
        writer.text("grün");
        let bytes = writer.into_bytes();

        assert_eq!(Reader::new(&bytes).text(Part::Text, 5), Ok("grün"));
        assert_eq!(
            Reader::new(&bytes).text(Part::Text, 4),
            Err(FormError::TooMany {
                part: Part::Text,
                count: 5
            })
        );
        assert_eq!(
            Reader::new(&[2, 0xc3, 0x28]).text(Part::Text, 4),
            Err(FormError::NotAllowed { part: Part::Text })
        );
    }

    proptest! {
        #[test]
        fn numbers_come_back(value in any::<u32>(), signed in any::<i32>()) {
            let mut writer = Writer::default();
            writer.var(value);
            writer.signed(signed);
            let bytes = writer.into_bytes();
            let mut reader = Reader::new(&bytes);

            prop_assert_eq!(reader.var(), Ok(value));
            prop_assert_eq!(reader.signed(), Ok(signed));
            prop_assert_eq!(reader.end(), Ok(()));
        }
    }
}
