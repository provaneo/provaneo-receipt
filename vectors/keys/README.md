# Test keys, published on purpose

These two private keys are constants in `crates/vectors-gen/src/main.rs` and exist so
that anybody can verify the vectors in this repository without being given anything.

They are test keys. They sign the sample receipts and the sample checkpoint here, they
sign nothing else, and they have never been used for a tenant, a release, a service or
any other purpose. A real tenant key is generated per tenant and never leaves the
tenant's own key store.

If you are scanning this repository for leaked secrets: these are the two files you
found, and they are meant to be here.
