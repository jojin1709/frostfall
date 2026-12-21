//! Frostfall Studio: warm cozy cream/ivory dashboard inspired by the user's
//! reference design, showcasing all real painted artwork from `site/img/`.
//!
//! Performance rules:
//! - Decodes all embedded thumbnails ONCE at startup into RAM.
//! - Uses `Rgba8UnormSrgb` texture format so colors & paintings match 1:1
//!   with zero gamma washout.
//! - Redraws ONLY on hover-target change or click (0% idle CPU, zero lag).
//! - Spawned on demand and destroyed on close (AGENTS.md hard rule 7).

use std::path::PathBuf;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use render::{wgpu, Gpu};
use sim::{Intensity, Weather};
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Icon, Window, WindowId};

use crate::app::TrayAction;
use crate::debug_text;
use crate::settings::Settings;
use crate::toy::ToyKind;

pub const PANEL_W: u32 = 920;
pub const PANEL_H: u32 = 600;

// Embedded crisp thumbnails generated from `site/img/*.png` (1.37 MB total).
const THUMB_LOGO: &[u8] = include_bytes!("../assets/thumbs/logo.png");
const THUMB_HERO: &[u8] = include_bytes!("../assets/thumbs/hero-night.png");
const THUMB_CHRISTMAS: &[u8] = include_bytes!("../assets/thumbs/christmas.png");
const THUMB_WINTER: &[u8] = include_bytes!("../assets/thumbs/winter.png");
const THUMB_SAKURA: &[u8] = include_bytes!("../assets/thumbs/sakura.png");
const THUMB_RAIN: &[u8] = include_bytes!("../assets/thumbs/rain.png");
const THUMB_AUTUMN: &[u8] = include_bytes!("../assets/thumbs/autumn.png");
const THUMB_STARS: &[u8] = include_bytes!("../assets/thumbs/stars.png");
const THUMB_FIREFLIES: &[u8] = include_bytes!("../assets/thumbs/fireflies.png");
const THUMB_SPRING: &[u8] = include_bytes!("../assets/thumbs/spring.png");
const THUMB_LAKE: &[u8] = include_bytes!("../assets/thumbs/lake.png");
const THUMB_CAT: &[u8] = include_bytes!("../assets/thumbs/cat.png");
const THUMB_PENGUIN: &[u8] = include_bytes!("../assets/thumbs/penguin.png");
const THUMB_BUNNY: &[u8] = include_bytes!("../assets/thumbs/bunny.png");

const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/tray-icon-32.rgba");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Atmosphere,
    Scenes,
    Companions,
    About,
}

#[derive(Clone, Copy, Debug)]
pub struct WallpaperPreset {
    pub file: &'static str,
    pub name: &'static str,
    pub sub: &'static str,
    thumb: &'static [u8],
}

pub const WALLPAPERS: [WallpaperPreset; 10] = [
    WallpaperPreset {
        file: "hero-night.png",
        name: "WINTER CABIN",
        sub: "SNOWY NIGHT",
        thumb: THUMB_HERO,
    },
    WallpaperPreset {
        file: "sakura.png",
        name: "KYOTO BLOSSOMS",
        sub: "SPRING DUSK",
        thumb: THUMB_SAKURA,
    },
    WallpaperPreset {
        file: "rain.png",
        name: "MIDNIGHT RAIN",
        sub: "COZY WINDOW",
        thumb: THUMB_RAIN,
    },
    WallpaperPreset {
        file: "autumn.png",
        name: "GOLDEN VALLEY",
        sub: "AUTUMN LEAVES",
        thumb: THUMB_AUTUMN,
    },
    WallpaperPreset {
        file: "christmas.png",
        name: "HOLIDAY LIGHTS",
        sub: "FESTIVE EVE",
        thumb: THUMB_CHRISTMAS,
    },
    WallpaperPreset {
        file: "winter.png",
        name: "FROST PEAKS",
        sub: "CRISP WINTER",
        thumb: THUMB_WINTER,
    },
    WallpaperPreset {
        file: "stars.png",
        name: "STARRY SKY",
        sub: "METEOR SHOWER",
        thumb: THUMB_STARS,
    },
    WallpaperPreset {
        file: "fireflies.png",
        name: "FIREFLY GLOW",
        sub: "WARM EVENING",
        thumb: THUMB_FIREFLIES,
    },
    WallpaperPreset {
        file: "spring.png",
        name: "SPRING MEADOW",
        sub: "FRESH BLOOM",
        thumb: THUMB_SPRING,
    },
    WallpaperPreset {
        file: "lake.png",
        name: "ALPINE LAKE",
        sub: "CALM WATER",
        thumb: THUMB_LAKE,
    },
];

