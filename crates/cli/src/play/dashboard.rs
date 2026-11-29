//! `--ui`: the terminal dashboard, fed from the session's telemetry.

use atrium_session::{Engine, Telemetry};

/// The dashboard of a playing session. It is made when the first telemetry
/// arrives, which says the render mode the session started in.
pub(super) struct Dashboard {
    shown: Option<atrium_tui::Dashboard>,
    scene_path: String,
}

impl Dashboard {
    pub(super) fn new(scene_path: &str) -> Self {
        Self {
            shown: None,
            scene_path: scene_path.to_owned(),
        }
    }

    /// Draw one frame of `telemetry`, the first one making the dashboard.
    pub(super) fn show(&mut self, engine: &Engine, telemetry: &Telemetry) {
        let render_mode = format!("{:?}", telemetry.output.render_mode);
        let dashboard = self.shown.get_or_insert_with(|| {
            let device = engine.output_device();
            atrium_tui::Dashboard::new(atrium_tui::DeviceInfo {
                device_name: device.name,
                sample_rate: device.sample_rate,
                channels: device.channels as u16,
                render_mode: render_mode.clone(),
                scene_path: self.scene_path.clone(),
                source_names: engine
                    .scene()
                    .sources
                    .into_iter()
                    .map(|source| source.name)
                    .collect(),
                pipeline_post: device.stages,
                channel_labels: device.channel_labels,
            })
        });
        let sources: Vec<atrium_tui::SourceStatus> = telemetry
            .sources
            .iter()
            .map(|source| atrium_tui::SourceStatus {
                is_muted: source.muted,
                render_mode: render_mode.clone(),
            })
            .collect();
        let channels: Vec<atrium_tui::ChannelStatus> = telemetry
            .peaks_db
            .iter()
            .map(|peak_db| atrium_tui::ChannelStatus { peak_db: *peak_db })
            .collect();
        dashboard.update(
            &sources,
            &channels,
            &atrium_tui::ExperimentStatus::default(),
        );
    }
}
