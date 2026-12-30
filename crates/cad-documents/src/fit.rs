//! Fit and bed placement are independent checks. A skipped pairwise check
//! must survive the handoff to manufacturing, even on an otherwise valid bed.
use parameters::Design;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "status", content = "reason", rename_all = "snake_case")]
pub enum Fit {
    NotRequested,
    Clear,
    Unchecked(String),
    Conflict(String),
}

impl Fit {
    pub fn warning(&self) -> Option<&str> {
        match self {
            Self::Conflict(s) | Self::Unchecked(s) => Some(s),
            _ => None,
        }
    }

    pub fn suffix(&self) -> &'static str {
        match self {
            Self::Conflict(_) => "-fit-override",
            Self::Unchecked(_) => "-fit-unchecked",
            _ => "",
        }
    }
}

pub fn assembly(design: &Design, pairs: &Value) -> Fit {
    if design.model != "assembly" {
        return Fit::NotRequested;
    }
    let incomplete =
        || Fit::Unchecked("Assembly fit unchecked. Check all pairs before printing.".into());
    let Some(rows) = pairs.as_array() else {
        return incomplete();
    };
    let items = &design.parameters["instances"];
    if let Some(pair) = rows.iter().find(|p| p["status"] == "overlap") {
        let name = |i: usize| {
            let index = pair["instances"][i].as_u64().unwrap_or_default() as usize;
            items[index]["name"].as_str().unwrap_or("Component")
        };
        return Fit::Conflict(format!(
            "Assembly overlap: {} and {} share {:.2} mm³. Review positions in Design.",
            name(0),
            name(1),
            pair["volume_mm3"].as_f64().unwrap_or_default()
        ));
    }
    let n = items.as_array().map_or(0, Vec::len);
    if rows.len() != n * n.saturating_sub(1) / 2
        || rows
            .iter()
            .any(|p| !matches!(p["status"].as_str(), Some("contact" | "separation")))
    {
        return incomplete();
    }
    Fit::Clear
}

pub fn hardware(design: &Design, fields: [Option<f64>; 3], source: &str) -> Fit {
    // The centred envelope grows monotonically in all three dimensions.
    // A collision even at zero extent on missing axes is already certain.
    if let Some(reason) = crate::hardware_conflict(design, fields.map(Option::unwrap_or_default)) {
        let [a, b, c] = fields.map(|v| v.map_or_else(|| "?".into(), |v| v.to_string()));
        Fit::Conflict(format!(
            "{source} hardware ({a} × {b} × {c} mm) touches or crosses the {reason}. Review enclosure dimensions in Design."
        ))
    } else if fields.contains(&None) {
        Fit::Unchecked("Hardware fit unchecked. Complete width, depth and height in Design or clear the measurements.".into())
    } else {
        Fit::Clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_dimensions_do_not_erase_a_known_collision() {
        let design = crate::catalog()
            .into_iter()
            .find(|s| s.id == "enclosure")
            .unwrap()
            .defaults;
        assert!(matches!(
            hardware(&design, [Some(105.), None, None], "Current"),
            Fit::Conflict(_)
        ));
        assert!(matches!(
            hardware(&design, [None, None, Some(40.)], "Current"),
            Fit::Conflict(_)
        ));
        assert!(matches!(
            hardware(&design, [Some(60.), None, None], "Current"),
            Fit::Unchecked(_)
        ));
        assert_eq!(
            hardware(&design, [60., 32., 20.].map(Some), "Saved"),
            Fit::Clear
        );
    }
    #[test]
    fn skipped_or_partial_checks_are_not_clear() {
        let design = crate::catalog()
            .into_iter()
            .find(|s| s.id == "assembly")
            .unwrap()
            .defaults;
        for rows in [Value::Null, serde_json::json!([])] {
            assert!(matches!(assembly(&design, &rows), Fit::Unchecked(_)));
        }
    }
}
