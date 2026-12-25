//! The flash chip: memory that keeps its contents, and is changed by commands.

use crate::Error;
use crate::state::{Reader, Saved, ensure};

/// An erase fills this many bytes.
const BLOCK: usize = 0x1_0000;

/// What the chip expects next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Any command.
    Ready,
    /// The second half of the command to program two bytes.
    ProgramSetup,
    /// This many bytes to program.
    Program(u8),
    /// The second half of the command to erase a block.
    EraseSetup,
    /// Any command. Reads identify the chip.
    Identify,
}

/// The flash chip, or a ROM. Offsets past its end start again at 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Flash {
    /// A power of two of them.
    bytes: Vec<u8>,
    /// Who made the chip, or `None` for a ROM, which ignores writes.
    maker: Option<u8>,
    phase: Phase,
    /// Whether reads give the status. It is always "done", which is all ones.
    shows_status: bool,
}

impl Flash {
    pub fn new(bytes: Vec<u8>, maker: Option<u8>) -> Self {
        Self {
            bytes,
            maker,
            phase: Phase::Ready,
            shows_status: false,
        }
    }

    /// All of the contents, without commands.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn index(&self, offset: usize) -> usize {
        offset & (self.bytes.len() - 1)
    }

    /// Reads one byte.
    ///
    /// The chip answers a byte read of its codes differently from a word read.
    pub fn byte(&self, offset: usize) -> u8 {
        if self.phase == Phase::Identify {
            let [high, low] = self.code(offset).to_be_bytes();
            return if high == low {
                high
            } else {
                [low, 0][offset & 1]
            };
        }
        if self.shows_status {
            return 0xFF;
        }
        self.bytes[self.index(offset)]
    }

    /// Reads two bytes at an even offset.
    pub fn word(&self, offset: usize) -> u16 {
        if self.phase == Phase::Identify {
            return self.code(offset);
        }
        u16::from_be_bytes([self.byte(offset), self.byte(offset + 1)])
    }

    fn code(&self, offset: usize) -> u16 {
        const DEVICE: u16 = 0xB5;
        match offset & (BLOCK - 2) {
            0 => self.maker.unwrap_or_default().into(),
            2 => DEVICE,
            _ => 0xFFFF,
        }
    }

    /// Writes one byte: a command, or data after a command to program.
    pub fn write(&mut self, offset: usize, value: u8) {
        if self.maker.is_none() {
            return;
        }
        let index = self.index(offset);
        self.phase = match (self.phase, value) {
            (Phase::Program(left), _) => {
                // Only an erase sets bits.
                self.bytes[index] &= value;
                self.shows_status = true;
                match left {
                    0 | 1 => Phase::Ready,
                    _ => Phase::Program(left - 1),
                }
            }
            (_, 0xFF) => {
                self.shows_status = false;
                Phase::Ready
            }
            (_, 0x50) => Phase::Ready,
            (_, 0x90) => Phase::Identify,
            (Phase::Ready, 0x10) => Phase::ProgramSetup,
            (Phase::ProgramSetup, 0x10) => Phase::Program(2),
            (Phase::Ready, 0x20) => Phase::EraseSetup,
            (Phase::EraseSetup, 0xD0) => {
                let start = index & !(BLOCK - 1);
                self.bytes[start..start + BLOCK].fill(0xFF);
                self.shows_status = true;
                Phase::Ready
            }
            (phase, _) => phase,
        };
    }
}

impl Saved for Flash {
    fn save(&self, out: &mut Vec<u8>) {
        out.extend(&self.bytes);
        let (phase, left) = match self.phase {
            Phase::Ready => (0, 0),
            Phase::ProgramSetup => (1, 0),
            Phase::Program(left) => (2, left),
            Phase::EraseSetup => (3, 0),
            Phase::Identify => (4, 0),
        };
        out.extend([phase, left, self.shows_status.into()]);
    }

    fn load(&mut self, from: &mut Reader<'_>) -> Result<(), Error> {
        self.bytes = from.bytes(self.bytes.len())?.to_vec();
        let [phase, left] = from.array()?;
        ensure(left <= 2)?;
        self.phase = match phase {
            0 => Phase::Ready,
            1 => Phase::ProgramSetup,
            2 => Phase::Program(left),
            3 => Phase::EraseSetup,
            4 => Phase::Identify,
            _ => return Err(Error::InvalidState("it is damaged")),
        };
        self.shows_status = from.bool()?;
        // A ROM takes no commands, so nothing could end one.
        ensure(self.maker.is_some() || (self.phase == Phase::Ready && !self.shows_status))
    }
}

