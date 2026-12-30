//! The page's surface, and egui's triangles on it.

use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};

/// What the surface is made on: a window of Android, or a layer of an iPhone's view.
pub trait Ground {
    fn target(&self) -> wgpu::SurfaceTargetUnsafe;
}

pub struct Screen<G: Ground> {
    pub name: String,
    pub size: [u32; 2],
    renderer: Renderer,
    /// None while the page is out of sight: the system takes the window away, the rest stays.
    surface: Option<(wgpu::Surface<'static>, G)>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    instance: wgpu::Instance,
    /// The buffer for the next picture, once it is free.
    next: Option<wgpu::SurfaceTexture>,
    /// Textures that came while there was nothing to draw on.
    kept: Vec<egui::TexturesDelta>,
}

fn surface(instance: &wgpu::Instance, g: &impl Ground) -> Result<wgpu::Surface<'static>, String> {
    unsafe { instance.create_surface_unsafe(g.target()) }.map_err(|e| e.to_string())
}

impl<G: Ground> Screen<G> {
    pub fn new(ground: G, size: [u32; 2]) -> Result<Screen<G>, String> {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = if cfg!(target_os = "ios") { wgpu::Backends::METAL } else { wgpu::Backends::VULKAN | wgpu::Backends::GL };
        let instance = wgpu::Instance::new(d);
        let surface = surface(&instance, &ground)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() })).map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm)).or(caps.formats.first().copied()).ok_or("the surface has no format")?;
        let mut config = surface.get_default_config(&adapter, size[0].max(1), size[1].max(1)).ok_or("the surface doesn't go with the graphics chip")?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);
        let renderer = Renderer::new(&device, format, RendererOptions { dithering: false, ..Default::default() });
        Ok(Screen { name: format!("{} ({:?}, {:?})", info.name, info.backend, format), size, renderer, surface: Some((surface, ground)), config, device, queue, instance, next: None, kept: vec![] })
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
    pub fn attach(&mut self, ground: G, size: [u32; 2]) -> Result<(), String> {
        self.gone();
        self.size = size;
        (self.config.width, self.config.height) = (size[0].max(1), size[1].max(1));
        let made = surface(&self.instance, &ground)?;
        made.configure(&self.device, &self.config);
        self.surface = Some((made, ground));
        Ok(())
    }

    pub fn ground(&self) -> Option<&G> {
        self.surface.as_ref().map(|s| &s.1)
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

    /// Waits until a buffer is free: before the input is read, so that the picture has the newest one.
    pub fn acquire(&mut self) {
        let (None, Some((surface, _))) = (&self.next, &self.surface) else { return };
        for _ in 0..2 {
            match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                    self.next = Some(t);
                    return;
                }
                // The system has changed the window: it is there again after this.
                _ => surface.configure(&self.device, &self.config),
            }
        }
    }

    fn take(&mut self, d: &mut egui::TexturesDelta) {
        for (id, list) in &d.set {
            for d in list {
                self.renderer.update_texture(&self.device, &self.queue, *id, d);
            }
        }
        for id in &d.free {
            self.renderer.free_texture(id);
        }
        d.clear();
    }

    /// Hands over one picture. False: there was no buffer for it, and it has to be drawn again.
    pub fn draw(&mut self, ctx: &egui::Context, mut out: egui::FullOutput, scale: f32) -> bool {
        self.acquire();
        let Some(picture) = self.next.take() else {
            // Its textures are needed all the same.
            self.kept.push(std::mem::take(&mut out.textures_delta));
            return false;
        };
        for mut d in std::mem::take(&mut self.kept) {
            self.take(&mut d);
        }
        for (id, list) in &out.textures_delta.set {
            for d in list {
                self.renderer.update_texture(&self.device, &self.queue, *id, d);
            }
        }
        let jobs = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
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
        out.textures_delta.clear();
        self.queue.submit(first.into_iter().chain([encoder.finish()]));
        self.queue.present(picture);
        true
    }
}
