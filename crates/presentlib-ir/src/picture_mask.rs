//! Restricted editable polygon masks for pictures.

/// Coordinates are expressed in the original DrawingML path's coordinate space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureMask {
    pub width: i64,
    pub height: i64,
    pub points: Vec<(i64, i64)>,
}

impl PictureMask {
    /// Parse `width,height x,y x,y ...`. Values are bounded to keep renderers safe.
    pub fn parse(raw: &str) -> Option<Self> {
        fn pair(value: &str) -> Option<(i64, i64)> {
            let (x, y) = value.split_once(',')?;
            Some((x.parse().ok()?, y.parse().ok()?))
        }
        let mut words = raw.split_whitespace();
        let (width, height) = pair(words.next()?)?;
        if !(1..=1_000_000_000).contains(&width) || !(1..=1_000_000_000).contains(&height) {
            return None;
        }
        let points = words.take(1025).map(pair).collect::<Option<Vec<_>>>()?;
        if !(3..=1024).contains(&points.len())
            || points
                .iter()
                .any(|&(x, y)| x < 0 || y < 0 || x > width || y > height)
        {
            return None;
        }
        Some(Self {
            width,
            height,
            points,
        })
    }

    pub fn attribute(&self) -> String {
        let mut value = format!("{},{}", self.width, self.height);
        for (x, y) in &self.points {
            value.push_str(&format!(" {x},{y}"));
        }
        value
    }
}
