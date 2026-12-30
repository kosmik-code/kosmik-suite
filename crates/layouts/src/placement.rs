//! Conservative edge checks for OBS items. A profile can contain a partial transform,
//! so resolve missing fields against the live transform before evaluating placement.

use serde_json::{Map, Value, json};

fn offset(align: u64, start: u64, end: u64, length: f64) -> f64 {
    if align & start != 0 { 0.0 } else if align & end != 0 { length } else { length / 2.0 }
}

/// Return a minimal translation for clipped items. Avoid guessing when a capture has no
/// picture, the axes are flipped/rotated, or the bounds may crop the image.
pub fn outside(canvas: &Value, live: &Value, target: &Map<String, Value>) -> Option<Map<String, Value>> {
    let field = |key: &str| target.get(key).unwrap_or(&live[key]);
    let number = |key: &str| field(key).as_f64();
    let (cw, ch) = (canvas["baseWidth"].as_f64()?, canvas["baseHeight"].as_f64()?);
    let (sx, sy) = (number("scaleX")?, number("scaleY")?);
    let w = live["sourceWidth"].as_f64()? - number("cropLeft")? - number("cropRight")?;
    let h = live["sourceHeight"].as_f64()? - number("cropTop")? - number("cropBottom")?;
    if number("rotation")? != 0.0 || [cw, ch, sx, sy, w, h].iter().any(|v| *v <= 0.0) {
        return None;
    }
    let (bw, bh, width, height) = match field("boundsType").as_str()? {
        "OBS_BOUNDS_NONE" => (w * sx, h * sy, w * sx, h * sy),
        "OBS_BOUNDS_STRETCH" | "OBS_BOUNDS_SCALE_INNER" => {
            let (bw, bh) = (number("boundsWidth")?, number("boundsHeight")?);
            if bw <= 0.0 || bh <= 0.0 { return None; }
            if field("boundsType") == "OBS_BOUNDS_STRETCH" {
                (bw, bh, bw, bh)
            } else {
                let k = (bw / w).min(bh / h);
                (bw, bh, w * k, h * k)
            }
        }
        _ => return None,
    };
    let align = field("alignment").as_u64()?;
    let inner = field("boundsAlignment").as_u64().unwrap_or(0);
    let mut shift = Map::new();
    for (key, start, end, span, size, limit) in [
        ("positionX", 1, 2, bw, width, cw),
        ("positionY", 4, 8, bh, height, ch),
    ] {
        let pos = number(key)?;
        let origin = pos - offset(align, start, end, span) + offset(inner, start, end, span - size);
        // A larger-than-canvas item may intentionally fill the frame. Preserve that framing.
        let room = limit - size;
        let delta = origin.clamp(room.min(0.0), room.max(0.0)) - origin;
        if delta.is_finite() && delta.abs() >= 0.5 {
            shift.insert(key.into(), json!(pos + delta));
        }
    }
    (!shift.is_empty()).then_some(shift)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake_obs::{Opts, item_with};

    #[test]
    fn inner_bounds_respect_alignment_and_unsupported_transforms_are_left_alone() {
        let canvas = json!({ "baseWidth": 1280, "baseHeight": 720 });
        let mut live = Value::Object(item_with(1, "Overlay", 700.0, 500.0,
            Opts { bounds: "OBS_BOUNDS_SCALE_INNER", ..Opts::default() }).transform);
        live["sourceWidth"] = json!(400);
        live["sourceHeight"] = json!(400);
        let mut target = Map::new();
        // A 360px square centred in a 640px wide box. Only the bottom edge is clipped.
        assert_eq!(Value::Object(outside(&canvas, &live, &target).unwrap()), json!({ "positionY": 360.0 }));
        target.insert("boundsAlignment".into(), json!(2));
        assert_eq!(outside(&canvas, &live, &target).unwrap()["positionX"], 640.0);
        for (key, value) in [("scaleX", json!(-1)), ("rotation", json!(30)), ("boundsType", json!("OBS_BOUNDS_SCALE_OUTER"))] {
            target.insert(key.into(), value);
            assert!(outside(&canvas, &live, &target).is_none());
            target.remove(key);
        }
    }
}
