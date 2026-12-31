//! Restricted editable masks for pictures.

const MAX_COORDINATE: i64 = 1_000_000_000;
const MAX_PATHS: usize = 64;
const MAX_COMMANDS: usize = 2048;

pub type Point = (i64, i64);

/// Geometry implied by a numeric DrawingML `arcTo` command at the current pen position.
/// DrawingML angles are measured in 60,000ths of a degree, clockwise in path coordinates.
pub fn arc_geometry(
    current: (f64, f64),
    width_radius: i64,
    height_radius: i64,
    start_angle: i64,
    sweep_angle: i64,
) -> ((f64, f64), (f64, f64)) {
    let start = (start_angle as f64 / 60_000.0).to_radians();
    let end = ((start_angle as f64 + sweep_angle as f64) / 60_000.0).to_radians();
    let (rx, ry) = (width_radius as f64, height_radius as f64);
    let center = (current.0 - rx * start.cos(), current.1 - ry * start.sin());
    let endpoint = if sweep_angle % 21_600_000 == 0 {
        current
    } else {
        (center.0 + rx * end.cos(), center.1 + ry * end.sin())
    };
    (center, endpoint)
}

fn arc_swept_within_bounds(
    current: (f64, f64),
    width_radius: i64,
    height_radius: i64,
    start_angle: i64,
    sweep_angle: i64,
    width: i64,
    height: i64,
) -> bool {
    const QUADRANT_ANGLE: i64 = 5_400_000;
    if width_radius <= 0
        || height_radius <= 0
        || width_radius > MAX_COORDINATE
        || height_radius > MAX_COORDINATE
        || !(-21_600_000..=21_600_000).contains(&start_angle)
        || !(-21_600_000..=21_600_000).contains(&sweep_angle)
    {
        return false;
    }

    let in_bounds = |(x, y): (f64, f64)| {
        x >= -1e-7 && y >= -1e-7 && x <= width as f64 + 1e-7 && y <= height as f64 + 1e-7
    };
    let (center, endpoint) = arc_geometry(
        current,
        width_radius,
        height_radius,
        start_angle,
        sweep_angle,
    );
    if !in_bounds(current) || !in_bounds(endpoint) {
        return false;
    }

    let sweep_end = start_angle + sweep_angle;
    let (sweep_start, sweep_end) = (start_angle.min(sweep_end), start_angle.max(sweep_end));
    for quadrant in -8_i64..=8 {
        if !(sweep_start..=sweep_end).contains(&(quadrant * QUADRANT_ANGLE)) {
            continue;
        }
        let point = match quadrant.rem_euclid(4) {
            0 => (center.0 + width_radius as f64, center.1),
            1 => (center.0, center.1 + height_radius as f64),
            2 => (center.0 - width_radius as f64, center.1),
            _ => (center.0, center.1 - height_radius as f64),
        };
        if !in_bounds(point) {
            return false;
        }
    }
    true
}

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
    ArcTo {
        width_radius: i64,
        height_radius: i64,
        start_angle: i64,
        sweep_angle: i64,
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

    /// Parse `width,height|M x,y L x,y Q x,y x,y C x,y x,y x,y A wR,hR,stAng,swAng Z|...`
    /// mask-path notation. Arc angles use DrawingML's 60,000ths of a degree.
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
                    "A" => {
                        let (width_radius, height_radius, start_angle, sweep_angle) =
                            arc_parameters(tokens.next()?)?;
                        PictureMaskCommand::ArcTo {
                            width_radius,
                            height_radius,
                            start_angle,
                            sweep_angle,
                        }
                    }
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
                    PictureMaskCommand::ArcTo {
                        width_radius,
                        height_radius,
                        start_angle,
                        sweep_angle,
                    } => value.push_str(&format!(
                        " A {width_radius},{height_radius},{start_angle},{sweep_angle}"
                    )),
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

fn arc_parameters(value: &str) -> Option<(i64, i64, i64, i64)> {
    let mut values = value.split(',').map(str::parse::<i64>);
    let parameters = (
        values.next()?.ok()?,
        values.next()?.ok()?,
        values.next()?.ok()?,
        values.next()?.ok()?,
    );
    values.next().is_none().then_some(parameters)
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
        let mut current = (0.0, 0.0);
        let mut subpath_start = (0.0, 0.0);
        for command in &path.commands {
            let valid = |(x, y): Point| (0..=width).contains(&x) && (0..=height).contains(&y);
            let invalid = match command {
                PictureMaskCommand::MoveTo(point) => {
                    current = (point.0 as f64, point.1 as f64);
                    subpath_start = current;
                    !valid(*point)
                }
                PictureMaskCommand::LineTo(point) => {
                    current = (point.0 as f64, point.1 as f64);
                    !valid(*point)
                }
                PictureMaskCommand::CubicTo {
                    control_1,
                    control_2,
                    to,
                } => {
                    current = (to.0 as f64, to.1 as f64);
                    !valid(*control_1) || !valid(*control_2) || !valid(*to)
                }
                PictureMaskCommand::QuadraticTo { control, to } => {
                    current = (to.0 as f64, to.1 as f64);
                    !valid(*control) || !valid(*to)
                }
                PictureMaskCommand::ArcTo {
                    width_radius,
                    height_radius,
                    start_angle,
                    sweep_angle,
                } => {
                    let arc_start = current;
                    let (_, endpoint) = arc_geometry(
                        arc_start,
                        *width_radius,
                        *height_radius,
                        *start_angle,
                        *sweep_angle,
                    );
                    current = endpoint;
                    !arc_swept_within_bounds(
                        arc_start,
                        *width_radius,
                        *height_radius,
                        *start_angle,
                        *sweep_angle,
                        width,
                        height,
                    )
                }
                PictureMaskCommand::Close => {
                    current = subpath_start;
                    false
                }
            };
            if invalid {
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
                | PictureMaskCommand::ArcTo { .. }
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

    #[test]
    fn numeric_elliptical_arcs_round_trip_signed_sweeps_and_full_turns() {
        let raw = "200,100|M 100,0 A 100,50,0,5400000 L 0,50 L 0,0 Z|M 200,50 A 100,50,0,-5400000 L 100,0 L 100,100 Z|M 200,50 A 100,50,0,21600000 L 0,0 Z";
        let mask = PictureMask::parse_path(raw).unwrap();
        let canonical = "200,100| M 100,0 A 100,50,0,5400000 L 0,50 L 0,0 Z| M 200,50 A 100,50,0,-5400000 L 100,0 L 100,100 Z| M 200,50 A 100,50,0,21600000 L 0,0 Z";
        assert_eq!(mask.path_attribute(), canonical);
        assert_eq!(PictureMask::parse_path(canonical).unwrap(), mask);
        assert!(!mask.is_polygon());
    }

    #[test]
    fn rejects_out_of_range_numeric_arc_parameters_and_endpoints() {
        assert!(PictureMask::parse_path("100,100|M 50,50 A 0,25,0,5400000 L 0,0 Z").is_none());
        assert!(PictureMask::parse_path("100,100|M 50,50 A 25,25,0,21600001 L 0,0 Z").is_none());
        assert!(PictureMask::parse_path("100,100|M 50,50 A 50,50,0,10800000 L 0,0 Z").is_none());
        assert!(PictureMask::parse_path("100,100|M 50,50 A 25,25,0,1,2 L 0,0 Z").is_none());
    }

    #[test]
    fn rejects_arcs_whose_swept_extrema_escape_mask_bounds() {
        assert!(PictureMask::parse_path("100,100|M 0,50 A 50,50,0,21600000 L 0,0 Z").is_none());
        assert!(PictureMask::parse_path("100,100|M 50,0 A 50,50,0,10800000 L 0,100 Z").is_none());
        assert!(PictureMask::parse_path("100,100|M 100,50 A 50,50,0,21600000 L 0,0 Z").is_some());
    }
}
