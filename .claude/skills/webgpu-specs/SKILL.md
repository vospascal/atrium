---
name: webgpu-specs
description: Download the WebGPU and WGSL specifications and search them as a reference. Use before writing or debugging a shader (WGSL built-ins, derivatives, uniform layout and alignment, texture sampling rules) or a wgpu pipeline in crates/map-app, instead of answering from memory.
allowed-tools: "Bash(sh .claude/skills/webgpu-specs/download.sh)"
---

Taken from the wgpu project (`gfx-rs/wgpu`, `.agents/skills/webgpu-specs`, MIT or Apache-2.0),
with the paths changed for this repository.

Run `sh .claude/skills/webgpu-specs/download.sh` from the repository root to download the
WebGPU and WGSL specifications if they are not present or have been updated. It needs
`curl` and `jq`. The files go into the build folder, which git ignores; nothing of the
specification is committed.

After the download, search `target/claude/webgpu-spec.bs` and `target/claude/wgsl-spec.bs`
for the relevant sections.

When referencing the specifications, prefer named anchors over line numbers. For a header
like

```
### Object Descriptors ### {#object-descriptors}
```

use <https://gpuweb.github.io/gpuweb/#object-descriptors>, so the reader can click straight
to the section. For WGSL the base is <https://gpuweb.github.io/gpuweb/wgsl/>. If necessary,
read on in the file to find the header that precedes the text you want to reference.

Two things the specification does not settle here:

- The app uses the `wgpu` crate (see `crates/map-app/Cargo.toml` for the version), which is
  not the browser's WebGPU: limits, features and a few names differ. For the Rust side read
  the crate's own documentation.
- A shader is right when `naga` accepts it and the picture is right. The tests validate every
  shader; the specification explains why one is refused.
