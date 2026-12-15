# 8 · Generate the binding you already understand

**Goal** — Replace one handwritten binding with generated Rust while keeping its consumer and behavioral tests working. Then measure how much of the real specification your generator understands.

Use [openapi-mini.json](labs/openapi-mini.json) first. It is a small teaching document modeled on the real `listOrgSites` operation. Notice that `org_id` is inherited from the **path item**, `limit` and `page` belong to the **operation**, the response is a reference, and the response schema refers to an array of site records. A generator that reads only the GET object's immediate fields will miss the path parameter and response shape.

## Build a Rust tool that inventories operations

From `sdk/` run `cargo new --bin ../tools/mist-codegen --vcs none`. Then run `cargo add --manifest-path ../tools/mist-codegen/Cargo.toml serde_json@1`. Keep this executable separate from the library crate. A consumer installing the SDK should compile the committed bindings without needing your generator, Python, a sibling checkout, or the network to fetch schemas at build time.

Put the inventory pass in `tools/mist-codegen/src/main.rs`.

```rust
use serde_json::Value;
use std::{env, error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let input = env::args().nth(1).ok_or("expected the path to an OpenAPI JSON file")?;
    let spec: Value = serde_json::from_slice(&fs::read(input)?)?;
    let paths = spec["paths"].as_object().ok_or("missing paths")?;
    let mut rows = Vec::new();
    for (path, item) in paths {
        for verb in ["get", "post", "put", "patch", "delete", "head", "options", "trace"] {
            if let Some(op) = item.get(verb) {
                let id = op["operationId"].as_str().ok_or("missing operationId")?;
                rows.push(format!("{id}\t{}\t{path}", verb.to_uppercase()));
            }
        }
    }
    rows.sort();
    for row in rows {
        println!("{row}");
    }
    Ok(())
}
```

Run the inventory on the teaching document from `sdk/`.

```sh
cargo run --quiet --manifest-path ../tools/mist-codegen/Cargo.toml -- ../course/labs/openapi-mini.json
```

Expect one tab-separated row with `listOrgSites`, `GET`, and `/api/v1/orgs/{org_id}/sites`. The full document at the course pin contains **1,091 operations**. Run the same command with `../../mistapi_python/mist_openapi/mist.openapi.json` as the input and count the rows. If you lack the adjacent checkout, the pinned JSON is available from the source link. Its SHA-256 is `b1e7530bb29c38456ada498091164c2c91444b44d5272ff172b118a91fb91592`. Record the revision, API version, checksum, and generator version together. [Full input](https://raw.githubusercontent.com/mistsys/mist_openapi/41b0b1b1e1e89ea70e8f6cc5c13c48994c267eef/mist.openapi.json) · [Python generator](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/scripts/generate_from_openapi.py)

## Turn one row into a function

1. Introduce a struct with fields for the operation ID, method, path, parameters by location, and response kind. **Parse → validate → render** lets you test the operation description before debugging generated Rust. For this first binding your normalized row should contain a required path UUID `org_id`, two optional integer queries `limit` and `page`, and an array-of-site response.
2. Resolve local `$ref` values using JSON Pointer. Strip only the initial `#`, then use `spec.pointer(pointer)`. Follow references at each relevant layer, with errors for unresolved references, ref cycles, or unsupported external references. Merge inherited and operation parameters using `(in, name)` as the key. Operation-level parameters take precedence. Use the pinned file's **3.1** dialect when choosing parsers and interpreting nullable schemas. [OpenAPI 3.1 specification](https://spec.openapis.org/oas/v3.1.0.html)
3. Render a free function in `sdk/src/generated/orgs/sites.rs`. Keep the generated surface behind a stable public facade. Start with a signature like `pub(crate) async fn list_org_sites(client: &MistClient, org: OrgId, query: SitesQuery) -> Result<Page<Site>, MistError>`. Have it build the path and call your shared transport. Extract HTTP execution, auth, pagination, and error mapping from lesson 4 into handwritten methods. Wire `MistClient::list_org_sites` to the generated function and keep `org_sites_pages` calling the facade. Trace one call from facade to binding to transport to check the dependency direction.
4. Render query parameters through Serde or a typed query builder. Use `#[serde(skip_serializing_if = "Option::is_none")]` on optional request fields. A wire test must distinguish omitted `limit` and explicitly supplied `limit=0`. Check names for Rust keywords, invalid identifiers, and collisions after conversion to snake case. Use `heck::ToSnakeCase` if you choose the `heck` crate. Report collisions with both original names.
5. Add a generator CLI that accepts an input and output directory. Render to a temporary directory, format the output, and compare with committed files. Regenerate twice and require byte-identical output. Include a negative fixture with an unresolved response reference and check that generation fails before replacing good output. Run your original HTTP and pagination tests against the public facade.

Test **one** reference hop before you implement chains.

```rust
fn resolve_once<'a>(spec: &'a Value, node: &'a Value) -> Result<&'a Value, &'static str> {
    let Some(reference) = node.get("$ref") else {
        return Ok(node);
    };
    let pointer = reference.as_str().ok_or("$ref must be a string")?
        .strip_prefix('#').ok_or("external reference")?;
    spec.pointer(pointer).ok_or("unresolved local reference")
}
```

The return value borrows either the input node or an object inside `spec`, so both inputs use the same lifetime in this helper. Compose it deliberately as you traverse nested schema structures. Recursive model definitions can be valid. Preserve named references and choose appropriate Rust indirection for recursive types when you expand model generation.

<details><summary>Hint if writing a renderer feels abstract</summary>

Start by generating just the path-building function. For the mini spec, aim for this output.

```rust
pub(crate) fn list_org_sites_path(org_id: crate::OrgId) -> String {
    format!("/api/v1/orgs/{org_id}/sites")
}
```

Build the function name from the operation ID and the argument declaration from the normalized path parameters. Emit the path as a Rust string literal using its debug formatting, which quotes and escapes a string. When generating a function body with your own `format!` call, double the braces that must appear literally in the output. Add a test that compiles the generated helper and checks its result for the fixture organization. Now render the HTTP wrapper alongside the helper. Query and response types come from the same normalized operation. Replacing the handwritten wrapper should require no consumer edits.

</details>

## Expand coverage deliberately

| Next input from the full spec | New behavior to implement and test |
| --- | --- |
| `getSiteInfo` | Single object response and a distinct `SiteId` |
| `createOrgSite` | Typed JSON request body, different request/response shapes, write retry policy |
| `twoFactor` | Success response without a declared JSON body |
| `importOrgAssets` | Multipart upload and content type handling |
| A search operation returning `results` and `next` | Envelope decoding and continuation with filters intact |

Generate a coverage report with counts for generated, explicitly excluded, and unsupported operations, grouped by reason. The counts must add up to the full inventory. Promote a category only when representative generated code compiles and a wire test passes. Expand template support for constraints such as enums, `oneOf`/`allOf`, nullability, and binary responses as the spec requires. Preserve explicit escape hatches for shapes you have yet to model. Label a release's real coverage.

**Design experiment** — Evaluate which types deserve to be public. Put a generated-model version of a caller beside a facade-based version. Rename a generated module and rerun both consumers. Weigh the maintenance cost of your generator against using an existing OpenAPI 3.1-capable generator behind the same facade. Score either approach on this mini spec, representative real shapes, diff size, and behavioral tests.

**Checkpoint** — The mini input regenerates a compiling `list_org_sites` and passes the original two-page and failure tests. You can point from an operation ID to generated code to the shared transport, explain a breaking spec change, and account for all operations at your chosen pin. [Next · Ship and maintain the crate](09-release.md)
