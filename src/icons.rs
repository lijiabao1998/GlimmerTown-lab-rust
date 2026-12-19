//! Small hand-pixelled symbols for the town ribbon. Each ink square spans
//! two screen pixels, with one pixel of clearance for a hard drop shadow.
use crate::{
    canvas::Canvas,
    catalog::{self, Class},
    game::{Action, Page},
    sim::Kind,
};

type Glyph = [&'static [u8; 10]; 10];

/// Draw inside [cx-11, cx+11) by [cy-11, cy+11) on a dark button.
pub fn icon(p: &mut Canvas, cx: i32, cy: i32, a: Action) {
    scaled(p, cx, cy, a, 20);
}

/// Compact ribbon artwork uses the same designs at 14 px, without
/// shrinking the pointer target. Distribute partial pixels across cells.
pub fn small(p: &mut Canvas, cx: i32, cy: i32, a: Action) {
    scaled(p, cx, cy, a, 14);
}

fn scaled(p: &mut Canvas, cx: i32, cy: i32, a: Action, extent: i32) {
    let g = glyph(a);
    let flip = matches!(a, Action::Redo | Action::List(1..));
    for shadow in [true, false] {
        for (j, row) in g.iter().enumerate() {
            for (i, &ink) in row.iter().enumerate() {
                if ink == b'.' {
                    continue;
                }
                let col = (if flip { 9 - i } else { i }) as i32;
                let row = j as i32;
                let pos = |v: i32| (v * extent + 5) / 10;
                let x = cx - extent / 2 + pos(col);
                let y = cy - extent / 2 + pos(row);
                let w = pos(col + 1) - pos(col);
                let h = pos(row + 1) - pos(row);
                if shadow {
                    p.rect(x + 1, y + 1, w, h, 0x0a1123);
                } else {
                    p.rect(
                        x,
                        y,
                        w,
                        h,
                        match ink {
                            b'W' => 0xfff7e3,
                            b'w' => 0xf1c897,
                            b'Y' => 0xffdf65,
                            b'O' => 0xf6a53a,
                            b'o' => 0xd57428,
                            b'R' => 0xf56a56,
                            b'r' => 0xb53f49,
                            b'P' => 0xffaba5,
                            b'T' => 0xbe7650,
                            b't' => 0x754739,
                            b'G' => 0x52c97a,
                            b'g' => 0x208862,
                            b'L' => 0xb4ef78,
                            b'C' => 0x91e7f6,
                            b'c' => 0x3cbdd3,
                            b'B' => 0x548be4,
                            b'b' => 0x36589e,
                            b'V' => 0xae8bf0,
                            b'v' => 0x7451b3,
                            b'S' => 0xbccde4,
                            b's' => 0x7183a1,
                            _ => 0x192442,
                        },
                    );
                }
            }
        }
    }
}

fn tool(k: Kind) -> Glyph {
    match k {
        Kind::Clear => BANG,
        Kind::Road => ROAD,
        Kind::Home => HOUSE,
        Kind::Shop => SHOP,
        Kind::Factory => FACTORY,
        Kind::Office => OFFICE,
        Kind::Tree => TREE,
        Kind::Park => PARK,
        Kind::Power => BOLT,
        Kind::Tower | Kind::Water => WATER,
        Kind::Dig => DIG,
        Kind::Fill | Kind::Grass => GRASS,
        Kind::Hill | Kind::Land => LAND,
        Kind::Raise => UP,
        Kind::Project(i) => match catalog::get(i).class {
            Class::Road => ROAD,
            Class::Utility | Class::Waste => TOOLS,
            Class::Transit => TRAM,
            Class::Power => BOLT,
            Class::Water => WATER,
            Class::Health => FIRSTAID,
            Class::Safety => SHIELD,
            Class::Education => BOOK,
            Class::Park => PARK,
            Class::Food | Class::Commerce => SHOP,
            Class::Industry => FACTORY,
            Class::Housing => HOUSE,
            Class::Office => OFFICE,
            Class::Culture => COUNCIL,
            Class::Tourism | Class::Decor => STAR,
        },
    }
}

fn glyph(a: Action) -> Glyph {
    use Action::*;
    match a {
        Open(Page::Stats) => CHART,
        Open(Page::Help) | Hints => HELP,
        Undo | Redo => UNDO,
        Open(Page::History) | Filter(1) => CLOCK,
        Sound => AUDIO,
        Open(Page::Slots) | Save(_) | Load(_) | Restore(_) | LabSave | Autosave => SAVE,
        Open(Page::Home) => HOUSE,
        Open(Page::Mayor) | ToggleMayor => BOT,
        Open(Page::New) | Demo => NEW,
        Open(Page::Layers) | Layer(_) => LAYERS,
        Ledger(2) => TRAM,
        Open(Page::Logistics) => FREIGHT,
        Open(Page::Observation) => SCOPE,
        Open(Page::Economy) => CASE,
        Ledger(0) | Open(Page::Ledger) | Follow(_) => PEOPLE,
        Ledger(1) | Alerts => BELL,
        Ledger(_) | Quality => TOOLS,
        Open(Page::Budget) | Loan | Repay | Tax(_) | Funds(_) => BAG,
        Open(Page::Achievements) | Open(Page::Challenge) | Prize(_) => CUP,
        Rotate | Random => ROTATE,
        Open(Page::Settings) | ApplySettings => GEAR,
        Open(Page::Goals) | Open(Page::Campaign) | PlayGoal | Priority => FLAG,
        Approve => TOOLS,
        Decline => CLOCK,
        Funding(_, 1..) => PLUS,
        Funding(..) => MINUS,
        Open(Page::Council) | Rule | Mandate => COUNCIL,
        Open(Page::Catalog) | Filter(0 | 3) => BOOK,
        Open(Page::Inspect) => MAG,
        Select(None) => HAND,
        Select(Some(k)) => tool(k),
        Favorite(_) | Filter(2) => STAR,
        Speed | Step | Continue | Start(_) | Open(Page::City) => PLAY,
        Open(Page::Disaster) | Disasters | Disaster(_) => BANG,
        Open(Page::More) => MORE,
        Zoom(1..) | Seed(1..) | Reserve(1..) | Target(1..) | Pace(1..) | Days(1..) => PLUS,
        Zoom(_) | Seed(_) | Reserve(_) | Target(_) | Pace(_) | Days(_) => MINUS,
        Night => MOON,
        List(_) | Back => BACK,
        Category(i) => [
            MAG, ROAD, HOUSE, FIRSTAID, OFFICE, STAR, COUNCIL, FACTORY, LAND,
        ]
        .get(i)
        .copied()
        .unwrap_or(BOOK),
        _ => MORE,
    }
}

const HAND: Glyph = [
    b"....Y.....",
    b"..Y.YO.Y..",
    b"..YOYOYO.Y",
    b"Y.YOYOYOYO",
    b"YOYYYYYYYO",
    b".OYYYYYYYw",
    b"..OYYYYYYO",
    b"...OYYYYOo",
    b"...oOOOOo.",
    b"....oooo..",
];

const FREIGHT: Glyph = [
    b"..........",
    b".BBBBB....",
    b".BCCCBSS..",
    b".BCCCBsCS.",
    b".BBBBBsCCS",
    b".BBBBBsSSY",
    b".SSSSSSSSS",
    b"..sWs..sWs",
    b"...s....s.",
    b"..........",
];

const SCOPE: Glyph = [
    b".......SS.",
    b".....BBSCs",
    b"...CCBBSCs",
    b"..BBCBS...",
    b".sBBS.....",
    b".s..WW....",
    b"...s..S...",
    b"..s....S..",
    b".s......S.",
    b"..........",
];

const CASE: Glyph = [
    b"..........",
    b"...SSSS...",
    b"...s..s...",
    b".RRRRRRRR.",
    b"RPPPPPPPPR",
    b"RrrrYYrrrR",
    b"rRRROORRRr",
    b"rRRRRRRRRr",
    b".rrrrrrrr.",
    b"..........",
];

const CHART: Glyph = [
    b"...BB.....",
    b"...CB.....",
    b"...CB.RR..",
    b"...CB.PR..",
    b"GG.CB.PR..",
    b"LG.CB.PR..",
    b"LG.CB.PR..",
    b"GG.Bb.Rr..",
    b"..........",
    b"SSSSSSSSS.",
];
const HELP: Glyph = [
    b"...CCCC...",
    b"..CBBBBB..",
    b".CBWWWWBb.",
    b".BBWBBWWb.",
    b"BBBbbWWBbb",
    b"BBBBWWBBbb",
    b".BBBWBBbb.",
    b".BBBWWBbb.",
    b"..BBbbbb..",
    b"...bbbb...",
];
const UNDO: Glyph = [
    b"..........",
    b"...C......",
    b"..CC......",
    b".CCCCCCC..",
    b"CCccccccc.",
    b".CCc...cc.",
    b"..Cc....c.",
    b"...c....c.",
    b".......cc.",
    b"..........",
];
const CLOCK: Glyph = [
    b"...SSSS...",
    b"..SWWWWS..",
    b".SWWIWWWS.",
    b"SWWWIWWWWS",
    b"SWWWIWWWWS",
    b"SWWWIbWWWS",
    b"SWWWWWbWWS",
    b".SWWWWWWS.",
    b"..SSWWSS..",
    b"...ssss...",
];
const AUDIO: Glyph = [
    b".....W....",
    b"....WW..C.",
    b"...WWS...C",
    b"WWWWWS.C.C",
    b"WSSSWS.C.C",
    b"WSSSWS.C.C",
    b"SSSSWS.C.C",
    b"...SSS...C",
    b"....Ss..C.",
    b".....s....",
];
const SAVE: Glyph = [
    b"CCCCCCCC..",
    b"CWWSSSSWB.",
    b"CWWSIIISBB",
    b"CWWSSSSWBB",
    b"CBBBBBBBBB",
    b"CBWWWWWWBB",
    b"CBWSSSSWBB",
    b"CBWWWWWWBB",
    b"bBWSSSSWBb",
    b"bbbbbbbbbb",
];
const HOUSE: Glyph = [
    b"....YY....",
    b"...YRR..T.",
    b"..YRRRR.T.",
    b".YRRrRRRR.",
    b"RRrwwwwrRR",
    b"..wWWwwt..",
    b"..wBWTBt..",
    b"..wCWTCt..",
    b"..wwwTTt..",
    b".GGGGGGGg.",
];
const BOT: Glyph = [
    b"....Y.....",
    b"....s.....",
    b"..SSSSSS..",
    b".SWWWWWWS.",
    b".WIIIIIIW.",
    b"RWIcIIcIWR",
    b"rWIIIIIIWr",
    b".SWWssWWS.",
    b"..ssssss..",
    b"...C..C...",
];
const NEW: Glyph = [
    b"....W.....",
    b"...WW.....",
    b"...WB...Y.",
    b".CCWB..YY.",
    b".BBWBB....",
    b".BCWB..LL.",
    b".BBWBB.LG.",
    b".BCWBGGGGG",
    b".BBWBB.LG.",
    b"sssss..GG.",
];
const LAYERS: Glyph = [
    b"....GG....",
    b"..GGLLGG..",
    b"GGLGLLLLgg",
    b"..GGGGgg..",
    b"BB..gg..BB",
    b".BCCCCCCB.",
    b"VV..bb..VV",
    b".VVVVVVVV.",
    b"...VVVV...",
    b"....vv....",
];
const TRAM: Glyph = [
    b"..SSSSSS..",
    b".sYSSSSYs.",
    b".CCBBBBBC.",
    b".CIIIIIIb.",
    b".CICIIIIB.",
    b".CBbbbbbb.",
    b".BWWBBWWb.",
    b".bYYYYYYb.",
    b"..I....I..",
    b".Ss....sS.",
];
const PEOPLE: Glyph = [
    b"..YY......",
    b".YYww..TT.",
    b".Ywwt.TTww",
    b"..tt..Twwt",
    b"...B...tt.",
    b".CCBBB.r..",
    b"CCBBBBRRR.",
    b"CBBBBbRRRr",
    b"BBbbBbRRrr",
    b"..........",
];
const BELL: Glyph = [
    b"....YY....",
    b"...YOOY...",
    b"..YWOoOO..",
    b"..YWYOoO..",
    b"..YWYOOo..",
    b"..YYOOOo..",
    b".YYOOOOOo.",
    b"YYOOOOOOoo",
    b"....tt....",
    b"....YY....",
];
const TOOLS: Glyph = [
    b"..SS....S.",
    b".SWS...SS.",
    b"..SS..SSS.",
    b"..sSSSSs..",
    b"...sSSs...",
    b"...SSSs...",
    b"..SSsSSs..",
    b".SSs..RRr.",
    b"SSs....RRr",
    b"s.......rr",
];
const BAG: Glyph = [
    b"..YYYYYY..",
    b"...YOYY...",
    b"..tttttt..",
    b"..YYtYYO..",
    b".YYtttYYO.",
    b"YYYtYYYOOO",
    b"YYYtttYYOO",
    b"YYYYtttYOO",
    b".YYtttYOO.",
    b"..OOOOOO..",
];
const CUP: Glyph = [
    b".YYYYYYYY.",
    b"YTYWYYOOtY",
    b"YtYWYYOOtY",
    b".YOYYYOOY.",
    b"..YYYYOO..",
    b"...YYOO...",
    b"....YO....",
    b"....YO....",
    b"..tttttt..",
    b".tYYYYYYt.",
];
const ROTATE: Glyph = [
    b"..CCCCC.C.",
    b".CC...CCC.",
    b"CC....CCC.",
    b"c....CCCC.",
    b"c.........",
    b".........c",
    b".CCCC....c",
    b".CCC....CC",
    b".CCC...CC.",
    b".C.CCCCC..",
];
const GEAR: Glyph = [
    b"....SS....",
    b".S.SSSS.S.",
    b".SSSWWSSS.",
    b"..SWssWS..",
    b"SSWs..sWSS",
    b"SSWs..sWSS",
    b"..SWssWS..",
    b".SSSWWSSS.",
    b".S.SSSS.S.",
    b"....ss....",
];
const FLAG: Glyph = [
    b".WWRRR....",
    b".WSRRRRRR.",
    b".WSRRRRRr.",
    b".WSPRRRRr.",
    b".WS..rrr..",
    b".WS.......",
    b".WS.......",
    b".WS.......",
    b"SSSS......",
    b"bbbbbbbb..",
];
const COUNCIL: Glyph = [
    b"....YY....",
    b"...YWWY...",
    b"..YWWWWY..",
    b"YYWWWWWWYY",
    b"tttttttttt",
    b".W.W..W.W.",
    b".S.W..W.S.",
    b".S.S..S.S.",
    b"WWWWWWWWWW",
    b"ssssssssss",
];
const STAR: Glyph = [
    b"....YY....",
    b"....YY....",
    b"...YYYY...",
    b"YYYYWYYYYY",
    b".OYWYYYYO.",
    b"..YYYYOO..",
    b"..YYOOYO..",
    b".YYO..OOO.",
    b".OO....OO.",
    b"..........",
];
const MAG: Glyph = [
    b"..CCCC....",
    b".CW..CB...",
    b"CW....CB..",
    b"C.....CB..",
    b"C.....CB..",
    b"CC...CC...",
    b".CCCCCb...",
    b"......tY..",
    b".......tY.",
    b"........tt",
];
const BANG: Glyph = [
    b".R..O.....",
    b".RO.O..RR.",
    b"..OYYOOR..",
    b"..YWWYYO..",
    b"ROYWwwYYOR",
    b".ROYWYYO..",
    b"..OYOOOR..",
    b".RO.O.ROR.",
    b"R...r...R.",
    b"..........",
];
const ROAD: Glyph = [
    b"...SsYsS..",
    b"...SsYsS..",
    b"..SssssS..",
    b"..SssYssS.",
    b"..SssYssS.",
    b".SssssssS.",
    b".SssYsssS.",
    b".SssYssssS",
    b"SssssssssS",
    b"SssYYssssS",
];
const SHOP: Glyph = [
    b".OOOOOOOO.",
    b".YYRRYYRR.",
    b"WwRRWWRRWw",
    b"SSrrSSrrSS",
    b".WIIIIIIw.",
    b".WCCBBICw.",
    b".WCBbBIBw.",
    b".WIIIIIBw.",
    b".WWwwwwww.",
    b"ssssssssss",
];
const FACTORY: Glyph = [
    b".......ss.",
    b"......SS..",
    b"..s...RR..",
    b"..S...WW..",
    b"..Y...RR..",
    b".YOO.YOO..",
    b"YOOOYOOOOO",
    b"Ttwwttwwtt",
    b"TtBBttBBtt",
    b"tttttttttt",
];
const OFFICE: Glyph = [
    b"...CCC....",
    b"...CBBb...",
    b"...CWBb...",
    b"...CBBb...",
    b"..CCWBBb..",
    b"..CCBBBb..",
    b".CCCWBWBb.",
    b".CCBBBBBb.",
    b".CCWBWWBb.",
    b"ssssssssss",
];
const TREE: Glyph = [
    b"....LL....",
    b"..LLLLGG..",
    b".LLLGGGGG.",
    b".LLGGGGGG.",
    b"LGGGGGGGgg",
    b"GGGGGGgggg",
    b".gggggggg.",
    b"....Tt....",
    b"....Tt....",
    b"..GGGGgg..",
];
const BOLT: Glyph = [
    b".....YYO..",
    b"....YYO...",
    b"...YYO....",
    b"..YYO.....",
    b".YYYYYYYY.",
    b"....YYYO..",
    b"....YYO...",
    b"...YYO....",
    b"..YO......",
    b".O........",
];
const WATER: Glyph = [
    b"....CC....",
    b"....CC....",
    b"...CCCB...",
    b"..CCCCBB..",
    b".CCWCCBBB.",
    b".CWWCCBBB.",
    b".CWCCBBBb.",
    b".CCCBBBbb.",
    b"..BBBbbb..",
    b"...bbbb...",
];
const LAND: Glyph = [
    b"..........",
    b"..GG......",
    b"..LGG.....",
    b".LLGG..LG.",
    b".LGgg.LGGg",
    b"LGGggLGggg",
    b"TTTTTTTTTT",
    b"tTttTttTtt",
    b"tttttttttt",
    b"..........",
];
const BOOK: Glyph = [
    b"..........",
    b"WWWW..wwww",
    b"WwwWWwwwwS",
    b"WTTwWWwTTS",
    b"WwwwWWwwwS",
    b"WTTwWWwTTS",
    b"WwwwWWwRwS",
    b"WSSSWWsRsS",
    b"VvvvSSvvvV",
    b"....vv....",
];
const PLAY: Glyph = [
    b"..........",
    b"WW...WW...",
    b"WWW..WWW..",
    b"WWWW.WWWW.",
    b"WWWWWWWWWW",
    b"WWWWWWWWWW",
    b"WWWW.WWWW.",
    b"WWW..WWW..",
    b"WW...WW...",
    b"..........",
];
const PLUS: Glyph = [
    b"..........",
    b"....WW....",
    b"....WW....",
    b"....WW....",
    b".WWWWWWWW.",
    b".WWWWWWWW.",
    b"....WW....",
    b"....WW....",
    b"....WW....",
    b"..........",
];
const MINUS: Glyph = [
    b"..........",
    b"..........",
    b"..........",
    b"..........",
    b".WWWWWWWW.",
    b".WWWWWWWW.",
    b"..........",
    b"..........",
    b"..........",
    b"..........",
];
const MORE: Glyph = [
    b"..........",
    b"..........",
    b"..........",
    b"..........",
    b"WW..WW..WW",
    b"WW..WW..WW",
    b"..........",
    b"..........",
    b"..........",
    b"..........",
];
const MOON: Glyph = [
    b"...YYY....",
    b"..YY......",
    b".YY....W..",
    b"YYY...WWW.",
    b"YYY....W..",
    b"YYO.......",
    b"YYYO....Y.",
    b".YYYYOOYY.",
    b"..YYYYYO..",
    b"...OOO....",
];
const BACK: Glyph = [
    b"..........",
    b"...C......",
    b"..CC......",
    b".CC.......",
    b"CCCCCCCCC.",
    b"CCCCCCCCC.",
    b".CC.......",
    b"..CC......",
    b"...C......",
    b"..........",
];
const FIRSTAID: Glyph = [
    b"..........",
    b"...WWWW...",
    b"...WRRW...",
    b"WWWWRRWWWW",
    b"WRRRRRRRRW",
    b"WRRRRRRRRW",
    b"WWWWRRWWWW",
    b"...WRRW...",
    b"...WWWW...",
    b"..........",
];
const SHIELD: Glyph = [
    b"....YY....",
    b"..YYBBYY..",
    b"YYBBBBBBYY",
    b"YBBCWWBBBY",
    b"YBBWWWWBBY",
    b"YBBCWWBBBY",
    b".YBBBBBBY.",
    b"..YBBBBY..",
    b"...YbbY...",
    b"....YY....",
];
const PARK: Glyph = [
    b"..LLL.....",
    b".LLLGG....",
    b"LLLGGg....",
    b"LGGGgg....",
    b".gggg..W..",
    b"..T..TTTTT",
    b"..T..ttttt",
    b"..T.TTTTTT",
    b"..T..t..t.",
    b"GGGGGGgggg",
];
const GRASS: Glyph = [
    b"..........",
    b"......LL..",
    b"..G..LG...",
    b"..LG.G..L.",
    b".L.GGG.LG.",
    b"..GGGgGG..",
    b"...GGgG...",
    b"LLLGGGGLLL",
    b"GGGGGGGGGG",
    b"gggggggggg",
];
const UP: Glyph = [
    b"....GG....",
    b"...GLLG...",
    b"..GLLLLG..",
    b".GLLLLLLG.",
    b"GGGGLLGGGG",
    b"...GLLG...",
    b"...GGGG...",
    b"LLLGGGGLLL",
    b"GGGGGGGGGG",
    b"TtTtTtTtTt",
];
const DIG: Glyph = [
    b".......SS.",
    b"......S.SS",
    b"......tSS.",
    b".....T....",
    b"...ST.....",
    b"..SSSs....",
    b".SSSSs....",
    b".SSss.....",
    b"CCBBCCBBCC",
    b"BBbbBBbbBB",
];

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn command_icons_have_unique_silhouettes_and_stay_inside_buttons() {
        let common = [
            Open(Page::Stats),
            Open(Page::Help),
            Undo,
            Redo,
            Open(Page::History),
            Sound,
            Open(Page::Slots),
            Open(Page::Home),
            Open(Page::Mayor),
            Open(Page::New),
            Open(Page::Layers),
            Ledger(2),
            Ledger(0),
            Ledger(1),
            Ledger(3),
            Open(Page::Budget),
            Open(Page::Achievements),
            Rotate,
            Open(Page::Settings),
            Open(Page::Goals),
            Open(Page::Council),
            Open(Page::Logistics),
            Open(Page::Observation),
            Open(Page::Economy),
            Select(None),
        ];
        for compact in [false, true] {
            let mut seen = std::collections::HashSet::new();
            for action in common {
                let mut p = Canvas::new(32, 32);
                let bounds = if compact {
                    small(&mut p, 16, 16, action);
                    9..24
                } else {
                    icon(&mut p, 16, 16, action);
                    5..27
                };
                for (i, &color) in p.rgb.iter().enumerate() {
                    if color != 0 {
                        assert!(bounds.contains(&(i % 32)) && bounds.contains(&(i / 32)));
                    }
                }
                assert!(p.rgb.iter().any(|&c| c != 0));
                assert!(seen.insert(p.rgb), "{action:?}");
            }
        }
    }
}
