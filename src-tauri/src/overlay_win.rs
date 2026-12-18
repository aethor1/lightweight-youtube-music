use std::{cell::RefCell, time::Instant};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{
            Direct2D::{
                Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT},
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
                D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
            },
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{
                AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
                DeleteDC, DeleteObject, GdiFlush, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
                MonitorFromWindow, SelectObject,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub text: String,
    pub light: Vec<(usize, usize, f64)>,
    pub font: String,
    pub size: f64,
    pub color: String,
    pub style: String,
    pub effect: String,
    pub place: String,
    pub jitter: (f64, f64),
    pub tilt: f64,
}

const ZONE: (f64, f64) = (0.32, 0.26);
const FADE_IN: f64 = 0.6;
const FADE_OUT: f64 = 0.5;

struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Surface {
    fn new(w: i32, h: i32) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bmp = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) => b,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let old = SelectObject(dc, bmp.into());
            Ok(Self { dc, bmp, old, bits: bits.cast(), w, h })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct Line {
    surface: Surface,
    layout: IDWriteTextLayout,
    under: Vec<u32>,
    origin: Vector2,
    turn: Matrix3x2,
    size: f64,
    x: i32,
}

struct Anim {
    start: Instant,
    secs: f64,
    alpha: (f64, f64),
    y: (f64, f64),
}

struct Slot {
    hwnd: HWND,
    line: Option<Line>,
    alpha: f64,
    y: f64,
    anim: Option<Anim>,
}

struct Overlay {
    dw: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    slots: [Slot; 2],
    cur: usize,
    last: Option<Look>,
}

thread_local! {
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
}

pub fn show(look: Option<&Look>) {
    OVERLAY.with_borrow_mut(|o| {
        if o.is_none() {
            if look.is_none() {
                return;
            }
            *o = Overlay::new().ok();
        }
        if let Some(o) = o {
            let _ = o.show(look);
        }
    });
}

impl Overlay {
    fn new() -> Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let rt = d2d.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self { dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, rt, slots: [Slot::new()?, Slot::new()?], cur: 0, last: None })
        }
    }

    fn show(&mut self, look: Option<&Look>) -> Result<()> {
        let Some(look) = look else {
            if self.last.take().is_some() {
                self.slots[self.cur].fade_out();
            }
            return Ok(());
        };
        let unlit = |l: &Look| Look { light: Vec::new(), ..l.clone() };
        if self.last.as_ref().is_some_and(|l| unlit(l) == unlit(look)) {
            let slot = &mut self.slots[self.cur];
            if let Some(line) = &mut slot.line {
                paint(&self.rt, line, look)?;
            }
            slot.present();
        } else {
            if self.last.take().is_some() {
                self.slots[self.cur].fade_out();
            }
            let (line, y) = compose(&self.dw, &self.rt, look)?;
            self.cur ^= 1;
            self.slots[self.cur].fade_in(line, y);
        }
        self.last = Some(look.clone());
        Ok(())
    }
}

