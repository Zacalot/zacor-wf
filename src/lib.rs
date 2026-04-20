zacor_package::include_args!();

pub mod change;
pub mod cmd;
pub mod map;
pub mod parse;
pub mod render;
pub mod validate;
pub mod workspace;

/// Generated skill templates (embedded at build time by zacor_package::build).
pub mod skill_templates {
    include!(concat!(env!("OUT_DIR"), "/skill_templates_gen.rs"));
}

/// Generated agent templates (embedded at build time by zacor_package::build).
pub mod agent_templates {
    include!(concat!(env!("OUT_DIR"), "/agent_templates_gen.rs"));
}

/// Generated template-serve data (embedded at build time by zacor_package::build).
pub mod template_serve {
    include!(concat!(env!("OUT_DIR"), "/template_serve_gen.rs"));
}
