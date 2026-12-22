use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum HoleEnd {
    Through,
    Blind { depth: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum HoleHead {
    Plain,
    Counterbore { mouth: String, recess: String },
    Countersink { mouth: String, angle: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Hole {
    pub thickness: String,
    pub diameter: String,
    pub clearance: String,
    pub overrun: String,
    pub bottom: bool,
    pub radial: bool,
    pub end: HoleEnd,
    pub head: HoleHead,
}

#[derive(Debug)]
pub struct Section {
    pub shaft: f64,
    pub mouth: f64,
    pub recess: f64,
    pub depth: f64,
    pub thickness: f64,
    pub tool_diameter: f64,
    pub tool_height: f64,
    pub tool_recess: f64,
    pub start: f64,
}

impl Hole {
    pub fn fields(&self) -> Vec<(&str, &str, Unit)> {
        use Unit::*;
        let mut fields = vec![
            ("thickness", self.thickness.as_str(), Mm),
            ("diameter", &self.diameter, Mm),
            ("clearance", &self.clearance, Mm),
            ("overrun", &self.overrun, Mm),
        ];
        if let HoleEnd::Blind { depth } = &self.end {
            fields.push(("depth", depth, Mm));
        }
        match &self.head {
            HoleHead::Plain => (),
            HoleHead::Counterbore { mouth, recess } => {
                fields.extend([("mouth", mouth.as_str(), Mm), ("recess", recess, Mm)])
            }
            HoleHead::Countersink { mouth, angle } => {
                fields.extend([("mouth", mouth.as_str(), Mm), ("angle", angle, Deg)])
            }
        }
        fields
    }

    pub fn section(&self, values: &BTreeMap<String, (Unit, f64)>) -> Result<Section, &'static str> {
        let span = |n: f64| (0.1..=1000.).contains(&n);
        for (_, id, u) in self.fields() {
            if !values
                .get(id)
                .is_some_and(|(unit, v)| *unit == u && v.is_finite())
            {
                return Err("supply all dimensions in mm and the included angle in degrees");
            }
        }
        let v = |id: &String| values[id].1;
        let t = v(&self.thickness);
        let e = v(&self.overrun);
        let d = v(&self.diameter);
        let c = v(&self.clearance);
        let shaft = d + c * if self.radial { 2. } else { 1. };
        if ![t, e, d, shaft].into_iter().all(span) || c < 0. {
            return Err("use positive 0.1–1000 mm spans and nonnegative clearance");
        }
        let (depth, exit) = match &self.end {
            HoleEnd::Through => (t, e),
            HoleEnd::Blind { depth } if span(v(depth)) && v(depth) + 0.1 <= t => (v(depth), 0.),
            _ => return Err("leave at least 0.1 mm of blind floor"),
        };
        let (mouth, recess, slope) = match &self.head {
            HoleHead::Plain => (shaft, 0., 0.),
            HoleHead::Counterbore { mouth, recess } => (v(mouth), v(recess), 0.),
            HoleHead::Countersink { mouth, angle } => {
                let angle = v(angle);
                if angle <= 0. || angle >= 180. {
                    return Err("included angle must be between 0 and 180 degrees");
                }
                let slope = 2. * (angle.to_radians() / 2.).tan();
                (v(mouth), (v(mouth) - shaft) / slope, slope)
            }
        };
        if self.head != HoleHead::Plain
            && (mouth <= shaft + 0.02 || !span(recess) || recess + 0.1 > depth)
        {
            return Err("enlarge the mouth and leave ≥0.1 mm of straight shaft below the recess");
        }
        let tool_diameter = mouth + e * slope;
        let tool_height = depth + exit + e;
        if !span(tool_diameter) || !span(tool_height) {
            return Err("extended tool exceeds 1000 mm");
        }
        Ok(Section {
            shaft,
            mouth,
            recess,
            depth,
            thickness: t,
            tool_diameter,
            tool_height,
            tool_recess: recess + e,
            start: t - depth - exit,
        })
    }
}
