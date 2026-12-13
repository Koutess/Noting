pub const SIZE: u32 = 256;

pub fn render(size: u32) -> Vec<u8> {
    let ss = 2;
    let hi = size * ss;
    let raw = render_raw(hi);
    let mut out = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let mut acc = [0u32; 4];
            for dy in 0..ss {
                for dx in 0..ss {
                    let i = (((y * ss + dy) * hi + (x * ss + dx)) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += raw[i + c] as u32;
                    }
                }
            }
            let n = ss * ss;
            let i = ((y * size + x) * 4) as usize;
            for c in 0..4 {
                out[i + c] = (acc[c] / n) as u8;
            }
        }
    }
    out
}

fn render_raw(size: u32) -> Vec<u8> {
    let f = size as f32;
    let n = size as i32;
    let mut buf = vec![0u8; (size * size * 4) as usize];

    let bg = [0x6C, 0x5C, 0xE7, 0xFF];
    let radius = f * 0.2;

    for y in 0..n {
        for x in 0..n {
            if in_rounded_rect(x as f32, y as f32, f, f, radius) {
                let i = ((y * n + x) * 4) as usize;
                buf[i..i + 4].copy_from_slice(&bg);
            }
        }
    }

    let left = f * 0.30;
    let right = f * 0.70;
    let top = f * 0.24;
    let bottom = f * 0.76;
    let stroke = f * 0.085;

    for y in 0..n {
        for x in 0..n {
            let fx = x as f32;
            let fy = y as f32;
            if fx < left - stroke || fx > right + stroke || fy < top || fy > bottom {
                continue;
            }
            let in_left = (fx - left).abs() <= stroke * 0.5;
            let in_right = (fx - right).abs() <= stroke * 0.5;
            let t = (fy - top) / (bottom - top);
            let diag_x = left + t * (right - left);
            let in_diag = (fx - diag_x).abs() <= stroke * 0.5;

            if in_left || in_right || in_diag {
                let i = ((y * n + x) * 4) as usize;
                buf[i..i + 4].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
            }
        }
    }
    buf
}

fn in_rounded_rect(px: f32, py: f32, w: f32, h: f32, r: f32) -> bool {
    if px < 0.0 || py < 0.0 || px > w || py > h {
        return false;
    }
    let left = px < r;
    let right = px > w - r;
    let top = py < r;
    let bottom = py > h - r;

    let corner = match (left, right, top, bottom) {
        (true, false, true, false) => Some((r, r)),
        (false, true, true, false) => Some((w - r, r)),
        (true, false, false, true) => Some((r, h - r)),
        (false, true, false, true) => Some((w - r, h - r)),
        _ => None,
    };

    match corner {
        Some((cx, cy)) => {
            let dx = px - cx;
            let dy = py - cy;
            dx * dx + dy * dy <= r * r
        }
        None => true,
    }
}
