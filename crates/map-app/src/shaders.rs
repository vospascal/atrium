//! The list of the app's shaders, and how each is put together from its files.
//!
//! A shader is WGSL text: the water's, the plants' and the trees' (the passes over the frame have
//! their own, `passes.wgsl`). Each is one file of WGSL (named in `LIST`), written over
//! the map's shared one (`shader.wgsl`: the vertices, the frame's uniform, the helpers), with the
//! constants that the Rust side owns written between them from Rust (`water_shader::constants`),
//! so that a number the tests of `waves.rs` check is the number in the shader.
//!
//! **The window has the files compiled in; the shader bench reads them from disk** and rebuilds
//! when they change (`bench/reload.rs`). Both get their text from `assemble` below, given only a
//! reader of files to tell them apart, so the text, the constants and the order they are in cannot
//! drift between the two.

use crate::props;
use crate::rain;
use std::path::Path;

use crate::{plants_shader, trees_shader, water_shader};

/// The shaders there are, by name for a renderer to tell which pipeline a text is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderId {
    Water,
    Plants,
    Trees,
    Rain,
    Animals,
    Props,
}

/// A WGSL file: its name, and its text as the program was built with it.
pub struct File {
    pub name: &'static str,
    pub compiled_in: &'static str,
}

/// How a shader is made of files: the map's shared file, the constants written from Rust, then
/// the shader's own files.
pub struct Shader {
    pub id: ShaderId,
    pub name: &'static str,
    pub shared: File,
    /// The clouds' WGSL, in every shader.
    pub clouds: File,
    /// What rain does to surfaces, in every shader.
    pub wet: File,
    pub constants: fn() -> String,
    pub own: &'static [File],
}

/// The map's shared WGSL, the base of every shader.
const SHARED: File = File {
    name: "shader.wgsl",
    compiled_in: include_str!("shader.wgsl"),
};

/// The gusts and a tree's sway, which the pass that casts the trees' shadows is built with too.
pub const WIND: File = File {
    name: "wind.wgsl",
    compiled_in: include_str!("wind.wgsl"),
};

/// What the weather makes of the air near the ground, which the passes over the frame are given too.
pub const AIR: File = File {
    name: "air.wgsl",
    compiled_in: include_str!("air.wgsl"),
};

/// The clouds every surface is shaded by.
pub const CLOUDS: File = File {
    name: "cloud.wgsl",
    compiled_in: include_str!("cloud.wgsl"),
};

/// Where it rains on a showery day, and how wet a colour is, which the passes over the frame are given too.
pub const SHOWER: File = File {
    name: "shower.wgsl",
    compiled_in: include_str!("shower.wgsl"),
};

/// What rain does to the land and the water.
const WET: File = File {
    name: "wet.wgsl",
    compiled_in: include_str!("wet.wgsl"),
};

/// Every shader of the app. **A new shader is one WGSL file, one entry here, a variant of
/// `ShaderId` and the pipeline that uses it in the renderer** (README, "Shaders and the bench").
pub const LIST: &[Shader] = &[
    Shader {
        id: ShaderId::Water,
        name: "water",
        shared: SHARED,
        clouds: CLOUDS,
        wet: WET,
        constants: water_shader::constants,
        own: &[
            File {
                name: "storm.wgsl",
                compiled_in: include_str!("storm.wgsl"),
            },
            File {
                name: "puddles.wgsl",
                compiled_in: include_str!("puddles.wgsl"),
            },
            File {
                name: "water.wgsl",
                compiled_in: include_str!("water.wgsl"),
            },
        ],
    },
    Shader {
        id: ShaderId::Plants,
        name: "plants",
        shared: SHARED,
        clouds: CLOUDS,
        wet: WET,
        constants: plants_shader::constants,
        own: &[File {
            name: "plants.wgsl",
            compiled_in: include_str!("plants.wgsl"),
        }],
    },
    Shader {
        id: ShaderId::Trees,
        name: "trees",
        shared: SHARED,
        clouds: CLOUDS,
        wet: WET,
        constants: trees_shader::constants,
        own: &[File {
            name: "trees.wgsl",
            compiled_in: include_str!("trees.wgsl"),
        }],
    },
    Shader {
        id: ShaderId::Rain,
        name: "rain",
        shared: SHARED,
        clouds: CLOUDS,
        wet: WET,
        constants: rain::constants,
        own: &[
            crate::passes::FALLING,
            File {
                name: "rain.wgsl",
                compiled_in: include_str!("rain.wgsl"),
            },
        ],
    },
    Shader {
        id: ShaderId::Animals,
        name: "animals",
        shared: SHARED,
        clouds: CLOUDS,
        wet: WET,
        // the shared file asks for numbers of the ground and of what grows, which the trees' shader has
        constants: crate::trees_shader::constants,
        own: &[File {
            name: "animals.wgsl",
            compiled_in: include_str!("animals.wgsl"),
        }],
    },
    Shader {
        id: ShaderId::Props,
        name: "props",
        shared: SHARED,
        clouds: CLOUDS,
        wet: WET,
        constants: props::constants,
        own: &[File {
            name: "props.wgsl",
            compiled_in: include_str!("props.wgsl"),
        }],
    },
];

