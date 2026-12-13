//! Hand-drawn 16x16 pixel-art item icons. Each map lists fills only; the dark outline is added
//! automatically around every shape, which gives them the chunky outlined look.

use crate::data::ItemId;
use macroquad::prelude::*;

fn pal(c: u8) -> Option<Color> {
    let (r, g, b) = match c {
        b'k' => (0.10, 0.07, 0.12),
        b'w' => (0.96, 0.94, 0.88),
        b'l' => (0.76, 0.78, 0.84),
        b'g' => (0.52, 0.54, 0.60),
        b'd' => (0.32, 0.33, 0.38),
        b'y' => (0.99, 0.81, 0.27),
        b'f' => (1.00, 0.96, 0.62),
        b'o' => (0.86, 0.50, 0.16),
        b'b' => (0.58, 0.35, 0.17),
        b'n' => (0.36, 0.21, 0.11),
        b't' => (0.88, 0.70, 0.44),
        b's' => (0.98, 0.88, 0.72),
        b'r' => (0.86, 0.20, 0.22),
        b'm' => (0.55, 0.10, 0.16),
        b'p' => (0.98, 0.52, 0.60),
        b'G' => (0.45, 0.85, 0.35),
        b'h' => (0.20, 0.46, 0.22),
        b'c' => (0.50, 0.88, 0.92),
        b'e' => (0.20, 0.55, 0.58),
        b'B' => (0.27, 0.47, 0.85),
        b'v' => (0.52, 0.28, 0.72),
        b'V' => (0.80, 0.62, 0.96),
        _ => return None,
    };
    Some(Color::new(r, g, b, 1.0))
}

const SWORD: [&str; 14] = [
    ".............XX.",
    "............XYX.",
    "...........XYX..",
    "..........XYX...",
    ".........XYX....",
    "........XYX.....",
    ".......XYX......",
    "..Z...XYX.......",
    "...Z.XYX........",
    "....ZZX.........",
    "....HZZ.........",
    "...H...Z........",
    "..H.............",
    ".P..............",
];

const VEST: [&str; 10] = [
    "................",
    "....AA....AA....",
    "...ABBA..ABBA...",
    "..ABBBBAABBBBA..",
    "..ABBBBBBBBBBA..",
    "...ABBBCBBBBA...",
    "...ABBBBBBBBA...",
    "...ABBBCBBBBA...",
    "...ABBBBBBBBA...",
    "...AAAAAAAAAA...",
];

fn subst(map: &[&str], from: &str, to: &str) -> Vec<String> {
    map.iter()
        .map(|row| row.chars().map(|c| from.find(c).map(|i| to.as_bytes()[i] as char).unwrap_or(c)).collect())
        .collect()
}

