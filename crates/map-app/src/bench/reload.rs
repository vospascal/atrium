//! Live reload of a shader: the files of the shader are read from the source folder, and when one
//! of them changes (its modification time or length, polled) the text is read again, checked
//! (`shaders::check`, which says the file and line of a mistake) and given to the renderer
//! (`Renderer::replace_shader`). **A text that is refused changes nothing**: the last good shader
//! stays in use and the reason is what comes back, for the window's title and the terminal.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use crate::look::{self, Look};
use crate::renderer::Renderer;
use crate::shaders::{self, Shader};

/// What a poll found.
#[derive(Debug, Clone, PartialEq)]
pub enum Reloaded {
    /// A new text is in use, and it took this long from the poll that saw the change.
    Used { milliseconds: f64 },
    /// The text does not build: the last good one is still in use. The message says where.
    Refused(String),
}

pub struct Watch {
    shader: &'static Shader,
    directory: PathBuf,
    /// The modification time and length of each of the shader's files as last seen.
    seen: Vec<Option<(SystemTime, u64)>>,
}

impl Watch {
    /// Watches the files of `shader` in `directory`, as they are now.
    pub fn new(shader: &'static Shader, directory: &Path) -> Watch {
        let mut watch = Watch {
            shader,
            directory: directory.to_path_buf(),
            seen: Vec::new(),
        };
        watch.seen = watch.stamps();
        watch
    }

    fn stamps(&self) -> Vec<Option<(SystemTime, u64)>> {
        [
            self.shader.shared.name,
            self.shader.clouds.name,
            self.shader.wet.name,
            self.shader.own.name,
        ]
        .iter()
        .map(|name| {
            let metadata = std::fs::metadata(self.directory.join(name)).ok()?;
            Some((metadata.modified().ok()?, metadata.len()))
        })
        .collect()
    }

    /// The shader's name, for what the window says about it.
    pub fn name(&self) -> &'static str {
        self.shader.name
    }

    /// Forgets what was seen, so that the next poll reads the files again whether or not they changed.
    pub fn forget(&mut self) {
        self.seen = Vec::new();
    }

    /// Whether a file changed since the last time this was asked (or since `new`).
    pub fn changed(&mut self) -> bool {
        let now = self.stamps();
        let changed = now != self.seen;
        self.seen = now;
        changed
    }

    /// The text of the shader as the files have it now, if it is valid WGSL.
    pub fn read(&self) -> Result<String, String> {
        let parts = self.shader.parts_in_directory(&self.directory)?;
        shaders::check(&parts)?;
        Ok(shaders::joined(&parts))
    }

    /// If a file changed: reads the shader and puts it in the renderer. `None` if nothing changed.
    pub fn poll(&mut self, renderer: &mut Renderer) -> Option<Reloaded> {
        if !self.changed() {
            return None;
        }
        let started = Instant::now();
        let outcome = self
            .read()
            .and_then(|text| renderer.replace_shader(self.shader.id, &text));
        Some(match outcome {
            Ok(()) => Reloaded::Used {
                milliseconds: started.elapsed().as_secs_f64() * 1000.0,
            },
            Err(why) => Reloaded::Refused(why),
        })
    }
}

/// Live reload of a look: the file (`water.look`, `frame.look`) in the source folder is polled like the shader's, and
/// when it changes it is read and checked (`Sheet::parse`, which names the line of a mistake). **A text that is
/// refused changes nothing**: the last good look stays in use and the reason is what comes back.
pub struct LookWatch {
    sheet: &'static look::Sheet,
    path: PathBuf,
    seen: Option<(SystemTime, u64)>,
}

impl LookWatch {
    /// Watches the file of `sheet` (`water.look`, `frame.look`) in `directory`, as it is now.
    pub fn new(directory: &Path, sheet: &'static look::Sheet) -> LookWatch {
        let mut watch = LookWatch {
            sheet,
            path: directory.join(sheet.file_name),
            seen: None,
        };
        watch.seen = watch.stamp();
        watch
    }

    fn stamp(&self) -> Option<(SystemTime, u64)> {
        let metadata = std::fs::metadata(&self.path).ok()?;
        Some((metadata.modified().ok()?, metadata.len()))
    }

