#[derive(Debug, Clone, PartialEq)]
pub struct CalcResult {
    pub display: String,
    pub detail: String,
    pub copy: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Percent,
    LParen,
    RParen,
}

const MAX_INPUT: usize = 200;

pub fn evaluate(input: &str) -> Option<CalcResult> {
    let text = input.trim();
    if text.is_empty() || text.len() > MAX_INPUT {
        return None;
    }
    if let Some(result) = convert(text) {
        return Some(result);
    }
    let tokens = tokenize(text)?;
    let has_operator = tokens.iter().any(|t| !matches!(t, Token::Number(_) | Token::Ident(_)));
    let has_function = tokens.iter().any(|t| matches!(t, Token::Ident(name) if is_function(name)));
    if !has_operator && !has_function {
        return None;
    }
    let mut parser = Parser { tokens, position: 0 };
    let value = parser.parse_expression()?.value;
    if parser.position != parser.tokens.len() || !value.is_finite() {
        return None;
    }
    let formatted = format_number(value);
    Some(CalcResult { display: formatted.clone(), detail: format!("{text} ="), copy: formatted })
}

fn tokenize(text: &str) -> Option<Vec<Token>> {
    let decimal_comma = text.contains(',') && !text.contains('.');
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' => i += 1,
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' | '\u{2212}' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' | '\u{d7}' => {
                tokens.push(Token::Star);
                i += 1;
            }
            'x' | 'X' if is_multiply_x(&chars, i) => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' | '\u{f7}' | ':' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                i += 1;
            }
            '%' => {
                tokens.push(Token::Percent);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            _ if c.is_ascii_digit() || c == '.' || (c == ',' && decimal_comma) => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_digit() || chars[i] == '.' || (decimal_comma && chars[i] == ','))
                {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().map(|&ch| if ch == ',' { '.' } else { ch }).collect();
                tokens.push(Token::Number(raw.parse().ok()?));
            }
            _ if c.is_alphabetic() => {
                let start = i;
                while i < chars.len() && chars[i].is_alphanumeric() {
                    i += 1;
                }
                tokens.push(Token::Ident(chars[start..i].iter().collect::<String>().to_lowercase()));
            }
            _ => return None,
        }
    }
    Some(tokens)
}

fn is_multiply_x(chars: &[char], index: usize) -> bool {
    let before = chars[..index].iter().rev().find(|c| !c.is_whitespace());
    let after = chars[index + 1..].iter().find(|c| !c.is_whitespace());
    let digit_or_close = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_digit() || *c == ')' || *c == '.');
    let digit_or_open = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_digit() || *c == '(' || *c == '.');
    digit_or_close(before) && digit_or_open(after)
}

fn is_function(name: &str) -> bool {
    matches!(
        name,
        "sqrt"
            | "abs"
            | "round"
            | "floor"
            | "ceil"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "ln"
            | "log"
            | "exp"
    )
}

