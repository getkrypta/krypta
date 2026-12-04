// Readies both crypto modules (the Rust core compiled to WebAssembly, and the
// forms module with the markdown reader) in every test worker, so code that
// calls them synchronously, such as the markdown reader, works without each
// test awaiting readiness itself.
import { ensureCryptoReady } from "@krypta/crypto"
import { ensureFormsReady } from "@krypta/crypto/forms"

await Promise.all([ensureCryptoReady(), ensureFormsReady()])
