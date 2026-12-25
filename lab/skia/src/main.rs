//! lab-skia [out folder]: draws a menu and a drawing with Skia on the phone, without an app:
//! on the processor, and on the graphics chip (EGL without a window). Says how long each takes.

use khronos_egl as egl;
use skia_safe::gpu::{self, gl::Interface};
use skia_safe::{Canvas, Color, EncodedImageFormat, Font, FontMgr, FontStyle, ImageInfo, Paint, PaintCap, PathBuilder, RRect, Rect, Surface, Typeface, surfaces};
use std::time::Instant;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// A menu of eight buttons, `s` times as large as at 160 dots per inch.
fn menu(c: &Canvas, face: &Typeface, s: f32) {
    c.save();
    c.scale((s, s));
    let mut p = Paint::default();
    p.set_anti_alias(true).set_color(Color::from_rgb(28, 26, 40));
    c.draw_rrect(RRect::new_rect_xy(Rect::from_xywh(4.0, 4.0, 272.0, 312.0), 14.0, 14.0), &p);
    let font = Font::from_typeface(face, 15.0);
    for i in 0..8 {
        let y = 16.0 + 36.0 * i as f32;
        p.set_color(if i == 2 { Color::from_rgb(138, 99, 255) } else { Color::from_rgb(44, 41, 62) });
        c.draw_rrect(RRect::new_rect_xy(Rect::from_xywh(16.0, y, 248.0, 30.0), 7.0, 7.0), &p);
        p.set_color(Color::from_rgb(236, 233, 245));
        c.draw_str(format!("Action {} · é ñ € Ü", i + 1), (28.0, y + 21.0), &font, &p);
    }
    c.restore();
}

/// A page of a drawing: 60 curves with thick round ends.
fn drawing(c: &Canvas, w: f32, h: f32) {
    c.clear(Color::from_rgb(18, 18, 26));
    let mut p = Paint::default();
    p.set_anti_alias(true).set_style(skia_safe::PaintStyle::Stroke).set_stroke_width(9.0).set_stroke_cap(PaintCap::Round);
    for i in 0..60 {
        let a = i as f32;
        let mut b = PathBuilder::new();
        b.move_to((w * 0.1, h * (0.1 + 0.013 * a)));
        b.cubic_to((w * (0.3 + 0.2 * (a * 0.7).sin()), h * 0.1), (w * (0.6 + 0.2 * (a * 0.9).cos()), h * 0.95), (w * 0.9, h * (0.9 - 0.013 * a)));
        p.set_color(Color::from_rgb(80 + (a * 2.9) as u8, 200 - (a * 2.0) as u8, 255 - (a * 1.5) as u8));
        c.draw_path(&b.detach(), &p);
    }
}

fn median(mut v: Vec<f64>) -> String {
    let first = v[0];
    v.sort_by(f64::total_cmp);
    format!("first {first:.2} ms, then {:.2} ms (median), {:.2} at most", v[v.len() / 2], v[v.len() - 2])
}

fn save(s: &mut Surface, ctx: Option<&mut gpu::DirectContext>, path: String) {
    let data = s.image_snapshot().encode(ctx, EncodedImageFormat::PNG, None).expect("no PNG");
    std::fs::write(&path, data.as_bytes()).expect("could not write");
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    println!("{} {}", std::env::consts::ARCH, std::env::consts::OS);
    let t = Instant::now();
    let fonts = FontMgr::new();
    let face = fonts.match_family_style("sans-serif", FontStyle::normal()).or_else(|| fonts.legacy_make_typeface(None, FontStyle::normal())).expect("a font");
    println!("fonts: {} families, {} chosen, {:.1} ms", fonts.count_families(), face.family_name(), ms(t));
    let (w, h, s) = (720, 1560, 1.75f32);
    let size = ((280.0 * s) as i32, (320.0 * s) as i32);

    let mut m = surfaces::raster_n32_premul(size).expect("a surface");
    println!("processor, menu {}x{}: {}", size.0, size.1, median((0..60).map(|_| {
        let t = Instant::now();
        m.canvas().clear(Color::TRANSPARENT);
        menu(m.canvas(), &face, s);
        ms(t)
    }).collect()));
    save(&mut m, None, format!("{out}/menu-cpu.png"));
    let mut d = surfaces::raster_n32_premul((w, h)).expect("a surface");
    println!("processor, drawing {w}x{h}: {}", median((0..20).map(|_| {
        let t = Instant::now();
        drawing(d.canvas(), w as f32, h as f32);
        ms(t)
    }).collect()));
    save(&mut d, None, format!("{out}/drawing-cpu.png"));

    // The graphics chip, without a window.
    let t = Instant::now();
    let lib = unsafe { egl::DynamicInstance::<egl::EGL1_4>::load_required() }.expect("libEGL");
    let dpy = unsafe { lib.get_display(egl::DEFAULT_DISPLAY) }.expect("a display");
    lib.initialize(dpy).expect("EGL starts");
    let config = lib.choose_first_config(dpy, &[egl::SURFACE_TYPE, egl::PBUFFER_BIT, egl::RENDERABLE_TYPE, egl::OPENGL_ES2_BIT, egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8, egl::STENCIL_SIZE, 8, egl::NONE]).expect("a config").expect("a config");
    let pb = lib.create_pbuffer_surface(dpy, config, &[egl::WIDTH, 16, egl::HEIGHT, 16, egl::NONE]).expect("a pbuffer");
    let ctx = lib.create_context(dpy, config, None, &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE]).expect("a context");
    lib.make_current(dpy, Some(pb), Some(pb), Some(ctx)).expect("current");
    let gl = Interface::new_load_with(|n| lib.get_proc_address(n).map_or(std::ptr::null(), |f| f as *const _)).expect("a GL interface");
    let mut gr = gpu::direct_contexts::make_gl(gl, None).expect("Skia's GPU context");
    println!("graphics chip ready after {:.1} ms", ms(t));
    let mut target = |size: (i32, i32)| gpu::surfaces::render_target(&mut gr, gpu::Budgeted::Yes, &ImageInfo::new_n32_premul(size, None), 4, gpu::SurfaceOrigin::TopLeft, None, false, None).expect("a render target");
    let (mut m, mut d) = (target(size), target((w, h)));
    println!("graphics chip, menu: {}", median((0..60).map(|_| {
        let t = Instant::now();
        m.canvas().clear(Color::TRANSPARENT);
        menu(m.canvas(), &face, s);
        gr.flush_submit_and_sync_cpu().expect("drawn");
        ms(t)
    }).collect()));
    println!("graphics chip, drawing: {}", median((0..60).map(|_| {
        let t = Instant::now();
        drawing(d.canvas(), w as f32, h as f32);
        gr.flush_submit_and_sync_cpu().expect("drawn");
        ms(t)
    }).collect()));
    save(&mut m, Some(&mut gr), format!("{out}/menu-gpu.png"));
    save(&mut d, Some(&mut gr), format!("{out}/drawing-gpu.png"));
}
