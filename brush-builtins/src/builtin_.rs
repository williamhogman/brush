use brush_core::{ExecutionResult, builtins};

/// Execute SHELL-BUILTIN with arguments ARGs without performing command lookup.
#[derive(Default, winnow_args::Args)]
#[arg(
    usage = "builtin [shell-builtin [arg ...]]",
    disable_help_short,
    disable_version_flag,
    disable_help_subcommand
)]
pub(crate) struct BuiltinCommand {
    // The builtin to run and its arguments, as they arrived. Skipped by winnow-args,
    // and filled in by `impl_parse_args!`.
    #[arg(skip)]
    args: Vec<brush_core::CommandArg>,
}

brush_winnow_args_adapter::impl_parse_args!(BuiltinCommand, declarations = args);

impl<SE: brush_core::ShellExtensions> builtins::Builtin<SE> for BuiltinCommand {
    type Error = brush_core::Error;

    async fn execute(
        self,
        context: brush_core::ExecutionContext<'_, SE>,
    ) -> Result<brush_core::ExecutionResult, Self::Error> {
        let args = self.args;
        if args.is_empty() {
            return Ok(ExecutionResult::success());
        }

        let builtin_name = args[0].to_string();

        if let Some(builtin) = context
            .shell
            .builtins()
            .get(&builtin_name)
            .filter(|builtin| builtin.is_enabled())
            .cloned()
        {
            let is_nested_eval_builtin = matches!(
                builtin_name.as_str(),
                "eval" | "trap" | "fc" | "source" | "."
            );
            if let Some(guard) = context.shell.execution_guard().cloned() {
                let str_args: Vec<String> = args.iter().map(ToString::to_string).collect();
                let defer_to_source_open =
                    matches!(builtin_name.as_str(), "source" | ".") && str_args.len() >= 2;
                if !defer_to_source_open {
                    guard
                        .authorize_builtin(
                            context.shell.working_dir(),
                            &builtin_name,
                            &str_args,
                            context.shell.depth() as u32,
                            context.shell.nested_eval_depth() > 0,
                        )
                        .map_err(brush_core::Error::from)?;
                }
            }
            let shell = context.shell;
            let inner_ctx = brush_core::ExecutionContext::new(shell, builtin_name, context.params);
            if is_nested_eval_builtin {
                inner_ctx.shell.enter_nested_eval();
            }
            let res = builtin.execute(inner_ctx, args).await;
            if is_nested_eval_builtin {
                shell.exit_nested_eval();
            }
            res
        } else {
            Err(brush_core::ErrorKind::BuiltinNotFound(builtin_name).into())
        }
    }
}
