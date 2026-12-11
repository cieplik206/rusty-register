//! Port of what Socialite asks of `Firebase\JWT\JWT::decode` and `JWK::parseKeySet`: an RS256 ID
//! token verified against a provider's published RSA keys, with its time claims checked.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde_json::{Map, Value};

/// `JWT::urlsafeB64Decode`: base64url, padded or not.
fn url_safe_decode(input: &str) -> laravel::Result<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(input.trim_end_matches('='))
        .map_err(|_| laravel::Error::msg("Malformed UTF-8 characters"))
}

/// `JWT::jsonDecode` of a decoded segment.
fn json_segment(segment: &str, what: &str) -> laravel::Result<Value> {
    serde_json::from_slice(&url_safe_decode(segment)?)
        .map_err(|_| laravel::Error::msg(format!("Syntax error, malformed JSON {what}")))
}

/// The RSA key of a JWK, as `JWK::parseKey` builds it from its modulus and exponent.
struct RsaKey {
    n: Vec<u8>,
    e: Vec<u8>,
    alg: Option<String>,
}

impl RsaKey {
    fn from_jwk(jwk: &Value) -> laravel::Result<Self> {
        let component = |name: &str| -> laravel::Result<Vec<u8>> {
            let value = jwk[name]
                .as_str()
                .ok_or_else(|| laravel::Error::msg("RSA keys must contain values for both \"n\" and \"e\""))?;

            url_safe_decode(value)
        };

        Ok(Self {
            n: component("n")?,
            e: component("e")?,
            alg: jwk["alg"].as_str().map(str::to_owned),
        })
    }
}

/// `JWT::decode($jwt, JWK::parseKeySet($keys))`: the claims of a token signed by the key of the
/// set its header's `kid` names.
pub fn decode_with_key_set(token: &str, key_set: &Value) -> laravel::Result<Map<String, Value>> {
    let keys = key_set["keys"]
        .as_array()
        .filter(|keys| !keys.is_empty())
        .ok_or_else(|| laravel::Error::msg("JWK Set did not contain any keys"))?;

    decode(token, |header| {
        let kid = header["kid"]
            .as_str()
            .ok_or_else(|| laravel::Error::msg("\"kid\" empty, unable to lookup correct key"))?;

        let jwk = keys
            .iter()
            .find(|key| key["kid"].as_str() == Some(kid))
            .ok_or_else(|| laravel::Error::msg("\"kid\" invalid, unable to lookup correct key"))?;

        let key = RsaKey::from_jwk(jwk)?;

        if key.alg.is_none() {
            return Err(laravel::Error::msg("JWK must contain an \"alg\" parameter"));
        }

        Ok(key)
    })
}

/// `JWT::decode($jwt, new Key($jwk, 'RS256'))`: the claims of a token signed by the given key.
pub fn decode_with_key(token: &str, jwk: &Value) -> laravel::Result<Map<String, Value>> {
    decode(token, |_| {
        let mut key = RsaKey::from_jwk(jwk)?;
        key.alg = Some("RS256".to_owned());

        Ok(key)
    })
}

/// Port of `JWT::decode`: the segments, the algorithm, the RS256 signature, then `nbf`, `iat`
/// and `exp` against the current time.
fn decode(token: &str, key_for: impl FnOnce(&Value) -> laravel::Result<RsaKey>) -> laravel::Result<Map<String, Value>> {
    let segments: Vec<&str> = token.split('.').collect();

    let [header_segment, payload_segment, signature_segment] = segments.as_slice() else {
        return Err(laravel::Error::msg("Wrong number of segments"));
    };

    let header = json_segment(header_segment, "header")?;
    let payload = json_segment(payload_segment, "payload")?;
    let signature = url_safe_decode(signature_segment)?;

    let Value::Object(claims) = payload else {
        return Err(laravel::Error::msg("Payload must be a JSON object"));
    };

    let alg = header["alg"]
        .as_str()
        .ok_or_else(|| laravel::Error::msg("Empty algorithm"))?;

    if alg != "RS256" {
        return Err(laravel::Error::msg("Algorithm not supported"));
    }

    let key = key_for(&header)?;

    if key.alg.as_deref() != Some(alg) {
        return Err(laravel::Error::msg("Incorrect key for this algorithm"));
    }

    let message = format!("{header_segment}.{payload_segment}");

    RsaPublicKeyComponents { n: &key.n, e: &key.e }
        .verify(&RSA_PKCS1_2048_8192_SHA256, message.as_bytes(), &signature)
        .map_err(|_| laravel::Error::msg("Signature verification failed"))?;

    let now = laravel::now().timestamp().as_second() as f64;
    let number = |name: &str| claims.get(name).and_then(Value::as_f64);

    if let Some(nbf) = number("nbf")
        && nbf.floor() > now
    {
        return Err(laravel::Error::msg("Cannot handle token with nbf prior to now"));
    }

    if number("nbf").is_none()
        && let Some(iat) = number("iat")
        && iat.floor() > now
    {
        return Err(laravel::Error::msg("Cannot handle token with iat prior to now"));
    }

    if let Some(exp) = number("exp")
        && now >= exp
    {
        return Err(laravel::Error::msg("Expired token"));
    }

    Ok(claims)
}
