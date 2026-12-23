//! Blockstates and block models, baked into quads: what a block state looks like.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use crate::zip::Zip;

/// The six directions, in the order of every array here.
pub const DIRS: [&str; 6] = ["down", "up", "north", "south", "west", "east"];
const NORMALS: [[f32; 3]; 6] = [
    [0.0, -1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, -1.0],
    [0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
];
/// How many parents a chain may have.
const PARENTS: usize = 16;

/// One face of a model, in sixteenths of a block.
#[derive(Clone, Debug)]
pub struct Quad {
    pub corners: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    /// The texture's name, without `minecraft:`.
    pub texture: String,
    /// The side whose neighbour hides it.
    pub cull: Option<usize>,
    /// The direction it faces, for its shade.
    pub facing: usize,
    pub tinted: bool,
    /// Whether it covers its side of the block whole.
    pub covers: bool,
}

#[derive(Clone, Default)]
struct Model {
    textures: HashMap<String, String>,
    elements: Vec<Value>,
}

pub struct Models<'a> {
    zip: &'a Zip,
    models: HashMap<String, Option<Model>>,
    states: HashMap<String, Option<Value>>,
    baked: HashMap<(String, i64, i64, i64, bool), usize>,
    pub lists: Vec<Vec<Quad>>,
    /// Keys of the format this reader doesn't know, with how often they came.
    pub unknown: BTreeMap<String, usize>,
}

fn plain(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

fn numbers<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let list = value.as_array()?;
    let mut out = [0.0; N];
    for (slot, number) in out.iter_mut().zip(list) {
        *slot = number.as_f64()? as f32;
    }
    (list.len() == N).then_some(out)
}

/// The texture's coordinate at `at` on a face of `dir` that names no `uv` of its own.
pub fn natural(dir: usize, [x, y, z]: [f32; 3]) -> [f32; 2] {
    match dir {
        0 => [x, 16.0 - z],
        1 => [x, z],
        2 => [16.0 - x, 16.0 - y],
        3 => [x, 16.0 - y],
        4 => [z, 16.0 - y],
        _ => [16.0 - z, 16.0 - y],
    }
}

fn turn(point: [f32; 3], origin: [f32; 3], axis: usize, degrees: f32) -> [f32; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    // Quarter turns stay exact.
    let (sin, cos) = (snap(sin), snap(cos));
    let (a, b) = [(1, 2), (2, 0), (0, 1)][axis];
    let (da, db) = (point[a] - origin[a], point[b] - origin[b]);
    let mut out = point;
    out[a] = origin[a] + da * cos - db * sin;
    out[b] = origin[b] + da * sin + db * cos;
    out
}

fn snap(value: f32) -> f32 {
    if (value - value.round()).abs() < 1e-6 {
        value.round()
    } else {
        value
    }
}

fn facing(normal: [f32; 3]) -> usize {
    let dot = |other: [f32; 3]| normal.iter().zip(other).map(|(a, b)| a * b).sum::<f32>();
    (0..6)
        .max_by(|&a, &b| dot(NORMALS[a]).total_cmp(&dot(NORMALS[b])))
        .unwrap_or(1)
}

impl<'a> Models<'a> {
    pub fn new(zip: &'a Zip) -> Self {
        Self {
            zip,
            models: HashMap::new(),
            states: HashMap::new(),
            baked: HashMap::new(),
            lists: Vec::new(),
            unknown: BTreeMap::new(),
        }
    }

    pub fn read_counts(&self) -> (usize, usize) {
        (self.states.len(), self.models.len())
    }

    fn note(&mut self, what: String) {
        *self.unknown.entry(what).or_default() += 1;
    }

    fn model(&mut self, name: &str, depth: usize) -> Option<Model> {
        if let Some(known) = self.models.get(name) {
            return known.clone();
        }
        let model = self.load(name, depth);
        self.models.insert(name.to_owned(), model.clone());
        model
    }

    fn load(&mut self, name: &str, depth: usize) -> Option<Model> {
        if depth > PARENTS {
            return None;
        }
        let bytes = self
            .zip
            .read(&format!("assets/minecraft/models/{name}.json"))?;
        let json: Value = serde_json::from_slice(&bytes).ok()?;
        let mut model = match json.get("parent").and_then(Value::as_str) {
            Some(parent) => self.model(plain(parent), depth + 1)?,
            None => Model::default(),
        };
        for key in json.as_object()?.keys() {
            if ![
                "parent",
                "textures",
                "elements",
                "display",
                "gui_light",
                "ambientocclusion",
            ]
            .contains(&key.as_str())
            {
                self.note(format!("model key {key}"));
            }
        }
        if let Some(textures) = json.get("textures").and_then(Value::as_object) {
            for (key, value) in textures {
                // A texture is a name, or an object with the name in `sprite`.
                let name = value
                    .as_str()
                    .or_else(|| value.get("sprite").and_then(Value::as_str));
                if let Some(name) = name {
                    model.textures.insert(key.clone(), name.to_owned());
                } else {
                    self.note("texture that is no name".to_owned());
                }
            }
        }
        if let Some(elements) = json.get("elements").and_then(Value::as_array) {
            model.elements = elements.clone();
        }
        Some(model)
    }

