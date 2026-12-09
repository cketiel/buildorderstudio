#![allow(clippy::needless_range_loop)]
//! Prototype: a unit's HD sprite with a player's colour, as a PNG.
//! Usage: sprite_png <unit id> <frame> <player 0-7> <out.png>
use sc_data::dat::{Column, Dat};

const UNITS_GRAPHICS: Column = Column { offset: 0, size: 1, first: 0, count: 228 };
const FLINGY_SPRITE: Column = Column { offset: 0, size: 2, first: 0, count: 209 };
const SPRITES_IMAGE: Column = Column { offset: 0, size: 2, first: 0, count: 517 };

fn u16_at(d: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([d[i], d[i + 1]])
}
fn u32_at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

/// RGB565 to RGB.
fn c565(c: u16) -> [u8; 3] {
    let r = ((c >> 11) & 31) as u32;
    let g = ((c >> 5) & 63) as u32;
    let b = (c & 31) as u32;
    [(r * 255 / 31) as u8, (g * 255 / 63) as u8, (b * 255 / 31) as u8]
}

/// Decodes a DDS (DXT1, DXT5) to RGBA.
fn dds(d: &[u8]) -> (u32, u32, Vec<u8>, String) {
    assert_eq!(&d[..4], b"DDS ");
    let h = u32_at(d, 12);
    let w = u32_at(d, 16);
    let fourcc = String::from_utf8_lossy(&d[84..88]).to_string();
    let data = &d[128..];
    let mut out = vec![0u8; (w * h * 4) as usize];
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let block = if fourcc == "DXT1" { 8 } else { 16 };
    for by in 0..bh {
        for bx in 0..bw {
            let b = &data[((by * bw + bx) * block) as usize..];
            let (alpha, color) = if block == 16 { (Some(&b[..8]), &b[8..16]) } else { (None, &b[..8]) };
            let c0 = u16_at(color, 0);
            let c1 = u16_at(color, 2);
            let (p0, p1) = (c565(c0), c565(c1));
            let mix = |a: [u8; 3], b: [u8; 3], wa: u32, wb: u32| -> [u8; 3] {
                let t = wa + wb;
                [
                    ((a[0] as u32 * wa + b[0] as u32 * wb) / t) as u8,
                    ((a[1] as u32 * wa + b[1] as u32 * wb) / t) as u8,
                    ((a[2] as u32 * wa + b[2] as u32 * wb) / t) as u8,
                ]
            };
            let pal: [[u8; 4]; 4] = if c0 > c1 || block == 16 {
                let a = mix(p0, p1, 2, 1);
                let bb = mix(p0, p1, 1, 2);
                [[p0[0], p0[1], p0[2], 255], [p1[0], p1[1], p1[2], 255], [a[0], a[1], a[2], 255], [bb[0], bb[1], bb[2], 255]]
            } else {
                let a = mix(p0, p1, 1, 1);
                [[p0[0], p0[1], p0[2], 255], [p1[0], p1[1], p1[2], 255], [a[0], a[1], a[2], 255], [0, 0, 0, 0]]
            };
            let bits = u32_at(color, 4);
            let alphas: Option<[u8; 8]> = alpha.map(|a| {
                let (a0, a1) = (a[0] as u32, a[1] as u32);
                let mut t = [a0 as u8, a1 as u8, 0, 0, 0, 0, 0, 0];
                for i in 2..8 {
                    t[i] = if a0 > a1 {
                        ((a0 * (8 - i as u32) + a1 * (i as u32 - 1)) / 7) as u8
                    } else if i < 6 {
                        ((a0 * (6 - i as u32) + a1 * (i as u32 - 1)) / 5) as u8
                    } else if i == 6 {
                        0
                    } else {
                        255
                    };
                }
                t
            });
            let abits = alpha.map(|a| a[2..8].iter().rev().fold(0u64, |acc, &x| (acc << 8) | x as u64));
            for py in 0..4 {
                for px in 0..4 {
                    let (x, y) = (bx * 4 + px, by * 4 + py);
                    if x >= w || y >= h {
                        continue;
                    }
                    let k = py * 4 + px;
                    let mut c = pal[((bits >> (k * 2)) & 3) as usize];
                    if let (Some(t), Some(ab)) = (alphas, abits) {
                        c[3] = t[((ab >> (k * 3)) & 7) as usize];
                    }
                    let o = ((y * w + x) * 4) as usize;
                    out[o..o + 4].copy_from_slice(&c);
                }
            }
        }
    }
    (w, h, out, fourcc)
}

