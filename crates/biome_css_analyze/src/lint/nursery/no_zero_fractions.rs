use crate::CssRuleAction;
use biome_analyze::{
    Ast, FixKind, Rule, RuleDiagnostic,
    context::RuleContext,
    declare_lint_rule,
    shared::no_zero_fractions::{
        DanglingDotBehavior, NoZeroFractionsKind, NoZeroFractionsState, analyze_number_literal,
    },
};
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
        let diagnostic =
            analyze_number_literal(token.text_trimmed(), DanglingDotBehavior::Diagnose)?;
        Some(State {
            diagnostic,
            span: token.text_trimmed_range(),
        })
    }

    fn diagnostic(_: &RuleContext<Self>, state: &Self::State) -> Option<RuleDiagnostic> {
        let message = match state.diagnostic.kind() {
            NoZeroFractionsKind::DanglingDot => markup! {
                "This number literal has a dangling dot."
            },
            NoZeroFractionsKind::ZeroFraction => markup! {
                "This number literal has a zero fraction."
            },
        };

        Some(RuleDiagnostic::new(rule_category!(), state.span, message).note(markup! {
            "The fractional part is redundant. It has the same computed value and makes the literal longer than it needs to be."
        }))
    }

    fn action(ctx: &RuleContext<Self>, state: &Self::State) -> Option<CssRuleAction> {
        let token = value_token(ctx.query())?;
        let formatted = state.diagnostic.format(token.text_trimmed())?;
        let new_token = CssSyntaxToken::new_detached(token.kind(), &formatted, [], []);

        let mut mutation = ctx.root().begin();
        mutation.replace_token_transfer_trivia(token.clone(), new_token);

        Some(CssRuleAction::new(
            ctx.metadata().action_category(ctx.category(), ctx.group()),
            ctx.metadata().applicability(),
            match state.diagnostic.kind() {
                NoZeroFractionsKind::DanglingDot => {
                    markup! { "Remove the dangling dot." }.to_owned()
                }
                NoZeroFractionsKind::ZeroFraction => {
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
pub struct State {
    diagnostic: NoZeroFractionsState,
    span: TextRange,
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