/// Resolve a wallpaper preset to its real full-resolution PNG on disk.
/// Checks: next to executable (`wallpapers/`), then repo `site/img/`.
/// Falls back to writing the embedded thumbnail if neither is found.
pub fn resolve_wallpaper_path(index: usize) -> anyhow::Result<PathBuf> {
    let preset = WALLPAPERS
        .get(index)
        .ok_or_else(|| anyhow::anyhow!("unknown wallpaper preset {index}"))?;

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let installed = dir.join("wallpapers").join(preset.file);
            if installed.is_file() {
                return Ok(installed);
            }
        }
    }
    let repo_img = PathBuf::from("site").join("img").join(preset.file);
    if repo_img.is_file() {
        return Ok(std::fs::canonicalize(repo_img)?);
    }
    // Fallback: write embedded PNG into config dir.
    let dir = platform::config_dir().join("wallpapers");
    std::fs::create_dir_all(&dir)?;
    let out = dir.join(preset.file);
    std::fs::write(&out, preset.thumb)?;
    Ok(out)
}

#[derive(Clone)]
struct DecodedImg {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

fn decode_png(bytes: &[u8]) -> Option<DecodedImg> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    // Convert RGB/Gray to RGBA if needed.
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => buf.into_iter().flat_map(|g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Some(DecodedImg {
        w: info.width,
        h: info.height,
        rgba,
    })
}

struct ImageCache {
    logo: Option<DecodedImg>,
    scenes: Vec<Option<DecodedImg>>,
    cat: Option<DecodedImg>,
    penguin: Option<DecodedImg>,
    bunny: Option<DecodedImg>,
}

impl ImageCache {
    fn load() -> Self {
        Self {
            logo: decode_png(THUMB_LOGO),
            scenes: WALLPAPERS.iter().map(|wp| decode_png(wp.thumb)).collect(),
            cat: decode_png(THUMB_CAT),
            penguin: decode_png(THUMB_PENGUIN),
            bunny: decode_png(THUMB_BUNNY),
        }
    }
}

#[derive(Clone)]
enum HitAction {
    SwitchTab(Tab),
    App(TrayAction),
}

struct HitRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    action: HitAction,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlitVert {
    pos: [f32; 2],
    uv: [f32; 2],
}

const BLIT_SHADER: &str = r#"
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>) -> VsOut {
    var out: VsOut;
    out.pos = vec4<f32>(pos, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, in.uv);
}
"#;

pub struct SettingsWindow {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
    pixels: Vec<u8>,
    images: ImageCache,
    hits: Vec<HitRect>,
    tab: Tab,
    cursor: (f32, f32),
    last_hovered: Option<usize>,
    dirty: bool,
    active_wallpaper: usize,
}

