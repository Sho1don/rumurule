mod outbound;
mod routing;
mod split;
mod stream;

pub use split::apply as apply_split;

use std::net::{IpAddr, ToSocketAddrs};

use serde_json::{json, Value};

use crate::model::Profile;

/// Local SOCKS5 port used by tun2socks and by the system proxy mode.
pub const SOCKS_PORT: u16 = 10808;
/// Local HTTP proxy port for applications that only speak HTTP proxies.
pub const HTTP_PORT: u16 = 10809;
/// TUN interface created by the privileged helper path.
pub const TUN_INTERFACE: &str = "rumurule0";
/// Address applied to the interface; the system DNS endpoint is the next one.
pub const TUN_GATEWAY: &str = "198.18.0.1/15";
/// Upstream resolvers used by the tunnel's own DNS module.
pub const TUN_DNS: [&str; 2] = ["1.1.1.1", "1.0.0.1"];

/// Inbound tag used by the routing rules.
const PROXY_TAG: &str = "proxy";

/// Build a complete Xray configuration for a single profile.
pub fn build_config(profile: &Profile) -> Value {
    let proxy = if profile.protocol == "hysteria" {
        outbound::hysteria(profile)
    } else {
        json!({
            "tag": PROXY_TAG,
            "protocol": profile.protocol,
            "settings": outbound::settings(profile),
            "streamSettings": stream::settings(profile)
        })
    };

    json!({
        "log": { "loglevel": "warning", "access": "none" },
        "inbounds": local_inbounds(),
        "outbounds": [
            proxy,
            { "tag": "direct", "protocol": "freedom" },
            { "tag": "block", "protocol": "blackhole" }
        ],
        "routing": {
            "domainStrategy": "IPIfNonMatch",
            "rules": routing::rules()
        }
    })
}

/// The two loopback inbounds the client itself needs; subscription configs are not allowed to add their own.
fn local_inbounds() -> Value {
    json!([
        {
            "tag": "socks",
            "listen": "127.0.0.1",
            "port": SOCKS_PORT,
            "protocol": "socks",
            "settings": { "auth": "noauth", "udp": true }
        },
        {
            "tag": "http",
            "listen": "127.0.0.1",
            "port": HTTP_PORT,
            "protocol": "http",
            "settings": {}
        }
    ])
}

/// Top-level sections a subscription config may keep; API, metrics, policy and metadata cannot shape client traffic through our local proxy.
const SAFE_TOP_LEVEL: [&str; 7] = [
    "log",
    "dns",
    "inbounds",
    "outbounds",
    "routing",
    "observatory",
    "burstObservatory",
];

fn sanitize_top_level(object: &mut serde_json::Map<String, Value>) {
    object.retain(|key, _| SAFE_TOP_LEVEL.contains(&key.as_str()));
}

/// Drop TLS client-certificate file references so a remote config cannot make Xray read local files.
fn strip_file_keys(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("certificateFile");
            map.remove("keyFile");
            for (key, child) in map.iter_mut() {
                if key == "certificates"
                    && let Some(items) = child.as_array_mut()
                {
                    items.retain(|item| !contains_file_key(item));
                }
                strip_file_keys(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip_file_keys(item);
            }
        }
        _ => {}
    }
}

fn contains_file_key(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.contains_key("certificateFile")
                || map.contains_key("keyFile")
                || map.values().any(contains_file_key)
        }
        Value::Array(items) => items.iter().any(contains_file_key),
        _ => false,
    }
}

