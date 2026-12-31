//! Embedded binary glTF models and the native PowerPoint view shared by authoring and import.

use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

pub const NAMESPACE: &str = "http://schemas.microsoft.com/office/drawing/2017/model3d";
pub const RELATIONSHIP: &str = "http://schemas.microsoft.com/office/2017/06/relationships/model3d";
pub const CONTENT_TYPE: &str = "model/gltf-binary";
/// DrawingML angles are expressed in 1/60,000 degree units.
pub const ANGLE_UNITS: f64 = 60_000.0;

/// Axis order is pitch about X, yaw about Y, and roll about Z.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRotation {
    pub pitch: i32,
    pub yaw: i32,
    pub roll: i32,
}

impl ModelRotation {
    pub fn from_degrees(pitch: f64, yaw: f64, roll: f64) -> Option<Self> {
        let angle = |degrees: f64| {
            (degrees.is_finite() && (-360.0..=360.0).contains(&degrees))
                .then(|| (degrees * ANGLE_UNITS).round() as i32)
        };
        Some(Self {
            pitch: angle(pitch)?,
            yaw: angle(yaw)?,
            roll: angle(roll)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelProjection {
    Perspective(i32),
    Orthographic([u64; 2]),
}

/// A positive DrawingML ratio, retained without converting its integer components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelRatio {
    pub numerator: u64,
    pub denominator: u64,
}

impl ModelRatio {
    pub fn is_valid(self) -> bool {
        self.numerator > 0 && self.denominator > 0
    }
}

/// An sRGB light color, in red, green, blue byte order.
pub type ModelColor = [u8; 3];

/// Ambient illumination applied to the entire 3D scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelAmbientLight {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    pub color: ModelColor,
    pub illuminance: ModelRatio,
}

/// A local point source in a PowerPoint 3D light setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelPointLight {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    pub radius: u32,
    pub color: ModelColor,
    pub intensity: ModelRatio,
    pub position: [i64; 3],
}

/// A focused local source, including its native cone angle and target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSpotLight {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    pub radius: u32,
    pub spot_angle: u32,
    pub color: ModelColor,
    pub intensity: ModelRatio,
    pub position: [i64; 3],
    pub look_at: [i64; 3],
}

/// A distant source with a direction and angular softness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelDirectionalLight {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    pub angular_radius: u32,
    pub color: ModelColor,
    pub illuminance: ModelRatio,
    pub position: [i64; 3],
    pub look_at: [i64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ModelLight {
    Point(ModelPointLight),
    Spot(ModelSpotLight),
    Directional(ModelDirectionalLight),
}

/// The ambient and local lights that make up a PowerPoint 3D light setup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelLighting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<ModelAmbientLight>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<ModelLight>,
}

impl ModelLighting {
    /// Stock light setup used for newly authored models and older native-view JSON.
    pub fn presentlib_default() -> Self {
        Self {
            ambient: Some(ModelAmbientLight {
                enabled: None,
                color: [255; 3],
                illuminance: ModelRatio {
                    numerator: 500_000,
                    denominator: 1_000_000,
                },
            }),
            lights: vec![
                ModelLight::Point(ModelPointLight {
                    enabled: None,
                    radius: 0,
                    color: [255; 3],
                    intensity: ModelRatio {
                        numerator: 9_765_625,
                        denominator: 1_000_000,
                    },
                    position: [21_959_998, 70_920_001, 16_344_003],
                }),
                ModelLight::Point(ModelPointLight {
                    enabled: None,
                    radius: 0,
                    color: [255; 3],
                    intensity: ModelRatio {
                        numerator: 12_250_000,
                        denominator: 1_000_000,
                    },
                    position: [-37_964_106, 51_130_435, 57_631_972],
                }),
            ],
        }
    }

