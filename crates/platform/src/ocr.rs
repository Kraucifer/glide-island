//! The text in a picture, read by Windows itself: nothing leaves the computer. Every language Windows can read here
//! has a go, and for each word the reading that suits it is taken, so that Russian with English names comes out right.
use crate::image::Pixels;
use smooth_core::reading::{merge, Word};
use smooth_core::rect;
use windows::core::*;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

/// Small letters are read better when they are larger; a picture this large (in pixels) is large enough.
const LARGE: u32 = 6_000_000;

/// The languages Windows can read here, as `ru` or `en-US`.
pub fn languages() -> Vec<String> {
    OcrEngine::AvailableRecognizerLanguages().map(|v| v.into_iter().filter_map(|l| Some(l.LanguageTag().ok()?.to_string())).collect()).unwrap_or_default()
}

fn double(p: &Pixels) -> Pixels {
    let (w, h) = (p.w as usize, p.h as usize);
    let mut out = vec![0u8; w * h * 16];
    // Between the pixels, not on them: letters keep their smooth edges.
    for y in 0..h * 2 {
        let (y0, y1) = ((y.saturating_sub(1) / 2).min(h - 1), (y.div_ceil(2)).min(h - 1));
        let wy = if y % 2 == 0 { (1, 3) } else { (3, 1) };
        let (ya, yb) = if y % 2 == 0 { (y0, y / 2) } else { (y / 2, y1) };
        for x in 0..w * 2 {
            let (xa, xb, wx) = if x % 2 == 0 { ((x / 2).saturating_sub(1), x / 2, (1, 3)) } else { (x / 2, (x / 2 + 1).min(w - 1), (3, 1)) };
            for c in 0..4 {
                let at = |x: usize, y: usize| p.bgra[(y * w + x) * 4 + c] as u32;
                let v = (at(xa, ya) * wx.0 + at(xb, ya) * wx.1) * wy.0 + (at(xa, yb) * wx.0 + at(xb, yb) * wx.1) * wy.1;
                out[(y * w * 2 + x) * 4 + c] = ((v + 8) / 16) as u8;
            }
        }
    }
    Pixels { w: p.w * 2, h: p.h * 2, bgra: out }
}

/// The words of the picture in the order they are read, with their places in its pixels. Slow: for a worker thread.
pub fn read(p: &Pixels) -> Result<Vec<Word>> {
    let most = OcrEngine::MaxImageDimension()?;
    let k = if p.w * p.h * 4 <= LARGE && p.w.max(p.h) * 2 <= most { 2 } else { 1 };
    let big;
    let p = if k == 2 {
        big = double(p);
        &big
    } else if p.w.max(p.h) > most {
        return Err(Error::empty());
    } else {
        p
    };
    let w = DataWriter::new()?;
    w.WriteBytes(&p.bgra)?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
    let mut all: Vec<(String, Vec<Word>)> = vec![];
    for l in OcrEngine::AvailableRecognizerLanguages()? {
        let tag = l.LanguageTag()?.to_string();
        let Ok(e) = OcrEngine::TryCreateFromLanguage(&l) else { continue };
        let r = e.RecognizeAsync(&bmp)?.join()?;
        let mut words = vec![];
        for (n, line) in r.Lines()?.into_iter().enumerate() {
            for w in line.Words()? {
                let b = w.BoundingRect()?;
                let k = k as f32;
                words.push(Word { text: w.Text()?.to_string(), at: rect(b.X / k, b.Y / k, b.Width / k, b.Height / k), line: n });
            }
        }
        all.push((tag, words));
    }
    if all.is_empty() {
        return Err(Error::empty());
    }
    if std::env::var("SMOOTH_OCR").is_ok() {
        for (t, w) in &all {
            println!("--- {t}: {}", smooth_core::reading::text(w));
        }
    }
    Ok(merge(all))
}
