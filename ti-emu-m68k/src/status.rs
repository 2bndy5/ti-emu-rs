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
    /// The hand of the TI-92 Plus and Voyage 200, for the next key.
    Hand,
}

/// The height of the status line.
const ROWS: usize = 6;

/// How a system shows a modifier.
type Mark = (Modifier, [&'static str; ROWS]);

/// Where a system draws its marks, and how they look.
struct Marks {
    /// The width of the screen, which tells the models apart.
    screen: usize,
    left: usize,
    width: usize,
    pictures: &'static [Mark],
}

/// TI's, on both TI-89 models.
const TI: [Mark; 6] = [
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
];

/// TI's hand, on the wide models.
const TI_HAND: Mark = (
    Modifier::Hand,
    [
        "",
        "                 ###",
        "                    #",
        "                 ## #",
        "                # # #",
        "                 ###",
    ],
);

/// PedroM's, on all models.
const PEDROM: [Mark; 6] = [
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
];

/// The wide models have no alpha, so TI's system shows no mark for it there.
const SYSTEMS: [Marks; 4] = [
    Marks {
        screen: 160,
        left: 34,
        width: 16,
        pictures: &TI,
    },
    Marks {
        screen: 160,
        left: 41,
        width: 20,
        pictures: &PEDROM,
    },
    Marks {
        screen: 240,
        left: 47,
        width: 22,
        pictures: &[TI[0], TI[1], TI[2], TI_HAND],
    },
    Marks {
        screen: 240,
        left: 41,
        width: 20,
        pictures: &PEDROM,
    },
];

/// Where TI's systems say that they work, for the width of the screen: the first column, and how
/// many of them the mark has.
const BUSY_PLACES: [(usize, usize, usize); 2] = [(160, 139, 21), (240, 220, 20)];
const BUSY: [&str; ROWS] = [
    "#####################",
    "###  ## # ##  # # ###",
    "### # # # # ### # ###",
    "###  ## # ## ### ####",
    "### # # # ### ## ####",
    "###  ##   #  ### ####",
];

/// Whether the status line shows this there.
fn shows(screen: &DisplayBuffer, left: usize, width: usize, picture: &[&str; ROWS]) -> bool {
    let geometry = screen.geometry();
    let Some(top) = geometry.height.checked_sub(ROWS) else {
        return false;
    };
    picture.iter().enumerate().all(|(row, line)| {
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
    let width = screen.geometry().width;
    let mut systems = SYSTEMS.iter().filter(|marks| marks.screen == width);
    systems.find_map(|marks| {
        let mut pictures = marks.pictures.iter();
        pictures
            .find(|(_, picture)| shows(screen, marks.left, marks.width, picture))
            .map(|&(modifier, _)| modifier)
    })
}

/// Whether the system says that it works.
pub(crate) fn is_busy(screen: &DisplayBuffer) -> bool {
    BUSY_PLACES.iter().any(|&(screen_width, left, width)| {
        screen.geometry().width == screen_width && shows(screen, left, width, &BUSY)
    })
}
