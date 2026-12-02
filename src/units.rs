use std::sync::LazyLock;

use regex::Regex;

use crate::calc::{calculate, format_calculation};

#[derive(PartialEq, Eq)]
enum Kind {
    Length,
    Mass,
    Volume,
    Speed,
    Time,
    Data,
    Area,
    Temperature,
}

use Kind::*;

struct Unit(&'static str, Kind, f64, &'static [&'static str]);

const UNITS: &[Unit] = &[
    Unit(
        "mm",
        Length,
        0.001,
        &[
            "mm",
            "millimetre",
            "millimetres",
            "millimeter",
            "millimeters",
        ],
    ),
    Unit(
        "cm",
        Length,
        0.01,
        &[
            "cm",
            "centimetre",
            "centimetres",
            "centimeter",
            "centimeters",
        ],
    ),
    Unit(
        "m",
        Length,
        1.0,
        &["m", "metre", "metres", "meter", "meters"],
    ),
    Unit(
        "km",
        Length,
        1000.0,
        &[
            "km",
            "kms",
            "kilometre",
            "kilometres",
            "kilometer",
            "kilometers",
        ],
    ),
    Unit("in", Length, 0.0254, &["in", "inch", "inches", "\""]),
    Unit("ft", Length, 0.3048, &["ft", "foot", "feet", "'"]),
    Unit("yd", Length, 0.9144, &["yd", "yds", "yard", "yards"]),
    Unit("mi", Length, 1609.344, &["mi", "mile", "miles"]),
    Unit(
        "nmi",
        Length,
        1852.0,
        &["nmi", "nautical mile", "nautical miles"],
    ),
    Unit("mg", Mass, 0.001, &["mg", "milligram", "milligrams"]),
    Unit("g", Mass, 1.0, &["g", "gram", "grams"]),
    Unit(
        "kg",
        Mass,
        1000.0,
        &["kg", "kgs", "kilo", "kilos", "kilogram", "kilograms"],
    ),
    Unit("t", Mass, 1_000_000.0, &["t", "tonne", "tonnes"]),
    Unit("oz", Mass, 28.349523125, &["oz", "ounce", "ounces"]),
    Unit("lb", Mass, 453.59237, &["lb", "lbs", "pound", "pounds"]),
    Unit("st", Mass, 6350.29318, &["st", "stone", "stones"]),
    Unit(
        "ml",
        Volume,
        0.001,
        &[
            "ml",
            "millilitre",
            "millilitres",
            "milliliter",
            "milliliters",
        ],
    ),
    Unit(
        "L",
        Volume,
        1.0,
        &["l", "litre", "litres", "liter", "liters"],
    ),
    Unit(
        "tsp",
        Volume,
        0.00492892159375,
        &["tsp", "teaspoon", "teaspoons"],
    ),
    Unit(
        "tbsp",
        Volume,
        0.01478676478125,
        &["tbsp", "tablespoon", "tablespoons"],
    ),
    Unit("cups", Volume, 0.25, &["cup", "cups"]),
    Unit(
        "fl oz",
        Volume,
        0.0295735295625,
        &["fl oz", "floz", "fluid ounce", "fluid ounces"],
    ),
    Unit("pt", Volume, 0.473176473, &["pt", "pint", "pints"]),
    Unit("gal", Volume, 3.785411784, &["gal", "gallon", "gallons"]),
    Unit("km/h", Speed, 1.0 / 3.6, &["km/h", "kmh", "kph", "kmph"]),
    Unit("m/s", Speed, 1.0, &["m/s", "mps"]),
    Unit("mph", Speed, 0.44704, &["mph", "mi/h"]),
    Unit("kn", Speed, 1852.0 / 3600.0, &["kn", "knot", "knots", "kt"]),
    Unit("ms", Time, 0.001, &["ms", "millisecond", "milliseconds"]),
    Unit("s", Time, 1.0, &["s", "sec", "secs", "second", "seconds"]),
    Unit("min", Time, 60.0, &["min", "mins", "minute", "minutes"]),
    Unit("h", Time, 3600.0, &["h", "hr", "hrs", "hour", "hours"]),
    Unit("days", Time, 86_400.0, &["d", "day", "days"]),
    Unit("weeks", Time, 604_800.0, &["wk", "week", "weeks"]),
    Unit("years", Time, 31_557_600.0, &["yr", "yrs", "year", "years"]),
    Unit("B", Data, 1.0, &["b", "byte", "bytes"]),
    Unit("KB", Data, 1e3, &["kb", "kilobyte", "kilobytes"]),
    Unit("MB", Data, 1e6, &["mb", "megabyte", "megabytes"]),
    Unit("GB", Data, 1e9, &["gb", "gigabyte", "gigabytes"]),
    Unit("TB", Data, 1e12, &["tb", "terabyte", "terabytes"]),
    Unit("KiB", Data, 1024.0, &["kib"]),
    Unit("MiB", Data, 1048576.0, &["mib"]),
    Unit("GiB", Data, 1073741824.0, &["gib"]),
    Unit("TiB", Data, 1099511627776.0, &["tib"]),
    Unit(
        "m²",
        Area,
        1.0,
        &[
            "m2",
            "m²",
            "sqm",
            "square metre",
            "square metres",
            "square meter",
            "square meters",
        ],
    ),
    Unit(
        "km²",
        Area,
        1e6,
        &[
            "km2",
            "km²",
            "square kilometre",
            "square kilometres",
            "square kilometer",
            "square kilometers",
        ],
    ),
    Unit(
        "ft²",
        Area,
        0.09290304,
        &["ft2", "ft²", "sqft", "square foot", "square feet"],
    ),
    Unit("ha", Area, 10_000.0, &["ha", "hectare", "hectares"]),
    Unit("acres", Area, 4046.8564224, &["ac", "acre", "acres"]),
    Unit(
        "°C",
        Temperature,
        1.0,
        &["c", "°c", "celsius", "degc", "degrees c", "degrees celsius"],
    ),
    Unit(
        "°F",
        Temperature,
        1.0,
        &[
            "f",
            "°f",
            "fahrenheit",
            "degf",
            "degrees f",
            "degrees fahrenheit",
        ],
    ),
    Unit("K", Temperature, 1.0, &["k", "kelvin"]),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Conversion {
    pub value: f64,
    pub text: String,
    pub answer: String,
}

static CONVERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)^(.+?)\s*([a-z°²"'][a-z°²/ "']*?)\s+(?:in|to|as|into)\s+([a-z°²"'][a-z°²/ "']*)$"#,
    )
    .expect("unit conversion pattern")
});
static DECIMAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-?[0-9]+(\.[0-9]+)?$").expect("decimal pattern"));

fn lookup(name: &str) -> Option<&'static Unit> {
    let lower = name.trim().to_ascii_lowercase();
    UNITS.iter().find(|unit| unit.3.contains(&lower.as_str()))
}

