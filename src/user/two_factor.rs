//! Port of `Webkul\User\TwoFactorAuthentication` and the parts of `PragmaRX\Google2FA\Google2FA`
//! (RFC 6238 TOTP: SHA-1, 6 digits, 30-second windows, base32 secrets) it is built on.

use std::time::{SystemTime, UNIX_EPOCH};

use laravel::hash;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;

/// `Constants::VALID_FOR_B32`.
const VALID_FOR_B32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// `Constants::VALID_FOR_B32_SCRAMBLED`, the alphabet new secrets are drawn from.
const VALID_FOR_B32_SCRAMBLED: &[u8] = b"234567QWERTYUIOPASDFGHJKLZXCVBNM";

/// `$oneTimePasswordLength`.
const OTP_LENGTH: usize = 6;

/// `$keyRegeneration`: seconds per window.
const KEY_REGENERATION: u64 = 30;

/// `$window`: codes of one window either side of the current one are accepted.
const WINDOW: u64 = 1;

/// `Google2FA::generateSecretKey()`: a new random base32 secret of 16 characters.
pub fn generate_secret_key() -> String {
    // `strPadBase32`: `random_int(0, 31)` per character; 256 is a multiple of 32, so masking a
    // random byte keeps the draw uniform.
    let mut bytes = [0u8; 16];
    fill_random(&mut bytes);

    bytes
        .iter()
        .map(|byte| char::from(VALID_FOR_B32_SCRAMBLED[usize::from(byte & 0x1F)]))
        .collect()
}

/// `Google2FA::getCurrentOtp($secret)`: the one time password an authenticator app shows for the
/// secret in the current window.
pub fn current_otp(secret: &str) -> laravel::Result<String> {
    oath_totp(secret, timestamp())
}

/// `Google2FA::oathTotp($secret, $counter)`: the one time password of the given window.
pub fn oath_totp(secret: &str, counter: u64) -> laravel::Result<String> {
    if secret.len() < 8 {
        return Err(secret_key_too_short());
    }

    let key = base32_decode(secret)?;

    Ok(format!(
        "{:0>width$}",
        oath_truncate(&generate_hotp(&key, counter)),
        width = OTP_LENGTH
    ))
}

/// `Google2FA::getTimestamp()`: the number of the current 30-second window.
pub fn timestamp() -> u64 {
    // `floor(microtime(true) / $keyRegeneration)`: the wall clock, as PHP reads it, not the
    // application's (possibly frozen) clock.
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
        / KEY_REGENERATION
}

/// `Google2FA::verifyKeyNewer($secret, $key, $oldTimestamp)`: the window within one of the current
/// one whose code is `key`, never one at or before `old_timestamp`.
///
/// Without an `old_timestamp` PHP answers `true` rather than the window; the caller then takes the
/// current window, which [`verify_qr_code`] does.
fn verify_key_newer(secret: &str, key: &str, old_timestamp: Option<u64>) -> laravel::Result<Option<u64>> {
    let timestamp = timestamp();

    // `makeStartingTimestamp`.
    let starting = match old_timestamp {
        None => timestamp.saturating_sub(WINDOW),
        Some(old) => timestamp.saturating_sub(WINDOW).max(old + 1),
    };

    // `findValidOTP`.
    for counter in starting..=timestamp + WINDOW {
        if constant_time_eq(oath_totp(secret, counter)?.as_bytes(), key.as_bytes()) {
            return Ok(Some(counter));
        }
    }

    Ok(None)
}

/// `generateHotp`: `hash_hmac('sha1', pack('N*', 0, $counter), $secret, true)`.
fn generate_hotp(key: &[u8], counter: u64) -> Vec<u8> {
    // `pack('N*', 0, $counter)`: a zero high word, then the counter's low 32 bits.
    let mut message = [0u8; 8];
    message[4..].copy_from_slice(&(counter as u32).to_be_bytes());

    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key);

    hmac::sign(&key, &message).as_ref().to_vec()
}

