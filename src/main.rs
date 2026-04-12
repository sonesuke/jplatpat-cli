#[tokio::main]
async fn main() -> anyhow::Result<()> {
    jplatpat_cli::cli::run().await
}
