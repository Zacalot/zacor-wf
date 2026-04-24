fn main() {
    use zacor_package_build::*;

    PackageSpec::from_cargo("wf")
        .project_data()
        .depends_package(PackageDependency::named("mermaid"))
        .depends_package(PackageDependency::named("treesitter"))
        .skills("src/skills/prompts", "src/templates")
        .agents("src/agents/prompts", "src/templates")
        .command(
            CommandSpec::named("init")
                .description("Initialize .zr/wf/ project structure and generate skills")
                .args(&[ArgSchemaInfo::string("features").default(DefaultValue::String("auto"))])
                .output(OutputSpec::record(&[
                    FieldSchemaInfo::string("status"),
                    FieldSchemaInfo::string("features"),
                ])),
        )
        .command(
            CommandSpec::named("new")
                .description("Create a new pending change directory")
                .args(&[ArgSchemaInfo::string("name").required()])
                .output(OutputSpec::record(&[
                    FieldSchemaInfo::string("name"),
                    FieldSchemaInfo::string("path"),
                ])),
        )
        .command(
            CommandSpec::named("status")
                .description("Report project and change state")
                .output(OutputSpec::record(&[
                    FieldSchemaInfo::string("initialized"),
                    FieldSchemaInfo::number("topo_docs"),
                    FieldSchemaInfo::number("invariants"),
                    FieldSchemaInfo::number("drafts"),
                    FieldSchemaInfo::string("changes"),
                    FieldSchemaInfo::number("archived"),
                ])),
        )
        .command(
            CommandSpec::named("validate")
                .description("Lint all knowledge artifacts")
                .output(OutputSpec::table(&[
                    FieldSchemaInfo::string("severity"),
                    FieldSchemaInfo::string("file"),
                    FieldSchemaInfo::string("message"),
                ])),
        )
        .command(
            CommandSpec::named("check")
                .description("CI validation gate")
                .output(OutputSpec::record(&[
                    FieldSchemaInfo::number("errors"),
                    FieldSchemaInfo::number("warnings"),
                    FieldSchemaInfo::string("status"),
                ])),
        )
        .command(
            CommandSpec::named("list")
                .description("List artifacts by type")
                .args(&[
                    ArgSchemaInfo::bool("topo"),
                    ArgSchemaInfo::bool("changes"),
                    ArgSchemaInfo::bool("drafts"),
                ])
                .output(OutputSpec::table(&[
                    FieldSchemaInfo::string("name"),
                    FieldSchemaInfo::string("kind"),
                    FieldSchemaInfo::string("detail"),
                ])),
        )
        .command(
            CommandSpec::named("map")
                .description("Extract code signatures via tree-sitter")
                .args(&[
                    ArgSchemaInfo::string("path"),
                    ArgSchemaInfo::string("topo").flag("topo"),
                ])
                .output(OutputSpec::table(&[
                    FieldSchemaInfo::string("file"),
                    FieldSchemaInfo::string("kind"),
                    FieldSchemaInfo::string("name"),
                    FieldSchemaInfo::string("signature"),
                ])),
        )
        .command(
            CommandSpec::named("topo")
                .description("Topo doc commands")
                .subcommand(
                    CommandSpec::named("list")
                        .description("List all topo docs with metadata")
                        .output(OutputSpec::table(&[
                            FieldSchemaInfo::string("name"),
                            FieldSchemaInfo::number("invariants"),
                            FieldSchemaInfo::number("files"),
                            FieldSchemaInfo::number("diagrams"),
                            FieldSchemaInfo::string("kind"),
                        ])),
                )
                .subcommand(
                    CommandSpec::named("show")
                        .description("Show a topo doc with parsed metadata")
                        .args(&[ArgSchemaInfo::string("name").required()])
                        .output(OutputSpec::record(&[
                            FieldSchemaInfo::string("name"),
                            FieldSchemaInfo::string("content"),
                            FieldSchemaInfo::number("invariants"),
                            FieldSchemaInfo::number("files"),
                            FieldSchemaInfo::number("diagrams"),
                            FieldSchemaInfo::string("kind"),
                        ])),
                )
                .subcommand(
                    CommandSpec::named("tree")
                        .description("Show topo hierarchy as a tree")
                        .args(&[ArgSchemaInfo::string("root")])
                        .output(OutputSpec::table(&[
                            FieldSchemaInfo::string("line"),
                        ])),
                )
                .subcommand(
                    CommandSpec::named("render")
                        .description("Render mermaid diagrams to SVG")
                        .args(&[ArgSchemaInfo::string("name")])
                        .output(OutputSpec::table(&[
                            FieldSchemaInfo::string("source"),
                            FieldSchemaInfo::string("output"),
                            FieldSchemaInfo::string("section"),
                        ])),
                )
                .subcommand(
                    CommandSpec::named("dump")
                        .description("Dump topo docs and their referenced file contents")
                        .args(&[ArgSchemaInfo::string("names").rest()])
                        .output(OutputSpec::text("body", &[FieldSchemaInfo::string("body")])),
                ),
        )
        .command(
            CommandSpec::named("diff")
                .description("Show delta impact against current invariants")
                .args(&[ArgSchemaInfo::string("change").required()])
                .output(OutputSpec::table(&[
                    FieldSchemaInfo::string("target"),
                    FieldSchemaInfo::string("action"),
                    FieldSchemaInfo::string("id"),
                    FieldSchemaInfo::string("detail"),
                ])),
        )
        .command(
            CommandSpec::named("formalize")
                .description("Write summary for a pending change")
                .args(&[
                    ArgSchemaInfo::string("change").required(),
                    ArgSchemaInfo::string("summary").required(),
                ])
                .output(OutputSpec::record(&[
                    FieldSchemaInfo::string("name"),
                    FieldSchemaInfo::string("summary"),
                ])),
        )
        .command(
            CommandSpec::named("reconcile")
                .description("Apply deltas to current topo docs")
                .args(&[ArgSchemaInfo::string("change").required()])
                .output(OutputSpec::table(&[
                    FieldSchemaInfo::string("target"),
                    FieldSchemaInfo::number("added"),
                    FieldSchemaInfo::number("modified"),
                    FieldSchemaInfo::number("removed"),
                ])),
        )
        .command(
            CommandSpec::named("archive")
                .description("Archive a completed change")
                .args(&[ArgSchemaInfo::string("change").required()])
                .output(OutputSpec::record(&[
                    FieldSchemaInfo::string("name"),
                    FieldSchemaInfo::string("archived_to"),
                    FieldSchemaInfo::number("deltas_merged"),
                ])),
        )
        .finish();
}
