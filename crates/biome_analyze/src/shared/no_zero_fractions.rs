/// Controls whether numeric literals ending with a dangling dot, like `1.`,
/// should produce a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DanglingDotBehavior {
    Ignore,
    Diagnose,
}

/// Describes why a numeric literal should be simplified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoZeroFractionsKind {
    DanglingDot,
    ZeroFraction,
}

/// Shared analysis result for `noZeroFractions` rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoZeroFractionsState {
    kind: NoZeroFractionsKind,
    parts: NumberLiteralParts,
}

impl NoZeroFractionsState {
    pub fn kind(self) -> NoZeroFractionsKind {
        self.kind
    }

    pub fn format(self, raw: &str) -> Option<String> {
        self.parts.format(raw)
    }
}

pub fn analyze_number_literal(
    raw: &str,
    dangling_dot_behavior: DanglingDotBehavior,
) -> Option<NoZeroFractionsState> {
    let parts = split_number_literal(raw)?;
    let kind = if parts.fraction(raw).is_empty() {
        if matches!(dangling_dot_behavior, DanglingDotBehavior::Ignore) {
            return None;
        }
        NoZeroFractionsKind::DanglingDot
    } else if parts.trimmed_fraction(raw) != parts.fraction(raw) {
        NoZeroFractionsKind::ZeroFraction
    } else {
        return None;
    };

    Some(NoZeroFractionsState { kind, parts })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NumberLiteralParts {
    dot_index: usize,
    fraction_end: usize,
}

impl NumberLiteralParts {
    fn before<'a>(&self, raw: &'a str) -> &'a str {
        debug_assert!(self.dot_index <= raw.len());
        raw.get(..self.dot_index).unwrap_or("")
    }

    fn fraction<'a>(&self, raw: &'a str) -> &'a str {
        let fraction_start = self.dot_index.saturating_add(1);
        debug_assert!(fraction_start <= self.fraction_end);
        debug_assert!(self.fraction_end <= raw.len());
        raw.get(fraction_start..self.fraction_end).unwrap_or("")
    }

    fn after<'a>(&self, raw: &'a str) -> &'a str {
        debug_assert!(self.fraction_end <= raw.len());
        raw.get(self.fraction_end..).unwrap_or("")
    }

    fn trimmed_fraction<'a>(&self, raw: &'a str) -> &'a str {
        self.fraction(raw).trim_end_matches(['0', '_'])
    }

    fn format(&self, raw: &str) -> Option<String> {
        let trimmed_fraction = self.trimmed_fraction(raw);

        let mut formatted = String::new();
        if self.before(raw).is_empty() && trimmed_fraction.is_empty() {
            formatted.push('0');
        } else {
            formatted.push_str(self.before(raw));
            if !trimmed_fraction.is_empty() {
                formatted.push('.');
                formatted.push_str(trimmed_fraction);
            }
        }
        formatted.push_str(self.after(raw));

        if formatted == raw {
            None
        } else {
            Some(formatted)
        }
    }
}

fn split_number_literal(raw: &str) -> Option<NumberLiteralParts> {
    let dot_index = raw.find('.')?;
    let (_, after_dot) = raw.split_at(dot_index);
    let after_dot = &after_dot[1..];
    let fraction_end = after_dot
        .find(|c: char| !c.is_ascii_digit() && c != '_')
        .unwrap_or(after_dot.len());

    Some(NumberLiteralParts {
        dot_index,
        fraction_end: dot_index + 1 + fraction_end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_literals_without_decimal_point() {
        assert_eq!(
            analyze_number_literal("1", DanglingDotBehavior::Diagnose),
            None
        );
    }

    #[test]
    fn detects_zero_fraction() {
        let state = analyze_number_literal("123.00e2", DanglingDotBehavior::Diagnose).unwrap();
        assert_eq!(state.kind(), NoZeroFractionsKind::ZeroFraction);
        assert_eq!(state.format("123.00e2").as_deref(), Some("123e2"));
    }

    #[test]
    fn detects_dangling_dot_when_enabled() {
        let state = analyze_number_literal("1.", DanglingDotBehavior::Diagnose).unwrap();
        assert_eq!(state.kind(), NoZeroFractionsKind::DanglingDot);
        assert_eq!(state.format("1.").as_deref(), Some("1"));
    }

    #[test]
    fn ignores_dangling_dot_when_disabled() {
        assert_eq!(
            analyze_number_literal("1.", DanglingDotBehavior::Ignore),
            None
        );
    }

    #[test]
    fn normalizes_leading_dot_zero() {
        let state = analyze_number_literal(".0", DanglingDotBehavior::Diagnose).unwrap();
        assert_eq!(state.kind(), NoZeroFractionsKind::ZeroFraction);
        assert_eq!(state.format(".0").as_deref(), Some("0"));
    }
}
