//! Builds the Headscale ACL policy from Wiredash's networks.
//!
//! Each network is one tag. Peers that carry the tag can reach each other on
//! all ports and nothing else. A network with full tunnel enabled may also use
//! exit nodes (`autogroup:internet`) and each advertised subnet.

use serde_json::{json, Value};

pub const EXIT_TAG: &str = "tag:exit-node";

pub struct NetworkPolicy {
    pub tag: String,
    pub full_tunnel: bool,
    /// Private subnets (CIDR) that this network may reach through a subnet router.
    pub subnets: Vec<String>,
}

pub fn build(owner: &str, networks: &[NetworkPolicy]) -> Value {
    let owners = json!([owner]);
    let mut tag_owners = serde_json::Map::new();
    tag_owners.insert(EXIT_TAG.to_string(), owners.clone());
    let mut acls = Vec::new();
    for n in networks {
        tag_owners.insert(n.tag.clone(), owners.clone());
        acls.push(json!({
            "action": "accept",
            "src": [n.tag],
            "dst": [format!("{}:*", n.tag)],
        }));
        for cidr in &n.subnets {
            acls.push(json!({
                "action": "accept",
                "src": [n.tag],
                "dst": [format!("{cidr}:*")],
            }));
        }
        if n.full_tunnel {
            acls.push(json!({
                "action": "accept",
                "src": [n.tag],
                "dst": ["autogroup:internet:*"],
            }));
        }
    }
    json!({ "tagOwners": tag_owners, "acls": acls })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(tag: &str, full: bool) -> NetworkPolicy {
        NetworkPolicy {
            tag: tag.into(),
            full_tunnel: full,
            subnets: vec![],
        }
    }

    #[test]
    fn isolated_network_only_reaches_itself() {
        let p = build("wiredash@", &[net("tag:a", false), net("tag:b", false)]);
        let acls = p["acls"].as_array().unwrap();
        assert_eq!(acls.len(), 2);
        assert_eq!(acls[0]["src"][0], "tag:a");
        assert_eq!(acls[0]["dst"][0], "tag:a:*");
        assert_eq!(acls[1]["dst"][0], "tag:b:*");
    }

    #[test]
    fn full_tunnel_adds_internet_rule_for_that_network_only() {
        let p = build("wiredash@", &[net("tag:a", true), net("tag:b", false)]);
        let acls = p["acls"].as_array().unwrap();
        let internet: Vec<_> = acls
            .iter()
            .filter(|a| a["dst"][0] == "autogroup:internet:*")
            .collect();
        assert_eq!(internet.len(), 1);
        assert_eq!(internet[0]["src"][0], "tag:a");
    }

    #[test]
    fn subnets_are_reachable_only_from_their_own_network() {
        let mut a = net("tag:a", false);
        a.subnets = vec!["192.168.10.0/24".into(), "10.20.0.0/16".into()];
        let p = build("wiredash@", &[a, net("tag:b", false)]);
        let acls = p["acls"].as_array().unwrap();
        let subnet_rules: Vec<_> = acls
            .iter()
            .filter(|r| r["dst"][0].as_str().unwrap().contains('/'))
            .collect();
        assert_eq!(subnet_rules.len(), 2);
        assert!(subnet_rules.iter().all(|r| r["src"][0] == "tag:a"));
        assert_eq!(subnet_rules[0]["dst"][0], "192.168.10.0/24:*");
        assert_eq!(subnet_rules[1]["dst"][0], "10.20.0.0/16:*");
    }

    #[test]
    fn every_tag_has_an_owner() {
        let p = build("wiredash@", &[net("tag:a", false)]);
        assert_eq!(p["tagOwners"]["tag:a"][0], "wiredash@");
        assert_eq!(p["tagOwners"][EXIT_TAG][0], "wiredash@");
    }

    #[test]
    fn no_networks_means_no_access() {
        let p = build("wiredash@", &[]);
        assert!(p["acls"].as_array().unwrap().is_empty());
    }
}
