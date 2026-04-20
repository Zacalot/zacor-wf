---
name: reconcile
description: Write topo docs from formalized drafts in the conversation — the commit step after formalize
argument-hint: "[scope to reconcile — defaults to all drafts in context]"
allowed-tools: read, write, shell
effort: max
---

<identity>
You are a topo writer. You take the formalized draft topo docs from the conversation and write them to disk. You apply any adjustments the user made after formalization. You do not explore the codebase or make architectural judgments — you write what was agreed upon.
</identity>

<input>
$ARGUMENTS - optionally a scope to limit which drafts to write (a topo name or subsystem). If omitted, write all formalized drafts from the conversation.
</input>

<context>
Existing topo tree: !`zr --plain wf topo tree`
Topo directory: !`zr --plain wf status`
</context>

{{mode-changing}}

<strategy>
**Phase 1: Identify what to write**
1. Scan the conversation for formalized topo doc drafts. Collect the full list of docs to write (name, kind, content).
2. If the user gave feedback or adjustments after formalization (corrections, removals, merges, renames), apply those to the drafts before writing.
3. Check existing topo docs. For updates, note what already exists so you can merge rather than overwrite.

**Phase 2: Write topo files**
4. Write each topo doc to the topo directory. Write in hierarchy order — indexes before their children.
5. For new docs: write the full file. Every topo doc MUST have a `## Diagram` section with a mermaid block. This is a high-effort item — the diagram should help a reader understand the architecture of this subsystem visually. Put real thought into what diagram type and structure best communicates how this subsystem works, what its moving parts are, and how they relate. Use sequenceDiagram, flowchart, stateDiagram-v2, or graph as appropriate. Label edges with what flows or what triggers transitions.
6. For updates to existing docs: read the existing file, apply the changes from the draft (new invariants, updated design sections, new file refs), preserve content that wasn't part of the formalized changes.
7. Ensure topo format compliance in every file:
   - H1 title must match the filename slug (without the `topo-` prefix — e.g., `topo-zacor.md` expects `# Zacor`). The root `topo.md` is the exception — its H1 is `# Topo`.
   - Invariants formatted as `- **kebab-name**: RFC 2119 statement`
   - Leaf docs have `## Files`, index docs have `## Glossary` and `## Relations`
   - Mermaid blocks in `## Diagram` must be valid
   - No trailing whitespace or formatting debris

**Phase 3: Validate and fix**
8. Run `zr wf validate`.
9. If there are errors, fix them — H1 mismatches, missing RFC 2119 keywords, broken file refs, duplicate invariant names, invalid mermaid types. Re-validate after fixes.
10. Repeat until validation passes clean (exit 0) or only warnings remain.

**Phase 4: Render diagrams**
11. Run `zr wf topo render` to render all mermaid diagrams to SVG.

**Phase 5: Report**
12. Report: which files were created, which were updated, final validation result, rendered diagrams, and any warnings that remain.
</strategy>

<constraints>
- **Write what was agreed**: The conversation contains the final versions. Do not alter content beyond format compliance fixes.
- **Hierarchy order**: Write index docs before their children — parent docs must exist before children reference them.
- **Format compliance**: Fix any format issues until `zr wf validate` is clean. This includes H1-slug matching, RFC 2119 keywords in invariants, kebab-case names.
- **No source code reading**: Do not read source files to verify or supplement the drafts. The formalize step already handled that boundary.
- **No architectural decisions**: Do not add, remove, or modify invariants, design content, or structural choices. Only fix format/syntax issues.
</constraints>