fn png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let mut raw = Vec::new();
    for y in 0..h as usize {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * w as usize * 4..(y + 1) * w as usize * 4]);
    }
    let z = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc(&c).to_be_bytes());
    };
    let mut ih = Vec::new();
    ih.extend_from_slice(&w.to_be_bytes());
    ih.extend_from_slice(&h.to_be_bytes());
    ih.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ih);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::write(path, out).unwrap();
}

fn crc(d: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "measure" {
        return measure(a[2].parse()?, None);
    }
    if a[1] == "build" {
        return measure(a[3].parse()?, Some(&a[2]));
    }
    let unit: usize = a[1].parse()?;
    let frame: usize = a[2].parse()?;
    let player: usize = a[3].parse()?;
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    let units = Dat::new(s.read("arr/units.dat")?, 19876)?;
    let flingy = Dat::new(s.read("arr/flingy.dat")?, 3135)?;
    let sprites = Dat::new(s.read("arr/sprites.dat")?, 3229)?;
    let f = units.get(UNITS_GRAPHICS, unit).unwrap() as usize;
    let sp = flingy.get(FLINGY_SPRITE, f).unwrap() as usize;
    let im = sprites.get(SPRITES_IMAGE, sp).unwrap() as usize;
    let d = s.read(&format!("anim/main_{im:03}.anim"))?;
    let layers = u16_at(&d, 8) as usize;
    let names: Vec<String> =
        (0..10).map(|i| String::from_utf8_lossy(&d[12 + i * 32..12 + (i + 1) * 32]).trim_end_matches('\0').to_string()).collect();
    let e = 12 + 320;
    let frames = u16_at(&d, e) as usize;
    let finfo = u32_at(&d, e + 8) as usize;
    println!("unit {unit}: image {im}, {frames} frames, layers {:?}", &names[..layers]);
    let mut tex = Vec::new();
    for l in 0..layers {
        let t = e + 12 + l * 12;
        let (off, size, tw, th) = (u32_at(&d, t) as usize, u32_at(&d, t + 4) as usize, u16_at(&d, t + 8), u16_at(&d, t + 10));
        if size == 0 {
            tex.push(None);
            continue;
        }
        let (w, h, px, fourcc) = dds(&d[off..off + size]);
        println!("  {}: {tw}x{th} {fourcc}", names[l]);
        tex.push(Some((w, h, px)));
    }
    let fi = finfo + frame * 16;
    let (fx, fy, fw, fh) = (u16_at(&d, fi) as u32, u16_at(&d, fi + 2) as u32, u16_at(&d, fi + 8) as u32, u16_at(&d, fi + 10) as u32);
    // Player colours of tminimap.pcx's first pixels (palette RGB).
    const TEAM: [[u8; 3]; 8] =
        [[244, 4, 4], [12, 72, 204], [44, 180, 148], [136, 64, 156], [248, 140, 20], [112, 48, 20], [204, 224, 208], [252, 252, 56]];
    let team = TEAM[player];
    let (dw, _, diffuse) = tex[0].as_ref().unwrap();
    let mask = tex.get(2).and_then(|t| t.as_ref());
    let mut out = vec![0u8; (fw * fh * 4) as usize];
    for y in 0..fh {
        for x in 0..fw {
            let si = (((fy + y) * dw + fx + x) * 4) as usize;
            let mut c = [diffuse[si], diffuse[si + 1], diffuse[si + 2], diffuse[si + 3]];
            if let Some((mw, _, m)) = mask {
                let m = m[(((fy + y) * mw + fx + x) * 4) as usize] as u32;
                for k in 0..3 {
                    let tinted = c[k] as u32 * team[k] as u32 / 255;
                    c[k] = ((c[k] as u32 * (255 - m) + tinted * m) / 255) as u8;
                }
            }
            let o = ((y * fw + x) * 4) as usize;
            out[o..o + 4].copy_from_slice(&c);
        }
    }
    png(&a[4], fw, fh, &out);
    println!("frame {frame}: {fw}x{fh} at {fx},{fy}");
    Ok(())
}

