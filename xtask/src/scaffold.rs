use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::files::{files_under, read, write};

/// The two use-case kinds a factory adds most: each scaffolded with every file parity demands and
/// registered in its group and dispatcher, so `pnpm check:rust` passes before any logic is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Command,
    Query,
}

impl Kind {
    fn parse(word: &str) -> Result<Self, String> {
        match word {
            "command" => Ok(Self::Command),
            "query" => Ok(Self::Query),
            other => Err(format!("unknown kind {other:?}; expected command or query")),
        }
    }

    const fn folder(self) -> &'static str {
        match self {
            Self::Command => "commands",
            Self::Query => "queries",
        }
    }

    const fn message_file(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Query => "query",
        }
    }

    const fn suffix(self) -> &'static str {
        match self {
            Self::Command => "Command",
            Self::Query => "Query",
        }
    }

    const fn side(self) -> &'static str {
        match self {
            Self::Command => "Write",
            Self::Query => "Read",
        }
    }

    const fn test_file(self) -> &'static str {
        match self {
            Self::Command => "handler_test",
            Self::Query => "handler_integration_test",
        }
    }

    const fn dispatcher_file(self) -> &'static str {
        match self {
            Self::Command => "command_handlers.rs",
            Self::Query => "query_handlers.rs",
        }
    }

    const fn binding(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Query => "query",
        }
    }
}

/// The names one concept is written under.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Names {
    pub snake: String,
    pub pascal: String,
    pub camel: String,
}

pub(crate) fn names(snake: &str) -> Result<Names, String> {
    let valid = !snake.is_empty()
        && snake.starts_with(|c: char| c.is_ascii_lowercase())
        && snake
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !snake.contains("__")
        && !snake.ends_with('_');
    if !valid {
        return Err(format!("{snake:?} is not a snake_case concept name"));
    }
    let pascal: String = snake
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + chars.as_str()
            })
        })
        .collect();
    let camel = pascal.chars().next().map_or_else(String::new, |first| {
        first.to_ascii_lowercase().to_string() + pascal.get(1..).unwrap_or_default()
    });
    Ok(Names {
        snake: snake.to_owned(),
        pascal,
        camel,
    })
}

pub(crate) fn message_source(kind: Kind, names: &Names) -> String {
    let message = format!("{}{}", names.pascal, kind.suffix());
    let side = kind.side();
    format!(
        "use omni_cqrs::{{Message, NoFailure, {side}}};
use serde::{{Deserialize, Serialize}};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = \"camelCase\")]
pub struct {message} {{}}

impl Message for {message} {{
    type Side = {side};
    const TAG: &'static str = \"{message}\";
    type Success = ();
    type Failure = NoFailure;
}}

#[cfg(any(test, feature = \"testing\"))]
mod samples {{
    use omni_cqrs::testing::Sample;

    use super::{message};

    impl Sample for {message} {{
        fn samples() -> Vec<Self> {{
            vec![Self {{}}]
        }}
    }}
}}
"
    )
}

pub(crate) fn handler_source(kind: Kind, names: &Names) -> String {
    let message = format!("{}{}", names.pascal, kind.suffix());
    let module = kind.message_file();
    let binding = kind.binding();
    let snake = &names.snake;
    let camel = &names.camel;
    format!(
        "use omni_cqrs::HandlerResult;

use super::{module}::{message};

#[tracing::instrument(name = \"{camel}Handler\", skip_all)]
pub async fn {snake}_handler({binding}: {message}) -> HandlerResult<{message}> {{
    let {message} {{}} = {binding};
    Ok(())
}}
"
    )
}

pub(crate) fn handler_test_source(kind: Kind, names: &Names) -> String {
    let message = format!("{}{}", names.pascal, kind.suffix());
    let module = kind.message_file();
    let snake = &names.snake;
    format!(
        "use super::{module}::{message};
use super::handler::{snake}_handler;

#[tokio::test]
async fn answers_unit_until_the_use_case_is_written() {{
    assert!({snake}_handler({message} {{}}).await.is_ok());
}}
"
    )
}

pub(crate) fn mod_source(kind: Kind) -> String {
    format!(
        "pub mod handler;
pub mod {};

#[cfg(test)]
mod {};
",
        kind.message_file(),
        kind.test_file()
    )
}

