import { describe, expect, it } from "vitest";
import sodium from "libsodium-wrappers-sumo";
import vectors from "../vectors/v1.json";
import {
  decryptBytesWithKey,
  decryptWithKey,
  deriveAuthVerifier,
  deriveCodeUnlockKey,
  deriveCodeVerifier,
  deriveFormAccessVerifier,
  deriveQuizKey,
  deriveRecoverySalt,
  deriveRecoveryUnlockKey,
  deriveRecoveryVerifier,
  derivePasskeyUnlockKey,
  deriveUnlockKey,
  deriveVaultSalt,
  encodeBase32,
  formKeyCommitment,
  formKeyPin,
  inviteAcceptTag,
  inviteLinkSecret,
  inviteLinkToken,
  matchesFormKeyPin,
  memberApprovalTag,
  normalizeAccountCode,
  normalizeBase32,
  normalizeRecoveryCode,
  openSealedFormGrant,
  openSharingPrivateKey,
  passkeyPrfSalt,
  sealPublicKeyFromPrivate,
  solvePow,
  unsealBox,
  unsealBoxBytes,
  unwrapAccountKeyForPasskey,
  unwrapKey,
  verifyInviteAcceptTag,
} from "../reference";
import { openOwnerGrant } from "../reference/owner-grant";
import { paddedLength } from "../reference/pad";
import { leadingZeroBits, powHash } from "../reference/pow";

const v = vectors;
const fromB64 = (text: string) => sodium.from_base64(text);
const toB64 = (bytes: Uint8Array) => sodium.to_base64(bytes);
const fingerprintOf = (privateKey: string) =>
  formKeyCommitment(sealPublicKeyFromPrivate(privateKey));

