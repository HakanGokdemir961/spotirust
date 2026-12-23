use super::*;

// Five columns, low bit at the top. The extra rows carry Turkish accents.
fn glyph(ch: char) -> Option<[u8; 5]> {
    Some(match ch {
        'A' => [126, 9, 9, 9, 126],
        'B' => [127, 73, 73, 73, 54],
        'C' => [62, 65, 65, 65, 34],
        'D' => [127, 65, 65, 34, 28],
        'E' => [127, 73, 73, 73, 65],
        'F' => [127, 9, 9, 9, 1],
        'G' => [62, 65, 73, 73, 122],
        'H' => [127, 8, 8, 8, 127],
        'I' => [65, 65, 127, 65, 65],
        'J' => [32, 64, 65, 63, 1],
        'K' => [127, 8, 20, 34, 65],
        'L' => [127, 64, 64, 64, 64],
        'M' => [127, 2, 12, 2, 127],
        'N' => [127, 4, 8, 16, 127],
        'O' => [62, 65, 65, 65, 62],
        'P' => [127, 9, 9, 9, 6],
        'Q' => [62, 65, 81, 33, 94],
        'R' => [127, 9, 25, 41, 70],
        'S' => [38, 73, 73, 73, 50],
        'T' => [1, 1, 127, 1, 1],
        'U' => [63, 64, 64, 64, 63],
        'V' => [31, 32, 64, 32, 31],
        'W' => [63, 64, 56, 64, 63],
        'X' => [99, 20, 8, 20, 99],
        'Y' => [7, 8, 112, 8, 7],
        'Z' => [97, 81, 73, 69, 67],
        '0' => [62, 81, 73, 69, 62],
        '1' => [0, 66, 127, 64, 0],
        '2' => [98, 81, 73, 73, 70],
        '3' => [34, 65, 73, 73, 54],
        '4' => [24, 20, 18, 127, 16],
        '5' => [39, 69, 69, 69, 57],
        '6' => [60, 74, 73, 73, 48],
        '7' => [1, 113, 9, 5, 3],
        '8' => [54, 73, 73, 73, 54],
        '9' => [6, 73, 73, 41, 30],
        ' ' => [0; 5],
        '-' | '—' | '−' => [8; 5],
        '.' => [0, 96, 96, 0, 0],
        ',' => [0, 64, 48, 0, 0],
        ':' => [0, 54, 54, 0, 0],
        '/' => [32, 16, 8, 4, 2],
        '(' => [0, 28, 34, 65, 0],
        ')' => [0, 65, 34, 28, 0],
        '\'' | '’' => [0, 0, 3, 0, 0],
        '&' => [54, 73, 85, 34, 80],
        '!' => [0, 0, 95, 0, 0],
        '?' => [2, 1, 81, 9, 6],
        _ => return None,
    })
}

pub(super) fn line(c: &mut Canvas, r: Rect, text: &str, size: i32, ms: u32, color: u32) {
    let chars: Vec<_> = text.replace('i', "İ").to_uppercase().chars().collect();
    let pitch = 6 * size;
    let span = chars.len() as i32 * pitch;
    let shift = if span > r.2 {
        let cycle = (span + pitch * 3) as u32 * 50 + 1500;
        ((ms % cycle).saturating_sub(1500) / 50) as i32
    } else {
        0
    };
    let mut x = r.0 - shift;
    for &ch in chars.iter().chain([' '; 3].iter()).chain(chars.iter()) {
        if x >= r.0 + r.2 {
            break;
        }
        if x + pitch > r.0 {
            let base = match ch {
                'Ç' => 'C',
                'Ş' => 'S',
                'İ' => 'I',
                'Ğ' => 'G',
                'Ü' => 'U',
                'Ö' => 'O',
                v => v,
            };
            let dot = |i: i32, j: i32| {
                let px = x + i * size;
                if px >= r.0 && px + size <= r.0 + r.2 {
                    c.fill(Rect(px, r.1 + j * size, size, size), color);
                }
            };
            match ch {
                'Ç' | 'Ş' => {
                    dot(2, 7);
                    dot(1, 8);
                }
                'Ü' | 'Ö' => {
                    dot(1, -2);
                    dot(3, -2);
                }
                'Ğ' => {
                    dot(1, -2);
                    dot(2, -1);
                    dot(3, -2);
                }
                'İ' => dot(2, -2),
                _ => {}
            }
            if let Some(columns) = glyph(base) {
                for (i, bits) in columns.into_iter().enumerate() {
                    for j in 0..7 {
                        if bits & (1 << j) != 0 {
                            dot(i as i32, j);
                        }
                    }
                }
            } else if x >= r.0 && x + pitch <= r.0 + r.2 {
                c.center(
                    Rect(x, r.1 - size, pitch, 9 * size),
                    &ch.to_string(),
                    8 * size,
                    600,
                    color,
                );
            }
        }
        x += pitch;
        if span <= r.2 && x >= r.0 + span {
            break;
        }
    }
}

pub(super) fn time(c: &mut Canvas, ms: u32) {
    let value = format!("{:02}:{:02}", ms / 60000, ms / 1000 % 60);
    if value.len() > 5 {
        line(c, Rect(121, 21, 65, 7), &value, 1, 0, ICE);
        return;
    }
    let mut x = 121;
    for ch in value.bytes() {
        if ch == b':' {
            for y in [20, 28] {
                c.fill(Rect(x + 1, y, 2, 2), ICE);
            }
            x += 6;
            continue;
        }
        let mask = [0x3f, 6, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 7, 0x7f, 0x6f][(ch - b'0') as usize];
        for (i, (dx, dy, w, h)) in [
            (2, 0, 7, 2),
            (9, 2, 2, 6),
            (9, 10, 2, 6),
            (2, 16, 7, 2),
            (0, 10, 2, 6),
            (0, 2, 2, 6),
            (2, 8, 7, 2),
        ]
        .into_iter()
        .enumerate()
        {
            c.fill(
                Rect(x + dx, 16 + dy, w, h),
                if mask & (1 << i) != 0 { ICE } else { 0x0b3049 },
            );
        }
        x += 14;
    }
}
