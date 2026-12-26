# Credits & Acknowledgments

## Upstream Inspiration: Rnote

`rnote-egui` exists purely out of admiration and love for the original [**Rnote**](https://github.com/flxzt/rnote) project ([rnote.flxzt.net](https://rnote.flxzt.net)), licensed under **GPL-3.0-or-later**.

All credit for the original concept, design philosophy, file format conventions, and years of engineering behind Rnote belongs to the original Rnote authors and contributors:

- **Felix Zwettler** (`flxzt`)
- **Óscar Fernández Díaz**
- **Seio Inoue**
- **Moritz Mechelk**
- **PhilProg**
- **Silvan Schmidt**
- **Doublonmousse**
- **RayJW**
- And all upstream Rnote contributors listed in [`flxzt/rnote`](https://github.com/flxzt/rnote).

Nothing in this repository is intended to compete with, replace, or diminish the original Rnote project. This is a personal experiment to explore bringing an Rnote-style infinite canvas and handwriting experience to **iPadOS** (via `egui` + `eframe` + `wgpu` / Metal) alongside desktop platforms.

## `rnote-egui` Experiment & AI Transparency

- **Initiator / End-User Tester:** Pablo Estigarribia (`pablodav@gmail.com`)
- **Implementation Method:** Built completely through AI-assisted ("vibe coding") workflows. The initiator evaluates functionality strictly from an **end-user experience** perspective and does not claim line-by-line human technical code-review authority. Quality and safety are continuously guarded by Rust's type system, strict Clippy lints, `cargo-deny`, automated unit/property tests, and headless `wgpu` visual regression tests.