#[derive(Clone, Copy)]
struct Value {
    value: f64,
    percent: bool,
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.position).cloned();
        self.position += 1;
        token
    }

    fn parse_expression(&mut self) -> Option<Value> {
        let mut left = self.parse_term()?;
        while let Some(token) = self.peek().cloned() {
            let sign = match token {
                Token::Plus => 1.0,
                Token::Minus => -1.0,
                _ => break,
            };
            self.position += 1;
            let right = self.parse_term()?;
            let amount = if right.percent { left.value * right.value } else { right.value };
            left = Value { value: left.value + sign * amount, percent: false };
        }
        Some(left)
    }

    fn parse_term(&mut self) -> Option<Value> {
        let mut left = self.parse_unary()?;
        while let Some(token) = self.peek().cloned() {
            match token {
                Token::Star => {
                    self.position += 1;
                    let right = self.parse_unary()?;
                    left = Value { value: left.value * right.value, percent: false };
                }
                Token::Slash => {
                    self.position += 1;
                    let right = self.parse_unary()?;
                    if right.value == 0.0 {
                        return None;
                    }
                    left = Value { value: left.value / right.value, percent: false };
                }
                Token::Number(_) | Token::LParen | Token::Ident(_) => {
                    let right = self.parse_unary()?;
                    left = Value { value: left.value * right.value, percent: false };
                }
                _ => break,
            }
        }
        Some(left)
    }

    fn parse_unary(&mut self) -> Option<Value> {
        match self.peek() {
            Some(Token::Minus) => {
                self.position += 1;
                let inner = self.parse_unary()?;
                Some(Value { value: -inner.value, percent: inner.percent })
            }
            Some(Token::Plus) => {
                self.position += 1;
                self.parse_unary()
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Option<Value> {
        let base = self.parse_postfix()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.position += 1;
            let exponent = self.parse_unary()?;
            return Some(Value { value: base.value.powf(exponent.value), percent: false });
        }
        Some(base)
    }

    fn parse_postfix(&mut self) -> Option<Value> {
        let mut value = self.parse_primary()?;
        while matches!(self.peek(), Some(Token::Percent)) {
            self.position += 1;
            value = Value { value: value.value / 100.0, percent: true };
        }
        Some(value)
    }

    fn parse_primary(&mut self) -> Option<Value> {
        match self.next()? {
            Token::Number(number) => Some(Value { value: number, percent: false }),
            Token::LParen => {
                let inner = self.parse_expression()?;
                match self.next()? {
                    Token::RParen => Some(Value { value: inner.value, percent: false }),
                    _ => None,
                }
            }
            Token::Ident(name) => {
                if let Some(constant) = constant(&name) {
                    return Some(Value { value: constant, percent: false });
                }
                if !is_function(&name) {
                    return None;
                }
                let argument = if matches!(self.peek(), Some(Token::LParen)) {
                    self.position += 1;
                    let inner = self.parse_expression()?;
                    match self.next()? {
                        Token::RParen => inner.value,
                        _ => return None,
                    }
                } else {
                    self.parse_unary()?.value
                };
                apply_function(&name, argument).map(|value| Value { value, percent: false })
            }
            _ => None,
        }
    }
}

fn constant(name: &str) -> Option<f64> {
    match name {
        "pi" => Some(std::f64::consts::PI),
        "e" => Some(std::f64::consts::E),
        _ => None,
    }
}

fn apply_function(name: &str, x: f64) -> Option<f64> {
    let value = match name {
        "sqrt" if x >= 0.0 => x.sqrt(),
        "abs" => x.abs(),
        "round" => x.round(),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        "sin" => x.to_radians().sin(),
        "cos" => x.to_radians().cos(),
        "tan" => x.to_radians().tan(),
        "asin" if (-1.0..=1.0).contains(&x) => x.asin().to_degrees(),
        "acos" if (-1.0..=1.0).contains(&x) => x.acos().to_degrees(),
        "atan" => x.atan().to_degrees(),
        "ln" if x > 0.0 => x.ln(),
        "log" if x > 0.0 => x.log10(),
        "exp" => x.exp(),
        _ => return None,
    };
    Some(value)
}

pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let magnitude = value.abs();
    if !(1e-6..1e15).contains(&magnitude) {
        return format!("{value:.6e}");
    }
    let digits_before = magnitude.log10().floor() as i32 + 1;
    let decimals = (10 - digits_before).clamp(0, 10) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
}

#[derive(Clone, Copy, PartialEq)]
enum Dimension {
    Length,
    Mass,
    Volume,
    Time,
    Data,
    Speed,
    Area,
    Temperature,
    Currency,
}

struct Unit {
    names: &'static [&'static str],
    label: &'static str,
    dimension: Dimension,
    factor: f64,
}