fn art(id: ItemId) -> Vec<String> {
    use ItemId::*;
    let raw: &[&str] = match id {
        StaleBread => &[
            "", "", "", "",
            "......oooo......",
            "....oottttoo....",
            "...ottnttnttto..",
            "..otttnttnttnto.",
            "..ottttttttttto.",
            "..oottttttttoo..",
            "...ooooooooooo..",
        ],
        EmberFig => &[
            "",
            "........h.......",
            ".......hG.......",
            "......GhGG......",
            ".....mrrrr......",
            "....mrrrfrr.....",
            "...mrrrrrfrr....",
            "...mrrorrrrr....",
            "...mrrrrorrr....",
            "...mmrrrrrrr....",
            "....mmrrrrr.....",
            ".....mmmmr......",
        ],
        DriedMeat => &[
            "",
            "....mmm.........",
            "...mrrrm........",
            "...mrpprm.......",
            "....mrrprmm.....",
            ".....mrrrprm....",
            "......mmrrprm...",
            ".......mrrrrm...",
            "........mmrwm...",
            ".........mwwm...",
            "..........ww....",
        ],
        TravelRation => &[
            "", "", "",
            "...tttttttttt...",
            "..tssssbsssssst.",
            "..tssssbsssssst.",
            "..tbbbbbbbbbbbt.",
            "..tssssbsssssst.",
            "..tssssbsssssst.",
            "...tttttttttt...",
        ],
        Honeycomb => &[
            "", "",
            ".....oooooo.....",
            "....oyyoyyoo....",
            "...oyfyoyfyoo...",
            "...oyyoyyoyyo...",
            "...ooyyoyyoyo...",
            "....oyfyoyyo....",
            ".....ooyyoo.....",
            ".......oo.......",
        ],
        Glowcap => &[
            "", "",
            ".....cccccc.....",
            "...cccwcccccc...",
            "..ccwwcccccwcc..",
            "..cccccccwwccc..",
            "..eeeeeeeeeeee..",
            "......ssss......",
            "......ssss......",
            ".....ssssss.....",
        ],
        SilverOre => &[
            "", "", "",
            ".....ddddd......",
            "...ddgggggdd....",
            "..dgglwglggdd...",
            "..dggwlggglgd...",
            "..dgggglwgggd...",
            "...ddgggggdd....",
            ".....dddddd.....",
        ],
        Garnet => &[
            "", "",
            ".....mmmmmm.....",
            "....mrrprrrm....",
            "...mrrpwprrrm...",
            "...mmrrrrrrmm...",
            "....mmrrrrmm....",
            ".....mmrrmm.....",
            "......mmmm......",
            ".......mm.......",
        ],
        DrownedPearl => &[
            "", "",
            "......eeee......",
            "....eeccccee....",
            "...ecwwccccce...",
            "...ecwcccccce...",
            "...ecccccccce...",
            "...eccccccece...",
            "....eeccccee....",
            "......eeee......",
        ],
        BoneDice => &[
            "", "",
            "...wwwwwwwww....",
            "...wkwwwwwkwl...",
            "...wwwwwwwwwl...",
            "...wwwwkwwwwl...",
            "...wwwwwwwwwl...",
            "...wkwwwwwkwl...",
            "...wwwwwwwwwl...",
            "....llllllll....",
        ],
        Locket => &[
            "......y.........",
            ".....y.y........",
            "....y...y.......",
            "....y...y.......",
            ".....y.y........",
            "...oo.y.oo......",
            "..oyyoyoyyo.....",
            "..oyfyyyyyo.....",
            "..oyyyryyyo.....",
            "...oyyyyyo......",
            "....oyyyo.......",
            ".....oyo........",
            "......o.........",
        ],
        GildedIdol => &[
            "",
            ".....oooooo.....",
            "....oyyyyyyo....",
            "....oyryyryo....",
            "....oyyyyyyo....",
            ".....oyooyo.....",
            "...ooyyyyyyoo...",
            "..oyyyyfyyyyyo..",
            "..oyyyyyyyyyyo..",
            "...oyyyyyyyyo...",
            "....oyyyyyyo....",
            "...oooooooooo...",
        ],
        WhisperTome => &[
            "", "",
            "...vvvvvvvvv....",
            "..vVVVVVVVVvw...",
            "..vVvvvvvvVvw...",
            "..vVvyyyyvVvw...",
            "..vVvvvvvvVvw...",
            "..vVVVVVVVVvw...",
            "..vVVVVVVVVvw...",
            "..vvvvvvvvvvw...",
            "...wwwwwwwwww...",
        ],
        WardenCore => &[
            "", "",
            "......dddd......",
            "....ddooood.....",
            "...doffffood....",
            "...dofwffood....",
            "...dofffffod....",
            "...doofffood....",
            "....ddoooodd....",
            "......dddd......",
        ],
        MatriarchHeart => &[
            "",
            "...hh....hh.....",
            "..hGGh..hGGh....",
            ".hGcGGhhGGGGh...",
            ".hGGGGGGGGGGh...",
            ".hGGGGGhGGGGh...",
            "..hGGGhGGGGh....",
            "...hGGGhGGh.....",
            "....hGGGGh......",
            ".....hGGh.......",
            "......hh........",
        ],
        DrownedCrown => &[
            "", "", "",
            "..y....y....y...",
            "..yy..yyy..yy...",
            "..yyyyyyyyyyy...",
            "..yeyyyByyyey...",
            "..yyyyyyyyyyy...",
            "..ooooooooooo...",
            "....e.....ee....",
        ],
        Torch => &[
            "",
            "......f.........",
            ".....ffo........",
            "....fyfoo.......",
            "....oyyyo.......",
            ".....ooo........",
            ".....ddd........",
            "......b.........",
            "......b.........",
            "......n.........",
            "......b.........",
            "......n.........",
        ],
        SporeMask => &[
            "", "",
            "....wwwwwwww....",
            "...wwwwwwwwww...",
            "..wweewwwweeww..",
            "..weccewwecceww.",
            "..wweewwwweeww..",
            "...wwwwwwwwww...",
            "....wwgddgww....",
            ".....wgddgw.....",
            "......gddg......",
            "......dddd......",
        ],
        Rope => &[
            "", "",
            ".....tttttt.....",
            "...ttoooooott...",
            "..toottttttoot..",
            "..tot......tot..",
            "..tot......tot..",
            "..toottttttoot..",
            "...ttoooooott...",
            ".....tttttt.o...",
            ".............o..",
        ],
        Lockpick => &[
            "",
            "..........lll...",
            ".........l...l..",
            ".........l...l..",
            "..........lll...",
            ".........l......",
            "........l.......",
            ".......l........",
            "......l.........",
            ".....l.l........",
            "....l...........",
            "...ll...........",
        ],
        Draught => &[
            "",
            "......nn........",
            "......tt........",
            ".....l..l.......",
            ".....l..l.......",
            "....l....l......",
            "...lrrrrrrl.....",
            "..lrrprrrrrl....",
            "..lrrrrrrrrl....",
            "..lmrrrrrrml....",
            "...lmmmmmml.....",
            "....llllll......",
        ],
        RustedSword => return subst(&SWORD, "XYZHP", "otnbn"),
        IronSword => return subst(&SWORD, "XYZHP", "lwgby"),
        CursedBlade => return subst(&SWORD, "XYZHP", "vVmnr"),
        WarAxe => &[
            "",
            ".........ll.....",
            "........lwll....",
            ".......lwlgll...",
            "......bbllggl...",
            ".....b..lgggl...",
            "....b....lgl....",
            "...b......l.....",
            "..b.............",
            ".b..............",
        ],
        FurCloak => &[
            "",
            "....wwwwwwww....",
            "...wwlwwwwlww...",
            "...wwwwyywwww...",
            "...BBBBBBBBBB...",
            "..BBBeBBBBeBBB..",
            "..BBBeBBBBeBBB..",
            "..BBeBBBBBBeBB..",
            ".BBBeBBBBBBeBBB.",
            ".BBeBBBBBBBBeBB.",
            ".BBeBBBBBBBBeBB.",
            ".BBBBBBBBBBBBBB.",
            "..ww.ww.ww.ww...",
        ],
        CinderBoots => &[
            "",
            "....nnnnn.......",
            "....nbbbn.......",
            "....nbbbn.......",
            "....nbbbn.......",
            "....yyyyy.......",
            "....nbbbn.......",
            "....nbbbbnnn....",
            "....nbbbbbbbn...",
            "....nbbbbbbbbn..",
            "....ddddddddddd.",
            "....ooroorooro..",
        ],
        ProbingPole => &[
            "..............l.",
            ".............lg.",
            "............bg..",
            "...........bn...",
            "..........bn....",
            ".........bn.....",
            "........tn......",
            ".......tt.......",
            "......bn........",
            ".....bn.........",
            "....bn..........",
            "...bn...........",
            "..bn............",
            ".nn.............",
        ],
        FrostLily => &[
            "",
            ".......w........",
            "......wcw.......",
            "...w..wcw..w....",
            "...wcwwcwwcw....",
            "....wccfccw.....",
            ".....cfyfc......",
            "....wccfccw.....",
            ".....wwhww......",
            ".......h........",
            ".....G.h........",
            "......Gh.G......",
            ".......hG.......",
            ".......h........",
        ],
        Obsidian => &[
            "",
            ".........d......",
            "........dvd.....",
            ".......ddVd.....",
            "......dddvdd....",
            ".....ddVddddd...",
            ".....dvddddvd...",
            "....ddddddVdd...",
            "....dVdddddddd..",
            "...dddddvdddd...",
            "....dddddddd....",
            ".....dddddd.....",
        ],
        JadeIdol => &[
            "",
            "......GGGG......",
            ".....GhGGhG.....",
            ".....GGGGGG.....",
            "......GrrG......",
            ".......r.r......",
            ".....GGGGGG.....",
            "....GGhhhhGG....",
            "...GhGGGGGGhG...",
            "...GGhhhhhhGG...",
            "....GGGGGGGG....",
            "...yyyyyyyyyy...",
            "...oooooooooo...",
        ],
        RimeHeart => &[
            "", "",
            "...ccc....ccc...",
            "..cwwcc..cccBc..",
            ".cwwcccccccccBc.",
            ".cwcccccccccccB.",
            ".ccccccccccccBB.",
            "..cccccccccccB..",
            "...cccccccccB...",
            "....ccccccBB....",
            ".....cccccB.....",
            "......ccB.......",
            ".......B........",
        ],
        SlagCore => &[
            "", "",
            ".....dddddd.....",
            "...ddddyoddddd..",
            "..ddoodddyddddd.",
            "..dddyoodddoodd.",
            ".ddddddyyodddod.",
            ".dooddddoyddddd.",
            ".ddyoodddddoodd.",
            "..dddyodddyddd..",
            "..ddddddoodddd..",
            "....ddddddddd...",
        ],
        SerpentEye => &[
            "", "", "",
            ".....hhhhhh.....",
            "...hhGGGGGGhh...",
            "..hGGGGfGGGGGh..",
            ".hGGGGGfGGGGGGh.",
            ".hGGGGGfGGGGGGh.",
            "..hGGGGfGGGGGh..",
            "...hhGGGGGGhh...",
            ".....hhhhhh.....",
        ],
        LeatherJerkin => return subst(&VEST, "ABC", "nbt"),
        ChainShirt => return subst(&VEST, "ABC", "dlg"),
        WardenPlate => return subst(&VEST, "ABC", "dgo"),
    };
    raw.iter().map(|s| s.to_string()).collect()
}

