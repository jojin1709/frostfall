//! Proper tabbed Wallpaper Engine-style desktop dashboard.
//!
//! Rendered into an RGBA8 texture uploaded to `wgpu` (zero extra dependencies,
//! keeps `app.exe` under 3 MB, crisp rounded cards, real gradients, hover
//! highlights, and instant responsiveness). Spawned on demand and fully
//! destroyed on close (AGENTS.md hard rule 7).

use std::path::PathBuf;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use render::wgpu;
use render::Gpu;
use sim::{Intensity, Weather};
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use crate::app::TrayAction;
use crate::debug_text;
use crate::settings::Settings;
use crate::toy::ToyKind;

pub const PANEL_W: u32 = 760;
pub const PANEL_H: u32 = 520;
const SIDEBAR_W: i32 = 176;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Effects,
    Wallpapers,
    PetsAndToys,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallpaperPreset {
    pub name: &'static str,
    pub top: [u8; 3],
    pub bottom: [u8; 3],
    pub accent: [u8; 3],
}

pub const WALLPAPERS: [WallpaperPreset; 6] = [
    WallpaperPreset {
        name: "WINTER NIGHT",
        top: [14, 24, 58],
        bottom: [46, 68, 128],
        accent: [220, 236, 255],
    },
    WallpaperPreset {
        name: "SAKURA DUSK",
        top: [54, 28, 62],
        bottom: [198, 118, 148],
        accent: [255, 224, 235],
    },
    WallpaperPreset {
        name: "AUTUMN GLOW",
        top: [62, 24, 18],
        bottom: [196, 102, 42],
        accent: [255, 214, 138],
    },
    WallpaperPreset {
        name: "STARRY SKY",
        top: [8, 12, 28],
        bottom: [24, 38, 78],
        accent: [255, 242, 184],
    },
    WallpaperPreset {
        name: "RAINY SLATE",
        top: [22, 32, 46],
        bottom: [62, 84, 108],
        accent: [164, 204, 244],
    },
    WallpaperPreset {
        name: "FOREST DAWN",
        top: [16, 42, 34],
        bottom: [52, 108, 78],
        accent: [216, 248, 202],
    },
];

/// Generate a crisp 1920x1080 gradient + subtle bokeh stars PNG for a preset.
pub fn generate_wallpaper_png(index: usize) -> anyhow::Result<PathBuf> {
    let preset = WALLPAPERS
        .get(index)
        .ok_or_else(|| anyhow::anyhow!("unknown wallpaper preset {index}"))?;
    let dir = platform::config_dir().join("wallpapers");
    std::fs::create_dir_all(&dir)?;
    let slug = preset.name.to_lowercase().replace(' ', "-");
    let path = dir.join(format!("{slug}.png"));

    let (w, h) = (1920u32, 1080u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let t = y as f32 / (h - 1) as f32;
        let r = lerp_u8(preset.top[0], preset.bottom[0], t);
        let g = lerp_u8(preset.top[1], preset.bottom[1], t);
        let b = lerp_u8(preset.top[2], preset.bottom[2], t);
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = 255;
        }
    }
    // Soft deterministic sky dots/stars.
    let mut rng = sim::Rng::new(0xFA57_0001 ^ index as u32);
    for _ in 0..160 {
        let sx = rng.range(16.0, (w - 16) as f32) as i32;
        let sy = rng.range(16.0, (h * 2 / 3) as f32) as i32;
        let rad = rng.range(1.5, 4.0) as i32;
        let alpha = rng.range(0.18, 0.72);
        blend_circle(
            &mut rgba,
            w as i32,
            h as i32,
            sx,
            sy,
            rad,
            preset.accent,
            alpha,
        );
    }

    let file = std::fs::File::create(&path)?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&rgba)?;
    Ok(path)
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
    hits: Vec<HitRect>,
    tab: Tab,
    cursor: (f32, f32),
    dirty: bool,
    active_wallpaper: Option<usize>,
}

