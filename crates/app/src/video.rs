//! In-window video for the TV-only layout. The controller puts the playing
//! libmpv core in a [`VideoSlot`]; this draws its frames, on the UI thread
//! inside Slint's OpenGL context, into a texture that the TV shell shows as
//! `TvUi.video` behind Home (or full screen).
//!
//! If the render context can't be created (no usable GL), the controller is
//! told (`Command::VideoFailed`) and plays the item in mpv's own window instead.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

static IS_DUAL: AtomicBool = AtomicBool::new(false);

pub fn set_dual(dual: bool) {
    IS_DUAL.store(dual, Ordering::Relaxed);
}

use glow::HasContext;
use slint::{BorrowedOpenGLTextureBuilder, BorrowedOpenGLTextureOrigin, ComponentHandle, GraphicsAPI, RenderingState};
use tokio::sync::mpsc::UnboundedSender;
use tracing::{debug, error, info, warn};
use tvdash_core::Command;
use tvdash_player::libmpv::{RenderContext, VideoSlot};

use crate::{Dash, LaptopWindow, Nav, TvUi, TvWindow};

/// The texture mpv draws into, at the playback surface's size.
struct Target {
    texture: glow::NativeTexture,
    fbo: glow::NativeFramebuffer,
    w: i32,
    h: i32,
}

#[derive(Default)]
struct Video {
    gl: Option<glow::Context>,
    target: Option<Target>,
    /// The render context and the slot id it belongs to.
    ctx: Option<(u64, RenderContext)>,
    /// A slot id whose render context failed (don't retry it every frame).
    failed: Option<u64>,
    in_corner: bool,
    resize_after: Option<Instant>,
}

/// Draw `slot`'s video in `laptop` (one-screen) or `tv` (two-screen). Call once at startup.
pub fn install(
    laptop: &LaptopWindow,
    tv: Option<&TvWindow>,
    slot: Arc<VideoSlot>,
    commands: UnboundedSender<Command>,
) {
    set_dual(laptop.global::<Nav>().get_layout() == "dual");
    let laptop_wake = laptop.as_weak();
    let tv_wake = tv.map(|t| t.as_weak());
    let wake = move || {
        if IS_DUAL.load(Ordering::Relaxed) {
            if let Some(tw) = &tv_wake {
                let _ = tw.upgrade_in_event_loop(|t| t.window().request_redraw());
            }
        } else {
            let _ = laptop_wake.upgrade_in_event_loop(|l| l.window().request_redraw());
        }
    };
    slot.set_notify(wake.clone());

    let weak_l = laptop.as_weak();
    let slot_l = slot.clone();
    let wake_l = wake.clone();
    let cmd_l = commands.clone();
    let mut v_laptop = Video::default();
    let installed_l = laptop.window().set_rendering_notifier(move |state, api| {
        let Some(laptop) = weak_l.upgrade() else { return };
        match (state, api) {
            (RenderingState::BeforeRendering, GraphicsAPI::NativeOpenGL { get_proc_address }) => {
                v_laptop.before_rendering_laptop(&laptop, &slot_l, get_proc_address, &wake_l, &cmd_l);
            }
            (RenderingState::RenderingTeardown, _) => v_laptop.teardown(),
            _ => {}
        }
    });
    match installed_l {
        Ok(()) => debug!("in-window video ready (laptop)"),
        Err(e) => warn!(error = ?e, "no rendering notifier on laptop; videos play in mpv's own window"),
    }

    let Some(tv) = tv else { return };
    let weak_l = laptop.as_weak();
    let weak_t = tv.as_weak();
    let mut v_tv = Video::default();
    let installed_t = tv.window().set_rendering_notifier(move |state, api| {
        let Some(tv) = weak_t.upgrade() else { return };
        let is_dual = weak_l.upgrade().is_some_and(|l| l.global::<Nav>().get_layout() == "dual");
        match (state, api) {
            (RenderingState::BeforeRendering, GraphicsAPI::NativeOpenGL { get_proc_address }) => {
                v_tv.before_rendering_tv(&tv, is_dual, &slot, get_proc_address, &wake, &commands);
            }
            (RenderingState::RenderingTeardown, _) => v_tv.teardown(),
            _ => {}
        }
    });
    match installed_t {
        Ok(()) => debug!("in-window video ready (tv)"),
        Err(e) => warn!(error = ?e, "no rendering notifier on tv; videos play in mpv's own window"),
    }
}

impl Video {
    fn ensure_gl(&mut self, get_proc_address: &dyn Fn(&std::ffi::CStr) -> *const std::ffi::c_void) -> &glow::Context {
        self.gl.get_or_insert_with(|| {
            // SAFETY: the GL context is current during the notifier.
            unsafe { glow::Context::from_loader_function_cstr(|name| get_proc_address(name)) }
        })
    }

