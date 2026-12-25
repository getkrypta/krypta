/**
 * Writes vectors/v1.json: the committed test vectors a second implementation
 * (the Rust client core) is checked against. Run with `bun run vectors`.
 *
 * Fixed inputs are literals below, so regenerating changes only the values
 * that carry fresh randomness (nonces, KEM encapsulation). Every key here is
 * a throwaway. All byte values are base64url without padding, except where a
 * field is documented as text.
 *
 * Deterministic entries must be reproduced exactly by the other
 * implementation. Randomised entries (marked "random") cannot be reproduced;
 * the other implementation must open them to the recorded plaintext.
 *
 * File shape:
 *
 * version: 1
 *
 * account:
 *   <name>: { email, vaultSalt, recoverySalt }
 *     names: plain, padded_mixed_case, bom_prefixed, accented_leading_space
 *     (the email is the raw input, including whitespace and a BOM)
 *   password                      text
 *   unlockKey                     Argon2id unlock key for `plain` + password
 *   authVerifier, recoveryVerifier  both of that same unlockKey
 *
 * recovery:
 *   bytes                         the fixed 20 bytes
 *   code                          grouped code (base32, groups of 4, "-")
 *   messy                         a messy spelling of it
 *   normalized                    normalizeRecoveryCode(messy), equals code without "-"
 *   email                         address used for the unlock key
 *   unlockKey                     deriveRecoveryUnlockKey(code, email)
 *   mustFail: [{ input, reason }] inputs normalizeRecoveryCode must reject
 *
 * base32:
 *   encode: [{ bytes, encoded }]  lengths 0, 1, 4, 5, 20
 *   normalize: [{ input, normalized }]   input is text
 *
 * passkey:
 *   prfSalt                       passkeyPrfSalt()
 *   prfOutput, unlockKey          fixed 32-byte PRF output and its unlock key
 *   shortPrfOutput                31 bytes, derivePasskeyUnlockKey must throw
 *   accountKey, wrapped           random: wrapAccountKeyForPasskey(accountKey, unlockKey)
 *
 * paddedLength: [{ length, padded }]   paddedLength(length)
 *
 * sealKeys:
 *   privateKey, publicKey, commitment, fingerprint, quizKey
 *   (fingerprint = formKeyCommitment(sealPublicKeyFromPrivate(privateKey)))
 *
 * approval: { formPrivateKey, formId, email (raw), tag }
 *
 * pin: { accountKey, formId, fingerprint, pin }
 *
 * formAccess:
 *   cases: [{ formId, password (text), verifier }]
 *     deriveFormAccessVerifier(formId, password); the password is used
 *     exactly as typed, so the cases include an Arabic one and one with
 *     surrounding spaces, and two form ids under one password
 *
 * wrap: { key, rawKey, wrapped }    wrapped is random; it unwraps to rawKey
 *
 * encryptWithKey: { key, cases: [{ plaintext (text), ciphertext }] }   ciphertext random
 *
 * encryptBytes: { key, bytes, ciphertext }     ciphertext random
 *
 * sealBox:
 *   privateKey, publicKey
 *   text: { plaintext (text), sealed }          sealed random
 *   bytes: { bytes, sealed }                    sealed random, unpadded sealBoxBytes
 *
 * sharing: { accountKey, record: { sharingPublicKey, wrappedSharingPrivateKey,
 *            version }, sharingPrivateKey }     record is random
 *
 * sealedGrant: { recipientPrivateKey, recipientPublicKey, formDataKey,
 *                formPrivateKey, grant: { keyScheme, encryptedFormDataKey,
 *                encryptedFormPrivateKey } }    grant is random; the
 *                private-key box holds both keys, private then data
 *
 * memberGrants:
 *   accountKey, sharingPrivateKey, sharingPublicKey, formId,
 *   formKeyFingerprint              fingerprint of the real form private key
 *   cases: { <name>: { grant: { membership_state, key_scheme,
 *            encrypted_form_data_key, encrypted_form_private_key, key_pin },
 *            expect: "ok" | "key_mismatch" | "not_ready" | "unsupported",
 *            formDataKey?, formPrivateKey? } }   the last two only when expect is "ok"
 *   names: owner_master_wrap, owner_other_form, owner_swapped_columns,
 *          owner_unbound_wrap, collaborator_pinned, collaborator_wrong_pin,
 *          collaborator_no_pin, collaborator_swapped_data_key,
 *          collaborator_split_grant, awaiting_keys, unknown_scheme
 *
 * accountCode:
 *   code, messy                   the recovery entry's code and spelling (same format)
 *   normalized                    32 characters, no dashes
 *   verifier, unlockKey           deriveCodeVerifier(code), deriveCodeUnlockKey(code)
 *   mustFail: [{ input, reason }] inputs normalizeAccountCode must reject
 *
 * pow: the signup puzzle, which the API checks with its own Argon2 crate
 *   hashes: [{ challenge (16 bytes), number, input, hash, leadingZeroBits }]
 *     input is the 8 bytes hashed for number, most significant first
 *   solve: [{ challenge, difficulty, start, tries, answer }]
 *     answer is the smallest in range, or null when there is none
 *
 * invite: { accountKey, formId, nonce, secret, token, recipientPrivateKey,
 *           recipientPublicKey, acceptTag }
 *
 * mustFail: { <name>: { kind, key | privateKey, input } }
 *   kind is "decryptWithKey" (key, input is a ciphertext) or "unsealBox"
 *   (privateKey, input is a sealed string). Opening must throw.
 *   names: flipped_ciphertext, flipped_kem_byte, wrong_seal_tag,
 *          legacy_unpadded, nonzero_padding
 */
