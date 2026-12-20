//! Shared GPU objects: instance, adapter, device and queue.

/// Only the backends the project supports are enabled at runtime.
pub fn backends() -> wgpu::Backends {
    #[cfg(target_os = "windows")]
    {
        wgpu::Backends::DX12
    }
    #[cfg(target_os = "macos")]
    {
        wgpu::Backends::METAL
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        wgpu::Backends::PRIMARY
    }
}

pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn new() -> anyhow::Result<Self> {
        #[cfg(target_os = "windows")]
        let backend_options = {
            // The only DX12 presentation path that supports per-pixel alpha:
            // a composition swapchain attached to a DirectComposition visual.
            let mut options = wgpu::BackendOptions::default();
            options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
            options
        };
        #[cfg(not(target_os = "windows"))]
        let backend_options = wgpu::BackendOptions::default();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: backends(),
            backend_options,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))?;

        let info = adapter.get_info();
        tracing::info!(
            name = %info.name,
            backend = ?info.backend,
            device_type = ?info.device_type,
            "wgpu adapter selected"
        );

        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("frostfall.device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                ..Default::default()
            }))?;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }
}
