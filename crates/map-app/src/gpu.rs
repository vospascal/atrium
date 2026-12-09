//! The device and the queue, asked for once.

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter: wgpu::Adapter,
}

impl Gpu {
    /// An adapter that can draw to `surface` if there is one, otherwise any.
    pub fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Gpu, String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: surface,
            ..wgpu::RequestAdapterOptions::default()
        }))
        .map_err(|why| format!("no graphics adapter: {why}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("atrium-map"),
            ..wgpu::DeviceDescriptor::default()
        }))
        .map_err(|why| format!("no graphics device: {why}"))?;
        Ok(Gpu {
            device,
            queue,
            adapter,
        })
    }
}