impl SettingsWindow {
    pub fn new(event_loop: &ActiveEventLoop, gpu: &Gpu) -> anyhow::Result<Self> {
        let mut attrs = Window::default_attributes()
            .with_title("Frostfall")
            .with_inner_size(PhysicalSize::new(PANEL_W, PANEL_H))
            .with_resizable(false)
            .with_visible(true);
        if let Ok(icon) = Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), 32, 32) {
            attrs = attrs.with_window_icon(Some(icon));
        }
        let window = Arc::new(event_loop.create_window(attrs)?);
        let surface = gpu.instance.create_surface(window.clone())?;
        let mut config = surface
            .get_default_config(&gpu.adapter, PANEL_W, PANEL_H)
            .ok_or_else(|| anyhow::anyhow!("settings surface not supported"))?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);

        // Use sRGB texture format when swapchain is sRGB so cream/gold/artwork
        // colors match their true values without gamma washout.
        let is_srgb = matches!(
            config.format,
            wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
        );
        let tex_format = if is_srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("studio.fb"),
            size: wgpu::Extent3d {
                width: PANEL_W,
                height: PANEL_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: tex_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("studio.sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let shader = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("studio.wgsl"),
                source: wgpu::ShaderSource::Wgsl(BLIT_SHADER.into()),
            });
        let bgl = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("studio.bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("studio.bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("studio.layout"),
                bind_group_layouts: &[Some(&bgl)],
                immediate_size: 0,
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("studio.pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<BlitVert>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 0,
                                shader_location: 0,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 8,
                                shader_location: 1,
                            },
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

        let verts = [
            BlitVert {
                pos: [-1.0, 1.0],
                uv: [0.0, 0.0],
            },
            BlitVert {
                pos: [1.0, 1.0],
                uv: [1.0, 0.0],
            },
            BlitVert {
                pos: [1.0, -1.0],
                uv: [1.0, 1.0],
            },
            BlitVert {
                pos: [-1.0, 1.0],
                uv: [0.0, 0.0],
            },
            BlitVert {
                pos: [1.0, -1.0],
                uv: [1.0, 1.0],
            },
            BlitVert {
                pos: [-1.0, -1.0],
                uv: [0.0, 1.0],
            },
        ];
        let vertex_buffer = wgpu::util::DeviceExt::create_buffer_init(
            &gpu.device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("studio.verts"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            },
        );

        window.request_redraw();
        Ok(Self {
            window,
            surface,
            config,
            pipeline,
            texture,
            bind_group,
            vertex_buffer,
            pixels: vec![0u8; (PANEL_W * PANEL_H * 4) as usize],
            images: ImageCache::load(),
            hits: Vec::new(),
            tab: Tab::Atmosphere,
            cursor: (-1.0, -1.0),
            last_hovered: None,
            dirty: true,
            active_wallpaper: 0,
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.window.request_redraw();
    }

    fn hit_index(&self, cx: i32, cy: i32) -> Option<usize> {
        self.hits
            .iter()
            .position(|h| cx >= h.x && cx < h.x + h.w && cy >= h.y && cy < h.y + h.h)
    }

    pub fn on_event(
        &mut self,
        event: &WindowEvent,
        _settings: &Settings,
        _paused: bool,
    ) -> (bool, Option<TrayAction>) {
        match event {
            WindowEvent::CloseRequested => (true, None),
            WindowEvent::RedrawRequested => {
                self.dirty = true;
                (false, None)
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32, position.y as f32);
                // Only repaint when hover target ACTUALLY changes (zero lag!).
                let hov = self.hit_index(position.x as i32, position.y as i32);
                if hov != self.last_hovered {
                    self.last_hovered = hov;
                    self.dirty = true;
                    self.window.request_redraw();
                }
                (false, None)
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let (cx, cy) = (self.cursor.0 as i32, self.cursor.1 as i32);
                let action = self.hit_index(cx, cy).map(|i| self.hits[i].action.clone());
                match action {
                    Some(HitAction::SwitchTab(t)) => {
                        self.tab = t;
                        self.last_hovered = None;
                        self.dirty = true;
                        self.window.request_redraw();
                        (false, None)
                    }
                    Some(HitAction::App(a)) => {
                        if let TrayAction::ApplyWallpaper(idx) = a {
                            self.active_wallpaper = idx;
                        }
                        self.dirty = true;
                        self.window.request_redraw();
                        (false, Some(a))
                    }
                    None => (false, None),
                }
            }
            _ => (false, None),
        }
    }

    pub fn render(
        &mut self,
        gpu: &Gpu,
        settings: &Settings,
        paused: bool,
        toy_count: usize,
    ) -> anyhow::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        self.paint(settings, paused, toy_count);

        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * PANEL_W),
                rows_per_image: Some(PANEL_H),
            },
            wgpu::Extent3d {
                width: PANEL_W,
                height: PANEL_H,
                depth_or_array_layers: 1,
            },
        );

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&gpu.device, &self.config);
                return Ok(());
            }
            _ => return Ok(()),
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("studio.encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("studio.pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.draw(0..6, 0..1);
        }
        gpu.queue.submit(Some(encoder.finish()));
        gpu.queue.present(frame);
        Ok(())
    }

    fn paint(&mut self, settings: &Settings, paused: bool, toy_count: usize) {
        self.hits.clear();
        let (w, h) = (PANEL_W as i32, PANEL_H as i32);
        let cx = self.cursor.0 as i32;
        let cy = self.cursor.1 as i32;
        let hov =
            |x: i32, y: i32, rw: i32, rh: i32| cx >= x && cx < x + rw && cy >= y && cy < y + rh;

        // Cozy cream / ivory palette matching the reference image.
        let bg = [250, 246, 240]; // #FAF6F0 warm ivory
        let card = [255, 253, 249]; // #FFFDF9 crisp card
        let pill_bg = [239, 232, 222]; // #EFE8DE linen pill bar
        let border = [221, 210, 194]; // #DDD2C2 soft sand border
        let ink = [59, 49, 41]; // #3B3129 warm espresso
        let muted = [125, 112, 99]; // #7D7063 taupe
        let gold = [198, 150, 75]; // #C6964B festive gold
        let red = [184, 32, 46]; // #B8202E festive crimson
        let shelf = [217, 195, 163]; // #D9C3A3 wooden companion shelf
        let shelf_dark = [182, 152, 114];
        let white = [255, 255, 255];

        fill_rect(&mut self.pixels, w, h, 0, 0, w, h, bg);

        // Top header bar.
        fill_rect(&mut self.pixels, w, h, 0, 0, w, 68, card);
        fill_rect(&mut self.pixels, w, h, 0, 68, w, 1, border);
        if let Some(logo) = &self.images.logo {
            blit_scaled(&mut self.pixels, w, h, logo, 24, 14, 40, 40);
        }
        draw_text(&mut self.pixels, w, h, "FROSTFALL", 74, 26, 2, ink);

        // Centered tab pill switcher.
        round_rect(&mut self.pixels, w, h, 258, 16, 424, 38, 19, pill_bg);
        let tabs = [
            (Tab::Atmosphere, "ATMOSPHERE", 264, 118),
            (Tab::Scenes, "SCENES", 386, 92),
            (Tab::Companions, "COMPANIONS", 482, 116),
            (Tab::About, "ABOUT", 602, 74),
        ];
        for (tab, label, tx, tw) in tabs {
            let active = self.tab == tab;
            if active {
                round_rect(&mut self.pixels, w, h, tx, 20, tw, 30, 15, white);
            } else if hov(tx, 20, tw, 30) {
                round_rect(&mut self.pixels, w, h, tx, 20, tw, 30, 15, [246, 241, 234]);
            }
            let lx = tx + (tw - (label.len() as i32 * 6)) / 2;
            draw_text(
                &mut self.pixels,
                w,
                h,
                label,
                lx,
                31,
                1,
                if active { ink } else { muted },
            );
            self.hits.push(HitRect {
                x: tx,
                y: 20,
                w: tw,
                h: 30,
                action: HitAction::SwitchTab(tab),
            });
        }

        // Right-side FPS + Pause + Quit pills.
        let fps_next = if settings.fps_cap == 30 { 60 } else { 30 };
        let fx = 700;
        round_rect(
            &mut self.pixels,
            w,
            h,
            fx,
            20,
            70,
            30,
            15,
            if hov(fx, 20, 70, 30) { gold } else { pill_bg },
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            if settings.fps_cap == 60 {
                "60 FPS"
            } else {
                "30 FPS"
            },
            fx + 17,
            31,
            1,
            if hov(fx, 20, 70, 30) { white } else { ink },
        );
        self.hits.push(HitRect {
            x: fx,
            y: 20,
            w: 70,
            h: 30,
            action: HitAction::App(TrayAction::SetFpsCap(fps_next)),
        });

        let px = 778;
        round_rect(
            &mut self.pixels,
            w,
            h,
            px,
            20,
            66,
            30,
            15,
            if paused { red } else { pill_bg },
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            if paused { "RESUME" } else { "PAUSE" },
            px + 15,
            31,
            1,
            if paused { white } else { ink },
        );
        self.hits.push(HitRect {
            x: px,
            y: 20,
            w: 66,
            h: 30,
            action: HitAction::App(TrayAction::TogglePause),
        });

        let qx = 852;
        round_rect(
            &mut self.pixels,
            w,
            h,
            qx,
            20,
            48,
            30,
            15,
            if hov(qx, 20, 48, 30) { red } else { pill_bg },
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "QUIT",
            qx + 12,
            31,
            1,
            if hov(qx, 20, 48, 30) { white } else { ink },
        );
        self.hits.push(HitRect {
            x: qx,
            y: 20,
            w: 48,
            h: 30,
            action: HitAction::App(TrayAction::Quit),
        });

        match self.tab {
            Tab::Atmosphere => self.paint_atmosphere(
                settings, card, border, pill_bg, ink, muted, gold, red, shelf, shelf_dark, white,
                hov,
            ),
            Tab::Scenes => self.paint_scenes(card, border, ink, muted, gold, white, hov),
            Tab::Companions => self.paint_companions(
                toy_count, card, border, pill_bg, ink, muted, red, white, hov,
            ),
            Tab::About => self.paint_about(card, border, ink, muted, red),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_atmosphere(
        &mut self,
        settings: &Settings,
        card: [u8; 3],
        border: [u8; 3],
        pill_bg: [u8; 3],
        ink: [u8; 3],
        muted: [u8; 3],
        gold: [u8; 3],
        red: [u8; 3],
        shelf: [u8; 3],
        shelf_dark: [u8; 3],
        white: [u8; 3],
        hov: impl Fn(i32, i32, i32, i32) -> bool,
    ) {
        let (w, h) = (PANEL_W as i32, PANEL_H as i32);

        // Left Card: Atmosphere Stage
        let (lx, ly, lw, lh) = (24, 92, 424, 484);
        round_rect(&mut self.pixels, w, h, lx, ly, lw, lh, 18, border);
        round_rect(
            &mut self.pixels,
            w,
            h,
            lx + 1,
            ly + 1,
            lw - 2,
            lh - 2,
            17,
            card,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "ATMOSPHERE STAGE",
            lx + 22,
            ly + 20,
            2,
            ink,
        );

        // Real painted artwork preview inside stage!
        let stage_idx = self.active_wallpaper.min(self.images.scenes.len() - 1);
        round_rect(
            &mut self.pixels,
            w,
            h,
            lx + 22,
            ly + 50,
            lw - 44,
            234,
            14,
            border,
        );
        if let Some(img) = &self.images.scenes[stage_idx] {
            blit_scaled(&mut self.pixels, w, h, img, lx + 24, ly + 52, lw - 48, 230);
        }
        // Subtle label pill at bottom-left of stage.
        round_rect(&mut self.pixels, w, h, lx + 34, ly + 244, 152, 26, 13, card);
        draw_text(
            &mut self.pixels,
            w,
            h,
            WALLPAPERS[stage_idx].name,
            lx + 46,
            ly + 254,
            1,
            ink,
        );

        // 6 weather icon buttons row (matching reference image!)
        let fx_items = [
            (Weather::Snow, "SNOW", [156, 202, 245]),
            (Weather::Sakura, "SAKURA", [244, 168, 196]),
            (Weather::Rain, "RAIN", [112, 164, 218]),
            (Weather::Leaves, "AUTUMN", [224, 136, 62]),
            (Weather::Starfall, "STARS", [62, 74, 128]),
            (Weather::Fireflies, "FLIES", [184, 218, 92]),
        ];
        for (i, (weather, label, swatch)) in fx_items.iter().enumerate() {
            let cx = lx + 50 + i as i32 * 64;
            let cy = ly + 332;
            let on = settings.effects.enabled(*weather);
            let ring = if on {
                gold
            } else if hov(cx - 26, cy - 26, 52, 52) {
                red
            } else {
                border
            };
            blend_circle(&mut self.pixels, w, h, cx, cy, 26, ring, 1.0);
            blend_circle(&mut self.pixels, w, h, cx, cy, 23, white, 1.0);
            blend_circle(&mut self.pixels, w, h, cx, cy, 19, *swatch, 1.0);
            if on {
                blend_circle(&mut self.pixels, w, h, cx + 16, cy - 16, 6, red, 1.0);
            }
            let lx_lbl = cx - (label.len() as i32 * 6) / 2;
            draw_text(
                &mut self.pixels,
                w,
                h,
                label,
                lx_lbl,
                cy + 32,
                1,
                if on { ink } else { muted },
            );
            self.hits.push(HitRect {
                x: cx - 28,
                y: cy - 28,
                w: 56,
                h: 68,
                action: HitAction::App(TrayAction::ToggleEffect(*weather)),
            });
        }

        // Intensity pills + lightning toggle
        draw_text(
            &mut self.pixels,
            w,
            h,
            "INTENSITY",
            lx + 24,
            ly + 394,
            1,
            muted,
        );
        let cur_int: Intensity = settings.intensity.into();
        for (i, (val, lbl)) in [
            (Intensity::Low, "LOW"),
            (Intensity::Medium, "MEDIUM"),
            (Intensity::High, "HIGH"),
        ]
        .iter()
        .enumerate()
        {
            let bx = lx + 24 + i as i32 * 128;
            let act = cur_int == *val;
            round_rect(
                &mut self.pixels,
                w,
                h,
                bx,
                ly + 412,
                118,
                32,
                16,
                if act { gold } else { pill_bg },
            );
            let tx = bx + (118 - lbl.len() as i32 * 6) / 2;
            draw_text(
                &mut self.pixels,
                w,
                h,
                lbl,
                tx,
                ly + 424,
                1,
                if act { white } else { ink },
            );
            self.hits.push(HitRect {
                x: bx,
                y: ly + 412,
                w: 118,
                h: 32,
                action: HitAction::App(TrayAction::SetIntensity(*val)),
            });
        }

        let l_on = settings.lightning;
        round_rect(
            &mut self.pixels,
            w,
            h,
            lx + 24,
            ly + 452,
            lw - 48,
            24,
            12,
            if l_on { gold } else { pill_bg },
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            if l_on {
                "RAIN LIGHTNING: ON (SUBTLE)"
            } else {
                "RAIN LIGHTNING: OFF"
            },
            lx + 124,
            ly + 460,
            1,
            if l_on { white } else { muted },
        );
        self.hits.push(HitRect {
            x: lx + 24,
            y: ly + 452,
            w: lw - 48,
            h: 24,
            action: HitAction::App(TrayAction::ToggleLightning),
        });

        // Right Card: Scene & Companion Shelf
        let (rx, ry, rw, rh) = (468, 92, 428, 484);
        round_rect(&mut self.pixels, w, h, rx, ry, rw, rh, 18, border);
        round_rect(
            &mut self.pixels,
            w,
            h,
            rx + 1,
            ry + 1,
            rw - 2,
            rh - 2,
            17,
            card,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "SCENE + COMPANION SHELF",
            rx + 22,
            ry + 20,
            2,
            ink,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "FEATURED SCENES (CLICK TO APPLY)",
            rx + 22,
            ry + 50,
            1,
            muted,
        );

        // 3 Featured real painted scene cards (Sakura, Rain, Autumn!)
        let featured = [1usize, 2usize, 3usize];
        for (slot, &idx) in featured.iter().enumerate() {
            let sx = rx + 22 + slot as i32 * 130;
            let sy = ry + 70;
            let is_act = self.active_wallpaper == idx;
            round_rect(
                &mut self.pixels,
                w,
                h,
                sx,
                sy,
                120,
                160,
                12,
                if is_act { gold } else { pill_bg },
            );
            if let Some(img) = &self.images.scenes[idx] {
                blit_scaled(&mut self.pixels, w, h, img, sx + 4, sy + 4, 112, 114);
            }
            draw_text(
                &mut self.pixels,
                w,
                h,
                WALLPAPERS[idx].name,
                sx + 8,
                sy + 126,
                1,
                if is_act { white } else { ink },
            );
            draw_text(
                &mut self.pixels,
                w,
                h,
                WALLPAPERS[idx].sub,
                sx + 8,
                sy + 140,
                1,
                if is_act { white } else { muted },
            );
            self.hits.push(HitRect {
                x: sx,
                y: sy,
                w: 120,
                h: 160,
                action: HitAction::App(TrayAction::ApplyWallpaper(idx)),
            });
        }

        // Desktop Companions & Toys on a cozy wooden shelf!
        draw_text(
            &mut self.pixels,
            w,
            h,
            "DESKTOP COMPANIONS + TOYS",
            rx + 22,
            ry + 258,
            1,
            muted,
        );

        // Wooden shelf bar
        round_rect(
            &mut self.pixels,
            w,
            h,
            rx + 22,
            ry + 390,
            rw - 44,
            14,
            4,
            shelf,
        );
        fill_rect(
            &mut self.pixels,
            w,
            h,
            rx + 24,
            ry + 402,
            rw - 48,
            4,
            shelf_dark,
        );

        let shelf_items: [(ToyKind, &str, Option<&DecodedImg>); 4] = [
            (ToyKind::Cat, "CAT", self.images.cat.as_ref()),
            (ToyKind::Penguin, "PENGUIN", self.images.penguin.as_ref()),
            (ToyKind::Bunny, "BUNNY", self.images.bunny.as_ref()),
            (ToyKind::Tree, "PINE TREE", self.images.scenes[4].as_ref()),
        ];
        for (i, (kind, label, maybe_img)) in shelf_items.iter().enumerate() {
            let cx = rx + 26 + i as i32 * 96;
            let cy = ry + 294;
            if let Some(img) = maybe_img {
                blit_scaled(&mut self.pixels, w, h, img, cx + 6, cy + 6, 76, 76);
            }
            let lx_t = cx + (88 - label.len() as i32 * 6) / 2;
            draw_text(&mut self.pixels, w, h, label, lx_t, ry + 414, 1, ink);
            let add_hov = hov(cx + 12, ry + 432, 64, 24);
            round_rect(
                &mut self.pixels,
                w,
                h,
                cx + 12,
                ry + 432,
                64,
                24,
                12,
                if add_hov { red } else { pill_bg },
            );
            draw_text(
                &mut self.pixels,
                w,
                h,
                "+ ADD",
                cx + 26,
                ry + 441,
                1,
                if add_hov { white } else { ink },
            );
            self.hits.push(HitRect {
                x: cx + 8,
                y: cy,
                w: 72,
                h: 164,
                action: HitAction::App(TrayAction::SpawnToy(*kind)),
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_scenes(
        &mut self,
        card: [u8; 3],
        border: [u8; 3],
        ink: [u8; 3],
        muted: [u8; 3],
        gold: [u8; 3],
        white: [u8; 3],
        hov: impl Fn(i32, i32, i32, i32) -> bool,
    ) {
        let (w, h) = (PANEL_W as i32, PANEL_H as i32);
        draw_text(
            &mut self.pixels,
            w,
            h,
            "ALL SEASONAL SCENES",
            28,
            92,
            2,
            ink,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "CLICK ANY PAINTING TO APPLY IT AS YOUR DESKTOP WALLPAPER",
            28,
            116,
            1,
            muted,
        );
        let cw = 164;
        let ch = 196;
        for (i, wp) in WALLPAPERS.iter().enumerate() {
            let col = (i % 5) as i32;
            let row = (i / 5) as i32;
            let x = 28 + col * (cw + 12);
            let y = 142 + row * (ch + 16);
            let act = self.active_wallpaper == i;
            let bg = if act {
                gold
            } else if hov(x, y, cw, ch) {
                border
            } else {
                card
            };
            round_rect(&mut self.pixels, w, h, x, y, cw, ch, 14, bg);
            if let Some(img) = &self.images.scenes[i] {
                blit_scaled(&mut self.pixels, w, h, img, x + 6, y + 6, cw - 12, 134);
            }
            draw_text(
                &mut self.pixels,
                w,
                h,
                wp.name,
                x + 12,
                y + 150,
                1,
                if act { white } else { ink },
            );
            draw_text(
                &mut self.pixels,
                w,
                h,
                wp.sub,
                x + 12,
                y + 166,
                1,
                if act { white } else { muted },
            );
            self.hits.push(HitRect {
                x,
                y,
                w: cw,
                h: ch,
                action: HitAction::App(TrayAction::ApplyWallpaper(i)),
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_companions(
        &mut self,
        toy_count: usize,
        card: [u8; 3],
        border: [u8; 3],
        pill_bg: [u8; 3],
        ink: [u8; 3],
        muted: [u8; 3],
        red: [u8; 3],
        white: [u8; 3],
        hov: impl Fn(i32, i32, i32, i32) -> bool,
    ) {
        let (w, h) = (PANEL_W as i32, PANEL_H as i32);
        draw_text(
            &mut self.pixels,
            w,
            h,
            "DESKTOP COMPANIONS + TOYS",
            28,
            92,
            2,
            ink,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "PETS WALK, HOP + TURN. DRAG FREELY OR RIGHT-CLICK TO REMOVE.",
            28,
            116,
            1,
            muted,
        );
        let items: [(ToyKind, &str, &str, Option<&DecodedImg>); 6] = [
            (
                ToyKind::Cat,
                "SLEEPING SANTA CAT",
                "WALKS + WAGS TAIL",
                self.images.cat.as_ref(),
            ),
            (
                ToyKind::Penguin,
                "PENGUIN PET",
                "WADDLES + SCARF",
                self.images.penguin.as_ref(),
            ),
            (
                ToyKind::Bunny,
                "BUNNY PET",
                "HOPS HAPPILY",
                self.images.bunny.as_ref(),
            ),
            (
                ToyKind::Snowman,
                "SNOWMAN TOY",
                "RIDES WINDOW TOPS",
                self.images.logo.as_ref(),
            ),
            (
                ToyKind::Tree,
                "CHRISTMAS TREE",
                "MAX 3, GROWS OVER TIME",
                self.images.scenes[4].as_ref(),
            ),
            (
                ToyKind::Slingshot,
                "SLINGSHOT",
                "CANDY-CANE LAUNCHER",
                self.images.scenes[0].as_ref(),
            ),
        ];
        let cw = 278;
        let ch = 152;
        for (i, (kind, name, sub, img_opt)) in items.iter().enumerate() {
            let col = (i % 3) as i32;
            let row = (i / 3) as i32;
            let x = 28 + col * (cw + 16);
            let y = 148 + row * (ch + 18);
            round_rect(&mut self.pixels, w, h, x, y, cw, ch, 16, border);
            round_rect(
                &mut self.pixels,
                w,
                h,
                x + 1,
                y + 1,
                cw - 2,
                ch - 2,
                15,
                card,
            );
            if let Some(img) = img_opt {
                blit_scaled(&mut self.pixels, w, h, img, x + 16, y + 26, 92, 92);
            }
            draw_text(&mut self.pixels, w, h, name, x + 122, y + 40, 1, ink);
            draw_text(&mut self.pixels, w, h, sub, x + 122, y + 58, 1, muted);
            let ah = hov(x + 122, y + 86, 118, 32);
            round_rect(
                &mut self.pixels,
                w,
                h,
                x + 122,
                y + 86,
                118,
                32,
                16,
                if ah { red } else { pill_bg },
            );
            draw_text(
                &mut self.pixels,
                w,
                h,
                "+ ADD TO DESKTOP",
                x + 134,
                y + 98,
                1,
                if ah { white } else { ink },
            );
            self.hits.push(HitRect {
                x,
                y,
                w: cw,
                h: ch,
                action: HitAction::App(TrayAction::SpawnToy(*kind)),
            });
        }

        let cy = 500;
        let ch_btn = hov(28, cy, 240, 42);
        round_rect(
            &mut self.pixels,
            w,
            h,
            28,
            cy,
            240,
            42,
            21,
            if ch_btn { red } else { pill_bg },
        );
        let lbl = format!("CLEAR ALL ({toy_count} ACTIVE)");
        draw_text(
            &mut self.pixels,
            w,
            h,
            &lbl,
            64,
            cy + 17,
            1,
            if ch_btn { white } else { ink },
        );
        self.hits.push(HitRect {
            x: 28,
            y: cy,
            w: 240,
            h: 42,
            action: HitAction::App(TrayAction::ClearToys),
        });
    }

    fn paint_about(
        &mut self,
        card: [u8; 3],
        border: [u8; 3],
        ink: [u8; 3],
        muted: [u8; 3],
        red: [u8; 3],
    ) {
        let (w, h) = (PANEL_W as i32, PANEL_H as i32);
        round_rect(&mut self.pixels, w, h, 28, 108, 864, 240, 20, border);
        round_rect(&mut self.pixels, w, h, 29, 109, 862, 238, 19, card);
        if let Some(logo) = &self.images.logo {
            blit_scaled(&mut self.pixels, w, h, logo, 64, 146, 96, 96);
        }
        draw_text(&mut self.pixels, w, h, "FROSTFALL V1.3.0", 184, 150, 3, ink);
        draw_text(
            &mut self.pixels,
            w,
            h,
            "PURE RUST + WGPU SEASONAL DESKTOP ENGINE",
            184,
            188,
            2,
            muted,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "DX12 ON WINDOWS  |  METAL ON MACOS  |  ZERO WEBVIEW",
            184,
            220,
            1,
            muted,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "ZERO TELEMETRY. NEVER READS WINDOW TITLES OR CONTENT.",
            184,
            246,
            1,
            red,
        );
        draw_text(
            &mut self.pixels,
            w,
            h,
            "MADE BY JOJIN JOHN  |  APACHE-2.0 LICENSE",
            184,
            276,
            1,
            ink,
        );
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).clamp(0.0, 255.0) as u8
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(px: &mut [u8], fw: i32, fh: i32, x: i32, y: i32, w: i32, h: i32, rgb: [u8; 3]) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(fw);
    let y1 = (y + h).min(fh);
    for yy in y0..y1 {
        for xx in x0..x1 {
            let i = ((yy * fw + xx) * 4) as usize;
            px[i] = rgb[0];
            px[i + 1] = rgb[1];
            px[i + 2] = rgb[2];
            px[i + 3] = 255;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn round_rect(
    px: &mut [u8],
    fw: i32,
    fh: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rad: i32,
    rgb: [u8; 3],
) {
    let r = rad.min(w / 2).min(h / 2);
    let r2 = r * r;
    for yy in y.max(0)..(y + h).min(fh) {
        let dy = if yy < y + r {
            (y + r) - yy
        } else if yy >= y + h - r {
            yy - (y + h - r - 1)
        } else {
            0
        };
        for xx in x.max(0)..(x + w).min(fw) {
            let dx = if xx < x + r {
                (x + r) - xx
            } else if xx >= x + w - r {
                xx - (x + w - r - 1)
            } else {
                0
            };
            if dx * dx + dy * dy <= r2 {
                let i = ((yy * fw + xx) * 4) as usize;
                px[i] = rgb[0];
                px[i + 1] = rgb[1];
                px[i + 2] = rgb[2];
                px[i + 3] = 255;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blend_circle(
    px: &mut [u8],
    fw: i32,
    fh: i32,
    cx: i32,
    cy: i32,
    rad: i32,
    rgb: [u8; 3],
    alpha: f32,
) {
    let r2 = rad * rad;
    for yy in (cy - rad).max(0)..=(cy + rad).min(fh - 1) {
        let dy = yy - cy;
        for xx in (cx - rad).max(0)..=(cx + rad).min(fw - 1) {
            let dx = xx - cx;
            if dx * dx + dy * dy <= r2 {
                let i = ((yy * fw + xx) * 4) as usize;
                px[i] = lerp_u8(px[i], rgb[0], alpha);
                px[i + 1] = lerp_u8(px[i + 1], rgb[1], alpha);
                px[i + 2] = lerp_u8(px[i + 2], rgb[2], alpha);
                px[i + 3] = 255;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_scaled(
    px: &mut [u8],
    fw: i32,
    fh: i32,
    img: &DecodedImg,
    dx: i32,
    dy: i32,
    dw: i32,
    dh: i32,
) {
    if dw <= 0 || dh <= 0 || img.w == 0 || img.h == 0 {
        return;
    }
    for y in 0..dh {
        let py = dy + y;
        if py < 0 || py >= fh {
            continue;
        }
        let sy = ((y as u32 * img.h) / dh as u32).min(img.h - 1);
        for x in 0..dw {
            let pxx = dx + x;
            if pxx < 0 || pxx >= fw {
                continue;
            }
            let sx = ((x as u32 * img.w) / dw as u32).min(img.w - 1);
            let si = ((sy * img.w + sx) * 4) as usize;
            let a = img.rgba[si + 3] as f32 / 255.0;
            if a <= 0.01 {
                continue;
            }
            let di = ((py * fw + pxx) * 4) as usize;
            px[di] = lerp_u8(px[di], img.rgba[si], a);
            px[di + 1] = lerp_u8(px[di + 1], img.rgba[si + 1], a);
            px[di + 2] = lerp_u8(px[di + 2], img.rgba[si + 2], a);
            px[di + 3] = 255;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    px: &mut [u8],
    fw: i32,
    fh: i32,
    text: &str,
    x: i32,
    y: i32,
    scale: i32,
    rgb: [u8; 3],
) {
    let mut pen_x = x;
    for ch in text.chars() {
        if let Some(rows) = debug_text::glyph(ch) {
            for (r, bits) in rows.iter().enumerate() {
                for c in 0..debug_text::GLYPH_W {
                    if bits & (1 << (debug_text::GLYPH_W - 1 - c)) != 0 {
                        fill_rect(
                            px,
                            fw,
                            fh,
                            pen_x + c as i32 * scale,
                            y + r as i32 * scale,
                            scale,
                            scale,
                            rgb,
                        );
                    }
                }
            }
        }
        pen_x += debug_text::ADVANCE as i32 * scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpapers_list_has_all_ten_painted_scenes() {
        assert_eq!(WALLPAPERS.len(), 10);
        for wp in WALLPAPERS {
            assert!(!wp.thumb.is_empty());
        }
    }

    #[test]
    fn embedded_thumbnails_decode_cleanly() {
        let cache = ImageCache::load();
        assert!(cache.logo.is_some());
        assert!(cache.cat.is_some());
        assert!(cache.penguin.is_some());
        assert!(cache.bunny.is_some());
        assert!(cache.scenes.iter().all(|s| s.is_some()));
    }
}
