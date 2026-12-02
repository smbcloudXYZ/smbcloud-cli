//! A scriptable MCP server for the ACP conformance suite.

#[tokio::main]
async fn main() {
    ed_mcp::test_server::run().await;
}