    pub fn is_valid(&self) -> bool {
        self.ambient
            .is_none_or(|light| light.illuminance.is_valid())
            && self.lights.iter().all(|light| match light {
                ModelLight::Point(light) => {
                    light.intensity.is_valid() && light.radius <= i32::MAX as u32
                }
                ModelLight::Spot(light) => {
                    light.intensity.is_valid()
                        && light.radius <= i32::MAX as u32
                        && light.spot_angle <= 10_800_000
                }
                ModelLight::Directional(light) => {
                    light.illuminance.is_valid() && light.angular_radius <= 5_400_000
                }
            })
    }
}

/// Camera position and model placement from a native PowerPoint view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelView {
    pub position: [i64; 3],
    pub up: [i64; 3],
    pub look_at: [i64; 3],
    pub projection: ModelProjection,
    pub metres_per_unit: [u64; 2],
    pub pre_translation: [i64; 3],
    pub scale: [[i32; 2]; 3],
    pub post_translation: [i64; 3],
    pub viewport_size: Option<u64>,
    /// Absent means the standard Presentlib light setup; present values are imported native lights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting: Option<ModelLighting>,
}

impl ModelView {
    pub fn is_valid(&self) -> bool {
        self.metres_per_unit.into_iter().all(|value| value > 0)
            && self.scale.iter().all(|scale| scale[1] != 0)
            && self.position != self.look_at
            && self.up != [0; 3]
            && match self.projection {
                ModelProjection::Perspective(fov) => (1..10_800_000).contains(&fov),
                ModelProjection::Orthographic([n, d]) => n > 0 && d > 0,
            }
            && self.viewport_size != Some(0)
            && self.lighting.as_ref().is_none_or(ModelLighting::is_valid)
    }
}

/// Decode the JSON chunk of a self-contained GLB 2.0. The package retains the
/// original bytes. Reject URI references so the receiving app cannot load
/// further resources from an imported model.
pub fn glb_document(bytes: &[u8]) -> Option<Value> {
    let mut rest = bytes;
    let header = take(&mut rest, 12)?;
    if &header[..4] != b"glTF"
        || little_endian(&header[4..8])? != 2
        || little_endian(&header[8..])? != bytes.len()
    {
        return None;
    }
    let (kind, json) = chunk(&mut rest)?;
    if kind != b"JSON" {
        return None;
    }
    let document = serde_json::from_slice::<UniqueValue>(json).ok()?.0;
    if document.get("asset")?.get("version")?.as_str()? != "2.0" {
        return None;
    }
    if contains_uri(&document) {
        return None;
    }
    if !rest.is_empty() {
        let (kind, binary) = chunk(&mut rest)?;
        if kind != b"BIN\0" || !rest.is_empty() {
            return None;
        }
        let buffers = document.get("buffers")?.as_array()?;
        let declared = usize::try_from(buffers.first()?.get("byteLength")?.as_u64()?).ok()?;
        if buffers.len() != 1 || binary.len().checked_sub(declared)? > 3 {
            return None;
        }
    } else if document
        .get("buffers")
        .and_then(Value::as_array)
        .is_some_and(|buffers| !buffers.is_empty())
    {
        return None;
    }
    Some(document)
}

/// Keep duplicate JSON members visible to validation instead of letting `Value` silently
/// overwrite earlier members. GLB consumers may resolve duplicates differently, so accepting
/// them could hide an external resource from `contains_uri`.
struct UniqueValue(Value);

impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(UniqueValueVisitor)
    }
}

struct UniqueValueVisitor;

impl<'de> Visitor<'de> for UniqueValueVisitor {
    type Value = UniqueValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value with unique object keys")
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Number(value.into())))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Number(value.into())))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .map(UniqueValue)
            .ok_or_else(|| E::custom("JSON numbers must be finite"))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::String(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::String(value)))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(UniqueValue(value)) = seq.next_element()? {
            values.push(value);
        }
        Ok(UniqueValue(Value::Array(values)))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut values = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let UniqueValue(value) = map.next_value()?;
            if values.insert(key, value).is_some() {
                return Err(de::Error::custom("duplicate JSON object key"));
            }
        }
        Ok(UniqueValue(Value::Object(values)))
    }
}

