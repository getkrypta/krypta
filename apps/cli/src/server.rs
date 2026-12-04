//! Which server the CLI talks to. The address is checked once, here, so every
//! later request can assume a plain origin.

use url::{Host, Url};

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Whether requests to `server` may go through the proxy named in the
/// environment (`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`). A loopback server is
/// plain http by design, so a proxy would receive the verifier and the session
/// token in the clear: those requests go direct. An address that does not parse
/// goes direct as well.
pub fn use_environment_proxy(server: &str) -> bool {
    Url::parse(server).is_ok_and(|url| !is_loopback(&url))
}

/// Reduces `input` to an origin with no trailing slash and no path.
///
/// `https` is required unless the host is loopback, because the session token
/// and the verifier travel in these requests. The error is a sentence for the
/// person at the terminal.
pub fn parse_server(input: &str) -> Result<String, String> {
    let invalid =
        || "That is not a server address. Use the form https://krypta.example".to_string();
    let url = Url::parse(input.trim()).map_err(|_| invalid())?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("The server address must not contain a user name or password.".to_string());
    }
    if url.host().is_none() {
        return Err(invalid());
    }
    let loopback = is_loopback(&url);
    match url.scheme() {
        "https" => {}
        "http" if loopback => {}
        "http" => {
            return Err(
                "Plain http is only allowed for localhost. Use an https address.".to_string(),
            );
        }
        _ => return Err(invalid()),
    }
    Ok(url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::{parse_server, use_environment_proxy};

    #[test]
    fn loopback_servers_never_use_the_environments_proxy() {
        for server in [
            "http://localhost:8080",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
            "not a url",
        ] {
            assert!(!use_environment_proxy(server), "{server}");
        }
        assert!(use_environment_proxy("https://k.example"));
    }

    #[test]
    fn accepts_https_and_strips_slash_and_path() {
        assert_eq!(
            parse_server("https://k.example/").unwrap(),
            "https://k.example"
        );
        assert_eq!(
            parse_server("https://k.example/app").unwrap(),
            "https://k.example"
        );
    }

    #[test]
    fn accepts_plain_http_only_for_loopback() {
        assert_eq!(
            parse_server("http://localhost:8080").unwrap(),
            "http://localhost:8080"
        );
        assert_eq!(
            parse_server("http://127.0.0.1:8080").unwrap(),
            "http://127.0.0.1:8080"
        );
        assert_eq!(
            parse_server("http://[::1]:8080").unwrap(),
            "http://[::1]:8080"
        );
    }

    #[test]
    fn refuses_plain_http_elsewhere() {
        assert!(parse_server("http://k.example").is_err());
    }

    #[test]
    fn refuses_missing_scheme_and_other_schemes() {
        assert!(parse_server("k.example").is_err());
        assert!(parse_server("ftp://k.example").is_err());
    }

    #[test]
    fn refuses_look_alike_hosts_and_embedded_credentials() {
        assert!(parse_server("http://localhost.example.com").is_err());
        assert!(parse_server("http://127.0.0.1.example.com").is_err());
        assert!(parse_server("http://localhost@evil.com").is_err());
        assert!(parse_server("https://u:p@k.example").is_err());
    }
}
