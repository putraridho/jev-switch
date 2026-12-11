//! Small ports of Python semantics: `math.fsum`, `statistics`, truthiness, `str()` and padding.

use serde_json::Value;

/// `math.fsum`: the exactly rounded sum of finite floats.
pub fn fsum(values: &[f64]) -> f64 {
    let mut partials: Vec<f64> = Vec::new();
    for &value in values {
        let mut x = value;
        let mut kept = 0;
        for index in 0..partials.len() {
            let mut y = partials[index];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let hi = x + y;
            let lo = y - (hi - x);
            if lo != 0.0 {
                partials[kept] = lo;
                kept += 1;
            }
            x = hi;
        }
        partials.truncate(kept);
        partials.push(x);
    }
    let mut n = partials.len();
    if n == 0 {
        return 0.0;
    }
    n -= 1;
    let mut hi = partials[n];
    let mut lo = 0.0;
    while n > 0 {
        let x = hi;
        n -= 1;
        let y = partials[n];
        hi = x + y;
        lo = y - (hi - x);
        if lo != 0.0 {
            break;
        }
    }
    if n > 0 && ((lo < 0.0 && partials[n - 1] < 0.0) || (lo > 0.0 && partials[n - 1] > 0.0)) {
        let y = lo * 2.0;
        let x = hi + y;
        if y == x - hi {
            hi = x;
        }
    }
    hi
}

/// `statistics.fmean` of a non-empty list.
pub fn fmean(values: &[f64]) -> f64 {
    fsum(values) / values.len() as f64
}

/// `statistics.median` of a non-empty list.
pub fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    }
}

/// Python truthiness of a parsed JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `str(value)` for a parsed JSON value (containers use their JSON text).
pub fn py_str(v: &Value) -> String {
    match v {
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `text.ljust(width)` counting characters.
pub fn ljust(text: &str, width: usize) -> String {
    format!("{text:<width$}")
}

/// `text.rjust(width)` counting characters.
pub fn rjust(text: &str, width: usize) -> String {
    format!("{text:>width$}")
}

/// The first `n` characters (`text[:n]`).
pub fn head(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// `items[:n]` with Python's meaning of a negative `n` (all but the last `-n`).
pub fn slice_to<T>(items: &[T], n: i64) -> &[T] {
    let end = if n < 0 { items.len().saturating_sub(n.unsigned_abs() as usize) } else { (n as usize).min(items.len()) };
    &items[..end]
}

/// A field of a parsed row as text (`""` when absent), as the eval's rows always hold strings there.
pub fn field(row: &Value, key: &str) -> String {
    row.get(key).map(py_str).unwrap_or_default()
}
