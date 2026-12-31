//! A texture as the live view draws it: 16 by 16 pixels.

use std::io::Cursor;

use png::{Decoder, Transformations};

use crate::limits::Limits;
use crate::zip::Fault;

/// A picture's width and height in the pack. Every one has the same, so
/// that all of them fit into one array of textures.
pub(crate) const SIDE: u16 = 16;

/// How a face is drawn over what's behind it. Its number is the pack's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Blend {
    /// Every pixel covers.
    Opaque = 0,
    /// A pixel covers or is left out.
    CutOut = 1,
    /// Some pixels show what's behind them.
    Translucent = 2,
}

/// A decoded picture: [`SIDE`] rows from the top, four bytes a pixel (red,
/// green, blue and how much it covers, not multiplied in).
#[derive(Debug)]
pub(crate) struct Picture {
    pub(crate) pixels: Vec<u8>,
    pub(crate) blend: Blend,
}

impl Picture {
    /// Decodes a PNG file.
    ///
    /// A taller one is an animation, its frames below one another: the
    /// first square is taken, and it stands still. A larger one is thinned
    /// out, a smaller one's pixels are repeated.
    ///
    /// `left` is how much may still be inflated for a pack; the whole
    /// picture is taken from it before it's decoded.
    pub(crate) fn decode(file: &[u8], limits: &Limits, left: &mut usize) -> Result<Self, Fault> {
        let (width, height) = (pixels(limits.width)?, pixels(limits.height)?);
        let most = width.saturating_mul(height).saturating_mul(4);
        let mut decoder = Decoder::new_with_limits(Cursor::new(file), png::Limits { bytes: most });
        // Eight bits a sample, and no palette.
        decoder.set_transformations(Transformations::normalize_to_color8());
        decoder.set_ignore_text_chunk(true);
        decoder.set_ignore_iccp_chunk(true);
        let header = decoder.read_header_info().map_err(|_| Fault::Unreadable)?;
        if header.width > limits.width || header.height > limits.height {
            return Err(Fault::OverABound);
        }
        let mut reader = decoder.read_info().map_err(|_| Fault::Unreadable)?;
        let length = reader.output_buffer_size().ok_or(Fault::Unreadable)?;
        *left = left.checked_sub(length).ok_or(Fault::OverABound)?;
        let mut samples = vec![0; length];
        let frame = reader
            .next_frame(&mut samples)
            .map_err(|_| Fault::Unreadable)?;
        let (width, height) = (pixels(frame.width)?, pixels(frame.height)?);
        let depth = frame.color_type.samples();
        let (square, side) = (width.min(height), usize::from(SIDE));
        let mut picture = Self {
            pixels: Vec::with_capacity(side * side * 4),
            blend: Blend::Opaque,
        };
        for y in 0..side {
            for x in 0..side {
                let at = ((y * square / side) * width + x * square / side) * depth;
                let pixel = samples.get(at..at + depth).ok_or(Fault::Unreadable)?;
                picture.push(match *pixel {
                    [gray] => [gray, gray, gray, u8::MAX],
                    [gray, alpha] => [gray, gray, gray, alpha],
                    [red, green, blue] => [red, green, blue, u8::MAX],
                    [red, green, blue, alpha] => [red, green, blue, alpha],
                    _ => return Err(Fault::Unreadable),
                });
            }
        }
        Ok(picture)
    }

    fn push(&mut self, pixel: [u8; 4]) {
        let [.., alpha] = pixel;
        self.blend = match (alpha, self.blend) {
            (u8::MAX, blend) | (0, blend @ Blend::Translucent) => blend,
            (0, _) => Blend::CutOut,
            _ => Blend::Translucent,
        };
        self.pixels.extend(pixel);
    }
}

fn pixels(count: u32) -> Result<usize, Fault> {
    usize::try_from(count).map_err(|_| Fault::OverABound)
}

#[cfg(test)]
mod tests {
    use png::ColorType;
    use rstest::rstest;

    use super::*;
    use crate::tests::made_up::{byte, png, png_of};

    fn pixel(picture: &Picture, x: usize, y: usize) -> [u8; 4] {
        let at = (y * 16 + x) * 4;
        picture.pixels[at..at + 4].try_into().unwrap()
    }

    fn decode(file: &[u8]) -> Picture {
        Picture::decode(file, &Limits::SHIPPED, &mut { usize::MAX }).unwrap()
    }

    #[test]
    fn a_picture_keeps_its_pixels_from_the_top() {
        let picture = decode(&png(16, 16, |x, y| [byte(x), byte(y), 7, 255]));

        assert_eq!(picture.pixels.len(), 16 * 16 * 4);
        assert_eq!(pixel(&picture, 0, 0), [0, 0, 7, 255]);
        assert_eq!(pixel(&picture, 15, 1), [15, 1, 7, 255]);
        assert_eq!(picture.blend, Blend::Opaque);
    }

