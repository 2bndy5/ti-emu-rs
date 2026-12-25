//! Turns screen memory into pixels.

use super::ports::Ports;
use crate::{CalculatorModel, DisplayBuffer};

const START: usize = 0x4C00;
const PAGE: usize = 0x1000;
const ON: u8 = 255;

/// Draws what the screen shows. A set bit is a dark pixel, the highest bit is
/// the leftmost.
pub(crate) fn draw(ram: &[u8], ports: &Ports, model: CalculatorModel, buffer: &mut DisplayBuffer) {
    if !ports.screen_on {
        buffer.pixels_mut().fill(0);
        return;
    }
    let start = if model.spec().gate_array == 1 {
        8 * usize::from(u16::from_be_bytes([ports.io1[0x10], ports.io1[0x11]]))
    } else {
        START + PAGE * usize::from(ports.io2[0x17] & 3)
    };
    let width = buffer.geometry().width;
    let rows = buffer.pixels_mut().chunks_exact_mut(width);
    for (y, row) in rows.enumerate() {
        let first = start + y * ports.row_bytes();
        for (x, pixels) in row.chunks_mut(8).enumerate() {
            let byte = ram[(first + x) % ram.len()];
            for (x, pixel) in pixels.iter_mut().enumerate() {
                *pixel = if byte << x & 0x80 != 0 { ON } else { 0 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::draw;
    use crate::machine::ports::Ports;
    use crate::{CalculatorModel, DisplayBuffer};

    /// The screen, drawn over one with other contents.
    fn drawn(ram: &[u8], ports: &Ports, model: CalculatorModel) -> DisplayBuffer {
        let mut buffer = DisplayBuffer::new(model.display_geometry());
        buffer.pixels_mut().fill(7);
        draw(ram, ports, model, &mut buffer);
        assert!(buffer.pixels().iter().all(|pixel| [0, 255].contains(pixel)));
        buffer
    }

    /// Which pixels are on, for a RAM with these bytes.
    fn pixels(ports: &Ports, bytes: &[(usize, u8)]) -> Vec<(usize, usize)> {
        let mut ram = vec![0; 0x4_0000];
        for &(offset, value) in bytes {
            ram[offset] = value;
        }
        let buffer = drawn(&ram, ports, CalculatorModel::Ti89);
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

    #[test]
    fn hardware_1_chooses_the_address() {
        let first_pixels = |address: [u8; 2], offset: usize| {
            let mut ports = ports();
            ports.write1(0x10, address[0]);
            ports.write1(0x11, address[1]);
            let mut ram = vec![0; 0x2_0000];
            ram[offset] = 0x80;
            let buffer = drawn(&ram, &ports, CalculatorModel::Ti92);
            buffer.pixels().iter().position(|&pixel| pixel == 255)
        };
        assert_eq!(first_pixels([0x08, 0x88], 0x4440), Some(0));
        // The last 8 bytes of RAM, and then its start.
        assert_eq!(first_pixels([0x3F, 0xFF], 0x1_FFF8), Some(0));
        assert_eq!(first_pixels([0x3F, 0xFF], 0), Some(64));
        assert_eq!(first_pixels([0xFF, 0xFF], 0x1_FFF8), Some(0));
    }
}
