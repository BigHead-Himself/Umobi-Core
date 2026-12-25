//! The window's surface, and egui's triangles on it.

use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use ndk::native_window::NativeWindow;
use raw_window_handle::{AndroidDisplayHandle, HasWindowHandle, RawDisplayHandle};

pub struct Screen {
    pub name: String,
    pub size: [u32; 2],
    renderer: Renderer,
    /// None while the page is out of sight: Android takes the window away, the rest stays.
    surface: Option<(wgpu::Surface<'static>, NativeWindow)>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    instance: wgpu::Instance,
    /// The buffer for the next picture, once it is free.
    next: Option<wgpu::SurfaceTexture>,
}

fn surface(instance: &wgpu::Instance, window: &NativeWindow) -> wgpu::Surface<'static> {
    let target = wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())), raw_window_handle: window.window_handle().expect("a window").as_raw() };
    unsafe { instance.create_surface_unsafe(target) }.expect("a surface")
}

impl Screen {
    /// `backend`: "vulkan", "gl", or empty for whichever works first.
    pub fn new(window: NativeWindow, size: [u32; 2], backend: &str) -> Screen {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = match backend.split('-').next().unwrap_or_default() {
            "vulkan" => wgpu::Backends::VULKAN,
            "gl" => wgpu::Backends::GL,
            _ => wgpu::Backends::VULKAN | wgpu::Backends::GL,
        };
        let instance = wgpu::Instance::new(d);
        let surface = surface(&instance, &window);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).expect("a graphics chip");
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()), ..Default::default() })).expect("a device");
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm)).unwrap_or(caps.formats[0]);
        let mut config = surface.get_default_config(&adapter, size[0].max(1), size[1].max(1)).expect("a configuration");
        config.format = format;
        config.present_mode = if backend.ends_with("mailbox") && caps.present_modes.contains(&wgpu::PresentMode::Mailbox) { wgpu::PresentMode::Mailbox } else { wgpu::PresentMode::Fifo };
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);
        let renderer = Renderer::new(&device, format, RendererOptions { dithering: false, ..Default::default() });
        Screen { name: format!("{} ({:?}, {:?})", info.name, info.backend, format), size, renderer, surface: Some((surface, window)), config, device, queue, instance, next: None }
    }

    pub fn visible(&self) -> bool {
        self.surface.is_some()
    }

    /// The window is about to go.
    pub fn gone(&mut self) {
        self.next = None;
        self.surface = None;
    }

    /// A new window for the same page.
    pub fn attach(&mut self, window: NativeWindow, size: [u32; 2]) {
        self.gone();
        self.size = size;
        (self.config.width, self.config.height) = (size[0].max(1), size[1].max(1));
        let made = surface(&self.instance, &window);
        made.configure(&self.device, &self.config);
        self.surface = Some((made, window));
    }

    pub fn same(&self, w: &NativeWindow) -> bool {
        self.surface.as_ref().is_some_and(|s| s.1 == *w)
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        if self.size != size {
            self.next = None;
            self.size = size;
            (self.config.width, self.config.height) = (size[0].max(1), size[1].max(1));
            if let Some(s) = &self.surface {
                s.0.configure(&self.device, &self.config);
            }
        }
    }

    /// Waits until a buffer is free.
    pub fn acquire(&mut self) {
        if let (None, Some((surface, _))) = (&self.next, &self.surface) {
            match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => self.next = Some(t),
                other => {
                    crate::log(&format!("no picture to draw on: {other:?}"));
                    surface.configure(&self.device, &self.config);
                }
            }
        }
    }

    /// Hands over one picture. Gives how long the work took (`so_far` ms before, without the wait for a free buffer).
    pub fn draw(&mut self, ctx: &egui::Context, out: egui::FullOutput, scale: f32, so_far: impl Fn() -> f64) -> f64 {
        let jobs = ctx.tessellate(out.shapes, scale);
        for (id, list) in &out.textures_delta.set {
            for d in list {
                self.renderer.update_texture(&self.device, &self.queue, *id, d);
            }
        }
        let before = so_far();
        self.acquire();
        let Some(picture) = self.next.take() else { return before };
        let waited = so_far() - before;
        let view = picture.texture.create_view(&Default::default());
        let screen = ScreenDescriptor { size_in_pixels: self.size, pixels_per_point: scale };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let first = self.renderer.update_buffers(&self.device, &self.queue, &mut encoder, &jobs, &screen);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        self.renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
        for id in &out.textures_delta.free {
            self.renderer.free_texture(id);
        }
        self.queue.submit(first.into_iter().chain([encoder.finish()]));
        self.queue.present(picture);
        so_far() - waited
    }
}
