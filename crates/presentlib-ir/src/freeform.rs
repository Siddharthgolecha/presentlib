//! Literal DrawingML freeform geometry shared by the PPTX writer and previews.

use serde::{Deserialize, Serialize};

pub const ATTRIBUTE: &str = "freeform-geometry";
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
