# Reframe a feature request

Reframing restates a feature request in the terms experts use before the contract is written, so its scenarios include the cases those terms bring with them and the agent can find prior work by name.

## When to reframe

Reframe every new feature request by default. Bug fixes (`aep --skill bug-fix`), refactoring, documentation, platform work, and research skip it by default. Skip it as well when the person asks to. When you skip, say so in one line, for example "Skipping reframe: this is a bug fix."

## 1. Confirm the intent

Work from the project's own files, records and the request as written. A summary of them is a weaker starting point.

Restate the request in one or two sentences, in the person's words: the outcome they want, who it serves, and what they would observe when it works. Ask the person to confirm or correct it, and wait for the answer before reframing, also when the run is otherwise unattended. Records, feedback and earlier decisions help write the restatement; the person's confirmation is still the step that settles it. Write the confirmed restatement into the design draft. Expert vocabulary applied to a misread request makes the wrong problem sound well understood.

## 2. Choose the problem

A request often fits more than one known problem. When it does, list two or three candidates. For each, give the term that names it and the observation that separates it from the others. Pick the most likely candidate, and give the evidence from the project for the choice.

## 3. Teach the terms

Give 8 to 12 terms, ranked by how much each would change what gets built, most consequential first. For each term:

- what it means, in one plain sentence;
- which part of the request it names;
- one real project, paper, standard or system that uses it in this sense, with a link or path;
- what it lets the person ask an agent for that they could not ask for before.

## 4. Borrow from neighbouring fields

Name two or three other fields that met the same structure of problem under other names. For each, say what transfers, where the comparison stops holding, and which further terms it contributes.

## 5. Name what was left out

List the concerns the request did not mention that the field treats as essential: failure cases, limits, operating costs, people affected. These often become the contract's failure scenarios.

## 6. Rewrite the request

Rewrite the request in the new terms and place it next to the original. The rewrite becomes the basis of the change's description and the source of its BDD scenarios (`aep --skill design --ref bdd`). Accept it with the change through `aep change accept <id> --by <actor>`; the rewrite needs no separate approval.

## Sources and records

Open every source before citing it and check that it uses the term in that sense. Project files, ADRs and installed documentation are sources too, which matters when the web is out of reach. Drop a citation that cannot be confirmed, and say so when none could be.

Keep the restatement, the chosen framing and the candidates that were set aside in the design draft under `docs/design/`, honoring configured stores. When choosing between framings is itself a trade-off the person settles, record it with `aep decision new --file <file>`.

## Source

Adapted from the `reframe` skill of pstack (github.com/cursor/plugins, `harness/pstack/claude-code/skills/reframe/SKILL.md`, commit `eae858f`; license at `harness/pstack/claude-code/LICENSE`). Steps 2 to 6 follow its order and paraphrase its wording, as do starting from the project's own files and checking every citation. AEP's changes: confirming the intent with the person before reframing, the hand-off into the change contract and its records, and use by default for every new feature request, where the source runs only when invoked. The source is distributed under this license:

```text
MIT License

Copyright (c) 2026 Lauren Tan

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
