mod common;

use common::*;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::Shutdown,
    time::{Duration, Instant},
};

#[test]
fn wire_feed_checks_identity_and_cursor_and_reads_do_not_allocate_mutations() {
    let host = Host::start();
    let mut client = host.client();
    let initial = session(&mut client);
    let snapshot = client
        .execute(operation(
            json!({"op":"snapshot","input":{"session_id":initial["session_id"]}}),
        ))
        .unwrap();
    assert_eq!(snapshot.json["cursor"], "0");
    assert!(snapshot.image.is_none());
    for (op, cursor, session_id, expected) in [
        (
            "snapshot",
            None,
            "00000000-0000-4000-8000-000000000001",
            "SESSION_CHANGED",
        ),
        (
            "changes",
            Some("0"),
            "00000000-0000-4000-8000-000000000001",
            "SESSION_CHANGED",
        ),
        (
            "changes",
            Some("01"),
            initial["session_id"].as_str().unwrap(),
            "INVALID_ID",
        ),
        (
            "changes",
            Some("1"),
            initial["session_id"].as_str().unwrap(),
            "INVALID_CURSOR",
        ),
    ] {
        let mut input = json!({"session_id":session_id});
        if let Some(cursor) = cursor {
            input["cursor"] = cursor.into();
        }
        let error = client
            .execute(operation(json!({"op":op,"input":input})))
            .err()
            .unwrap();
        assert_eq!(error.code, expected);
    }
    assert_eq!(
        session(&mut client)["next_request_id"],
        initial["next_request_id"]
    );
}

