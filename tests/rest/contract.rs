//! The published contract against the routes that serve it.
use super::*;
use std::collections::BTreeSet;

fn contract() -> serde_json::Value {
    serde_json::from_str(include_str!("../../docs/rest-v1.openapi.json")).unwrap()
}

const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

#[test]
fn every_route_is_documented_and_every_document_served() {
    let routes = include_str!("../../src/routes/api.rs");
    let pattern = regex::Regex::new(r#"\.(get|post|put|patch|delete)\(\s*"([^"]+)""#).unwrap();
    let served: BTreeSet<String> = pattern
        .captures_iter(routes)
        .map(|found| format!("{} {}", &found[1], &found[2]))
        .collect();
    let contract = contract();
    let documented: BTreeSet<String> = contract["paths"]
        .as_object()
        .unwrap()
        .iter()
        .flat_map(|(path, item)| {
            METHODS
                .into_iter()
                .filter(|method| item.get(method).is_some())
                .map(move |method| {
                    format!(
                        "{method} {}",
                        path.trim_start_matches("/api/v1").trim_start_matches("/v1")
                    )
                })
        })
        .collect();
    assert_eq!(served, documented);
}

#[laravel::test(app=enabled)]
async fn documented_scopes_are_the_ones_asked_for(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?.id;
    let token = async |scopes: &str| -> laravel::Result<String> {
        let name = hex::encode(Sha256::digest(scopes.as_bytes()));
        let digest = hex::encode(Sha256::digest(name.as_bytes()));
        db::query!("INSERT INTO rr_api_clients(name,channel_id,secret_hash,scopes,expires_at) VALUES({name},{channel},'',{scopes},now()+interval '1 hour') ON CONFLICT DO NOTHING")
            .statement()
            .await?;
        db::query!("INSERT INTO rr_api_tokens(digest,subject,channel_id,client,scopes,expires_at) VALUES({digest},{name},{channel},{name},{scopes},now()+interval '1 hour') ON CONFLICT DO NOTHING")
            .statement()
            .await?;
        Ok(name)
    };
    let contract = contract();
    let parameter = regex::Regex::new(r"\{[a-z_]+\}").unwrap();
    let mut checked = 0;
    for (path, item) in contract["paths"].as_object().unwrap() {
        for method in METHODS {
            let Some(scopes) = item[method]["x-required-scopes"].as_array() else {
                continue;
            };
            let scopes: Vec<&str> = scopes.iter().filter_map(|scope| scope.as_str()).collect();
            let url = format!(
                "/api/v1{}",
                parameter.replace_all(path.trim_start_matches("/api/v1").trim_start_matches("/v1"), "none")
            );
            let call = async |token: &str| {
                let request = match method {
                    "get" => app.get(&url),
                    "post" => app.post(&url),
                    "put" => app.put(&url),
                    "patch" => app.patch(&url),
                    _ => app.delete(&url),
                };
                super::request(request, token).await.status().as_u16()
            };
            // The feed shows what the client may read, so it needs one read scope of any kind.
            let feed = if scopes.contains(&"changes:read") {
                " products:read"
            } else {
                ""
            };
            let granted = call(&token(&format!("{}{feed}", scopes.join(" "))).await?).await;
            assert!(![401, 403, 405].contains(&granted), "{method} {path}: {granted}");
            for missing in &scopes {
                let rest: Vec<&str> = scopes.iter().filter(|scope| *scope != missing).copied().collect();
                let refused = call(&token(&format!("{} none", rest.join(" "))).await?).await;
                assert_eq!(refused, 403, "{method} {path} without {missing}");
            }
            checked += 1;
        }
    }
    assert!(checked > 30);
    Ok(())
}

/// Checks a value against a schema of the contract, over the keywords its schemas use.
pub fn conforms(schema: &str, value: &serde_json::Value) {
    let contract = contract();
    let schema = json!({"$ref":format!("#/components/schemas/{schema}")});
    if let Err(problem) = check(&contract, &schema, value, "") {
        panic!("{problem}\n{value:#}");
    }
}

fn check(
    contract: &serde_json::Value,
    schema: &serde_json::Value,
    value: &serde_json::Value,
    at: &str,
) -> Result<(), String> {
    if let Some(reference) = schema["$ref"].as_str() {
        return check(contract, contract.pointer(&reference[1..]).unwrap(), value, at);
    }
    if let Some(choices) = schema["anyOf"].as_array() {
        let problems: Vec<String> = choices
            .iter()
            .filter_map(|choice| check(contract, choice, value, at).err())
            .collect();
        if problems.len() == choices.len() {
            return Err(problems.join("; "));
        }
    }
    if let Some(choices) = schema["oneOf"].as_array() {
        let fits = choices
            .iter()
            .filter(|choice| check(contract, choice, value, at).is_ok())
            .count();
        if fits != 1 {
            return Err(format!("{at}: {fits} of the exclusive forms fit"));
        }
    }
    let typed = match schema["type"].as_str() {
        Some("object") => value.is_object(),
        Some("array") => value.is_array(),
        Some("string") => value.is_string(),
        Some("boolean") => value.is_boolean(),
        Some("integer") => value.is_i64() || value.is_u64(),
        Some("number") => value.is_number(),
        Some("null") => value.is_null(),
        _ => true,
    };
    if !typed {
        return Err(format!("{at}: expected {}", schema["type"]));
    }
    if let (Some(pattern), Some(text)) = (schema["pattern"].as_str(), value.as_str())
        && !regex::Regex::new(pattern).unwrap().is_match(text)
    {
        return Err(format!("{at}: {text} does not match {pattern}"));
    }
    if let Some(known) = schema["enum"].as_array()
        && !known.contains(value)
    {
        return Err(format!("{at}: {value} is not listed"));
    }
    if let Some(fields) = value.as_object() {
        for name in schema["required"].as_array().into_iter().flatten() {
            if !fields.contains_key(name.as_str().unwrap()) {
                return Err(format!("{at}: no {name}"));
            }
        }
        for (name, field) in fields {
            let at = format!("{at}/{name}");
            match (schema["properties"].get(name), &schema["additionalProperties"]) {
                (Some(schema), _) => check(contract, schema, field, &at)?,
                (None, serde_json::Value::Bool(false)) => return Err(format!("{at}: not documented")),
                (None, rest) => check(contract, rest, field, &at)?,
            }
        }
    }
    for (n, item) in value.as_array().into_iter().flatten().enumerate() {
        check(contract, &schema["items"], item, &format!("{at}/{n}"))?;
    }
    Ok(())
}

#[test]
fn examples_follow_their_schemas() {
    let contract = contract();
    for (name, schema) in contract["components"]["schemas"].as_object().unwrap() {
        for example in schema["examples"].as_array().into_iter().flatten() {
            conforms(name, example);
        }
    }
}
