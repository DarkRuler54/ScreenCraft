//! The app's mark as raw RGBA pixels (no dependencies, also used by the build scripts for the .exe icon).

/// The app's own mark: a rounded square with a red capture dot and a frame corner.
pub fn app_icon_rgba(size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let r = s * 0.2;
            let dx = (fx - s / 2.0).abs() - (s / 2.0 - r);
            let dy = (fy - s / 2.0).abs() - (s / 2.0 - r);
            let d = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - r;
            let a = (0.5 - d).clamp(0.0, 1.0);
            let i = ((y * size + x) * 4) as usize;
            if a > 0.0 {
                let t = fy / s;
                let col = [
                    (0x06 as f32 * (1.0 - t) + 0x08 as f32 * t) as u8,
                    (0x99 as f32 * (1.0 - t) + 0x7A as f32 * t) as u8,
                    (0xEF as f32 * (1.0 - t) + 0xCB as f32 * t) as u8,
                ];
                out[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], (a * 255.0) as u8]);
            }
            // red dot
            let dd = ((fx - s * 0.5).powi(2) + (fy - s * 0.5).powi(2)).sqrt();
            let da = (s * 0.19 - dd + 0.5).clamp(0.0, 1.0);
            if da > 0.0 {
                out[i] = (0xE8 as f32 * da + out[i] as f32 * (1.0 - da)) as u8;
                out[i + 1] = (0x3D as f32 * da + out[i + 1] as f32 * (1.0 - da)) as u8;
                out[i + 2] = (0x30 as f32 * da + out[i + 2] as f32 * (1.0 - da)) as u8;
            }
            // white frame corners
            let m = s * 0.2;
            let len = s * 0.2;
            let th = (s * 0.06).max(1.0);
            let corner = |cx: f32, cy: f32, sx: f32, sy: f32| -> bool {
                let lx = (fx - cx) * sx;
                let ly = (fy - cy) * sy;
                (lx >= 0.0 && lx <= len && ly >= 0.0 && ly <= th)
                    || (ly >= 0.0 && ly <= len && lx >= 0.0 && lx <= th)
            };
            if corner(m, m, 1.0, 1.0)
                || corner(s - m, m, -1.0, 1.0)
                || corner(m, s - m, 1.0, -1.0)
                || corner(s - m, s - m, -1.0, -1.0)
            {
                out[i..i + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
    }
    out
}