#[cfg(test)]
mod tests {
    use super::Flash;
    use crate::state::{Reader, Saved};

    const BLOCK: usize = 0x1_0000;

    fn words(flash: &mut Flash, offset: usize, words: &[u16]) {
        for word in words {
            let [high, low] = word.to_be_bytes();
            flash.write(offset, high);
            flash.write(offset + 1, low);
        }
    }

    fn zeros() -> Flash {
        Flash::new(vec![0; 4 * BLOCK], Some(0xB0))
    }

    #[test]
    fn programming_only_clears_bits() {
        let mut flash = zeros();
        words(&mut flash, 0, &[0x2020, 0xD0D0]);
        for value in [0xFF00, 0x0FF0] {
            words(&mut flash, 0x10, &[0x5050, 0x1010, value]);
        }
        words(&mut flash, 0x10, &[0x5050, 0xFFFF]);
        assert_eq!(flash.word(0x10), 0x0F00);
        assert_eq!(flash.word(0x12), 0xFFFF);
    }

    #[test]
    fn an_erase_fills_one_64_kb_block() {
        let mut flash = zeros();
        words(&mut flash, BLOCK + 6, &[0xFFFF, 0x5050, 0x2020, 0xD0D0]);
        words(&mut flash, BLOCK, &[0x5050, 0xFFFF]);
        assert!((BLOCK..2 * BLOCK).all(|offset| flash.byte(offset) == 0xFF));
        assert_eq!(flash.byte(BLOCK - 1), 0);
        assert_eq!(flash.byte(2 * BLOCK), 0);
    }

    #[test]
    fn after_an_erase_or_program_it_says_done_until_read_mode() {
        let mut flash = zeros();
        for command in [[0x2020, 0xD0D0], [0x1010, 0x1234]] {
            words(&mut flash, BLOCK, &command);
            assert_eq!(flash.word(0), 0xFFFF);
            assert_eq!(flash.byte(1), 0xFF);
            words(&mut flash, BLOCK, &[0x5050, 0xFFFF]);
            assert_eq!(flash.word(0), 0);
        }
    }

    #[test]
    fn identify_gives_maker_and_device() {
        let mut flash = zeros();
        words(&mut flash, 0, &[0x9090]);
        assert_eq!([0, 2, 4].map(|at| flash.word(at)), [0x00B0, 0x00B5, 0xFFFF]);
        assert_eq!([0, 1, 2, 3].map(|at| flash.byte(at)), [0xB0, 0, 0xB5, 0]);
        words(&mut flash, 0, &[0xFFFF]);
        assert_eq!(flash.word(0), 0);
    }

    #[test]
    fn a_command_out_of_order_does_nothing() {
        let mut flash = zeros();
        words(&mut flash, 0, &[0xD0D0, 0x1234, 0x2020, 0xFFFF, 0xD0D0]);
        assert_eq!(flash.word(0), 0);
        assert_eq!(flash.byte(BLOCK - 1), 0);
    }

    #[test]
    fn offsets_wrap() {
        let mut bytes = vec![0; BLOCK];
        bytes[5] = 7;
        assert_eq!(Flash::new(bytes, Some(0x89)).byte(BLOCK + 5), 7);
    }

    #[test]
    fn a_rom_is_never_in_the_middle_of_a_command() {
        let load = |commands: &[u8], maker| {
            let mut chip = Flash::new(vec![0x77; BLOCK], Some(0x89));
            for &command in commands {
                chip.write(0, command);
            }
            let mut state = Vec::new();
            chip.save(&mut state);
            Flash::new(vec![0; BLOCK], maker).load(&mut Reader::new(&state))
        };
        // Waiting for data, showing the codes, and showing the status.
        for commands in [&[0x10][..], &[0x90], &[0x20, 0xD0]] {
            assert!(load(commands, Some(0x89)).is_ok());
            assert!(load(commands, None).is_err());
        }
        assert!(load(&[], None).is_ok());
    }
}
