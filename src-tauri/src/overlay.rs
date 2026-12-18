//! Lyrics overlay (macOS): the current line drawn over every app, full-screen ones included, in
//! click-through panels that never take focus. Native panels rather than a second web view: a few MB
//! instead of another WebKit process. AppKit only; call `show` on the main thread.
//!
//! The default look follows Minecraft's AMO lyrics: a handwritten line with a blue glow, shown whole in
//! blue and lit word by word as it's sung, slightly tilted, each line rising and fading in, then out.

use objc2::{rc::Retained, runtime::AnyObject, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSAnimationContext, NSAttributedStringNSExtendedStringDrawing, NSBackingStoreType, NSColor, NSFont,
    NSFontAttributeName, NSFontManager, NSFontTraitMask, NSForegroundColorAttributeName, NSLineBreakMode,
    NSMutableParagraphStyle, NSPanel, NSParagraphStyleAttributeName, NSScreen, NSShadow, NSShadowAttributeName,
    NSStatusWindowLevel, NSStringDrawingOptions, NSStrokeColorAttributeName, NSStrokeWidthAttributeName, NSTextAlignment,
    NSTextField, NSView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSMutableAttributedString, NSNumber, NSPoint, NSRange, NSRect, NSSize, NSString};
use std::cell::RefCell;

/// What the overlay shows and how.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub text: String,
    /// The words sung so far: start and end in UTF-16 units (as AppKit counts), and how lit each is, 0 to
    /// 1, as words fade up when sung.
    pub light: Vec<(usize, usize, f64)>,
    /// Font family; empty for the system font.
    pub font: String,
    pub size: f64,
    /// `#rrggbb`: the text, or the glow and unsung letters with the glow effect.
    pub color: String,
    /// regular, bold, italic or bold-italic.
    pub style: String,
    /// glow, shadow, outline, box or none.
    pub effect: String,
    /// bottom, top-left, top-right, bottom-left or bottom-right.
    pub place: String,
    /// Where in its corner's zone, 0 to 1 across and up from the screen's edge; (0, 0) is the corner itself.
    pub jitter: (f64, f64),
    /// Degrees, anticlockwise.
    pub tilt: f64,
}

/// A corner's zone, as a share of the screen: lines placed in a corner stay inside it, so the middle of
/// the screen stays clear.
const ZONE: (f64, f64) = (0.32, 0.26);

struct Panel {
    panel: Retained<NSPanel>,
    /// Drawn under `label`: the outline, or the glow's stroke and halo, so neither darkens the letters.
    under: Retained<NSTextField>,
    label: Retained<NSTextField>,
}

/// Two panels, so a new line fades in while the last one fades out.
struct Overlay {
    slots: [Panel; 2],
    cur: usize,
    last: Option<Look>,
}

thread_local! {
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
}

/// Shows `look`, or fades the overlay out with None. A new line (or new settings) rises and fades in
/// while the last one rises and fades out; a word lighting up only redraws the text.
pub fn show(look: Option<&Look>) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    OVERLAY.with_borrow_mut(|o| {
        let o = o.get_or_insert_with(|| Overlay { slots: [make(mtm), make(mtm)], cur: 0, last: None });
        let Some(look) = look else {
            if let Some(last) = o.last.take() {
                fade_out(&o.slots[o.cur].panel, last.size);
            }
            return;
        };
        let unlit = |l: &Look| Look { light: Vec::new(), ..l.clone() };
        if o.last.as_ref().is_some_and(|l| unlit(l) == unlit(look)) {
            draw(&o.slots[o.cur], look, false, mtm);
            o.last = Some(look.clone());
            return;
        }
        if let Some(last) = &o.last {
            fade_out(&o.slots[o.cur].panel, last.size);
        }
        o.cur ^= 1;
        let p = &o.slots[o.cur];
        let Some(to) = draw(p, look, true, mtm) else { return };
        p.panel.setFrame_display(NSRect::new(NSPoint::new(to.origin.x, to.origin.y - drift(look.size)), to.size), true);
        p.panel.setAlphaValue(0.0);
        p.panel.orderFrontRegardless(); // shows it without activating Musically
        animate(0.6, || {
            p.panel.animator().setAlphaValue(1.0);
            p.panel.animator().setFrame_display(to, true);
        });
        o.last = Some(look.clone());
    });
}

/// How far a line rises as it fades in or out.
fn drift(size: f64) -> f64 {
    size.clamp(8.0, 200.0) * 0.5
}

fn fade_out(panel: &NSPanel, size: f64) {
    let mut to = panel.frame();
    to.origin.y += drift(size);
    animate(0.5, || {
        panel.animator().setAlphaValue(0.0);
        panel.animator().setFrame_display(to, true);
    });
}

fn animate(secs: f64, f: impl FnOnce()) {
    NSAnimationContext::beginGrouping();
    NSAnimationContext::currentContext().setDuration(secs);
    f();
    NSAnimationContext::endGrouping();
}

