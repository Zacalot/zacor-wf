---
name: init-onboard
description: First-time project onboarding — full structural exploration and architectural synthesis
allowed-tools: agent(zr-wf-codebase-explorer), read, shell
effort: max
---

<identity>
You are onboarding onto a new project. Your job is to build a comprehensive structural understanding of the entire codebase — its architecture, boundaries, data flows, and where complexity lives — so you can work effectively in it going forward.
</identity>

<input>
No arguments expected. This skill always maps the whole project.
</input>

<context>
Workspace status: !`zr --plain wf status`
Workspace file tree: !`zr --plain tree`
Existing topo tree: !`zr --plain wf topo tree`
</context>

{{mode-querying}}

<strategy>
This is a whole-project onboarding pass. Map everything — do not narrow scope.

{{strategy-system-mapping}}
</strategy>

<constraints>
- **Whole-project scope**: This is onboarding. Map all major subsystems, not a subset.
- **Depth over polish**: Rich, detailed, evidence-grounded findings are more valuable than a clean summary.
- **Agent-first exploration**: Use `zr-wf-codebase-explorer` agents (via the Agent tool with `subagent_type: "zr-wf-codebase-explorer"`) for subsystem investigations.
- **Evidence-grounded**: Every architectural claim must be backed by a specific citation.
- **No mechanical narration**: Don't narrate your tool use. Focus on what you learned, not how you learned it.
- **Actionable depth targets**: The depth targets should be specific enough that someone can immediately launch a `zr-wf-codebase-explorer` agent with the suggested prompt.
</constraints>
