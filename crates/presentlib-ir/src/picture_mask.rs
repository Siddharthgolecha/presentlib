//! Restricted editable masks for pictures.

const MAX_COORDINATE: i64 = 1_000_000_000;
const MAX_PATHS: usize = 64;
const MAX_COMMANDS: usize = 2048;

pub type Point = (i64, i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureMaskCommand {
    MoveTo(Point),
    LineTo(Point),
    QuadraticTo {
        control: Point,
        to: Point,
    },
    CubicTo {
        control_1: Point,
        control_2: Point,
        to: Point,
    },
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureMaskPath {
    pub commands: Vec<PictureMaskCommand>,
}

/// Coordinates are expressed in the original DrawingML path's coordinate space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureMask {
    pub width: i64,
    pub height: i64,
    pub points: Vec<Point>,
    pub paths: Vec<PictureMaskPath>,
}

impl PictureMask {
    /// Parse the legacy `width,height x,y x,y ...` polygon notation.
    pub fn parse(raw: &str) -> Option<Self> {
        let mut words = raw.split_whitespace();
        let (width, height) = pair(words.next()?)?;
        let points = words.take(1025).map(pair).collect::<Option<Vec<_>>>()?;
        from_polygon(width, height, points)
    }

    /// Parse `width,height|M x,y L x,y Q x,y x,y C x,y x,y x,y Z|...` mask-path notation.
    pub fn parse_path(raw: &str) -> Option<Self> {
        let mut sections = raw.split('|');
        let (width, height) = pair(sections.next()?.trim())?;
        let mut paths = Vec::new();
        for section in sections {
            let mut tokens = section.split_whitespace();
            let mut commands = Vec::new();
            while let Some(command) = tokens.next() {
                commands.push(match command {
                    "M" => PictureMaskCommand::MoveTo(pair(tokens.next()?)?),
                    "L" => PictureMaskCommand::LineTo(pair(tokens.next()?)?),
                    "Q" => PictureMaskCommand::QuadraticTo {
                        control: pair(tokens.next()?)?,
                        to: pair(tokens.next()?)?,
                    },
                    "C" => PictureMaskCommand::CubicTo {
                        control_1: pair(tokens.next()?)?,
                        control_2: pair(tokens.next()?)?,
                        to: pair(tokens.next()?)?,
                    },
                    "Z" => PictureMaskCommand::Close,
                    _ => return None,
                });
                if commands.len() > MAX_COMMANDS {
                    return None;
                }
            }
            paths.push(PictureMaskPath { commands });
            if paths.len() > MAX_PATHS {
                return None;
            }
        }
        from_paths(width, height, paths)
    }

    pub fn attribute(&self) -> String {
        if self.is_polygon() {
            let mut value = format!("{},{}", self.width, self.height);
            for (x, y) in &self.points {
                value.push_str(&format!(" {x},{y}"));
            }
            return value;
        }
        self.path_attribute()
    }

    pub fn path_attribute(&self) -> String {
        let mut value = format!("{},{}", self.width, self.height);
        for path in &self.paths {
            value.push('|');
            for command in &path.commands {
                match command {
                    PictureMaskCommand::MoveTo((x, y)) => value.push_str(&format!(" M {x},{y}")),
                    PictureMaskCommand::LineTo((x, y)) => value.push_str(&format!(" L {x},{y}")),
                    PictureMaskCommand::QuadraticTo {
                        control: (cx, cy),
                        to: (x, y),
                    } => value.push_str(&format!(" Q {cx},{cy} {x},{y}")),
                    PictureMaskCommand::CubicTo {
                        control_1: (x1, y1),
                        control_2: (x2, y2),
                        to: (x, y),
                    } => value.push_str(&format!(" C {x1},{y1} {x2},{y2} {x},{y}")),
                    PictureMaskCommand::Close => value.push_str(" Z"),
                }
            }
        }
        value
    }

    pub fn is_polygon(&self) -> bool {
        self.paths.len() == 1
            && self.paths[0].commands.iter().all(|command| {
                matches!(
                    command,
                    PictureMaskCommand::MoveTo(_)
                        | PictureMaskCommand::LineTo(_)
                        | PictureMaskCommand::Close
                )
            })
    }
}

fn pair(value: &str) -> Option<Point> {
    let (x, y) = value.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

pub fn from_polygon(width: i64, height: i64, points: Vec<Point>) -> Option<PictureMask> {
    if !(3..=1024).contains(&points.len()) {
        return None;
    }
    let commands = points
        .iter()
        .enumerate()
        .map(|(index, &point)| {
            if index == 0 {
                PictureMaskCommand::MoveTo(point)
            } else {
                PictureMaskCommand::LineTo(point)
            }
        })
        .chain([PictureMaskCommand::Close])
        .collect();
    from_paths(width, height, vec![PictureMaskPath { commands }])
}

pub fn from_paths(width: i64, height: i64, paths: Vec<PictureMaskPath>) -> Option<PictureMask> {
    if !(1..=MAX_COORDINATE).contains(&width)
        || !(1..=MAX_COORDINATE).contains(&height)
        || paths.is_empty()
        || paths.len() > MAX_PATHS
    {
        return None;
    }
    let mut command_count = 0;
    for path in &paths {
        if path.commands.len() < 3
            || !matches!(path.commands.first(), Some(PictureMaskCommand::MoveTo(_)))
            || !matches!(path.commands.last(), Some(PictureMaskCommand::Close))
            || path.commands[1..path.commands.len() - 1]
                .iter()
                .any(|command| {
                    matches!(
                        command,
                        PictureMaskCommand::MoveTo(_) | PictureMaskCommand::Close
                    )
                })
        {
            return None;
        }
        command_count += path.commands.len();
        for command in &path.commands {
            let valid = |(x, y): Point| (0..=width).contains(&x) && (0..=height).contains(&y);
            if match command {
                PictureMaskCommand::MoveTo(point) | PictureMaskCommand::LineTo(point) => {
                    !valid(*point)
                }
                PictureMaskCommand::CubicTo {
                    control_1,
                    control_2,
                    to,
                } => !valid(*control_1) || !valid(*control_2) || !valid(*to),
                PictureMaskCommand::QuadraticTo { control, to } => !valid(*control) || !valid(*to),
                PictureMaskCommand::Close => false,
            } {
                return None;
            }
        }
    }
    if command_count > MAX_COMMANDS {
        return None;
    }
    let points = if paths.len() == 1
        && paths[0].commands.iter().all(|command| {
            matches!(
                command,
                PictureMaskCommand::MoveTo(_)
                    | PictureMaskCommand::LineTo(_)
                    | PictureMaskCommand::Close
            )
        }) {
        paths[0].commands[..paths[0].commands.len() - 1]
            .iter()
            .map(|command| match command {
                PictureMaskCommand::MoveTo(point) | PictureMaskCommand::LineTo(point) => *point,
                PictureMaskCommand::QuadraticTo { .. }
                | PictureMaskCommand::CubicTo { .. }
                | PictureMaskCommand::Close => unreachable!(),
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(PictureMask {
        width,
        height,
        points,
        paths,
    })
}

#[cfg(test)]
mod tests {
    use super::{PictureMask, PictureMaskCommand};

    #[test]
    fn parses_quadratic_and_cubic_compound_mask_and_round_trips_its_attribute() {
        let raw = "100,80|M 0,0 L 100,0 Q 90,20 70,40 C 60,50 40,60 30,60 L 0,80 Z|M 20,20 L 80,20 L 80,60 L 20,60 Z";
        let mask = PictureMask::parse_path(raw).unwrap();
        assert_eq!(
            mask.path_attribute(),
            "100,80| M 0,0 L 100,0 Q 90,20 70,40 C 60,50 40,60 30,60 L 0,80 Z| M 20,20 L 80,20 L 80,60 L 20,60 Z"
        );
        assert_eq!(mask.paths.len(), 2);
        assert!(matches!(
            mask.paths[0].commands[2],
            PictureMaskCommand::QuadraticTo { .. }
        ));
        assert!(matches!(
            mask.paths[0].commands[3],
            PictureMaskCommand::CubicTo { .. }
        ));
        assert!(mask.points.is_empty());
    }

    #[test]
    fn rejects_open_and_out_of_bounds_paths() {
        assert!(PictureMask::parse_path("100,100|M 0,0 L 100,0").is_none());
        assert!(PictureMask::parse_path("100,100|M 0,0 C 0,0 101,50 100,100 Z").is_none());
    }
}