fn to_kelvin(value: f64, symbol: &str) -> f64 {
    match symbol {
        "°C" => value + 273.15,
        "°F" => (value - 32.0) * 5.0 / 9.0 + 273.15,
        _ => value,
    }
}

fn from_kelvin(value: f64, symbol: &str) -> f64 {
    match symbol {
        "°C" => value - 273.15,
        "°F" => (value - 273.15) * 9.0 / 5.0 + 32.0,
        _ => value,
    }
}

pub fn convert_units(input: &str) -> Option<Conversion> {
    let normalized = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let parts = CONVERSION.captures(&normalized)?;
    let (from, to) = (lookup(&parts[2])?, lookup(&parts[3])?);
    if from.1 != to.1 {
        return None;
    }
    let amount = parts[1].trim();
    let value = if DECIMAL.is_match(amount) {
        amount.parse().ok()?
    } else {
        calculate(amount)?
    };
    if !value.is_finite() {
        return None;
    }
    let value = if from.1 == Temperature {
        from_kelvin(to_kelvin(value, from.0), to.0)
    } else {
        value * from.2 / to.2
    };
    let answer = format_calculation(format!("{value:.5e}").parse().ok()?);
    let text = format!("{} {}", answer, to.0);
    Some(Conversion {
        value,
        text,
        answer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_temperature_distance_mass_and_data() {
        for (input, display) in [
            ("5 km in miles", "3.10686 mi"),
            ("5km to mi", "3.10686 mi"),
            ("100 fahrenheit in celsius", "37.7778 °C"),
            ("1 GiB to MB", "1073.74 MB"),
            ("100 km/h to mph", "62.1371 mph"),
            ("2 fl oz to ml", "59.1471 ml"),
            ("2*3 ft to m", "1.8288 m"),
            ("30 c to f", "86 °F"),
            ("2.5 kg in lb", "5.51156 lb"),
            ("2 GiB to MiB", "2048 MiB"),
            ("(2+3) L into ml", "5000 ml"),
        ] {
            assert_eq!(convert_units(input).unwrap().text, display, "{input}");
        }
        for input in [
            "5 km in kg",
            "time in tokyo",
            "weather in sydney",
            "5 apples to pears",
            "km to mi",
            "50 C in mi",
            "apple",
            "25 usd to eur",
            "1/0 s in h",
        ] {
            assert_eq!(convert_units(input), None, "{input}");
        }
    }
}