import { writeFileSync } from "node:fs";
import sodium from "libsodium-wrappers-sumo";
import {
  createAccountSharingKey,
  deriveAuthVerifier,
  deriveCodeUnlockKey,
  deriveCodeVerifier,
  deriveFormAccessVerifier,
  deriveQuizKey,
  deriveRecoverySalt,
  deriveRecoveryUnlockKey,
  deriveUnlockKey,
  deriveVaultSalt,
  deriveRecoveryVerifier,
  derivePasskeyUnlockKey,
  encodeBase32,
  encryptBytesWithKey,
  encryptWithKey,
  formKeyCommitment,
  formKeyPin,
  inviteAcceptTag,
  inviteLinkSecret,
  inviteLinkToken,
  memberApprovalTag,
  normalizeAccountCode,
  normalizeBase32,
  normalizeRecoveryCode,
  openSharingPrivateKey,
  passkeyPrfSalt,
  sealBox,
  sealBoxBytes,
  sealFormGrant,
  sealPublicKeyFromPrivate,
  solvePow,
  wrapAccountKeyForPasskey,
  wrapKey,
} from "../reference";
import { sealOwnerGrant } from "../reference/owner-grant";
import { pad, paddedLength } from "../reference/pad";
import { leadingZeroBits, powHash } from "../reference/pow";

await sodium.ready;

const b64 = (bytes: Uint8Array): string => sodium.to_base64(bytes);
const bytesFrom = (length: number, start = 0): Uint8Array =>
  Uint8Array.from({ length }, (_, i) => (start + i) & 255);
const key = (start: number): string => b64(bytesFrom(32, start));

const fingerprintOf = (privateKey: string): string =>
  formKeyCommitment(sealPublicKeyFromPrivate(privateKey));

// --- account ---------------------------------------------------------------
const emails = {
  plain: "user@example.com",
  padded_mixed_case: "  Test@Example.com ",
  bom_prefixed: "\ufeffuser@example.com",
  accented_leading_space: " ÉCOLE@Example.com",
};
const password = "correct horse battery staple";
const account: Record<string, unknown> = {};
for (const [name, email] of Object.entries(emails)) {
  account[name] = {
    email,
    vaultSalt: deriveVaultSalt(email),
    recoverySalt: deriveRecoverySalt(email),
  };
}
const unlockKey = await deriveUnlockKey(password, deriveVaultSalt(emails.plain));
account.password = password;
account.unlockKey = unlockKey;
account.authVerifier = deriveAuthVerifier(unlockKey);
account.recoveryVerifier = deriveRecoveryVerifier(unlockKey);

