/// Dimensions of a linear framebuffer in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayGeometry {
    /// Width in pixels.
    pub width: usize,

    /// Height in pixels.
    pub height: usize,
}

/// Minimal display invalidation signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayUpdate {
    /// True when display contents changed since last frame.
    pub dirty: bool,
}

/// Byte-per-pixel display buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayBuffer {
    geometry: DisplayGeometry,
    pixels: Vec<u8>,
}

impl DisplayBuffer {
    /// Creates a black-filled display buffer.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self::from_fill(width, height, 0)
    }

    /// Creates a display buffer filled with the provided byte value.
    #[must_use]
    pub fn from_fill(width: usize, height: usize, value: u8) -> Self {
        let len = width.saturating_mul(height);

        Self {
            geometry: DisplayGeometry { width, height },
            pixels: vec![value; len],
        }
    }

    /// Returns buffer geometry.
    #[must_use]
    pub const fn geometry(&self) -> DisplayGeometry {
        self.geometry
    }

    /// Returns an immutable slice of all pixel bytes.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns a mutable slice of all pixel bytes.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// Returns one pixel value if coordinates are in range.
    #[must_use]
    pub fn get_pixel(&self, x: usize, y: usize) -> Option<u8> {
        self.index_of(x, y).map(|index| self.pixels[index])
    }

    /// Writes one pixel and returns whether coordinates were in range.
    pub fn set_pixel(&mut self, x: usize, y: usize, value: u8) -> bool {
        let Some(index) = self.index_of(x, y) else {
            return false;
        };

        self.pixels[index] = value;
        true
    }

    /// Fills every pixel with the provided value.
    pub fn clear(&mut self, value: u8) {
        self.pixels.fill(value);
    }

    /// Returns total number of pixels in the backing storage.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pixels.len()
    }

    /// Returns true when the backing storage is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    fn index_of(&self, x: usize, y: usize) -> Option<usize> {
        if x >= self.geometry.width || y >= self.geometry.height {
            return None;
        }

        Some(y * self.geometry.width + x)
    }
}

#[cfg(test)]
mod tests {
    use super::DisplayBuffer;

    #[test]
    fn stores_pixels_in_row_major_order() {
        let mut buffer = DisplayBuffer::new(4, 3);

        assert!(buffer.set_pixel(2, 1, 0x7f));
        assert_eq!(buffer.get_pixel(2, 1), Some(0x7f));
        assert_eq!(buffer.pixels()[6], 0x7f);
    }

    #[test]
    fn rejects_out_of_bounds_writes() {
        let mut buffer = DisplayBuffer::new(2, 2);

        assert!(!buffer.set_pixel(2, 1, 1));
        assert_eq!(buffer.get_pixel(2, 1), None);
    }
}
