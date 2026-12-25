//! Turns screen memory into pixels.

use super::ports::Ports;
use crate::DisplayBuffer;

const START: usize = 0x4C00;
const PAGE: usize = 0x1000;
const ON: u8 = 255;

/// Draws what the screen shows. A set bit is a dark pixel, the highest bit is
/// the leftmost.
pub(crate) fn draw(ram: &[u8], ports: &Ports, buffer: &mut DisplayBuffer) {
    if !ports.screen_on {
        buffer.clear(0);
        return;
    }
    let start = START + PAGE * usize::from(ports.io2[0x17] & 3);
    let width = buffer.geometry().width;
    let rows = buffer.pixels_mut().chunks_exact_mut(width);
    for (y, row) in rows.enumerate() {
        let bytes = ram.iter().skip(start + y * ports.row_bytes());
        for (pixels, byte) in row.chunks_mut(8).zip(bytes) {
            for (x, pixel) in pixels.iter_mut().enumerate() {
                *pixel = if byte << x & 0x80 != 0 { ON } else { 0 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::draw;
    use crate::DisplayBuffer;
    use crate::machine::ports::Ports;

    /// Which pixels are on, for a RAM with these bytes.
    fn pixels(ports: &Ports, bytes: &[(usize, u8)]) -> Vec<(usize, usize)> {
        let mut ram = vec![0; 0x4_0000];
        for &(offset, value) in bytes {
            ram[offset] = value;
        }
        let mut buffer = DisplayBuffer::from_fill(160, 100, 7);
        draw(&ram, ports, &mut buffer);
        assert!(buffer.pixels().iter().all(|pixel| [0, 255].contains(pixel)));
        (0..100)
            .flat_map(|y| (0..160).map(move |x| (x, y)))
            .filter(|&(x, y)| buffer.get_pixel(x, y) == Some(255))
            .collect()
    }

    fn ports() -> Ports {
        let mut ports = Ports::new();
        ports.write1(0x12, 0x31);
        ports
    }

    #[test]
    fn bits_become_pixels_row_by_row() {
        // The byte at 20 is right of the screen.
        let bytes = [(0x4C00, 0x80), (0x4C00 + 20, 0xFF), (0x4C00 + 30, 0x01)];
        assert_eq!(pixels(&ports(), &bytes), [(0, 0), (7, 1)]);
    }

    #[test]
    fn the_picture_can_start_in_another_page() {
        let mut ports = ports();
        ports.write2(0x17, 1);
        assert_eq!(pixels(&ports, &[(0x4C00, 0xFF), (0x5C00, 0x80)]), [(0, 0)]);
    }

    #[test]
    fn a_screen_that_is_off_is_blank() {
        let mut ports = ports();
        ports.write2(0x1D, 0);
        assert_eq!(pixels(&ports, &[(0x4C00, 0xFF)]), []);
    }
}
