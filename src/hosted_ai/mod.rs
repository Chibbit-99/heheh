mod app;
mod config;
pub mod limits;
pub mod routes;
pub mod upstream;

use std::{net::SocketAddr, sync::Arc};

pub use app::router;
pub use config::{Config, ConfigError};

pub async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let env = |name: &str| std::env::var(name).ok();
    let config = Config::load(env)?;
    let upstream = upstream::UpstreamRouter::from_routes(routes::load_routes(env)?)?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await?;
    let app = router(config, Arc::new(upstream), |report| println!("{report}"));
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