/// A piece of an assembled shader, for saying where in which file an error is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub text: String,
}

impl ShaderId {
    pub fn shader(self) -> &'static Shader {
        LIST.iter()
            .find(|shader| shader.id == self)
            .unwrap_or_else(|| unreachable!("every id is in the list (a test says so)"))
    }
}

impl Shader {
    /// The shader's text in its parts, with each file read by `read`: the order is the shared
    /// file, the constants, the shader's own files.
    pub fn parts(
        &self,
        read: &dyn Fn(&File) -> Result<String, String>,
    ) -> Result<Vec<Part>, String> {
        let mut parts = vec![
            Part {
                name: self.shared.name.into(),
                text: read(&self.shared)?,
            },
            Part {
                name: WIND.name.into(),
                text: read(&WIND)?,
            },
            Part {
                name: AIR.name.into(),
                text: read(&AIR)?,
            },
            Part {
                name: "the clouds' constants written from Rust".into(),
                text: crate::clouds::constants(),
            },
            Part {
                name: self.clouds.name.into(),
                text: read(&self.clouds)?,
            },
            Part {
                name: "the showers' constants written from Rust".into(),
                text: crate::weather::shower_constants(),
            },
            Part {
                name: "the puddles' constants written from Rust".into(),
                text: crate::puddles::constants(),
            },
            Part {
                name: SHOWER.name.into(),
                text: read(&SHOWER)?,
            },
            Part {
                name: self.wet.name.into(),
                text: read(&self.wet)?,
            },
            Part {
                name: "constants written from Rust".into(),
                text: (self.constants)(),
            },
        ];
        for file in self.own {
            parts.push(Part {
                name: file.name.into(),
                text: read(file)?,
            });
        }
        Ok(parts)
    }

    /// The files the shader is made of, in the order of its parts.
    pub fn files(&self) -> impl Iterator<Item = &File> {
        [&self.shared, &WIND, &AIR, &self.clouds, &SHOWER, &self.wet]
            .into_iter()
            .chain(self.own)
    }

    /// The shader as the program was built with it.
    pub fn compiled_in(&self) -> Vec<Part> {
        self.parts(&|file| Ok(file.compiled_in.to_string()))
            .unwrap_or_else(|_| unreachable!("a compiled-in file reads"))
    }

    /// The shader with its files read from `directory` (the source folder, for the bench).
    pub fn parts_in_directory(&self, directory: &Path) -> Result<Vec<Part>, String> {
        self.parts(&|file| read_in(directory, file))
    }
}

/// A file's text as `directory` has it now.
pub fn read_in(directory: &Path, file: &File) -> Result<String, String> {
    let path = directory.join(file.name);
    std::fs::read_to_string(&path).map_err(|why| format!("{} does not read: {why}", path.display()))
}