const UNITS: &[Unit] = &[
    Unit {
        names: &["mm", "millimeter", "millimeters", "milimetro", "milimetros"],
        label: "mm",
        dimension: Dimension::Length,
        factor: 0.001,
    },
    Unit {
        names: &["cm", "centimeter", "centimeters", "centimetro", "centimetros"],
        label: "cm",
        dimension: Dimension::Length,
        factor: 0.01,
    },
    Unit {
        names: &["m", "meter", "meters", "metre", "metres", "metro", "metros"],
        label: "m",
        dimension: Dimension::Length,
        factor: 1.0,
    },
    Unit {
        names: &["km", "kilometer", "kilometers", "quilometro", "quilometros"],
        label: "km",
        dimension: Dimension::Length,
        factor: 1000.0,
    },
    Unit {
        names: &["in", "inch", "inches", "polegada", "polegadas"],
        label: "in",
        dimension: Dimension::Length,
        factor: 0.0254,
    },
    Unit { names: &["ft", "foot", "feet", "pe", "pes"], label: "ft", dimension: Dimension::Length, factor: 0.3048 },
    Unit {
        names: &["yd", "yard", "yards", "jarda", "jardas"],
        label: "yd",
        dimension: Dimension::Length,
        factor: 0.9144,
    },
    Unit {
        names: &["mi", "mile", "miles", "milha", "milhas"],
        label: "mi",
        dimension: Dimension::Length,
        factor: 1609.344,
    },
    Unit {
        names: &["mg", "milligram", "milligrams", "miligrama", "miligramas"],
        label: "mg",
        dimension: Dimension::Mass,
        factor: 0.000001,
    },
    Unit { names: &["g", "gram", "grams", "grama", "gramas"], label: "g", dimension: Dimension::Mass, factor: 0.001 },
    Unit {
        names: &["kg", "kilogram", "kilograms", "quilo", "quilos", "quilograma", "quilogramas"],
        label: "kg",
        dimension: Dimension::Mass,
        factor: 1.0,
    },
    Unit {
        names: &["oz", "ounce", "ounces", "onca", "oncas"],
        label: "oz",
        dimension: Dimension::Mass,
        factor: 0.028349523125,
    },
    Unit {
        names: &["lb", "lbs", "pound", "pounds", "libra", "libras"],
        label: "lb",
        dimension: Dimension::Mass,
        factor: 0.45359237,
    },
    Unit {
        names: &["ml", "milliliter", "milliliters", "mililitro", "mililitros"],
        label: "ml",
        dimension: Dimension::Volume,
        factor: 0.001,
    },
    Unit {
        names: &["l", "liter", "liters", "litre", "litres", "litro", "litros"],
        label: "L",
        dimension: Dimension::Volume,
        factor: 1.0,
    },
    Unit {
        names: &["gal", "gallon", "gallons", "galao", "galoes"],
        label: "gal",
        dimension: Dimension::Volume,
        factor: 3.785411784,
    },
    Unit {
        names: &["cup", "cups", "xicara", "xicaras"],
        label: "cup",
        dimension: Dimension::Volume,
        factor: 0.2365882365,
    },
    Unit {
        names: &["s", "sec", "second", "seconds", "segundo", "segundos"],
        label: "s",
        dimension: Dimension::Time,
        factor: 1.0,
    },
    Unit {
        names: &["min", "minute", "minutes", "minuto", "minutos"],
        label: "min",
        dimension: Dimension::Time,
        factor: 60.0,
    },
    Unit {
        names: &["h", "hr", "hour", "hours", "hora", "horas"],
        label: "h",
        dimension: Dimension::Time,
        factor: 3600.0,
    },
    Unit { names: &["day", "days", "dia", "dias"], label: "days", dimension: Dimension::Time, factor: 86400.0 },
    Unit {
        names: &["week", "weeks", "semana", "semanas"],
        label: "weeks",
        dimension: Dimension::Time,
        factor: 604800.0,
    },
    Unit { names: &["b", "byte", "bytes"], label: "B", dimension: Dimension::Data, factor: 1.0 },
    Unit { names: &["kb", "kilobyte", "kilobytes"], label: "KB", dimension: Dimension::Data, factor: 1024.0 },
    Unit { names: &["mb", "megabyte", "megabytes"], label: "MB", dimension: Dimension::Data, factor: 1_048_576.0 },
    Unit { names: &["gb", "gigabyte", "gigabytes"], label: "GB", dimension: Dimension::Data, factor: 1_073_741_824.0 },
    Unit {
        names: &["tb", "terabyte", "terabytes"],
        label: "TB",
        dimension: Dimension::Data,
        factor: 1_099_511_627_776.0,
    },
    Unit { names: &["m/s", "ms"], label: "m/s", dimension: Dimension::Speed, factor: 1.0 },
    Unit { names: &["km/h", "kmh", "kph"], label: "km/h", dimension: Dimension::Speed, factor: 1.0 / 3.6 },
    Unit { names: &["mph"], label: "mph", dimension: Dimension::Speed, factor: 0.44704 },
    Unit { names: &["knot", "knots", "no", "nos"], label: "kn", dimension: Dimension::Speed, factor: 0.514444 },
    Unit { names: &["m2", "sqm"], label: "m\u{b2}", dimension: Dimension::Area, factor: 1.0 },
    Unit { names: &["km2", "sqkm"], label: "km\u{b2}", dimension: Dimension::Area, factor: 1_000_000.0 },
    Unit {
        names: &["ha", "hectare", "hectares", "hectar", "hectares"],
        label: "ha",
        dimension: Dimension::Area,
        factor: 10_000.0,
    },
    Unit { names: &["ft2", "sqft"], label: "ft\u{b2}", dimension: Dimension::Area, factor: 0.09290304 },
    Unit { names: &["acre", "acres", "acre"], label: "acres", dimension: Dimension::Area, factor: 4046.8564224 },
    Unit { names: &["c", "celsius", "\u{b0}c"], label: "\u{b0}C", dimension: Dimension::Temperature, factor: 1.0 },
    Unit { names: &["f", "fahrenheit", "\u{b0}f"], label: "\u{b0}F", dimension: Dimension::Temperature, factor: 1.0 },
    Unit { names: &["k", "kelvin"], label: "K", dimension: Dimension::Temperature, factor: 1.0 },
    Unit {
        names: &["usd", "dollar", "dollars", "dolar", "dolares"],
        label: "USD",
        dimension: Dimension::Currency,
        factor: 1.0,
    },
    Unit { names: &["eur", "euro", "euros"], label: "EUR", dimension: Dimension::Currency, factor: 1.0 / 0.92 },
    Unit { names: &["brl", "real", "reais"], label: "BRL", dimension: Dimension::Currency, factor: 1.0 / 5.2 },
    Unit {
        names: &["gbp", "pound sterling", "libra esterlina"],
        label: "GBP",
        dimension: Dimension::Currency,
        factor: 1.0 / 0.79,
    },
    Unit { names: &["jpy", "yen", "iene"], label: "JPY", dimension: Dimension::Currency, factor: 1.0 / 150.0 },
    Unit { names: &["cad"], label: "CAD", dimension: Dimension::Currency, factor: 1.0 / 1.36 },
    Unit { names: &["aud"], label: "AUD", dimension: Dimension::Currency, factor: 1.0 / 1.52 },
    Unit { names: &["chf"], label: "CHF", dimension: Dimension::Currency, factor: 1.0 / 0.88 },
    Unit { names: &["mxn"], label: "MXN", dimension: Dimension::Currency, factor: 1.0 / 17.0 },
    Unit { names: &["cny", "yuan"], label: "CNY", dimension: Dimension::Currency, factor: 1.0 / 7.2 },
];

