//! How much the trees' shadows ask of the GPU, counted and not timed: how many casters a pixel asks for its shadow
//! (`fs_shadow_count` in `passes.wgsl`). The profile says it and a test bounds it, for a count is the same on a busy
//! machine and a time is not.

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const PIXEL_BYTES: u32 = 4;

/// The texture the casters asked are counted in.
pub struct ShadowCount {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl ShadowCount {
    pub fn new(device: &wgpu::Device, (width, height): (u32, u32)) -> ShadowCount {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadows counted"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        ShadowCount { texture, view }
    }

    /// How many casters a pixel asked, in the mean.
    pub fn a_pixel(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<f64, String> {
        let (width, height) = (self.texture.width(), self.texture.height());
        let row = (width * PIXEL_BYTES).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadows counted"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            self.texture.size(),
        );
        queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|why| format!("the shadows counted could not be read: {why}"))?;
        let mapped = read
            .slice(..)
            .get_mapped_range()
            .map_err(|why| format!("the shadows counted could not be read: {why}"))?;
        let sum: f64 = mapped
            .chunks(row as usize)
            .flat_map(|line| {
                bytemuck::cast_slice::<u8, f32>(&line[..(width * PIXEL_BYTES) as usize])
            })
            .map(|asked| f64::from(*asked))
            .sum();
        Ok(sum / (f64::from(width) * f64::from(height)))
    }
}