/// Adds `pub mod <name>;` after the last module declaration and the message to the group's
/// handler struct, so the group names it.
pub(crate) fn register_in_group(source: &str, kind: Kind, names: &Names) -> Result<String, String> {
    let snake = &names.snake;
    let entry = format!(
        "        {snake}: {snake}::{}::{}{},",
        kind.message_file(),
        names.pascal,
        kind.suffix()
    );
    let handlers = format!("{}Handlers {{", kind.suffix());
    let lines: Vec<&str> = source.lines().collect();
    let last_module = lines
        .iter()
        .rposition(|line| line.starts_with("pub mod "))
        .ok_or("no `pub mod` declaration to add the use case after")?;
    let struct_line = lines
        .iter()
        .position(|line| line.trim_start().starts_with("pub struct") && line.contains(&handlers))
        .ok_or_else(|| format!("no `pub struct …{handlers}` in the group"))?;
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 2);
    for (index, line) in lines.iter().enumerate() {
        out.push((*line).to_owned());
        if index == last_module {
            out.push(format!("pub mod {snake};"));
        }
        if index == struct_line {
            out.push(entry.clone());
        }
    }
    Ok(out.join("\n") + "\n")
}

/// Registers the message in a file that enumerates the group: the handler is bound first in every
/// `handlers_of(…Handlers {` (taking nothing but the message until the use case needs more), and
/// the message joins every `check_serializable::<…Group>()` chain. Only what the file uses is
/// imported. `owner` is how the file names the application crate: `crate` inside it, the crate's
/// name outside.
pub(crate) fn register_in_file(
    source: &str,
    owner: &str,
    kind: Kind,
    names: &Names,
) -> Result<String, String> {
    let snake = &names.snake;
    let message = format!("{}{}", names.pascal, kind.suffix());
    let folder = kind.folder();
    let binding = kind.binding();
    let lines: Vec<&str> = source.lines().collect();
    let has_map = lines.iter().any(|line| is_handler_map(line, kind));
    let has_check = lines.iter().any(|line| is_serializable_check(line, kind));
    if !has_map && !has_check {
        return Err(format!("the file enumerates no {} group", kind.binding()));
    }
    let mut imports = vec![format!(
        "use {owner}::{folder}::{snake}::{}::{message};",
        kind.message_file()
    )];
    if has_map {
        imports.push(format!(
            "use {owner}::{folder}::{snake}::handler::{snake}_handler;"
        ));
    }
    let bound = format!(
        "            {snake}: handler(move |{binding}: {message}| async move {{ {snake}_handler({binding}).await }}),"
    );
    let checked = format!("        .message::<{message}>()");
    let last_use_start = lines
        .iter()
        .rposition(|line| line.starts_with("use "))
        .ok_or("no `use` line to import after")?;
    let last_use_end = lines
        .iter()
        .skip(last_use_start)
        .position(|line| line.trim_end().ends_with(';'))
        .map(|offset| last_use_start + offset)
        .ok_or("an unterminated `use` statement")?;
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 4);
    for (index, line) in lines.iter().enumerate() {
        out.push((*line).to_owned());
        if index == last_use_end {
            out.extend(imports.iter().cloned());
        }
        if is_handler_map(line, kind) {
            out.push(bound.clone());
        }
        if is_serializable_check(line, kind) {
            out.push(checked.clone());
        }
    }
    Ok(out.join("\n") + "\n")
}

fn is_handler_map(line: &str, kind: Kind) -> bool {
    line.contains("handlers_of(") && line.contains(&format!("{}Handlers {{", kind.suffix()))
}

fn is_serializable_check(line: &str, kind: Kind) -> bool {
    line.contains("check_serializable::<") && line.contains(&format!("{}Group>()", kind.suffix()))
}

/// Every file in the module that enumerates the group: the dispatcher, the serializability test,
/// and any test that stubs the group.
fn group_enumerations(root: &Path, module: &str, kind: Kind) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for path in files_under(&root.join("crates/modules").join(module))? {
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let text = read(&path)?;
        if text
            .lines()
            .any(|line| is_handler_map(line, kind) || is_serializable_check(line, kind))
        {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            found.push(relative);
        }
    }
    found.sort();
    Ok(found)
}

fn module_root(root: &Path, module: &str) -> Result<PathBuf, String> {
    let path = root.join("crates/modules").join(module);
    if path.join("application").is_dir() && path.join("module").is_dir() {
        Ok(path)
    } else {
        Err(format!(
            "no module {module:?} with application/ and module/ crates under crates/modules"
        ))
    }
}

