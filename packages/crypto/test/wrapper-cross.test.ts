import { beforeAll, describe, expect, it } from "vitest";
import * as reference from "../reference";
import { verifyPow } from "../reference/pow";
import * as wrapper from "../src/wrapper";

// Each implementation writes and the other one reads, for every format that
// leaves the browser. The vectors pin fixed values; this covers fresh
// randomness from both sides.
type Api = typeof reference;
const TEXTS = ["", "مرحبا بالعالم، هذا نموذج", "x".repeat(3000)];
const FILE = Uint8Array.from({ length: 4099 }, (_, i) => (i * 31) % 256);
const FORM_ID = "0b5c9d2e-6f1a-4c3b-9e8d-7a6b5c4d3e2f";
const EMAIL = "  Collaborator@Example.com ";
const PRF_OUTPUT = Uint8Array.from({ length: 32 }, (_, i) => i * 7 + 1);

beforeAll(async () => {
  await wrapper.ensureCryptoReady();
});

function interop(name: string, write: Api, read: Api) {
  describe(name, () => {
    it("unwraps a wrapped key", () => {
      const raw = write.generateSymmetricKey();
      const master = read.generateSymmetricKey();
      expect(read.unwrapKey(write.wrapKey(raw, master), master)).toBe(raw);
    });

    it("decrypts string ciphertext: empty, Arabic and 3000 characters", () => {
      const key = write.generateSymmetricKey();
      for (const text of TEXTS) {
        expect(read.decryptWithKey(write.encryptWithKey(text, key), key)).toBe(text);
      }
    });

    it("decrypts file bytes", () => {
      const key = write.generateSymmetricKey();
      expect(read.decryptBytesWithKey(write.encryptBytesWithKey(FILE, key), key)).toEqual(FILE);
    });

    it("opens sealed text and sealed bytes", () => {
      const pair = read.generateSealKeyPair();
      for (const text of TEXTS) {
        expect(read.unsealBox(write.sealBox(text, pair.publicKey), pair.privateKey)).toBe(text);
      }
      expect(read.unsealBoxBytes(write.sealBoxBytes(FILE, pair.publicKey), pair.privateKey)).toEqual(
        FILE,
      );
    });

    it("opens an account sharing key", () => {
      const accountKey = write.generateAccountKey();
      const record = write.createAccountSharingKey(accountKey);
      expect(record.version).toBe(2);
      const opened = read.openSharingPrivateKey(record, accountKey);
      expect(read.sealPublicKeyFromPrivate(opened)).toBe(record.sharingPublicKey);
    });

    it("opens a sealed form grant", () => {
      const recipient = read.generateSealKeyPair();
      const formDataKey = write.generateSymmetricKey();
      const formPrivateKey = write.generateSealKeyPair().privateKey;
      const grant = write.sealFormGrant(formDataKey, formPrivateKey, recipient.publicKey);
      expect(grant.keyScheme).toBe("account_sealed_box_v1");
      expect(read.openSealedFormGrant(grant, recipient.privateKey)).toEqual({
        formDataKey,
        formPrivateKey,
      });
    });

    it("accepts a pin and an approval tag", () => {
      const accountKey = write.generateAccountKey();
      const formPrivateKey = write.generateSealKeyPair().privateKey;
      const fingerprint = write.formKeyCommitment(write.sealPublicKeyFromPrivate(formPrivateKey));
      const pin = write.formKeyPin(accountKey, FORM_ID, fingerprint);
      expect(read.matchesFormKeyPin(pin, accountKey, FORM_ID, fingerprint)).toBe(true);
      expect(read.formKeyPin(accountKey, FORM_ID, fingerprint)).toBe(pin);
      const tag = write.memberApprovalTag(formPrivateKey, FORM_ID, EMAIL);
      expect(read.matchesMemberApprovalTag(tag, formPrivateKey, FORM_ID, EMAIL)).toBe(true);
      expect(read.memberApprovalTag(formPrivateKey, FORM_ID, EMAIL)).toBe(tag);
    });

    it("accepts a form key commitment", () => {
      const publicKey = write.generateSealKeyPair().publicKey;
      const commitment = write.formKeyCommitment(publicKey);
      expect(read.matchesFormKeyCommitment(publicKey, commitment)).toBe(true);
      const other = write.generateSealKeyPair().publicKey;
      expect(read.matchesFormKeyCommitment(other, commitment)).toBe(false);
    });

    it("unwraps an account key wrapped for a password or a passkey", () => {
      const accountKey = write.generateAccountKey();
      // A passkey unlock key is a plain BLAKE2b of the PRF output, so it
      // stands in for an Argon2id unlock key without the cost of one.
      const unlockKey = write.derivePasskeyUnlockKey(PRF_OUTPUT);
      expect(read.derivePasskeyUnlockKey(PRF_OUTPUT)).toBe(unlockKey);
      expect(read.unwrapAccountKey(write.wrapAccountKey(accountKey, unlockKey), unlockKey)).toBe(
        accountKey,
      );
      expect(
        read.unwrapAccountKeyForPasskey(
          write.wrapAccountKeyForPasskey(accountKey, unlockKey),
          unlockKey,
        ),
      ).toBe(accountKey);
    });

    it("refuses an approval tag for another address", () => {
      const formPrivateKey = write.generateSealKeyPair().privateKey;
      const tag = write.memberApprovalTag(formPrivateKey, FORM_ID, EMAIL);
      expect(
        read.matchesMemberApprovalTag(tag, formPrivateKey, FORM_ID, "someone.else@example.com"),
      ).toBe(false);
    });

    it("derives the same values from a generated account code", () => {
      const code = write.generateAccountCode();
      expect(code).toMatch(/^[0-9A-HJKMNP-TV-Z]{4}(-[0-9A-HJKMNP-TV-Z]{4}){7}$/);
      const typed = code.toLowerCase().replaceAll("-", " ").replaceAll("0", "o");
      expect(read.deriveCodeVerifier(typed)).toBe(write.deriveCodeVerifier(code));
      expect(read.deriveCodeUnlockKey(typed)).toBe(write.deriveCodeUnlockKey(code));
      expect(read.deriveCodeVerifier(code)).not.toBe(read.deriveCodeUnlockKey(code));
    });

    it("verifies an accept tag, and only for its secret, form and key", () => {
      const accountKey = write.generateAccountKey();
      const nonce = write.generateSymmetricKey();
      const secret = write.inviteLinkSecret(accountKey, FORM_ID, nonce);
      expect(read.inviteLinkSecret(accountKey, FORM_ID, nonce)).toBe(secret);
      expect(read.inviteLinkToken(secret)).toBe(write.inviteLinkToken(secret));

      const { publicKey, privateKey } = write.generateSealKeyPair();
      const tag = write.inviteAcceptTag(secret, FORM_ID, privateKey);
      expect(read.verifyInviteAcceptTag(secret, FORM_ID, publicKey, tag)).toBe(true);
      const substituted = write.generateSealKeyPair().publicKey;
      expect(read.verifyInviteAcceptTag(secret, FORM_ID, substituted, tag)).toBe(false);
      expect(read.verifyInviteAcceptTag(secret, "another-form", publicKey, tag)).toBe(false);
      const otherSecret = write.inviteLinkSecret(accountKey, FORM_ID, write.generateSymmetricKey());
      expect(read.verifyInviteAcceptTag(otherSecret, FORM_ID, publicKey, tag)).toBe(false);
      expect(read.verifyInviteAcceptTag(secret, FORM_ID, publicKey, "***")).toBe(false);
    });

    it("refuses what an invitation cannot be made from", () => {
      const key = write.generateAccountKey();
      expect(() => write.inviteLinkSecret(key, FORM_ID, "")).toThrow();
      expect(() => write.inviteLinkSecret(key, "a\u0000b", key)).toThrow("invalid input");
      expect(() => write.inviteAcceptTag(key, "a\u0000b", key)).toThrow("invalid input");
    });

    it("finds a puzzle answer that verifies, where the number before it does not", () => {
      const challenge = Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString("base64url");
      const answer = write.solvePow(challenge, 4, 1, 1000)!;
      expect(verifyPow(challenge, 4, answer)).toBe(true);
      if (answer > 1) expect(verifyPow(challenge, 4, answer - 1)).toBe(false);
      expect(write.solvePow(challenge, 0, 9, 1)).toBe(9);
      expect(write.solvePow(challenge, 256, 0, 2)).toBeNull();
      expect(() => write.solvePow("AAAA", 0, 0, 1)).toThrow("invalid input");
      expect(() => write.solvePow(challenge, 257, 0, 1)).toThrow("invalid input");
    }, 60_000);

    it("accepts a generated recovery code", async () => {
      const code = write.generateRecoveryCode();
      expect(code).toMatch(/^[0-9A-HJKMNP-TV-Z]{4}(-[0-9A-HJKMNP-TV-Z]{4}){7}$/);
      expect(read.normalizeRecoveryCode(code)).toBe(code.replaceAll("-", ""));
      expect(await read.deriveRecoveryUnlockKey(code, EMAIL)).toBe(
        await write.deriveRecoveryUnlockKey(code, EMAIL),
      );
    }, 60_000);
  });
}

interop("reference opens what the wrapper writes", wrapper, reference);
interop("the wrapper opens what the reference writes", reference, wrapper);

describe("solvePow in the wrapper", () => {
  it("refuses a range a JavaScript number cannot hold exactly", () => {
    const challenge = "0tPU1dbX2Nna29zd3t_g4Q";
    for (const [start, tries] of [[-1, 1], [0.5, 1], [0, -1], [0, 2 ** 32], [2 ** 53 - 1, 1]]) {
      expect(() => wrapper.solvePow(challenge, 0, start, tries)).toThrow("invalid input");
    }
    expect(() => wrapper.solvePow(challenge, NaN, 0, 1)).toThrow("invalid input");
  });
});

describe("a wrapper-generated seed gives the same public key in both", () => {
  it("derives the public key from the private key", () => {
    const pair = wrapper.generateSealKeyPair();
    expect(reference.sealPublicKeyFromPrivate(pair.privateKey)).toBe(pair.publicKey);
    expect(wrapper.sealPublicKeyFromPrivate(pair.privateKey)).toBe(pair.publicKey);
  });
});