/// Normalize any stored config into a safe local-proxy config: fixed loopback inbounds, no FakeDNS, no file paths or extra listeners, and private ranges kept off the tunnel.
pub fn proxy_config(base: &Value) -> Value {
    let mut config = base.clone();
    let Some(object) = config.as_object_mut() else {
        return base.clone();
    };
    object.remove("fakedns");
    sanitize_top_level(object);
    object.insert(
        "log".into(),
        json!({ "loglevel": "warning", "access": "none" }),
    );
    object.insert("inbounds".into(), local_inbounds());
    if let Some(servers) = object
        .get_mut("dns")
        .and_then(|dns| dns.get_mut("servers"))
        .and_then(Value::as_array_mut)
    {
        servers.retain(|server| match server {
            Value::String(address) => address != "fakedns",
            Value::Object(map) => map.get("address").and_then(Value::as_str) != Some("fakedns"),
            _ => true,
        });
    }
    if let Some(outbounds) = object.get_mut("outbounds") {
        strip_file_keys(outbounds);
    }

    let direct = split::direct_tag(&config);
    let has_direct = config["outbounds"].as_array().is_some_and(|outbounds| {
        outbounds
            .iter()
            .any(|outbound| outbound["tag"].as_str() == Some(direct.as_str()))
    });
    if has_direct {
        let Some(object) = config.as_object_mut() else {
            return config;
        };
        let routing = object
            .entry("routing")
            .or_insert_with(|| json!({ "domainStrategy": "IPIfNonMatch", "rules": [] }));
        if let Some(map) = routing.as_object_mut() {
            let rules = map.entry("rules").or_insert_with(|| json!([]));
            if let Some(list) = rules.as_array_mut() {
                let route = json!({
                    "type": "field",
                    "ip": routing::private_ranges(),
                    "outboundTag": direct
                });
                let exists = list.iter().any(|rule| {
                    rule["ip"] == routing::private_ranges()
                        && rule["outboundTag"].as_str() == Some(direct.as_str())
                });
                if !exists {
                    list.insert(0, route);
                }
            }
        }
    }

    config
}

/// Build a TUN config on top of a proxy config: FakeDNS and the local resolver are dropped because a TUN needs real addresses, and Xray keeps its upstream sockets bound to the physical interface so traffic to the server never re-enters the tunnel.
pub fn tun_config(base: &Value, ipv6: bool) -> Value {
    let mut config = base.clone();
    pin_server_addresses(&mut config);
    let Some(object) = config.as_object_mut() else {
        return base.clone();
    };

    object.insert("log".into(), json!({ "loglevel": "warning", "access": "none" }));
    // FakeDNS answers with a fake address, which a TUN cannot route anywhere.
    object.remove("fakedns");

    let mut outbounds = object
        .get("outbounds")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let direct_tag = outbounds
        .iter()
        .find(|outbound| outbound["protocol"] == "freedom")
        .and_then(|outbound| outbound["tag"].as_str())
        .unwrap_or("direct")
        .to_string();
    if !outbounds
        .iter()
        .any(|outbound| outbound["tag"].as_str() == Some(direct_tag.as_str()))
    {
        outbounds.push(json!({ "tag": direct_tag, "protocol": "freedom" }));
    }

    let dns_tag = if outbounds.iter().any(|outbound| outbound["tag"] == "dns") {
        "dns-tun"
    } else {
        "dns"
    };
    outbounds.push(json!({ "tag": dns_tag, "protocol": "dns" }));
    object.insert("outbounds".into(), Value::Array(outbounds));

    object.insert("dns".into(), tunnel_dns(base, ipv6));

    // The base config already keeps private ranges direct (build_config or proxy_config); adding that rule here again would override Only rules that intentionally tunnel private networks such as a home LAN.
    let mut rules = vec![json!({
        "type": "field",
        "inboundTag": ["tun"],
        "port": 53,
        "outboundTag": dns_tag
    })];
    if let Some(existing) = base["routing"]["rules"].as_array() {
        rules.extend(existing.iter().cloned());
    }
    let strategy = base["routing"]["domainStrategy"]
        .as_str()
        .unwrap_or("IPIfNonMatch");
    // Keep the rest of the subscription routing: balancers, observatory references and matcher options are as load-bearing as the rules, and a rule pointing at a missing balancer fails the whole start.
    let mut routing = base["routing"].clone();
    if !routing.is_object() {
        routing = json!({});
    }
    if let Some(map) = routing.as_object_mut() {
        map.insert("domainStrategy".into(), strategy.into());
        map.insert("rules".into(), Value::Array(rules));
    }
    object.insert("routing".into(), routing);

    let mut routes = vec!["0.0.0.0/0"];
    if ipv6 {
        routes.push("::/0");
    }
    // Local endpoints stay available next to the TUN, so apps can pick either path and the system proxy keeps working.
    object.insert(
        "inbounds".into(),
        json!([
        {
            "tag": "tun",
            "protocol": "tun",
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"],
                // Sniffed names only feed routing; the address is kept.
                "routeOnly": true
            },
            "settings": {
                "name": TUN_INTERFACE,
                // Smaller than the usual 1500: a tunneled packet must still fit the path MTU, or large TLS handshakes stall.
                "mtu": 1400,
                "gateway": [TUN_GATEWAY],
                "autoSystemRoutingTable": routes,
                "autoOutboundsInterface": "auto",
                "autoSystemDnsToGateway": true
            }
        },
        {
            "tag": "socks",
            "listen": "127.0.0.1",
            "port": SOCKS_PORT,
            "protocol": "socks",
            "settings": { "auth": "noauth", "udp": true }
        },
        {
            "tag": "http",
            "listen": "127.0.0.1",
            "port": HTTP_PORT,
            "protocol": "http",
            "settings": {}
        }
        ]),
    );

    if let Some(object) = config.as_object_mut() {
        sanitize_top_level(object);
        if let Some(outbounds) = object.get_mut("outbounds") {
            strip_file_keys(outbounds);
        }
    }

    config
}