impl SettingsWindow {
    pub fn new(event_loop: &ActiveEventLoop, gpu: &Gpu) -> anyhow::Result<Self> {
        let attrs = Window::default_attributes()
            .with_title("Frostfall Studio")
            .with_inner_size(PhysicalSize::new(PANEL_W, PANEL_H))
            .with_resizable(false)
            .with_visible(true);
        let window = Arc::new(event_loop.create_window(attrs)?);
        let surface = gpu.instance.create_surface(window.clone())?;
        let mut config = surface
            .get_default_config(&gpu.adapter, PANEL_W, PANEL_H)
            .ok_or_else(|| anyhow::anyhow!("settings surface not supported"))?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);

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
            format: wgpu::TextureFormat::Rgba8Unorm,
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
            hits: Vec::new(),
            tab: Tab::Effects,
            cursor: (-1.0, -1.0),
            dirty: true,
            active_wallpaper: None,
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.window.request_redraw();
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
                self.dirty = true;
                self.window.request_redraw();
                (false, None)
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let (cx, cy) = (self.cursor.0 as i32, self.cursor.1 as i32);
                let hit = self
                    .hits
                    .iter()
                    .find(|h| cx >= h.x && cx < h.x + h.w && cy >= h.y && cy < h.y + h.h)
                    .map(|h| h.action.clone());
                match hit {
                    Some(HitAction::SwitchTab(t)) => {
                        self.tab = t;
                        self.dirty = true;
                        self.window.request_redraw();
                        (false, None)
                    }
                    Some(HitAction::App(action)) => {
                        if let TrayAction::ApplyWallpaper(idx) = action {
                            self.active_wallpaper = Some(idx);
                        }
                        self.dirty = true;
                        self.window.request_redraw();
                        (false, Some(action))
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
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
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
        let hovered =
            |x: i32, y: i32, rw: i32, rh: i32| cx >= x && cx < x + rw && cy >= y && cy < y + rh;

        // Palette: crisp deep midnight slate + festive crimson accent.
        let bg_main = [24, 28, 39];
        let bg_side = [16, 19, 28];
        let border = [46, 52, 70];
        let card = [34, 40, 56];
        let card_hov = [44, 52, 72];
        let crimson = [208, 48, 66];
        let crimson_hov = [228, 62, 82];
        let green = [48, 168, 96];
        let white = [242, 245, 252];
        let muted = [152, 162, 186];

        // Fill main background and sidebar.
        fill_rect(&mut self.pixels, w, h, 0, 0, w, h, bg_main);
        fill_rect(&mut self.pixels, w, h, 0, 0, SIDEBAR_W, h, bg_side);
        fill_rect(&mut self.pixels, w, h, SIDEBAR_W, 0, 1, h, border);
        // Festive top bar.
        fill_rect(&mut self.pixels, w, h, 0, 0, w, 4, crimson);

        // Brand title in sidebar.
        draw_text(&mut self.pixels, w, h, "FROSTFALL", 22, 24, 2, white);
        draw_text(&mut self.pixels, w, h, "STUDIO V1.2", 22, 46, 1, muted);

        // Sidebar tabs.
        let tabs = [
            (Tab::Effects, "EFFECTS"),
            (Tab::Wallpapers, "WALLPAPERS"),
            (Tab::PetsAndToys, "PETS + TOYS"),
            (Tab::About, "ABOUT"),
        ];
        for (i, (tab, label)) in tabs.iter().enumerate() {
            let (tx, ty, tw, th) = (14, 84 + i as i32 * 44, SIDEBAR_W - 28, 36);
            let active = self.tab == *tab;
            let color = if active {
                crimson
            } else if hovered(tx, ty, tw, th) {
                card_hov
            } else {
                bg_side
            };
            round_rect(&mut self.pixels, w, h, tx, ty, tw, th, 8, color);
            draw_text(
                &mut self.pixels,
                w,
                h,
                label,
                tx + 14,
                ty + 11,
                2,
                if active { white } else { muted },
            );
            self.hits.push(HitRect {
                x: tx,
                y: ty,
                w: tw,
                h: th,
                action: HitAction::SwitchTab(*tab),
            });
        }

        // Bottom sidebar actions: Pause + Quit.
        let (px, py, pw, ph) = (14, h - 98, SIDEBAR_W - 28, 36);
        let pcol = if paused {
            green
        } else if hovered(px, py, pw, ph) {
            card_hov
        } else {
            card
        };
        round_rect(&mut self.pixels, w, h, px, py, pw, ph, 8, pcol);
        draw_text(
            &mut self.pixels,
            w,
            h,
            if paused { "RESUME" } else { "PAUSE 1H" },
            px + 18,
            py + 11,
            2,
            white,
        );
        self.hits.push(HitRect {
            x: px,
            y: py,
            w: pw,
            h: ph,
            action: HitAction::App(TrayAction::TogglePause),
        });

        let (qx, qy) = (14, h - 52);
        let qcol = if hovered(qx, qy, pw, ph) {
            crimson_hov
        } else {
            card
        };
        round_rect(&mut self.pixels, w, h, qx, qy, pw, ph, 8, qcol);
        draw_text(&mut self.pixels, w, h, "QUIT", qx + 48, qy + 11, 2, white);
        self.hits.push(HitRect {
            x: qx,
            y: qy,
            w: pw,
            h: ph,
            action: HitAction::App(TrayAction::Quit),
        });

        let mx = SIDEBAR_W + 28;
        let mw = w - mx - 28;

        match self.tab {
            Tab::Effects => {
                draw_text(&mut self.pixels, w, h, "WEATHER EFFECTS", mx, 28, 2, white);
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "MIX MULTIPLE EFFECTS OVER YOUR DESKTOP",
                    mx,
                    50,
                    1,
                    muted,
                );
                let items = [
                    (Weather::Snow, "SNOW", [180, 214, 255]),
                    (Weather::Sakura, "SAKURA", [248, 178, 202]),
                    (Weather::Rain, "RAIN", [132, 182, 248]),
                    (Weather::Leaves, "AUTUMN LEAVES", [236, 134, 62]),
                    (Weather::Starfall, "STARFALL", [255, 224, 128]),
                    (Weather::Fireflies, "FIREFLIES", [204, 242, 118]),
                ];
                let cw = (mw - 16) / 2;
                let ch = 64;
                for (i, (weather, label, swatch)) in items.iter().enumerate() {
                    let col = (i % 2) as i32;
                    let row = (i / 2) as i32;
                    let x = mx + col * (cw + 16);
                    let y = 78 + row * (ch + 14);
                    let on = settings.effects.enabled(*weather);
                    let bg = if on {
                        [52, 62, 86]
                    } else if hovered(x, y, cw, ch) {
                        card_hov
                    } else {
                        card
                    };
                    round_rect(&mut self.pixels, w, h, x, y, cw, ch, 12, bg);
                    if on {
                        round_rect(&mut self.pixels, w, h, x, y, 6, ch, 4, *swatch);
                    }
                    blend_circle(&mut self.pixels, w, h, x + 28, y + ch / 2, 10, *swatch, 1.0);
                    draw_text(&mut self.pixels, w, h, label, x + 50, y + 18, 2, white);
                    draw_text(
                        &mut self.pixels,
                        w,
                        h,
                        if on { "ACTIVE" } else { "OFF" },
                        x + 50,
                        y + 40,
                        1,
                        if on { green } else { muted },
                    );
                    self.hits.push(HitRect {
                        x,
                        y,
                        w: cw,
                        h: ch,
                        action: HitAction::App(TrayAction::ToggleEffect(*weather)),
                    });
                }

                // Lightning toggle.
                let ly = 314;
                let l_on = settings.lightning;
                round_rect(
                    &mut self.pixels,
                    w,
                    h,
                    mx,
                    ly,
                    mw,
                    44,
                    10,
                    if l_on {
                        [62, 72, 98]
                    } else if hovered(mx, ly, mw, 44) {
                        card_hov
                    } else {
                        card
                    },
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "RAIN LIGHTNING",
                    mx + 18,
                    ly + 15,
                    2,
                    white,
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    if l_on { "SUBTLE ON" } else { "OFF" },
                    mx + mw - 88,
                    ly + 17,
                    1,
                    if l_on { green } else { muted },
                );
                self.hits.push(HitRect {
                    x: mx,
                    y: ly,
                    w: mw,
                    h: 44,
                    action: HitAction::App(TrayAction::ToggleLightning),
                });

                // Intensity & FPS row.
                draw_text(&mut self.pixels, w, h, "INTENSITY", mx, 380, 1, muted);
                let intensity: Intensity = settings.intensity.into();
                let bw = (mw - 20) / 3;
                for (i, (val, lbl)) in [
                    (Intensity::Low, "LOW"),
                    (Intensity::Medium, "MEDIUM"),
                    (Intensity::High, "HIGH"),
                ]
                .iter()
                .enumerate()
                {
                    let x = mx + i as i32 * (bw + 10);
                    let act = intensity == *val;
                    round_rect(
                        &mut self.pixels,
                        w,
                        h,
                        x,
                        398,
                        bw,
                        36,
                        8,
                        if act {
                            crimson
                        } else if hovered(x, 398, bw, 36) {
                            card_hov
                        } else {
                            card
                        },
                    );
                    draw_text(&mut self.pixels, w, h, lbl, x + 22, 409, 2, white);
                    self.hits.push(HitRect {
                        x,
                        y: 398,
                        w: bw,
                        h: 36,
                        action: HitAction::App(TrayAction::SetIntensity(*val)),
                    });
                }

                draw_text(&mut self.pixels, w, h, "FRAME RATE", mx, 448, 1, muted);
                let fw = (mw - 12) / 2;
                for (i, (fps, lbl)) in [(30u32, "30 FPS"), (60u32, "60 FPS")].iter().enumerate() {
                    let x = mx + i as i32 * (fw + 12);
                    let act = settings.fps_cap == *fps;
                    round_rect(
                        &mut self.pixels,
                        w,
                        h,
                        x,
                        466,
                        fw,
                        36,
                        8,
                        if act {
                            crimson
                        } else if hovered(x, 466, fw, 36) {
                            card_hov
                        } else {
                            card
                        },
                    );
                    draw_text(&mut self.pixels, w, h, lbl, x + 24, 477, 2, white);
                    self.hits.push(HitRect {
                        x,
                        y: 466,
                        w: fw,
                        h: 36,
                        action: HitAction::App(TrayAction::SetFpsCap(*fps)),
                    });
                }
            }
            Tab::Wallpapers => {
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "SEASONAL WALLPAPERS",
                    mx,
                    28,
                    2,
                    white,
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "CLICK ANY PRESET TO APPLY TO YOUR DESKTOP",
                    mx,
                    50,
                    1,
                    muted,
                );
                let cw = (mw - 18) / 2;
                let ch = 122;
                for (i, wp) in WALLPAPERS.iter().enumerate() {
                    let col = (i % 2) as i32;
                    let row = (i / 2) as i32;
                    let x = mx + col * (cw + 18);
                    let y = 78 + row * (ch + 16);
                    let selected = self.active_wallpaper == Some(i);
                    round_rect(
                        &mut self.pixels,
                        w,
                        h,
                        x,
                        y,
                        cw,
                        ch,
                        12,
                        if selected { crimson } else { card },
                    );
                    fill_gradient_rect(
                        &mut self.pixels,
                        w,
                        h,
                        x + 6,
                        y + 6,
                        cw - 12,
                        78,
                        wp.top,
                        wp.bottom,
                    );
                    blend_circle(
                        &mut self.pixels,
                        w,
                        h,
                        x + cw - 36,
                        y + 32,
                        10,
                        wp.accent,
                        0.9,
                    );
                    blend_circle(&mut self.pixels, w, h, x + 46, y + 28, 3, wp.accent, 0.8);
                    blend_circle(&mut self.pixels, w, h, x + 88, y + 46, 2, wp.accent, 0.7);
                    draw_text(&mut self.pixels, w, h, wp.name, x + 12, y + 95, 2, white);
                    self.hits.push(HitRect {
                        x,
                        y,
                        w: cw,
                        h: ch,
                        action: HitAction::App(TrayAction::ApplyWallpaper(i)),
                    });
                }
            }
            Tab::PetsAndToys => {
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "DESKTOP PETS + TOYS",
                    mx,
                    28,
                    2,
                    white,
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "PETS WALK, HOP + TURN. DRAG OR RIGHT-CLICK TO REMOVE.",
                    mx,
                    50,
                    1,
                    muted,
                );
                let items = [
                    (ToyKind::Cat, "CAT PET", "WALKS + WAGS", [236, 134, 62]),
                    (ToyKind::Penguin, "PENGUIN PET", "WADDLES", [112, 178, 248]),
                    (ToyKind::Bunny, "BUNNY PET", "HOPS AROUND", [248, 178, 202]),
                    (
                        ToyKind::Snowman,
                        "SNOWMAN",
                        "RIDES WINDOWS",
                        [238, 244, 255],
                    ),
                    (ToyKind::Tree, "XMAS TREE", "MAX 3 GROWS", [62, 184, 106]),
                    (ToyKind::Slingshot, "SLINGSHOT", "CANDY CANE", [228, 72, 86]),
                ];
                let cw = (mw - 16) / 2;
                let ch = 82;
                for (i, (kind, title, sub, swatch)) in items.iter().enumerate() {
                    let col = (i % 2) as i32;
                    let row = (i / 2) as i32;
                    let x = mx + col * (cw + 16);
                    let y = 78 + row * (ch + 14);
                    let bg = if hovered(x, y, cw, ch) {
                        card_hov
                    } else {
                        card
                    };
                    round_rect(&mut self.pixels, w, h, x, y, cw, ch, 12, bg);
                    blend_circle(&mut self.pixels, w, h, x + 32, y + ch / 2, 16, *swatch, 1.0);
                    draw_text(&mut self.pixels, w, h, title, x + 60, y + 24, 2, white);
                    draw_text(&mut self.pixels, w, h, sub, x + 60, y + 48, 1, muted);
                    self.hits.push(HitRect {
                        x,
                        y,
                        w: cw,
                        h: ch,
                        action: HitAction::App(TrayAction::SpawnToy(*kind)),
                    });
                }

                // Clear all button.
                let cy_btn = 382;
                round_rect(
                    &mut self.pixels,
                    w,
                    h,
                    mx,
                    cy_btn,
                    mw,
                    44,
                    10,
                    if hovered(mx, cy_btn, mw, 44) {
                        crimson_hov
                    } else {
                        card
                    },
                );
                let label = format!("CLEAR ALL ({toy_count} ACTIVE)");
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    &label,
                    mx + 18,
                    cy_btn + 15,
                    2,
                    white,
                );
                self.hits.push(HitRect {
                    x: mx,
                    y: cy_btn,
                    w: mw,
                    h: 44,
                    action: HitAction::App(TrayAction::ClearToys),
                });
            }
            Tab::About => {
                draw_text(&mut self.pixels, w, h, "ABOUT FROSTFALL", mx, 28, 2, white);
                round_rect(&mut self.pixels, w, h, mx, 74, mw, 160, 14, card);
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "VERSION 1.2.0",
                    mx + 24,
                    100,
                    2,
                    white,
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "PURE RUST + WGPU DESKTOP ENGINE",
                    mx + 24,
                    132,
                    1,
                    muted,
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "DX12 ON WINDOWS | METAL ON MACOS",
                    mx + 24,
                    154,
                    1,
                    muted,
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "ZERO TELEMETRY. ZERO WINDOW TITLES.",
                    mx + 24,
                    176,
                    1,
                    green,
                );
                draw_text(
                    &mut self.pixels,
                    w,
                    h,
                    "MADE BY JOJIN JOHN",
                    mx + 24,
                    204,
                    1,
                    white,
                );
            }
        }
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
fn fill_gradient_rect(
    px: &mut [u8],
    fw: i32,
    fh: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    top: [u8; 3],
    bottom: [u8; 3],
) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(fw);
    let y1 = (y + h).min(fh);
    let denom = (h - 1).max(1) as f32;
    for yy in y0..y1 {
        let t = (yy - y) as f32 / denom;
        let r = lerp_u8(top[0], bottom[0], t);
        let g = lerp_u8(top[1], bottom[1], t);
        let b = lerp_u8(top[2], bottom[2], t);
        for xx in x0..x1 {
            let i = ((yy * fw + xx) * 4) as usize;
            px[i] = r;
            px[i + 1] = g;
            px[i + 2] = b;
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
    fn wallpapers_list_is_populated() {
        assert_eq!(WALLPAPERS.len(), 6);
    }

    #[test]
    fn round_rect_stays_in_bounds() {
        let mut buf = vec![0u8; 64 * 64 * 4];
        round_rect(&mut buf, 64, 64, 4, 4, 24, 16, 6, [255, 0, 0]);
        assert_eq!(buf[((10 * 64 + 10) * 4) as usize], 255);
    }
}
