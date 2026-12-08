use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[tokio::test]
async fn legacy_2025_client_initializes_discovers_tools_and_receives_clean_json_stdout() {
    let root = tempfile::tempdir().unwrap();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_roko-mcp-server"))
        .arg("--root")
        .arg(root.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let requests = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"roko-legacy-test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"roko_session","arguments":{}}}),
    ];
    for request in requests {
        let mut bytes = serde_json::to_vec(&request).unwrap();
        bytes.push(b'\n');
        input.write_all(&bytes).await.unwrap();
        input.flush().await.unwrap();
        let Some(id) = request.get("id") else {
            continue;
        };
        let mut line = String::new();
        let read = tokio::time::timeout(Duration::from_secs(20), output.read_line(&mut line))
            .await
            .unwrap()
            .unwrap();
        assert!(read > 0, "server closed before reply");
        let reply: Value = serde_json::from_str(&line).expect("stdout must contain only JSON-RPC");
        assert_eq!(reply["id"], *id);
        assert!(reply.get("error").is_none(), "{reply}");
        match id.as_u64().unwrap() {
            1 => assert_eq!(reply["result"]["protocolVersion"], "2025-11-25"),
            2 => assert_eq!(reply["result"]["tools"].as_array().unwrap().len(), 6),
            3 => {
                assert_eq!(reply["result"]["isError"], false);
                assert_eq!(reply["result"]["structuredContent"]["mode"], "headless");
            }
            _ => unreachable!(),
        }
    }
    drop(input);
    assert!(
        tokio::time::timeout(Duration::from_secs(10), child.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );
}