    /// The lists of quads `state` is drawn with; `None` if the jar has no blockstate of it.
    pub fn state(&mut self, block: &str, properties: &HashMap<&str, &str>) -> Option<Vec<usize>> {
        if !self.states.contains_key(block) {
            let json = self
                .zip
                .read(&format!("assets/minecraft/blockstates/{block}.json"))
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            self.states.insert(block.to_owned(), json);
        }
        let json = self.states.get(block)?.clone()?;
        let mut applied = Vec::new();
        if let Some(variants) = json.get("variants").and_then(Value::as_object) {
            let chosen = variants.iter().find(|(key, _)| {
                key.split(',').filter(|part| !part.is_empty()).all(|part| {
                    part.split_once('=')
                        .is_some_and(|(name, value)| properties.get(name) == Some(&value))
                })
            });
            applied.push(chosen?.1.clone());
        } else if let Some(parts) = json.get("multipart").and_then(Value::as_array) {
            for part in parts {
                if part.get("when").is_none_or(|when| holds(when, properties)) {
                    applied.push(part.get("apply")?.clone());
                }
            }
        } else {
            self.note(format!("blockstate {block} of an unknown shape"));
            return None;
        }
        applied.iter().map(|apply| self.apply(apply)).collect()
    }

    fn apply(&mut self, apply: &Value) -> Option<usize> {
        // Of several weighted ones, the first: which one a position gets is vanilla's own hash.
        let one = apply.as_array().map_or(Some(apply), |list| list.first())?;
        for key in one.as_object()?.keys() {
            if !["model", "x", "y", "z", "uvlock", "weight"].contains(&key.as_str()) {
                self.note(format!("apply key {key}"));
            }
        }
        let name = plain(one.get("model")?.as_str()?).to_owned();
        let angle = |key| one.get(key).and_then(Value::as_i64).unwrap_or(0);
        let lock = one.get("uvlock").and_then(Value::as_bool).unwrap_or(false);
        let key = (name.clone(), angle("x"), angle("y"), angle("z"), lock);
        if let Some(&known) = self.baked.get(&key) {
            return Some(known);
        }
        let model = self.model(&name, 0)?;
        let quads = self.bake(&model, [key.1, key.2, key.3], lock);
        self.lists.push(quads);
        self.baked.insert(key, self.lists.len() - 1);
        Some(self.lists.len() - 1)
    }

    fn bake(&mut self, model: &Model, angles: [i64; 3], lock: bool) -> Vec<Quad> {
        let mut quads = Vec::new();
        for element in &model.elements {
            let (Some(from), Some(to)) = (
                element.get("from").and_then(numbers::<3>),
                element.get("to").and_then(numbers::<3>),
            ) else {
                self.note("element without from and to".to_owned());
                continue;
            };
            let Some(faces) = element.get("faces").and_then(Value::as_object) else {
                continue;
            };
            for (dir_name, face) in faces {
                let Some(dir) = DIRS.iter().position(|dir| dir == dir_name) else {
                    continue;
                };
                let Some(texture) = self.texture(model, face) else {
                    self.note("face without a texture".to_owned());
                    continue;
                };
                let corners = face_corners(dir, from, to);
                let uvs = face_uvs(dir, &corners, face);
                let corners = corners.map(|at| rotated(element, at));
                // The variant's quarter turns, about the block's middle: x, then y, as vanilla.
                let spin = |at| {
                    let at = turn(at, [8.0; 3], 0, -(angles[0] as f32));
                    let at = turn(at, [8.0; 3], 1, -(angles[1] as f32));
                    turn(at, [8.0; 3], 2, -(angles[2] as f32))
                };
                let spun = corners.map(spin);
                let direction = |dir: usize| {
                    let [x, y, z] = NORMALS[dir];
                    let [x, y, z] = spin([8.0 + x, 8.0 + y, 8.0 + z]);
                    facing([x - 8.0, y - 8.0, z - 8.0])
                };
                let faces_to = direction(dir);
                let uvs = if lock {
                    spun.map(|at| natural(faces_to, at))
                } else {
                    uvs
                };
                let cull = face
                    .get("cullface")
                    .and_then(Value::as_str)
                    .and_then(|name| DIRS.iter().position(|dir| *dir == name))
                    .map(direction);
                quads.push(Quad {
                    covers: covers(faces_to, &spun),
                    corners: spun,
                    uvs,
                    texture,
                    cull,
                    facing: faces_to,
                    tinted: face
                        .get("tintindex")
                        .and_then(Value::as_i64)
                        .is_some_and(|index| index >= 0),
                });
            }
        }
        quads
    }