/// Size of every unit and building's sprite (one frame, diffuse and team
/// colour mask) scaled to fit `size` px, deflated.
fn measure(size: u32, out_path: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    let units = Dat::new(s.read("arr/units.dat")?, 19876)?;
    let flingy = Dat::new(s.read("arr/flingy.dat")?, 3135)?;
    let sprites = Dat::new(s.read("arr/sprites.dat")?, 3229)?;
    let mainsd = s.read("sd/mainsd.anim")?;
    let (mut raw_total, mut packed, mut n, mut failed) = (0usize, Vec::new(), 0, Vec::new());
    let mut index: Vec<(u16, u32, u32)> = Vec::new();
    for u in replay::data::UNITS {
        let f = units.get(UNITS_GRAPHICS, u.id as usize).unwrap() as usize;
        let sp = flingy.get(FLINGY_SPRITE, f).unwrap() as usize;
        let im = sprites.get(SPRITES_IMAGE, sp).unwrap() as usize;
        // Images that share another's graphics have no file of their own:
        // `sd/mainsd.anim` names the image they use (frame count 0, then its id).
        let mut im = im;
        for _ in 0..4 {
            if s.read(&format!("anim/main_{im:03}.anim")).is_ok() {
                break;
            }
            let o = u32_at(&mainsd, 332 + im * 4) as usize;
            if u16_at(&mainsd, o) != 0 {
                break;
            }
            im = u16_at(&mainsd, o + 2) as usize;
        }
        let Ok(d) = s.read(&format!("anim/main_{im:03}.anim")) else {
            failed.push(u.name);
            continue;
        };
        let r = (|| -> Option<(u32, u32, Vec<u8>)> {
            let e = 12 + 320;
            if d.len() < e + 12 + 3 * 12 || &d[..4] != b"ANIM" {
                return None;
            }
            let frames = u16_at(&d, e) as usize;
            let finfo = u32_at(&d, e + 8) as usize;
            let frame = if frames > 12 { 12 } else { 0 };
            let tex = |l: usize| {
                let t = e + 12 + l * 12;
                let (off, size) = (u32_at(&d, t) as usize, u32_at(&d, t + 4) as usize);
                (size >= 128 && off + size <= d.len() && &d[off..off + 4] == b"DDS ").then(|| dds(&d[off..off + size]))
            };
            let (dw, dh, diffuse, _) = tex(0)?;
            // Some sprites (the Archons) have no team colour.
            let mask = tex(2).map(|t| t.2).unwrap_or_else(|| vec![0; diffuse.len()]);
            let fi = finfo + frame * 16;
            let (fx, fy, fw, fh) =
                (u16_at(&d, fi) as u32, u16_at(&d, fi + 2) as u32, u16_at(&d, fi + 8) as u32, u16_at(&d, fi + 10) as u32);
            if fi + 16 > d.len() || fx + fw > dw || fy + fh > dh || fw == 0 {
                return None;
            }
            let k = (fw.max(fh) as f32 / size as f32).max(1.0);
            let (ow, oh) = ((fw as f32 / k) as u32, (fh as f32 / k) as u32);
            let mut out = Vec::with_capacity((ow * oh * 5) as usize);
            for y in 0..oh {
                for x in 0..ow {
                    let (sx, sy) = (fx + (x as f32 * k) as u32, fy + (y as f32 * k) as u32);
                    let i = ((sy * dw + sx) * 4) as usize;
                    out.extend_from_slice(&diffuse[i..i + 4]);
                    out.push(mask[i]);
                }
            }
            Some((ow, oh, out))
        })();
        match r {
            Some((w, h, px)) => {
                index.push((u.id, w, h));
                raw_total += px.len();
                packed.extend(px);
                n += 1;
            }
            None => failed.push(u.name),
        }
    }
    let z = miniz_oxide::deflate::compress_to_vec(&packed, 9);
    if let Some(path) = out_path {
        // BOSP, count, then (id, width, height) per sprite, then the deflated
        // pixels: RGBA and the team colour mask, five bytes a pixel.
        let mut f = b"BOSP".to_vec();
        f.extend_from_slice(&(index.len() as u16).to_le_bytes());
        for (id, w, h) in &index {
            for v in [*id, *w as u16, *h as u16] {
                f.extend_from_slice(&v.to_le_bytes());
            }
        }
        f.extend_from_slice(&z);
        std::fs::write(path, f)?;
    }
    println!("{size} px: {n} sprites, raw {} KB, deflated {} KB; failed {:?}", raw_total / 1024, z.len() / 1024, failed);
    Ok(())
}
