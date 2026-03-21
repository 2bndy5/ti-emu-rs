use crate::KeyboardScan;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// TI keyboard register block representation.
pub struct KeyboardRegisters {
    /// Active-low row select mask.
    pub row_select_mask: u16,

    /// Per-row pressed column masks.
    pub pressed_columns_by_row: [u8; 10],

    /// ON-key pressed status.
    pub on_key_pressed: bool,
}

impl KeyboardRegisters {
    const ROW_MASK_HIGH_OFFSET: u32 = 0x00;
    const ROW_MASK_LOW_OFFSET: u32 = 0x01;
    const STATUS_OFFSET: u32 = 0x02;
    const COLUMN_MASK_OFFSET: u32 = 0x03;

    /// Creates keyboard registers initialized to TI defaults.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            row_select_mask: 0x03ff,
            pressed_columns_by_row: [0; 10],
            on_key_pressed: false,
        }
    }

    pub(crate) fn update_from_scan(&mut self, scan: KeyboardScan, on_key_pressed: bool) {
        self.pressed_columns_by_row = scan.rows();
        self.on_key_pressed = on_key_pressed;
    }

    fn column_mask(&self) -> u8 {
        let mut active = 0_u8;
        let mut row = 0;

        while row < self.pressed_columns_by_row.len() {
            if (self.row_select_mask & (1_u16 << row)) == 0 {
                active |= self.pressed_columns_by_row[row];
            }

            row += 1;
        }

        !active
    }

    pub(crate) fn read(&self, offset: u32) -> Option<u8> {
        match offset {
            Self::ROW_MASK_HIGH_OFFSET => Some((self.row_select_mask >> 8) as u8),
            Self::ROW_MASK_LOW_OFFSET => Some((self.row_select_mask & 0x00ff) as u8),
            Self::STATUS_OFFSET => Some(0x14 | ((u8::from(!self.on_key_pressed)) << 1)),
            Self::COLUMN_MASK_OFFSET => Some(self.column_mask()),
            _ => None,
        }
    }

    pub(crate) fn write(&mut self, offset: u32, value: u8) -> bool {
        match offset {
            Self::ROW_MASK_HIGH_OFFSET => {
                self.row_select_mask =
                    (((u16::from(value)) << 8) | (self.row_select_mask & 0x00ff)) & 0x03ff
            }
            Self::ROW_MASK_LOW_OFFSET => {
                self.row_select_mask = ((self.row_select_mask & 0xff00) | u16::from(value)) & 0x03ff
            }
            _ => return false,
        }

        true
    }
}
