//! What the system's status line says.

use crate::display::DisplayBuffer;

/// A key that changes what the next key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modifier {
    /// 2nd, for the next key.
    Second,
    /// The diamond, for the next key.
    Diamond,
    /// Shift, for the next key.
    Shift,
    /// The next key types a small letter.
    Alpha,
    /// All keys type small letters, until alpha is pressed.
    AlphaLock,
    /// All keys type capital letters, until alpha is pressed.
    CapitalLock,
}

/// The height of the status line.
const ROWS: usize = 6;

/// Where a system draws its marks, and how they look.
struct Marks {
    left: usize,
    width: usize,
    pictures: [(Modifier, [&'static str; ROWS]); 6],
}

const SYSTEMS: [Marks; 2] = [
    // TI's, on both TI-89 models
    Marks {
        left: 34,
        width: 16,
        pictures: [
            (
                Modifier::Second,
                [
                    "",
                    "   ##  #  # ##",
                    "     # ## # # #",
                    "    #  #### # #",
                    "   #   # ## # #",
                    "   ### #  # ##",
                ],
            ),
            (
                Modifier::Diamond,
                [
                    "",
                    "           #",
                    "          ###",
                    "         #####",
                    "          ###",
                    "           #",
                ],
            ),
            (
                Modifier::Shift,
                ["", "     #", "    ###", "   #####", "    ###", "    ###"],
            ),
            (
                Modifier::Alpha,
                [
                    "",
                    "",
                    "        ##",
                    "       # #",
                    "       # #",
                    "        ##",
                ],
            ),
            (
                Modifier::AlphaLock,
                [
                    "",
                    "################",
                    "########  ######",
                    "####### # ######",
                    "####### # ######",
                    "########  ######",
                ],
            ),
            (
                Modifier::CapitalLock,
                [
                    "",
                    "######## #######",
                    "####### # ######",
                    "#######   ######",
                    "####### # ######",
                    "####### # ######",
                ],
            ),
        ],
    },
    // PedroM's
    Marks {
        left: 41,
        width: 20,
        pictures: [
            (
                Modifier::Second,
                [
                    "  ##  #  # ##",
                    "    # ## # # #",
                    "   #  #### # #",
                    "  #   # ## # #",
                    "  ### #  # ##",
                    "",
                ],
            ),
            (
                Modifier::Diamond,
                [
                    "  ##  ##  ##",
                    "    # # # # #",
                    "   #  ##  # #",
                    "    # # # # #",
                    "  ##  # # ##",
                    "",
                ],
            ),
            (
                Modifier::Shift,
                [
                    " ## # # # ### ###",
                    "#   # # # #    #",
                    " #  ### # ##   #",
                    "  # # # # #    #",
                    "##  # # # #    #",
                    "",
                ],
            ),
            (
                Modifier::Alpha,
                [
                    " #  #   ##  # #  #",
                    "# # #   # # # # # #",
                    "### #   ##  ### ###",
                    "# # #   #   # # # #",
                    "# # ### #   # # # #",
                    "",
                ],
            ),
            (
                Modifier::AlphaLock,
                [
                    " #  #   ###  ## #  #",
                    "# # #   # # #   # #",
                    "### #   # # #   ##",
                    "# # #   # # #   # #",
                    "# # ### ###  ## #  #",
                    "",
                ],
            ),
            (
                Modifier::CapitalLock,
                [
                    " ##  #  #    ## #  #",
                    "#   # # #   #   # #",
                    " #  ### #   #   ##",
                    "  # # # #   #   # #",
                    "##  # # ###  ## #  #",
                    "",
                ],
            ),
        ],
    },
];

/// Where TI's systems say that they work, and how that looks.
const BUSY_LEFT: usize = 139;
const BUSY_WIDTH: usize = 21;
const BUSY: [&str; ROWS] = [
    "#####################",
    "###  ## # ##  # # ###",
    "### # # # # ### # ###",
    "###  ## # ## ### ####",
    "### # # # ### ## ####",
    "###  ##   #  ### ####",
];

/// Whether the status line shows this there. Only the TI-89's systems are known.
fn shows(screen: &DisplayBuffer, left: usize, width: usize, picture: &[&str; ROWS]) -> bool {
    let geometry = screen.geometry();
    let Some(top) = geometry.height.checked_sub(ROWS) else {
        return false;
    };
    geometry.width == 160
        && picture.iter().enumerate().all(|(row, line)| {
            (0..width).all(|column| {
                let is_dark = screen
                    .get_pixel(left + column, top + row)
                    .is_some_and(|pixel| pixel != 0);
                is_dark == (line.as_bytes().get(column) == Some(&b'#'))
            })
        })
}

/// Finds the mark of a modifier.
pub(crate) fn modifier(screen: &DisplayBuffer) -> Option<Modifier> {
    SYSTEMS.iter().find_map(|marks| {
        let mut pictures = marks.pictures.iter();
        pictures
            .find(|(_, picture)| shows(screen, marks.left, marks.width, picture))
            .map(|&(modifier, _)| modifier)
    })
}

/// Whether the system says that it works.
pub(crate) fn is_busy(screen: &DisplayBuffer) -> bool {
    shows(screen, BUSY_LEFT, BUSY_WIDTH, &BUSY)
}