fn find_unit(name: &str) -> Option<&'static Unit> {
    let name = strip_accents(name.trim());
    UNITS.iter().find(|unit| unit.names.contains(&name.as_str()))
}

fn strip_accents(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            '\u{e1}' | '\u{e0}' | '\u{e2}' | '\u{e3}' | '\u{e4}' => 'a',
            '\u{e9}' | '\u{ea}' | '\u{e8}' => 'e',
            '\u{ed}' | '\u{ee}' => 'i',
            '\u{f3}' | '\u{f4}' | '\u{f5}' | '\u{f2}' => 'o',
            '\u{fa}' | '\u{fc}' => 'u',
            '\u{e7}' => 'c',
            other => other,
        })
        .collect()
}

fn convert(text: &str) -> Option<CalcResult> {
    let lower = text.to_lowercase();
    let (before, after) = split_conversion(&lower)?;
    let target = find_unit(after)?;
    let (amount_text, source) = split_amount_and_unit(before)?;
    let source = find_unit(source)?;
    if source.dimension != target.dimension {
        return None;
    }
    let amount = {
        let tokens = tokenize(amount_text)?;
        let mut parser = Parser { tokens, position: 0 };
        let value = parser.parse_expression()?.value;
        if parser.position != parser.tokens.len() || !value.is_finite() {
            return None;
        }
        value
    };
    let result = if source.dimension == Dimension::Temperature {
        convert_temperature(amount, source.label, target.label)?
    } else {
        amount * source.factor / target.factor
    };
    let formatted =
        format_number(if source.dimension == Dimension::Currency { (result * 100.0).round() / 100.0 } else { result });
    let note = if source.dimension == Dimension::Currency { " (offline rate, approximate)" } else { "" };
    Some(CalcResult {
        display: format!("{formatted} {}", target.label),
        detail: format!("{} {} ={}", format_number(amount), source.label, note),
        copy: formatted,
    })
}

fn split_conversion(text: &str) -> Option<(&str, &str)> {
    for separator in [" to ", " in ", " para ", " em ", " -> ", " => ", " into "] {
        if let Some(index) = text.find(separator) {
            return Some((&text[..index], &text[index + separator.len()..]));
        }
    }
    None
}