/// Rasterise an icon: fills from the map, then a dark outline on every empty pixel touching one.
pub fn image(id: ItemId) -> Image {
    let rows = art(id);
    let mut px = [[None::<Color>; 16]; 16];
    // centre the art vertically
    let top = (16usize.saturating_sub(rows.len())) / 2;
    for (j, row) in rows.iter().enumerate() {
        for (i, c) in row.bytes().enumerate().take(16) {
            if top + j < 16 {
                px[top + j][i] = pal(c);
            }
        }
    }
    let mut img = Image::gen_image_color(16, 16, Color::new(0.0, 0.0, 0.0, 0.0));
    let outline = pal(b'k').unwrap();
    for y in 0..16 {
        for x in 0..16 {
            let c = match px[y][x] {
                Some(c) => Some(c),
                None => {
                    let near = [(0i32, 1i32), (0, -1), (1, 0), (-1, 0)].iter().any(|(dx, dy)| {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        (0..16).contains(&nx) && (0..16).contains(&ny) && px[ny as usize][nx as usize].map(|c| c != outline).unwrap_or(false)
                    });
                    if near {
                        Some(outline)
                    } else {
                        None
                    }
                }
            };
            if let Some(c) = c {
                img.set_pixel(x as u32, y as u32, c);
            }
        }
    }
    img
}

