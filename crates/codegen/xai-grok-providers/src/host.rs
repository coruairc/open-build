//! Origin parsing, normalization, and address-class policy.
//!
//! An [`Origin`] (scheme + lowercase ASCII host + normalized port) is THE
//! comparison primitive for key-to-host binding: equality is struct equality
//! on parsed components, never a string prefix/suffix check. A
//! [`HostBinding`] pairs an origin with the base-URL path prefix the backends
//! append their endpoint paths (`chat/completions`, `responses`, `messages`)
//! to.
//!
//! SSRF policy at config-load time (PITFALLS B3/B4): HTTPS is required for
//! non-loopback hosts; userinfo and fragments are rejected; loopback,
//! private, link-local, CGNAT, benchmark, and IPv4-mapped address classes are
//! rejected unless the provider explicitly sets `allow_local_provider`;
//! duplicated version segments (`/v1/v1`) are fatal. Connect-time DNS
//! validation (rebinding defense) is a later plan; hostname-to-IP resolution
//! is deliberately NOT performed here.

use std::net::IpAddr;
use std::str::FromStr;

/// The URL scheme of an origin. Only `http` (loopback/local only) and
/// `https` are accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OriginScheme {
    Http,
    Https,
}

impl OriginScheme {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
        }
    }

    /// The default port `port_or_known_default` normalizes to.
    pub fn default_port(&self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

impl std::fmt::Display for OriginScheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A normalized request origin: scheme, lowercase ASCII host (one trailing
/// dot stripped), and an explicit port with URL default ports normalized
/// (`:443` on https and no port compare equal).
///
/// Equality on this struct is the only sanctioned origin comparison.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    pub scheme: OriginScheme,
    pub host: String,
    pub port: u16,
}

impl Origin {
    /// Render `scheme://host:port` — no path, no query, no fragment, and
    /// never a credential. Safe for error text.
    pub fn authority(&self) -> String {
        format!("{}://{}:{}", self.scheme, self.host, self.port)
    }

    /// Parse a candidate URL into its normalized origin. `None` when the URL
    /// has no host or a non-http(s) scheme (such a candidate can never match
    /// a bound origin).
    pub fn from_url(url: &url::Url) -> Option<Self> {
        let scheme = match url.scheme() {
            "https" => OriginScheme::Https,
            "http" => OriginScheme::Http,
            _ => return None,
        };
        let host = normalize_host(url.host()?)?;
        let port = url
            .port_or_known_default()
            .unwrap_or_else(|| scheme.default_port());
        Some(Self { scheme, host, port })
    }

    /// Whether `candidate` may receive a credential bound to this origin.
    /// Compares scheme, normalized host, and normalized port only; the error
    /// carries both origins for the message and never the key or path.
    pub fn authorize(&self, candidate: &url::Url) -> Result<(), OriginMismatch> {
        let found = Self::from_url(candidate);
        if found.as_ref() == Some(self) {
            Ok(())
        } else {
            Err(OriginMismatch {
                expected: self.clone(),
                found,
            })
        }
    }
}

/// Lowercase ASCII host with a single trailing dot stripped; `None` when the
/// result is empty. IP literals render through their canonical `Display`.
fn normalize_host(host: url::Host<&str>) -> Option<String> {
    let mut text = match host {
        url::Host::Domain(domain) => domain.to_ascii_lowercase(),
        url::Host::Ipv4(v4) => v4.to_string(),
        url::Host::Ipv6(v6) => v6.to_string(),
    };
    if text.ends_with('.') {
        text.pop();
    }
    (!text.is_empty()).then_some(text)
}

impl std::fmt::Display for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.authority())
    }
}

/// A candidate URL whose origin differs from the bound origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginMismatch {
    pub expected: Origin,
    /// `None` when the candidate could not be normalized to an origin at all
    /// (no host, unsupported scheme).
    pub found: Option<Origin>,
}

impl std::fmt::Display for OriginMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.found {
            Some(found) => write!(
                f,
                "origin mismatch: expected {}, found {}",
                self.expected.authority(),
                found.authority()
            ),
            None => write!(
                f,
                "origin mismatch: expected {}, found a URL with no http(s) host",
                self.expected.authority()
            ),
        }
    }
}

