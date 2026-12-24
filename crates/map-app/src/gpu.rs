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
            // for the pass timer (`pass_timer.rs`), where the adapter has it: a frame that is not timed writes none
            required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
            // the frame's tufts are one buffer (`tufts_gpu.rs`), and a wide view has more of them than the 128 MB
            // every device has
            required_limits: wgpu::Limits {
                max_storage_buffer_binding_size: adapter.limits().max_storage_buffer_binding_size,
                max_buffer_size: adapter.limits().max_buffer_size,
                ..wgpu::Limits::default()
            },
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

/// Whether this machine has a GPU adapter, for the tests that draw. With none they fail loudly, because a
/// picture that could not be drawn has checked nothing: `ATRIUM_BENCH_NO_GPU=skip` skips them knowingly, and
/// they then say so on standard error. Those tests are `#[ignore]`d, so the everyday `cargo test` does not run
/// them (see the README, "Tests").
#[cfg(test)]
pub fn adapter_or_loud_skip() -> bool {
    match Gpu::new(&wgpu::Instance::default(), None) {
        Ok(_) => true,
        Err(why) => {
            if std::env::var("ATRIUM_BENCH_NO_GPU").is_ok_and(|value| value == "skip") {
                eprintln!(
                    "\n!!!! NO GPU: the pictures were NOT drawn and NOT checked ({why}) !!!!\n"
                );
                false
            } else {
                panic!(
                    "no GPU adapter, so a picture cannot be drawn ({why}). Set ATRIUM_BENCH_NO_GPU=skip to skip knowingly."
                );
            }
        }
    }
}
