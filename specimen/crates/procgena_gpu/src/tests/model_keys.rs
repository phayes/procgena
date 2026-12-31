//! When the twig and leaf models of one plant can be used for another.
use super::paint_keys::{changes, small};
use super::*;
use naga::{Expression, Function, Handle, Module, Statement, TypeInner};
use procgena_flora::{FloraOptions, FloraRecipe};
use std::collections::{BTreeSet, HashSet};

/// Plants whose models are built by different passes: leafy shoots, single leaves, needles, flowers with petals, flower heads, fruit and twiglets.
const PLANTS: [&str; 12] = [
    "tg_english_oak_full",
    "tg_black_ash",
    "tg_peach_tree",
    "tg_scots_pine",
    "tg_northern_white_cedar",
    "tg_bigleaf_maple_card",
    "tg_coconut_palm",
    "tg_european_rowan",
    "tg_common_lilac",
    "tg_bigleaf_hydrangea",
    "tg_southern_magnolia",
    "tg_tamarind",
];

#[test]
fn unread_settings_match_the_shaders() {
    let growth = naga::front::wgsl::parse_str(crate::flora::SOURCE).unwrap();
    let needles = naga::front::wgsl::parse_str(crate::flora_maps::NEEDLES).unwrap();
    let (strokes, entries): (Vec<_>, Vec<_>) = crate::flora::model_entries()
        .into_iter()
        .partition(|entry| needles.entry_points.iter().any(|e| e.name == *entry));
    assert_eq!(strokes, ["grow_shoot"]);

    for (i, binding) in [0, 6].into_iter().enumerate() {
        let mut read = Reads::of(&growth, binding, &entries);
        if binding == 6 {
            read.extend(Reads::of(&needles, binding, &strokes));
        }
        let (_, buffer) = growth
            .global_variables
            .iter()
            .find(|(_, v)| v.binding.is_some_and(|b| b.binding == binding))
            .unwrap();
        let end = growth.types[buffer.ty].inner.size(growth.to_ctx()) / 4;
        let mut unread: Vec<[usize; 2]> = vec![];
        for word in (0..end).filter(|word| !read.contains(word)) {
            let word = word as usize;
            match unread.last_mut() {
                Some(range) if range[1] == word => range[1] += 1,
                _ => unread.push([word, word + 1]),
            }
        }
        assert_eq!(
            crate::flora::UNREAD[i],
            unread,
            "set UNREAD[{i}] in flora/models.rs to {unread:?}"
        );
    }
}

/// Grows plants on one device.
struct Garden {
    d: wgpu::Device,
    q: wgpu::Queue,
    generator: Generator,
}

impl Garden {
    fn new() -> Self {
        let (d, q) = device();
        let generator = Generator::new(&d);
        Self { d, q, generator }
    }

    fn grow(&self, recipe: &FloraRecipe, last: Option<&GpuMesh>) -> Result<GpuMesh, String> {
        let mut encoder = self.d.create_command_encoder(&Default::default());
        let spec = Specimen::plant(&recipe.flora);
        let mesh =
            self.generator
                .encode_flora_again(&self.d, &mut encoder, &spec, None, false, last)?;
        self.q.submit([encoder.finish()]);
        Ok(mesh)
    }

