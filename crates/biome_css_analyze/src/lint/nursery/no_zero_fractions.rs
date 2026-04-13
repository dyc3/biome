use crate::CssRuleAction;
use biome_analyze::{Ast, FixKind, Rule, RuleDiagnostic, context::RuleContext, declare_lint_rule};
use biome_console::markup;
use biome_css_syntax::{AnyCssDimension, CssNumber, CssSyntaxToken};
use biome_rowan::{BatchMutationExt, TextRange, declare_node_union};
use biome_rule_options::no_zero_fractions::NoZeroFractionsOptions;

declare_lint_rule! {
    /// Disallow CSS number literals with zero fractions or dangling dots.
    ///
    /// CSS treats `1`, `1.0`, and `1.` as the same numeric value.
    /// This rule suggests using the shorter form for consistency and brevity.
    ///
    /// ## Examples
    ///
    /// ### Invalid
    ///
    /// ```css,expect_diagnostic
    /// a { opacity: 1.0; }
    /// ```
    ///
    /// ```css,expect_diagnostic
    /// a { z-index: 1.; }
    /// ```
    ///
    /// ```css,expect_diagnostic
    /// a { width: 10.0px; }
    /// ```
    ///
    /// ### Valid
    ///
    /// ```css
    /// a {
    ///   opacity: 1;
    ///   width: 10px;
    ///   line-height: .5;
    /// }
    /// ```
    pub NoZeroFractions {
        version: "next",
        name: "noZeroFractions",
        language: "css",
        recommended: false,
        fix_kind: FixKind::Safe,
        issue_number: Some("9829"),
    }
}

impl Rule for NoZeroFractions {
    type Query = Ast<AnyCssNumberLike>;
    type State = State;
    type Signals = Option<Self::State>;
    type Options = NoZeroFractionsOptions;

    fn run(ctx: &RuleContext<Self>) -> Self::Signals {
        let token = value_token(ctx.query())?;
        diagnostic_kind(token.text_trimmed(), token.text_trimmed_range())
    }

    fn diagnostic(_: &RuleContext<Self>, state: &Self::State) -> Option<RuleDiagnostic> {
        let message = match state.kind {
            DiagnosticKind::DanglingDot => markup! {
                "This number literal has a dangling dot."
            },
            DiagnosticKind::ZeroFraction => markup! {
                "This number literal has a zero fraction."
            },
        };

        Some(RuleDiagnostic::new(rule_category!(), state.span, message).note(markup! {
            "The fractional part is redundant. It has the same computed value and makes the literal longer than it needs to be."
        }))
    }

    fn action(ctx: &RuleContext<Self>, state: &Self::State) -> Option<CssRuleAction> {
        let token = value_token(ctx.query())?;
        let formatted = state.parts.format(token.text_trimmed())?;
        let new_token = CssSyntaxToken::new_detached(token.kind(), &formatted, [], []);

        let mut mutation = ctx.root().begin();
        mutation.replace_token_transfer_trivia(token.clone(), new_token);

        Some(CssRuleAction::new(
            ctx.metadata().action_category(ctx.category(), ctx.group()),
            ctx.metadata().applicability(),
            match state.kind {
                DiagnosticKind::DanglingDot => markup! { "Remove the dangling dot." }.to_owned(),
                DiagnosticKind::ZeroFraction => {
                    markup! { "Remove the redundant zero fraction." }.to_owned()
                }
            },
            mutation,
        ))
    }
}

declare_node_union! {
    pub AnyCssNumberLike = CssNumber | AnyCssDimension
}

#[derive(Clone, Copy)]
pub enum DiagnosticKind {
    DanglingDot,
    ZeroFraction,
}

#[derive(Clone, Copy)]
pub struct State {
    kind: DiagnosticKind,
    parts: NumberLiteralParts,
    span: TextRange,
}

fn diagnostic_kind(raw: &str, span: TextRange) -> Option<State> {
    let parts = split_number_literal(raw)?;
    let kind = if parts.fraction(raw).is_empty() {
        DiagnosticKind::DanglingDot
    } else if parts.trimmed_fraction(raw) != parts.fraction(raw) {
        DiagnosticKind::ZeroFraction
    } else {
        return None;
    };

    Some(State { kind, parts, span })
}

#[derive(Clone, Copy)]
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

fn value_token(node: &AnyCssNumberLike) -> Option<CssSyntaxToken> {
    match node {
        AnyCssNumberLike::CssNumber(number) => number.value_token().ok(),
        AnyCssNumberLike::AnyCssDimension(dimension) => match dimension {
            AnyCssDimension::CssPercentage(percentage) => percentage.value_token().ok(),
            AnyCssDimension::CssRegularDimension(dimension) => dimension.value_token().ok(),
            AnyCssDimension::CssUnknownDimension(dimension) => dimension.value_token().ok(),
        },
    }
}