impl std::error::Error for OriginMismatch {}

/// Why a base URL was rejected. Every variant renders the config field it
/// was raised for (see [`HostBinding::parse_named`]); the address/scheme
/// rejections additionally render the **normalized host**, which is never a
/// credential channel. **No variant carries or renders the raw input URL,
/// its path, or its scheme token**: a user may type a credential into any
/// part of `base_url` (path-embedded keys are a real pattern), and these
/// strings reach the terminal and error logs (T-09-03).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OriginError {
    /// `message` is the `url` crate's static error description; it never
    /// echoes the input.
    #[error("{field}: not a valid URL ({message})")]
    Parse { field: String, message: String },
    #[error("{field}: the URL has an empty host")]
    EmptyHost { field: String },
    #[error("{field}: a base URL must not contain userinfo (user:pass@host)")]
    UserInfo { field: String },
    #[error("{field}: a base URL must not contain a #fragment")]
    Fragment { field: String },
    #[error(
        "{field}: a base URL must not contain a ?query; query parameters belong in the \
         provider's query_params table"
    )]
    Query { field: String },
    // The scheme token is not echoed: the url crate would render it
    // lowercased, leaking whatever the user typed before `://`.
    #[error("{field}: unsupported scheme; only http and https are allowed")]
    UnsupportedScheme { field: String },
    #[error(
        "{field}: `http://` is not allowed for the non-loopback host `{host}`; use https \
         (or http on loopback with allow_local_provider)"
    )]
    InsecureScheme { field: String, host: String },
    #[error(
        "{field}: `{host}` is in a loopback/private/link-local/CGNAT/benchmark/IPv4-mapped \
         address class; set allow_local_provider = true on this provider to allow it"
    )]
    PrivateAddress { field: String, host: String },
    // The path is not echoed: path-embedded keys are a real pattern, so the
    // raw path is as much a credential channel as userinfo.
    #[error(
        "{field}: duplicated version segment in the path; the base URL must carry the version \
         segment once (e.g. /v1), the backend appends its own endpoint path"
    )]
    DuplicateVersionSegment { field: String },
}

impl OriginError {
    /// The config field this error was raised for.
    pub fn field(&self) -> &str {
        match self {
            Self::Parse { field, .. }
            | Self::EmptyHost { field, .. }
            | Self::UserInfo { field, .. }
            | Self::Fragment { field, .. }
            | Self::Query { field }
            | Self::UnsupportedScheme { field, .. }
            | Self::InsecureScheme { field, .. }
            | Self::PrivateAddress { field, .. }
            | Self::DuplicateVersionSegment { field, .. } => field,
        }
    }
}

/// A validated base URL: the normalized [`Origin`] plus the path prefix the
/// backend endpoint paths are appended to (`""`, `/v1`, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostBinding {
    pub origin: Origin,
    /// Normalized path prefix: no trailing slash, empty when the URL had none.
    /// Case is preserved.
    pub path_prefix: String,
}

impl HostBinding {
    /// Parse and validate a base URL. `allow_local` is the provider's
    /// `allow_local_provider` flag; when false, denied address classes and
    /// `http://` on non-loopback hosts are rejected.
    pub fn parse(raw: &str, allow_local: bool) -> Result<Self, OriginError> {
        Self::parse_named("base_url", raw, allow_local)
    }