fn contains_uri(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields
            .iter()
            .any(|(name, value)| name.eq_ignore_ascii_case("uri") || contains_uri(value)),
        Value::Array(values) => values.iter().any(contains_uri),
        _ => false,
    }
}

fn take<'a>(bytes: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (part, rest) = bytes.split_at_checked(count)?;
    *bytes = rest;
    Some(part)
}

fn little_endian(bytes: &[u8]) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(bytes.try_into().ok()?)).ok()
}

fn chunk<'a>(bytes: &mut &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
    let header = take(bytes, 8)?;
    let length = little_endian(&header[..4])?;
    if length % 4 != 0 {
        return None;
    }
    Some((&header[4..], take(bytes, length)?))
}

pub fn default_view(document: &Value, frame_emu: u64) -> ModelView {
    let (center, diameter) = bounds(document);
    // 36 million EMU are one metre. Fit the model inside the 45° camera
    // framing independently of the glTF's model units.
    let scale = (1_350_000.0 / diameter).round().clamp(1.0, 1_000_000_000.0) as u64;
    let pre_translation =
        center.map(|coordinate| (-coordinate * scale as f64 * 36.0).round() as i64);
    ModelView {
        position: [0, 0, 67_740_115],
        up: [0, 36_000_000, 0],
        look_at: [0; 3],
        projection: ModelProjection::Perspective(2_700_000),
        metres_per_unit: [scale, 1_000_000],
        pre_translation,
        scale: [[1_000_000, 1_000_000]; 3],
        post_translation: [0; 3],
        viewport_size: Some(frame_emu),
        lighting: None,
    }
}

/// Conservative bounding sphere diameter of the active scene, measured from the
/// POSITION accessor bounds in glTF model units. Child transforms are applied
/// before accumulating extents. Animated deformation is deliberately excluded.
pub fn bounds(document: &Value) -> ([f64; 3], f64) {
    let array = |name| document.get(name).and_then(Value::as_array);
    let index = |value: &Value| value.as_u64().and_then(|value| usize::try_from(value).ok());
    let Some(nodes) = array("nodes") else {
        return ([0.0; 3], 1.0);
    };
    let scene = document.get("scene").and_then(index).unwrap_or(0);
    let roots = array("scenes")
        .and_then(|scenes| scenes.get(scene))
        .and_then(|scene| scene.get("nodes"))
        .and_then(Value::as_array);
    let mut work: Vec<_> = roots
        .into_iter()
        .flatten()
        .filter_map(index)
        .map(|node| (node, Transform::identity()))
        .collect();
    let mut seen = vec![false; nodes.len()];
    let mut min: [f64; 3] = [f64::INFINITY; 3];
    let mut max: [f64; 3] = [f64::NEG_INFINITY; 3];
    while let Some((i, parent)) = work.pop() {
        let Some(node) = nodes.get(i) else { continue };
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        let transform = parent.compose(Transform::from_node(node));
        if let Some(primitives) = node
            .get("mesh")
            .and_then(index)
            .and_then(|i| array("meshes")?.get(i)?.get("primitives")?.as_array())
        {
            for primitive in primitives {
                if let Some((low, high)) = primitive
                    .get("attributes")
                    .and_then(|attr| attr.get("POSITION"))
                    .and_then(index)
                    .and_then(|i| {
                        let accessor = array("accessors")?.get(i)?;
                        Some((
                            finite_array::<3>(accessor.get("min")?)?,
                            finite_array::<3>(accessor.get("max")?)?,
                        ))
                    })
                {
                    for corner in 0..8 {
                        let point = std::array::from_fn(|axis| {
                            if corner & (1 << axis) == 0 {
                                low[axis]
                            } else {
                                high[axis]
                            }
                        });
                        let point = transform.point(point);
                        if point.iter().all(|v| v.is_finite()) {
                            for axis in 0..3 {
                                min[axis] = min[axis].min(point[axis]);
                                max[axis] = max[axis].max(point[axis]);
                            }
                        }
                    }
                }
            }
        }
        work.extend(
            node.get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(index)
                .map(|child| (child, transform)),
        );
    }
    let center = std::array::from_fn(|axis| min[axis] * 0.5 + max[axis] * 0.5);
    let diameter = (max[0] - min[0])
        .hypot(max[1] - min[1])
        .hypot(max[2] - min[2]);
    if center.iter().any(|v| !v.is_finite()) || !diameter.is_finite() || diameter <= 0.0 {
        ([0.0; 3], 1.0)
    } else {
        (center, diameter)
    }
}

