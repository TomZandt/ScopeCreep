//! A still of what the Window shows, saved as a PNG for a problem report (#279, spec #264, ADR 0054). The app only
//! writes the file when the user clicks Save a frame and reveals it; the user attaches it themselves. The PNG is
//! written uncompressed (stored deflate blocks), which needs no dependency and is fine for a one-off still.
use std::path::{Path, PathBuf};

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in bytes {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(&out[start..]);
    out.extend(crc.to_be_bytes());
}

/// `rgba` (`width` x `height`, top row first) as a PNG.
pub fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row = width as usize * 4;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in rgba.chunks(row.max(1)).take(height as usize) {
        raw.push(0);
        raw.extend(line);
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    if blocks.peek().is_none() {
        z.extend([1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(block) = blocks.next() {
        z.push(u8::from(blocks.peek().is_none()));
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(block);
    }
    z.extend(adler32(&raw).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The pixels with blue and red swapped (the surface's order is usually BGRA).
pub fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    bgra.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect()
}

/// The size a PNG says it is.
pub fn read_size(png: &[u8]) -> Option<(u32, u32)> {
    let w = u32::from_be_bytes(png.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(png.get(20..24)?.try_into().ok()?);
    Some((w, h))
}

/// The RGBA pixels of a PNG written by `png` (stored blocks only): for checking what was saved.
pub fn decode_stored(png: &[u8]) -> Option<Vec<u8>> {
    let (w, h) = read_size(png)?;
    let len = u32::from_be_bytes(png.get(33..37)?.try_into().ok()?) as usize;
    let z = png.get(41..41 + len)?;
    let mut raw = Vec::new();
    let mut at = 2;
    loop {
        let last = *z.get(at)? == 1;
        let n = u16::from_le_bytes(z.get(at + 1..at + 3)?.try_into().ok()?) as usize;
        raw.extend(z.get(at + 5..at + 5 + n)?);
        at += 5 + n;
        if last {
            break;
        }
    }
    let row = w as usize * 4;
    let mut out = Vec::new();
    for line in raw.chunks(row + 1).take(h as usize) {
        out.extend(line.get(1..)?);
    }
    Some(out)
}

/// Write the still into `folder` (made if needed) as `scopecreep-frame-<seconds>.png`; the path it is at.
pub fn save(
    folder: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
    seconds: u64,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(format!("scopecreep-frame-{seconds}.png"));
    std::fs::write(&path, png(width, height, rgba))?;
    Ok(path)
}
