//! GVR2: standard padded Base64 of one zlib stream containing UTF-8 State JSON.
//! User preferences, slot paths and the machine-specific camera are not in State.
//! This format is for the Rust edition. Reading a Lab v1 file uses its importer.
use crate::{
    archive::{self, State},
    import,
};
use flate2::{Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const PREFIX: &str = "GVR2:";
const MAX_TEXT: usize = 64 * 1024 * 1024;
const MAX_JSON: usize = 160_000_000; // Match the ordinary Rust save limit.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// The Lab reader remains independent. Decode this edition's envelope in one
// bounded pass with a six-bit accumulator and canonical pad-bit validation.
fn base64(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(4) || text.len() > MAX_TEXT {
        return None;
    }
    let digits = text.trim_end_matches('=');
    if text.len() - digits.len() > 2 {
        return None;
    }
    let mut table = [u8::MAX; 256];
    for (i, &byte) in ALPHABET.iter().enumerate() {
        table[byte as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut pending = 0_u16;
    let mut bits = 0;
    for b in digits.bytes() {
        let value = table[b as usize];
        if value == u8::MAX {
            return None;
        }
        pending = (pending << 6) | u16::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((pending >> bits) as u8);
            pending &= (1 << bits) - 1;
        }
    }
    (pending == 0).then_some(out)
}

fn envelope(compressed: &[u8]) -> Result<String, String> {
    let len = PREFIX.len() + compressed.len().div_ceil(3) * 4;
    if len > MAX_TEXT {
        return Err("壓縮後的分享碼超過 64 MiB".into());
    }
    let mut out = String::with_capacity(len);
    out.push_str(PREFIX);
    for block in compressed.chunks(3) {
        let a = block[0];
        let b = block.get(1).copied().unwrap_or_default();
        let c = block.get(2).copied().unwrap_or_default();
        let letter = |v: u8| char::from(ALPHABET[usize::from(v & 63)]);
        out.push(letter(a >> 2));
        out.push(letter((a << 4) | (b >> 4)));
        out.push(if block.len() >= 2 {
            letter((b << 2) | (c >> 6))
        } else {
            '='
        });
        out.push(if block.len() == 3 { letter(c) } else { '=' });
    }
    Ok(out)
}

// Require StreamEnd, not just a successfully parsed JSON prefix. This rejects
// truncated checksums, trailing junk, concatenated streams and expansion bombs.
fn inflate(input: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    let mut decoder = Decompress::new(true);
    let mut buffer = [0; 16 * 1024];
    let mut out = Vec::new();
    loop {
        let before = decoder.total_in() as usize;
        let status = decoder
            .decompress(&input[before..], &mut buffer, FlushDecompress::None)
            .map_err(|_| "分享碼的壓縮資料損壞")?;
        let consumed = decoder.total_in() as usize;
        let produced = decoder.total_out() as usize;
        if produced > limit {
            return Err("分享碼解壓後超過容量上限".into());
        }
        let written = produced - out.len();
        out.extend_from_slice(&buffer[..written]);
        if status == Status::StreamEnd {
            if consumed != input.len() {
                return Err("分享碼包含多餘資料".into());
            }
            return Ok(out);
        }
        if consumed == before && written == 0 {
            return Err("分享碼不完整".into());
        }
    }
}

fn validate(s: &State) -> Result<(), String> {
    if !s.valid()
        || s.town.day > 10_000_000
        || s.town.cash.unsigned_abs() > 1_000_000_000
        || s.favorites.len() > 512
        || s.recent.len() > 512
        || s.history.iter().any(|line| line.len() > 4096)
    {
        return Err("分享碼的城市資料未通過驗證".into());
    }
    Ok(())
}

fn decode(text: &str) -> Result<State, String> {
    let data = text
        .strip_prefix(PREFIX)
        .and_then(base64)
        .ok_or("GVR2 分享碼格式錯誤")?;
    let json = inflate(&data, MAX_JSON)?;
    let mut state: State = serde_json::from_slice(&json).map_err(|_| "分享碼內的城市格式錯誤")?;
    validate(&state)?;
    // Policy effects are derived and deliberately omitted from serialized Town.
    state.council.sync(&mut state.town);
    Ok(state)
}

fn text_file(path: &Path) -> Result<String, String> {
    let info = fs::symlink_metadata(path).map_err(|_| "找不到分享碼檔案")?;
    if !info.is_file() || info.len() > MAX_TEXT as u64 {
        return Err("請提供 64 MiB 以內的一般文字檔".into());
    }
    let mut text = String::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_TEXT as u64 + 1).read_to_string(&mut text))
        .map_err(|_| "無法讀取 UTF-8 分享碼")?;
    if text.len() > MAX_TEXT {
        return Err("分享碼超過 64 MiB".into());
    }
    Ok(text)
}