// --- recovery --------------------------------------------------------------
// generateRecoveryCode takes no fixed bytes, so its formatting is applied here.
const recoveryBytes = Uint8Array.from({ length: 20 }, (_, i) => (5 + i * 7) & 255);
const recoveryCode = encodeBase32(recoveryBytes)
  .match(/.{1,4}/g)!
  .join("-");
const messy = recoveryCode
  .toLowerCase()
  .replace(/0/g, "o")
  .replace(/1/g, (_, offset: number) => (offset % 2 === 0 ? "i" : "l"))
  .replace(/-/g, " ");
const recovery = {
  bytes: b64(recoveryBytes),
  code: recoveryCode,
  messy: ` ${messy} `,
  normalized: normalizeRecoveryCode(messy),
  email: emails.plain,
  unlockKey: await deriveRecoveryUnlockKey(recoveryCode, emails.plain),
  mustFail: [
    { input: "A".repeat(31), reason: "31 characters after normalising" },
    { input: "A".repeat(33), reason: "33 characters after normalising" },
  ],
};
if (!recoveryCode.includes("0") || (recoveryCode.match(/1/g) ?? []).length < 2) {
  throw new Error("recovery fixture must contain a 0 and two 1s to exercise folding");
}

// --- base32 ----------------------------------------------------------------
const base32 = {
  encode: [0, 1, 4, 5, 20].map((length) => {
    const bytes = bytesFrom(length, 7);
    return { bytes: b64(bytes), encoded: encodeBase32(bytes) };
  }),
  normalize: ["  ab-cd ef ", "OIL0-1lio", "0123-4567-89ab-cdef"].map((input) => ({
    input,
    normalized: normalizeBase32(input),
  })),
};

// --- passkey ---------------------------------------------------------------
const prfOutput = bytesFrom(32, 50);
const passkeyUnlockKey = derivePasskeyUnlockKey(prfOutput);
const passkeyAccountKey = key(200);
const passkey = {
  prfSalt: b64(passkeyPrfSalt()),
  prfOutput: b64(prfOutput),
  unlockKey: passkeyUnlockKey,
  shortPrfOutput: b64(bytesFrom(31, 50)),
  accountKey: passkeyAccountKey,
  wrapped: wrapAccountKeyForPasskey(passkeyAccountKey, passkeyUnlockKey),
};

// --- paddedLength ----------------------------------------------------------
const paddedLengths = [
  0, 1, 1023, 1024, 1025, 2047, 2048, 2049, 4096, 65535, 65536, 1000000,
].map((length) => ({ length, padded: paddedLength(length) }));

// --- sealKeys, approval, pin ----------------------------------------------
const sealSeed = key(0);
const sealKeys = {
  privateKey: sealSeed,
  publicKey: sealPublicKeyFromPrivate(sealSeed),
  commitment: formKeyCommitment(sealPublicKeyFromPrivate(sealSeed)),
  fingerprint: fingerprintOf(sealSeed),
  quizKey: deriveQuizKey(sealSeed),
};

const formId = "0192f5a0-7c1e-4b3a-9d2f-5e6a7b8c9d0e";
const approvalPrivateKey = key(10);
const approvalEmail = " Invitee@Example.com ";
const approval = {
  formPrivateKey: approvalPrivateKey,
  formId,
  email: approvalEmail,
  tag: memberApprovalTag(approvalPrivateKey, formId, approvalEmail),
};

const pinAccountKey = key(20);
const pinFingerprint = fingerprintOf(key(30));
const pin = {
  accountKey: pinAccountKey,
  formId,
  fingerprint: pinFingerprint,
  pin: formKeyPin(pinAccountKey, formId, pinFingerprint),
};

