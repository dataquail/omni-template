use contracts::cli_todos::CliTodo;

use crate::args::TodosCommand;
use crate::cli_error::CliError;
use crate::context::Context;
use crate::output::Output;

fn checkbox(completed: bool) -> &'static str {
    if completed { "[x]" } else { "[ ]" }
}

fn listed(todos: &[CliTodo]) -> Vec<String> {
    if todos.is_empty() {
        return vec!["(no todos)".to_owned()];
    }
    todos
        .iter()
        .map(|todo| format!("{} {}  {}", checkbox(todo.completed), todo.id, todo.title))
        .collect()
}

pub(crate) async fn run(
    command: TodosCommand,
    context: &Context,
    output: &mut Output,
) -> Result<(), CliError> {
    let client = context.authed_client()?;
    match command {
        TodosCommand::List { org } => {
            let todos = client.list_todos(context.resolve_org(org.org)?).await?;
            output.result(&listed(&todos), &todos);
        }
        TodosCommand::Create { org, title } => {
            let todo = client
                .create_todo(context.resolve_org(org.org)?, &title)
                .await?;
            output.result(&[format!("Created {}: {}", todo.id, todo.title)], &todo);
        }
        TodosCommand::Complete { org, id } => {
            let todo = client
                .complete_todo(context.resolve_org(org.org)?, id)
                .await?;
            output.result(&[format!("Completed {}: {}", todo.id, todo.title)], &todo);
        }
        TodosCommand::Remove { org, id } => {
            client
                .remove_todo(context.resolve_org(org.org)?, id)
                .await?;
            output.result(
                &[format!("Removed {id}.")],
                &serde_json::json!({ "removed": id }),
            );
        }
    }
    Ok(())
}
