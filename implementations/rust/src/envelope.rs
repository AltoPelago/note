use crate::{Error, Limits, Profile, Result};
use std::borrow::Cow;

const MAGIC: &[u8; 8] = b"NOTE\r\n\x1a\x89";
const OFFSET: usize = 48;

fn word(block: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([block[offset], block[offset + 1]])
}
fn wide(block: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(
        block[offset..offset + 8]
            .try_into()
            .expect("checked fixed block"),
    )
}

pub fn open(file: &[u8], limits: Limits, major: u16) -> Result<(Profile, Cow<'_, [u8]>)> {
    if file.len() > limits.file_bytes {
        return Err(Error::Limit);
    }
    if file.len() < 28 || !file.starts_with(MAGIC) {
        return Err(Error::Magic);
    }
    if word(file, 8) != major || word(file, 10) != 0 {
        return Err(Error::Version);
    }
    let profile = match file[12] {
        1 => Profile::Performance,
        2 => Profile::Compact,
        _ => return Err(Error::Profile),
    };
    if file[13..16] != [0; 3] || word(file, 26) != 0 {
        return Err(Error::Reserved);
    }
    if wide(file, 16) != file.len() as u64 {
        return Err(Error::Size);
    }
    let count = word(file, 24) as usize;
    let boundary = 28 + 20 * count;
    if count == 0 || boundary > file.len() {
        return Err(Error::Directory);
    }
    let mut previous = None;
    let mut section = None;
    let mut ranges = Vec::new();
    for entry in file[28..boundary].as_chunks::<20>().0 {
        let (id, flags) = (word(entry, 0), word(entry, 2));
        if previous.is_some_and(|p| p >= id) || flags > 1 {
            return Err(Error::Directory);
        }
        previous = Some(id);
        let start = wide(entry, 4);
        let end = start.checked_add(wide(entry, 12)).ok_or(Error::Range)?;
        if start < boundary as u64 || end > file.len() as u64 {
            return Err(Error::Range);
        }
        if (id == 1) != (flags == 1) {
            return Err(Error::Required);
        }
        if id == 1 {
            section = Some(&file[start as usize..end as usize]);
        }
        ranges.push((start, end));
    }
    ranges.sort_unstable();
    let mut cursor = boundary as u64;
    for (start, end) in ranges {
        if start != cursor {
            return Err(Error::Coverage);
        }
        cursor = end;
    }
    if cursor != file.len() as u64 {
        return Err(Error::Coverage);
    }
    let data = section.ok_or(Error::Required)?;
    Ok((
        profile,
        match profile {
            Profile::Performance if data.len() > limits.payload_bytes => return Err(Error::Limit),
            Profile::Performance => Cow::Borrowed(data),
            Profile::Compact => Cow::Owned(expand(data, limits.payload_bytes)?),
        },
    ))
}

fn expand(data: &[u8], cap: usize) -> Result<Vec<u8>> {
    if data.len() < 8 {
        return Err(Error::Compact);
    }
    let size = wide(data, 0);
    if size > cap as u64 {
        return Err(Error::Limit);
    }
    let mut out = Vec::new();
    let mut rest = &data[8..];
    while let Some((&token, tail)) = rest.split_first() {
        let n = usize::from(token & 127) + if token < 128 { 1 } else { 3 };
        if n > size as usize - out.len() {
            return Err(Error::Compact);
        }
        if token < 128 {
            let (literal, next) = tail.split_at_checked(n).ok_or(Error::Compact)?;
            out.extend_from_slice(literal);
            rest = next;
        } else {
            let (pair, next) = tail.split_at_checked(2).ok_or(Error::Compact)?;
            let distance = word(pair, 0) as usize;
            if distance == 0 || distance > out.len() {
                return Err(Error::Distance);
            }
            for _ in 0..n {
                out.push(out[out.len() - distance]);
            }
            rest = next;
        }
    }
    if out.len() != size as usize {
        return Err(Error::Compact);
    }
    Ok(out)
}

// Bound staging even when only a small output budget is supplied.
// Every compact token produces at most 130 bytes per three encoded bytes.
pub fn staging_limit(profile: Profile, file_bytes: usize) -> usize {
    let capacity = file_bytes.saturating_sub(OFFSET);
    match profile {
        Profile::Performance => capacity,
        Profile::Compact => capacity.saturating_sub(8).saturating_mul(44),
    }
}

pub fn wrap(raw: Vec<u8>, profile: Profile, limits: Limits, major: u16) -> Result<Vec<u8>> {
    let cap = limits.file_bytes;
    if cap < OFFSET {
        return Err(Error::Limit);
    }
    let mut file = vec![0; OFFSET];
    file[..8].copy_from_slice(MAGIC);
    file[8..10].copy_from_slice(&major.to_le_bytes());
    file[12] = profile as u8;
    file[24] = 1;
    file[28] = 1;
    file[30] = 1;
    file[32] = OFFSET as u8;
    match profile {
        Profile::Performance => append(&mut file, &raw, cap)?,
        Profile::Compact => compress(&mut file, &raw, cap)?,
    }
    let len = file.len() as u64;
    file[16..24].copy_from_slice(&len.to_le_bytes());
    file[40..48].copy_from_slice(&(len - OFFSET as u64).to_le_bytes());
    Ok(file)
}

fn append(out: &mut Vec<u8>, data: &[u8], cap: usize) -> Result<()> {
    if data.len() > cap - out.len() {
        return Err(Error::Limit);
    }
    out.extend_from_slice(data);
    Ok(())
}
fn literals(out: &mut Vec<u8>, data: &[u8], cap: usize) -> Result<()> {
    for chunk in data.chunks(128) {
        append(out, &[chunk.len() as u8 - 1], cap)?;
        append(out, chunk, cap)?;
    }
    Ok(())
}

fn compress(out: &mut Vec<u8>, raw: &[u8], cap: usize) -> Result<()> {
    append(out, &(raw.len() as u64).to_le_bytes(), cap)?;
    let mut slots = vec![usize::MAX; 65536];
    let mut pending = 0;
    // Visit every window, including positions consumed by an earlier match.
    for (pos, window) in raw.windows(4).enumerate() {
        let key = u32::from_le_bytes(window.try_into().unwrap()).wrapping_mul(2654435761) >> 16;
        let old = std::mem::replace(&mut slots[key as usize], pos);
        if pos < pending || old == usize::MAX || pos - old > 65535 {
            continue;
        }
        let n = raw[pos..]
            .iter()
            .zip(&raw[old..])
            .take(130)
            .take_while(|(a, b)| a == b)
            .count();
        if n < 4 {
            continue;
        }
        literals(out, &raw[pending..pos], cap)?;
        let [lo, hi] = ((pos - old) as u16).to_le_bytes();
        append(out, &[n as u8 + 125, lo, hi], cap)?;
        pending = pos + n;
    }
    literals(out, &raw[pending..], cap)
}
