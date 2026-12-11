//! Port of `Webkul\Shop\Traits\ValidatesExternalUrl`: an external link is served only when it is
//! http(s) and every address its host resolves to is public.

use std::net::IpAddr;

/// `parse_url($url)`'s `scheme` and `host`, `None` when either is missing.
fn scheme_and_host(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_and_port = authority.rsplit('@').next().unwrap_or_default();

    let host = match host_and_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => host_and_port.split(':').next().unwrap_or_default(),
    };

    if scheme.is_empty() || host.is_empty() {
        return None;
    }

    Some((scheme.to_owned(), host.to_owned()))
}

/// `isBlockedIp($ip)`: `FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE` refuse it.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();

            ip.is_private() || first == 0 || first == 127 || (first == 169 && second == 254) || first >= 240
        }
        IpAddr::V6(ip) => {
            let segments = ip.segments();

            ip.is_loopback()
                || ip.is_unspecified()
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || ip.to_ipv4_mapped().is_some()
        }
    }
}

/// `validateExternalUrl($url)`.
pub async fn validate_external_url(url: &str) -> bool {
    let Some((scheme, host)) = scheme_and_host(url) else {
        return false;
    };

    if scheme != "http" && scheme != "https" {
        return false;
    }

    // `dns_get_record` looks a name up; an address literal has no A or AAAA record.
    if host.parse::<IpAddr>().is_ok() {
        return false;
    }

    let Ok(addresses) = tokio::net::lookup_host((host.as_str(), 0)).await else {
        return false;
    };
    let addresses: Vec<IpAddr> = addresses.map(|address| address.ip()).collect();

    if addresses.is_empty() {
        return false;
    }

    !addresses.into_iter().any(is_blocked_ip)
}