pub const ALL: [ItemId; 37] = {
    use ItemId::*;
    [
        StaleBread, EmberFig, DriedMeat, TravelRation, Honeycomb, Glowcap, SilverOre, Garnet, DrownedPearl, BoneDice, Locket, GildedIdol, WhisperTome, WardenCore,
        MatriarchHeart, DrownedCrown, RustedSword, IronSword, WarAxe, CursedBlade, LeatherJerkin, ChainShirt, WardenPlate, Torch, SporeMask, Rope, Lockpick, Draught,
        FurCloak, CinderBoots, ProbingPole, FrostLily, Obsidian, JadeIdol, RimeHeart, SlagCore, SerpentEye,
    ]
};

/// One nearest-filtered texture per item, indexed by `ItemId as usize`.
pub fn textures() -> Vec<Texture2D> {
    let mut v: Vec<(usize, Texture2D)> = ALL
        .iter()
        .map(|id| {
            let t = Texture2D::from_image(&image(*id));
            t.set_filter(FilterMode::Nearest);
            (*id as usize, t)
        })
        .collect();
    v.sort_by_key(|(i, _)| *i);
    v.into_iter().map(|(_, t)| t).collect()
}

#[cfg(test)]
mod tests {
    /// `LB_ICON_DUMP=path cargo test icons` writes every icon as raw RGBA (16x16 each, in order).
    #[test]
    fn icons_rasterise() {
        let mut out = vec![];
        for id in super::ALL {
            let img = super::image(id);
            assert!(img.bytes.chunks(4).any(|p| p[3] > 0), "{id:?} is empty");
            out.extend_from_slice(&img.bytes);
        }
        if let Ok(p) = std::env::var("LB_ICON_DUMP") {
            std::fs::write(p, out).unwrap();
        }
    }
}
