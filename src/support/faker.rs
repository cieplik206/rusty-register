//! The PHP Faker formatters Bagisto's factories use that the factory `Faker` spells differently.

use laravel::model::Faker;

/// `$faker->numerify($pattern)`: each `#` replaced by a random digit.
pub fn numerify(fake: &mut Faker, pattern: &str) -> String {
    pattern
        .chars()
        .map(|c| match c {
            '#' => char::from(b'0' + fake.number(0u8..=9)),
            c => c,
        })
        .collect()
}

/// `$faker->lexify($pattern)`: each `?` replaced by a random lowercase letter.
pub fn lexify(fake: &mut Faker, pattern: &str) -> String {
    pattern
        .chars()
        .map(|c| match c {
            '?' => char::from(b'a' + fake.number(0u8..=25)),
            c => c,
        })
        .collect()
}

/// `preg_replace('/[^a-zA-Z ]/', '', $name)`, which Bagisto's factories apply to fake names.
pub fn letters_only(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').collect()
}

/// `$faker->safeEmail()`: an address at a domain reserved for examples.
pub fn safe_email(fake: &mut Faker) -> String {
    fake.email()
}

/// `$faker->e164PhoneNumber()`.
pub fn e164_phone_number(fake: &mut Faker) -> String {
    format!("+{}", numerify(fake, "1##########"))
}