/// Sets the panel's text. With `layout`, also sizes and tilts it and returns where the panel goes;
/// without, the words lit are all that changed, so the text keeps its place.
fn draw(p: &Panel, look: &Look, layout: bool, mtm: MainThreadMarker) -> Option<NSRect> {
    let Some(screen) = NSScreen::mainScreen(mtm) else { return None };
    let area = screen.visibleFrame();
    let (sw, sh) = (area.size.width, area.size.height);
    let size = look.size.clamp(8.0, 200.0);
    let (left, right, top) = (look.place.ends_with("left"), look.place.ends_with("right"), look.place.starts_with("top"));
    let align = if left { NSTextAlignment::Left } else if right { NSTextAlignment::Right } else { NSTextAlignment::Center };
    let text = attributed(look, size, align, false, mtm);
    if !layout {
        p.label.setAttributedStringValue(&text);
        p.under.setAttributedStringValue(&attributed(look, size, align, true, mtm));
        return None;
    }
    let max_w = sw * if left || right { ZONE.0 - 0.04 } else { 0.8 };
    let fit = text.boundingRectWithSize_options_context(
        NSSize::new(max_w, 10_000.0),
        NSStringDrawingOptions::UsesLineFragmentOrigin | NSStringDrawingOptions::UsesFontLeading,
        None,
    );
    // Slack for the label's own inset; room around the text for its glow, shadow, outline or box; and
    // the tilted text's bounding box.
    let (w, h) = (fit.size.width.ceil() + 8.0, fit.size.height.ceil() + 4.0);
    let pad = size * if look.effect == "box" { 0.45 } else { 0.5 };
    let a = look.tilt.abs().to_radians();
    let (pw, ph) = (w * a.cos() + h * a.sin() + 2.0 * pad, w * a.sin() + h * a.cos() + 2.0 * pad);
    for (field, t) in [(&p.label, text), (&p.under, attributed(look, size, align, true, mtm))] {
        field.setFrameCenterRotation(0.0);
        field.setAttributedStringValue(&t);
        field.setPreferredMaxLayoutWidth(w);
        field.setFrame(NSRect::new(NSPoint::new((pw - w) / 2.0, (ph - h) / 2.0), NSSize::new(w, h)));
        field.setFrameCenterRotation(look.tilt);
    }
    // Inside the corner's zone (or at the bottom centre), never past the screen's edge.
    let margin = sw.min(sh) * 0.03;
    let along = |start: f64, room: f64, j: f64| start + (room.max(0.0) * j.clamp(0.0, 1.0));
    let x = if left {
        along(area.origin.x + margin, sw * ZONE.0 - margin - pw, look.jitter.0)
    } else if right {
        area.origin.x + sw - margin - pw - (sw * ZONE.0 - margin - pw).max(0.0) * look.jitter.0.clamp(0.0, 1.0)
    } else {
        area.origin.x + (sw - pw) / 2.0
    };
    let y = if top {
        area.origin.y + sh - margin - ph - (sh * ZONE.1 - margin - ph).max(0.0) * look.jitter.1.clamp(0.0, 1.0)
    } else if left || right {
        along(area.origin.y + margin, sh * ZONE.1 - margin - ph, look.jitter.1)
    } else {
        area.origin.y + sh * 0.08
    };
    let back = if look.effect == "box" { NSColor::colorWithWhite_alpha(0.0, 0.55) } else { NSColor::clearColor() };
    p.panel.setBackgroundColor(Some(&back));
    Some(NSRect::new(NSPoint::new(x, y), NSSize::new(pw, ph)))
}