describe("deterministic values are reproduced", () => {
  it("derives salts for every address", () => {
    for (const name of [
      "plain",
      "padded_mixed_case",
      "bom_prefixed",
      "accented_leading_space",
    ] as const) {
      const entry = v.account[name];
      expect(deriveVaultSalt(entry.email)).toBe(entry.vaultSalt);
      expect(deriveRecoverySalt(entry.email)).toBe(entry.recoverySalt);
    }
  });

  it("derives the unlock key and both verifiers", async () => {
    const unlockKey = await deriveUnlockKey(v.account.password, v.account.plain.vaultSalt);
    expect(unlockKey).toBe(v.account.unlockKey);
    expect(deriveAuthVerifier(unlockKey)).toBe(v.account.authVerifier);
    expect(deriveRecoveryVerifier(unlockKey)).toBe(v.account.recoveryVerifier);
  }, 60_000);

  it("normalises and derives from the recovery code", async () => {
    expect(normalizeRecoveryCode(v.recovery.messy)).toBe(v.recovery.normalized);
    expect(v.recovery.normalized).toBe(v.recovery.code.replaceAll("-", ""));
    expect(await deriveRecoveryUnlockKey(v.recovery.messy, v.recovery.email)).toBe(
      v.recovery.unlockKey,
    );
    expect(await deriveRecoveryUnlockKey(v.recovery.code, v.recovery.email)).toBe(
      v.recovery.unlockKey,
    );
  }, 60_000);

  it("encodes and normalises base32", () => {
    expect(encodeBase32(fromB64(v.recovery.bytes)).match(/.{1,4}/g)!.join("-")).toBe(
      v.recovery.code,
    );
    for (const entry of v.base32.encode) {
      expect(encodeBase32(fromB64(entry.bytes))).toBe(entry.encoded);
    }
    for (const entry of v.base32.normalize) {
      expect(normalizeBase32(entry.input)).toBe(entry.normalized);
    }
  });

  it("derives passkey values", () => {
    expect(toB64(passkeyPrfSalt())).toBe(v.passkey.prfSalt);
    expect(derivePasskeyUnlockKey(fromB64(v.passkey.prfOutput))).toBe(v.passkey.unlockKey);
  });

  it("computes padded lengths", () => {
    for (const entry of v.paddedLength) {
      expect(paddedLength(entry.length)).toBe(entry.padded);
    }
  });

  it("derives seal key values", () => {
    expect(sealPublicKeyFromPrivate(v.sealKeys.privateKey)).toBe(v.sealKeys.publicKey);
    expect(formKeyCommitment(v.sealKeys.publicKey)).toBe(v.sealKeys.commitment);
    expect(fingerprintOf(v.sealKeys.privateKey)).toBe(v.sealKeys.fingerprint);
    expect(deriveQuizKey(v.sealKeys.privateKey)).toBe(v.sealKeys.quizKey);
  });

  it("derives every form access verifier, the password used as typed", async () => {
    expect(v.formAccess.cases.length).toBeGreaterThan(0);
    for (const c of v.formAccess.cases) {
      expect(await deriveFormAccessVerifier(c.formId, c.password)).toBe(c.verifier);
    }
  }, 120_000);

  it("computes the approval tag and the pin", () => {
    expect(memberApprovalTag(v.approval.formPrivateKey, v.approval.formId, v.approval.email)).toBe(
      v.approval.tag,
    );
    expect(formKeyPin(v.pin.accountKey, v.pin.formId, v.pin.fingerprint)).toBe(v.pin.pin);
  });

  it("normalises an account code and derives both of its values", () => {
    for (const spelling of [v.accountCode.code, v.accountCode.messy, v.accountCode.normalized]) {
      expect(normalizeAccountCode(spelling)).toBe(v.accountCode.normalized);
      expect(deriveCodeVerifier(spelling)).toBe(v.accountCode.verifier);
      expect(deriveCodeUnlockKey(spelling)).toBe(v.accountCode.unlockKey);
    }
    for (const { input } of v.accountCode.mustFail) {
      expect(() => normalizeAccountCode(input)).toThrow("invalid account code");
      expect(() => deriveCodeVerifier(input)).toThrow("invalid account code");
      expect(() => deriveCodeUnlockKey(input)).toThrow("invalid account code");
    }
  });

  it("hashes each puzzle number, encoded as the vector's input", () => {
    for (const h of v.pow.hashes) {
      const input = Buffer.from(h.number.toString(16).padStart(16, "0"), "hex");
      expect(toB64(input)).toBe(h.input);
      const hash = powHash(h.challenge, h.number);
      expect(toB64(hash)).toBe(h.hash);
      expect(leadingZeroBits(hash)).toBe(h.leadingZeroBits);
    }
  });

  it("finds the smallest puzzle answer in range, or none", () => {
    for (const c of v.pow.solve) {
      expect(solvePow(c.challenge, c.difficulty, c.start, c.tries)).toBe(c.answer);
    }
  }, 60_000);

  it("computes the invitation secret, token and accept tag", () => {
    const i = v.invite;
    expect(inviteLinkSecret(i.accountKey, i.formId, i.nonce)).toBe(i.secret);
    expect(inviteLinkToken(i.secret)).toBe(i.token);
    expect(sealPublicKeyFromPrivate(i.recipientPrivateKey)).toBe(i.recipientPublicKey);
    expect(inviteAcceptTag(i.secret, i.formId, i.recipientPrivateKey)).toBe(i.acceptTag);
    expect(verifyInviteAcceptTag(i.secret, i.formId, i.recipientPublicKey, i.acceptTag)).toBe(true);
  });
});

