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

/// Finds the mark of a modifier. Only the TI-89's systems are known.
pub(crate) fn modifier(screen: &DisplayBuffer) -> Option<Modifier> {
    if screen.geometry().width != 160 {
        return None;
    }
    let top = screen.geometry().height.checked_sub(ROWS)?;
    SYSTEMS.iter().find_map(|marks| {
        let looks_like = |picture: &[&str; ROWS]| {
            picture.iter().enumerate().all(|(row, line)| {
                (0..marks.width).all(|column| {
                    let is_dark = screen
                        .get_pixel(marks.left + column, top + row)
                        .is_some_and(|pixel| pixel != 0);
                    is_dark == (line.as_bytes().get(column) == Some(&b'#'))
                })
            })
        };
        let mut pictures = marks.pictures.iter();
        pictures
            .find(|(_, picture)| looks_like(picture))
            .map(|&(modifier, _)| modifier)
    })
}