    /// [`Self::parse`] with the config field name embedded in every error.
    ///
    /// No error path echoes `raw`: the user may have typed a credential into
    /// the URL, and these strings reach the terminal and error logs.
    pub fn parse_named(field: &str, raw: &str, allow_local: bool) -> Result<Self, OriginError> {
        // The `url` crate's `ParseError` Display is a static per-variant
        // description ("invalid port number", "empty host", ...); it does not
        // echo the input.
        let url = url::Url::parse(raw).map_err(|e| OriginError::Parse {
            field: field.to_owned(),
            message: e.to_string(),
        })?;
        if !url.username().is_empty() || url.password().is_some() {
            return Err(OriginError::UserInfo {
                field: field.to_owned(),
            });
        }
        if url.fragment().is_some() {
            return Err(OriginError::Fragment {
                field: field.to_owned(),
            });
        }
        // A query is rejected, never silently dropped: the binding normalizes
        // to origin + path prefix, and a dropped query would send requests to
        // a different effective URL than the one the user validated. Request
        // parameters belong in the provider's `query_params` table.
        if url.query().is_some() {
            return Err(OriginError::Query {
                field: field.to_owned(),
            });
        }
        let scheme = match url.scheme() {
            "https" => OriginScheme::Https,
            "http" => OriginScheme::Http,
            // The token itself is not echoed (see the variant docs).
            _ => {
                return Err(OriginError::UnsupportedScheme {
                    field: field.to_owned(),
                });
            }
        };
        let host = url
            .host()
            .and_then(normalize_host)
            .ok_or_else(|| OriginError::EmptyHost {
                field: field.to_owned(),
            })?;
        // `http` is for loopback/local development only, and only with the
        // provider's explicit `allow_local_provider` opt-in.
        let loopback = host == "localhost"
            || IpAddr::from_str(&host).is_ok_and(|ip| match ip {
                IpAddr::V4(v4) => v4.is_loopback(),
                IpAddr::V6(v6) => v6.is_loopback(),
            });
        if scheme == OriginScheme::Http && !(loopback || allow_local) {
            return Err(OriginError::InsecureScheme {
                field: field.to_owned(),
                host: host.clone(),
            });
        }
        if !origin_allowed(&host, allow_local) {
            return Err(OriginError::PrivateAddress {
                field: field.to_owned(),
                host: host.clone(),
            });
        }
        if has_duplicate_version_segment(url.path()) {
            return Err(OriginError::DuplicateVersionSegment {
                field: field.to_owned(),
            });
        }
        let port = url
            .port_or_known_default()
            .unwrap_or_else(|| scheme.default_port());
        let path_prefix = url.path().trim_end_matches('/').to_owned();
        Ok(Self {
            origin: Origin { scheme, host, port },
            path_prefix,
        })
    }

    /// The normalized URL form: `scheme://host:port` plus the path prefix.
    pub fn normalized_url(&self) -> String {
        format!("{}{}", self.origin.authority(), self.path_prefix)
    }
}

impl std::fmt::Display for HostBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.normalized_url())
    }
}

/// Whether a host literal may receive requests when `allow_local` is false.
///
/// `localhost` counts as loopback. IP literals are classified by address
/// class; DNS names are accepted here and validated at connect time (a later
/// plan). With `allow_local` everything is accepted — the flag is the
/// provider's explicit opt-in for local development servers.
pub fn origin_allowed(host: &str, allow_local: bool) -> bool {
    if allow_local {
        return true;
    }
    if host.eq_ignore_ascii_case("localhost") {
        return false;
    }
    match IpAddr::from_str(host) {
        Ok(ip) => !is_denied_address_class(ip),
        // DNS names are accepted at config-load time; connect-time DNS
        // validation (rebinding defense) is a later plan.
        Err(_) => true,
    }
}

