pub mod client;
pub mod discover;
pub mod opencode;

pub use client::{ChatOpts, Client, Message, ResponseFormat};
pub use discover::{Server, discover, local_urls};
pub use opencode::{
    CONJURE_AGENT_CONFIG, OpenCodeCli, list_opencode_models, list_opencode_models_in_dir,
    opencode_bin,
};

pub enum Backend {
    Http(Client),
    OpenCode(OpenCodeCli),
}

impl Backend {
    pub async fn chat(&self, messages: &[Message]) -> Result<String, String> {
        match self {
            Backend::Http(client) => client.chat(messages).await,
            Backend::OpenCode(cli) => cli.chat(messages).await,
        }
    }

    pub async fn chat_with_opts(
        &self,
        messages: &[Message],
        opts: &ChatOpts,
    ) -> Result<String, String> {
        match self {
            Backend::Http(client) => client.chat_with_opts(messages, opts).await,
            Backend::OpenCode(cli) => cli.chat(messages).await,
        }
    }
}
