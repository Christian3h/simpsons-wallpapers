use anyhow::{Context, Result};
use image::{imageops::FilterType, DynamicImage, RgbaImage};
use std::path::Path;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap,
    PixmapPaint, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStyle {
    Classic,
    Minimal,
    Dark,
    None,
}

impl FrameStyle {
    pub fn parse(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "classic" | "sala" => Ok(Self::Classic),
            "minimal" | "rosa" => Ok(Self::Minimal),
            "dark" | "oscuro" => Ok(Self::Dark),
            "none" | "sin-marco" => Ok(Self::None),
            other => anyhow::bail!("Unknown frame style '{other}' (use: classic|minimal|dark|none)"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct OverlayOptions {
    pub png_path: Option<std::path::PathBuf>,
    pub text: Option<String>,
    pub position: String,
    pub size: String,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameOptions {
    pub width: u32,
    pub height: u32,
    pub style: FrameStyle,
    pub scale_pct: f32,
    pub tilt_deg: f32,
}

impl Default for FrameOptions {
    fn default() -> Self {
        Self {
            width: 2560,
            height: 1664,
            style: FrameStyle::Classic,
            scale_pct: 73.0,
            tilt_deg: -1.1,
        }
    }
}

fn rgb(hex: u32) -> Color {
    let r = ((hex >> 16) & 0xff) as u8;
    let g = ((hex >> 8) & 0xff) as u8;
    let b = (hex & 0xff) as u8;
    Color::from_rgba8(r, g, b, 255)
}

fn rgba(hex: u32, a: u8) -> Color {
    let r = ((hex >> 16) & 0xff) as u8;
    let g = ((hex >> 8) & 0xff) as u8;
    let b = (hex & 0xff) as u8;
    Color::from_rgba8(r, g, b, a)
}

fn paint_solid(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

fn stroke_solid(width: f32, cap: LineCap, join: LineJoin) -> Stroke {
    Stroke {
        width,
        line_cap: cap,
        line_join: join,
        ..Stroke::default()
    }
}

fn fill_quad(pixmap: &mut Pixmap, pts: [(f32, f32); 4], color: Color, xf: Transform) {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    pb.line_to(pts[1].0, pts[1].1);
    pb.line_to(pts[2].0, pts[2].1);
    pb.line_to(pts[3].0, pts[3].1);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &paint_solid(color), FillRule::Winding, xf, None);
    }
}

fn stroke_rect_path(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color, stroke: &Stroke, xf: Transform) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let path = PathBuilder::from_rect(rect);
        pixmap.stroke_path(&path, &paint_solid(color), stroke, xf, None);
    }
}

fn image_to_pixmap(img: &RgbaImage) -> Result<Pixmap> {
    let (w, h) = img.dimensions();
    let mut pm = Pixmap::new(w, h).context("failed to allocate pixmap")?;
    let dst = pm.data_mut();
    for (src_px, dst_px) in img.pixels().zip(dst.chunks_exact_mut(4)) {
        // tiny-skia expects premultiplied RGBA
        let a = src_px[3] as u16;
        dst_px[0] = ((src_px[0] as u16 * a) / 255) as u8;
        dst_px[1] = ((src_px[1] as u16 * a) / 255) as u8;
        dst_px[2] = ((src_px[2] as u16 * a) / 255) as u8;
        dst_px[3] = src_px[3];
    }
    Ok(pm)
}

fn draw_couch_path(cx: f32, left_x: f32, right_x: f32, top_y: f32, h: f32, arch_lift: f32, expand: f32) -> Option<tiny_skia::Path> {
    let real_half = (right_x - left_x) / 2.0;
    let mut pb = PathBuilder::new();
    pb.move_to(left_x - expand, h + 20.0);
    pb.line_to(left_x - expand, top_y + h * 0.16);
    pb.quad_to(left_x - expand, top_y + h * 0.02, left_x + real_half * 0.24, top_y - expand);
    pb.quad_to(cx, top_y - arch_lift - expand, right_x - real_half * 0.24, top_y - expand);
    pb.quad_to(right_x + expand, top_y + h * 0.02, right_x + expand, top_y + h * 0.16);
    pb.line_to(right_x + expand, h + 20.0);
    pb.close();
    pb.finish()
}

fn save_pixmap(pixmap: &Pixmap, out_path: &Path) -> Result<()> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    if ext == "jpg" || ext == "jpeg" {
        let w = pixmap.width();
        let h = pixmap.height();
        let mut rgb_buf = Vec::with_capacity((w * h * 3) as usize);
        for px in pixmap.data().chunks_exact(4) {
            // Un-premultiply RGBA -> RGB (background is always opaque)
            rgb_buf.push(px[0]);
            rgb_buf.push(px[1]);
            rgb_buf.push(px[2]);
        }
        let mut file = std::fs::File::create(out_path)?;
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 92);
        enc.encode(&rgb_buf, w, h, image::ExtendedColorType::Rgb8)?;
        return Ok(());
    }
    pixmap.save_png(out_path)?;
    Ok(())
}

