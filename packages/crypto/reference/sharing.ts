import sodium from "libsodium-wrappers-sumo"
import { generateSealKeyPair } from "./keys"
import { sealBox, unsealBox } from "./seal"
import { unwrapKey, wrapKey } from "./wrap"

export type FormRole = "owner" | "editor" | "viewer"
export type FormKeyScheme = "master_wrap_v1" | "account_sealed_box_v1"

export interface AccountSharingKeyRecord {
  sharingPublicKey: string
  wrappedSharingPrivateKey: string
  version: 1
}

export interface EncryptedFormGrant {
  keyScheme: FormKeyScheme
  encryptedFormDataKey: string
  encryptedFormPrivateKey: string
}

export function createAccountSharingKey(
  masterKey: string
): AccountSharingKeyRecord {
  const pair = generateSealKeyPair()
  return {
    sharingPublicKey: pair.publicKey,
    wrappedSharingPrivateKey: wrapKey(pair.privateKey, masterKey),
    version: 1,
  }
}

export function openSharingPrivateKey(
  record: AccountSharingKeyRecord,
  masterKey: string
): string {
  return unwrapKey(record.wrappedSharingPrivateKey, masterKey)
}

const FORM_KEY_BYTES = 32

/**
 * A grant seals both form keys in one box, in `encryptedFormPrivateKey`: the
 * base64 of the private key followed by the data key, 64 bytes. Sealing names
 * no sender, so two separate boxes let someone who can write the database
 * keep a collaborator's genuine private-key box, which their pin accepts, and
 * replace the data-key box with a key of their own. In one box the MAC covers
 * both keys, and replacing it means sealing a private key they do not know.
 *
 * `encryptedFormDataKey` still carries the data key alone, because the API
 * stores both columns, but nothing reads it: the data key is taken only from
 * the combined box. A box holding one key, which is what every grant sealed
 * before this format holds, is refused rather than read the old way.
 */
export function sealFormGrant(
  formDataKey: string,
  formPrivateKey: string,
  recipientPublicKey: string
): EncryptedFormGrant {
  const both = new Uint8Array(FORM_KEY_BYTES * 2)
  both.set(sodium.from_base64(formPrivateKey), 0)
  both.set(sodium.from_base64(formDataKey), FORM_KEY_BYTES)
  return {
    keyScheme: "account_sealed_box_v1",
    encryptedFormDataKey: sealBox(formDataKey, recipientPublicKey),
    encryptedFormPrivateKey: sealBox(sodium.to_base64(both), recipientPublicKey),
  }
}

export function openSealedFormGrant(
  grant: EncryptedFormGrant,
  sharingPrivateKey: string
): { formDataKey: string; formPrivateKey: string } {
  if (grant.keyScheme !== "account_sealed_box_v1") {
    throw new Error("Unsupported form grant")
  }
  const both = sodium.from_base64(
    unsealBox(grant.encryptedFormPrivateKey, sharingPrivateKey)
  )
  if (both.length !== FORM_KEY_BYTES * 2) {
    throw new Error("Unbound form grant")
  }
  return {
    formPrivateKey: sodium.to_base64(both.subarray(0, FORM_KEY_BYTES)),
    formDataKey: sodium.to_base64(both.subarray(FORM_KEY_BYTES)),
  }
}
