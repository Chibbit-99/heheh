use std::f64::consts::{E, PI, TAU};

const MAX_LENGTH: usize = 200;

#[derive(Clone, Copy)]
enum Token<'a> {
    Number(f64),
    Operator(char),
    Name(&'a str),
}

fn constant(name: &str) -> Option<f64> {
    match name {
        "pi" | "π" => Some(PI),
        "e" => Some(E),
        "tau" => Some(TAU),
        _ => None,
    }
}

fn function(name: &str) -> Option<fn(f64) -> f64> {
    let function: fn(f64) -> f64 = match name {
        "sqrt" => f64::sqrt,
        "cbrt" => f64::cbrt,
        "abs" => f64::abs,
        "sin" => f64::sin,
        "cos" => f64::cos,
        "tan" => f64::tan,
        "asin" => f64::asin,
        "acos" => f64::acos,
        "atan" => f64::atan,
        "ln" => f64::ln,
        "log" => f64::log10,
        "exp" => f64::exp,
        "round" => |value| {
            let floor = value.floor();
            if value - floor < 0.5 {
                floor
            } else {
                floor + 1.0
            }
        },
        "floor" => f64::floor,
        "ceil" => f64::ceil,
        _ => return None,
    };
    Some(function)
}

fn digit_count(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

fn number_length(input: &str) -> usize {
    let bytes = input.as_bytes();
    let mut length = digit_count(bytes);
    if bytes.get(length) == Some(&b'.') {
        let decimals = digit_count(&bytes[length + 1..]);
        if decimals != 0 {
            length += 1 + decimals;
        }
    }
    if length != 0 && matches!(bytes.get(length), Some(b'e' | b'E')) {
        let exponent = length
            + if matches!(bytes.get(length + 1), Some(b'+' | b'-')) {
                2
            } else {
                1
            };
        let digits = digit_count(&bytes[exponent..]);
        if digits != 0 {
            length = exponent + digits;
        }
    }
    length
}

fn strip_thousands(input: &str) -> String {
    let bytes = input.as_bytes();
    input
        .char_indices()
        .filter_map(|(index, character)| {
            let separator = character == ','
                && index != 0
                && bytes[index - 1].is_ascii_digit()
                && digit_count(&bytes[index + 1..]) == 3;
            (!separator).then_some(character)
        })
        .collect()
}

fn tokenize(input: &str) -> Option<Vec<Token<'_>>> {
    let mut remaining = input;
    let mut tokens = Vec::new();
    while !remaining.is_empty() {
        remaining = remaining.trim_start();
        let Some(character) = remaining.chars().next() else {
            break;
        };
        let length = number_length(remaining);
        if length != 0 {
            tokens.push(Token::Number(remaining[..length].parse().ok()?));
            remaining = &remaining[length..];
        } else if character.is_ascii_alphabetic() || character == 'π' {
            let length = remaining
                .find(|character: char| !character.is_ascii_alphabetic() && character != 'π')
                .unwrap_or(remaining.len());
            let word = &remaining[..length];
            if word == "x" && matches!(tokens.last(), Some(Token::Number(_) | Token::Operator(')')))
            {
                tokens.push(Token::Operator('*'));
            } else {
                tokens.push(Token::Name(word));
            }
            remaining = &remaining[length..];
        } else if let Some(rest) = remaining.strip_prefix("**") {
            tokens.push(Token::Operator('^'));
            remaining = rest;
        } else {
            let operator = match character {
                '×' | '·' => '*',
                '÷' => '/',
                '−' | '–' => '-',
                '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')' => character,
                _ => return None,
            };
            tokens.push(Token::Operator(operator));
            remaining = &remaining[character.len_utf8()..];
        }
    }
    Some(tokens)
}

struct Parser<'a, 'tokens> {
    remaining: &'tokens [Token<'a>],
}

