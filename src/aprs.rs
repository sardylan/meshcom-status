use serde::{Deserialize, Serialize};

use crate::errors::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Position {
    pub(crate) lat: f64,
    pub(crate) lon: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) alt_m: Option<f64>,
}

fn bad(input: &str, reason: &str) -> Error {
    Error::Invalid {
        what: "APRS position",
        input: input.to_owned(),
        reason: reason.to_owned(),
    }
}

fn coordinate(text: &str, deg_digits: usize, positive: char, negative: char, max: f64) -> Result<f64> {
    let (number, hemisphere) = text.split_at(text.len() - 1);
    let sign = match hemisphere.chars().next() {
        Some(h) if h == positive => 1.0,
        Some(h) if h == negative => -1.0,
        _ => return Err(bad(text, "bad hemisphere")),
    };
    let degrees: f64 = number
        .get(..deg_digits)
        .ok_or_else(|| bad(text, "too short"))?
        .parse()?;
    let minutes: f64 = number
        .get(deg_digits..)
        .ok_or_else(|| bad(text, "too short"))?
        .parse()?;
    let value = degrees + minutes / 60.0;
    if minutes >= 60.0 || value > max {
        Err(bad(text, "out of range"))
    } else {
        Ok(sign * value)
    }
}

fn altitude(comment: &str) -> Option<f64> {
    comment
        .find("/A=")
        .and_then(|i| comment.get(i + 3..i + 9))
        .and_then(|digits| digits.parse::<f64>().ok())
        .map(|feet| (feet * 0.3048 * 10.0).round() / 10.0)
}

fn uncompressed(body: &str) -> Result<Position> {
    let lat = body.get(0..8).ok_or_else(|| bad(body, "too short"))?;
    let lon = body.get(9..18).ok_or_else(|| bad(body, "too short"))?;
    let comment = body.get(19..).unwrap_or("");
    Ok(Position {
        lat: coordinate(lat, 2, 'N', 'S', 90.0)?,
        lon: coordinate(lon, 3, 'E', 'W', 180.0)?,
        alt_m: altitude(comment),
    })
}

fn base91(digits: &[u8]) -> Option<f64> {
    digits.iter().try_fold(0.0, |value, &d| {
        (b'!'..=b'{').contains(&d).then(|| value * 91.0 + f64::from(d - b'!'))
    })
}

fn compressed(body: &str) -> Result<Position> {
    let head = body.as_bytes().get(..13).ok_or_else(|| bad(body, "too short"))?;
    let lat = 90.0 - base91(&head[1..5]).ok_or_else(|| bad(body, "bad latitude"))? / 380_926.0;
    let lon = -180.0 + base91(&head[5..9]).ok_or_else(|| bad(body, "bad longitude"))? / 190_463.0;
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err(bad(body, "out of range"));
    }
    let (c, s, t) = (head[10], head[11], head[12]);
    let gga_altitude = c != b' ' && t >= b'!' && ((t - b'!') >> 3) & 0b11 == 0b10;
    let alt_m = if gga_altitude {
        base91(&[c, s]).map(|cs| (1.002_f64.powf(cs) * 0.3048 * 10.0).round() / 10.0)
    } else {
        altitude(body.get(13..).unwrap_or(""))
    };
    Ok(Position { lat, lon, alt_m })
}

pub(crate) fn position(body: &str) -> Result<Position> {
    match body.as_bytes().first() {
        Some(d) if d.is_ascii_digit() => uncompressed(body),
        Some(b'/' | b'\\' | b'A'..=b'Z' | b'a'..=b'j') => compressed(body),
        _ => Err(bad(body, "neither an uncompressed nor a compressed position")),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) battery: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) temperature2: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) humidity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pressure: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) qfe: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) qnh: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) gas: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) co2: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) voltage: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) current: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) neighbours: Option<u16>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) groups: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) digital: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<i64>,
}