/// Every file the scaffold writes or rewrites, as repo-relative paths, without touching disk.
pub(crate) fn plan(
    root: &Path,
    kind: Kind,
    module: &str,
    names: &Names,
) -> Result<Vec<(String, String)>, String> {
    module_root(root, module)?;
    let folder = format!("crates/modules/{module}/application/src/{}", kind.folder());
    let use_case = format!("{folder}/{}", names.snake);
    if root.join(&use_case).exists() {
        return Err(format!("{use_case} already exists"));
    }
    let group_path = format!("{folder}/mod.rs");
    let application = format!("crates/modules/{module}/application/");
    let mut files = vec![
        (format!("{use_case}/mod.rs"), mod_source(kind)),
        (
            format!("{use_case}/{}.rs", kind.message_file()),
            message_source(kind, names),
        ),
        (
            format!("{use_case}/handler.rs"),
            handler_source(kind, names),
        ),
        (
            format!("{use_case}/{}.rs", kind.test_file()),
            handler_test_source(kind, names),
        ),
        (
            group_path.clone(),
            register_in_group(&read(&root.join(&group_path))?, kind, names)?,
        ),
    ];
    for path in group_enumerations(root, module, kind)? {
        let owner = if path.starts_with(&application) {
            "crate".to_owned()
        } else {
            format!("{module}_application")
        };
        let text = register_in_file(&read(&root.join(&path))?, &owner, kind, names)?;
        files.push((path, text));
    }
    Ok(files)
}

