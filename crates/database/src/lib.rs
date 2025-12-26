use sea_orm::{ConnectOptions, Database, DatabaseConnection, DbErr};
use tracing::log::LevelFilter;

pub mod models;

pub async fn connect_database<O>(connection_options: O) -> Result<DatabaseConnection, DbErr>
where
    O: Into<ConnectOptions>,
{
    let connection_options = connection_options
        .into()
        .sqlx_logging_level(LevelFilter::Debug)
        .to_owned();

    let database_connection = Database::connect(connection_options).await?;

    // Run migrations
    sqlx::migrate!("./migrations")
        .run(database_connection.get_sqlite_connection_pool())
        .await
        .map_err(|error| DbErr::Migration(error.to_string()))?;

    Ok(database_connection)
}