fn split_amount_and_unit(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim_end();
    let boundary = trimmed.rfind(|c: char| c.is_ascii_digit() || c == '.' || c == ')' || c == '%')?;
    let split = boundary + trimmed[boundary..].chars().next()?.len_utf8();
    let (amount, unit) = trimmed.split_at(split);
    let unit = unit.trim();
    if amount.trim().is_empty() || unit.is_empty() {
        return None;
    }
    Some((amount.trim(), unit))
}

fn convert_temperature(value: f64, from: &str, to: &str) -> Option<f64> {
    let kelvin = match from {
        "\u{b0}C" => value + 273.15,
        "\u{b0}F" => (value - 32.0) * 5.0 / 9.0 + 273.15,
        "K" => value,
        _ => return None,
    };
    match to {
        "\u{b0}C" => Some(kelvin - 273.15),
        "\u{b0}F" => Some((kelvin - 273.15) * 9.0 / 5.0 + 32.0),
        "K" => Some(kelvin),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calc(input: &str) -> String {
        evaluate(input).map(|r| r.display).unwrap_or_default()
    }

    #[test]
    fn arithmetic_respects_precedence() {
        assert_eq!(calc("2+3*4"), "14");
        assert_eq!(calc("(2+3)*4"), "20");
        assert_eq!(calc("10/4"), "2.5");
        assert_eq!(calc("2^3^2"), "512");
        assert_eq!(calc("-3+5"), "2");
        assert_eq!(calc("2*-3"), "-6");
    }

    #[test]
    fn percent_adds_relative_to_left_side() {
        assert_eq!(calc("100+10%"), "110");
        assert_eq!(calc("200-25%"), "150");
        assert_eq!(calc("50%*80"), "40");
    }

    #[test]
    fn functions_and_constants() {
        assert_eq!(calc("sqrt(16)+1"), "5");
        assert_eq!(calc("sin(90)+1"), "2");
        assert_eq!(calc("round(2.6)"), "3");
        assert!(calc("pi*2").starts_with("6.28318"));
        assert_eq!(calc("abs(-4)"), "4");
    }

    #[test]
    fn decimal_comma_and_multiplication_sign() {
        assert_eq!(calc("1,5+1"), "2.5");
        assert_eq!(calc("3x4"), "12");
        assert_eq!(calc("6\u{f7}3"), "2");
    }

    #[test]
    fn plain_numbers_and_words_are_not_calculations() {
        assert!(evaluate("42").is_none());
        assert!(evaluate("chrome").is_none());
        assert!(evaluate("").is_none());
        assert!(evaluate("pi").is_none());
    }

    #[test]
    fn invalid_expressions_return_none() {
        assert!(evaluate("2+").is_none());
        assert!(evaluate("1/0").is_none());
        assert!(evaluate("(1+2").is_none());
        assert!(evaluate("sqrt(-1)").is_none());
        assert!(evaluate("2 $ 3").is_none());
    }

    #[test]
    fn length_mass_and_time_conversions() {
        assert_eq!(calc("10 km to mi"), "6.213711922 mi");
        assert_eq!(calc("1 mi in km"), "1.609344 km");
        assert_eq!(calc("2 h to min"), "120 min");
        assert_eq!(calc("5 kg to lb"), "11.02311311 lb");
        assert_eq!(calc("1 gb para mb"), "1024 MB");
    }

    #[test]
    fn temperature_conversion() {
        assert_eq!(calc("100 c to f"), "212 \u{b0}F");
        assert_eq!(calc("32 f to c"), "0 \u{b0}C");
        assert_eq!(calc("0 c in k"), "273.15 K");
    }

    #[test]
    fn currency_uses_offline_rates_and_says_so() {
        let result = evaluate("100 usd to brl").unwrap();
        assert_eq!(result.display, "520 BRL");
        assert!(result.detail.contains("offline"));
        assert_eq!(result.copy, "520");
    }

    #[test]
    fn mismatched_dimensions_are_rejected() {
        assert!(evaluate("5 kg to km").is_none());
        assert!(evaluate("5 foo to bar").is_none());
    }

    #[test]
    fn number_formatting_trims_zeros() {
        assert_eq!(format_number(2.50), "2.5");
        assert_eq!(format_number(1.0 / 3.0), "0.3333333333");
        assert_eq!(format_number(1234567.0), "1234567");
        assert_eq!(format_number(0.0), "0");
    }
}
