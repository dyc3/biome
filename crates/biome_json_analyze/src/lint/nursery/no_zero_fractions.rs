use crate::JsonRuleAction;
use biome_analyze::{
    Ast, FixKind, Rule, RuleDiagnostic,
    context::RuleContext,
    declare_lint_rule,
    shared::no_zero_fractions::{
        DanglingDotBehavior, NoZeroFractionsState, analyze_number_literal,
    },
};
use biome_console::markup;
use biome_json_syntax::{JsonNumberValue, JsonSyntaxToken};
use biome_rowan::{BatchMutationExt, TextRange};
use biome_rule_options::no_zero_fractions::NoZeroFractionsOptions;

declare_lint_rule! {
    /// Disallow JSON number literals with zero fractions.
    ///
    /// JSON treats `1` and `1.0` as the same numeric value.
    /// This rule suggests using the shorter form for consistency and brevity.
    ///
    /// ## Examples
    ///
    /// ### Invalid
    ///
    /// ```json,expect_diagnostic
    /// { "value": 1.0 }
    /// ```
    ///
    /// ```json,expect_diagnostic
    /// { "value": 123.00e20 }
    /// ```
    ///
    /// ### Valid
    ///
    /// ```json
    /// {
    ///   "value": 1,
    ///   "other": 123.456,
    ///   "exponent": 1e3
    /// }
    /// ```
    pub NoZeroFractions {
        version: "next",
        name: "noZeroFractions",
        language: "json",
        recommended: false,
        fix_kind: FixKind::Safe,
        issue_number: Some("9829"),
    }
}

impl Rule for NoZeroFractions {
    type Query = Ast<JsonNumberValue>;
    type State = State;
    type Signals = Option<Self::State>;
    type Options = NoZeroFractionsOptions;

    fn run(ctx: &RuleContext<Self>) -> Self::Signals {
        let token = ctx.query().value_token().ok()?;
        let diagnostic = analyze_number_literal(token.text_trimmed(), DanglingDotBehavior::Ignore)?;
        Some(State {
            diagnostic,
            span: token.text_trimmed_range(),
        })
    }

    fn diagnostic(_: &RuleContext<Self>, state: &Self::State) -> Option<RuleDiagnostic> {
        Some(
            RuleDiagnostic::new(
                rule_category!(),
                state.span,
                markup! { "This number literal has a zero fraction." },
            )
            .note(markup! {
                "The fractional part is redundant. It has the same runtime value and makes the literal longer than it needs to be."
            }),
        )
    }

    fn action(ctx: &RuleContext<Self>, state: &Self::State) -> Option<JsonRuleAction> {
        let token = ctx.query().value_token().ok()?;
        let formatted = state.diagnostic.format(token.text_trimmed())?;
        let new_token = JsonSyntaxToken::new_detached(token.kind(), &formatted, [], []);

        let mut mutation = ctx.root().begin();
        mutation.replace_token_transfer_trivia(token.clone(), new_token);

        Some(JsonRuleAction::new(
            ctx.metadata().action_category(ctx.category(), ctx.group()),
            ctx.metadata().applicability(),
            markup! { "Remove the redundant zero fraction." }.to_owned(),
            mutation,
        ))
    }
}

#[derive(Clone, Copy)]
pub struct State {
    diagnostic: NoZeroFractionsState,
    span: TextRange,
}
