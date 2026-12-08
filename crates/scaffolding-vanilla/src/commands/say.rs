use scaffolding_core::command::{ArgumentType, Commands, argument, literal};

pub(super) fn register(commands: &mut Commands) {
	commands.register(literal("say").permission(2).then(argument("message", ArgumentType::Greedy).executes(|ctx, cmd| {
		let message = cmd.args.string("message").ok_or("Specify a message")?;
		let text = format!("[{}] {message}", cmd.sender.name(ctx));
		log::info!("{text}");
		ctx.players.broadcast(text);
		Ok(())
	})));
}
