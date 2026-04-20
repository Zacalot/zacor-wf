use zr_wf::args;
use zr_wf::cmd;
use zr_wf::workspace::Workspace;

zacor_package::include_manifest!();

fn main() {
    std::process::exit(zacor_package::protocol(
        "wf",
        |ctx| -> Result<i32, String> {
            let ws = Workspace::from_env()?;
            let (records, exit_code) = match ctx.command() {
                "init" => {
                    let a: args::InitArgs = ctx.args()?;
                    let cwd = std::env::current_dir()
                        .map_err(|e| format!("wf init: failed to get cwd: {e}"))?;
                    (cmd::init::run_with_skills(&cwd, &a.features)?, 0)
                }
                "new" => {
                    let a: args::NewArgs = ctx.args()?;
                    (cmd::new::run(&ws, &a.name)?, 0)
                }
                "status" => {
                    let _a: args::StatusArgs = ctx.args()?;
                    (cmd::status::run(&ws)?, 0)
                }
                "validate" => {
                    let _a: args::ValidateArgs = ctx.args()?;
                    (cmd::validate::run(&ws)?, 0)
                }
                "check" => {
                    let _a: args::CheckArgs = ctx.args()?;
                    cmd::check::run(&ws)?
                }
                "list" => {
                    let a: args::ListArgs = ctx.args()?;
                    (cmd::list::run(&ws, a.topo, a.changes, a.drafts)?, 0)
                }
                "map" => {
                    let a: args::MapArgs = ctx.args()?;
                    (
                        cmd::map::run(&ws, a.path.as_deref(), a.topo.as_deref())?,
                        0,
                    )
                }
                "topo.list" => {
                    let _a: args::TopoListArgs = ctx.args()?;
                    (cmd::topo::list(&ws)?, 0)
                }
                "topo.show" => {
                    let a: args::TopoShowArgs = ctx.args()?;
                    (cmd::topo::show(&ws, &a.name)?, 0)
                }
                "topo.tree" => {
                    let a: args::TopoTreeArgs = ctx.args()?;
                    (cmd::topo::tree(&ws, a.root.as_deref())?, 0)
                }
                "topo.render" => {
                    let a: args::TopoRenderArgs = ctx.args()?;
                    (cmd::topo::render(&ws, a.name.as_deref())?, 0)
                }
                "topo.dump" => {
                    let a: args::TopoDumpArgs = ctx.args()?;
                    let names: Vec<String> = a
                        .names
                        .as_deref()
                        .unwrap_or("")
                        .split_whitespace()
                        .map(|s| s.to_string())
                        .collect();
                    (cmd::topo::dump(&ws, &names)?, 0)
                }
                "diff" => {
                    let a: args::DiffArgs = ctx.args()?;
                    (cmd::diff::run(&ws, &a.change)?, 0)
                }
                "formalize" => {
                    let a: args::FormalizeArgs = ctx.args()?;
                    (cmd::formalize::run(&ws, &a.change, &a.summary)?, 0)
                }
                "reconcile" => {
                    let a: args::ReconcileArgs = ctx.args()?;
                    (cmd::reconcile::run(&ws, &a.change)?, 0)
                }
                "archive" => {
                    let a: args::ArchiveArgs = ctx.args()?;
                    (cmd::archive::run(&ws, &a.change)?, 0)
                }
                "skill" => {
                    let a: args::SkillArgs = ctx.args()?;
                    let templates = zr_wf::skill_templates::all();
                    let body = zacor_package::skills::handle_skill(
                        &a.name,
                        a.skill_args.as_deref(),
                        &templates,
                    )
                    .map_err(|e| format!("wf skill: {e}"))?;
                    (vec![zacor_package::json!({ "body": body })], 0)
                }
                "template" => {
                    let a: args::TemplateArgs = ctx.args()?;
                    let templates = zr_wf::template_serve::all();
                    let name = a.name.unwrap_or_default();
                    let body = zacor_package::skills::handle_template(&name, a.list, &templates)
                        .map_err(|e| format!("wf template: {e}"))?;
                    (vec![zacor_package::json!({ "body": body })], 0)
                }
                other => return Err(format!("wf: unknown command '{other}'")),
            };
            ctx.emit_all(records)?;
            Ok(exit_code)
        },
    ));
}
