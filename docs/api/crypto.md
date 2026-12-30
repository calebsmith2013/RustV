# Authenticate data and verify signatures

Use `std crypto` for HMAC-SHA256 and HKDF-SHA256 in native programs, compiled WebAssembly and the playground. The RustV implementation uses the same SHA-256 as `encoding.sha256`. The full and portable SDKs use AWS-LC for random bytes, AES-GCM and Ed25519. The [Linux service SDK](../toolchain.md#build-a-linux-service-sdk) uses OpenSSL 3 with the same public key, signature and sealed message formats. Data, keys, tags and signatures are byte strings. Use [`encoding`](encoding.md) to convert text and bytes. The native encryption and signing examples generate fresh keys.

The [Linux service SDK](../toolchain.md#build-a-linux-service-sdk) uses system
OpenSSL 3 for random bytes, AES-GCM and Ed25519. You can build native
applications with the same API in the full SDK.

## Seal a message

This program encrypts a score with a fresh key. It also authenticates the name of the save slot. Changing the slot name makes the check fail. The slot name stays separate from the encrypted bytes.

```rustv
use std crypto;
use std encoding;

fn main() -> result<unit> {
    let key = crypto.random_bytes(32)?;
    let slot = b"score/1";
    let saved = crypto.seal(key, b"Rae 42", slot)?;
    let score = crypto.open(key, saved.nonce, saved.data, slot)?;
    print(encoding.text(score)?);
    if let err(reason) = crypto.open(key, saved.nonce, saved.data, b"score/2") {
        print("Wrong slot");
    }
    return ok(());
}
```

Keep both `saved.nonce` and `saved.data`. The example discards its key on exit. To reopen the message later, the application needs the original key and the exact associated bytes.

### `crypto.random_bytes`

Request a byte string from the provider's random source. A request above 16 MiB or an unavailable source returns an error.

### `crypto.seal`

Encrypt with AES-256-GCM and a 32-byte key. The provider generates a fresh 12-byte nonce for each call. The returned [`crypto.Sealed`](../api-types.md#cryptosealed) contains the nonce and the ciphertext followed by a 16-byte authentication tag. Pass `b""` when there are no associated bytes.

### `crypto.open`

Check the tag and recover the plaintext. Pass the key, nonce, tagged ciphertext and original associated bytes in that order. Invalid lengths and authentication failures return an error without plaintext. The inputs also work with `encoding.open_aes256_gcm`.

## Check a message with a shared key

Two participants who share a secret can derive matching keys for a purpose. This example uses a context label for scoreboard messages and checks the tag against the original and edited messages. The input bytes and salt are public test values from [RFC 5869](https://www.rfc-editor.org/rfc/rfc5869#appendix-A.1). Keep real secrets out of source files and playgrounds.

```rustv playground
use std crypto;

fn main() -> result<unit> {
    let secret = hex"0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b";
    let salt = hex"000102030405060708090a0b0c";
    let key = crypto.hkdf_sha256(secret, salt, b"scoreboard/v1", 32)?;
    let tag = crypto.hmac_sha256(key, b"Owls 4");
    if crypto.verify_hmac_sha256(key, b"Owls 4", tag) { print("Original"); }
    if !crypto.verify_hmac_sha256(key, b"Owls 5", tag) { print("Edited"); }
    return ok(());
}
```

```text
Original
Edited
```

### `crypto.hkdf_sha256`

Derive 1 through 8,160 bytes from input key material with HKDF-SHA256. The salt and context must be identical to reproduce the result. An empty salt selects HKDF's default salt. Use high-entropy key material here. HKDF does not provide password stretching.

### `crypto.hmac_sha256`

Compute a 32-byte authentication tag over the exact input bytes using the shared key.

### `crypto.verify_hmac_sha256`

Verify a complete tag using the provider's HMAC verifier. Returns false for an altered message, an incorrect key or an invalid tag.

## Verify with a public key

A signer can give a verifier the public key without sharing the signing key. Generate a temporary key for one round, or supply a 32-byte seed to recreate a signing key. The seed is private. The example keeps it in memory.

```rustv
use std crypto;

fn main() -> result<unit> {
    let guest = crypto.signing_key()?;
    let seed = crypto.random_bytes(32)?;
    let author = crypto.signing_key_from_seed(seed)?;
    let message = b"Challenge 12";
    let proof = crypto.sign(author, message)?;
    if crypto.verify(crypto.public_key(author), message, proof) { print("Author"); }
    if !crypto.verify(crypto.public_key(guest), message, proof) { print("Different key"); }
    return ok(());
}
```

### `crypto.signing_key`

Generate an Ed25519 signing key. Copies of the returned handle share the key.

### `crypto.signing_key_from_seed`

Construct an Ed25519 signing key from exactly 32 seed bytes. The same seed always produces the same public key.

### `crypto.public_key`

Get the 32-byte Ed25519 public key for a signing key.

### `crypto.sign`

Sign the supplied bytes and return the 64-byte Ed25519 signature, separate from the message.

### `crypto.verify`

Check a signature with a public key and the original message. Returns false for invalid lengths, a different message or a mismatched signature.
