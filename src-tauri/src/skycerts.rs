// Trusting what this computer trusts, ported from app/certificates.js (MIT).
// Antivirus programs and company networks open secure connections to check them, then sign
// them with a certificate they added to this computer. Browsers accept it; our own list does
// not have it. So we use both lists. A connection neither list vouches for still fails.
// Not used by the engine yet.

use rustls::pki_types::CertificateDer; // one certificate, as raw bytes
use rustls::RootCertStore; // the list of certificates we trust
use std::sync::Arc; // lets several connections share one setup

// Our own list (the public one that comes with the program).
fn own_roots() -> RootCertStore {
    RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() } // copy it into a list we can add to
}

// Add this computer's certificates that our list does not have yet. Gives how many were added.
fn add_new(store: &mut RootCertStore, system: Vec<CertificateDer<'static>>) -> usize {
    let mut added = 0; // count of new ones
    for certificate in system {
        let mut one = RootCertStore::empty(); // read it on its own first
        if one.add(certificate).is_err() {
            continue; // an unreadable certificate is skipped, the rest still count
        }
        let Some(new) = one.roots.pop() else { continue }; // the certificate in the list's own form
        // The same owner name and the same key means we already have it.
        let known = store.roots.iter().any(|old| old.subject == new.subject && old.subject_public_key_info == new.subject_public_key_info);
        if !known {
            store.roots.push(new); // keep it
            added += 1; // and count it
        }
    }
    added
}

// Both lists together, and how many came from this computer.
pub fn trust_system() -> (RootCertStore, usize) {
    let mut store = own_roots(); // start with our own
    let added = match rustls_native_certs::load_native_certs() {
        Ok(system) => add_new(&mut store, system), // add what is new
        Err(_) => {
            eprintln!("Could not read this computer's certificates."); // no details: they can hold private paths
            0 // our own list stays in place
        }
    };
    (store, added)
}

// A web caller that trusts both lists. Use it for connections to model services.
pub fn agent() -> ureq::Agent {
    builder().build() // the caller
}

// The same before it is finished, so a caller can add waiting limits.
pub fn builder() -> ureq::AgentBuilder {
    let (store, _) = trust_system(); // both lists
    let provider = Arc::new(rustls::crypto::ring::default_provider()); // the maths library ureq already uses
    let config = rustls::ClientConfig::builder_with_provider(provider) // build the secure setup
        .with_safe_default_protocol_versions() // modern TLS versions only
        .expect("ring supports the default TLS versions") // cannot fail with ring
        .with_root_certificates(store) // who we trust
        .with_no_client_auth(); // we show no certificate of our own
    ureq::AgentBuilder::new().tls_config(Arc::new(config)) // not built yet
}

// Was a connection refused because of the certificate? Then the server answers and the network
// works, so advice about either would send people the wrong way. Takes the error as text.
pub fn untrusted(error: &str) -> bool {
    error.contains("invalid peer certificate") // how rustls starts every certificate refusal
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // A certificate already in the list, or an unreadable one, changes nothing.
    #[test]
    fn unreadable_certificates_add_nothing() {
        let mut store = own_roots(); // our list
        let before = store.roots.len(); // its size
        assert_eq!(add_new(&mut store, vec![CertificateDer::from(vec![1, 2, 3])]), 0); // nonsense bytes
        assert_eq!(store.roots.len(), before); // unchanged
    }

    // This computer's certificates are added once, not twice.
    #[test]
    fn adds_each_certificate_once() {
        let (mut store, _) = trust_system(); // both lists
        let again = rustls_native_certs::load_native_certs().unwrap(); // read this computer again
        assert_eq!(add_new(&mut store, again), 0); // nothing is new the second time
    }

    // Only certificate refusals count.
    #[test]
    fn knows_a_certificate_refusal() {
        assert!(untrusted("https://x: Network Error: invalid peer certificate: UnknownIssuer"));
        assert!(!untrusted("Connection refused"));
    }

    // Real web: a normal site connects, a self-signed one is refused. Needs the internet.
    #[test]
    #[ignore]
    fn certificates_live() {
        let caller = agent(); // trusts both lists
        assert!(caller.get("https://github.com").call().is_ok()); // vouched for
        let refused = caller.get("https://self-signed.badssl.com").call().unwrap_err(); // nobody vouches
        assert!(untrusted(&refused.to_string()), "{refused}"); // and we know why
    }
}