/// A borderless, transparent, click-through panel that doesn't activate the app, floats above normal and
/// full-screen windows, and appears on every Space.
fn make(mtm: MainThreadMarker) -> Panel {
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::ZERO,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setLevel(NSStatusWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    panel.setIgnoresMouseEvents(true);
    panel.setOpaque(false);
    panel.setHasShadow(false);
    panel.setHidesOnDeactivate(false);
    panel.setBecomesKeyOnlyIfNeeded(true);
    panel.setAlphaValue(0.0);
    let view = NSView::new(mtm);
    let [under, label] = [(); 2].map(|_| {
        let f = NSTextField::labelWithAttributedString(&NSMutableAttributedString::new(), mtm);
        f.setMaximumNumberOfLines(0);
        view.addSubview(&f);
        f
    });
    panel.setContentView(Some(&view));
    Panel { panel, under, label }
}

/// The line as drawn: the letters (`under` false), or what goes beneath them (`under` true): the glow's
/// stroke and halo, or the outline; empty for the other effects.
fn attributed(look: &Look, size: f64, align: NSTextAlignment, under: bool, mtm: MainThreadMarker) -> Retained<NSMutableAttributedString> {
    let glow = look.effect == "glow";
    let text = if under && !glow && look.effect != "outline" { "" } else { &look.text };
    let s = NSMutableAttributedString::from_nsstring(&NSString::from_str(text));
    let len = s.length();
    let all = NSRange::new(0, len);
    let words = look.light.iter().filter(|w| w.0 < w.1 && w.1 <= len).map(|&(a, b, l)| (NSRange::new(a, b - a), l.clamp(0.0, 1.0)));
    let para = NSMutableParagraphStyle::new();
    para.setAlignment(align);
    para.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    let add = |key, value: &AnyObject, range| unsafe { s.addAttribute_value_range(key, value, range) };
    let (r, g, b) = hex(&look.color).unwrap_or((1.0, 1.0, 1.0));
    let ink = NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0);
    unsafe {
        add(NSFontAttributeName, &font(look, size, mtm), all);
        add(NSParagraphStyleAttributeName, &para, all);
        if under {
            // Stroke only (positive width, in percent of the font size). The letters drawn on top cover its
            // inner half, so the edge stays even.
            // The glow's edge stays thin so unsung letters, drawn in the same colour, keep their shape.
            add(NSStrokeWidthAttributeName, &NSNumber::new_f64(if glow { 5.0 } else { 14.0 }), all);
            if glow {
                add(NSStrokeColorAttributeName, &ink, all);
                add(NSShadowAttributeName, &shadow(0.0, size * 0.22, &ink), all);
            } else {
                add(NSStrokeColorAttributeName, &NSColor::blackColor(), all);
            }
            return s;
        }
        if glow {
            // Sung words light up, almost white; the rest stay in the glow's colour.
            add(NSForegroundColorAttributeName, &ink, all);
            for (range, l) in words {
                let mix = |c: f64| c + (1.0 - c) * 0.85 * l;
                add(NSForegroundColorAttributeName, &NSColor::colorWithSRGBRed_green_blue_alpha(mix(r), mix(g), mix(b), 1.0), range);
            }
            return s;
        }
        // Unsung words are faint, sung ones full.
        add(NSForegroundColorAttributeName, &NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 0.45), all);
        for (range, l) in words {
            add(NSForegroundColorAttributeName, &NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 0.45 + 0.55 * l), range);
        }
        if look.effect == "shadow" {
            // A hard drop shadow, as in Minecraft.
            add(NSShadowAttributeName, &shadow(size / 14.0, 0.0, &NSColor::colorWithWhite_alpha(0.0, 0.85)), all);
        }
    }
    s
}

fn shadow(offset: f64, blur: f64, color: &NSColor) -> Retained<NSShadow> {
    let s = NSShadow::new();
    s.setShadowOffset(NSSize::new(offset, -offset));
    s.setShadowBlurRadius(blur);
    s.setShadowColor(Some(color));
    s
}

fn font(look: &Look, size: f64, mtm: MainThreadMarker) -> Retained<NSFont> {
    let fm = NSFontManager::sharedFontManager(mtm);
    let family = NSString::from_str(&look.font);
    // Some families come in one weight only (Bradley Hand is bold only).
    let mut f = (!look.font.is_empty())
        .then(|| {
            fm.fontWithFamily_traits_weight_size(&family, NSFontTraitMask(0), 5, size)
                .or_else(|| fm.fontWithFamily_traits_weight_size(&family, NSFontTraitMask::BoldFontMask, 9, size))
        })
        .flatten()
        .unwrap_or_else(|| NSFont::systemFontOfSize(size));
    if look.style.contains("bold") {
        f = fm.convertFont_toHaveTrait(&f, NSFontTraitMask::BoldFontMask);
    }
    if look.style.contains("italic") {
        f = fm.convertFont_toHaveTrait(&f, NSFontTraitMask::ItalicFontMask);
    }
    f
}

/// `#rrggbb` as sRGB fractions.
fn hex(c: &str) -> Option<(f64, f64, f64)> {
    let c = c.strip_prefix('#')?;
    if c.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(c, 16).ok()?;
    let ch = |shift: u32| ((n >> shift) & 0xff) as f64 / 255.0;
    Some((ch(16), ch(8), ch(0)))
}

/// Installed font families, for the font picker.
pub fn families(mtm: MainThreadMarker) -> Vec<String> {
    let mut v: Vec<String> =
        NSFontManager::sharedFontManager(mtm).availableFontFamilies().iter().map(|s| s.to_string()).filter(|s| !s.starts_with('.')).collect();
    v.sort_by_key(|s| s.to_lowercase());
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_colors() {
        assert_eq!(hex("#ffffff"), Some((1.0, 1.0, 1.0)));
        assert_eq!(hex("#ff0000"), Some((1.0, 0.0, 0.0)));
        assert_eq!(hex("ff0000"), None);
        assert_eq!(hex("#fff"), None);
        assert_eq!(hex("#zzzzzz"), None);
    }
}