impl Slot {
    fn new() -> Result<Self> {
        unsafe {
            let module = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module, lpszClassName: w!("MusicLyricsOverlay"), ..Default::default() });
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("MusicLyricsOverlay"),
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module),
                None,
            )?;
            Ok(Self { hwnd, line: None, alpha: 0.0, y: 0.0, anim: None })
        }
    }

    fn fade_in(&mut self, line: Line, y: f64) {
        let from = y + drift(line.size);
        self.line = Some(line);
        (self.alpha, self.y) = (0.0, from);
        self.present();
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.animate(FADE_IN, 1.0, y);
    }

    fn fade_out(&mut self) {
        if let Some(line) = &self.line {
            let to = self.y - drift(line.size);
            self.animate(FADE_OUT, 0.0, to);
        }
    }

    fn animate(&mut self, secs: f64, alpha: f64, y: f64) {
        self.anim = Some(Anim { start: Instant::now(), secs, alpha: (self.alpha, alpha), y: (self.y, y) });
        unsafe { SetTimer(Some(self.hwnd), 1, USER_TIMER_MINIMUM, None) };
    }

    fn step(&mut self) {
        let Some(a) = &self.anim else { return };
        let t = (a.start.elapsed().as_secs_f64() / a.secs).min(1.0);
        let ease = t * t * (3.0 - 2.0 * t);
        self.alpha = a.alpha.0 + (a.alpha.1 - a.alpha.0) * ease;
        self.y = a.y.0 + (a.y.1 - a.y.0) * ease;
        self.present();
        if t >= 1.0 {
            self.anim = None;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), 1);
                if self.alpha <= 0.0 {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    self.line = None;
                }
            }
        }
    }

    fn present(&self) {
        let Some(line) = &self.line else { return };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: (self.alpha * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        let at = POINT { x: line.x, y: self.y.round() as i32 };
        let size = SIZE { cx: line.surface.w, cy: line.surface.h };
        unsafe {
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&at),
                Some(&size),
                Some(line.surface.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TIMER {
        OVERLAY.with(|o| {
            if let Ok(mut o) = o.try_borrow_mut() {
                if let Some(slot) = o.as_mut().and_then(|o| o.slots.iter_mut().find(|s| s.hwnd == hwnd)) {
                    slot.step();
                }
            }
        });
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn drift(size: f64) -> f64 {
    size * 0.5
}

fn compose(dw: &IDWriteFactory, rt: &ID2D1DCRenderTarget, look: &Look) -> Result<(Line, f64)> {
    let (area, scale) = screen();
    let size = look.size.clamp(8.0, 200.0) * scale;
    let side = look.place.ends_with("left") || look.place.ends_with("right");
    let max_w = area.2 * if side { ZONE.0 - 0.04 } else { 0.8 };
    let layout = layout(dw, look, size, max_w)?;
    let mut m = DWRITE_TEXT_METRICS::default();
    unsafe { layout.GetMetrics(&mut m)? };
    let (w, h) = (m.width.ceil() as f64 + 8.0, m.height.ceil() as f64 + 4.0);
    unsafe { layout.SetMaxWidth(w as f32)? };
    let pad = size * if look.effect == "box" { 0.45 } else { 0.5 };
    let a = look.tilt.abs().to_radians();
    let pw = (w * a.cos() + h * a.sin() + 2.0 * pad).ceil();
    let ph = (w * a.sin() + h * a.cos() + 2.0 * pad).ceil();
    let (x, y) = spot(area, (pw, ph), &look.place, look.jitter);
    let mut line = Line {
        surface: Surface::new(pw as i32, ph as i32)?,
        layout,
        under: Vec::new(),
        origin: Vector2 { X: ((pw - w) / 2.0) as f32, Y: ((ph - h) / 2.0) as f32 },
        turn: turn(look.tilt, pw / 2.0, ph / 2.0),
        size,
        x: x.round() as i32,
    };
    line.under = under(rt, &mut line, look)?;
    paint(rt, &mut line, look)?;
    Ok((line, y))
}

fn screen() -> ((f64, f64, f64, f64), f64) {
    unsafe {
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dpi, mut dpi_y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let r = info.rcWork;
        ((r.left as f64, r.top as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64), dpi as f64 / 96.0)
    }
}

fn spot(area: (f64, f64, f64, f64), panel: (f64, f64), place: &str, jitter: (f64, f64)) -> (f64, f64) {
    let ((ax, ay, sw, sh), (pw, ph)) = (area, panel);
    let margin = sw.min(sh) * 0.03;
    let dx = margin + (sw * ZONE.0 - margin - pw).max(0.0) * jitter.0.clamp(0.0, 1.0);
    let dy = margin + (sh * ZONE.1 - margin - ph).max(0.0) * jitter.1.clamp(0.0, 1.0);
    let (left, right) = (place.ends_with("left"), place.ends_with("right"));
    let x = if left {
        ax + dx
    } else if right {
        ax + sw - dx - pw
    } else {
        ax + (sw - pw) / 2.0
    };
    let y = if place.starts_with("top") {
        ay + dy
    } else if left || right {
        ay + sh - dy - ph
    } else {
        ay + sh * 0.92 - ph
    };
    (x, y)
}

fn turn(tilt: f64, cx: f64, cy: f64) -> Matrix3x2 {
    let (s, c) = (-tilt).to_radians().sin_cos();
    Matrix3x2 {
        M11: c as f32,
        M12: s as f32,
        M21: -s as f32,
        M22: c as f32,
        M31: (cx - c * cx + s * cy) as f32,
        M32: (cy - s * cx - c * cy) as f32,
    }
}

fn layout(dw: &IDWriteFactory, look: &Look, size: f64, max_w: f64) -> Result<IDWriteTextLayout> {
    unsafe {
        let mut fonts = None;
        dw.GetSystemFontCollection(&mut fonts, false)?;
        let family = HSTRING::from(&look.font);
        let (mut index, mut found) = (0, BOOL(0));
        if let Some(fonts) = &fonts {
            fonts.FindFamilyName(&family, &mut index, &mut found)?;
        }
        let family = if found.as_bool() { family } else { HSTRING::from("Segoe UI") };
        let format = dw.CreateTextFormat(
            &family,
            None,
            if look.style.contains("bold") { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL },
            if look.style.contains("italic") { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL },
            DWRITE_FONT_STRETCH_NORMAL,
            size as f32,
            w!("en-us"),
        )?;
        format.SetTextAlignment(if look.place.ends_with("left") {
            DWRITE_TEXT_ALIGNMENT_LEADING
        } else if look.place.ends_with("right") {
            DWRITE_TEXT_ALIGNMENT_TRAILING
        } else {
            DWRITE_TEXT_ALIGNMENT_CENTER
        })?;
        let text: Vec<u16> = look.text.encode_utf16().collect();
        dw.CreateTextLayout(&text, &format, max_w as f32, 10_000.0)
    }
}

fn under(rt: &ID2D1DCRenderTarget, line: &mut Line, look: &Look) -> Result<Vec<u32>> {
    let (w, h) = (line.surface.w as usize, line.surface.h as usize);
    let glow = look.effect == "glow";
    match look.effect.as_str() {
        "box" => return Ok(vec![premultiply((0.0, 0.0, 0.0), 0.55); w * h]),
        "glow" | "outline" => {}
        _ => return Ok(Vec::new()),
    }
    let r = line.size * if glow { 0.025 } else { 0.07 };
    let spokes = (r * 6.0).ceil().clamp(8.0, 48.0) as usize;
    draw(rt, line, |rt, line| {
        let white = color((1.0, 1.0, 1.0), 1.0);
        for i in 0..spokes {
            let (s, c) = (i as f64 / spokes as f64 * std::f64::consts::TAU).sin_cos();
            text(rt, line, (r * c, r * s), white, &[])?;
        }
        Ok(())
    })?;
    let edge: Vec<f32> = line.surface.pixels().iter().map(|p| (p >> 24) as f32 / 255.0).collect();
    if !glow {
        return Ok(edge.iter().map(|&a| premultiply((0.0, 0.0, 0.0), a as f64)).collect());
    }
    let ink = hex(&look.color).unwrap_or((1.0, 1.0, 1.0));
    let halo = blur(edge.clone(), w, h, line.size * 0.12);
    Ok(edge.iter().zip(halo).map(|(&e, g)| premultiply(ink, (e + g * (1.0 - e)) as f64)).collect())
}

fn paint(rt: &ID2D1DCRenderTarget, line: &mut Line, look: &Look) -> Result<()> {
    let (r, g, b) = hex(&look.color).unwrap_or((1.0, 1.0, 1.0));
    let glow = look.effect == "glow";
    let lit: Vec<_> = look
        .light
        .iter()
        .map(|&(a, b2, l)| {
            let l = l.clamp(0.0, 1.0);
            let mix = |c: f64| c + (1.0 - c) * 0.85 * l;
            (a, b2, if glow { color((mix(r), mix(g), mix(b)), 1.0) } else { color((r, g, b), 0.45 + 0.55 * l) })
        })
        .collect();
    let base = color((r, g, b), if glow { 1.0 } else { 0.45 });
    draw(rt, line, |rt, line| {
        if look.effect == "shadow" {
            let dark = |c: D2D1_COLOR_F| color((0.0, 0.0, 0.0), c.a as f64 * 0.85);
            let shade: Vec<_> = lit.iter().map(|&(a, b, c)| (a, b, dark(c))).collect();
            let off = line.size / 14.0;
            text(rt, line, (off, off), dark(base), &shade)?;
        }
        text(rt, line, (0.0, 0.0), base, &lit)
    })?;
    let Line { surface, under, .. } = line;
    for (top, &below) in surface.pixels().iter_mut().zip(under.iter()) {
        *top = over(*top, below);
    }
    Ok(())
}

fn draw(rt: &ID2D1DCRenderTarget, line: &Line, f: impl FnOnce(&ID2D1DCRenderTarget, &Line) -> Result<()>) -> Result<()> {
    unsafe {
        rt.BindDC(line.surface.dc, &RECT { left: 0, top: 0, right: line.surface.w, bottom: line.surface.h })?;
        rt.BeginDraw();
        rt.SetTransform(&line.turn);
        rt.Clear(Some(&D2D1_COLOR_F::default()));
        let drawn = f(rt, line);
        rt.EndDraw(None, None)?;
        drawn
    }
}

fn text(rt: &ID2D1DCRenderTarget, line: &Line, off: (f64, f64), base: D2D1_COLOR_F, words: &[(usize, usize, D2D1_COLOR_F)]) -> Result<()> {
    unsafe {
        line.layout.SetDrawingEffect(None, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
        for &(a, b, c) in words {
            let brush = rt.CreateSolidColorBrush(&c, None)?;
            line.layout.SetDrawingEffect(&brush, DWRITE_TEXT_RANGE { startPosition: a as u32, length: b.saturating_sub(a) as u32 })?;
        }
        let at = Vector2 { X: line.origin.X + off.0 as f32, Y: line.origin.Y + off.1 as f32 };
        rt.DrawTextLayout(at, &line.layout, &rt.CreateSolidColorBrush(&base, None)?, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        Ok(())
    }
}

fn color((r, g, b): (f64, f64, f64), a: f64) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32, g: g as f32, b: b as f32, a: a as f32 }
}

fn premultiply((r, g, b): (f64, f64, f64), a: f64) -> u32 {
    let a = a.clamp(0.0, 1.0);
    let ch = |c: f64| (c * a * 255.0).round() as u32;
    (ch(1.0) << 24) | (ch(r) << 16) | (ch(g) << 8) | ch(b)
}

fn over(top: u32, below: u32) -> u32 {
    let rest = 255 - (top >> 24);
    [0, 8, 16, 24].into_iter().fold(0, |out, s| {
        let c = ((top >> s) & 0xff) + (((below >> s) & 0xff) * rest + 127) / 255;
        out | (c.min(255) << s)
    })
}

fn blur(mut a: Vec<f32>, w: usize, h: usize, sigma: f64) -> Vec<f32> {
    let r = (((sigma * sigma * 4.0 + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
    let mut out = vec![0.0; a.len()];
    for _ in 0..3 {
        box_pass(&a, &mut out, h, w, w, 1, r);
        box_pass(&out, &mut a, w, h, 1, w, r);
    }
    a
}

fn box_pass(src: &[f32], dst: &mut [f32], rows: usize, n: usize, row: usize, step: usize, r: usize) {
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..rows {
        let at = |i: usize| y * row + i * step;
        let mut sum: f32 = (0..r.min(n)).map(|i| src[at(i)]).sum();
        for i in 0..n {
            if i + r < n {
                sum += src[at(i + r)];
            }
            if i > r {
                sum -= src[at(i - r - 1)];
            }
            dst[at(i)] = (sum * k).max(0.0);
        }
    }
}

fn hex(c: &str) -> Option<(f64, f64, f64)> {
    let c = c.strip_prefix('#')?;
    if c.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(c, 16).ok()?;
    let ch = |shift: u32| ((n >> shift) & 0xff) as f64 / 255.0;
    Some((ch(16), ch(8), ch(0)))
}

pub fn families() -> Vec<String> {
    let read = || -> Result<Vec<String>> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            dw.GetSystemFontCollection(&mut fonts, false)?;
            let Some(fonts) = fonts else { return Ok(Vec::new()) };
            (0..fonts.GetFontFamilyCount())
                .map(|i| {
                    let names = fonts.GetFontFamily(i)?.GetFamilyNames()?;
                    let (mut at, mut found) = (0, BOOL(0));
                    names.FindLocaleName(w!("en-us"), &mut at, &mut found)?;
                    let at = if found.as_bool() { at } else { 0 };
                    let mut buf = vec![0u16; names.GetStringLength(at)? as usize + 1];
                    names.GetString(at, &mut buf)?;
                    buf.pop();
                    Ok(String::from_utf16_lossy(&buf))
                })
                .collect()
        }
    };
    let mut v = read().unwrap_or_default();
    v.sort_by_key(|s| s.to_lowercase());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(effect: &str, place: &str, tilt: f64) -> Look {
        Look {
            text: "Sometimes, you wait a little while".into(),
            light: vec![(0, 10, 1.0), (11, 14, 1.0), (15, 19, 0.5)],
            font: "Bradley Hand ITC".into(),
            size: 48.0,
            color: "#3d4bff".into(),
            style: "bold".into(),
            effect: effect.into(),
            place: place.into(),
            jitter: (0.5, 0.5),
            tilt,
        }
    }

    #[test]
    fn corners_keep_the_middle_clear() {
        let area = (0.0, 0.0, 1920.0, 1152.0);
        let panel = (500.0, 120.0);
        for j in [0.0, 1.0] {
            let at = |place| spot(area, panel, place, (j, j));
            let (l, t) = at("top-left");
            assert!(l >= 0.0 && l + panel.0 <= 1920.0 * 0.33 && t >= 0.0 && t + panel.1 <= 1152.0 * 0.27);
            let (r, b) = at("bottom-right");
            assert!(r >= 1920.0 * 0.67 && r + panel.0 <= 1920.0 && b >= 1152.0 * 0.73 && b + panel.1 <= 1152.0);
        }
        assert_eq!(spot(area, panel, "bottom", (0.0, 0.0)).0, 710.0);
    }

    #[test]
    fn every_effect_draws_inside_its_window() {
        let mut o = Overlay::new().unwrap();
        for effect in ["glow", "shadow", "outline", "box", "none"] {
            let (mut line, _) = compose(&o.dw, &o.rt, &look(effect, "top-left", 5.0)).unwrap();
            let (w, h) = (line.surface.w as usize, line.surface.h as usize);
            let px = line.surface.pixels();
            assert!(px.iter().filter(|p| (**p >> 24) > 100).count() > 500, "{effect} drew nothing");
            let valid = |p: &u32| [0, 8, 16].iter().all(|s| ((p >> s) & 0xff) <= (p >> 24) + 1);
            assert!(px.iter().all(valid), "{effect} isn't premultiplied");
            if effect != "box" {
                let edge = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1]));
                assert!(edge.map(|i| px[i] >> 24).max().unwrap() < 12, "{effect} is cut off");
            }
        }
        o.last = None;
    }

    #[test]
    fn lists_fonts() {
        assert!(families().iter().any(|f| f == "Segoe UI"));
    }

    #[test]
    #[ignore]
    fn on_screen() {
        let effect = std::env::var("EFFECT").unwrap_or("glow".into());
        let before = unsafe { GetForegroundWindow() };
        let start = Instant::now();
        let mut shown = 0;
        while start.elapsed().as_secs_f64() < 12.0 {
            let due = (start.elapsed().as_secs_f64() / 3.0) as usize + 1;
            if due != shown {
                shown = due;
                show(Some(&look(&effect, ["top-left", "top-right", "bottom-right", "bottom-left"][(due - 1) % 4], 4.0)));
            }
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(before, unsafe { GetForegroundWindow() }, "focus moved");
    }
}