describe("randomised values open", () => {
  it("unwraps a wrapped key", () => {
    expect(unwrapKey(v.wrap.wrapped, v.wrap.key)).toBe(v.wrap.rawKey);
  });

  it("unwraps an account key for a passkey", () => {
    expect(unwrapAccountKeyForPasskey(v.passkey.wrapped, v.passkey.unlockKey)).toBe(
      v.passkey.accountKey,
    );
  });

  it("decrypts string ciphertexts", () => {
    for (const entry of v.encryptWithKey.cases) {
      expect(decryptWithKey(entry.ciphertext, v.encryptWithKey.key)).toBe(entry.plaintext);
    }
  });

  it("decrypts byte ciphertexts", () => {
    const opened = decryptBytesWithKey(fromB64(v.encryptBytes.ciphertext), v.encryptBytes.key);
    expect(toB64(opened)).toBe(v.encryptBytes.bytes);
  });

  it("opens sealed boxes", () => {
    expect(unsealBox(v.sealBox.text.sealed, v.sealBox.privateKey)).toBe(v.sealBox.text.plaintext);
    const opened = unsealBoxBytes(fromB64(v.sealBox.bytes.sealed), v.sealBox.privateKey);
    expect(toB64(opened)).toBe(v.sealBox.bytes.bytes);
  });

  it("refuses a sharing private key wrapped under the account key itself", () => {
    const planted = { ...v.sharing.record, wrappedSharingPrivateKey: v.sharing.accountKeyWrap };
    expect(() => openSharingPrivateKey(planted as never, v.sharing.accountKey)).toThrow();
  });

  it("opens the sharing private key", () => {
    expect(openSharingPrivateKey(v.sharing.record as never, v.sharing.accountKey)).toBe(
      v.sharing.sharingPrivateKey,
    );
  });

  it("opens a sealed form grant", () => {
    expect(openSealedFormGrant(v.sealedGrant.grant as never, v.sealedGrant.recipientPrivateKey)).toEqual({
      formDataKey: v.sealedGrant.formDataKey,
      formPrivateKey: v.sealedGrant.formPrivateKey,
    });
  });

  it("opens member grants as far as this package can", () => {
    const g = v.memberGrants;
    const cases = g.cases;
    const owner = cases.owner_master_wrap;
    expect(openOwnerGrant(owner.grant.encrypted_form_private_key, g.accountKey, g.formId)).toEqual({
      formDataKey: owner.formDataKey,
      formPrivateKey: owner.formPrivateKey,
    });
    for (const refused of [
      cases.owner_other_form,
      cases.owner_swapped_columns,
      cases.owner_unbound_wrap,
    ]) {
      expect(() =>
        openOwnerGrant(refused.grant.encrypted_form_private_key, g.accountKey, g.formId),
      ).toThrow();
    }
    expect(fingerprintOf(owner.formPrivateKey)).toBe(g.formKeyFingerprint);

    const pinned = cases.collaborator_pinned;
    const opened = openSealedFormGrant(
      {
        keyScheme: "account_sealed_box_v1",
        encryptedFormDataKey: pinned.grant.encrypted_form_data_key,
        encryptedFormPrivateKey: pinned.grant.encrypted_form_private_key,
      },
      g.sharingPrivateKey,
    );
    expect(opened).toEqual({
      formDataKey: pinned.formDataKey,
      formPrivateKey: pinned.formPrivateKey,
    });
    expect(matchesFormKeyPin(pinned.grant.key_pin, g.accountKey, g.formId, g.formKeyFingerprint)).toBe(
      true,
    );
    expect(
      matchesFormKeyPin(
        cases.collaborator_wrong_pin.grant.key_pin,
        g.accountKey,
        g.formId,
        g.formKeyFingerprint,
      ),
    ).toBe(false);
    expect(cases.collaborator_no_pin.grant.key_pin).toBeNull();
    expect(cases.awaiting_keys.grant.encrypted_form_data_key).toBeNull();
    expect(cases.unknown_scheme.grant.key_scheme).toBe("future_v9");

    const asSealed = (grant: { encrypted_form_data_key: string; encrypted_form_private_key: string }) => ({
      keyScheme: "account_sealed_box_v1" as const,
      encryptedFormDataKey: grant.encrypted_form_data_key,
      encryptedFormPrivateKey: grant.encrypted_form_private_key,
    });
    // Another key sealed into the data-key column changes nothing.
    expect(
      openSealedFormGrant(asSealed(cases.collaborator_swapped_data_key.grant), g.sharingPrivateKey),
    ).toEqual({ formDataKey: pinned.formDataKey, formPrivateKey: pinned.formPrivateKey });
    // A box holding the private key alone binds no data key, and is refused.
    expect(() =>
      openSealedFormGrant(asSealed(cases.collaborator_split_grant.grant), g.sharingPrivateKey),
    ).toThrow("Unbound form grant");
  });
});

describe("mustFail entries are refused", () => {
  it("rejects bad recovery codes", () => {
    for (const entry of v.recovery.mustFail) {
      expect(() => normalizeRecoveryCode(entry.input)).toThrow();
    }
  });

  it("rejects a short passkey PRF output", () => {
    expect(() => derivePasskeyUnlockKey(fromB64(v.passkey.shortPrfOutput))).toThrow();
  });

  for (const [name, entry] of Object.entries(v.mustFail)) {
    it(`refuses ${name}`, () => {
      if (entry.kind === "decryptWithKey") {
        expect(() => decryptWithKey(entry.input, (entry as { key: string }).key)).toThrow();
      } else {
        expect(() => unsealBox(entry.input, (entry as { privateKey: string }).privateKey)).toThrow();
      }
    });
  }
});
