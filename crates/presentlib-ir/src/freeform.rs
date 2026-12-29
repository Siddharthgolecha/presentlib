//! Literal DrawingML freeform geometry shared by the PPTX writer and previews.

use serde::{Deserialize, Serialize};

pub const ATTRIBUTE: &str = "freeform-geometry";
pub const NATIVE_ATTRIBUTE: &str = "native-geometry";
pub const MAX_PATHS: usize = 128;
pub const MAX_COMMANDS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeformGeometry {
    pub paths: Vec<FreeformPath>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeformPath {
    pub width: i64,
    pub height: i64,
    #[serde(default)]
    pub no_fill: bool,
    #[serde(default)]
    pub no_stroke: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extrusion_ok: Option<bool>,
    pub commands: Vec<PathCommand>,
}

pub type Point = [i64; 2];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeGeometryMetadata {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adjustments: Vec<GeometryGuide>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<GeometryGuide>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<AdjustmentHandle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connection_sites: Vec<ConnectionSite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_rectangle: Option<TextRectangle>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionSite {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<String>,
    pub position: GuidePoint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextRectangle {
    pub left: String,
    pub top: String,
    pub right: String,
    pub bottom: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryGuide {
    pub name: String,
    pub formula: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AdjustmentHandle {
    #[serde(rename = "xy")]
    XY {
        gd_ref_x: Option<String>,
        min_x: Option<String>,
        max_x: Option<String>,
        gd_ref_y: Option<String>,
        min_y: Option<String>,
        max_y: Option<String>,
        position: GuidePoint,
    },
    Polar {
        gd_ref_r: Option<String>,
        min_r: Option<String>,
        max_r: Option<String>,
        gd_ref_ang: Option<String>,
        min_ang: Option<String>,
        max_ang: Option<String>,
        position: GuidePoint,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuidePoint {
    pub x: String,
    pub y: String,
}

impl NativeGeometryMetadata {
    pub fn parse(value: &str) -> Option<Self> {
        if value.len() > 512 * 1024 {
            return None;
        }
        let metadata = serde_json::from_str::<Self>(value).ok()?;
        metadata.is_valid().then_some(metadata)
    }

    pub fn is_valid(&self) -> bool {
        let guide_bytes = self
            .adjustments
            .iter()
            .chain(&self.guides)
            .map(|guide| guide.name.len() + guide.formula.len())
            .sum::<usize>();
        let handle_bytes = self
            .handles
            .iter()
            .map(AdjustmentHandle::encoded_len)
            .sum::<usize>();
        let site_bytes = self
            .connection_sites
            .iter()
            .map(|site| {
                site.angle.as_deref().map_or(0, str::len)
                    + site.position.x.len()
                    + site.position.y.len()
            })
            .sum::<usize>();
        let text_rectangle_bytes = self.text_rectangle.as_ref().map_or(0, |rect| {
            rect.left.len() + rect.top.len() + rect.right.len() + rect.bottom.len()
        });
        guide_bytes + handle_bytes + site_bytes + text_rectangle_bytes <= 512 * 1024
            && self.adjustments.len() <= 2048
            && self.guides.len() <= 2048
            && self.handles.len() <= 256
            && self.connection_sites.len() <= 256
            && self
                .adjustments
                .iter()
                .chain(&self.guides)
                .all(|guide| valid_token(&guide.name) && valid_value(&guide.formula))
            && self.handles.iter().all(|handle| match handle {
                AdjustmentHandle::XY {
                    gd_ref_x,
                    min_x,
                    max_x,
                    gd_ref_y,
                    min_y,
                    max_y,
                    position,
                } => {
                    [gd_ref_x, gd_ref_y]
                        .into_iter()
                        .flatten()
                        .all(|value| valid_token(value))
                        && [min_x, max_x, min_y, max_y]
                            .into_iter()
                            .flatten()
                            .all(|value| valid_coordinate_or_guide(value))
                        && position.is_valid()
                }
                AdjustmentHandle::Polar {
                    gd_ref_r,
                    min_r,
                    max_r,
                    gd_ref_ang,
                    min_ang,
                    max_ang,
                    position,
                } => {
                    [gd_ref_r, gd_ref_ang]
                        .into_iter()
                        .flatten()
                        .all(|value| valid_token(value))
                        && [min_r, max_r, min_ang, max_ang]
                            .into_iter()
                            .flatten()
                            .all(|value| valid_coordinate_or_guide(value))
                        && position.is_valid()
                }
            })
            && self.connection_sites.iter().all(|site| {
                site.angle.as_deref().is_none_or(valid_coordinate_or_guide)
                    && site.position.is_valid()
            })
            && self.text_rectangle.as_ref().is_none_or(|rect| {
                [
                    rect.left.as_str(),
                    rect.top.as_str(),
                    rect.right.as_str(),
                    rect.bottom.as_str(),
                ]
                .into_iter()
                .all(valid_coordinate_or_guide)
            })
    }
}

impl GuidePoint {
    fn is_valid(&self) -> bool {
        valid_coordinate_or_guide(&self.x) && valid_coordinate_or_guide(&self.y)
    }
}

impl AdjustmentHandle {
    fn encoded_len(&self) -> usize {
        let optional_bytes = |values: &[&Option<String>]| {
            values
                .iter()
                .filter_map(|value| value.as_deref())
                .map(str::len)
                .sum::<usize>()
        };
        match self {
            Self::XY {
                gd_ref_x,
                min_x,
                max_x,
                gd_ref_y,
                min_y,
                max_y,
                position,
            } => {
                optional_bytes(&[gd_ref_x, min_x, max_x, gd_ref_y, min_y, max_y])
                    + position.x.len()
                    + position.y.len()
            }
            Self::Polar {
                gd_ref_r,
                min_r,
                max_r,
                gd_ref_ang,
                min_ang,
                max_ang,
                position,
            } => {
                optional_bytes(&[gd_ref_r, min_r, max_r, gd_ref_ang, min_ang, max_ang])
                    + position.x.len()
                    + position.y.len()
            }
        }
    }
}

fn valid_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value.trim() == value
        && !value.chars().any(char::is_whitespace)
        && valid_xml_text(value)
}

fn valid_value(value: &str) -> bool {
    !value.is_empty() && value.len() <= 4096 && valid_xml_text(value)
}

fn valid_coordinate_or_guide(value: &str) -> bool {
    valid_value(value) && (value.parse::<i32>().is_ok() || valid_token(value))
}

fn valid_xml_text(value: &str) -> bool {
    value
        .chars()
        .all(|character| !character.is_control() || matches!(character, '\t' | '\n' | '\r'))
}

#[cfg(test)]
mod tests {
    use super::{ConnectionSite, GuidePoint, NativeGeometryMetadata, TextRectangle};

    #[test]
    fn native_geometry_metadata_accepts_formula_references_and_rejects_invalid_coordinates() {
        let valid = r#"{"adjustments":[],"guides":[{"name":"x1","formula":"*/ w adj1 100000"}],"handles":[{"kind":"xy","gd_ref_x":"adj1","position":{"x":"x1","y":"50"}}]}"#;
        let metadata = serde_json::from_str::<NativeGeometryMetadata>(valid).unwrap();
        assert!(metadata.is_valid(), "{metadata:?}");
        assert!(NativeGeometryMetadata::parse(valid).is_some());
        assert!(
            NativeGeometryMetadata::parse(
                &valid.replace("\"x1\",\"y\":\"50\"", "\"x y\",\"y\":\"50\"")
            )
            .is_none()
        );
        let complete = r#"{"adjustments":[{"name":"adj1","formula":"val 50000"}],"guides":[{"name":"x1","formula":"*/ w adj1 100000"}],"handles":[{"kind":"xy","gd_ref_x":"adj1","min_x":"0","max_x":"100000","gd_ref_y":"adj1","position":{"x":"x1","y":"50"}},{"kind":"polar","gd_ref_r":"adj1","min_r":"0","max_r":"200","gd_ref_ang":"adj1","min_ang":"0","max_ang":"21600000","position":{"x":"100","y":"50"}}]}"#;
        assert!(NativeGeometryMetadata::parse(complete).is_some());
        let geometry = NativeGeometryMetadata {
            adjustments: Vec::new(),
            guides: Vec::new(),
            handles: Vec::new(),
            connection_sites: vec![ConnectionSite {
                angle: Some("cd4".into()),
                position: GuidePoint {
                    x: "l".into(),
                    y: "vc".into(),
                },
            }],
            text_rectangle: Some(TextRectangle {
                left: "l".into(),
                top: "20".into(),
                right: "r".into(),
                bottom: "b".into(),
            }),
        };
        assert!(geometry.is_valid());
        let json = serde_json::to_string(&geometry).unwrap();
        assert_eq!(NativeGeometryMetadata::parse(&json), Some(geometry));
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathCommand {
    Move(Point),
    Line(Point),
    Quadratic([Point; 2]),
    Cubic([Point; 3]),
    Close,
}

impl FreeformGeometry {
    pub fn parse(value: &str) -> Option<Self> {
        if value.len() > 512 * 1024 {
            return None;
        }
        let geometry = serde_json::from_str::<Self>(value).ok()?;
        geometry.is_valid().then_some(geometry)
    }

    pub fn is_valid(&self) -> bool {
        !self.paths.is_empty()
            && self.paths.len() <= MAX_PATHS
            && self
                .paths
                .iter()
                .map(|path| path.commands.len())
                .sum::<usize>()
                <= MAX_COMMANDS
            && self.paths.iter().all(|path| {
                (1..=i64::from(i32::MAX)).contains(&path.width)
                    && (1..=i64::from(i32::MAX)).contains(&path.height)
                    && matches!(path.commands.first(), Some(PathCommand::Move(_)))
                    && path.commands.iter().all(|command| match command {
                        PathCommand::Close => true,
                        PathCommand::Move(p) | PathCommand::Line(p) => valid_point(p),
                        PathCommand::Quadratic(p) => p.iter().all(valid_point),
                        PathCommand::Cubic(p) => p.iter().all(valid_point),
                    })
            })
    }
}

fn valid_point(point: &Point) -> bool {
    point.iter().all(|coord| i32::try_from(*coord).is_ok())
}