// --- formAccess ------------------------------------------------------------
const formAccessCases = [
  { formId, password: "correct horse battery staple" },
  { formId: "4c1f6a3e-2b7d-4e9a-8f05-1d3c5b7a9e2f", password: "correct horse battery staple" },
  { formId, password: "كلمة المرور السرية" },
  { formId, password: "  correct horse battery staple  " },
];
const formAccess = {
  cases: await Promise.all(
    formAccessCases.map(async (c) => ({
      ...c,
      verifier: await deriveFormAccessVerifier(c.formId, c.password),
    })),
  ),
};

// --- symmetric -------------------------------------------------------------
const wrapMaster = key(40);
const wrapRaw = key(60);
const wrap = { key: wrapMaster, rawKey: wrapRaw, wrapped: wrapKey(wrapRaw, wrapMaster) };

const symKey = key(70);
const encryptCases = ["", "Feedback form, قهوة", "x".repeat(3000)];
const encryptWithKeyVectors = {
  key: symKey,
  cases: encryptCases.map((plaintext) => ({
    plaintext,
    ciphertext: encryptWithKey(plaintext, symKey),
  })),
};

const fileBytes = bytesFrom(100, 3);
const encryptBytes = {
  key: symKey,
  bytes: b64(fileBytes),
  ciphertext: b64(encryptBytesWithKey(fileBytes, symKey)),
};

// --- sealBox ---------------------------------------------------------------
const boxPrivate = key(80);
const boxPublic = sealPublicKeyFromPrivate(boxPrivate);
const boxText = '{"q1":"yes"}';
const sealBoxVectors = {
  privateKey: boxPrivate,
  publicKey: boxPublic,
  text: { plaintext: boxText, sealed: sealBox(boxText, boxPublic) },
  bytes: { bytes: b64(fileBytes), sealed: b64(sealBoxBytes(fileBytes, boxPublic)) },
};

// --- sharing, sealedGrant --------------------------------------------------
const sharingAccountKey = key(90);
const sharingRecord = createAccountSharingKey(sharingAccountKey);
const sharing = {
  accountKey: sharingAccountKey,
  record: sharingRecord,
  sharingPrivateKey: openSharingPrivateKey(sharingRecord, sharingAccountKey),
  // Wrapped under the account key itself, as it was before it had a wrapping
  // key of its own. Must fail.
  accountKeyWrap: wrapKey(
    openSharingPrivateKey(sharingRecord, sharingAccountKey),
    sharingAccountKey,
  ),
};

const recipientPrivate = key(110);
const recipientPublic = sealPublicKeyFromPrivate(recipientPrivate);
const grantDataKey = key(120);
const grantPrivateKey = key(130);
const sealedGrant = {
  recipientPrivateKey: recipientPrivate,
  recipientPublicKey: recipientPublic,
  formDataKey: grantDataKey,
  formPrivateKey: grantPrivateKey,
  grant: sealFormGrant(grantDataKey, grantPrivateKey, recipientPublic),
};

