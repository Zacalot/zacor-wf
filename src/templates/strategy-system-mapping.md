This is a high-effort exploration pass designed to generate a large amount of architectural context. The goal is not a polished summary — it's a rich structural map with enough detail to understand how the system actually works and where to investigate further.

**Phase 1: Structural scaffold**
1. Check existing memory files for prior exploration results. Build on what's known rather than re-discovering it.
2. Examine root configurations (e.g., `Cargo.toml`, `package.json`, `justfile`) to identify the project's physical and logical boundaries (crates, packages, subsystems).
3. Identify entry points (main binaries, library roots) and the top-level dependency graph.
4. Note cross-cutting concerns: build system, shared config, workspace conventions.

**Phase 2: Delegated exploration**
5. For every major subsystem in scope, launch a `zr-wf-codebase-explorer` agent via the Agent tool (subagent_type: `zr-wf-codebase-explorer`). Construct rich, specific prompts for each investigation — ask for full structural findings, not summaries:

   "Investigate [subsystem] in [path]. Map its boundaries: what it owns, its public surface, what depends on it and what it depends on. Identify core primitives and data flows. Trace dependency direction — what's stable vs volatile. Find where complexity concentrates. Read test files for behavioral contracts. Trace error and failure paths. Report everything you find: types, relationships, code patterns, file manifest, dependency graph, behavioral contracts with evidence, complexity hotspots, and surprises. Do not summarize away detail."

6. **Launch all subsystem agents in parallel as background tasks.** Do not wait for one to complete before launching the next. Use `run_in_background: true` for each agent.
7. While agents run, do your own direct reading of cross-cutting and root-level files: workspace Cargo.toml, justfile, shared config, project-level metadata, and any files that span subsystem boundaries. Read broadly — this is your chance to build context that complements the agent investigations.
8. **Wait for agent notifications.** You will be notified automatically when each agent completes — do NOT use TaskOutput, read agent output files, poll file sizes, use sleep loops, or otherwise try to retrieve agent results early. If you finish your own reading before agents complete, present your Phase 1 scaffold and Phase 2 cross-cutting findings so far, then stop and wait for the notifications.

**Phase 3: Flow identification**
9. From the agent findings and your own reading, identify the 3-5 most important execution or data flows in scope (e.g., "CLI invocation to package execution", "package install lifecycle", "config resolution chain").
10. For each flow, describe its shape: what components it touches, where data is transformed, where control transfers between subsystems.

**Phase 4: Structural map**
11. Present the full structural map. This is the main output — make it rich, not condensed:
   - **Component map**: A dependency-direction diagram showing every major subsystem in scope and how they connect. For each subsystem, state what it owns and what its boundaries are.
   - **Core flows**: The flows identified in Phase 3 — trace them with actual function names, type names, and data transformations at each step.
   - **Subsystem findings**: For each subsystem, present the agent's findings — core primitives, file manifests, internal architecture, behavioral contracts with evidence citations, complexity hotspots, code patterns, surprises. Preserve full detail for behavioral contracts, surprises, and complexity hotspots. For file manifests and type listings, include them fully. For narrative descriptions of well-understood patterns, you may frame concisely rather than repeating verbatim.
   - **Cross-cutting patterns**: Shared conventions, idioms, and architectural patterns that span subsystems. Cite specific file paths where each pattern is observed.
   - **Tensions and surprises**: Anything that doesn't fit, seems inconsistent, or reveals design pressure. Cite evidence.

**Phase 5: Depth targets**
12. Identify areas that need deeper investigation — places where the current exploration was broad but not deep enough, where complexity was noted but not fully understood, or where the agents flagged open questions.
13. For each depth target, provide:
    - Why it's worth investigating (complexity, criticality, many behavioral contracts likely live here)
    - A specific investigation prompt ready to hand to `zr-wf-codebase-explorer`
    - Estimated scope (single module, cross-cutting, etc.)
14. Rank them by priority — what would yield the most architectural understanding per unit of investigation.

**Phase 6: Memory**
15. Update memory files with stable findings — architecture, key patterns, confirmed conventions. Do not save session-specific or speculative information.