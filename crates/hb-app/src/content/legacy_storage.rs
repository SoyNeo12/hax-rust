use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::local_storage as storage;

const MARKER_KEY: &str = "pandaNativeLegacyStorage";
const MARKER_VALUE: &str = "1";

pub fn migrate_once() -> bool {
    if storage::get(MARKER_KEY).as_deref() == Some(MARKER_VALUE) {
        return true;
    }
    let dirs = legacy_dirs();
    if dirs.is_empty() {
        return true;
    }

    let mut imported: HashMap<String, String> = HashMap::new();
    let mut complete = true;
    for dir in dirs {
        let (entries, ok) = read_entries(&dir);
        if !ok {
            complete = false;
        }
        for (key, value) in entries {
            if super::local_storage::is_obsolete_key(&key) {
                continue;
            }
            imported.entry(key).or_insert(value);
        }
    }

    if !imported.is_empty() {
        storage::edit(|edit| {
            for (key, value) in imported {
                if edit.get(&key).is_none() {
                    edit.set(&key, value);
                }
            }
        });
    }
    if complete {
        storage::set(MARKER_KEY, MARKER_VALUE);
    }
    complete
}

fn legacy_dirs() -> Vec<PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
    else {
        return Vec::new();
    };
    let candidates = [

        local.join("Thorium/User Data/Default/Local Storage"),

        local.join("PandaApp/profile/Default/Local Storage"),
        local.join("PandaApp/profile/EBWebView/Default/Local Storage"),
        local.join("com.panda.app/EBWebView/Default/Local Storage"),
        local.join("com.pandaclient.app/EBWebView/Default/Local Storage"),
        local.join("com.tauri.dev/EBWebView/Default/Local Storage"),
        local.join("EBWebView/Default/Local Storage"),
    ];
    let mut found: Vec<(SystemTime, PathBuf)> = candidates
        .into_iter()
        .filter(|path| path.is_dir())
        .map(|path| (database_time(&path), path))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, path)| path).collect()
}

pub struct BrowserAuth {
    pub source: String,
    pub key: String,
    pub settings: Vec<(String, String)>,
}

pub fn import_auth_from_browsers() -> Option<BrowserAuth> {
    let mut browsers = browser_dirs();
    browsers.sort_by(|a, b| b.2.cmp(&a.2));
    let sources = browsers
        .into_iter()
        .map(|(source, path, _)| (source, path))
        .chain(panda_app_dirs());
    sources.into_iter().find_map(|(source, path)| {
        auth_from_dir(&path).map(|(key, settings)| BrowserAuth {
            source,
            key,
            settings,
        })
    })
}

fn auth_from_dir(path: &Path) -> Option<(String, Vec<(String, String)>)> {
    let (entries, _) = read_entries(path);
    let key = entries
        .get("player_auth_key")
        .or_else(|| entries.get("auth"))?
        .trim()
        .to_string();
    hb_net::auth::PlayerAuthIdentity::from_idkey(&key).ok()?;
    let settings = entries
        .into_iter()
        .filter(|(name, _)| shared_haxball_key(name))
        .collect();
    Some((key, settings))
}

fn shared_haxball_key(key: &str) -> bool {
    matches!(
        key,
        "player_name"
            | "player_keys"
            | "avatar"
            | "sound_main"
            | "sound_volume"
            | "view_mode"
            | "chat_height"
            | "chat_focus_height"
            | "fps_limit"
            | "resolution_scale"
            | "sound_chat"
            | "sound_highlight"
            | "sound_crowd"
            | "team_colors"
            | "show_indicators"
            | "show_avatars"
            | "extrapolation"
    )
}

fn panda_app_dirs() -> Vec<(String, PathBuf)> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let candidates = [
        local.join("PandaApp/profile/Default/Local Storage"),
        local.join("PandaApp/profile/EBWebView/Default/Local Storage"),
    ];
    let mut found: Vec<(String, PathBuf, SystemTime)> = candidates
        .into_iter()
        .filter(|path| path.is_dir())
        .map(|path| ("Panda App".to_string(), path.clone(), database_time(&path)))
        .collect();
    found.sort_by(|a, b| b.2.cmp(&a.2));
    found
        .into_iter()
        .map(|(name, path, _)| (name, path))
        .collect()
}

