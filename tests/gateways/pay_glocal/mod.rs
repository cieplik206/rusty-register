//! Port of `packages/Webkul/PayGlocal/tests`, with `tests/Unit/Pest.php`'s key pair.

mod pay_glocal_payment;
mod unit;

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::signatures::base64url_encode;

/// `payGlocalTestKeyPair()`: a real RSA key pair, generated once per run, so no private key is
/// checked into the repository.
pub struct KeyPair {
    pub public: String,
    pub private: String,
    private_path: PathBuf,
}

/// The key pair, generated with the `openssl` command on first use.
pub fn test_key_pair() -> &'static KeyPair {
    static KEYS: OnceLock<KeyPair> = OnceLock::new();

    KEYS.get_or_init(|| {
        let private = openssl(
            &["genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048"],
            b"",
        );
        let public = openssl(&["pkey", "-pubout"], &private);

        let private_path = std::env::temp_dir().join(format!("payglocal-test-key-{}.pem", std::process::id()));
        std::fs::write(&private_path, &private).expect("the private key is written");

        KeyPair {
            public: String::from_utf8(public).expect("the public key is PEM text"),
            private: String::from_utf8(private).expect("the private key is PEM text"),
            private_path,
        }
    })
}

/// The JWS (RS256) PayGlocal posts back as `x-gl-token`, signed with the private half of
/// [`test_key_pair`], whose public half the store is configured to verify PayGlocal with.
pub fn signed_token(claims: &Value) -> String {
    let keys = test_key_pair();

    let signing_input = format!(
        "{}.{}",
        base64url_encode(json!({ "alg": "RS256", "kid": "test_public_kid" }).to_string()),
        base64url_encode(claims.to_string()),
    );

    let path = keys.private_path.to_str().expect("the key path is UTF-8");
    let signature = openssl(&["dgst", "-sha256", "-sign", path], signing_input.as_bytes());

    format!("{signing_input}.{}", base64url_encode(signature))
}

fn openssl(args: &[&str], input: &[u8]) -> Vec<u8> {
    let mut child = Command::new("openssl")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the openssl command is installed");

    child
        .stdin
        .take()
        .expect("openssl's input is piped")
        .write_all(input)
        .expect("openssl reads its input");

    let output = child.wait_with_output().expect("openssl runs");
    assert!(output.status.success(), "openssl {args:?} failed");

    output.stdout
}
