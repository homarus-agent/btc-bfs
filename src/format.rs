//! Number formatting helpers used by the search output.

const DURATION_UNITS: [(&str, f64); 4] = [
    ("years", 365.25 * 24.0 * 3600.0),
    ("days", 24.0 * 3600.0),
    ("hours", 3600.0),
    ("minutes", 60.0),
];

/// Formats a duration using the largest convenient unit.
pub fn format_duration(seconds: f64) -> String {
    for (name, size) in DURATION_UNITS {
        if seconds >= size {
            return format!("{} {name}", format_g(seconds / size, 3));
        }
    }

    format!("{seconds:.2} seconds")
}

/// Formats an integer with thousands separators.
pub fn format_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);

    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(character);
    }

    formatted
}

/// Formats a floating point rate with thousands separators and no decimals.
pub fn format_thousands_f64(value: f64) -> String {
    format_thousands(value.round() as u64)
}

/// Formats `value` in scientific notation with `decimals` decimal places.
pub fn format_scientific(value: f64, decimals: usize) -> String {
    let raw = format!("{value:.decimals$e}");
    normalise_exponent(&raw)
}

/// Formats `value` with `precision` significant digits.
pub fn format_g(value: f64, precision: usize) -> String {
    if !value.is_finite() || value == 0.0 {
        return value.to_string();
    }

    let exponent = value.abs().log10().floor() as i32;

    if exponent < -4 || exponent >= precision as i32 {
        let scientific = format_scientific(value, precision.saturating_sub(1));
        return trim_mantissa_zeros(&scientific);
    }

    let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
    let formatted = format!("{value:.decimals$}");

    if formatted.contains('.') {
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        formatted
    }
}

/// Removes trailing zeros from the mantissa of a scientific number.
fn trim_mantissa_zeros(formatted: &str) -> String {
    match formatted.split_once('e') {
        Some((mantissa, exponent)) => {
            let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
            format!("{mantissa}e{exponent}")
        }
        None => formatted.to_string(),
    }
}

/// Rewrites Rust's `1.23e77` exponent form as `1.23e+77`.
fn normalise_exponent(raw: &str) -> String {
    match raw.split_once('e') {
        Some((mantissa, exponent)) => {
            let exponent: i32 = exponent.parse().unwrap_or(0);
            let sign = if exponent < 0 { '-' } else { '+' };
            format!("{mantissa}e{sign}{:02}", exponent.abs())
        }
        None => raw.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(3600.0), "1 hours");
        assert_eq!(format_duration(90.0), "1.5 minutes");
        assert_eq!(format_duration(0.5), "0.50 seconds");
    }

    #[test]
    fn formats_significant_digits() {
        assert_eq!(format_g(1.0, 3), "1");
        assert_eq!(format_g(1.2345, 3), "1.23");
        assert_eq!(format_g(0.000_123, 3), "0.000123");
        assert_eq!(format_g(0.000_012_3, 3), "1.23e-05");
        assert_eq!(format_g(1000.0, 3), "1e+03");
        assert_eq!(format_g(1.5e20, 3), "1.5e+20");
    }

    #[test]
    fn formats_large_values_in_scientific_notation() {
        assert_eq!(format_scientific(1.157_920_892_373_162e77, 3), "1.158e+77");
    }

    #[test]
    fn adds_thousands_separators() {
        assert_eq!(format_thousands(0), "0");
        assert_eq!(format_thousands(999), "999");
        assert_eq!(format_thousands(1_234_567), "1,234,567");
        assert_eq!(format_thousands_f64(1234.6), "1,235");
    }
}