    /// Forgets what was seen, so that the next poll reads the file again whether or not it changed.
    pub fn forget(&mut self) {
        self.seen = None;
    }

    /// The look as the file has it now, or the reason it is refused (with its line).
    pub fn read(&self) -> Result<Look, String> {
        let text = std::fs::read_to_string(&self.path)
            .map_err(|why| format!("{} does not read: {why}", self.path.display()))?;
        self.sheet.parse(&text)
    }

    /// If the file changed: the look in it, or why not. `None` if nothing changed.
    pub fn poll(&mut self) -> Option<Result<Arc<Look>, String>> {
        let now = self.stamp();
        if now == self.seen {
            return None;
        }
        self.seen = now;
        Some(self.read().map(Arc::new))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::approved;
    use crate::bench::scenario;
    use crate::shaders::ShaderId;

    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("atrium-bench-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    /// A copy of the shader's source files, which a test may break.
    fn copy_of_the_files(name: &str) -> PathBuf {
        let directory = scratch(name);
        let shader = ShaderId::Water.shader();
        for file in [&shader.shared, &shader.clouds, &shader.wet, &shader.own] {
            std::fs::write(directory.join(file.name), file.compiled_in).unwrap();
        }
        directory
    }

    fn rewrite(path: &Path, change: impl Fn(String) -> String) {
        let text = std::fs::read_to_string(path).unwrap();
        std::fs::write(path, change(text)).unwrap();
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_file_that_changes_is_seen_once_and_a_file_that_does_not_is_not_seen() {
        let directory = copy_of_the_files("changed");
        let mut watch = Watch::new(ShaderId::Water.shader(), &directory);
        assert!(!watch.changed());
        rewrite(&directory.join("water.wgsl"), |text| {
            text + "\n// touched\n"
        });
        assert!(watch.changed());
        assert!(!watch.changed(), "once");
        std::fs::remove_file(directory.join("water.wgsl")).unwrap();
        assert!(watch.changed(), "a file that goes is a change");
        assert!(watch
            .read()
            .unwrap_err()
            .contains("water.wgsl does not read"));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_text_that_is_not_wgsl_is_refused_with_its_file_and_line_before_the_gpu_sees_it() {
        let directory = copy_of_the_files("refused");
        let watch = Watch::new(ShaderId::Water.shader(), &directory);
        rewrite(&directory.join("water.wgsl"), |text| {
            text.replace("fn marks(", "fn marks_((((")
        });
        let error = watch.read().unwrap_err();
        assert!(error.starts_with("water.wgsl:"), "{error}");
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// The tests that draw with a GPU: `cargo test -p atrium-map -- --ignored gpu::` runs only these.
    mod gpu {
        use super::*;

        /// The whole path of a live reload with a GPU: draw, change a copy of the shader's file, poll,
        /// draw again and see the change; then break the file, poll, and see that the picture is the
        /// last good one and the error is the file and line.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn a_changed_file_changes_the_picture_and_a_broken_one_keeps_the_last_good_shader() {
            let Some(mut show) = crate::bench::headless_or_loud_skip(approved::SIZE) else {
                return;
            };
            let scenario = scenario::load_all(&crate::bench::scenarios_directory())
                .unwrap()
                .into_iter()
                .find(|scenario| scenario.name.starts_with("sea-faked"))
                .expect("a faked sea scenario");
            show.load(&scenario).unwrap();
            let before = show.picture(0.0, scenario.wind).unwrap();

            let directory = copy_of_the_files("live");
            let mut watch = Watch::new(ShaderId::Water.shader(), &directory);
            assert!(
                watch.poll(&mut show.renderer).is_none(),
                "nothing changed yet"
            );

            // 1. a change that is valid: the deep water goes dark
            rewrite(&directory.join("water.wgsl"), |text| {
                assert!(text.contains("look_deep_darken() * smoothstep"));
                text.replace("look_deep_darken() * smoothstep", "0.9 * smoothstep")
            });
            let started = Instant::now();
            let outcome = watch.poll(&mut show.renderer).expect("it changed");
            assert!(matches!(outcome, Reloaded::Used { .. }), "{outcome:?}");
            let darker = show.picture(0.0, scenario.wind).unwrap();
            println!(
                "from the file saved to a new frame: {:.0} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
            let change = approved::compare(&before, &darker).unwrap();
            assert!(change.share > 0.2, "the picture changed: {change:?}");

            // 2. a change that is not WGSL: refused, and the picture is the last good one
            rewrite(&directory.join("water.wgsl"), |text| {
                text.replace("fn marks(", "fn marks_((((")
            });
            let outcome = watch.poll(&mut show.renderer).expect("it changed");
            let Reloaded::Refused(why) = outcome else {
                panic!("a broken file is refused")
            };
            assert!(why.starts_with("water.wgsl:"), "{why}");
            let still = show.picture(0.0, scenario.wind).unwrap();
            assert_eq!(still, darker, "the last good shader is still in use");

            // 3. and a fixed file is used again
            rewrite(&directory.join("water.wgsl"), |text| {
                text.replace("fn marks_((((", "fn marks(")
                    .replace("0.9 * smoothstep", "look_deep_darken() * smoothstep")
            });
            let outcome = watch.poll(&mut show.renderer).expect("it changed");
            assert!(matches!(outcome, Reloaded::Used { .. }), "{outcome:?}");
            assert_eq!(show.picture(0.0, scenario.wind).unwrap(), before);
            std::fs::remove_dir_all(directory).unwrap();
        }

        /// The same for the look file: saving a changed `water.look` changes the next picture with no new
        /// pipeline, a refused file (out of range, with its line) changes nothing, and the next good one is used.
        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
        fn a_changed_look_file_changes_the_picture_and_a_refused_one_keeps_the_last_good_look() {
            let Some(mut show) = crate::bench::headless_or_loud_skip(approved::SIZE) else {
                return;
            };
            let scenario = scenario::load_all(&crate::bench::scenarios_directory())
                .unwrap()
                .into_iter()
                .find(|scenario| scenario.name.starts_with("sea-faked"))
                .expect("a faked sea scenario");
            show.load(&scenario).unwrap();
            let before = show.picture(0.0, scenario.wind).unwrap();

            let directory = scratch("look-live");
            let file = directory.join(look::WATER.file_name);
            std::fs::write(&file, look::WATER.compiled_in).unwrap();
            let mut watch = LookWatch::new(&directory, &look::WATER);
            assert!(watch.poll().is_none(), "nothing changed yet");

            // 1. a valid change: the deep water goes dark and the foam goes red
            rewrite(&file, |text| {
                text.replace("deep_darken = 0.1", "deep_darken = 0.5")
                    .replace("foam_colour = 0.93 0.94 0.90", "foam_colour = 1.0 0.1 0.1")
            });
            let Some(Ok(changed)) = watch.poll() else {
                panic!("a valid file is used");
            };
            show.set_look(changed.clone());
            let after = show.picture(0.0, scenario.wind).unwrap();
            let change = approved::compare(&before, &after).unwrap();
            assert!(change.share > 0.2, "the picture changed: {change:?}");
            assert!(watch.poll().is_none(), "once");

            // 2. a value out of range: refused with its line, and the picture is the last good one
            rewrite(&file, |text| {
                text.replace("deep_darken = 0.5", "deep_darken = 7")
            });
            let Some(Err(why)) = watch.poll() else {
                panic!("a value out of range is refused");
            };
            assert!(
                why.contains("water.look line") && why.contains("`deep_darken` is 7"),
                "{why}"
            );
            let still = show.picture(0.0, scenario.wind).unwrap();
            assert_eq!(
                approved::compare(&after, &still).unwrap().share,
                0.0,
                "the last good look stays"
            );

            // 3. the file made right again is used
            rewrite(&file, |text| {
                text.replace("deep_darken = 7", "deep_darken = 0.1")
            });
            let Some(Ok(again)) = watch.poll() else {
                panic!("a good file is used again");
            };
            show.set_look(again);
            assert_ne!(
                approved::compare(&before, &show.picture(0.0, scenario.wind).unwrap())
                    .unwrap()
                    .share,
                0.0
            );
            std::fs::remove_dir_all(directory).unwrap();
        }
    }
}
