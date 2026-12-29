//! Minimal IPv4 CIDR handling for network subnets.

use std::net::Ipv4Addr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    pub addr: u32,
    pub prefix: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CidrError {
    Format,
    HostBitsSet,
    TooBroad,
    NotPrivate,
}

impl std::fmt::Display for CidrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CidrError::Format => "subnet must look like 192.168.10.0/24",
            CidrError::HostBitsSet => "the address has host bits set, use the network address (for example 192.168.10.0/24)",
            CidrError::TooBroad => "subnet is too broad, the prefix must be /8 to /30",
            CidrError::NotPrivate => "only private ranges are allowed (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16)",
        })
    }
}

impl Cidr {
    fn mask(prefix: u8) -> u32 {
        if prefix == 0 {
            0
        } else {
            u32::MAX << (32 - prefix as u32)
        }
    }

    /// Parses and validates a private IPv4 subnet in CIDR notation.
    pub fn parse(input: &str) -> Result<Self, CidrError> {
        let (ip, prefix) = input.trim().split_once('/').ok_or(CidrError::Format)?;
        let ip: Ipv4Addr = ip.parse().map_err(|_| CidrError::Format)?;
        let prefix: u8 = prefix.parse().map_err(|_| CidrError::Format)?;
        if prefix > 32 {
            return Err(CidrError::Format);
        }
        if !(8..=30).contains(&prefix) {
            return Err(CidrError::TooBroad);
        }
        let addr = u32::from(ip);
        if addr & Self::mask(prefix) != addr {
            return Err(CidrError::HostBitsSet);
        }
        let cidr = Cidr { addr, prefix };
        const PRIVATE: [(u32, u8); 3] = [(0x0A00_0000, 8), (0xAC10_0000, 12), (0xC0A8_0000, 16)];
        if !PRIVATE
            .iter()
            .any(|(a, p)| *p <= prefix && addr & Self::mask(*p) == *a)
        {
            return Err(CidrError::NotPrivate);
        }
        Ok(cidr)
    }

    pub fn overlaps(&self, other: &Cidr) -> bool {
        let shorter = self.prefix.min(other.prefix);
        let mask = Self::mask(shorter);
        self.addr & mask == other.addr & mask
    }
}

impl std::fmt::Display for Cidr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", Ipv4Addr::from(self.addr), self.prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_private_ranges() {
        for ok in [
            "192.168.10.0/24",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "172.31.255.0/24",
            "10.20.0.0/16",
        ] {
            assert_eq!(Cidr::parse(ok).unwrap().to_string(), ok, "{ok}");
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(Cidr::parse("nope"), Err(CidrError::Format));
        assert_eq!(Cidr::parse("192.168.10.0"), Err(CidrError::Format));
        assert_eq!(Cidr::parse("192.168.10.0/33"), Err(CidrError::Format));
        assert_eq!(Cidr::parse("999.1.1.1/24"), Err(CidrError::Format));
        assert_eq!(Cidr::parse("192.168.10.5/24"), Err(CidrError::HostBitsSet));
    }

    #[test]
    fn rejects_public_and_broad_ranges() {
        assert_eq!(Cidr::parse("8.8.8.0/24"), Err(CidrError::NotPrivate));
        assert_eq!(Cidr::parse("100.64.0.0/10"), Err(CidrError::NotPrivate));
        assert_eq!(Cidr::parse("172.32.0.0/16"), Err(CidrError::NotPrivate));
        assert_eq!(Cidr::parse("0.0.0.0/0"), Err(CidrError::TooBroad));
        assert_eq!(Cidr::parse("10.0.0.0/7"), Err(CidrError::TooBroad));
        assert_eq!(Cidr::parse("10.0.0.0/32"), Err(CidrError::TooBroad));
    }

    #[test]
    fn detects_overlap() {
        let a = Cidr::parse("192.168.0.0/16").unwrap();
        let b = Cidr::parse("192.168.10.0/24").unwrap();
        let c = Cidr::parse("192.168.11.0/24").unwrap();
        let d = Cidr::parse("10.0.0.0/8").unwrap();
        assert!(a.overlaps(&b) && b.overlaps(&a));
        assert!(!b.overlaps(&c));
        assert!(!a.overlaps(&d));
        assert!(b.overlaps(&b));
    }
}