// --- memberGrants ----------------------------------------------------------
const mgAccountKey = key(140);
const mgSharingPrivate = key(150);
const mgSharingPublic = sealPublicKeyFromPrivate(mgSharingPrivate);
const mgFormDataKey = key(160);
const mgFormPrivateKey = key(170);
const mgFingerprint = fingerprintOf(mgFormPrivateKey);
const otherFingerprint = fingerprintOf(key(180));
const sealed = sealFormGrant(mgFormDataKey, mgFormPrivateKey, mgSharingPublic);
const collaborator = (keyPin: string | null, scheme: string | null = "account_sealed_box_v1") => ({
  membership_state: "active",
  key_scheme: scheme,
  encrypted_form_data_key: sealed.encryptedFormDataKey,
  encrypted_form_private_key: sealed.encryptedFormPrivateKey,
  key_pin: keyPin,
});
const opened = { formDataKey: mgFormDataKey, formPrivateKey: mgFormPrivateKey };
const ownerGrant = (box: { encryptedFormDataKey: string; encryptedFormPrivateKey: string }) => ({
  membership_state: "active",
  key_scheme: "master_wrap_v1",
  encrypted_form_data_key: box.encryptedFormDataKey,
  encrypted_form_private_key: box.encryptedFormPrivateKey,
  key_pin: null,
});
const ownerBox = sealOwnerGrant(mgFormDataKey, mgFormPrivateKey, mgAccountKey, formId);
const memberGrants = {
  accountKey: mgAccountKey,
  sharingPrivateKey: mgSharingPrivate,
  sharingPublicKey: mgSharingPublic,
  formId,
  formKeyFingerprint: mgFingerprint,
  cases: {
    owner_master_wrap: {
      grant: ownerGrant(ownerBox),
      expect: "ok",
      ...opened,
    },
    // The owner's keys for another form, whole and genuine.
    owner_other_form: {
      grant: ownerGrant(
        sealOwnerGrant(mgFormDataKey, mgFormPrivateKey, mgAccountKey, "another-form"),
      ),
      expect: "key_mismatch",
    },
    // The two columns of one genuine row, exchanged.
    owner_swapped_columns: {
      grant: ownerGrant({
        encryptedFormDataKey: ownerBox.encryptedFormPrivateKey,
        encryptedFormPrivateKey: ownerBox.encryptedFormDataKey,
      }),
      expect: "key_mismatch",
    },
    // The shape before grants were bound to a form: each key alone under the
    // account key, which opened for any form and in either column.
    owner_unbound_wrap: {
      grant: ownerGrant({
        encryptedFormDataKey: wrapKey(mgFormDataKey, mgAccountKey),
        encryptedFormPrivateKey: wrapKey(mgFormPrivateKey, mgAccountKey),
      }),
      expect: "key_mismatch",
    },
    collaborator_pinned: {
      grant: collaborator(formKeyPin(mgAccountKey, formId, mgFingerprint)),
      expect: "ok",
      ...opened,
    },
    collaborator_wrong_pin: {
      grant: collaborator(formKeyPin(mgAccountKey, formId, otherFingerprint)),
      expect: "key_mismatch",
    },
    collaborator_no_pin: { grant: collaborator(null), expect: "key_mismatch" },
    awaiting_keys: {
      grant: {
        membership_state: "awaiting_keys",
        key_scheme: null,
        encrypted_form_data_key: null,
        encrypted_form_private_key: null,
        key_pin: null,
      },
      expect: "not_ready",
    },
    // The data-key column is not read: a box of another key there changes
    // nothing, which is the swap the combined box exists to defeat.
    collaborator_swapped_data_key: {
      grant: {
        ...collaborator(formKeyPin(mgAccountKey, formId, mgFingerprint)),
        encrypted_form_data_key: sealBox(key(200), mgSharingPublic),
      },
      expect: "ok",
      ...opened,
    },
    // A private-key box holding one key, as grants sealed before the combined
    // box did, is refused even with a matching pin: it binds no data key.
    collaborator_split_grant: {
      grant: {
        ...collaborator(formKeyPin(mgAccountKey, formId, mgFingerprint)),
        encrypted_form_private_key: sealBox(mgFormPrivateKey, mgSharingPublic),
      },
      expect: "key_mismatch",
    },
    unknown_scheme: {
      grant: collaborator(formKeyPin(mgAccountKey, formId, mgFingerprint), "future_v9"),
      expect: "unsupported",
    },
  },
};

// --- accountCode -----------------------------------------------------------
const accountCode = {
  code: recovery.code,
  messy: recovery.messy,
  normalized: normalizeAccountCode(recovery.messy),
  verifier: deriveCodeVerifier(recovery.code),
  unlockKey: deriveCodeUnlockKey(recovery.code),
  mustFail: recovery.mustFail,
};

