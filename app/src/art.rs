//! Colours, procedural wallpaper and icon decoding.

use rust_glass::prelude::*;
use rust_glass::WindowIcon;
use std::io::Cursor;

pub const ACCENT: Color = Color::hex(0x9B5CFF);
pub const CYAN: Color = Color::hex(0x38BDF8);
pub const GREEN: Color = Color::hex(0x34D399);
pub const AMBER: Color = Color::hex(0xFBBF24);
pub const PINK: Color = Color::hex(0xF472B6);
pub const BLUE: Color = Color::hex(0x60A5FA);

pub const WALLPAPER_W: u32 = 600;
pub const WALLPAPER_H: u32 = 375;

pub struct Feature {
    pub icon: Icon,
    pub color: Color,
    pub title: &'static str,
    pub text: &'static str,
}

pub const FEATURES: [Feature; 4] = [
    Feature {
        icon: Icon::Drop,
        color: ACCENT,
        title: "Liquid Glass interface",
        text: "GPU-rendered glass that blurs, bends and lights up what is behind it, built with rust-glass.",
    },
    Feature {
        icon: Icon::User,
        color: CYAN,
        title: "Ely.by sign-in",
        text: "OAuth 2.0 with PKCE on a local callback. No Microsoft account and no client secret needed.",
    },
    Feature {
        icon: Icon::Flash,
        color: AMBER,
        title: "Native Rust engine",
        text: "Horizon renders worlds natively without a Java runtime. Rendering, physics and world gen in Rust.",
    },
    Feature {
        icon: Icon::Layers,
        color: GREEN,
        title: "Your game, your files",
        text: "Worlds, options, resource packs and screenshots stay in one folder that you choose.",
    },
];

/// A dark aurora-nebula backdrop: rich colour for the glass to refract.
pub fn wallpaper_rgba(w: u32, h: u32) -> Vec<u8> {
    // (x, y, radius, colour, intensity); coordinates are fractions of height.
    let blobs: [(f32, f32, f32, [f32; 3], f32); 6] = [
        (0.72, 0.20, 0.55, [0.48, 0.24, 1.00], 0.95),
        (0.16, 0.80, 0.52, [0.06, 0.65, 0.95], 0.60),
        (0.90, 0.86, 0.44, [0.96, 0.20, 0.62], 0.52),
        (0.08, 0.10, 0.32, [1.00, 0.48, 0.16], 0.30),
        (0.52, 0.56, 0.38, [0.05, 0.55, 0.50], 0.22),
        (0.42, 0.98, 0.42, [0.36, 0.20, 0.88], 0.42),
    ];
    let aspect = w as f32 / h as f32;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for py in 0..h {
        let v = (py as f32 + 0.5) / h as f32;
        let y = v * 1.0;
        for px in 0..w {
            let u = (px as f32 + 0.5) / w as f32;
            let x = u * aspect;
            // Base vertical gradient: deep indigo night to near-black violet.
            let mut r = 0.030 + 0.020 * (1.0 - v);
            let mut g = 0.020 + 0.012 * (1.0 - v);
            let mut b = 0.070 + 0.075 * (1.0 - v);
            for (bx, by, br, c, k) in blobs {
                let dx = x - bx * aspect;
                let dy = y - by;
                let d = (dx * dx + dy * dy).sqrt() / br;
                if d < 1.0 {
                    let t = 1.0 - d;
                    let glow = t * t * (3.0 - 2.0 * t) * t * k;
                    r += c[0] * glow;
                    g += c[1] * glow;
                    b += c[2] * glow;
                }
            }
            // Soft aurora ribbons sweeping across the sky.
            let ribbon = ((x * 2.1 - y * 3.6 + 0.4).sin() * 0.5 + 0.5).powi(8) * 0.10;
            r += 0.35 * ribbon;
            g += 0.22 * ribbon;
            b += 0.90 * ribbon;
            let ribbon2 = ((x * 1.3 + y * 2.8 - 1.1).sin() * 0.5 + 0.5).powi(12) * 0.08;
            r += 0.10 * ribbon2;
            g += 0.55 * ribbon2;
            b += 0.70 * ribbon2;
            // Sparse stars.
            let mut seed = (py.wrapping_mul(374_761_393)).wrapping_add((px.wrapping_mul(668_265_263)));
            seed ^= seed >> 13;
            seed = seed.wrapping_mul(1_274_126_177);
            seed ^= seed >> 16;
            if seed % 1000 < 3 {
                let star = 0.30 + ((seed >> 8) % 120) as f32 / 200.0;
                r += star;
                g += star;
                b += star * 1.05;
            }
            // Gentle vignette keeps the corners quiet.
            let cx = u * 2.0 - 1.0;
            let cy = v * 2.0 - 1.0;
            let vignette = 1.0 - 0.30 * (cx * cx + cy * cy).min(1.6);
            // A touch of dithering avoids banding in the dark gradients.
            let dither = (((seed >> 4) % 5) as f32 - 2.0) / 255.0;
            let to_byte = |c: f32| ((c * vignette + dither).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            out.push(to_byte(r));
            out.push(to_byte(g));
            out.push(to_byte(b));
            out.push(255);
        }
    }
    out
}

/// Decodes an 8-bit PNG into RGBA pixels.
pub fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let channels = info.color_type.samples();
    let mut rgba = Vec::with_capacity((info.width * info.height * 4) as usize);
    for p in buffer[..info.buffer_size()].chunks_exact(channels) {
        match channels {
            4 => rgba.extend_from_slice(&[p[0], p[1], p[2], p[3]]),
            3 => rgba.extend_from_slice(&[p[0], p[1], p[2], 255]),
            2 => rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]]),
            _ => rgba.extend_from_slice(&[p[0], p[0], p[0], 255]),
        }
    }
    Some((info.width, info.height, rgba))
}

/// The window and task-bar icon, embedded in the executable.
pub fn window_icon() -> Option<WindowIcon> {
    let bytes = include_bytes!("../assets/icon-256.png");
    let (width, height, rgba) = decode_png(bytes)?;
    Some(WindowIcon { width, height, rgba })
}