#[derive(Clone, Copy)]
struct Transform([[f64; 3]; 4]);

impl Transform {
    fn identity() -> Self {
        Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]])
    }

    fn from_node(node: &Value) -> Self {
        if let Some(matrix) = node.get("matrix").and_then(finite_array::<16>) {
            return Self(std::array::from_fn(|col| {
                std::array::from_fn(|row| matrix[col * 4 + row])
            }));
        }
        let translation = node
            .get("translation")
            .and_then(finite_array)
            .unwrap_or([0.0; 3]);
        let scale = node.get("scale").and_then(finite_array).unwrap_or([1.0; 3]);
        let [x, y, z, w] = node
            .get("rotation")
            .and_then(finite_array)
            .unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let rotation = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + z * w),
                2.0 * (x * z - y * w),
            ],
            [
                2.0 * (x * y - z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + x * w),
            ],
            [
                2.0 * (x * z + y * w),
                2.0 * (y * z - x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        Self([
            rotation[0].map(|value| value * scale[0]),
            rotation[1].map(|value| value * scale[1]),
            rotation[2].map(|value| value * scale[2]),
            translation,
        ])
    }

    fn vector(self, value: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|row| {
            value[0] * self.0[0][row] + value[1] * self.0[1][row] + value[2] * self.0[2][row]
        })
    }

    fn point(self, value: [f64; 3]) -> [f64; 3] {
        let vector = self.vector(value);
        std::array::from_fn(|axis| vector[axis] + self.0[3][axis])
    }

    fn compose(self, local: Self) -> Self {
        let [x, y, z, origin] = local.0;
        Self([
            self.vector(x),
            self.vector(y),
            self.vector(z),
            self.point(origin),
        ])
    }
}

fn finite_array<const N: usize>(value: &Value) -> Option<[f64; N]> {
    let values = value.as_array()?;
    if values.len() != N {
        return None;
    }
    let mut result = [0.0; N];
    for (out, value) in result.iter_mut().zip(values) {
        *out = value.as_f64().filter(|v| v.is_finite())?;
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::glb_document;

    fn glb(json: &str) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        json.resize(json.len().next_multiple_of(4), b' ');
        let total_len = 12 + 8 + json.len();
        let mut bytes = Vec::with_capacity(total_len);
        bytes.extend_from_slice(b"glTF");
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        bytes.extend_from_slice(&(total_len as u32).to_le_bytes());
        bytes.extend_from_slice(&(json.len() as u32).to_le_bytes());
        bytes.extend_from_slice(b"JSON");
        bytes.extend(json);
        bytes
    }

    #[test]
    fn glb_rejects_duplicate_keys_that_can_hide_external_uris() {
        let hidden_uri = glb(
            r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"https://example.invalid/model.bin","byteLength":4}],"buffers":[]}"#,
        );
        assert!(glb_document(&hidden_uri).is_none());

        let valid = glb(r#"{"asset":{"version":"2.0"}}"#);
        assert!(glb_document(&valid).is_some());
    }
}
