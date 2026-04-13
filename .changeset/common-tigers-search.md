---
"@biomejs/biome": patch
---

Added JSON support for [`noZeroFractions`](https://biomejs.dev/linter/rules/no-zero-fractions/). The rule now flags JSON numbers like `1.0` and `123.00e20` and can simplify them to shorter equivalents.
