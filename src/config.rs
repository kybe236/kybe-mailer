use std::collections::HashMap;
use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct General {
    pub token: String,
    pub owner: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MailConfig {
    pub server: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub protocol: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub general: General,

    pub mail: HashMap<String, MailConfig>,
}