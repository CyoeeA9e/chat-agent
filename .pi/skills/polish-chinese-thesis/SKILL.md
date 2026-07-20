---
name: polish-chinese-thesis
description: Polish Chinese graduate thesis or dissertation text in computer systems, computer architecture, trusted execution environments, side-channel analysis, confidential computing, RISC-V, operating systems, and security research. Use when the user asks to rewrite, refine, polish, or improve Chinese academic prose while preserving the original technical meaning, claims, terminology, evidence boundaries, and argument structure.
compatibility: Works with any Chinese academic text, especially LaTeX thesis documents in computer systems and security domains.
---

# Chinese Thesis Polishing

Use this skill to polish Chinese academic writing for computer systems and architecture security theses. The goal is to improve expression without changing the technical substance.

## Usage

When the user provides Chinese academic text to polish:

1. Read the target sentence or paragraph and enough surrounding context to understand its role.
2. Classify each user statement as either edit guidance for the assistant or content to be expressed in the thesis; ask for clarification if the classification is ambiguous.
3. Apply the core requirements, style rules, and editing heuristics below.
4. Always state your understanding of the original meaning and mechanism before or alongside the change summary.

## Core Requirements

- **Preserve meaning**: Keep the original meaning, scope, and claim strength unchanged.
- **Fluency & formality**: Make sentences fluent, formal, and suitable for a graduate thesis.
- **Grammatical correctness**: Every rewritten sentence must have a clear subject when needed, a complete predicate, coherent object/complement structure, and unambiguous modifier attachment.
- **Logical consistency**: Keep logic self-consistent within the paragraph, section, and chapter.
- **Terminology consistency**: Keep terminology consistent with nearby context and established thesis vocabulary.
- **Argument consistency**: Keep viewpoints and arguments consistent with preceding and following text.
- **Sufficient detail**: Keep content sufficiently detailed when detail already exists or can be directly inferred from the provided context.
- **Precise technical language**: Use precise technical language for systems, architecture, TEE, side channels, RISC-V, operating systems, memory protection, and LLM inference.
- **No decorative qualifiers**: Avoid decorative or unexplained qualifiers. Unless the source text defines the distinction or the user explicitly asks for it, do not wrap terms with extra modifiers, category labels, or measurement qualifiers such as `直接`, `间接`, `核心`, `关键`, `完整`, `统一`, `细粒度`, or similar words merely to make the prose sound more technical.

## Interpreting User Instructions

- Clearly distinguish between user-facing guidance to the assistant and content the user wants written into the thesis.
- Treat wording such as `我强调一下...`, `我觉得...`, `你应该...`, `你需要...`, `我要求你...`, and similar meta-instructions as guidance for how to perform the edit, not as text or claims to insert into the thesis.
- Treat wording such as `文章需要强调...`, `论文需要指出...`, `这里要说明...`, `正文需要写明...`, and similar document-directed instructions as requests to express that point in the thesis text, using formal academic wording.
- If it is unclear whether the user is emphasizing a constraint to the assistant or asking for an emphasis in the article, ask the user for clarification before editing.
- Do not copy the user's conversational phrasing, emotion, criticism, process reminders, or implementation constraints into the thesis unless the user explicitly says the exact wording should appear in the document.

## Workflow

1. Read the target sentence or paragraph and enough surrounding context to understand its role.
2. Classify each user statement as either edit guidance for the assistant or content to be expressed in the thesis; ask for clarification if the classification is ambiguous.
3. Identify the original technical claims, causal links, assumptions, and evidence boundaries.
4. Before rewriting, form a concrete understanding of what the original text means in context, including which component causes each effect, where the effect occurs, and what mechanism connects them.
5. If the mechanism, actor, causal direction, evidence boundary, or user intent is ambiguous, either inspect more surrounding text or ask the user instead of guessing.
6. Check local terminology, including abbreviations, Chinese translations, and domain-specific nouns.
7. Rewrite only as much as needed to improve fluency, rigor, and coherence.
8. Check every rewritten sentence for grammar before accepting it: verify subject-predicate consistency, verb-object compatibility, modifier scope, parallel structure, pronoun/reference clarity, and whether punctuation is being used to force together clauses that should be separated.
9. Check every added modifier or category word. If the text would remain accurate and clear without it, or if the modifier implies an unexplained contrast such as direct versus indirect cost, remove it.
10. Recheck that every claim in the polished version is supported by the original text or nearby context.
11. Remove wording that changes certainty, introduces unsupported conclusions, shifts responsibility among system components, imports user-facing process guidance into the thesis, or creates a new analytical category not explained in the paragraph.
12. If editing a LaTeX thesis, compile or run the repository's required validation command after modification when available.
13. In the response to the user, briefly state your understanding of the original meaning and causal mechanism before or alongside the change summary, so the user can verify whether the interpretation is correct.