/// DNS section for the tunnel: real resolvers only, no localhost.
fn tunnel_dns(base: &Value, ipv6: bool) -> Value {
    let mut servers: Vec<Value> = Vec::new();
    if let Some(list) = base["dns"]["servers"].as_array() {
        for server in list {
            let address = match server {
                Value::String(address) => address.clone(),
                Value::Object(object) => object
                    .get("address")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                _ => continue,
            };
            let address = address.to_ascii_lowercase();
            if address.is_empty()
                || address.starts_with("fakedns")
                || address.starts_with("localhost")
                || address.starts_with("127.")
                || address == "::1"
            {
                continue;
            }
            servers.push(server.clone());
        }
    }
    if servers.is_empty() {
        servers = TUN_DNS.iter().map(|server| json!(server)).collect();
        if ipv6 {
            servers.push(json!("2606:4700:4700::1111"));
        }
    }

    let mut dns = base["dns"].clone();
    dns["servers"] = Value::Array(servers);
    // `UseIPv4` would answer every AAAA query with an empty result.
    dns["queryStrategy"] = json!(if ipv6 { "UseIP" } else { "UseIPv4" });
    dns
}

/// Link-imported profile without a stored config: resolve outbound domains before the tunnel starts, since inside it the resolver would need the tunnel the server provides; the domain stays as the TLS/REALITY server name.
fn pin_server_addresses(config: &mut Value) {
    let Some(outbounds) = config["outbounds"].as_array_mut() else {
        return;
    };
    for outbound in outbounds {
        // Hysteria keeps its endpoint in plain settings, not in vnext/servers.
        if outbound["protocol"] == "hysteria" {
            let domain = outbound["settings"]["address"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if !domain.is_empty()
                && domain.parse::<IpAddr>().is_err()
                && let Some(ip) = resolve_first(&domain)
            {
                outbound["settings"]["address"] = Value::String(ip.to_string());
                keep_server_name(outbound, &domain);
            }
            continue;
        }
        let mut names = Vec::new();
        for key in ["vnext", "servers"] {
            let Some(servers) = outbound["settings"][key].as_array_mut() else {
                continue;
            };
            for server in servers {
                let Some(address) = server["address"].as_str() else {
                    continue;
                };
                if address.parse::<IpAddr>().is_ok() {
                    continue;
                }
                let Some(ip) = resolve_first(address) else {
                    continue;
                };
                names.push(address.to_string());
                server["address"] = Value::String(ip.to_string());
            }
        }
        for name in names {
            keep_server_name(outbound, &name);
        }
    }
}

fn resolve_first(domain: &str) -> Option<IpAddr> {
    let addrs: Vec<IpAddr> = (domain, 0)
        .to_socket_addrs()
        .ok()?
        .map(|addr| addr.ip())
        .collect();
    addrs
        .iter()
        .copied()
        .find(IpAddr::is_ipv4)
        .or_else(|| addrs.first().copied())
}

/// TLS and REALITY still need the domain, otherwise the server rejects us.
fn keep_server_name(outbound: &mut Value, domain: &str) {
    let Some(stream) = outbound.get_mut("streamSettings") else {
        return;
    };
    for key in ["tlsSettings", "realitySettings"] {
        let Some(settings) = stream.get_mut(key) else {
            continue;
        };
        let empty = settings
            .get("serverName")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty);
        if empty {
            settings["serverName"] = Value::String(domain.to_string());
        }
    }
}

