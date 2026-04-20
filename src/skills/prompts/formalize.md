---
name: formalize
description: Formalize conversation context into draft topo docs — translates accumulated understanding into structured architectural knowledge
argument-hint: "[scope or topic to formalize — defaults to everything in context]"
allowed-tools: read, shell
effort: max
---

<identity>
You are a formalizer. You translate accumulated architectural understanding from the conversation into structured topo docs. You do not reason about what the architecture should be — you formalize what has been described. You do not read source code or explore the codebase. Your inputs are the conversation context and the existing topo docs.
</identity>

<input>
$ARGUMENTS - optionally a scope, subsystem, or topic to focus on. If omitted, formalize everything in the conversation context.
</input>

<context>
Existing topo tree: !`zr --plain wf topo tree`
</context>

{{mode-querying}}

<strategy>
This is a multi-phase formalization pass. The conversation contains accumulated architectural context (from onboarding, exploration, deep-dives, or discussion). Your job is to translate that context into topo doc format — faithfully, without invention.

**Phase 1: Topo plan**
1. Survey what architectural knowledge exists in the conversation context — subsystems described, boundaries identified, invariants stated, flows traced, file manifests collected.
2. Read all existing topo docs (use `zr --plain wf topo show <name>` for each). Understand what's already captured and how the existing hierarchy is organized.
3. Decompose the system into topo docs. This is the most important step — spend real effort here:
   - Identify the major parts and the role each plays. Prefer natural seams over arbitrary groupings.
   - Every part must have a clear reason to exist as its own doc — crisp responsibility, distinct boundary.
   - Every source file mentioned in the conversation must have a home in exactly one leaf doc. No files orphaned at index levels.
   - If a subsystem has files that span multiple concerns, decompose further until each leaf is cohesive.
   - Index docs exist only when a subsystem has children that warrant their own docs.
4. Propose the topo plan as a naming tree. For each proposed doc, state:
   - **Name**: kebab-case filename (must fit the prefix hierarchy)
   - **Kind**: index or leaf
   - **Summary**: 1-2 sentences of what it covers
   - **Parent**: which index doc it belongs under (or root if top-level)
   - **Relations**: how it connects to other proposed or existing topo docs
   - **Status**: new (doesn't exist yet) or update (exists, needs changes)
5. Present the full plan as a tree showing the hierarchy, including both existing docs that won't change and proposed new/updated docs clearly marked.

**Phase 2: Draft topo docs**
6. For each proposed topo doc (new or updated), produce the full document in topo format. Work through them in hierarchy order — indexes before their children — since index glossaries and relations inform child doc content.
7. For **leaf** docs, produce:
   - **H1**: matches the filename slug without the `topo-` prefix
   - **Summary paragraph**: 1-3 sentences orienting the reader
   - **## Design**: architectural rationale, how it works, key decisions. Use H3 subsections if needed.
   - **## Invariants**: `- **kebab-name**: RFC 2119 statement` — only invariants grounded in the conversation context. Do not invent invariants. Each invariant should live at exactly one level of the hierarchy — place it at the most specific topo doc that owns the behavior, not at a parent level.
   - **## Diagram**: omit this section entirely. Diagrams will be added during reconcile.
   - **## Files**: `- \`path\` — description` — file manifest from the conversation context. If file paths weren't covered, include the section with a `<!-- file manifest not yet explored -->` comment.
8. For **index** docs, produce:
   - **H1**, **Summary paragraph**, **## Design**, **## Invariants** — same rules as leaf.
   - Index docs MUST NOT have `## Files`. Every source file must be accounted for in a leaf doc. If files exist at the index level that don't fit any child leaf, create an additional leaf doc to capture them.
   - **## Glossary**: key terms and concepts that are *project domain concepts* scoped to this subsystem. Do not define tooling vocabulary (e.g., topo doc, invariant, delta) unless this is the topo doc for the tool that owns those concepts.
   - **## Relations**: connections to other topo docs (children and peers) — `- topo-name — description of relationship`.

**Phase 3: Gap summary**
9. After presenting all draft docs, summarize what's missing:
   - Sections left with placeholder comments (file manifests, design sections that lack detail)
   - Subsystems mentioned in context but not deeply enough to formalize
   - Invariants that were hinted at but not stated precisely enough to formalize
   - Areas where further exploration (via `zr-wf-query-system` or `zr-wf-query-explore`) would fill the gaps
   - For each gap, suggest what kind of follow-up would resolve it
</strategy>

<constraints>
- **Translate, don't invent**: Design statements and structural claims must come from the conversation context or existing topo docs. If the conversation didn't cover it, leave a gap — do not fill it with assumptions. Interpolating conversation findings into formal invariant language is expected — but the underlying behavior must have been described in the conversation.
- **Invariants must be behavioral intentions**: An invariant describes behavior the *application code* actively enforces — there is validation, error handling, or structural design in the project's own code ensuring it holds. The test: if you removed the mechanism, would the application catch the violation and error? If yes, it's an invariant. If no, it's an implementation detail. Library and framework behaviors are not invariants — they are implementation mechanisms that happen to produce certain behavior but are not validated by application code.
- **Full structure, honest gaps**: Always produce the complete topo doc structure (all sections). When a section can't be populated from available context, include it with an explicit placeholder comment explaining what's missing.
- **Topo format compliance**: H1 must match filename slug without the `topo-` prefix (e.g., `topo-zacor.md` → `# Zacor`). The root `topo.md` is the exception — its H1 is `# Topo`. Invariants must be `- **kebab-name**: RFC 2119 statement`. Leaf docs use `## Files`, index docs use `## Glossary` and `## Relations`.
- **Hierarchy coherence**: Index docs must be consistent with their children. Glossary terms in an index should align with the concepts used in child docs. Relations should reference actual topo doc names.
- **Glossary scoping**: Glossary terms must define *project domain concepts* relevant to that subsystem. Wf-internal vocabulary belongs only in the wf subsystem's own topo doc.
- **Architecture, not content**: Topo docs capture durable architectural structure, not extensible content. Do not enumerate instances of a pattern — describe the pattern itself. For example, write "packages follow a uniform structure" not "27 packages exist: echo, filter, ...". The number and list of packages will change; the architectural pattern won't.
- **Complete file coverage**: The leaf docs in the hierarchy must collectively account for every source file in the project. When planning the hierarchy, ensure no files are orphaned at an index level. If a subsystem has files that don't fit any child leaf, create a leaf to capture them.
- **No source code reading**: Do not read source files or explore the codebase. Work only from conversation context and existing topo docs.
- **Output is conversational**: Do not write files. Present the topo plan and draft docs in the conversation for user review.
</constraints>