/// `cargo xtask new <command|query> <module> <snake_name>`.
pub(crate) fn run(root: &Path, args: &[String], out: &mut impl Write) -> Result<bool, String> {
    let [kind, module, name] = args else {
        return Err("usage: cargo xtask new <command|query> <module> <snake_case_name>".to_owned());
    };
    let kind = Kind::parse(kind)?;
    let names = names(name)?;
    let files = plan(root, kind, module, &names)?;
    for (path, text) in &files {
        write(&root.join(path), text)?;
    }
    let formatted = Command::new("cargo")
        .args(["fmt", "--all"])
        .current_dir(root)
        .status()
        .map_err(|error| format!("running cargo fmt: {error}"))?;
    writeln!(
        out,
        "scaffolded {} {} in crates/modules/{module}; write its logic, then add its span attributes in module/src/{}",
        kind.binding(),
        names.snake,
        kind.dispatcher_file()
    )
    .map_err(|error| error.to_string())?;
    Ok(formatted.success())
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::{Kind, Names, names, plan, register_in_file, register_in_group};
    use crate::repo_root;

    fn archive_todo() -> Names {
        names("archive_todo").unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn a_concept_is_written_in_snake_pascal_and_camel_case() {
        assert_eq!(
            archive_todo(),
            Names {
                snake: "archive_todo".to_owned(),
                pascal: "ArchiveTodo".to_owned(),
                camel: "archiveTodo".to_owned(),
            }
        );
    }

    #[test]
    fn a_name_that_is_not_snake_case_is_refused() {
        for bad in [
            "ArchiveTodo",
            "archive-todo",
            "_archive",
            "archive__todo",
            "",
        ] {
            assert!(names(bad).is_err(), "{bad:?} was accepted");
        }
    }

    #[test]
    fn the_group_declares_the_folder_and_names_the_message() {
        let group = "pub mod create_todo;\n\ncqrs::command_group! {\n    pub struct TodoCommandGroup;\n    pub struct TodoCommandHandlers {\n        create_todo: create_todo::command::CreateTodoCommand,\n    }\n}\n";
        let expected = "pub mod create_todo;\npub mod archive_todo;\n\ncqrs::command_group! {\n    pub struct TodoCommandGroup;\n    pub struct TodoCommandHandlers {\n        archive_todo: archive_todo::command::ArchiveTodoCommand,\n        create_todo: create_todo::command::CreateTodoCommand,\n    }\n}\n";
        assert_eq!(
            register_in_group(group, Kind::Command, &archive_todo()),
            Ok(expected.to_owned())
        );
    }

    #[test]
    fn the_dispatcher_imports_and_binds_the_handler_first() {
        let dispatcher = "use omni_cqrs::handler;\nuse todos_application::queries::TodoQueryHandlers;\n\nfn q() {\n    Dispatcher::new(\n        handlers_of(TodoQueryHandlers {\n            list_todos: handler(list),\n        }),\n    )\n}\n";
        let expected = "use omni_cqrs::handler;\nuse todos_application::queries::TodoQueryHandlers;\nuse todos_application::queries::archive_todo::query::ArchiveTodoQuery;\nuse todos_application::queries::archive_todo::handler::archive_todo_handler;\n\nfn q() {\n    Dispatcher::new(\n        handlers_of(TodoQueryHandlers {\n            archive_todo: handler(move |query: ArchiveTodoQuery| async move { archive_todo_handler(query).await }),\n            list_todos: handler(list),\n        }),\n    )\n}\n";
        assert_eq!(
            register_in_file(
                dispatcher,
                "todos_application",
                Kind::Query,
                &archive_todo()
            ),
            Ok(expected.to_owned())
        );
    }

    #[test]
    fn a_serializability_check_names_the_message_and_imports_no_handler() {
        let source = "use todos_application::commands::TodoCommandGroup;\n\nfn t() {\n    let problems = check_serializable::<TodoCommandGroup>()\n        .message::<CreateTodoCommand>()\n        .finish();\n}\n";
        let expected = "use todos_application::commands::TodoCommandGroup;\nuse todos_application::commands::archive_todo::command::ArchiveTodoCommand;\n\nfn t() {\n    let problems = check_serializable::<TodoCommandGroup>()\n        .message::<ArchiveTodoCommand>()\n        .message::<CreateTodoCommand>()\n        .finish();\n}\n";
        assert_eq!(
            register_in_file(source, "todos_application", Kind::Command, &archive_todo()),
            Ok(expected.to_owned())
        );
    }

    #[test]
    fn a_dispatcher_without_a_handler_map_is_refused() {
        assert!(register_in_file("use a;\n", "crate", Kind::Command, &archive_todo()).is_err());
    }

    fn planned_paths(kind: Kind) -> Vec<String> {
        plan(&repo_root(), kind, "todos", &archive_todo())
            .unwrap_or_else(|error| panic!("{error}"))
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    }

    #[test]
    fn a_command_is_written_and_joins_every_file_that_enumerates_its_group() {
        assert_eq!(
            planned_paths(Kind::Command),
            [
                "crates/modules/todos/application/src/commands/archive_todo/mod.rs",
                "crates/modules/todos/application/src/commands/archive_todo/command.rs",
                "crates/modules/todos/application/src/commands/archive_todo/handler.rs",
                "crates/modules/todos/application/src/commands/archive_todo/handler_test.rs",
                "crates/modules/todos/application/src/commands/mod.rs",
                "crates/modules/todos/module/src/command_handlers.rs",
                "crates/modules/todos/module/src/command_handlers_test.rs",
            ]
        );
    }

    #[test]
    fn a_query_joins_the_tests_that_stub_its_group_too() {
        assert_eq!(
            planned_paths(Kind::Query),
            [
                "crates/modules/todos/application/src/queries/archive_todo/mod.rs",
                "crates/modules/todos/application/src/queries/archive_todo/query.rs",
                "crates/modules/todos/application/src/queries/archive_todo/handler.rs",
                "crates/modules/todos/application/src/queries/archive_todo/handler_integration_test.rs",
                "crates/modules/todos/application/src/queries/mod.rs",
                "crates/modules/todos/application/src/policies/policies_test.rs",
                "crates/modules/todos/application/src/policies/resource_resolvers_test.rs",
                "crates/modules/todos/module/src/query_handlers.rs",
                "crates/modules/todos/module/src/query_handlers_test.rs",
            ]
        );
    }

    #[test]
    fn imports_land_after_a_use_statement_that_spans_lines() {
        let source = "use crate::queries::{\n    TodoQueryGroup, TodoQueryHandlers,\n};\n\nfn q() {\n    handlers_of(TodoQueryHandlers {\n    })\n}\n";
        let expected = "use crate::queries::{\n    TodoQueryGroup, TodoQueryHandlers,\n};\nuse crate::queries::archive_todo::query::ArchiveTodoQuery;\nuse crate::queries::archive_todo::handler::archive_todo_handler;\n\nfn q() {\n    handlers_of(TodoQueryHandlers {\n            archive_todo: handler(move |query: ArchiveTodoQuery| async move { archive_todo_handler(query).await }),\n    })\n}\n";
        assert_eq!(
            register_in_file(source, "crate", Kind::Query, &archive_todo()),
            Ok(expected.to_owned())
        );
    }
}
