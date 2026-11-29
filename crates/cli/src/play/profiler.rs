//! `--profile`: the subscriber that records the engine's render spans.

use tracing_subscriber::prelude::*;

/// What must be held for as long as the spans are recorded: the flame
/// layer writes its file when this is dropped.
pub(super) type Guard = Option<tracing_flame::FlushGuard<std::io::BufWriter<std::fs::File>>>;

/// Start recording as `mode` says (`fmt`, `perfetto` or `flame`).
pub(super) fn start(mode: &str) -> Result<Guard, String> {
    match mode {
        "fmt" => {
            tracing_subscriber::registry()
                .with(tracing_subscriber::fmt::layer())
                .init();
            println!("Profiler: fmt (terminal span timing)");
            Ok(None)
        }
        "perfetto" => {
            let file = std::fs::File::create("trace.pftrace")
                .map_err(|error| format!("trace.pftrace: {error}"))?;
            tracing_subscriber::registry()
                .with(tracing_perfetto::PerfettoLayer::new(std::sync::Mutex::new(
                    file,
                )))
                .init();
            println!("Profiler: perfetto -> trace.pftrace");
            Ok(None)
        }
        "flame" => {
            let (layer, guard) = tracing_flame::FlameLayer::with_file("tracing.folded")
                .map_err(|error| format!("tracing.folded: {error}"))?;
            tracing_subscriber::registry().with(layer).init();
            println!("Profiler: flame -> tracing.folded");
            Ok(Some(guard))
        }
        other => Err(format!(
            "unknown --profile mode `{other}`: use fmt, perfetto or flame"
        )),
    }
}