pub fn render_framed(art_path: &Path, out_path: &Path, opts: FrameOptions) -> Result<()> {
    let src: DynamicImage = image::open(art_path)
        .with_context(|| format!("failed to open artwork {}", art_path.display()))?;
    let pixmap = render_framed_pixmap(&src, opts)?;
    save_pixmap(&pixmap, out_path)?;
    Ok(())
}

pub fn render_framed_with_overlay(
    art_path: &Path,
    out_path: &Path,
    opts: FrameOptions,
    overlay: Option<&OverlayOptions>,
) -> Result<()> {
    let src: DynamicImage = image::open(art_path)
        .with_context(|| format!("failed to open artwork {}", art_path.display()))?;
    let mut pixmap = render_framed_pixmap(&src, opts)?;
    if let Some(ov) = overlay {
        draw_overlay(&mut pixmap, ov);
    }
    save_pixmap(&pixmap, out_path)?;
    Ok(())
}

pub fn draw_overlay(pixmap: &mut Pixmap, ov: &OverlayOptions) {
    let has_png = ov.png_path.as_ref().is_some_and(|p| p.exists());
    let text = ov.text.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if !has_png && text.is_none() {
        return;
    }

    let w = pixmap.width() as f32;
    let h = pixmap.height() as f32;
    let pad_x = w * 0.05;
    let pad_top = h * 0.08;
    let pad_bot = h * 0.10;
    let frac = match ov.size.as_str() {
        "small" => 0.14,
        "large" => 0.28,
        _ => 0.20,
    };
    let is_right = ov.position.ends_with("right");
    let is_bottom = ov.position.starts_with("bottom");

    let mut png_pm: Option<Pixmap> = None;
    let mut png_w = 0f32;
    let mut png_h = 0f32;
    if let Some(path) = ov.png_path.as_ref() {
        if let Ok(img) = image::open(path) {
            if img.width() > 0 && img.height() > 0 {
                png_w = (w * frac).round().max(16.0);
                png_h = (png_w * (img.height() as f32 / img.width() as f32)).round().max(16.0);
                let resized = img.resize_exact(png_w as u32, png_h as u32, FilterType::Lanczos3).to_rgba8();
                if let Ok(pm) = image_to_pixmap(&resized) {
                    png_pm = Some(pm);
                }
            }
        }
    }

    let text_px = (w * 0.036).max(24.0);
    let text_h = if text.is_some() { text_px * 1.25 } else { 0.0 };
    let gap = if png_pm.is_some() && text.is_some() { h * 0.01 } else { 0.0 };
    let total_h = png_h + gap + text_h;

    let mut y = if is_bottom { h - pad_bot - total_h } else { pad_top };

    if let Some(pm) = png_pm {
        let x = if is_right { w - pad_x - png_w } else { pad_x };
        pixmap.draw_pixmap(
            x.round() as i32,
            y.round() as i32,
            pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        y += png_h + gap;
    }

    if let Some(txt) = text {
        let font_path = if cfg!(target_os = "macos") {
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf"
        } else {
            "C:\\Windows\\Fonts\\arialbd.ttf"
        };
        let Ok(bytes) = std::fs::read(font_path) else { return };
        let Ok(font) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) else { return };

        let mut glyphs = Vec::new();
        let mut total_w = 0f32;
        for ch in txt.chars() {
            let (metrics, bitmap) = font.rasterize(ch, text_px);
            total_w += metrics.advance_width;
            glyphs.push((metrics, bitmap));
        }

        let start_x = if is_right { w - pad_x - total_w } else { pad_x };
        let baseline_y = y + text_px;

        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;
        let data = pixmap.data_mut();

        let mut blend = |gx: i32, gy: i32, cov: u8, r: u8, g: u8, b: u8| {
            if gx < 0 || gy < 0 || gx >= pw || gy >= ph || cov == 0 {
                return;
            }
            let idx = ((gy * pw + gx) * 4) as usize;
            let a = cov as f32 / 255.0;
            data[idx] = (data[idx] as f32 * (1.0 - a) + r as f32 * a) as u8;
            data[idx + 1] = (data[idx + 1] as f32 * (1.0 - a) + g as f32 * a) as u8;
            data[idx + 2] = (data[idx + 2] as f32 * (1.0 - a) + b as f32 * a) as u8;
        };

        // Pass 1: dark outline
        let mut pen_x = start_x;
        for (m, bmp) in &glyphs {
            let ox = pen_x.round() as i32 + m.xmin;
            let oy = baseline_y.round() as i32 - m.height as i32 - m.ymin;
            for row in 0..m.height as i32 {
                for col in 0..m.width as i32 {
                    let cov = bmp[(row * m.width as i32 + col) as usize];
                    if cov > 20 {
                        for dy in -2..=2 {
                            for dx in -2..=2 {
                                blend(ox + col + dx, oy + row + dy, cov, 25, 20, 24);
                            }
                        }
                    }
                }
            }
            pen_x += m.advance_width;
        }

        // Pass 2: crisp white fill
        pen_x = start_x;
        for (m, bmp) in &glyphs {
            let ox = pen_x.round() as i32 + m.xmin;
            let oy = baseline_y.round() as i32 - m.height as i32 - m.ymin;
            for row in 0..m.height as i32 {
                for col in 0..m.width as i32 {
                    let cov = bmp[(row * m.width as i32 + col) as usize];
                    blend(ox + col, oy + row, cov, 255, 255, 255);
                }
            }
            pen_x += m.advance_width;
        }
    }
}