fn layout(body: &str) -> Option<(String, usize)> {
    let b = body.as_bytes();
    let (table, code, start) = match b.first()? {
        d if d.is_ascii_digit() => (*b.get(8)?, *b.get(18)?, 19),
        _ => (b[0], *b.get(9)?, 13),
    };
    (table.is_ascii_graphic() && code.is_ascii_graphic() && body.is_char_boundary(start))
        .then(|| (String::from_utf8_lossy(&[table, code]).into_owned(), start))
}

fn tag_start(bytes: &[u8], i: usize) -> bool {
    bytes[i] == b'/'
        && matches!(
            (bytes.get(i + 1), bytes.get(i + 2)),
            (Some(b'A'..=b'Z'), Some(b'=')) | (Some(b'N'), Some(b'1'..=b'9'))
        )
}

fn tag_value<'a>(tail: &'a str, key: &str) -> Option<&'a str> {
    let bytes = tail.as_bytes();
    let at = (0..bytes.len()).find(|&i| tag_start(bytes, i) && tail[i + 1..].starts_with(key))?;
    let value = &tail[at + 1 + key.len()..];
    let end = value.find(['/', ' ']).unwrap_or(value.len());
    Some(&value[..end]).filter(|v| !v.is_empty())
}

fn number(tail: &str, key: &str) -> Option<f64> {
    tag_value(tail, key)?.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn integer(text: &str) -> Option<i64> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None if text.len() > 1 && text.starts_with('0') => i64::from_str_radix(&text[1..], 8).ok(),
        None => text.parse().ok(),
    }
}