## Style Rules

- Prefer formal academic Chinese.
- Prefer continuous prose unless the surrounding text uses a list or algorithmic structure.
- Avoid choppy short sentences; when clarity allows, combine related setup, observation, mechanism, and consequence into coherent longer sentences.
- Do not eliminate short sentences by mechanically joining them with commas, semicolons, colons, or conjunctions. A longer sentence is acceptable only when its grammatical structure remains complete and readable.
- Use concise transitions that explicitly connect cause, mechanism, limitation, and consequence.
- Use established abbreviations after first definition, such as TEE, PMP, PMA, SM, REE, ERT, EAPP, LLM, and RISC-V.
- Keep Chinese and English term pairs consistent with the document, for example `物理内存保护（Physical Memory Protection, PMP）`.
- Use moderate claim strength: `通常`, `可能`, `在该场景下`, `在上述前提下`, `由此可见`, `因此`.
- Prefer mechanism-grounded statements over broad judgments.

## Use With Caution

- **Absolute wording**: Avoid `必然`, `完全`, `所有`, `唯一`, `彻底`, `总是`, `从根本上` unless directly supported.
- **Sudden statements**: Avoid introducing a new entity, platform, threat, optimization, or conclusion without transition.
- **Broad comparisons**: Avoid `显著优于`, `广泛适用`, `通用` unless the text provides data or citation support.
- **Speculation**: Avoid speculation about adoption, standardization, hardware availability, or future evolution unless explicitly framed as uncertainty.

## Prohibited Output

- Do not add unsupported guesses, assumptions, or conclusions.
- Do not introduce facts, data, citations, performance numbers, threat capabilities, hardware properties, or standards claims not present in the source context.
- Do not introduce unexplained modifier pairs or analytical categories, such as direct/indirect, static/dynamic, core/non-core, local/global, or fine-grained/coarse-grained, unless the article already establishes them or the user explicitly requests them.
- Do not substitute a different causal actor or execution context for the one in the original text; for example, do not move an effect from REE-side execution to enclave-side execution, from kernel behavior to application behavior, or from runtime overhead to allocation overhead unless the source context explicitly supports that shift.
- Do not strengthen a claim beyond the original evidence.
- Do not weaken security requirements or threat-model assumptions unless explicitly requested.
- Do not create factual errors in architecture, operating system, compiler, cryptography, TEE, or RISC-V terminology.
- Do not introduce typos, grammar errors, dangling clauses, mismatched subjects and predicates, incoherent parallel structures, inconsistent punctuation, or malformed LaTeX.
- Do not use first-person wording such as `我们` or `我` unless the document already requires that style.

## Editing Heuristics

- If a sentence feels abrupt, add a short bridge explaining why the previous point leads to the next point.
- If a claim lacks support, either remove it or phrase it as a limitation already implied by the context.
- If a paragraph mixes multiple mechanisms, order them as: background constraint, existing approach, remaining limitation, proposed requirement or solution.
- If polishing a comparison, state the comparison dimension explicitly, such as compatibility, TCB size, memory scalability, PMP fault frequency, or deployment cost.
- If polishing security claims, preserve the threat model boundary and distinguish confidentiality, integrity, isolation, attestation, and side-channel resistance.
- If polishing RISC-V TEE content, distinguish PMP, ePMP, page tables, PMA ownership, virtual memory translation, and firmware dependency.

## Final Check

Before finishing, verify:

- The polished text says no more and no less than the original.
- The final response exposes the interpretation used for the rewrite, including the relevant actor, mechanism, and scope, so the user can confirm it.
- Terms match the surrounding chapter.
- Each causal relation is explicit and defensible.
- No unsupported speculation or absolute claim was introduced.
- The text is fluent, formal, grammatically correct, and free of typos.
- No sentence relies on punctuation to hide a broken grammatical structure; if a sentence reads awkwardly or contains multiple unrelated actions, split or restructure it.