/// Whether an IP literal is in a denied address class: loopback (127.0.0.0/8,
/// ::1), private (10/8, 172.16/12, 192.168/16), link-local (169.254/16,
/// fe80::/10), CGNAT (100.64/10), benchmark (198.18/15), unspecified, unique
/// local (fc00::/7), any IPv4-mapped IPv6 form, or an IPv6 transition prefix
/// (NAT64 `64:ff9b::/96`, RFC 8215 local-use NAT64 `64:ff9b:1::/48`, 6to4
/// `2002::/16`, IPv4-compatible `::/96`, SIIT translated `::ffff:0:0:0/96`)
/// whose embedded IPv4 address is itself in a denied class.
fn is_denied_address_class(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_denied_v4_octets(v4.octets()),
        IpAddr::V6(v6) => {
            if v6.is_loopback() || v6.is_unspecified() {
                return true;
            }
            // Any IPv4-mapped IPv6 form is rejected outright: it is a
            // classic filter-evasion spelling of a denied v4 address.
            if v6.to_ipv4_mapped().is_some() {
                return true;
            }
            let [s0, s1, s2, s3, s4, s5, s6, s7] = v6.segments();
            // Unique local addresses fc00::/7.
            if s0 & 0xfe00 == 0xfc00 {
                return true;
            }
            // NAT64: the well-known prefix 64:ff9b::/96 and the RFC 8215
            // local-use prefix 64:ff9b:1::/48 (whose middle bits are locally
            // assigned). The embedded IPv4 is the final 32 bits; classify it
            // with the v4 rules.
            if s0 == 0x0064
                && s1 == 0xff9b
                && ((s2 == 0 && s3 == 0 && s4 == 0 && s5 == 0) || s2 == 1)
            {
                return is_denied_embedded_v4(s6, s7);
            }
            // SIIT IPv4-translated ::ffff:0:0:0/96: the embedded IPv4 is the
            // final 32 bits.
            if s0 == 0 && s1 == 0 && s2 == 0 && s3 == 0 && s4 == 0xffff && s5 == 0 {
                return is_denied_embedded_v4(s6, s7);
            }
            // 6to4 2002::/16: the embedded IPv4 is the first 32 bits after
            // the prefix.
            if s0 == 0x2002 {
                return is_denied_embedded_v4(s1, s2);
            }
            // IPv4-compatible ::/96 (deprecated): the embedded IPv4 is the
            // final 32 bits. (:: and ::1 were handled above.)
            if s0 == 0 && s1 == 0 && s2 == 0 && s3 == 0 && s4 == 0 && s5 == 0 {
                return is_denied_embedded_v4(s6, s7);
            }
            // fe80::/10 link-local.
            s0 & 0xffc0 == 0xfe80
        }
    }
}

/// Classify the IPv4 address embedded in an IPv6 transition address, given as
/// its two high/low 16-bit halves.
fn is_denied_embedded_v4(high: u16, low: u16) -> bool {
    let [a, b] = high.to_be_bytes();
    let [c, d] = low.to_be_bytes();
    is_denied_v4_octets([a, b, c, d])
}

fn is_denied_v4_octets([a, b, _, _]: [u8; 4]) -> bool {
    a == 0                                     // "this" network 0.0.0.0/8
        || a == 127                            // loopback 127.0.0.0/8
        || a == 10                             // private 10.0.0.0/8
        || (a == 172 && (16..=31).contains(&b)) // private 172.16.0.0/12
        || (a == 192 && b == 168)              // private 192.168.0.0/16
        || (a == 169 && b == 254)              // link-local 169.254.0.0/16
        || (a == 100 && (64..=127).contains(&b)) // CGNAT 100.64.0.0/10
        || (a == 198 && (18..=19).contains(&b)) // benchmark 198.18.0.0/15
}