    #[test]
    fn an_animation_stands_still_at_its_first_square() {
        let picture = decode(&png(16, 64, |_, y| [byte(y / 16), 0, 0, 255]));

        assert!(picture.pixels.chunks(4).all(|pixel| pixel[0] == 0));
    }

    #[rstest]
    #[case::thinned_out(32, 30)]
    #[case::repeated(8, 7)]
    fn a_picture_of_another_size_is_fitted(#[case] size: u32, #[case] last: u8) {
        let picture = decode(&png(size, size, |x, _| [byte(x), 0, 0, 255]));

        assert_eq!(pixel(&picture, 0, 0), [0, 0, 0, 255]);
        assert_eq!(pixel(&picture, 15, 15), [last, 0, 0, 255]);
    }

    #[rstest]
    #[case::opaque(255, Blend::Opaque)]
    #[case::left_out(0, Blend::CutOut)]
    #[case::seen_through(128, Blend::Translucent)]
    fn one_pixel_says_how_a_picture_is_drawn(#[case] alpha: u8, #[case] blend: Blend) {
        // The odd pixel first, and last, with one that's left out beside it.
        for odd in [0, 255] {
            let picture = decode(&png(16, 16, |x, y| {
                [9, 9, 9, if y * 16 + x == odd { alpha } else { 255 }]
            }));
            assert_eq!(picture.blend, blend);
        }
        let mixed = decode(&png(16, 16, |x, y| {
            [
                9,
                9,
                9,
                if x == 0 {
                    alpha
                } else if y == 9 {
                    0
                } else {
                    255
                },
            ]
        }));
        assert_eq!(
            mixed.blend == Blend::Translucent,
            blend == Blend::Translucent
        );
    }

    #[rstest]
    #[case::gray(ColorType::Grayscale, &[90], [90, 90, 90, 255])]
    #[case::gray_with_alpha(ColorType::GrayscaleAlpha, &[90, 30], [90, 90, 90, 30])]
    #[case::colour(ColorType::Rgb, &[1, 2, 3], [1, 2, 3, 255])]
    fn every_kind_of_png_becomes_the_same(
        #[case] kind: ColorType,
        #[case] sample: &[u8],
        #[case] expected: [u8; 4],
    ) {
        let picture = decode(&png_of(16, 16, kind, &sample.repeat(16 * 16)));

        assert_eq!(pixel(&picture, 3, 3), expected);
    }

    #[test]
    fn a_palettes_colours_and_how_much_they_cover_are_looked_up() {
        // Two pixels a byte: the first colour, then the second one, which covers half.
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 16, 16);
        encoder.set_color(ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Four);
        encoder.set_palette(vec![10, 20, 30, 40, 50, 60]);
        encoder.set_trns(vec![255, 128]);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0x01; 8 * 16]).unwrap();
        writer.finish().unwrap();

        let picture = decode(&file);

        assert_eq!(pixel(&picture, 0, 5), [10, 20, 30, 255]);
        assert_eq!(pixel(&picture, 1, 5), [40, 50, 60, 128]);
        assert_eq!(picture.blend, Blend::Translucent);
    }

    #[test]
    fn sixteen_bits_a_sample_become_eight() {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 16, 16);
        encoder.set_color(ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Sixteen);
        let mut writer = encoder.write_header().unwrap();
        let samples = [10, 99, 20, 99, 30, 99].repeat(16 * 16);
        writer.write_image_data(&samples).unwrap();
        writer.finish().unwrap();

        assert_eq!(pixel(&decode(&file), 3, 3), [10, 20, 30, 255]);
    }

    #[test]
    fn a_damaged_picture_is_unreadable() {
        let whole = png(16, 16, |x, y| [byte(x), byte(y), 7, 255]);

        for cut in [0, 8, 20, 40, whole.len() / 2] {
            let read = Picture::decode(&whole[..cut], &Limits::SHIPPED, &mut { usize::MAX });
            assert_eq!(read.unwrap_err(), Fault::Unreadable, "cut at {cut}");
        }
    }

    #[test]
    fn a_picture_is_read_up_to_its_width_and_its_height() {
        let limits = Limits {
            width: 16,
            height: 32,
            ..Limits::SHIPPED
        };
        let read = |width, height| {
            let file = png(width, height, |_, _| [0, 0, 0, 255]);
            Picture::decode(&file, &limits, &mut { usize::MAX }).map(|_| ())
        };

        assert_eq!(read(16, 32), Ok(()));
        assert_eq!(read(17, 16), Err(Fault::OverABound));
        assert_eq!(read(16, 33), Err(Fault::OverABound));
    }
}
