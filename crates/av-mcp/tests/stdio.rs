use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

fn send(stdin: &mut impl Write, message: &Value) {
    let mut line = serde_json::to_string(message).expect("serialize request");
    line.push('\n');
    stdin.write_all(line.as_bytes()).expect("write request");
    stdin.flush().expect("flush request");
}

fn read_response(reader: &mut impl BufRead) -> Value {
    let mut line = String::new();
    let read = reader.read_line(&mut line).expect("read response");
    assert!(read > 0, "server closed stdout before responding");
    serde_json::from_str(&line).expect("response is valid JSON")
}

#[test]
fn legacy_stdio_handshake_lists_and_calls_tools() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_agentvault-mcp"))
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn agentvault-mcp");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);

    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "stdio-test", "version": "0.1.0" }
            }
        }),
    );
    let initialize = read_response(&mut reader);
    assert_eq!(initialize["id"], json!(1));
    assert_eq!(
        initialize["result"]["serverInfo"]["name"],
        json!("agentvault-mcp")
    );
    assert_eq!(initialize["result"]["protocolVersion"], json!("2025-06-18"));
    assert!(initialize["result"]["capabilities"]["tools"].is_object());

    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
    );

    send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    );
    let tools = read_response(&mut reader);
    assert_eq!(tools["id"], json!(2));
    let tool_names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(tool_names.contains(&"vault_status"));
    assert!(tool_names.contains(&"generate_password"));

    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "generate_password",
                "arguments": { "length": 20, "symbols": false }
            }
        }),
    );
    let call = read_response(&mut reader);
    assert_eq!(call["id"], json!(3));
    assert_eq!(call["result"]["isError"], json!(false));
    let text = call["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    let payload: Value = serde_json::from_str(text).expect("tool payload is JSON");
    let generated = payload["password"].as_str().expect("password string");
    assert_eq!(generated.chars().count(), 20);
    assert!(generated.chars().all(|c| c.is_ascii_alphanumeric()));
    assert!(payload["entropy_bits"].as_f64().unwrap_or(0.0) > 80.0);

    drop(stdin);
    let output = child.wait_with_output().expect("wait for server");
    assert!(
        output.status.success(),
        "server exited with {:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
