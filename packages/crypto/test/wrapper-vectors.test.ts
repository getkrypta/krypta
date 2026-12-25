import { beforeAll, describe, expect, it } from "vitest";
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
  ensureCryptoReady,
  formKeyCommitment,
  formKeyPin,
  GrantError,
  inviteAcceptTag,
  inviteLinkSecret,
  inviteLinkToken,
  matchesFormKeyPin,
  memberApprovalTag,
  normalizeAccountCode,
  normalizeBase32,
  normalizeRecoveryCode,
  openMemberGrantKeys,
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
} from "../src/wrapper";

// test/vectors.test.ts run against the wrapper instead of the reference. The
// padded-length table has no counterpart here: padding is internal to the
// core, and the reference's own test covers the table.
const v = vectors;
const fromB64 = (text: string) => sodium.from_base64(text);
const toB64 = (bytes: Uint8Array) => sodium.to_base64(bytes);
const fingerprintOf = (privateKey: string) =>
  formKeyCommitment(sealPublicKeyFromPrivate(privateKey));

beforeAll(async () => {
  await ensureCryptoReady();
});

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

  it("finds exactly the recorded zero bits for each puzzle number", () => {
    for (const h of v.pow.hashes) {
      expect(solvePow(h.challenge, h.leadingZeroBits, h.number, 1)).toBe(h.number);
      expect(solvePow(h.challenge, h.leadingZeroBits + 1, h.number, 1)).toBeNull();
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
    expect(
      openSealedFormGrant(v.sealedGrant.grant as never, v.sealedGrant.recipientPrivateKey),
    ).toEqual({
      formDataKey: v.sealedGrant.formDataKey,
      formPrivateKey: v.sealedGrant.formPrivateKey,
    });
  });

  it("refuses a sealed form grant of another scheme", () => {
    const grant = { ...v.sealedGrant.grant, keyScheme: "master_wrap_v1" };
    expect(() =>
      openSealedFormGrant(grant as never, v.sealedGrant.recipientPrivateKey),
    ).toThrow("Unsupported form grant");
  });

  it("checks the pins it is given", () => {
    const g = v.memberGrants;
    const cases = g.cases;
    expect(
      matchesFormKeyPin(cases.collaborator_pinned.grant.key_pin, g.accountKey, g.formId, g.formKeyFingerprint),
    ).toBe(true);
    expect(
      matchesFormKeyPin(
        cases.collaborator_wrong_pin.grant.key_pin,
        g.accountKey,
        g.formId,
        g.formKeyFingerprint,
      ),
    ).toBe(false);
  });

  describe("opens member grants as labelled", () => {
    const g = v.memberGrants;
    for (const [name, entry] of Object.entries(g.cases)) {
      it(`${name} is ${entry.expect}`, () => {
        const open = () =>
          openMemberGrantKeys(entry.grant, g.accountKey, g.sharingPrivateKey, g.formId);
        if (entry.expect === "ok") {
          const ok = entry as { formDataKey: string; formPrivateKey: string };
          expect(open()).toEqual({
            formDataKey: ok.formDataKey,
            formPrivateKey: ok.formPrivateKey,
          });
          return;
        }
        let caught: unknown;
        try {
          open();
        } catch (error) {
          caught = error;
        }
        expect(caught).toBeInstanceOf(GrantError);
        expect(caught).toBeInstanceOf(Error);
        expect((caught as GrantError).kind).toBe(entry.expect);
      });
    }
  });
});

describe("mustFail entries are refused", () => {
  it("rejects bad recovery codes", () => {
    for (const entry of v.recovery.mustFail) {
      expect(() => normalizeRecoveryCode(entry.input)).toThrow("invalid recovery code");
    }
  });

  it("rejects a short passkey PRF output", () => {
    expect(() => derivePasskeyUnlockKey(fromB64(v.passkey.shortPrfOutput))).toThrow(
      "passkey PRF output is too short to derive an unlock key",
    );
  });

  // The wrapper's own messages. legacy_unpadded differs from the reference on
  // purpose: the core reports any bad padding as a malformed padded payload,
  // where the reference names a wrong version byte separately.
  const messages: Record<string, string> = {
    flipped_ciphertext: "could not open the data",
    flipped_kem_byte: "could not open the data",
    wrong_seal_tag: "unsupported seal format",
    legacy_unpadded: "malformed padded payload",
    nonzero_padding: "malformed padded payload",
  };

  it("names a message for every entry", () => {
    expect(Object.keys(messages).sort()).toEqual(Object.keys(v.mustFail).sort());
  });

  for (const [name, entry] of Object.entries(v.mustFail)) {
    it(`refuses ${name}`, () => {
      if (entry.kind === "decryptWithKey") {
        expect(() => decryptWithKey(entry.input, (entry as { key: string }).key)).toThrow(
          messages[name],
        );
      } else {
        expect(() => unsealBox(entry.input, (entry as { privateKey: string }).privateKey)).toThrow(
          messages[name],
        );
      }
    });
  }
});
