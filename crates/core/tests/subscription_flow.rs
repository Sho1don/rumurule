//! End to end: a panel over HTTP, its headers, link parsing, storage and reload.

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use rumurule_core::{fetch, parse_subscription, Store};

const BODY: &str = "# a leading comment, the panel ignores it
vless://11111111-2222-3333-4444-555555555555@se.example.net:443?type=tcp&security=tls&sni=se.example.net#Sweden
trojan://secret@de.example.net:8443?sni=de.example.net#Germany
ss://YWVzLTI1Ni1nY206cGFzcw@ee.example.net:8388#Estonia
";

/// One request, one response, then the socket closes.
fn panel(headers: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a local port");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{headers}\r\n{BODY}",
                BODY.len()
            );
            let _ = socket.write_all(response.as_bytes());
        }
    });
    format!("http://127.0.0.1:{port}/sub")
}

#[tokio::test]
async fn a_subscription_survives_a_round_trip_through_disk() {
    let expire = 1_900_000_000u64;
    let url = panel(format!(
        "profile-title: Test Panel\r\n\
         subscription-userinfo: upload=120; download=880; total=1000; expire={expire}\r\n\
         sub-info-text: Balance 35 days\r\n\
         sub-info-color: green\r\n\
         sub-info-button-text: Top up\r\n\
         sub-info-button-link: https://panel.example/pay\r\n\
         announce: Speed problems? Pick a server with numbers.\r\n"
    ));

    let fetched = fetch(&url, None).await.expect("the panel answers");
    assert_eq!(fetched.title.as_deref(), Some("Test Panel"));
    assert_eq!(fetched.limit, Some(1000));
    assert_eq!(fetched.used, Some(1000));
    assert_eq!(fetched.expire, Some(expire));
    assert_eq!(fetched.notice.text.as_deref(), Some("Balance 35 days"));
    assert_eq!(fetched.notice.color.as_deref(), Some("green"));
    assert_eq!(fetched.notice.button_link.as_deref(), Some("https://panel.example/pay"));
    assert!(fetched.notice.announce.is_some());

    let imported = parse_subscription(&fetched.body);
    assert_eq!(imported.len(), 3);

    let mut store = Store::default();
    let subscription = store.add_subscription(&url, fetched.title.clone().unwrap());
    store.set_subscription_usage(
        &subscription.id,
        fetched.limit,
        fetched.used,
        fetched.expire,
    );
    store.set_subscription_notice(&subscription.id, fetched.notice.clone());
    for item in imported {
        store.upsert(&item.link, item.profile, Some(subscription.id.clone()));
    }

    let path = std::env::temp_dir().join(format!("rumurule-sub-{}.json", std::process::id()));
    store.save(&path).expect("the store is written");
    let loaded = Store::load(&path).expect("the store is read back");
    let _ = std::fs::remove_file(&path);

    assert_eq!(loaded.entries.len(), 3);
    assert_eq!(loaded.subscriptions.len(), 1);
    let saved = &loaded.subscriptions[0];
    assert_eq!(saved.title, "Test Panel");
    assert_eq!(saved.limit, Some(1000));
    assert_eq!(saved.used, Some(1000));
    assert_eq!(saved.expire, Some(expire));
    assert_eq!(saved.notice.button_text.as_deref(), Some("Top up"));
    assert!(loaded
        .entries
        .iter()
        .all(|entry| entry.subscription.as_deref() == Some(subscription.id.as_str())));
    let names: Vec<&str> = loaded
        .entries
        .iter()
        .map(|entry| entry.profile.name.as_str())
        .collect();
    assert!(names.contains(&"Sweden"));
    assert!(names.contains(&"Germany"));
    assert!(names.contains(&"Estonia"));
}
