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
    drop(raw);
    import::read(path)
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
}