fn browser_dirs() -> Vec<(String, PathBuf, SystemTime)> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let mut roots: Vec<(&str, PathBuf)> = vec![
        ("Chrome", local.join("Google/Chrome/User Data")),
        ("Chrome Beta", local.join("Google/Chrome Beta/User Data")),
        ("Chrome Dev", local.join("Google/Chrome Dev/User Data")),
        ("Chrome Canary", local.join("Google/Chrome SxS/User Data")),
        ("Edge", local.join("Microsoft/Edge/User Data")),
        ("Edge Beta", local.join("Microsoft/Edge Beta/User Data")),
        ("Edge Dev", local.join("Microsoft/Edge Dev/User Data")),
        ("Brave", local.join("BraveSoftware/Brave-Browser/User Data")),
        ("Brave Beta", local.join("BraveSoftware/Brave-Browser-Beta/User Data")),
        ("Brave Nightly", local.join("BraveSoftware/Brave-Browser-Nightly/User Data")),
        ("Chromium", local.join("Chromium/User Data")),
        ("Thorium", local.join("Thorium/User Data")),
        ("Vivaldi", local.join("Vivaldi/User Data")),
        ("Yandex", local.join("Yandex/YandexBrowser/User Data")),
    ];
    if let Some(roaming) = roaming {
        roots.push(("Opera", roaming.join("Opera Software/Opera Stable")));
        roots.push(("Opera GX", roaming.join("Opera Software/Opera GX Stable")));
    }

    let mut found = Vec::new();
    for (name, root) in roots {
        if !root.is_dir() {
            continue;
        }
        let direct = root.join("Local Storage");
        if direct.is_dir() {
            found.push((name.to_string(), direct.clone(), database_time(&direct)));
            continue;
        }
        let Ok(profiles) = std::fs::read_dir(&root) else {
            continue;
        };
        for profile in profiles.flatten() {
            let path = profile.path();
            if !path.is_dir() {
                continue;
            }
            let label = profile.file_name().to_string_lossy().to_string();
            if label != "Default" && !label.starts_with("Profile ") {
                continue;
            }
            let storage = path.join("Local Storage");
            if !storage.join("leveldb").is_dir() {
                continue;
            }
            found.push((
                format!("{name} ({label})"),
                storage.clone(),
                database_time(&storage),
            ));
        }
    }
    found
}

fn database_time(dir: &Path) -> SystemTime {
    let dir = db_dir(dir);
    let mut newest = SystemTime::UNIX_EPOCH;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return newest;
    };
    for entry in entries.flatten() {
        if !is_database_file(&entry.file_name().to_string_lossy()) {
            continue;
        }
        if let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) {
            newest = newest.max(modified);
        }
    }
    newest
}

fn db_dir(path: &Path) -> PathBuf {
    let leveldb = path.join("leveldb");
    if leveldb.is_dir() {
        leveldb
    } else {
        path.to_path_buf()
    }
}

fn is_database_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".ldb") || lower.ends_with(".sst") || lower.ends_with(".log")
}