impl Parser<'_, '_> {
    fn take_operator(&mut self, choices: &str) -> Option<char> {
        match self.remaining.split_first()? {
            (Token::Operator(operator), tail) if choices.contains(*operator) => {
                self.remaining = tail;
                Some(*operator)
            }
            _ => None,
        }
    }

    fn sum(&mut self) -> Option<f64> {
        let mut result = self.product()?;
        while let Some(operator) = self.take_operator("+-") {
            let right = self.product()?;
            result = if operator == '+' {
                result + right
            } else {
                result - right
            };
        }
        Some(result)
    }

    fn product(&mut self) -> Option<f64> {
        let mut result = self.unary()?;
        loop {
            result = match self.take_operator("*/%") {
                Some('*') => result * self.unary()?,
                Some('/') => result / self.unary()?,
                Some('%') => result % self.unary()?,
                None if matches!(
                    self.remaining.first(),
                    Some(Token::Name(_) | Token::Operator('('))
                ) =>
                {
                    result * self.unary()?
                }
                _ => break,
            };
        }
        Some(result)
    }

    fn unary(&mut self) -> Option<f64> {
        match self.take_operator("+-") {
            Some('-') => Some(-self.unary()?),
            Some('+') => self.unary(),
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if self.take_operator("^").is_some() {
            Some(base.powf(self.unary()?))
        } else {
            Some(base)
        }
    }

    fn atom(&mut self) -> Option<f64> {
        let (token, tail) = self.remaining.split_first()?;
        self.remaining = tail;
        match token {
            Token::Number(number) => Some(*number),
            Token::Operator('(') => {
                let value = self.sum()?;
                self.take_operator(")")?;
                Some(value)
            }
            Token::Name(name) => {
                if let Some(value) = constant(name) {
                    return Some(value);
                }
                let function = function(name)?;
                let argument = if matches!(self.remaining.first(), Some(Token::Operator('('))) {
                    self.atom()?
                } else {
                    self.power()?
                };
                Some(function(argument))
            }
            _ => None,
        }
    }
}

pub fn calculate(raw: &str) -> Option<f64> {
    let input = raw.trim();
    let input = input.strip_suffix('=').unwrap_or(input);
    if input.is_empty() || input.encode_utf16().count() > MAX_LENGTH {
        return None;
    }
    let normalized = strip_thousands(input).to_ascii_lowercase();
    let tokens = tokenize(&normalized)?;
    if tokens.len() < 2 || matches!(tokens.as_slice(), [Token::Operator(_), Token::Number(_)]) {
        return None;
    }
    let working = tokens.iter().any(|token| match token {
        Token::Operator(operator) => *operator != '(' && *operator != ')',
        Token::Name(name) => function(name).is_some(),
        Token::Number(_) => false,
    }) || (tokens.iter().any(|token| matches!(token, Token::Number(_)))
        && tokens.iter().any(|token| matches!(token, Token::Name(_))));
    if !working {
        return None;
    }
    let mut parser = Parser { remaining: &tokens };
    let value = parser.sum()?;
    (parser.remaining.is_empty() && !value.is_nan()).then_some(value)
}

pub fn format_calculation(value: f64) -> String {
    if value.is_nan() {
        return "Not a number".into();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "∞"
        } else {
            "-∞"
        }
        .into();
    }
    if value == 0.0 {
        return "0".into();
    }
    if (1e-9..1e15).contains(&value.abs()) {
        let rounded = format!("{value:.11e}")
            .parse::<f64>()
            .expect("finite decimal");
        if rounded.abs() >= 1e-6 {
            return rounded.to_string();
        }
        return trim_scientific(format!("{rounded:.11e}"));
    }
    trim_scientific(format!("{value:.9e}"))
}

fn trim_scientific(scientific: String) -> String {
    let (digits, exponent) = scientific.split_once('e').expect("scientific notation");
    format!(
        "{}e{exponent}",
        digits.trim_end_matches('0').trim_end_matches('.')
    )
}
