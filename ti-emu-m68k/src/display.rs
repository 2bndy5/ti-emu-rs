/// The size of a screen in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayGeometry {
    /// Width in pixels.
    pub width: usize,

    /// Height in pixels.
    pub height: usize,
}

/// What a screen shows, with one byte per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayBuffer {
    geometry: DisplayGeometry,
    pixels: Vec<u8>,
}

impl DisplayBuffer {
    /// A screen on which every pixel is 0.
    pub(crate) fn new(geometry: DisplayGeometry) -> Self {
        Self {
            geometry,
            pixels: vec![0; geometry.width * geometry.height],
        }
    }

    /// The size of the screen.
    #[must_use]
    pub const fn geometry(&self) -> DisplayGeometry {
        self.geometry
    }

    /// All pixels, row by row from the top.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub(crate) fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// One pixel, or `None` outside of the screen.
    #[must_use]
    pub fn get_pixel(&self, x: usize, y: usize) -> Option<u8> {
        let DisplayGeometry { width, height } = self.geometry;
        (x < width && y < height).then(|| self.pixels[y * width + x])
    }
}

#[cfg(test)]
mod tests {
    use super::{DisplayBuffer, DisplayGeometry};

    #[test]
    fn there_are_no_pixels_outside_of_the_screen() {
        let mut buffer = DisplayBuffer::new(DisplayGeometry {
            width: 4,
            height: 3,
        });
        buffer.pixels_mut()[6] = 0x7F;
        assert_eq!(buffer.get_pixel(2, 1), Some(0x7F));
        assert_eq!(buffer.get_pixel(4, 0), None);
        assert_eq!(buffer.get_pixel(0, 3), None);
    }
}