// --- pow -------------------------------------------------------------------
const powChallenge = b64(bytesFrom(16, 210));
// The last number needs more than 32 bits, so a truncated one is caught.
const powHashes = [0, 1, 258, 2 ** 40 + 5].map((number) => {
  const input = new Uint8Array(8);
  new DataView(input.buffer).setBigUint64(0, BigInt(number), false);
  const hash = powHash(powChallenge, number);
  return {
    challenge: powChallenge,
    number,
    input: b64(input),
    hash: b64(hash),
    leadingZeroBits: leadingZeroBits(hash),
  };
});
const powSolve = (difficulty: number, start: number, tries: number) => ({
  challenge: powChallenge,
  difficulty,
  start,
  tries,
  answer: solvePow(powChallenge, difficulty, start, tries),
});
const powFirst = powSolve(5, 0, 1000);
const powHigh = powSolve(4, 2 ** 40, 1000);
if (!powFirst.answer || powHigh.answer === null) {
  throw new Error("the pow fixture needs an answer after 0");
}
const pow = {
  hashes: powHashes,
  solve: [powSolve(0, 7, 1), powFirst, powSolve(5, 0, powFirst.answer), powHigh],
};

// --- invite ----------------------------------------------------------------
const inviteAccountKey = key(220);
const inviteNonce = key(230);
const inviteRecipient = key(240);
const inviteSecret = inviteLinkSecret(inviteAccountKey, formId, inviteNonce);
const invite = {
  accountKey: inviteAccountKey,
  formId,
  nonce: inviteNonce,
  secret: inviteSecret,
  token: inviteLinkToken(inviteSecret),
  recipientPrivateKey: inviteRecipient,
  recipientPublicKey: sealPublicKeyFromPrivate(inviteRecipient),
  acceptTag: inviteAcceptTag(inviteSecret, formId, inviteRecipient),
};

// --- mustFail --------------------------------------------------------------
const mfKey = key(190);
const flipped = sodium.from_base64(encryptWithKey("tamper me", mfKey));
flipped[sodium.crypto_secretbox_NONCEBYTES + 3] ^= 1;

const sealedForFlip = sodium.from_base64(sealBox("tamper me", boxPublic));
const kemFlipped = sealedForFlip.slice();
kemFlipped[2 + 10] ^= 1;
const wrongTag = sealedForFlip.slice();
wrongTag.set(sodium.from_string("K3"), 0);

const secretboxOver = (message: Uint8Array): string => {
  const nonce = bytesFrom(sodium.crypto_secretbox_NONCEBYTES, 33);
  const ciphertext = sodium.crypto_secretbox_easy(message, nonce, sodium.from_base64(mfKey));
  return b64(new Uint8Array([...nonce, ...ciphertext]));
};
const dirtyPadding = pad(sodium.from_string("padded"));
dirtyPadding[dirtyPadding.length - 1] = 1;

const mustFail = {
  flipped_ciphertext: { kind: "decryptWithKey", key: mfKey, input: b64(flipped) },
  flipped_kem_byte: { kind: "unsealBox", privateKey: boxPrivate, input: b64(kemFlipped) },
  wrong_seal_tag: { kind: "unsealBox", privateKey: boxPrivate, input: b64(wrongTag) },
  legacy_unpadded: {
    kind: "decryptWithKey",
    key: mfKey,
    input: secretboxOver(sodium.from_string("legacy unpadded text")),
  },
  nonzero_padding: { kind: "decryptWithKey", key: mfKey, input: secretboxOver(dirtyPadding) },
};

const vectors = {
  version: 1,
  account,
  recovery,
  base32,
  passkey,
  paddedLength: paddedLengths,
  sealKeys,
  approval,
  pin,
  formAccess,
  wrap,
  encryptWithKey: encryptWithKeyVectors,
  encryptBytes,
  sealBox: sealBoxVectors,
  sharing,
  sealedGrant,
  memberGrants,
  accountCode,
  pow,
  invite,
  mustFail,
};

writeFileSync(
  new URL("../vectors/v1.json", import.meta.url),
  JSON.stringify(vectors, null, 2) + "\n",
);