#[test]
fn subprocess_owner_resumes_after_commit_without_response_and_does_not_execute_twice() {
    let host = Host::start();
    let mut observer = host.client();
    let observed = session(&mut observer);
    let mut original = host.socket();
    send(&mut original, &host.hello(Value::Null));
    let welcome = receive(&mut original);
    assert_eq!(welcome["status"], "welcome");
    let resume = welcome["resume"].clone();
    let request = json!({"correlation_id":"1","operation":{"op":"edit","input":{
        "session_id":observed["session_id"],"client_id":resume["client_id"],"request_id":"1",
        "action":{"op":"create","document_id":"shared","width":2,"height":1}}}});
    send(&mut original, &request);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let state = observer
            .execute(operation(
                json!({"op":"document","input":{"session_id":observed["session_id"]}}),
            ))
            .unwrap()
            .json;
        if state["documents"].as_array().unwrap().len() == 1 {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    original.shutdown(Shutdown::Both).unwrap();
    drop(original);
    let mut reconnected = host.socket();
    send(&mut reconnected, &host.hello(resume.clone()));
    assert_eq!(
        receive(&mut reconnected)["resume"]["client_id"],
        resume["client_id"]
    );
    send(&mut reconnected, &request);
    let reply = receive(&mut reconnected);
    assert!(reply["error"].is_null());
    assert_eq!(reply["result"]["document"]["version"]["generation"], "1");
    let mut conflict = request;
    conflict["operation"]["input"]["action"]["document_id"] = "different".into();
    send(&mut reconnected, &conflict);
    assert_eq!(
        receive(&mut reconnected)["error"]["code"],
        "REQUEST_CONFLICT"
    );
    observer.disconnect();
    assert_eq!(session(&mut observer)["client_id"], observed["client_id"]);
    drop(host);
}

#[test]
fn rejects_wrong_token_version_session_and_resume_without_granting_state() {
    let host = Host::start();
    for (field, value, code) in [
        ("token", json!("00".repeat(32)), "AUTH_FAILED"),
        ("version", json!(99), "PROTOCOL_MISMATCH"),
        ("session_id", json!("old-session"), "SESSION_CHANGED"),
        (
            "resume",
            json!({"client_id":"unknown","secret":"00".repeat(32)}),
            "AUTH_FAILED",
        ),
    ] {
        let mut socket = host.socket();
        let mut hello = host.hello(Value::Null);
        hello[field] = value;
        send(&mut socket, &hello);
        let reply = receive(&mut socket);
        assert_eq!(reply["error"]["code"], code);
        assert!(reply.get("resume").is_none());
    }
}

#[test]
fn malformed_frames_and_unknown_fields_close_connections_without_mutations() {
    let host = Host::start();
    for (length, kind) in [(0u32, 1u8), (24 * 1024 * 1024 + 1, 1), (1, 9), (4098, 1)] {
        let mut socket = host.socket();
        socket.write_all(&length.to_be_bytes()).unwrap();
        socket.write_all(&[kind]).unwrap();
        assert!(socket.read_exact(&mut [0]).is_err());
    }
    let mut socket = host.socket();
    let mut hello = host.hello(Value::Null);
    hello["unexpected"] = true.into();
    send(&mut socket, &hello);
    assert!(socket.read_exact(&mut [0]).is_err());
    std::thread::sleep(Duration::from_millis(30));
    let mut socket = host.socket();
    send(&mut socket, &host.hello(Value::Null));
    assert_eq!(receive(&mut socket)["status"], "welcome");
    send(
        &mut socket,
        &json!({"correlation_id":"1","operation":{"op":"session","input":{}},"unexpected":true}),
    );
    assert!(socket.read_exact(&mut [0]).is_err());
    let mut observer = host.client();
    let state = session(&mut observer);
    let documents = observer
        .execute(operation(
            json!({"op":"document","input":{"session_id":state["session_id"]}}),
        ))
        .unwrap();
    assert_eq!(documents.json["documents"], json!([]));
}

#[test]
fn handshake_has_deadline_and_connection_limit_is_bounded() {
    let host = Host::start();
    let mut sockets: Vec<_> = (0..8).map(|_| host.socket()).collect();
    let mut ninth = host.socket();
    assert_eq!(receive(&mut ninth)["error"]["code"], "BUSY");
    sockets[0].write_all(&[0]).unwrap();
    std::thread::sleep(Duration::from_millis(3000));
    sockets[0].write_all(&[0]).unwrap();
    std::thread::sleep(Duration::from_millis(2300));
    assert!(sockets[0].read_exact(&mut [0]).is_err());
    drop(sockets);
    let mut client = host.client();
    assert_eq!(session(&mut client)["mode"], "attached");
}

#[test]
fn clean_shutdown_removes_endpoint_and_restart_rejects_previous_identity() {
    let host = Host::start();
    let descriptor = host.descriptor.clone();
    assert!(!descriptor.starts_with(host.root.path()));
    let previous = host.endpoint()["session_id"].clone();
    let mut client = host.client();
    let stopping = Instant::now();
    drop(host);
    assert!(stopping.elapsed() < Duration::from_secs(3));
    assert!(!descriptor.exists());
    client.disconnect();
    assert_eq!(
        client
            .execute(operation(json!({"op":"session","input":{}})))
            .err()
            .unwrap()
            .code,
        "OWNER_UNAVAILABLE"
    );
    let restarted = Host::start();
    let mut socket = restarted.socket();
    let mut hello = restarted.hello(Value::Null);
    hello["session_id"] = previous;
    send(&mut socket, &hello);
    assert_eq!(receive(&mut socket)["error"]["code"], "SESSION_CHANGED");
}

#[test]
fn crashed_host_leaves_stale_descriptor_that_cannot_open_an_independent_session() {
    let mut host = Host::start();
    let descriptor = host.descriptor.clone();
    host.child.kill().unwrap();
    host.child.wait().unwrap();
    assert!(descriptor.is_file());
    assert_eq!(
        roko_bridge::BridgeClient::connect(&descriptor)
            .err()
            .unwrap()
            .code,
        "OWNER_UNAVAILABLE"
    );
    drop(host);
    std::fs::remove_file(&descriptor).unwrap();
    std::fs::remove_dir(descriptor.parent().unwrap()).unwrap();
}

#[test]
fn dropping_connections_does_not_recycle_logical_clients_or_their_replay_identity() {
    let host = Host::start();
    for _ in 0..16 {
        drop(host.client());
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(
        roko_bridge::BridgeClient::connect(&host.descriptor)
            .err()
            .unwrap()
            .code,
        "CLIENT_LIMIT"
    );
}
