//! The ACP v1 conformance suite from `ed-acp-testkit`, run against the real `smb agent --acp`, plus
//! the checks for smb's own built-in smbCloud tools.
//!
//! Needs the feature that builds the test MCP server:
//! `cargo test -p smbcloud-cli --features acp-conformance --test acp_conformance`

#![cfg(feature = "acp-conformance")]

use {
    ed_acp_testkit::{mock, temp_dir, Perm, Raw, Step, Target},
    serde_json::json,
};

/// The workspace tools: the smbCloud server is switched off, so these are all there is.
const BASE_TOOL_COUNT: usize = 5;

const SMBCLOUD_SWITCH: &str = "SMB_AGENT_MCP_SMBCLOUD";

fn target() -> Target {
    Target {
        // The testkit launches `<bin> --acp`; this wrapper turns that into `smb agent --acp`.
        bin: env!("CARGO_BIN_EXE_smb-acp-test-agent").into(),
        name: "smb",
        env_prefix: "SMB_AGENT",
        mcp_stub: env!("CARGO_BIN_EXE_smb-acp-mcp-stub").into(),
        base_tool_count: BASE_TOOL_COUNT,
        env: vec![(SMBCLOUD_SWITCH.into(), "off".into())],
    }
}

ed_acp_testkit::conformance_suite!(target);

#[tokio::test]
async fn smbcloud_reads_run_unasked_and_deletes_ask_first() {
    let data = temp_dir("smb-data");
    let work = temp_dir("smb-work");
    let (url, stats) = mock(vec![
        Step::ToolCall {
            name: "mcp__smbcloud__project_list",
            arguments: json!({}),
        },
        Step::ToolCall {
            name: "mcp__smbcloud__project_delete",
            arguments: json!({"id": "1"}),
        },
        Step::Final("done"),
    ])
    .await;
    let mut environment = target().env(&data, &url);
    environment.unset(SMBCLOUD_SWITCH);
    // An empty home, so the tools find no smbCloud login and never reach the real API.
    environment.set("HOME", data.display().to_string());
    let mut agent = Raw::spawn(&environment);
    agent.perm = Perm::Reject;
    agent.initialize().await;
    let session = agent.new_session(&work, json!([])).await;

    agent.text_prompt(&session, "Delete project 1.").await;

    assert_eq!(agent.permissions.len(), 1, "{:?}", agent.permissions);
    assert!(agent.permissions[0].to_string().contains("project_delete"));
    let payloads = stats.payloads.lock().expect("mock payloads").clone();
    let offered = payloads[0]["tools"].to_string();
    assert!(offered.contains("mcp__smbcloud__deploy"), "{offered}");
    let results = payloads.last().expect("a completion request")["messages"].to_string();
    assert!(results.contains("smb login"), "{results}");
    agent.finish().await;
}