    fn sync_slot(
        &mut self,
        active: bool,
        slot: &VideoSlot,
        get_proc_address: &dyn Fn(&std::ffi::CStr) -> *const std::ffi::c_void,
        wake: &(impl Fn() + Send + Sync + Clone + 'static),
        commands: &UnboundedSender<Command>,
        clear_image: impl FnOnce(),
        on_start: impl FnOnce(),
        on_stop: impl FnOnce(),
    ) {
        let current = if active { slot.current() } else { None };
        let current_id = current.as_ref().map(|(id, _)| *id);
        if self.ctx.as_ref().map(|(id, _)| *id) == current_id {
            return;
        }
        self.in_corner = false;
        self.resize_after = None;
        let had = self.ctx.take().is_some(); // frees the render context (UI thread, as required)
        if had {
            clear_image();
            if let Some(gl) = &self.gl {
                drop_target(gl, &mut self.target);
            }
        }
        match current {
            Some((id, handle)) if self.failed != Some(id) => {
                match RenderContext::new(handle, get_proc_address, wake.clone()) {
                    Ok(ctx) => {
                        info!("video drawing in the window");
                        self.ctx = Some((id, ctx));
                        on_start();
                    }
                    Err(e) => {
                        error!(error = %e, "couldn't draw video in the window");
                        self.failed = Some(id);
                        let _ = commands.send(Command::VideoFailed(e.to_string()));
                    }
                }
            }
            _ if had => on_stop(),
            _ => {}
        }
    }

    /// Publish a resized texture only after a frame has been drawn into it.
    fn render_frame(&mut self, w: i32, h: i32, set_image: impl FnOnce(slint::Image)) -> bool {
        let Some((_, ctx)) = &self.ctx else { return false };
        let Some(gl) = &self.gl else { return false };
        let resized = self.target.as_ref().is_none_or(|t| (t.w, t.h) != (w, h));
        let mut replacement = if resized {
            // SAFETY: GL context current.
            match unsafe { create_target(gl, w, h) } {
                Ok(target) => Some(target),
                Err(e) => {
                    error!(error = %e, "couldn't create the video texture");
                    return false;
                }
            }
        } else {
            None
        };
        let Some(t) = replacement.as_ref().or(self.target.as_ref()) else { return false };

        if ctx.wants_frame() || resized {
            // SAFETY: GL context current; mpv draws into our FBO and we put back
            // what Slint's renderer had bound.
            let rendered = unsafe {
                let previous = gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING);
                let mut viewport = [0i32; 4];
                gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
                // mpv expects OpenGL's default state; Slint's renderer leaves some of it
                // changed (pixel unpacking for its glyph uploads, blending, scissoring).
                let unpack =
                    [glow::UNPACK_ROW_LENGTH, glow::UNPACK_SKIP_PIXELS, glow::UNPACK_SKIP_ROWS, glow::UNPACK_ALIGNMENT]
                        .map(|p| (p, gl.get_parameter_i32(p)));
                for (p, _) in unpack {
                    gl.pixel_store_i32(p, if p == glow::UNPACK_ALIGNMENT { 4 } else { 0 });
                }
                gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
                gl.active_texture(glow::TEXTURE0);
                gl.disable(glow::BLEND);
                gl.disable(glow::SCISSOR_TEST);
                gl.disable(glow::STENCIL_TEST);
                gl.disable(glow::DEPTH_TEST);
                gl.disable(glow::CULL_FACE);
                gl.color_mask(true, true, true, true);
                let rendered = ctx.render(t.fbo.0.get(), w, h);
                for (p, v) in unpack {
                    gl.pixel_store_i32(p, v);
                }
                let previous = std::num::NonZeroU32::new(previous as u32).map(glow::NativeFramebuffer);
                gl.bind_framebuffer(glow::FRAMEBUFFER, previous);
                gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
                rendered
            };
            if let Err(e) = rendered {
                warn!(error = %e, "video frame");
                drop_target(gl, &mut replacement);
                return false;
            }
        }
        if let Some(target) = replacement {
            // SAFETY: the texture remains alive until its image is replaced or the context is torn down.
            let image = unsafe {
                BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(target.texture.0, (w as u32, h as u32).into())
            }
            .origin(BorrowedOpenGLTextureOrigin::TopLeft)
            .build();
            set_image(image);
            drop_target(gl, &mut self.target);
            self.target = Some(target);
        }
        true
    }