    /// The contents of `buffers`, one after another.
    fn read(&self, buffers: &[&wgpu::Buffer]) -> Vec<u8> {
        let staging = self.d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: buffers.iter().map(|b| b.size()).sum(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.d.create_command_encoder(&Default::default());
        let mut start = 0;
        for buffer in buffers {
            encoder.copy_buffer_to_buffer(buffer, 0, &staging, start, buffer.size());
            start += buffer.size();
        }
        self.q.submit([encoder.finish()]);
        staging.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
        self.d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        staging.get_mapped_range(..).unwrap().to_vec()
    }

    /// The models of `mesh`, and the draw commands with how many of each are placed.
    fn models(&self, mesh: &GpuMesh) -> Vec<u8> {
        let sprigs = mesh.sprigs.as_ref().unwrap();
        self.read(&[&sprigs.vertices, &sprigs.draws])
    }
}

/// Whether `a` and `b` have the same models in one buffer.
fn shared(a: &GpuMesh, b: &GpuMesh) -> bool {
    let models = |mesh: &GpuMesh| mesh.sprigs.as_ref().map(|s| s.vertices.clone());
    models(a).is_some() && models(a) == models(b)
}

fn full(o: FloraOptions) -> FloraRecipe {
    let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
    recipe.flora = o;
    recipe.flora.game_level = procgena_flora::GameLevel::Full;
    recipe
}

#[test]
#[ignore = "requires a GPU"]
fn plants_that_share_models_would_have_built_the_same() {
    let garden = Garden::new();
    for plant in PLANTS {
        let mut o = small(plant);
        o.base_seed = 7;
        let first = garden.grow(&full(o.clone()), None).unwrap();
        let mut seeded = o.clone();
        seeded.default_seed += 1;
        let mut changed = changes(&o);
        changed.push(("seed".into(), seeded));

        let mut kept = vec![];
        for (setting, other) in changed {
            let recipe = full(other);
            // Some changes make a plant too large.
            let Ok(again) = garden.grow(&recipe, Some(&first)) else {
                continue;
            };
            if shared(&first, &again) {
                let fresh = garden.grow(&recipe, None).unwrap();
                assert!(!shared(&first, &fresh));
                assert!(
                    garden.models(&again) == garden.models(&fresh),
                    "{plant}: {setting} changes the models"
                );
                kept.push(setting);
            }
        }
        // The needles on each branch of a conifer depend on the number of branches.
        let unrelated: &[&str] = match plant {
            "tg_english_oak_full" => &["seed", "branches", "lean", "flare"],
            _ => &["seed"],
        };
        for setting in unrelated {
            assert!(
                kept.iter().any(|name| name == setting),
                "{plant}: {setting} needs new models, unlike {kept:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn trees_of_one_base_seed_have_the_same_sprigs() {
    let garden = Garden::new();
    // Plants whose sprigs another base seed leaves as they are.
    let mut unchanged = vec![];
    for plant in PLANTS {
        let o = small(plant);
        let specimen = |base, slot| full(o.grown_as(o.specimen_id(base, slot)));
        let vertices = |mesh: &GpuMesh| garden.read(&[&mesh.sprigs.as_ref().unwrap().vertices]);
        let placements = |mesh: &GpuMesh| garden.read(&[&mesh.sprigs.as_ref().unwrap().placements]);

        // Grown apart, two specimens have the same sprigs in other places.
        let first = garden.grow(&specimen(1, 0), None).unwrap();
        let second = garden.grow(&specimen(1, 1), None).unwrap();
        assert!(!shared(&first, &second));
        let sprigs = vertices(&first);
        assert!(sprigs.iter().any(|byte| *byte != 0), "{plant}");
        assert!(vertices(&second) == sprigs, "{plant}: own seed");
        assert!(placements(&second) != placements(&first), "{plant}");

        // So the second can use those of the first.
        let again = garden.grow(&specimen(1, 1), Some(&first)).unwrap();
        assert!(shared(&first, &again), "{plant}");

        // Another base seed has sprigs of its own.
        let other = garden.grow(&specimen(2, 0), Some(&first)).unwrap();
        assert!(!shared(&first, &other), "{plant}");
        if vertices(&other) == sprigs {
            unchanged.push(plant);
        }
    }

    // A palm has one model, a single frond with nothing random about it.
    assert_eq!(unchanged, ["tg_coconut_palm"]);
}

#[test]
#[ignore = "requires a GPU"]
fn a_change_to_the_leaves_builds_new_models() {
    let garden = Garden::new();
    let o = small("tg_english_oak_full");
    let first = garden.grow(&full(o.clone()), None).unwrap();
    let mut curled = o.clone();
    curled.recipe.leaf_curl += 0.1;
    let again = garden.grow(&full(curled), Some(&first)).unwrap();
    assert!(!shared(&first, &again));
    assert!(garden.models(&first) != garden.models(&again));

    // A plant without models can't share any.
    let fern = full(small("tg_lady_fern"));
    let fern = garden.grow(&fern, Some(&first)).unwrap();
    assert!(fern.sprigs.is_none());
    assert!(!shared(&fern, &garden.grow(&full(o), Some(&fern)).unwrap()));
}

/// The words of a settings buffer that some entry points of a shader read.
struct Reads<'a> {
    module: &'a Module,
    buffer: Handle<naga::GlobalVariable>,
    seen: HashSet<Handle<Function>>,
    words: BTreeSet<u32>,
}

impl<'a> Reads<'a> {
    /// The words of the buffer at `binding` that `entries` read, with those that the functions
    /// they call read.
    fn of(module: &'a Module, binding: u32, entries: &[&str]) -> BTreeSet<u32> {
        let (buffer, _) = module
            .global_variables
            .iter()
            .find(|(_, v)| v.binding.is_some_and(|b| b.binding == binding))
            .unwrap();
        let mut reads = Self {
            module,
            buffer,
            seen: HashSet::new(),
            words: BTreeSet::new(),
        };
        for name in entries {
            let entry = module.entry_points.iter().find(|e| e.name == *name);
            reads.function(&entry.unwrap_or_else(|| panic!("no {name}")).function);
        }
        reads.words
    }

    fn function(&mut self, f: &Function) {
        for (_, expression) in f.expressions.iter() {
            if let Expression::Load { pointer } = expression {
                self.read(f, *pointer);
            }
        }
        self.block(f, &f.body);
    }

    fn block(&mut self, f: &Function, block: &naga::Block) {
        for statement in block {
            match statement {
                Statement::Call {
                    function,
                    arguments,
                    ..
                } => {
                    // A function may read all of what it gets a pointer to.
                    for argument in arguments {
                        self.read(f, *argument);
                    }
                    if self.seen.insert(*function) {
                        let module = self.module;
                        self.function(&module.functions[*function]);
                    }
                }
                Statement::Block(inner) => self.block(f, inner),
                Statement::If { accept, reject, .. } => {
                    self.block(f, accept);
                    self.block(f, reject);
                }
                Statement::Switch { cases, .. } => {
                    for case in cases {
                        self.block(f, &case.body);
                    }
                }
                Statement::Loop {
                    body, continuing, ..
                } => {
                    self.block(f, body);
                    self.block(f, continuing);
                }
                _ => {}
            }
        }
    }

    /// Records the words that `pointer` points to, if it points into the buffer.
    fn read(&mut self, f: &Function, pointer: Handle<Expression>) {
        if let Some((offset, _, size)) = self.place(f, pointer) {
            self.words.extend(offset / 4..(offset + size).div_ceil(4));
        }
    }

    /// The offset, type and size in bytes of a place in the buffer. All of an array for an
    /// element whose index isn't constant. The type is `None` once it no longer matters.
    fn place(
        &self,
        f: &Function,
        pointer: Handle<Expression>,
    ) -> Option<(u32, Option<&'a TypeInner>, u32)> {
        let module = self.module;
        let size = |inner: &TypeInner| inner.size(module.to_ctx());
        match f.expressions[pointer] {
            Expression::GlobalVariable(v) if v == self.buffer => {
                let inner = &module.types[module.global_variables[v].ty].inner;
                Some((0, Some(inner), size(inner)))
            }
            Expression::Access { base, .. } => {
                let (offset, _, size) = self.place(f, base)?;
                Some((offset, None, size))
            }
            Expression::AccessIndex { base, index } => {
                let (offset, inner, whole) = self.place(f, base)?;
                Some(match inner {
                    Some(TypeInner::Struct { members, .. }) => {
                        let member = &members[index as usize];
                        let inner = &module.types[member.ty].inner;
                        (offset + member.offset, Some(inner), size(inner))
                    }
                    Some(TypeInner::Array { base, stride, .. }) => {
                        let inner = &module.types[*base].inner;
                        (offset + index * stride, Some(inner), size(inner))
                    }
                    Some(TypeInner::Vector { scalar, .. }) => {
                        let width = u32::from(scalar.width);
                        (offset + index * width, None, width)
                    }
                    _ => (offset, None, whole),
                })
            }
            _ => None,
        }
    }
}