/// The names of a WGSL struct's members, each with the bytes from its start, and last the whole: what a test holds
/// against the Rust struct that is written into it.
#[cfg(test)]
pub fn laid_out(module: &wgpu::naga::Module, name: &str) -> Vec<(String, usize)> {
    module
        .types
        .iter()
        .find_map(|(_, held)| match &held.inner {
            wgpu::naga::TypeInner::Struct { members, span }
                if held.name.as_deref() == Some(name) =>
            {
                let members = members.iter().map(|member| {
                    let name = member.name.clone().unwrap_or_default();
                    (name, member.offset as usize)
                });
                let whole = std::iter::once((String::new(), *span as usize));
                Some(members.chain(whole).collect())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no struct {name}"))
}

/// The members of a Rust struct as `laid_out` gives a WGSL one's.
#[cfg(test)]
macro_rules! laid_out_in_rust {
    ($name:ty: $($member:ident),+) => {
        vec![
            $((stringify!($member).to_string(), std::mem::offset_of!($name, $member)),)+
            (String::new(), std::mem::size_of::<$name>()),
        ]
    };
}
#[cfg(test)]
pub(crate) use laid_out_in_rust;

/// The parts as the one text the GPU compiles.
pub fn joined(parts: &[Part]) -> String {
    let texts: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
    texts.join("\n")
}

/// Empties the function `name` of the parts: it returns the zero of its type and does nothing, so that what a frame
/// costs without it says what it costs (`bench/profile.rs`). Whether there is such a function.
pub fn empty_function(parts: &mut [Part], name: &str) -> bool {
    let begins = format!("fn {name}(");
    for part in parts {
        let Some(at) = part.text.find(&begins) else {
            continue;
        };
        let Some(opens) = part.text[at..].find('{').map(|from| at + from) else {
            continue;
        };
        let returned = part.text[at..opens]
            .split_once("->")
            .map(|(_, kind)| format!(" return {}(); ", kind.trim()))
            .unwrap_or_default();
        let (mut depth, mut closes) = (0, None);
        let mut from = opens;
        for line in part.text[opens..].split_inclusive('\n') {
            let code = line.split("//").next().unwrap_or(line);
            for (place, letter) in code.char_indices() {
                match letter {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => continue,
                }
                if depth == 0 {
                    closes = Some(from + place);
                    break;
                }
            }
            if closes.is_some() {
                break;
            }
            from += line.len();
        }
        if let Some(closes) = closes {
            part.text.replace_range(opens + 1..closes, &returned);
            return true;
        }
    }
    false
}

/// Whether the parts are valid WGSL, without a GPU: the first error is said as the file it is in and
/// the line of that file (`water.wgsl:123: ...`), not as a line of the joined text.
pub fn check(parts: &[Part]) -> Result<wgpu::naga::Module, String> {
    use wgpu::naga::{front::wgsl, valid};
    let source = joined(parts);
    let says = |line_number: u32, message: String| {
        // the joined text has each part, a newline, the next part
        let mut first_line = 1u32;
        for part in parts {
            let lines = part.text.lines().count() as u32;
            if line_number < first_line + lines {
                return format!("{}:{}: {message}", part.name, line_number - first_line + 1);
            }
            first_line += lines + 1;
        }
        format!("line {line_number}: {message}")
    };
    let module = wgsl::parse_str(&source).map_err(|why| {
        let line = why.location(&source).map_or(0, |at| at.line_number);
        says(line, why.message().to_string())
    })?;
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
        .validate(&module)
        .map_err(|why| {
            let line = why.location(&source).map_or(0, |at| at.line_number);
            says(line, why.as_inner().to_string())
        })?;
    Ok(module)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shader_of_the_list_is_valid_wgsl_and_has_the_entry_points_it_names() {
        for shader in LIST {
            let module = check(&shader.compiled_in())
                .unwrap_or_else(|why| panic!("the {} shader: {why}", shader.name));
            let entries: Vec<&str> = module
                .entry_points
                .iter()
                .map(|entry| entry.name.as_str())
                .collect();
            let wanted: &[&str] = match shader.id {
                ShaderId::Water => &[
                    "vertex_ground",
                    "ground_water_main",
                    "ground_main",
                    "vertex_world",
                ],
                ShaderId::Plants => &[
                    "make_tufts",
                    "add_up",
                    "list_tufts",
                    "vertex_tuft",
                    "vertex_far_tuft",
                    "tuft_main",
                    "near_tuft_main",
                ],
                ShaderId::Trees => &[
                    "vertex_far_crown",
                    "far_crown_main",
                    "vertex_trunk",
                    "tree_flat_main",
                    "vertex_parts",
                    "parts_main",
                ],
                ShaderId::Rain => &["rain_streak", "rain_colour"],
                ShaderId::Animals => &[
                    "vertex_animal",
                    "animal_main",
                    "vertex_animal_shadow",
                    "animal_shadow_main",
                ],
                ShaderId::Props => &["vertex_prop", "modelled_main"],
            };
            for name in wanted {
                assert!(
                    entries.contains(name),
                    "{}: {name} in {entries:?}",
                    shader.name
                );
            }
        }
    }

    /// A table at module scope that is `var<private>` is a copy for every invocation: each vertex of
    /// a tree seen near copied the species' rows before it began, which was 16 of a frame's 17 ms in
    /// a wood (2026-12-13). A table is a `const`, which is not copied.
    #[test]
    fn no_shader_holds_a_table_in_a_private_variable() {
        let passes = Part {
            name: "passes.wgsl".into(),
            text: crate::passes::shader_text(),
        };
        let modules = LIST
            .iter()
            .map(|shader| (shader.name, check(&shader.compiled_in())))
            .chain(std::iter::once(("passes", check(&[passes]))));
        for (name, module) in modules {
            let module = module.unwrap_or_else(|why| panic!("the {name} shader: {why}"));
            for (_, variable) in module.global_variables.iter() {
                let table = matches!(
                    module.types[variable.ty].inner,
                    wgpu::naga::TypeInner::Array { .. } | wgpu::naga::TypeInner::Struct { .. }
                );
                assert!(
                    !(table && variable.space == wgpu::naga::AddressSpace::Private),
                    "the {name} shader holds `{}` in a private variable: make it a const",
                    variable.name.as_deref().unwrap_or("?")
                );
            }
        }
    }

    /// A const table copied into a function's `var` to be indexed (`var forms = ROW_FORMS;`) is the
    /// same copy for every invocation, and worse: with eleven rows the plants' far tufts read it
    /// wrong on Metal, so a heath far off drew a meadow's flowers and flickered, while ten were
    /// right (2026-12-16). Index the const itself.
    #[test]
    fn no_shader_copies_a_const_table_into_a_variable() {
        use wgpu::naga::{Expression, TypeInner};
        for shader in LIST {
            let module = check(&shader.compiled_in())
                .unwrap_or_else(|why| panic!("the {} shader: {why}", shader.name));
            let functions = module
                .functions
                .iter()
                .map(|(_, function)| function)
                .chain(module.entry_points.iter().map(|entry| &entry.function));
            for function in functions {
                for (_, local) in function.local_variables.iter() {
                    let table = matches!(module.types[local.ty].inner, TypeInner::Array { .. });
                    let copied = local.init.is_some_and(|init| {
                        matches!(function.expressions[init], Expression::Constant(_))
                    });
                    assert!(
                        !(table && copied),
                        "the {} shader copies a const table into `{}` in `{}`: index the const",
                        shader.name,
                        local.name.as_deref().unwrap_or("?"),
                        function.name.as_deref().unwrap_or("?")
                    );
                }
            }
        }
    }

    /// Whether `function` of `module`, or one it calls, leaves a pixel out (`discard`) or samples the chunk's picture.
    fn discards_or_samples(
        module: &wgpu::naga::Module,
        function: &wgpu::naga::Function,
    ) -> (bool, bool) {
        use wgpu::naga::{Block, Expression, Function, Handle, Statement};
        fn walk(block: &Block, discards: &mut bool, called: &mut Vec<Handle<Function>>) {
            for statement in block {
                match statement {
                    Statement::Kill => *discards = true,
                    Statement::Call { function, .. } => called.push(*function),
                    Statement::Block(inner) => walk(inner, discards, called),
                    Statement::If { accept, reject, .. } => {
                        walk(accept, discards, called);
                        walk(reject, discards, called);
                    }
                    Statement::Switch { cases, .. } => {
                        for case in cases {
                            walk(&case.body, discards, called);
                        }
                    }
                    Statement::Loop {
                        body, continuing, ..
                    } => {
                        walk(body, discards, called);
                        walk(continuing, discards, called);
                    }
                    _ => {}
                }
            }
        }
        let (mut discards, mut called) = (false, Vec::new());
        walk(&function.body, &mut discards, &mut called);
        let is_the_picture = |image: Handle<Expression>| match function.expressions[image] {
            Expression::GlobalVariable(held) => {
                module.global_variables[held].name.as_deref() == Some("picture")
            }
            _ => false,
        };
        let mut samples = function.expressions.iter().any(|(_, expression)| {
            matches!(expression, Expression::ImageSample { image, .. } if is_the_picture(*image))
        });
        for called in called {
            let inner = discards_or_samples(module, &module.functions[called]);
            discards |= inner.0;
            samples |= inner.1;
        }
        (discards, samples)
    }

    /// With a `discard` in its shader the GPU paints every tuft that covers a pixel, and not the nearest alone, and a
    /// tuft's colours are worked out once and not at its pixels: together 2.9 of a wide heath's 7.2 ms (2026-12-25). Of
    /// tufts seen near it is the other way round (`plants::Drawn::Near`).
    #[test]
    fn a_tuft_further_off_is_painted_with_no_discard_and_no_picture_and_a_near_one_with_the_discard(
    ) {
        let module = check(&ShaderId::Plants.shader().compiled_in())
            .unwrap_or_else(|why| panic!("the plants' shader: {why}"));
        let of = |name: &str| {
            let entry = module.entry_points.iter().find(|entry| entry.name == name);
            discards_or_samples(&module, &entry.expect(name).function)
        };
        assert_eq!(of("tuft_main"), (false, false));
        assert_eq!(of("near_tuft_main"), (true, false));
    }

    /// The names of the functions that are called from an entry point or a function, by it or by what it calls.
    fn called_from(module: &wgpu::naga::Module, name: &str) -> Vec<String> {
        use wgpu::naga::Expression;
        let entries = module.entry_points.iter();
        let first = entries
            .map(|entry| (Some(entry.name.as_str()), &entry.function))
            .chain((module.functions.iter()).map(|(_, other)| (other.name.as_deref(), other)))
            .find(|(other, _)| *other == Some(name))
            .unwrap_or_else(|| panic!("no function {name}"))
            .1;
        let mut names = Vec::new();
        let mut to_look_at = vec![first];
        while let Some(function) = to_look_at.pop() {
            for (_, expression) in function.expressions.iter() {
                let Expression::CallResult(called) = expression else {
                    continue;
                };
                let called = &module.functions[*called];
                let name = called.name.clone().unwrap_or_default();
                if !names.contains(&name) {
                    names.push(name);
                    to_look_at.push(called);
                }
            }
        }
        names
    }

    /// What changes over tens or hundreds of metres is asked for at few places and mixed between them: the rain on the
    /// ground at the corners of its mesh, the rain on the way from the eye in the veils' texture. A pixel that asked
    /// for either itself was most of what a shower cost (2026-12-25).
    #[test]
    fn no_pixel_works_out_the_rain_itself() {
        let water = check(&ShaderId::Water.shader().compiled_in()).unwrap();
        assert!(called_from(&water, "vertex_ground").contains(&"rain_here".to_string()));
        for entry in ["ground_main", "ground_water_main"] {
            let called = called_from(&water, entry);
            assert!(called.contains(&"rained_ground".to_string()), "{entry}");
            assert!(!called.contains(&"rain_here".to_string()), "{entry}");
        }
        let passes = check(&[Part {
            name: "passes.wgsl".into(),
            text: crate::passes::shader_text(),
        }])
        .unwrap();
        let walks = "shower_rain".to_string();
        assert!(called_from(&passes, "make_veils").contains(&walks));
        assert!(!called_from(&passes, "veiled").contains(&walks));
    }

    /// A frame with no dew is composed by a shader that has none of it in its text: asked for by a number of the uniform
    /// it cost 0.04 ms a frame. And what of the sun reaches a pixel, through the clouds and a fog, is asked for in one
    /// place, for the trees' shadows and the glints together: two cost a dewy frame 0.05 ms, 0.1 in a fog (2026-12-25).
    #[test]
    fn a_dry_frame_has_no_dew_in_its_shader_and_a_dewy_one_asks_for_the_sun_once() {
        use wgpu::naga::{Expression, Function, Handle, Literal, Statement};
        let passes = check(&[Part {
            name: "passes.wgsl".into(),
            text: crate::passes::shader_text(),
        }])
        .unwrap();
        let is_composed = |function: Handle<Function>| {
            passes.functions[function].name.as_deref() == Some("composed")
        };
        for (entry, veils, dews) in [
            ("fs_compose", false, false),
            ("fs_compose_showers", true, false),
            ("fs_compose_dew", false, true),
            ("fs_compose_showers_and_dew", true, true),
        ] {
            let mut entries = passes.entry_points.iter();
            let function = &entries.find(|other| other.name == entry).unwrap().function;
            let given = (function.body.iter()).find_map(|statement| match statement {
                Statement::Call {
                    function: called,
                    arguments,
                    ..
                } if is_composed(*called) => Some(arguments),
                _ => None,
            });
            let given: Vec<_> = (given.unwrap().iter())
                .filter_map(|argument| match function.expressions[*argument] {
                    Expression::Literal(Literal::Bool(said)) => Some(said),
                    _ => None,
                })
                .collect();
            assert_eq!(given, [veils, dews], "{entry}");
        }
        let (_, composed) = (passes.functions.iter())
            .find(|(_, function)| function.name.as_deref() == Some("composed"))
            .unwrap();
        for name in ["cloud_lost", "fog_sun_kept"] {
            let calls = composed.expressions.iter().filter(|(_, expression)| {
                matches!(expression, Expression::CallResult(called)
                    if passes.functions[*called].name.as_deref() == Some(name))
            });
            assert_eq!(calls.count(), 1, "{name}");
        }
    }

    /// By day no lamp of a lighthouse is lit, and what one would light is not worked out: each pixel's surface, from five
    /// depths, and the way through it cost every composed frame 0.3 ms, by far the most of what a wet or a dewy frame
    /// paid in this pass (2026-12-25). So both ask for the first lamp, out where all are, before anything else.
    #[test]
    fn no_pixel_works_out_a_lamps_light_where_none_is_lit() {
        use wgpu::naga::Statement;
        let passes = check(&[Part {
            name: "passes.wgsl".into(),
            text: crate::passes::shader_text(),
        }])
        .unwrap();
        for name in ["lamps_falling", "lamp_light"] {
            let mut functions = passes.functions.iter();
            let (_, function) = functions
                .find(|(_, function)| function.name.as_deref() == Some(name))
                .unwrap();
            let first = (function.body.iter())
                .find(|statement| !matches!(statement, Statement::Emit(_)))
                .unwrap();
            assert!(
                matches!(first, Statement::If { accept, .. }
                    if accept.iter().any(|inner| matches!(inner, Statement::Return { .. }))),
                "{name}"
            );
        }
    }

    #[test]
    fn every_id_is_in_the_list_once_and_the_compiled_in_files_are_the_ones_on_disk() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for shader in LIST {
            assert_eq!(LIST.iter().filter(|other| other.id == shader.id).count(), 1);
            assert_eq!(shader.id.shader().name, shader.name);
            // the bench reads the files and the window has them compiled in: the same text
            assert_eq!(
                shader.parts_in_directory(&directory).unwrap(),
                shader.compiled_in(),
                "{}",
                shader.name
            );
        }
    }

    #[test]
    fn an_emptied_function_returns_nothing_and_the_shader_is_still_valid() {
        let mut parts = ShaderId::Water.shader().compiled_in();
        for name in ["swell", "carried_foam", "living_water"] {
            let before = joined(&parts).len();
            assert!(empty_function(&mut parts, name), "{name}");
            assert!(joined(&parts).len() < before, "{name}");
        }
        assert!(!empty_function(&mut parts, "no_such_function"));
        check(&parts).unwrap();
    }

    #[test]
    fn an_error_is_said_in_the_file_and_the_line_it_is_in() {
        let mut parts = LIST[0].compiled_in();
        let last = parts.len() - 1;
        parts[last]
            .text
            .push_str("\nfn broken() -> f32 { return nonsense; }\n");
        let line = parts[last].text.lines().count();
        let error = check(&parts).unwrap_err();
        assert!(error.starts_with(&format!("water.wgsl:{line}:")), "{error}");
        // and an error in the shared file is said there
        let mut parts = LIST[0].compiled_in();
        parts[0].text.insert_str(0, "const BROKEN: f32 = ;\n");
        let error = check(&parts).unwrap_err();
        assert!(error.starts_with("shader.wgsl:1:"), "{error}");
    }
}