pub fn render_framed_pixmap(src: &DynamicImage, opts: FrameOptions) -> Result<Pixmap> {
    let w = opts.width as f32;
    let h = opts.height as f32;
    let (src_w, src_h) = (src.width() as f32, src.height() as f32);

    let mut pixmap = Pixmap::new(opts.width, opts.height).context("failed to allocate canvas")?;

    // Canonical Simpson living-room palette sampled from reference image
    let wall_pink = rgb(0xF9C4CA);
    let wall_top_shadow = rgb(0xEBB3BA);
    let frame_shadow = rgb(0xD9A4AB);
    let frame_top = rgb(0xD89A25);
    let frame_left = rgb(0xC5871A);
    let frame_right = rgb(0xAC7212);
    let frame_bottom = rgb(0x96610D);
    let ink = rgb(0x191418);
    let couch_orange = rgb(0xDB6D1E);
    let couch_hi = rgb(0xE6802C);
    let couch_dark = rgb(0xB85312);

    if opts.style == FrameStyle::None {
        pixmap.fill(rgb(0x0E1015));
        let scale = (w / src_w).min(h / src_h);
        let dw = (src_w * scale).round().max(1.0) as u32;
        let dh = (src_h * scale).round().max(1.0) as u32;
        let resized = src.resize_exact(dw, dh, FilterType::Lanczos3).to_rgba8();
        let art_pm = image_to_pixmap(&resized)?;
        pixmap.draw_pixmap(
            ((opts.width - dw) / 2) as i32,
            ((opts.height - dh) / 2) as i32,
            art_pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        return Ok(pixmap);
    }

    let is_dark = opts.style == FrameStyle::Dark;
    let is_classic = opts.style == FrameStyle::Classic;

    // 1. Background wall
    if is_dark {
        let mut paint = Paint::default();
        paint.shader = RadialGradient::new(
            Point::from_xy(w * 0.5, h * 0.45),
            Point::from_xy(w * 0.5, h * 0.45),
            w * 0.72,
            vec![
                GradientStop::new(0.0, rgb(0x232630)),
                GradientStop::new(1.0, rgb(0x111319)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        let rect = PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, w, h).unwrap());
        pixmap.fill_path(&rect, &paint, FillRule::Winding, Transform::identity(), None);
    } else {
        pixmap.fill(wall_pink);
        // Subtle light falloff across the pink wall
        if let Some(shader) = RadialGradient::new(
            Point::from_xy(w * 0.5, h * 0.42),
            Point::from_xy(w * 0.5, h * 0.42),
            w * 0.75,
            vec![
                GradientStop::new(0.0, rgba(0xFFE8EB, 64)),
                GradientStop::new(1.0, rgba(0xB66C78, 30)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let mut p = Paint::default();
            p.shader = shader;
            let rect = PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, w, h).unwrap());
            pixmap.fill_path(&rect, &p, FillRule::Winding, Transform::identity(), None);
        }

        // Crown molding band near top (clears MacBook Air M5 notch)
        let my1 = h * 0.045;
        let my2 = h * 0.068;
        let my3 = h * 0.082;
        if let Some(r) = Rect::from_xywh(0.0, 0.0, w, my2) {
            pixmap.fill_path(&PathBuilder::from_rect(r), &paint_solid(wall_top_shadow), FillRule::Winding, Transform::identity(), None);
        }
        let molding_stroke = stroke_solid((h * 0.0022).max(2.0), LineCap::Butt, LineJoin::Miter);
        for y in [my1, my2, my3] {
            let mut pb = PathBuilder::new();
            pb.move_to(0.0, y);
            pb.line_to(w, y);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint_solid(ink), &molding_stroke, Transform::identity(), None);
            }
        }
    }

    // 2. Parametric frame sizing based on photo aspect ratio
    let img_aspect = src_w / src_h;
    let avail_bottom = if is_classic { h * 0.835 } else { h * 0.955 };
    let avail_top = if is_dark { h * 0.06 } else { h * 0.115 };
    let avail_h = avail_bottom - avail_top;
    let avail_w = w * 0.88;

    let scale_frac = opts.scale_pct.clamp(45.0, 90.0) / 100.0;
    let target_outer_h = avail_h * (scale_frac + 0.16).min(1.0);
    let thickness = (h * 0.036).round().max(22.0);

    let mut art_h = target_outer_h - thickness * 2.0;
    let mut art_w = art_h * img_aspect;
    if art_w + thickness * 2.0 > avail_w {
        art_w = avail_w - thickness * 2.0;
        art_h = art_w / img_aspect;
    }
    let outer_w = art_w + thickness * 2.0;
    let outer_h = art_h + thickness * 2.0;

    let cx = w * 0.5;
    let cy = if is_classic {
        avail_top + avail_h * 0.475
    } else {
        avail_top + avail_h * 0.50
    };
    let ink_w = (h * 0.0032).round().max(3.0);
    let rad = opts.tilt_deg.to_radians();

    // 3. Hanging nail & wire
    if !is_dark {
        let nail_x = cx;
        let nail_y = cy - outer_h / 2.0 - h * 0.042;
        let ax_l = -outer_w * 0.14;
        let ax_r = outer_w * 0.14;
        let ay = -outer_h / 2.0 + thickness * 0.3;
        let (sin_r, cos_r) = rad.sin_cos();
        let pl = (cx + ax_l * cos_r - ay * sin_r, cy + ax_l * sin_r + ay * cos_r);
        let pr = (cx + ax_r * cos_r - ay * sin_r, cy + ax_r * sin_r + ay * cos_r);

        let ws = stroke_solid((h * 0.0024).max(2.5), LineCap::Round, LineJoin::Round);
        let mut sh = PathBuilder::new();
        sh.move_to(pl.0 + 5.0, pl.1 + 5.0);
        sh.line_to(nail_x + 5.0, nail_y + 5.0);
        sh.line_to(pr.0 + 5.0, pr.1 + 5.0);
        if let Some(p) = sh.finish() {
            pixmap.stroke_path(&p, &paint_solid(rgba(0x783E46, 64)), &ws, Transform::identity(), None);
        }
        let mut wire = PathBuilder::new();
        wire.move_to(pl.0, pl.1);
        wire.line_to(nail_x, nail_y);
        wire.line_to(pr.0, pr.1);
        if let Some(p) = wire.finish() {
            pixmap.stroke_path(&p, &paint_solid(ink), &ws, Transform::identity(), None);
        }

        // Nail shadow + head
        if let Some(el) = PathBuilder::from_circle(nail_x + h * 0.006, nail_y + h * 0.005, (h * 0.0075).max(5.0)) {
            pixmap.fill_path(&el, &paint_solid(rgba(0x783E46, 72)), FillRule::Winding, Transform::identity(), None);
        }
        if let Some(head) = PathBuilder::from_circle(nail_x, nail_y, (h * 0.0072).max(6.0)) {
            pixmap.fill_path(&head, &paint_solid(rgb(0x5C5760)), FillRule::Winding, Transform::identity(), None);
            let ns = stroke_solid((ink_w * 0.7).max(2.0), LineCap::Round, LineJoin::Round);
            pixmap.stroke_path(&head, &paint_solid(ink), &ns, Transform::identity(), None);
        }
    }

    // 4. Rotated frame + mitered wood + artwork
    let xf = Transform::from_rotate(opts.tilt_deg).post_translate(cx, cy);
    let ox = outer_w / 2.0;
    let oy = outer_h / 2.0;
    let ix = art_w / 2.0;
    let iy = art_h / 2.0;

    // Wall drop shadow
    if let Some(sr) = Rect::from_xywh(-ox + h * 0.011, -oy + h * 0.013, outer_w, outer_h) {
        let shadow_col = if is_dark { rgba(0x000000, 122) } else { frame_shadow };
        pixmap.fill_path(&PathBuilder::from_rect(sr), &paint_solid(shadow_col), FillRule::Winding, xf, None);
    }

    let (top_c, left_c, right_c, bot_c) = if is_dark {
        (rgb(0xC99733), rgb(0xB38326), rgb(0x916719), rgb(0x765111))
    } else {
        (frame_top, frame_left, frame_right, frame_bottom)
    };
    fill_quad(&mut pixmap, [(-ox, -oy), (ox, -oy), (ix, -iy), (-ix, -iy)], top_c, xf);
    fill_quad(&mut pixmap, [(-ox, -oy), (-ix, -iy), (-ix, iy), (-ox, oy)], left_c, xf);
    fill_quad(&mut pixmap, [(ox, -oy), (ox, oy), (ix, iy), (ix, -iy)], right_c, xf);
    fill_quad(&mut pixmap, [(-ix, iy), (ix, iy), (ox, oy), (-ox, oy)], bot_c, xf);

    // Draw scaled artwork inside the inner window
    let resized_art = src
        .resize_exact(art_w.round().max(1.0) as u32, art_h.round().max(1.0) as u32, FilterType::Lanczos3)
        .to_rgba8();
    let art_pm = image_to_pixmap(&resized_art)?;
    let art_xf = Transform::from_translate(-ix, -iy).post_concat(xf);
    let art_paint = PixmapPaint {
        quality: tiny_skia::FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    pixmap.draw_pixmap(0, 0, art_pm.as_ref(), &art_paint, art_xf, None);

    // Inner depth shadow cast by the wooden frame onto top/left edge of the artwork
    let sh = (thickness * 0.32).max(8.0);
    if let (Some(r), Some(grad)) = (
        Rect::from_xywh(-ix, -iy, art_w, sh),
        LinearGradient::new(
            Point::from_xy(0.0, -iy),
            Point::from_xy(0.0, -iy + sh),
            vec![GradientStop::new(0.0, rgba(0, 86)), GradientStop::new(1.0, rgba(0, 0))],
            SpreadMode::Pad,
            Transform::identity(),
        ),
    ) {
        let mut p = Paint::default();
        p.shader = grad;
        pixmap.fill_path(&PathBuilder::from_rect(r), &p, FillRule::Winding, xf, None);
    }
    if let (Some(r), Some(grad)) = (
        Rect::from_xywh(-ix, -iy, sh, art_h),
        LinearGradient::new(
            Point::from_xy(-ix, 0.0),
            Point::from_xy(-ix + sh, 0.0),
            vec![GradientStop::new(0.0, rgba(0, 56)), GradientStop::new(1.0, rgba(0, 0))],
            SpreadMode::Pad,
            Transform::identity(),
        ),
    ) {
        let mut p = Paint::default();
        p.shader = grad;
        pixmap.fill_path(&PathBuilder::from_rect(r), &p, FillRule::Winding, xf, None);
    }

    // Cartoon ink outlines & miter seams
    let outline_stroke = stroke_solid(ink_w, LineCap::Round, LineJoin::Round);
    stroke_rect_path(&mut pixmap, -ox, -oy, outer_w, outer_h, ink, &outline_stroke, xf);
    stroke_rect_path(&mut pixmap, -ix, -iy, art_w, art_h, ink, &outline_stroke, xf);

    let seam_stroke = stroke_solid((ink_w * 0.72).max(2.0), LineCap::Round, LineJoin::Round);
    for (a, b) in [
        ((-ox, -oy), (-ix, -iy)),
        ((ox, -oy), (ix, -iy)),
        ((ox, oy), (ix, iy)),
        ((-ox, oy), (-ix, iy)),
    ] {
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        pb.line_to(b.0, b.1);
        if let Some(p) = pb.finish() {
            pixmap.stroke_path(&p, &paint_solid(ink), &seam_stroke, xf, None);
        }
    }

    // 5. True-to-scale zoomed Simpson sofa backrest (couch_w = 2.36 × outer_w, tuft_span = 1.35 × outer_w)
    if is_classic {
        let real_half = (outer_w * 2.36) / 2.0;
        let top_y = (h * 0.855).min(cy + outer_h / 2.0 + outer_h * 0.09);
        let arch_lift = h * 0.022;
        let left_x = cx - real_half;
        let right_x = cx + real_half;

        if let Some(sh_path) = draw_couch_path(cx, left_x, right_x, top_y, h, arch_lift, h * 0.008) {
            pixmap.fill_path(&sh_path, &paint_solid(rgba(0x8A444E, 36)), FillRule::Winding, Transform::identity(), None);
        }
        if let Some(body) = draw_couch_path(cx, left_x, right_x, top_y, h, arch_lift, 0.0) {
            pixmap.fill_path(&body, &paint_solid(couch_orange), FillRule::Winding, Transform::identity(), None);
            let cs = stroke_solid((ink_w * 1.15).max(3.0), LineCap::Round, LineJoin::Round);
            pixmap.stroke_path(&body, &paint_solid(ink), &cs, Transform::identity(), None);
        }

        // Subtle warm highlight across upper backrest arch
        let mut hi = PathBuilder::new();
        hi.move_to(left_x + real_half * 0.28, top_y + h * 0.009);
        hi.quad_to(cx, top_y - arch_lift * 0.72 + h * 0.009, right_x - real_half * 0.28, top_y + h * 0.009);
        if let Some(p) = hi.finish() {
            let hs = stroke_solid((h * 0.005).max(3.0), LineCap::Round, LineJoin::Round);
            pixmap.stroke_path(&p, &paint_solid(couch_hi), &hs, Transform::identity(), None);
        }

        // True-proportion 3 tuft buttons (span = 1.35 × outer_w)
        let tuft_half = (outer_w * 1.35) / 2.0;
        let by = top_y + h * 0.072;
        if by < h - h * 0.015 {
            let r = h * 0.009;
            let arm = h * 0.019;
            let ts = stroke_solid((ink_w * 0.75).max(2.0), LineCap::Round, LineJoin::Round);
            for dx in [-tuft_half, 0.0, tuft_half] {
                let bx = cx + dx;
                if bx > -20.0 && bx < w + 20.0 {
                    let mut cross = PathBuilder::new();
                    cross.move_to(bx - arm, by);
                    cross.line_to(bx + arm, by);
                    cross.move_to(bx, by - arm);
                    cross.line_to(bx, by + arm);
                    if let Some(p) = cross.finish() {
                        pixmap.stroke_path(&p, &paint_solid(ink), &ts, Transform::identity(), None);
                    }
                    if let Some(dot) = PathBuilder::from_circle(bx, by, r) {
                        pixmap.fill_path(&dot, &paint_solid(couch_dark), FillRule::Winding, Transform::identity(), None);
                        pixmap.stroke_path(&dot, &paint_solid(ink), &ts, Transform::identity(), None);
                    }
                }
            }
        }
    }

    Ok(pixmap)
}