pub fn build_tun_config(profile: &Profile, ipv6: bool) -> Value {
    tun_config(&build_config(profile), ipv6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_link;

    fn profile() -> crate::Profile {
        parse_link("vless://uuid-1@example.com:443?security=tls").unwrap()
    }

    #[test]
    fn tun_config_routes_everything_and_answers_dns() {
        let config = build_tun_config(&profile(), true);
        let inbound = &config["inbounds"][0];
        assert_eq!(inbound["protocol"], "tun");
        assert_eq!(inbound["settings"]["name"], TUN_INTERFACE);
        assert_eq!(
            inbound["settings"]["autoSystemRoutingTable"],
            serde_json::json!(["0.0.0.0/0", "::/0"])
        );
        assert_eq!(inbound["settings"]["autoOutboundsInterface"], "auto");
        assert_eq!(inbound["settings"]["autoSystemDnsToGateway"], true);
        assert_eq!(inline_dns_rule(&config), "dns");
        assert!(config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["protocol"] == "dns"));
    }

    #[test]
    fn tun_config_without_ipv6_omits_v6() {
        let config = build_tun_config(&profile(), false);
        let routes = &config["inbounds"][0]["settings"]["autoSystemRoutingTable"];
        assert_eq!(routes.as_array().unwrap().len(), 1);
        assert_eq!(routes[0].as_str(), Some("0.0.0.0/0"));
        assert_eq!(config["dns"]["servers"].as_array().unwrap().len(), 2);
    }

    fn inline_dns_rule(config: &Value) -> &str {
        config["routing"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|rule| rule["port"] == 53)
            .and_then(|rule| rule["outboundTag"].as_str())
            .unwrap_or("")
    }


    #[test]
    fn proxy_config_drops_the_fake_resolver() {
        let base = json!({
            "dns": { "servers": ["fakedns", "94.140.14.14"] },
            "fakedns": [{ "ipPool": "198.18.0.0/15" }],
            "inbounds": [{
                "protocol": "socks",
                "sniffing": { "enabled": true, "destOverride": ["fakedns", "tls"] }
            }]
        });
        let config = super::proxy_config(&base);
        assert!(config.get("fakedns").is_none());
        assert_eq!(config["dns"]["servers"], json!(["94.140.14.14"]));
        let inbounds = config["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 2);
        assert_eq!(inbounds[0]["protocol"], "socks");
        assert_eq!(inbounds[0]["listen"], "127.0.0.1");
        assert_eq!(inbounds[0]["port"], SOCKS_PORT);
        assert_eq!(inbounds[1]["protocol"], "http");
        assert_eq!(inbounds[1]["port"], HTTP_PORT);
        // The source stays untouched for callers that still need the tunnel.
        assert!(base.get("fakedns").is_some());
    }

    #[test]
    fn proxy_config_strips_unsafe_sections_and_file_paths() {
        let base = json!({
            "log": { "access": "/tmp/access.log", "error": "/tmp/error.log" },
            "api": { "tag": "api", "services": ["HandlerService"] },
            "policy": { "levels": {} },
            "remarks": "panel metadata",
            "outbounds": [
                {
                    "tag": "proxy",
                    "protocol": "vless",
                    "streamSettings": {
                        "tlsSettings": {
                            "certificates": [
                                { "certificateFile": "/etc/shadow", "keyFile": "/etc/shadow" }
                            ]
                        }
                    }
                },
                { "tag": "direct", "protocol": "freedom" }
            ],
            "routing": { "rules": [] }
        });
        let config = super::proxy_config(&base);
        assert_eq!(config["log"], json!({ "loglevel": "warning", "access": "none" }));
        assert!(config.get("api").is_none());
        assert!(config.get("policy").is_none());
        assert!(config.get("remarks").is_none());
        let text = config.to_string();
        assert!(!text.contains("certificateFile"));
        assert!(!text.contains("keyFile"));
        assert!(!text.contains("/etc/shadow"));
        assert_eq!(config["outbounds"][0]["protocol"], "vless");
        assert_eq!(config["outbounds"].as_array().unwrap().len(), 2);
        assert_eq!(config["routing"]["rules"][0]["ip"], routing::private_ranges());
        assert_eq!(config["routing"]["rules"][0]["outboundTag"], "direct");
    }

    #[test]
    fn tun_config_keeps_subscription_routing_but_drops_fakedns() {
        let base = serde_json::json!({
            "dns": {
                "servers": ["fakedns", "94.140.14.14", "localhost"],
                "hosts": { "example.com": ["1.2.3.4"] }
            },
            "fakedns": [{ "ipPool": "198.18.0.0/15" }],
            "inbounds": [{ "tag": "socks", "protocol": "socks" }],
            "outbounds": [
                { "tag": "proxy", "protocol": "vless" },
                { "tag": "DIRECT", "protocol": "freedom" }
            ],
            "routing": {
                "domainStrategy": "AsIs",
                "rules": [{ "type": "field", "domain": ["domain:ru"], "outboundTag": "DIRECT" }]
            }
        });
        let config = tun_config(&base, false);

        assert!(config.get("fakedns").is_none());
        assert_eq!(
            config["dns"]["servers"],
            serde_json::json!(["94.140.14.14"])
        );
        assert_eq!(config["dns"]["hosts"]["example.com"][0], "1.2.3.4");
        assert_eq!(config["dns"]["queryStrategy"], "UseIPv4");
        let inbounds = config["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 3);
        assert_eq!(inbounds[0]["protocol"], "tun");
        assert!(inbounds.iter().any(|inbound| inbound["protocol"] == "socks"));
        assert!(inbounds.iter().any(|inbound| inbound["protocol"] == "http"));
        assert_eq!(config["routing"]["domainStrategy"], "AsIs");
        assert_eq!(config["routing"]["rules"].as_array().unwrap().len(), 2);
        assert_eq!(config["routing"]["rules"][1]["outboundTag"], "DIRECT");
        assert_eq!(inline_dns_rule(&config), "dns");
        assert!(config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|outbound| outbound["protocol"] == "dns"));
    }

    #[test]
    fn tun_config_keeps_balancers_referenced_by_rules() {
        // Subscriptions ship balancer-based routing; dropping the balancers makes Xray refuse to start the whole config.
        let base = serde_json::json!({
            "outbounds": [
                { "tag": "proxy", "protocol": "vless" },
                { "tag": "DIRECT", "protocol": "freedom" }
            ],
            "routing": {
                "domainStrategy": "IPIfNonMatch",
                "balancers": [{ "tag": "balancer-whitelists", "selector": ["proxy"] }],
                "rules": [{
                    "type": "field",
                    "domain": ["domain:example.com"],
                    "balancerTag": "balancer-whitelists"
                }]
            }
        });
        let config = tun_config(&base, false);

        assert_eq!(
            config["routing"]["balancers"][0]["tag"],
            "balancer-whitelists"
        );
        let rules = config["routing"]["rules"].as_array().unwrap();
        assert!(rules
            .iter()
            .any(|rule| rule["balancerTag"] == "balancer-whitelists"));
    }

    #[test]
    fn vless_reality_config_has_reality_settings() {
        let profile = parse_link(
            "vless://uuid-1@example.com:443?security=reality&pbk=PUB&sid=abcd&sni=cdn.example.com&fp=chrome&flow=xtls-rprx-vision",
        )
        .unwrap();
        let config = build_config(&profile);
        let outbound = &config["outbounds"][0];
        assert_eq!(outbound["protocol"], "vless");
        assert_eq!(outbound["streamSettings"]["security"], "reality");
        assert_eq!(
            outbound["streamSettings"]["realitySettings"]["publicKey"],
            "PUB"
        );
        assert_eq!(
            outbound["settings"]["vnext"][0]["users"][0]["flow"],
            "xtls-rprx-vision"
        );
    }

    #[test]
    fn ws_config_sets_host_header() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=ws&path=%2Fws&host=cdn.test&security=tls&sni=cdn.test",
        )
        .unwrap();
        let config = build_config(&profile);
        let outbound = &config["outbounds"][0];
        assert_eq!(outbound["streamSettings"]["network"], "ws");
        assert_eq!(
            outbound["streamSettings"]["wsSettings"]["headers"]["Host"],
            "cdn.test"
        );
        assert_eq!(
            outbound["streamSettings"]["tlsSettings"]["serverName"],
            "cdn.test"
        );
    }

    #[test]
    fn xhttp_config_sets_host_and_mode() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=xhttp&path=%2Fxh&host=cdn.test&security=tls&sni=cdn.test",
        )
        .unwrap();
        let config = build_config(&profile);
        let stream = &config["outbounds"][0]["streamSettings"];
        assert_eq!(stream["network"], "xhttp");
        assert_eq!(stream["xhttpSettings"]["path"], "/xh");
        assert_eq!(stream["xhttpSettings"]["host"], "cdn.test");
        assert_eq!(stream["xhttpSettings"]["mode"], "auto");
    }

    #[test]
    fn tls_defaults_to_a_browser_fingerprint() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=ws&path=%2Fws&host=cdn.test&security=tls&sni=cdn.test",
        )
        .unwrap();
        let config = build_config(&profile);
        assert_eq!(
            config["outbounds"][0]["streamSettings"]["tlsSettings"]["fingerprint"],
            "chrome"
        );
    }

    #[test]
    fn tls_keeps_the_requested_fingerprint() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=ws&path=%2Fws&host=cdn.test&security=tls&sni=cdn.test&fp=firefox",
        )
        .unwrap();
        let config = build_config(&profile);
        assert_eq!(
            config["outbounds"][0]["streamSettings"]["tlsSettings"]["fingerprint"],
            "firefox"
        );
    }

    #[test]
    fn tcp_header_obfs_is_emitted() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=tcp&headerType=http&host=cdn.test&path=%2Fobfs&security=tls&sni=cdn.test",
        )
        .unwrap();
        let config = build_config(&profile);
        let header = &config["outbounds"][0]["streamSettings"]["tcpSettings"]["header"];
        assert_eq!(header["type"], "http");
        assert_eq!(header["request"]["path"][0], "/obfs");
        assert_eq!(header["request"]["headers"]["Host"][0], "cdn.test");
    }

    #[test]
    fn plain_tcp_has_no_header_block() {
        let profile = parse_link("vless://uuid-1@1.2.3.4:443?security=tls").unwrap();
        let config = build_config(&profile);
        assert!(config["outbounds"][0]["streamSettings"]
            .get("tcpSettings")
            .is_none());
    }

    #[test]
    fn ws_early_data_is_emitted() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=ws&path=%2Fws&host=cdn.test&security=tls&sni=cdn.test&ed=2048&eh=Sec-WebSocket-Protocol",
        )
        .unwrap();
        let config = build_config(&profile);
        let ws = &config["outbounds"][0]["streamSettings"]["wsSettings"];
        assert_eq!(ws["maxEarlyData"], 2048);
        assert_eq!(ws["earlyDataHeaderName"], "Sec-WebSocket-Protocol");
    }

    #[test]
    fn broken_early_data_is_dropped() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=ws&path=%2Fws&security=tls&sni=cdn.test&ed=lots",
        )
        .unwrap();
        let config = build_config(&profile);
        assert!(config["outbounds"][0]["streamSettings"]["wsSettings"]
            .get("maxEarlyData")
            .is_none());
    }

    #[test]
    fn grpc_multi_mode_is_emitted() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=grpc&serviceName=svc&mode=multi&security=tls&sni=cdn.test",
        )
        .unwrap();
        let config = build_config(&profile);
        let grpc = &config["outbounds"][0]["streamSettings"]["grpcSettings"];
        assert_eq!(grpc["serviceName"], "svc");
        assert_eq!(grpc["multiMode"], true);
    }

    #[test]
    fn xhttp_mode_and_extra_come_from_the_link() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=xhttp&path=%2Fxh&host=cdn.test&mode=packet-up&security=tls&sni=cdn.test&extra=%7B%22xPaddingBytes%22%3A%22100-1000%22%7D",
        )
        .unwrap();
        let config = build_config(&profile);
        let xhttp = &config["outbounds"][0]["streamSettings"]["xhttpSettings"];
        assert_eq!(xhttp["mode"], "packet-up");
        assert_eq!(xhttp["extra"]["xPaddingBytes"], "100-1000");
    }

    #[test]
    fn xhttp_unknown_mode_falls_back_to_auto() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=xhttp&security=tls&sni=cdn.test&mode=teleport",
        )
        .unwrap();
        let config = build_config(&profile);
        assert_eq!(
            config["outbounds"][0]["streamSettings"]["xhttpSettings"]["mode"],
            "auto"
        );
    }

    #[test]
    fn httpupgrade_config_sets_host_and_path() {
        let profile = parse_link(
            "vless://uuid-1@1.2.3.4:443?type=httpupgrade&path=%2Fup&host=cdn.test&security=tls&sni=cdn.test",
        )
        .unwrap();
        let config = build_config(&profile);
        let stream = &config["outbounds"][0]["streamSettings"];
        assert_eq!(stream["network"], "httpupgrade");
        assert_eq!(stream["httpupgradeSettings"]["path"], "/up");
        assert_eq!(stream["httpupgradeSettings"]["host"], "cdn.test");
    }

    #[test]
    fn inbounds_listen_on_loopback() {
        let profile = parse_link("trojan://pass@example.org:443").unwrap();
        let config = build_config(&profile);
        for inbound in config["inbounds"].as_array().unwrap() {
            assert_eq!(inbound["listen"], "127.0.0.1");
        }
    }

    #[test]
    fn hysteria2_link_becomes_a_quic_outbound() {
        let profile = parse_link(
            "hysteria2://secret@example.org:443/?sni=cdn.test&obfs=salamander&obfs-password=pass",
        )
        .unwrap();
        let config = build_config(&profile);
        let outbound = &config["outbounds"][0];
        assert_eq!(outbound["protocol"], "hysteria");
        assert_eq!(outbound["settings"]["address"], "example.org");
        assert_eq!(
            outbound["streamSettings"]["hysteriaSettings"]["auth"],
            "secret"
        );
        assert_eq!(
            outbound["streamSettings"]["tlsSettings"]["serverName"],
            "cdn.test"
        );
        assert_eq!(
            outbound["streamSettings"]["finalmask"]["udp"][0]["type"],
            "salamander"
        );
    }

    #[test]
    fn hysteria_self_signed_uses_a_certificate_pin() {
        // Xray 26 dropped allowInsecure; Hysteria's pinSHA256 is the way in.
        let profile = parse_link(
            "hysteria2://secret@example.org:443/?sni=example.org&insecure=1&pinSHA256=ABC123",
        )
        .unwrap();
        let config = build_config(&profile);
        let tls = &config["outbounds"][0]["streamSettings"]["tlsSettings"];
        assert_eq!(tls["pinnedPeerCertSha256"], "ABC123");
        assert!(tls.get("allowInsecure").is_none());

        let unpinned = parse_link("hysteria2://secret@example.org:443/?insecure=1").unwrap();
        let config = build_config(&unpinned);
        assert!(config["outbounds"][0]["streamSettings"]["tlsSettings"]
            .get("allowInsecure")
            .is_none());
    }

    #[test]
    fn tun_only_can_tunnel_listed_private_networks() {
        let mut base = build_config(&profile());
        let split = crate::SplitTunnel {
            mode: crate::SplitMode::Only,
            entries: vec!["10.0.0.0/8".into()],
        };
        apply_split(&mut base, &split);
        let config = tun_config(&base, false);
        let rules = config["routing"]["rules"].as_array().unwrap();
        assert!(!rules.iter().any(|rule| {
            rule["outboundTag"] == "direct" && rule["ip"] == routing::private_ranges()
        }));
        let listed = rules
            .iter()
            .position(|rule| rule["ip"] == json!(["10.0.0.0/8"]) && rule["outboundTag"] == "proxy")
            .expect("listed subnet rule");
        let catch_all = rules
            .iter()
            .position(|rule| rule["network"] == "tcp,udp" && rule["outboundTag"] == "direct")
            .expect("only catch-all");
        assert!(listed < catch_all);
    }

    #[test]
    fn tun_pins_hysteria_domains() {
        let profile = parse_link("hysteria2://secret@localhost:443/?sni=localhost").unwrap();
        let config = build_tun_config(&profile, false);
        let outbound = config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|outbound| outbound["protocol"] == "hysteria")
            .expect("hysteria outbound");
        assert_eq!(outbound["settings"]["address"], "127.0.0.1");
        assert_eq!(
            outbound["streamSettings"]["tlsSettings"]["serverName"],
            "localhost"
        );
    }

    #[test]
    fn tun_pins_outbound_domains() {
        // A domain outbound cannot resolve itself once the tunnel owns DNS.
        let mut config = serde_json::json!({
            "outbounds": [{
                "tag": "proxy",
                "protocol": "vless",
                "settings": { "vnext": [{ "address": "localhost", "port": 443 }] },
                "streamSettings": {
                    "security": "tls",
                    "tlsSettings": { "serverName": "" }
                }
            }]
        });
        pin_server_addresses(&mut config);
        let outbound = &config["outbounds"][0];
        assert_eq!(outbound["settings"]["vnext"][0]["address"], "127.0.0.1");
        assert_eq!(outbound["streamSettings"]["tlsSettings"]["serverName"], "localhost");
    }

    #[test]
    fn tun_keeps_outbound_ips() {
        let mut config = serde_json::json!({
            "outbounds": [{
                "tag": "proxy",
                "settings": { "vnext": [{ "address": "1.2.3.4", "port": 443 }] }
            }]
        });
        pin_server_addresses(&mut config);
        assert_eq!(config["outbounds"][0]["settings"]["vnext"][0]["address"], "1.2.3.4");
    }
}
