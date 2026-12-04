import { requireCore } from "./runtime";

export type FormRole = "owner" | "editor" | "viewer";
export type FormKeyScheme = "master_wrap_v1" | "account_sealed_box_v1";

export interface AccountSharingKeyRecord {
  sharingPublicKey: string;
  wrappedSharingPrivateKey: string;
  version: 1;
}

export interface EncryptedFormGrant {
  keyScheme: FormKeyScheme;
  encryptedFormDataKey: string;
  encryptedFormPrivateKey: string;
}

type FormKeys = { formDataKey: string; formPrivateKey: string };

export function createAccountSharingKey(masterKey: string): AccountSharingKeyRecord {
  return requireCore().createAccountSharingKey(masterKey) as AccountSharingKeyRecord;
}

export function openSharingPrivateKey(record: AccountSharingKeyRecord, masterKey: string): string {
  return requireCore().openSharingPrivateKey(
    record.sharingPublicKey,
    record.wrappedSharingPrivateKey,
    record.version,
    masterKey,
  );
}

export function sealFormGrant(
  formDataKey: string,
  formPrivateKey: string,
  recipientPublicKey: string,
): EncryptedFormGrant {
  const sealed = requireCore().sealFormGrant(formDataKey, formPrivateKey, recipientPublicKey) as Omit<
    EncryptedFormGrant,
    "keyScheme"
  >;
  return { keyScheme: "account_sealed_box_v1", ...sealed };
}

export function openSealedFormGrant(grant: EncryptedFormGrant, sharingPrivateKey: string): FormKeys {
  // The core opens sealed grants only; the scheme is a TypeScript-side label.
  if (grant.keyScheme !== "account_sealed_box_v1") {
    throw new Error("Unsupported form grant");
  }
  return requireCore().openSealedFormGrant(
    grant.encryptedFormDataKey,
    grant.encryptedFormPrivateKey,
    sharingPrivateKey,
  ) as FormKeys;
}