fn non_empty(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

pub(crate) fn report(body: &str) -> Report {
    let Some((symbol, start)) = layout(body) else {
        return Report::default();
    };
    let tail = &body[start..];
    let bytes = tail.as_bytes();
    let region_end = (0..bytes.len()).find(|&i| tag_start(bytes, i)).unwrap_or(bytes.len());
    let region = &tail[..region_end];
    let (comment, name) = match region.rsplit_once('#') {
        Some((comment, name)) => (comment, name),
        None => (region, ""),
    };
    Report {
        symbol: Some(symbol),
        comment: non_empty(comment),
        name: non_empty(name),
        battery: tag_value(tail, "B=")
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|b| *b <= 100),
        temperature: number(tail, "T="),
        temperature2: number(tail, "O="),
        humidity: number(tail, "H="),
        pressure: number(tail, "P="),
        qfe: number(tail, "F="),
        qnh: number(tail, "Q="),
        gas: number(tail, "G="),
        co2: number(tail, "C="),
        voltage: number(tail, "U="),
        current: number(tail, "I="),
        neighbours: tag_value(tail, "N")
            .and_then(|v| v.get(..v.len().min(3)))
            .and_then(|v| v.parse().ok()),
        groups: tag_value(tail, "R=")
            .map(|v| {
                v.split(';')
                    .map_while(|g| g.parse::<u32>().ok().filter(|g| (1..=99_999).contains(g)))
                    .take(6)
                    .collect()
            })
            .unwrap_or_default(),
        digital: tag_value(tail, "D=")
            .filter(|v| v.len() == 8 && v.bytes().all(|b| b == b'0' || b == b'1'))
            .map(str::to_owned),
        version: tag_value(tail, "V=").and_then(integer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn meshcom_report() {
        let r = report("1015.30N\\03009.84WLTest Station 1#QL0KIL/B=100/A=000187/R=123;12302;");
        assert_eq!(r.symbol.as_deref(), Some("\\L"));
        assert_eq!(r.comment.as_deref(), Some("Test Station 1"));
        assert_eq!(r.name.as_deref(), Some("QL0KIL"));
        assert_eq!(r.battery, Some(100));
        assert_eq!(r.groups, vec![123, 12302]);
        assert_eq!(r.temperature, None);
    }

    #[test]
    fn weather_report() {
        let r = report(
            "1015.30N/03009.84W#/B=005/A=000161/P=1004.9/H=40.2/T=28.9/Q=1005.4/F=1003/C=412/N12/D=10100000/V=0x10 ",
        );
        assert_eq!(r.symbol.as_deref(), Some("/#"));
        assert_eq!((r.comment, r.name), (None, None));
        assert_eq!(r.battery, Some(5));
        assert_eq!(
            (r.pressure, r.humidity, r.temperature, r.qnh, r.qfe, r.co2),
            (
                Some(1004.9),
                Some(40.2),
                Some(28.9),
                Some(1005.4),
                Some(1003.0),
                Some(412.0)
            )
        );
        assert_eq!(r.neighbours, Some(12));
        assert_eq!(r.digital.as_deref(), Some("10100000"));
        assert_eq!(r.version, Some(16));
    }

    #[test]
    fn compressed_report() {
        let r = report("/5L!!<*e7-  #PinPoint APRS v2.3");
        assert_eq!(r.symbol.as_deref(), Some("/-"));
        assert_eq!(r.comment.as_deref(), Some("PinPoint APRS v2.3"));
        assert_eq!(r.name, None);
    }

    #[test]
    fn odd_reports() {
        assert_eq!(report(""), Report::default());
        assert_eq!(report("1015"), Report::default());
        let r = report("1015.30N/03009.84W-a/b#c/B=250/R=1;0;7/D=102/V=010/T=x");
        assert_eq!(r.comment.as_deref(), Some("a/b"));
        assert_eq!(r.name.as_deref(), Some("c"));
        assert_eq!(r.battery, None);
        assert_eq!(r.groups, vec![1]);
        assert_eq!(r.digital, None);
        assert_eq!(r.version, Some(8));
        assert_eq!(r.temperature, None);
        assert_eq!(report("1015.30N/03009.84W-ü/N7").neighbours, Some(7));
    }

    #[test]
    fn meshcom_beacon() {
        let p = position("1015.30N\\03009.84WLTest Station 1#QL0KIL/B=100/A=000187/R=123;12302;").unwrap();
        assert!(close(p.lat, 10.255), "{p:?}");
        assert!(close(p.lon, -30.164), "{p:?}");
        assert_eq!(p.alt_m, Some(57.0));
    }

    #[test]
    fn southern_western_and_no_altitude() {
        let p = position("3351.00S/15112.00W#").unwrap();
        assert!(close(p.lat, -33.85));
        assert!(close(p.lon, -151.2));
        assert_eq!(p.alt_m, None);
    }

    #[test]
    fn negative_altitude() {
        assert_eq!(position("1015.30N/03009.84W#/A=-00010").unwrap().alt_m, Some(-3.0));
    }

    #[test]
    fn compressed_with_course_and_speed() {
        let p = position("/5L!!<*e7>7P[").unwrap();
        assert!(close(p.lat, 49.5), "{p:?}");
        assert!((p.lon + 72.75).abs() < 1e-5, "{p:?}");
        assert_eq!(p.alt_m, None);
    }

    #[test]
    fn compressed_without_course_speed_and_with_a_comment() {
        let p = position("/5L!!<*e7-  #PinPoint APRS v2.3").unwrap();
        assert!(close(p.lat, 49.5), "{p:?}");
        assert!((p.lon + 72.75).abs() < 1e-5, "{p:?}");
        assert_eq!(p.alt_m, None);
    }

    #[test]
    fn compressed_altitude_from_gga() {
        let p = position("/5L!!<*e7OS]S").unwrap();
        assert_eq!(p.alt_m, Some(3049.4), "{p:?}");
    }

    #[test]
    fn compressed_altitude_from_the_comment() {
        assert_eq!(position("/5L!!<*e7>7P[/A=000187").unwrap().alt_m, Some(57.0));
    }

    #[test]
    fn compressed_rejects_malformed() {
        assert!(position("/5L!!<*e7").is_err());
        assert!(position("/5L!~<*e7>7P[").is_err());
        assert!(position("#5L!!<*e7>7P[").is_err());
    }

    #[test]
    fn rejects_malformed() {
        assert!(position("").is_err());
        assert!(position("3915.30X/03009.84W#").is_err());
        assert!(position("1075.30N/03009.84W#").is_err());
        assert!(position("9915.30N/03009.84W#").is_err());
        assert!(position("39AB.30N/03009.84W#").is_err());
        assert!(position("1015.30N/00909.84Q#").is_err());
    }
}