    fn before_rendering_laptop(
        &mut self,
        laptop: &LaptopWindow,
        slot: &VideoSlot,
        get_proc_address: &dyn Fn(&std::ffi::CStr) -> *const std::ffi::c_void,
        wake: &(impl Fn() + Send + Sync + Clone + 'static),
        commands: &UnboundedSender<Command>,
    ) {
        self.ensure_gl(get_proc_address);
        let ui = laptop.global::<TvUi>();
        let is_tv = laptop.global::<Nav>().get_layout() == "tv";
        self.sync_slot(
            is_tv,
            slot,
            get_proc_address,
            wake,
            commands,
            || ui.set_video(slint::Image::default()),
            || {
                ui.set_corner_render_failed(false);
                ui.set_video_on(true);
                ui.set_video_full(true);
                crate::tv_nav::sync(laptop);
            },
            || {
                ui.set_video_on(false);
                ui.set_video_full(false);
                ui.set_video(slint::Image::default());
                crate::tv_nav::sync(laptop);
            },
        );
        let corner = ui.get_corner_live();
        if self.ctx.is_none() || !(ui.get_video_full() || corner) {
            return;
        }
        if self.in_corner != corner {
            self.in_corner = corner;
            self.resize_after = None;
            if ui.get_corner_supported() && ui.get_corner_animate() && self.target.is_some() {
                let duration = Duration::from_millis(300);
                self.resize_after = Some(Instant::now() + duration);
                let weak = laptop.as_weak();
                slint::Timer::single_shot(duration, move || {
                    if let Some(window) = weak.upgrade() {
                        window.window().request_redraw();
                    }
                });
            }
        }
        let size = laptop.window().size();
        // Strip: the picture sits above the ticker's band, so render it that much shorter
        // instead of letting the Image scale a full-height frame down a second time.
        let band = if !corner && laptop.global::<crate::TickerState>().get_reserve() {
            strip_band_px(ui.get_u(), laptop.window().scale_factor())
        } else {
            0
        };
        let scale = laptop.window().scale_factor();
        let (mut w, mut h) = if corner {
            ((ui.get_corner_width() * scale).round() as i32, (ui.get_corner_height() * scale).round() as i32)
        } else {
            (size.width as i32, size.height as i32 - band)
        };
        if self.resize_after.is_some_and(|until| Instant::now() < until)
            && let Some(target) = &self.target
        {
            (w, h) = (target.w, target.h);
        }
        if !self.render_frame(w.max(1), h.max(1), |img| ui.set_video(img)) && corner {
            ui.set_corner_render_failed(true);
            laptop.global::<Dash>().invoke_transport("pause".into());
        }
    }

    fn before_rendering_tv(
        &mut self,
        tv: &TvWindow,
        is_dual: bool,
        slot: &VideoSlot,
        get_proc_address: &dyn Fn(&std::ffi::CStr) -> *const std::ffi::c_void,
        wake: &(impl Fn() + Send + Sync + Clone + 'static),
        commands: &UnboundedSender<Command>,
    ) {
        self.ensure_gl(get_proc_address);
        self.sync_slot(
            is_dual,
            slot,
            get_proc_address,
            wake,
            commands,
            || tv.set_video(slint::Image::default()),
            || tv.set_video_on(true),
            || {
                tv.set_video_on(false);
                tv.set_video(slint::Image::default());
            },
        );
        if self.ctx.is_none() {
            return;
        }
        let size = tv.window().size();
        self.render_frame(size.width.max(1) as i32, size.height.max(1) as i32, |img| tv.set_video(img));
    }

    /// The GL context is going away: free everything that lives in it.
    fn teardown(&mut self) {
        self.ctx = None;
        if let Some(gl) = &self.gl {
            drop_target(gl, &mut self.target);
        }
        self.gl = None;
    }
}

/// The Strip ticker's band height in physical pixels: 72 design px × the UI scale × the
/// window's scale factor (matches `72px * TvUi.u` in the shells).
fn strip_band_px(u: f32, scale_factor: f32) -> i32 {
    (72.0 * u * scale_factor).round() as i32
}

fn drop_target(gl: &glow::Context, target: &mut Option<Target>) {
    if let Some(old) = target.take() {
        // SAFETY: GL context current; these objects are ours.
        unsafe {
            gl.delete_framebuffer(old.fbo);
            gl.delete_texture(old.texture);
        }
    }
}

/// An RGBA texture with a framebuffer around it.
///
/// # Safety
/// The GL context must be current.
unsafe fn create_target(gl: &glow::Context, w: i32, h: i32) -> Result<Target, String> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            w,
            h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.bind_texture(glow::TEXTURE_2D, None);

        let previous = gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING);
        let fbo = match gl.create_framebuffer() {
            Ok(fbo) => fbo,
            Err(error) => {
                gl.delete_texture(texture);
                return Err(error);
            }
        };
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        let previous = std::num::NonZeroU32::new(previous as u32).map(glow::NativeFramebuffer);
        gl.bind_framebuffer(glow::FRAMEBUFFER, previous);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(fbo);
            gl.delete_texture(texture);
            return Err(format!("framebuffer incomplete (0x{status:x})"));
        }
        Ok(Target { texture, fbo, w, h })
    }
}

#[cfg(test)]
mod tests {
    use super::strip_band_px;

    #[test]
    fn strip_band_follows_ui_scale_and_dpi() {
        assert_eq!(strip_band_px(1.0, 1.0), 72); // 1080p at 100%
        assert_eq!(strip_band_px(2.0, 1.0), 144); // 4K at 100%
        assert_eq!(strip_band_px(0.5, 2.0), 72); // 1080p panel at 200%
        assert_eq!(strip_band_px(1.0 / 1.5, 1.5), 72); // 1080p at 150%
    }
}