fn read_entries(path: &Path) -> (HashMap<String, String>, bool) {
    let dir = db_dir(path);
    let Ok(directory) = std::fs::read_dir(&dir) else {
        return (HashMap::new(), false);
    };
    let mut files = Vec::new();
    let mut complete = true;
    for entry in directory {
        let Ok(entry) = entry else {
            complete = false;
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_database_file(&name) {
            continue;
        }
        let Some(number) = name
            .split('.')
            .next()
            .and_then(|part| part.parse::<u64>().ok())
        else {
            continue;
        };
        files.push((number, entry.path()));
    }
    if files.is_empty() {
        return (HashMap::new(), complete);
    }
    files.sort_by_key(|(number, _)| *number);

    let mut records = Vec::new();
    let mut read_any = false;
    for (_, file) in files {
        let lower = file.to_string_lossy().to_ascii_lowercase();
        let parsed = if lower.ends_with(".log") {
            read_log(&file)
        } else {
            read_table(&file)
        };
        match parsed {
            Ok(mut parsed) => {
                read_any = true;
                records.append(&mut parsed);
            }

            Err(()) => complete = false,
        }
    }
    if !read_any {
        return (HashMap::new(), false);
    }

    (merge_records(records), complete)
}

fn merge_records(mut records: Vec<Record>) -> HashMap<String, String> {
    records.sort_by_key(|(sequence, _, _)| *sequence);
    let mut entries: HashMap<String, (u8, String)> = HashMap::new();
    for (_, raw_key, value) in records {
        let Some((origin, key)) = split_key(&raw_key) else {
            continue;
        };
        let Some(key) = decode_string(key) else {
            continue;
        };
        if !relevant(origin, &key) {
            continue;
        }
        let rank = origin_rank(origin);
        match value {
            Some(value) => {
                let Some(value) = decode_string(&value) else {
                    continue;
                };
                let keep = entries
                    .get(&key)
                    .is_some_and(|(existing, _)| *existing > rank);
                if !keep {
                    entries.insert(key, (rank, value));
                }
            }
            None => {
                let remove = entries
                    .get(&key)
                    .is_some_and(|(existing, _)| *existing <= rank);
                if remove {
                    entries.remove(&key);
                }
            }
        }
    }
    entries
        .into_iter()
        .map(|(key, (_, value))| (key, value))
        .collect()
}

fn origin_rank(origin: &str) -> u8 {
    let origin = origin.to_ascii_lowercase();
    if origin == "https://www.haxball.com" || origin == "https://haxball.com" {
        3
    } else if origin.contains("haxball") {
        2
    } else if origin.contains("pandadevelopment.net") {
        1
    } else {
        0
    }
}

fn split_key(key: &[u8]) -> Option<(&str, &[u8])> {
    let body = key.strip_prefix(b"_")?;
    let separator = body.iter().position(|byte| *byte == 0)?;
    let origin = std::str::from_utf8(&body[..separator]).ok()?;
    Some((origin, &body[separator + 1..]))
}

fn relevant(origin: &str, key: &str) -> bool {
    let origin = origin.to_ascii_lowercase();
    if origin.contains("haxball") {
        return true;
    }
    if origin.contains("pandadevelopment.net") {
        let key = key.trim();
        return key.starts_with("panda")
            || matches!(
                key,
                "player_auth_key"
                    | "player_name"
                    | "player_keys"
                    | "avatar"
                    | "sound_main"
                    | "sound_volume"
                    | "view_mode"
                    | "chat_height"
                    | "fps_limit"
                    | "resolution_scale"
            );
    }
    false
}

fn decode_string(value: &[u8]) -> Option<String> {
    let (&encoding, rest) = value.split_first()?;
    if rest.is_empty() {
        return Some(String::new());
    }
    match encoding {
        0 => {
            if rest.len() % 2 != 0 {
                return None;
            }
            let units = rest
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
            String::from_utf16(&units.collect::<Vec<_>>()).ok()
        }
        1 => Some(rest.iter().map(|&byte| byte as char).collect()),
        _ => String::from_utf8(value.to_vec()).ok(),
    }
}

type Record = (u64, Vec<u8>, Option<Vec<u8>>);

fn read_table(path: &Path) -> Result<Vec<Record>, ()> {
    let data = std::fs::read(path).map_err(|_| ())?;
    if data.len() < 48 {
        return Err(());
    }
    let footer = &data[data.len() - 48..];
    if u64::from_le_bytes(footer[40..48].try_into().map_err(|_| ())?) != 0xdb47_7524_8b80_fb57
    {
        return Err(());
    }
    let mut cursor = 0;
    let _ = take_varint(footer, &mut cursor)?;
    let _ = take_varint(footer, &mut cursor)?;
    let index_offset = take_varint(footer, &mut cursor)? as usize;
    let index_size = take_varint(footer, &mut cursor)? as usize;
    let index = read_block(&data, index_offset, index_size)?;

    let mut records = Vec::new();
    for (_, handle) in block_entries(&index)? {
        let mut at = 0;
        let offset = take_varint(&handle, &mut at)? as usize;
        let size = take_varint(&handle, &mut at)? as usize;
        let block = read_block(&data, offset, size)?;
        for (internal, value) in block_entries(&block)? {
            if internal.len() < 8 {
                continue;
            }
            let trailer = u64::from_le_bytes(
                internal[internal.len() - 8..]
                    .try_into()
                    .map_err(|_| ())?,
            );
            let sequence = trailer >> 8;
            let kind = trailer as u8;
            let user_key = internal[..internal.len() - 8].to_vec();
            records.push((
                sequence,
                user_key,
                if kind == 0 { None } else { Some(value) },
            ));
        }
    }
    Ok(records)
}

fn read_block(data: &[u8], offset: usize, size: usize) -> Result<Vec<u8>, ()> {

    let end = offset.checked_add(size).ok_or(())?;
    let compression = *data.get(end).ok_or(())?;
    let payload = data.get(offset..end).ok_or(())?;
    match compression {
        0 => Ok(payload.to_vec()),
        1 => snappy_decode(payload),
        _ => Err(()),
    }
}

fn block_entries(block: &[u8]) -> Result<Vec<(Vec<u8>, Vec<u8>)>, ()> {
    if block.len() < 4 {
        return Err(());
    }
    let restarts = u32::from_le_bytes(block[block.len() - 4..].try_into().map_err(|_| ())?)
        as usize;
    let trailer = restarts.checked_mul(4).and_then(|n| n.checked_add(4)).ok_or(())?;
    let end = block.len().checked_sub(trailer).ok_or(())?;
    let body = block.get(..end).ok_or(())?;
    let mut cursor = 0;
    let mut key = Vec::new();
    let mut entries = Vec::new();
    while cursor < body.len() {
        let shared = take_varint(body, &mut cursor)? as usize;
        let non_shared = take_varint(body, &mut cursor)? as usize;
        let value_len = take_varint(body, &mut cursor)? as usize;
        let payload_end = cursor
            .checked_add(non_shared)
            .and_then(|n| n.checked_add(value_len))
            .ok_or(())?;
        if shared > key.len() || payload_end > body.len() {
            return Err(());
        }
        key.truncate(shared);
        key.extend_from_slice(&body[cursor..cursor + non_shared]);
        cursor += non_shared;
        let value = body[cursor..cursor + value_len].to_vec();
        cursor += value_len;
        entries.push((key.clone(), value));
    }
    Ok(entries)
}

fn read_log(path: &Path) -> Result<Vec<Record>, ()> {
    let data = std::fs::read(path).map_err(|_| ())?;
    let mut records = Vec::new();
    let mut fragment = Vec::new();
    let mut cursor = 0;
    while cursor + 7 <= data.len() {
        let length =
            u16::from_le_bytes(data[cursor + 4..cursor + 6].try_into().map_err(|_| ())?) as usize;
        let kind = data[cursor + 6];
        cursor += 7;
        let end = cursor.checked_add(length).ok_or(())?;
        let payload = data.get(cursor..end).ok_or(())?;
        cursor = end;
        match kind {
            0 => fragment.clear(),
            1 => read_batch(payload, &mut records)?,
            2 => {
                fragment.clear();
                fragment.extend_from_slice(payload);
            }
            3 => fragment.extend_from_slice(payload),
            4 => {
                fragment.extend_from_slice(payload);
                read_batch(&fragment, &mut records)?;
                fragment.clear();
            }
            _ => fragment.clear(),
        }
    }

    if data[cursor..].iter().any(|byte| *byte != 0) {
        return Err(());
    }
    Ok(records)
}

fn read_batch(batch: &[u8], records: &mut Vec<Record>) -> Result<(), ()> {
    if batch.len() < 12 {
        return Err(());
    }
    let first = u64::from_le_bytes(batch[..8].try_into().map_err(|_| ())?);
    let count = u32::from_le_bytes(batch[8..12].try_into().map_err(|_| ())?);
    let mut cursor = 12;
    for index in 0..count {
        let tag = *batch.get(cursor).ok_or(())?;
        cursor += 1;
        let key_len = take_varint(batch, &mut cursor)? as usize;
        let key_end = cursor.checked_add(key_len).ok_or(())?;
        let key = batch.get(cursor..key_end).ok_or(())?.to_vec();
        cursor = key_end;
        match tag {
            0 => records.push((first + index as u64, key, None)),
            1 => {
                let value_len = take_varint(batch, &mut cursor)? as usize;
                let value_end = cursor.checked_add(value_len).ok_or(())?;
                let value = batch.get(cursor..value_end).ok_or(())?.to_vec();
                cursor = value_end;
                records.push((first + index as u64, key, Some(value)));
            }
            _ => return Err(()),
        }
    }
    Ok(())
}

fn take_varint(data: &[u8], cursor: &mut usize) -> Result<u64, ()> {
    let mut value = 0u64;
    let mut shift = 0;
    loop {
        let byte = *data.get(*cursor).ok_or(())?;
        *cursor += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
        shift += 7;
        if shift > 63 {
            return Err(());
        }
    }
}

const MAX_BLOCK_BYTES: usize = 64 * 1024 * 1024;

fn snappy_decode(source: &[u8]) -> Result<Vec<u8>, ()> {
    let mut cursor = 0;
    let expected = take_varint(source, &mut cursor)? as usize;
    if expected > MAX_BLOCK_BYTES {
        return Err(());
    }
    let mut output = Vec::with_capacity(expected.min(1 << 20));
    while cursor < source.len() {
        let tag = *source.get(cursor).ok_or(())?;
        cursor += 1;
        match tag & 3 {
            0 => {
                let mut length = usize::from(tag >> 2);
                if length < 60 {
                    length += 1;
                } else {
                    let extra = length - 59;
                    let bytes_end = cursor.checked_add(extra).ok_or(())?;
                    let bytes = source.get(cursor..bytes_end).ok_or(())?;
                    cursor = bytes_end;
                    let mut encoded = 0usize;
                    for (index, byte) in bytes.iter().enumerate() {
                        encoded |= usize::from(*byte) << (index * 8);
                    }
                    length = encoded.checked_add(1).ok_or(())?;
                }
                let literal_end = cursor.checked_add(length).ok_or(())?;
                let literal = source.get(cursor..literal_end).ok_or(())?;
                cursor = literal_end;
                output.extend_from_slice(literal);
            }
            1 => {
                let length = usize::from((tag >> 2) & 0x7) + 4;
                let low = usize::from(*source.get(cursor).ok_or(())?);
                cursor += 1;
                let offset = (usize::from(tag & 0xe0) << 3) | low;
                copy_from_output(&mut output, offset, length)?;
            }
            2 => {
                let length = usize::from(tag >> 2) + 1;
                let bytes = source.get(cursor..cursor + 2).ok_or(())?;
                cursor += 2;
                let offset = usize::from(u16::from_le_bytes([bytes[0], bytes[1]]));
                copy_from_output(&mut output, offset, length)?;
            }
            _ => {
                let length = usize::from(tag >> 2) + 1;
                let bytes = source.get(cursor..cursor + 4).ok_or(())?;
                cursor += 4;
                let offset =
                    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
                copy_from_output(&mut output, offset, length)?;
            }
        }
        if output.len() > expected {
            return Err(());
        }
    }
    if output.len() != expected {
        return Err(());
    }
    Ok(output)
}

fn copy_from_output(output: &mut Vec<u8>, offset: usize, length: usize) -> Result<(), ()> {
    if offset == 0 || offset > output.len() {
        return Err(());
    }
    for _ in 0..length {
        let byte = output[output.len() - offset];
        output.push(byte);
    }
    Ok(())
}