/// `oathTruncate`: RFC 4226 dynamic truncation to the last six digits.
fn oath_truncate(hash: &[u8]) -> String {
    let offset = usize::from(hash[hash.len() - 1] & 0xF);
    let value = u32::from_be_bytes([hash[offset], hash[offset + 1], hash[offset + 2], hash[offset + 3]]) & 0x7FFF_FFFF;

    let digits = value.to_string();
    digits[digits.len().saturating_sub(OTP_LENGTH)..].to_owned()
}

/// `Base32::base32Decode`: the uppercased secret, validated as `validateSecret` does, decoded as
/// `ParagonIE\ConstantTime\Base32::decodeUpper` does (no padding; trailing bits dropped).
fn base32_decode(secret: &str) -> laravel::Result<Vec<u8>> {
    let secret = secret.to_uppercase();

    // `checkForValidCharacters`.
    if !secret.bytes().all(|byte| VALID_FOR_B32.contains(&byte)) {
        return Err(laravel::Error::msg("Invalid characters in the base32 string."));
    }

    // `checkGoogleAuthenticatorCompatibility`: a power of two length.
    if !secret.len().is_power_of_two() {
        return Err(laravel::Error::msg(
            "This secret key is not compatible with Google Authenticator.",
        ));
    }

    // `checkIsBigEnough`: at least 128 bits of characters.
    if secret.len() * 8 < 128 {
        return Err(secret_key_too_short());
    }

    let mut bytes = Vec::with_capacity(secret.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits = 0;

    for byte in secret.bytes() {
        let value = VALID_FOR_B32
            .iter()
            .position(|valid| *valid == byte)
            .unwrap_or_default() as u32;
        buffer = (buffer << 5) | value;
        bits += 5;

        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    Ok(bytes)
}

fn secret_key_too_short() -> laravel::Error {
    laravel::Error::msg("Secret key is too short. Must be at least 16 base32 characters")
}

/// `hash_equals`.
fn constant_time_eq(known: &[u8], user: &[u8]) -> bool {
    known.len() == user.len() && known.iter().zip(user).fold(0u8, |diff, (a, b)| diff | (a ^ b)) == 0
}

fn fill_random(bytes: &mut [u8]) {
    SystemRandom::new()
        .fill(bytes)
        .expect("the operating system's random number generator is available");
}

/// `random_int(0, $max)`: a uniform draw, rejecting the tail that would bias the modulo.
fn random_int(max: u32) -> u32 {
    let range = max + 1;
    let limit = u32::MAX - (u32::MAX % range);

    loop {
        let mut bytes = [0u8; 4];
        fill_random(&mut bytes);
        let value = u32::from_be_bytes(bytes);

        if value < limit {
            return value % range;
        }
    }
}

/// `Google2FA::getQRCodeUrl($company, $holder, $secret)`.
pub fn qr_code_url(company: &str, holder: &str, secret: &str) -> String {
    format!(
        "otpauth://totp/{company}:{holder}?secret={secret}&issuer={company}&algorithm=SHA1&digits={OTP_LENGTH}&period={KEY_REGENERATION}",
        company = rawurlencode(company),
        holder = rawurlencode(holder),
    )
}

/// PHP's `rawurlencode`: RFC 3986, spaces as `%20`.
fn rawurlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// `TwoFactorAuthentication::generateQrCode($email, $secret)`: the `otpauth://` URL an
/// authenticator app scans, and its QR code as a 200 pixel SVG (`QrCode::format('svg')->size(200)`,
/// error correction `L` and no margin, as simple-qrcode defaults them).
pub fn generate_qr_code(email: &str, secret: &str) -> laravel::Result<Value> {
    let qr_code_url = qr_code_url(&laravel::config().app.name, email, secret);

    let code = qrcode::QrCode::with_error_correction_level(qr_code_url.as_bytes(), qrcode::EcLevel::L)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    let svg = code
        .render::<qrcode::render::svg::Color<'_>>()
        .quiet_zone(false)
        .min_dimensions(200, 200)
        .max_dimensions(200, 200)
        .dark_color(qrcode::render::svg::Color("#000000"))
        .light_color(qrcode::render::svg::Color("#ffffff"))
        .build();

    Ok(serde_json::json!({
        "qrCodeSvg": clean_svg_string(&svg),
        "qrCodeUrl": qr_code_url,
    }))
}

/// `cleanSvgString`: no NUL bytes (the string is already valid UTF-8).
fn clean_svg_string(svg: &str) -> String {
    svg.replace('\0', "")
}

/// `TwoFactorAuthentication::generateBackupCodes($count)`: six digit codes, zero padded.
pub fn generate_backup_codes(count: usize) -> Vec<String> {
    (0..count).map(|_| format!("{:06}", random_int(999_999))).collect()
}

/// `TwoFactorAuthentication::getDisableValues()`: the columns that turn two factor
/// authentication off.
pub fn disable_values() -> Value {
    serde_json::json!({
        "two_factor_secret": null,
        "two_factor_enabled": false,
        "two_factor_backup_codes": null,
        "two_factor_verified_at": null,
    })
}

/// `TwoFactorAuthentication::hashBackupCodes($backupCodes)`: the codes as stored, never in plain
/// text.
pub async fn hash_backup_codes(backup_codes: &[String]) -> laravel::Result<Vec<String>> {
    let mut hashed = Vec::with_capacity(backup_codes.len());

    for code in backup_codes {
        hashed.push(hash::make(code).await?.into_string());
    }

    Ok(hashed)
}

/// `TwoFactorAuthentication::verifyBackupCode($backupCodes, $code)`: the stored hashes without the
/// one `code` matches (`array_values`), or `None` when it matches none.
pub async fn verify_backup_code(backup_codes: &[String], code: &str) -> Option<Vec<String>> {
    for (index, stored) in backup_codes.iter().enumerate() {
        if hash::check(code, stored).await {
            let mut remaining = backup_codes.to_vec();
            remaining.remove(index);

            return Some(remaining);
        }
    }

    None
}

/// `TwoFactorAuthentication::verifyQrCode($decryptedSecret, $requestedCode, $lastUsedWindow)`: the
/// window the code belongs to, refusing a window at or before the last one used so the same code
/// cannot be presented twice; `None` when the code is not accepted, or the secret is unusable.
pub fn verify_qr_code(secret: &str, code: &str, last_used_window: Option<u64>) -> Option<u64> {
    match verify_key_newer(secret, code, last_used_window) {
        Ok(Some(window)) if last_used_window.is_some() => Some(window),
        // `verifyKeyNewer` answers `true` without an old timestamp: the current window.
        Ok(Some(_)) => Some(timestamp()),
        Ok(None) | Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 6238's SHA-1 test vectors, with the shared secret `12345678901234567890` in base32.
    #[test]
    fn one_time_passwords_match_rfc_6238() {
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

        assert_eq!(oath_totp(secret, 59 / 30).unwrap(), "287082");
        assert_eq!(oath_totp(secret, 1_111_111_109 / 30).unwrap(), "081804");
        assert_eq!(oath_totp(secret, 1_234_567_890 / 30).unwrap(), "005924");
    }

    #[test]
    fn new_secrets_are_valid_google_authenticator_secrets() {
        let secret = generate_secret_key();

        assert_eq!(secret.len(), 16);
        assert!(base32_decode(&secret).is_ok());
    }

    #[test]
    fn short_or_malformed_secrets_are_refused() {
        assert!(oath_totp("ABC", 1).is_err());
        assert!(oath_totp("ABCDEFGHIJKLMNO1", 1).is_err());
        assert!(oath_totp("ABCDEFGHIJKLMNOPQ", 1).is_err());
    }
}
