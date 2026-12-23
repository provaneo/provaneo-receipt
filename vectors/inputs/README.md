# Where the sample's digests come from

Every digest in the sample receipts is a real SHA-256 of a real file, and the files are
here so that anybody can recompute them. The point of this folder is that nothing in the
examples is a number somebody typed.

| File | Which field it produces |
| --- | --- |
| `params.json` | `action.params_hash` |
| `params-schema.json` | `action.params_schema_hash`, and `input_schema_hash` inside `tool.json` |
| `tool.json` | `action.tool_digest` |
| `build-manifest.txt` | `agent.build_digest` |
| `policy-bundle.cedar` | `policy.bundle_digest` |

Each one is the digest of the file's exact bytes:

```
shasum -a 256 vectors/inputs/params.json
```

On Windows, `Get-FileHash .\vectors\inputs\params.json`. Prefix the result with `sha256:`
and it is the value in the receipt.

The three JSON files are stored in canonical form, one line with sorted members, so the
bytes on disk are the bytes that were hashed. A recorder hashes the canonical form of the
parameters it actually sent, never the file as a developer formatted it.

`principal.email_hash` is different, and deliberately so. It is not a plain digest of the
address, because an address is short and guessable and a plain digest of one can be
reversed by trying candidates. It is HMAC-SHA256 with a key held by the tenant:

```
printf 'dana.okonkwo@acme.example' | openssl dgst -sha256 -hmac 'provaneo-demo-email-key/ten_8f2c1a'
```

The key above is published here because this is sample data. A real tenant's key is not
published, which is the whole reason the field resists guessing. The address itself is
invented; `acme.example` is a reserved example domain and can belong to nobody.

What the sample records, in plain terms: a refund of 142.50 USD against payment
`pay_3c8a44f1`, requested by the customer, which a policy rule would have refused for
exceeding a per-person daily limit, and which went through anyway because that policy was
running in observe-only mode.