    fn texture(&self, model: &Model, face: &Value) -> Option<String> {
        let mut name = face.get("texture")?.as_str()?.to_owned();
        for _ in 0..PARENTS {
            let Some(key) = name.strip_prefix('#') else {
                return Some(plain(&name).to_owned());
            };
            name = model.textures.get(key)?.clone();
        }
        None
    }
}

fn holds(when: &Value, properties: &HashMap<&str, &str>) -> bool {
    let Some(when) = when.as_object() else {
        return false;
    };
    when.iter().all(|(key, value)| match key.as_str() {
        "OR" => value
            .as_array()
            .is_some_and(|list| list.iter().any(|one| holds(one, properties))),
        "AND" => value
            .as_array()
            .is_some_and(|list| list.iter().all(|one| holds(one, properties))),
        _ => {
            let wanted = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            properties
                .get(key.as_str())
                .is_some_and(|has| wanted.split('|').any(|one| one == *has))
        }
    })
}

/// A face's corners, counterclockwise from outside, from the texture's upper left.
pub fn face_corners(dir: usize, [x0, y0, z0]: [f32; 3], [x1, y1, z1]: [f32; 3]) -> [[f32; 3]; 4] {
    match dir {
        0 => [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
        1 => [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        2 => [[x1, y1, z0], [x1, y0, z0], [x0, y0, z0], [x0, y1, z0]],
        3 => [[x0, y1, z1], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1]],
        4 => [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
        _ => [[x1, y1, z1], [x1, y0, z1], [x1, y0, z0], [x1, y1, z0]],
    }
}

fn face_uvs(dir: usize, corners: &[[f32; 3]; 4], face: &Value) -> [[f32; 2]; 4] {
    let [a, _, c, _] = corners.map(|at| natural(dir, at));
    let [u0, v0, u1, v1] = face
        .get("uv")
        .and_then(numbers::<4>)
        .unwrap_or([a[0], a[1], c[0], c[1]]);
    let square = [[u0, v0], [u0, v1], [u1, v1], [u1, v0]];
    let steps = face.get("rotation").and_then(Value::as_i64).unwrap_or(0) / 90;
    let steps = usize::try_from(steps.rem_euclid(4)).unwrap_or(0);
    [0, 1, 2, 3].map(|corner| square[(corner + steps) % 4])
}

/// An element's own rotation: one axis and an angle, or an angle for each axis.
fn rotated(element: &Value, at: [f32; 3]) -> [f32; 3] {
    let Some(rotation) = element.get("rotation") else {
        return at;
    };
    let origin = rotation
        .get("origin")
        .and_then(numbers::<3>)
        .unwrap_or([8.0; 3]);
    let angle = |key: &str| rotation.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let angles = match rotation.get("axis").and_then(Value::as_str) {
        Some("x") => [angle("angle"), 0.0, 0.0],
        Some("y") => [0.0, angle("angle"), 0.0],
        Some("z") => [0.0, 0.0, angle("angle")],
        _ => [angle("x"), angle("y"), angle("z")],
    };
    let mut at = at;
    for (axis, degrees) in angles.into_iter().enumerate() {
        at = turn(at, origin, axis, degrees);
    }
    if rotation.get("rescale").and_then(Value::as_bool) == Some(true) {
        let turned = angles.iter().position(|angle| *angle != 0.0);
        if let Some(axis) = turned {
            let scale = 1.0 / angles[axis].abs().min(45.0).to_radians().cos();
            for other in (0..3).filter(|other| *other != axis) {
                at[other] = origin[other] + (at[other] - origin[other]) * scale;
            }
        }
    }
    at
}

/// Whether a face of `dir` covers that whole side of the block.
fn covers(dir: usize, corners: &[[f32; 3]; 4]) -> bool {
    let axis = [1, 1, 2, 2, 0, 0][dir];
    let edge = [0.0, 16.0, 0.0, 16.0, 0.0, 16.0][dir];
    corners.iter().all(|at| (at[axis] - edge).abs() < 1e-3)
        && (0..3).filter(|other| *other != axis).all(|other| {
            let low = corners.iter().map(|at| at[other]).fold(f32::MAX, f32::min);
            let high = corners.iter().map(|at| at[other]).fold(f32::MIN, f32::max);
            low <= 1e-3 && high >= 16.0 - 1e-3
        })
}