pub fn read(path: &Path) -> Result<State, String> {
    let raw = text_file(path)?;
    let text = raw.trim_start_matches('\u{feff}').trim();
    if text.starts_with(PREFIX) {
        return decode(text);
    }
    // Import the bytes already size-checked above. Avoid reopening a path
    // whose contents may have changed while the user chose an export.
    import::parse(text)
}

pub fn export(path: &Path, s: &State) -> Result<(), String> {
    validate(s)?;
    let json = serde_json::to_vec(s).map_err(|_| "無法編碼城市")?;
    if json.len() > MAX_JSON {
        return Err("城市超過存檔容量上限".into());
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&json).map_err(|_| "無法壓縮城市")?;
    drop(json);
    let text = envelope(&encoder.finish().map_err(|_| "無法完成城市壓縮")?)?;
    // Verify typed reconstruction before replacing an existing export.
    decode(&text)?;
    archive::atomic(path, text.as_bytes()).map_err(|_| "無法寫入分享碼檔案")?;
    if text_file(path)? != text {
        return Err("分享碼寫入後回讀不一致".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Kind, Town};

    fn packed(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn base64_padding_is_canonical() {
        for (data, expected) in [("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v")] {
            let code = envelope(data.as_bytes()).unwrap();
            assert_eq!(code, format!("GVR2:{expected}"));
            assert_eq!(base64(&code[5..]).unwrap(), data.as_bytes());
        }
        for bad in ["", "====", "Yg=", "Zg=1", "Zm9=", "A===ABCD"] {
            assert!(base64(bad).is_none());
        }
    }

    #[test]
    fn rejects_bombs_truncated_trailing_and_invalid_city() {
        let original = vec![42; 50_000];
        let mut bytes = packed(&original);
        assert_eq!(inflate(&bytes, original.len()).unwrap(), original);
        assert!(inflate(&bytes, 2048).is_err());
        assert!(inflate(&bytes[..bytes.len() - 2], MAX_JSON).is_err());
        bytes.push(0);
        assert!(inflate(&bytes, MAX_JSON).is_err());
        bytes.pop();
        *bytes.last_mut().unwrap() ^= 1;
        assert!(inflate(&bytes, MAX_JSON).is_err());
        assert!(decode("GVR2:!!!!").is_err());
        let mut s = State::new(Town::new());
        s.town.cells.pop();
        assert!(decode(&envelope(&packed(&serde_json::to_vec(&s).unwrap())).unwrap()).is_err());
    }

    #[test]
    fn shared_policy_effects_are_ready_before_entering_the_city() {
        let mut s = State::new(Town::new());
        s.council = serde_json::from_str(r#"{"specialty":2}"#).unwrap();
        s.council.sync(&mut s.town);
        let daily_cost = s.town.policy.daily_cost;
        assert!(daily_cost > 0);
        let code = envelope(&packed(&serde_json::to_vec(&s).unwrap())).unwrap();
        assert_eq!(decode(&code).unwrap().town.policy.daily_cost, daily_cost);
    }

    #[test]
    fn roundtrip_and_lab_fallback_use_only_a_test_file() {
        let path = Path::new("target").join(format!("test-share-{}.txt", std::process::id()));
        let mut state = State::new(Town::new());
        state.town.events.push("微光河岸".into());
        state.recent.push(Kind::Park);
        state.hour = 19.5;
        export(&path, &state).unwrap();
        assert!(text_file(&path).unwrap().starts_with(PREFIX));
        let restored = read(&path).unwrap();
        assert_eq!(
            serde_json::to_value(&restored).unwrap(),
            serde_json::to_value(&state).unwrap()
        );
        state.hour = f32::NAN;
        assert!(export(&path, &state).is_err());
        assert_eq!(read(&path).unwrap().hour, 19.5);
        fs::write(&path, r#"{"v":1,"z":1,"seed":7,"money":2323,"day":1,"ter":"*5184,2","tre":"*5184,0","rd":"*5184,0","zn":"*5184,0","bl":[]}"#).unwrap();
        assert_eq!(read(&path).unwrap().town.cash, 2323);
        fs::remove_file(path).unwrap();
    }
    fn lab_network() -> serde_json::Value {
        serde_json::json!({
            "v":1,"n":36,"seed":-2,"z":1,"day":88,"money":499,"nm":"測試四線",
            "ter":"*1296,2","tre":"*1296,0","zn":"*1296,0",
            "rd":"*12,1*1284,0","bs":"1*10,01*1284,0",
            "rl":"*180,0*12,1*1104,0","tr":"*324,0*12,1*960,0",
            "bl":[[144,17,1,0,3],[155,17,1,0,5],[288,21,1,0,5],[299,21,1,0,3],
                  [432,1,2,11,4,2],[433,2,2,12,17],[460,33,1,4,27]],
            "bus_rt":[[0,11],[0]],"bop468":[{"f":12,"s":"dense"},{"f":0,"s":"eco"}],
            "rln463":[{"i":6,"s":[144,155],"f":1}],
            "tln463":[{"i":2,"s":[288,299],"f":2}],
            "mln":[{"n":[[1,19],[27,19]],"r":[0],"t":3,"g":"auto","sp":"freq",
                    "fp":"low","gs":"u".repeat(27),"su":[["1,19",2]]}],
            "ops501":{"v":1,"l":{"bus:1":{"s":"night"},"rail:6":{"s":"economy"},
                        "metro:1":{"s":"commuter","p":"express"}},"s":{"bus|bus:11":2}},
            "star":4,"fuel364":11,"steel364":3,"aim":1,
            "riot":{"cells":[432,433],"days":4},"plague":{"cells":[432],"days":5},
            "sc":{"id":"sc_harmony","startDay":35,"hold":8}
        })
    }

    fn route_rows(s: &State) -> Vec<serde_json::Value> {
        let mut life = serde_json::to_value(&s.life).unwrap();
        life["network"]["lines"].take().as_array().unwrap().clone()
    }

    #[test]
    fn lab_four_modes_keep_slots_and_timetables_across_native_share() {
        let path = Path::new("target").join(format!("test-lab-lines-{}.txt", std::process::id()));
        assert!(!path.exists());
        let s = import::parse(&lab_network().to_string()).unwrap();
        assert_eq!((s.town.cash, s.town.fuel, s.town.steel), (499, 11, 3));
        assert_eq!(s.name, "測試四線");
        assert_eq!((s.goal.best, s.goal.held, s.goal.start), (4, 8, 35));
        assert!(s.automation.on);
        assert_eq!(s.town.weather, 0);
        assert_eq!(s.town.incidents.get(&432), Some(&5));
        assert_eq!(s.town.styles.get(&432), Some(&11));
        assert_eq!(s.town.styles.get(&460), Some(&4));
        assert!(!s.town.styles.contains_key(&433));
        let rows = route_rows(&s);
        assert_eq!(rows.len(), 5);
        let get = |mode: &str, id: usize| {
            rows.iter()
                .find(|q| q["mode"] == mode && q["slot"] == id)
                .unwrap()
        };
        let bus = get("Bus", 1);
        assert_eq!(bus["schedule"], 3);
        assert_eq!(bus["fleet"], 12);
        assert_eq!(bus["policy"], 2);
        assert_eq!(bus["upgrade"], 2);
        assert_eq!(get("Bus", 2)["net"], 0);
        assert_eq!(get("Tram", 2)["schedule"], 2);
        assert_eq!(get("Rail", 6)["schedule"], 4);
        assert_eq!(get("Rail", 6)["stops"], serde_json::json!([144, 155]));
        let metro = get("Metro", 1);
        assert_eq!(metro["bends"], serde_json::json!([true]));
        assert_eq!(metro["halls"]["685"], 2);
        assert_eq!(metro["under"], 27);
        assert_eq!(metro["pattern"], 1);
        assert_eq!(metro["fare"], 0);
        assert_eq!(metro["policy"], 2);
        export(&path, &s).unwrap();
        let loaded = read(&path).unwrap();
        assert_eq!(route_rows(&loaded), rows);
        assert_eq!(loaded.town.cash, 499);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn old_missing_rail_fields_seed_only_connected_stations() {
        let mut city = lab_network();
        city.as_object_mut().unwrap().remove("rln463");
        city["tln463"] = serde_json::Value::Null;
        city["mln"] = serde_json::json!([{"n":[[0,20],[9,20]],"u":1}]);
        let rows = route_rows(&import::parse(&city.to_string()).unwrap());
        assert!(
            rows.iter()
                .any(|r| r["mode"] == "Rail" && r["slot"] == 1 && r["schedule"] == 1)
        );
        assert!(rows.iter().all(|r| r["mode"] != "Tram"));
        assert!(rows.iter().any(|r| r["mode"] == "Metro" && r["grade"] == 1));
        city["rl"] = serde_json::json!("*180,0*5,10*6,1*1104,0");
        let rows = route_rows(&import::parse(&city.to_string()).unwrap());
        assert!(rows.iter().all(|r| r["mode"] != "Rail"));
    }

    #[test]
    fn invalid_lab_network_cannot_create_a_partial_city() {
        use serde_json::json;
        for (field, bad) in [
            ("bus_rt", json!([vec![0; 13]])),
            ("bus_rt", json!([[1296]])),
            ("bop468", json!(vec![json!({"f":3}); 9])),
            ("rln463", json!([{"i":1,"s":[144]},{"i":1,"s":[155]}])),
            ("mln", json!([{"n":[[0,0],[36,5]]}])),
            ("mln", json!([{"n":vec![[1,2];11]}])),
            (
                "ops501",
                json!({"v":1,"l":{"metro:1":{"p":"local"}},"s":{"bus|bus:3":-1}}),
            ),
            ("star", json!(6)),
            ("fuel364", json!(-1)),
            ("plague", json!({"cells":[1296],"days":6})),
        ] {
            let mut city = lab_network();
            city[field] = bad;
            assert!(import::parse(&city.to_string()).is_err(), "{field}");
        }
    }

    #[test]
    fn editor_goal_does_not_set_an_official_win_and_old_trees_are_aligned() {
        use serde_json::json;
        let mut city = lab_network();
        // A grass tile has old tree code "10". Next cell is water and must be bare.
        city["ter"] = json!("*72,20*1223,2");
        city["tre"] = json!("*71,010*1224,0");
        city["egoal"] = json!({"cash":3800,"bonus":0,"goal":{"type":"coverage","field":"police","target":0.6,"byDay":120}});
        let s = import::parse(&city.to_string()).unwrap();
        assert_eq!(s.town.cells[71].kind, Kind::Tree);
        assert_eq!(s.town.cells[72].kind, Kind::Water);
        assert_eq!(s.goal.mode, crate::goals::Mode::Custom);
        assert_eq!((s.goal.rule, s.goal.days, s.goal.target), (5, 120, 60));
        assert_eq!((s.goal.start, s.goal.held, s.town.cash), (88, 0, 3800));
    }
}
