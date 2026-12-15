//! App icons as PNG data URLs.
//!
//! The shell's image factory draws an icon for anything it can name: an exe, a shortcut,
//! a Store app in the Apps folder. One code path for all of them. The bitmap comes back
//! as premultiplied BGRA and is turned into a plain PNG for the web view.
//!
//! Shell thread only.

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY};

use crate::util::wide;

static CACHE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

struct Image {
    width: usize,
    height: usize,
    /// RGBA, straight alpha
    pixels: Vec<u8>,
}

fn read_bitmap(bitmap: HBITMAP) -> Option<Image> {
    unsafe {
        let mut header = BITMAP::default();
        let size = std::mem::size_of::<BITMAP>() as i32;
        if GetObjectW(bitmap.into(), size, Some(&mut header as *mut BITMAP as *mut core::ffi::c_void)) == 0 {
            return None;
        }
        let (width, height) = (header.bmWidth, header.bmHeight.abs());
        if width <= 0 || height <= 0 {
            return None;
        }

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // negative: rows from the top down
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let screen = GetDC(None);
        let rows = GetDIBits(
            screen,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut core::ffi::c_void),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        if rows == 0 {
            return None;
        }

        // Old icons have no alpha channel at all and come back with every alpha at zero.
        let opaque = pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 0);
        for px in pixels.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            if opaque {
                px[3] = 255;
            } else if px[3] != 0 && px[3] != 255 {
                let alpha = px[3] as u32;
                for channel in &mut px[..3] {
                    *channel = ((*channel as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        Some(Image { width: width as usize, height: height as usize, pixels })
    }
}

/// When a Start menu shortcut has no icon as large as asked for, the Apps folder hands
/// back the small one inside a picture frame: a faint white outline, two pixels wide,
/// around the edge of the canvas. Nothing else it draws looks like that, so it is
/// recognised by its four sides and wiped, and `trim` then deals with what is left.
fn strip_frame(image: &mut Image) {
    const BAND: usize = 3;
    let (w, h) = (image.width, image.height);
    if w < 32 || h < 32 {
        return;
    }
    let at = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * w + x) * 4;
        [image.pixels[i], image.pixels[i + 1], image.pixels[i + 2], image.pixels[i + 3]]
    };
    let outline = |px: [u8; 4]| px[3] > 12 && px[3] < 128 && px[0] > 200 && px[1] > 200 && px[2] > 200;
    let clear = |px: [u8; 4]| px[3] == 0;

    let sides = [(w / 2, 0), (w / 2, h - 1), (0, h / 2), (w - 1, h / 2)];
    let inside = [(w / 2, BAND + 1), (w / 2, h - BAND - 2), (BAND + 1, h / 2), (w - BAND - 2, h / 2)];
    if !sides.iter().all(|&(x, y)| outline(at(x, y))) || !inside.iter().all(|&(x, y)| clear(at(x, y))) {
        return;
    }
    for y in 0..h {
        for x in 0..w {
            if x < BAND || y < BAND || x >= w - BAND || y >= h - BAND {
                image.pixels[(y * w + x) * 4 + 3] = 0;
            }
        }
    }
}

/// Programs that only ship a small icon get it back centred on a large empty canvas.
/// Cut the canvas down to the drawing so it fills its slot on the dock like the others.
fn trim(image: Image) -> Image {
    let (mut left, mut top, mut right, mut bottom) = (image.width, image.height, 0usize, 0usize);
    for y in 0..image.height {
        for x in 0..image.width {
            if image.pixels[(y * image.width + x) * 4 + 3] > 8 {
                left = left.min(x);
                right = right.max(x + 1);
                top = top.min(y);
                bottom = bottom.max(y + 1);
            }
        }
    }
    if right <= left || bottom <= top {
        return image;
    }
    let side = (right - left).max(bottom - top);
    // leave icons alone that use most of the canvas already
    if side * 10 >= image.width * 8 {
        return image;
    }
    // a square around the drawing, kept inside the canvas
    let cx = (left + right) / 2;
    let cy = (top + bottom) / 2;
    let x0 = cx.saturating_sub(side / 2).min(image.width - side);
    let y0 = cy.saturating_sub(side / 2).min(image.height - side);

    let mut pixels = Vec::with_capacity(side * side * 4);
    for y in y0..y0 + side {
        let row = (y * image.width + x0) * 4;
        pixels.extend_from_slice(&image.pixels[row..row + side * 4]);
    }
    Image { width: side, height: side, pixels }
}

fn encode(image: &Image) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.width as u32, image.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&image.pixels).ok()?;
    }
    Some(out)
}

fn draw(source: &str, size: i32) -> Option<String> {
    let path = wide(source);
    let mut image = unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None::<&IBindCtx>).ok()?;
        let bitmap = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY).ok()?;
        let image = read_bitmap(bitmap);
        let _ = DeleteObject(bitmap.into());
        image?
    };
    strip_frame(&mut image);
    let png = encode(&trim(image))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{encoded}"))
}

/// A data URL for the icon of `source`, or `None` when the shell has nothing for it.
pub fn data_url(source: &str) -> Option<String> {
    if let Ok(cache) = CACHE.lock() {
        if let Some(found) = cache.as_ref().and_then(|map| map.get(source)) {
            return Some(found.clone());
        }
    }
    // 96 px covers a 64 px icon magnified on a 150 % display
    let url = draw(source, 96)?;
    if let Ok(mut cache) = CACHE.lock() {
        cache.get_or_insert_with(HashMap::new).insert(source.to_string(), url.clone());
    }
    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(side: usize) -> Image {
        Image { width: side, height: side, pixels: vec![0; side * side * 4] }
    }

    fn paint(image: &mut Image, x0: usize, y0: usize, side: usize, colour: [u8; 4]) {
        for y in y0..y0 + side {
            for x in x0..x0 + side {
                let i = (y * image.width + x) * 4;
                image.pixels[i..i + 4].copy_from_slice(&colour);
            }
        }
    }

    #[test]
    fn a_framed_small_icon_is_cut_out_of_its_frame() {
        let mut image = canvas(96);
        // the outline first, then the hole in it, then the icon in the middle
        paint(&mut image, 0, 0, 96, [255, 255, 255, 48]);
        paint(&mut image, 2, 2, 92, [0, 0, 0, 0]);
        paint(&mut image, 32, 32, 32, [200, 40, 40, 255]);

        strip_frame(&mut image);
        let image = trim(image);
        assert_eq!((image.width, image.height), (32, 32));
        assert_eq!(&image.pixels[..4], &[200, 40, 40, 255]);
    }

    #[test]
    fn an_icon_that_fills_the_canvas_is_left_alone() {
        let mut image = canvas(96);
        paint(&mut image, 4, 4, 88, [40, 90, 200, 255]);
        strip_frame(&mut image);
        let image = trim(image);
        assert_eq!(image.width, 96);
        assert_eq!(image.pixels[(4 * 96 + 4) * 4 + 3], 255);
    }
}