/// Whether a path carries a duplicated version segment (`/v1/v1`, `/v2/v1`).
/// A version segment is `v` followed by one or more digits; `/v1beta` is not
/// one.
fn has_duplicate_version_segment(path: &str) -> bool {
    fn is_version(segment: &str) -> bool {
        let Some(rest) = segment.strip_prefix('v') else {
            return false;
        };
        !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
    }
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    segments
        .iter()
        .zip(segments.iter().skip(1))
        .any(|(a, b)| is_version(a) && is_version(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> Result<HostBinding, OriginError> {
        HostBinding::parse(raw, false)
    }

    fn parse_local(raw: &str) -> Result<HostBinding, OriginError> {
        HostBinding::parse(raw, true)
    }

    #[test]
    fn origin_normalizes_scheme_host_and_port() {
        let binding = parse("https://API.Example.COM:443/v1").expect("must parse");
        assert_eq!(binding.origin.scheme, OriginScheme::Https);
        assert_eq!(binding.origin.host, "api.example.com");
        assert_eq!(binding.origin.port, 443);
        assert_eq!(binding.path_prefix, "/v1");
        assert_eq!(binding.origin.authority(), "https://api.example.com:443");
        assert_eq!(binding.normalized_url(), "https://api.example.com:443/v1");

        // Default ports normalize: `:443` on https and no port compare equal.
        let implicit = parse("https://api.example.com/v1").expect("must parse");
        assert_eq!(implicit.origin, binding.origin);

        // A single trailing dot is stripped and compares equal.
        let dotted = parse("https://api.example.com./v1").expect("must parse");
        assert_eq!(dotted.origin, binding.origin);

        // http normalizes to 80.
        let http = parse_local("http://127.0.0.1:80/x").expect("must parse");
        let http_implicit = parse_local("http://127.0.0.1/x").expect("must parse");
        assert_eq!(http.origin, http_implicit.origin);
        assert_eq!(http.origin.port, 80);

        // Path prefixes keep their case; the root path normalizes to empty.
        assert_eq!(
            parse("https://a.example/V1/Beta").unwrap().path_prefix,
            "/V1/Beta"
        );
        assert_eq!(parse("https://a.example").unwrap().path_prefix, "");
        assert_eq!(parse("https://a.example/").unwrap().path_prefix, "");
        assert_eq!(parse("https://a.example/v1/").unwrap().path_prefix, "/v1");

        // Origin equality is the comparison primitive; a lookalike never matches.
        assert_ne!(
            parse("https://api.example.com").unwrap().origin,
            parse("https://api.example.com.evil.test").unwrap().origin
        );
        assert_ne!(
            parse("https://api.example.com:444").unwrap().origin,
            parse("https://api.example.com:443").unwrap().origin
        );
    }

    #[test]
    fn rejects_userinfo_fragments_and_bad_schemes() {
        assert!(matches!(
            parse("https://user:pass@api.example.com"),
            Err(OriginError::UserInfo { .. })
        ));
        assert!(matches!(
            parse("https://user@api.example.com"),
            Err(OriginError::UserInfo { .. })
        ));
        assert!(matches!(
            parse("https://api.example.com/#frag"),
            Err(OriginError::Fragment { .. })
        ));
        assert!(matches!(
            parse("ftp://api.example.com"),
            Err(OriginError::UnsupportedScheme { .. })
        ));
        // A userinfo lookalike: the real host is evil.test and userinfo is rejected anyway.
        assert!(matches!(
            parse("https://api.example.com@evil.test"),
            Err(OriginError::UserInfo { .. })
        ));
        // Empty host.
        assert!(
            matches!(
                parse("https://"),
                Err(OriginError::Parse { .. }) | Err(OriginError::EmptyHost { .. })
            ),
            "an empty host must not parse"
        );
        assert!(matches!(
            parse("https://./v1"),
            Err(OriginError::EmptyHost { .. })
        ));
        // The field name reaches the error text.
        let error = HostBinding::parse_named("api_base_url", "ftp://x.example", false)
            .expect_err("ftp must be rejected");
        assert_eq!(error.field(), "api_base_url");
        assert!(error.to_string().contains("api_base_url"), "{error}");
    }

    #[test]
    fn rejects_duplicate_version_segments() {
        for bad in [
            "https://api.example.com/v1/v1",
            "https://api.example.com/v2/v1",
            "https://api.example.com/v1/v2/messages",
        ] {
            assert!(
                matches!(parse(bad), Err(OriginError::DuplicateVersionSegment { .. })),
                "{bad} must be rejected as a duplicated version segment"
            );
        }
        for ok in [
            "https://api.example.com/v1",
            "https://api.example.com/v1beta",
            "https://api.example.com/v1/messages",
            "https://api.example.com/api/v1/v1notes",
        ] {
            assert!(parse(ok).is_ok(), "{ok} must parse");
        }
    }

    #[test]
    fn rejects_http_for_non_loopback() {
        assert!(matches!(
            parse("http://api.example.com/v1"),
            Err(OriginError::InsecureScheme { .. })
        ));
        // allow_local opens http too (local development servers).
        assert!(parse_local("http://api.example.com/v1").is_ok());
        // Loopback http still needs allow_local for the address class.
        assert!(matches!(
            parse("http://127.0.0.1:8080/v1"),
            Err(OriginError::PrivateAddress { .. })
        ));
        assert!(parse_local("http://127.0.0.1:8080/v1").is_ok());
        assert!(parse_local("http://localhost:8080/v1").is_ok());
    }

    #[test]
    fn address_classes_require_allow_local() {
        let denied = [
            "https://127.0.0.1",
            "https://127.5.6.7",
            "https://10.0.0.1",
            "https://172.16.0.1",
            "https://172.31.255.255",
            "https://192.168.1.1",
            "https://169.254.169.254",
            "https://100.64.0.1",
            "https://100.127.255.255",
            "https://198.18.0.1",
            "https://198.19.255.255",
            "https://[::1]",
            "https://[fe80::1]",
            "https://[::ffff:169.254.169.254]",
            "https://[::ffff:8.8.8.8]",
            "https://localhost",
            "https://LOCALHOST.",
        ];
        for raw in denied {
            assert!(
                matches!(parse(raw), Err(OriginError::PrivateAddress { .. })),
                "{raw} must be rejected without allow_local"
            );
            assert!(
                parse_local(raw).is_ok(),
                "{raw} must parse with allow_local"
            );
        }
        // Boundaries just outside the denied ranges stay allowed.
        for ok in [
            "https://172.15.0.1",
            "https://172.32.0.1",
            "https://100.63.0.1",
            "https://100.128.0.1",
            "https://198.17.0.1",
            "https://198.20.0.1",
            "https://11.0.0.1",
            "https://8.8.8.8",
            "https://[2001:4860:4860::8888]",
        ] {
            assert!(parse(ok).is_ok(), "{ok} must parse without allow_local");
        }
        // The exported policy helper agrees with parse.
        assert!(!origin_allowed("127.0.0.1", false));
        assert!(origin_allowed("127.0.0.1", true));
        assert!(!origin_allowed("localhost", false));
        assert!(origin_allowed("localhost", true));
        assert!(!origin_allowed("::1", false));
        assert!(origin_allowed("api.example.com", false));
    }

    #[test]
    fn ipv6_transition_and_ula_classes_require_allow_local() {
        let denied = [
            "https://[fd00::1]",              // ULA fc00::/7
            "https://[fc00::1]",              // ULA fc00::/7
            "https://[64:ff9b::a9fe:a9fe]",   // NAT64 64:ff9b::/96 embedding 169.254.169.254
            "https://[64:ff9b:1::a9fe:a9fe]", // RFC 8215 local-use NAT64 embedding 169.254.169.254
            "https://[::ffff:0:a9fe:a9fe]",   // SIIT translated embedding 169.254.169.254
            "https://[::127.0.0.1]",          // IPv4-compatible embedding loopback
            "https://[::a9fe:a9fe]",          // IPv4-compatible embedding 169.254.169.254
            "https://[2002:a9fe:a9fe::1]",    // 6to4 embedding 169.254.169.254
            "https://[2002:0a00:0001::1]",    // 6to4 embedding 10.0.0.1
        ];
        for raw in denied {
            assert!(
                matches!(parse(raw), Err(OriginError::PrivateAddress { .. })),
                "{raw} must be rejected without allow_local"
            );
            assert!(
                parse_local(raw).is_ok(),
                "{raw} must parse with allow_local"
            );
        }
        // A transition address embedding a PUBLIC IPv4 stays usable: the
        // embedded address runs through the same IPv4 class check.
        for ok in [
            "https://[64:ff9b::808:808]",
            "https://[64:ff9b:1::808:808]",
            "https://[::ffff:0:808:808]",
            "https://[2002:0808:0808::1]",
            "https://[::808:808]",
        ] {
            assert!(parse(ok).is_ok(), "{ok} embeds a public IPv4");
        }
    }

    /// T-09-03: an [`OriginError`] renders the config field (and, where safe,
    /// the normalized host) — never the raw input. A user may type a
    /// credential into `base_url` (including into the path or a custom
    /// scheme), and these strings reach the terminal and `tracing::error!`
    /// logs. Checks are case-insensitive: the url crate lowercases what it
    /// echoes, so a case-sensitive probe would miss the leak.
    #[test]
    fn error_display_never_echoes_the_raw_input() {
        let cases = [
            // userinfo: the password must not render
            "https://user:SECRETPW@h.example/v1",
            // fragment: the token must not render
            "https://h.example/v1#SECRETTOKEN",
            // url-crate parse failure: neither path nor the bad port render
            "https://h.example:NOTAPORT/SECRETPATH",
            // empty host at url-parse time: the userinfo secret must not render
            "https://SECRETPW@",
            // duplicated version segment: the path (a real key-in-path shape)
            // must not render
            "https://h.example/v1/v1/SECRETPATH",
            // unsupported scheme: the scheme token must not render in any case
            "SECRETSCHEME://h.example",
        ];
        for raw in cases {
            let error = HostBinding::parse_named("base_url", raw, false)
                .err()
                .unwrap_or_else(|| panic!("{raw} must be rejected"));
            assert_eq!(error.field(), "base_url");
            let text = error.to_string();
            let lowered = text.to_ascii_lowercase();
            for secret in [
                "SECRETPW",
                "SECRETTOKEN",
                "SECRETPATH",
                "SECRETSCHEME",
                "NOTAPORT",
                "h.example",
            ] {
                assert!(
                    !lowered.contains(&secret.to_ascii_lowercase()),
                    "{raw} rendered into: {text}"
                );
            }
            assert!(text.contains("base_url"), "the field is named: {text}");
        }
        // Pin the exact variants the two new probes hit, so a future reorder
        // cannot make them pass by failing for an unrelated reason.
        assert!(matches!(
            HostBinding::parse_named("base_url", "https://h.example/v1/v1/x", false),
            Err(OriginError::DuplicateVersionSegment { .. })
        ));
        assert!(matches!(
            HostBinding::parse_named("base_url", "ftp://h.example", false),
            Err(OriginError::UnsupportedScheme { .. })
        ));
        // The normalized EmptyHost path renders the field, not the URL.
        let error = HostBinding::parse_named("api_base_url", "https://./v1", false)
            .expect_err("a dot-only host is empty");
        assert!(matches!(error, OriginError::EmptyHost { .. }));
        assert_eq!(error.field(), "api_base_url");
        assert!(
            !error.to_string().contains("https://."),
            "no raw input echo: {error}"
        );
    }

    #[test]
    fn unspecified_and_wildcard_addresses_require_allow_local() {
        for raw in [
            "https://[::]",
            "https://0.0.0.0",
            "https://[::ffff:127.0.0.1]",
        ] {
            assert!(
                matches!(parse(raw), Err(OriginError::PrivateAddress { .. })),
                "{raw} must be rejected without allow_local"
            );
            assert!(
                parse_local(raw).is_ok(),
                "{raw} must parse with allow_local"
            );
        }
    }

    #[test]
    fn rejects_query_in_base_url() {
        let error =
            HostBinding::parse_named("base_url", "https://api.example.com/v1?key=secret", false)
                .expect_err("a query string is never part of a base URL");
        assert_eq!(error.field(), "base_url");
        let text = error.to_string();
        assert!(text.contains("base_url"), "{text}");
        assert!(text.contains("query"), "{text}");
        assert!(
            !text.contains("secret"),
            "the rejected value renders the URL; keep credentials out of it: {text}"
        );

        // Rejected, never silently dropped: the parse fails outright.
        assert!(parse("https://api.example.com/v1?x=1").is_err());
        assert!(parse("https://api.example.com/v1").is_ok());
    }

    #[test]
    fn origin_authorize_compares_all_three_components() {
        let bound = parse("https://api.example.com/v1").unwrap();
        let origin = &bound.origin;

        let same = url::Url::parse("https://API.EXAMPLE.COM:443/v1/chat/completions").unwrap();
        assert!(origin.authorize(&same).is_ok());

        let other_host = url::Url::parse("https://api.example.com.evil.test/v1").unwrap();
        let error = origin.authorize(&other_host).expect_err("lookalike host");
        assert_eq!(error.expected, *origin);
        assert_eq!(
            error.found.as_ref().map(|o| o.host.as_str()),
            Some("api.example.com.evil.test")
        );
        // The error names both origins and nothing else.
        let text = error.to_string();
        assert!(text.contains("https://api.example.com:443"), "{text}");
        assert!(
            text.contains("https://api.example.com.evil.test:443"),
            "{text}"
        );

        assert!(
            origin
                .authorize(&url::Url::parse("https://api.example.com:444/v1").unwrap())
                .is_err()
        );
        assert!(
            origin
                .authorize(&url::Url::parse("http://api.example.com/v1").unwrap())
                .is_err()
        );
        // A non-http(s) candidate cannot be normalized; authorize still fails.
        assert!(
            origin
                .authorize(&url::Url::parse("ftp://api.example.com/v1").unwrap())
                .is_err()
        );
    }
}
