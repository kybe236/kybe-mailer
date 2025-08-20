mod config;

use std::fs;
use lettre::{Message, SmtpTransport, Transport};
use lettre::transport::smtp::authentication::Credentials;
use poise::{serenity_prelude as serenity, FrameworkError};
use poise::serenity_prelude::{ClientBuilder, UserId};
use tracing::{error, info, warn};
use crate::config::Config;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

#[derive(Clone, Debug)]
struct Data {
    config: Config
}

#[poise::command(slash_command)]
async fn send_mail(
    ctx: Context<'_>,
    #[description = "Sender alias configured in bot"] from: String,
    #[description = "Target email address"] target: String,
    #[description = "Mail subject"] title: String,
    #[description = "Mail content"] content: String,
) -> Result<(), Error> {
    ctx.defer().await?;
    check_owner(ctx.clone()).await?;

    let config = &ctx.data().config;

    let sender_cfg = match config.mail.get(&from) {
        Some(email) => email,
        None => {
            ctx.say(format!("No mailbox configured with alias '{}'", from)).await?;
            return Ok(());
        }
    };

    let email = Message::builder()
        .from(sender_cfg.username.parse()?)
        .to(target.parse()?)
        .subject(title.clone())
        .body(content.clone())?;

    let creds = Credentials::new(sender_cfg.username.clone(), sender_cfg.password.clone());

    let mailer = match sender_cfg.protocol.as_str() {
        "ssl" => SmtpTransport::relay(&sender_cfg.server)?
            .port(sender_cfg.port)
            .credentials(creds)
            .build(),
        "starttls" => SmtpTransport::starttls_relay(&sender_cfg.server)?
            .port(sender_cfg.port)
            .credentials(creds)
            .build(),
        _ => return Err("Unknown mail protocol in config".into()),
    };

    match mailer.send(&email) {
        Ok(_) => {
            info!("Email sent successfully from {} to {}", sender_cfg.username, target);
            ctx.say(format!(
                "Mail sent from **{}** to **{}** with title **{}**",
                sender_cfg.username, target, title
            )).await?;
        }
        Err(e) => {
            error!("Could not send email: {:?}", e);
            ctx.say(format!("Failed to send mail: {:?}", e)).await?;
        }
    }

    Ok(())
}

#[poise::command(slash_command)]
async fn list_mails(ctx: Context<'_>) -> Result<(), Error> {
    check_owner(ctx.clone()).await?;

    let mails = ctx.data().config.mail.keys().cloned().collect::<Vec<_>>();
    ctx.say(format!("Configured mailboxes: {:?}", mails)).await?;
    Ok(())
}

async fn check_owner(ctx: Context<'_>) -> Result<(), Error> {
    let owner_id: u64 = ctx.data().config.general.owner.parse()?;

    if ctx.author().id != owner_id {
        ctx.say("You are not allowed to use this command.").await?;
        Err("User is not the bot owner".into())
    } else {
        Ok(())
    }
}

async fn dm_error(ctx: Context<'_>, msg: &str) {
    let data = ctx.data();
    let owner = data.config.general.owner.clone();

    if let Ok(id) = owner.parse::<u64>() {
        if let Ok(channel) = UserId::new(id).create_dm_channel(ctx.http()).await {
            let _ = channel.say(ctx.http(), format!("Error: {}", msg)).await;
        }
        warn!("Sent error to admin {}: {}", id, msg);
    }
}

async fn on_error(error: FrameworkError<'_, Data, Error>) {
    match error {
        FrameworkError::Setup { error, .. } => panic!("Bot failed to start: {:?}", error),
        FrameworkError::Command { error, ctx, .. } => {
            dm_error(ctx, &error.to_string()).await
        }
        FrameworkError::CommandPanic { payload, ctx, .. } => {
            let details = payload.unwrap_or_default();
            dm_error(ctx, &format!("PANIC: {}", details)).await;
        }
        other => error!("Unhandled framework error: {:?}", other),
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt::init();

    let config_str = fs::read_to_string("config.toml")?;
    let config: Config = toml::from_str(&config_str)?;

    let config_for_setup = config.clone();

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: vec![list_mails(), send_mail()],
            on_error: |err| Box::pin(on_error(err)),
            ..Default::default()
        })
        .setup(move |ctx, ready, framework| {
            let config_clone = config_for_setup.clone();
            Box::pin(async move {
                info!("Logged in as {}", ready.user.name);

                poise::builtins::register_globally(ctx, &framework.options().commands).await?;

                Ok(Data { config: config_clone })
            })
        })
        .build();


    let intents = serenity::GatewayIntents::non_privileged();
    ClientBuilder::new(config.general.token, intents)
        .framework(framework)
        .await?
        .start()
        .await?;

    Ok(())
}