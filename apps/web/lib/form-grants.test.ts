import { beforeAll, describe, expect, it } from "vitest"
import {
  createAccountSharingKey,
  ensureCryptoReady,
  formKeyPin,
  generateSealKeyPair,
  generateSymmetricKey,
  openSharingPrivateKey,
  sealFormGrant,
  wrapKey,
} from "@krypta/crypto"

import type { AccountSharingMaterial } from "./account-sharing-key"
import { formKeyFingerprint } from "./form-link"
import { openMemberGrant, type MemberGrant } from "./form-grants"
import { FormKeyMismatchError } from "./load-public-form"
import { ownerForm } from "../test/owner-form"

const formId = "0198-form"

let accountKey: string
let sharing: AccountSharingMaterial
let formDataKey: string
let formPrivateKey: string
let sealed: { encryptedFormDataKey: string; encryptedFormPrivateKey: string }
let pin: string

function sealedGrant(overrides: Partial<MemberGrant> = {}): MemberGrant {
  return {
    membership_state: "active",
    key_scheme: "account_sealed_box_v1",
    encrypted_form_data_key: sealed.encryptedFormDataKey,
    encrypted_form_private_key: sealed.encryptedFormPrivateKey,
    key_pin: pin,
    ...overrides,
  }
}

describe("openMemberGrant", () => {
  beforeAll(async () => {
    await ensureCryptoReady()
    accountKey = generateSymmetricKey()
    const record = createAccountSharingKey(accountKey)
    sharing = {
      ...record,
      sharingPrivateKey: openSharingPrivateKey(record, accountKey),
    }
    formDataKey = generateSymmetricKey()
    formPrivateKey = generateSealKeyPair().privateKey
    sealed = sealFormGrant(formDataKey, formPrivateKey, record.sharingPublicKey)
    pin = formKeyPin(accountKey, formId, formKeyFingerprint(formPrivateKey))
  })

  function openAsOwner(columns: {
    encrypted_form_data_key: string
    encrypted_form_private_key: string
  }) {
    return openMemberGrant(
      {
        membership_state: "active",
        key_scheme: "master_wrap_v1",
        ...columns,
        key_pin: null,
      },
      accountKey,
      sharing,
      formId
    )
  }

  it("opens an owner grant with the account key and no pin", () => {
    const { columns, ...keys } = ownerForm(accountKey, formId)
    expect(openAsOwner(columns)).toEqual(keys)
  })

  it("opens an owner grant when the page address has the id in capitals", () => {
    const id = "8f14e45f-ceea-4e7a-9b1d-2c6f0a3b5d71"
    const { columns, ...keys } = ownerForm(accountKey, id)
    const grant = {
      membership_state: "active",
      key_scheme: "master_wrap_v1",
      ...columns,
      key_pin: null,
    } as const
    expect(
      openMemberGrant(grant, accountKey, sharing, id.toUpperCase())
    ).toEqual(keys)
  })

  // Nobody but the owner can make one, but whoever can write the database can
  // move the owner's own around.
  it("refuses an owner grant moved from another form, or with its columns swapped", () => {
    const { columns } = ownerForm(accountKey, formId)
    for (const moved of [
      ownerForm(accountKey, "0198-other").columns,
      {
        encrypted_form_data_key: columns.encrypted_form_private_key,
        encrypted_form_private_key: columns.encrypted_form_data_key,
      },
    ]) {
      expect(() => openAsOwner(moved)).toThrow(FormKeyMismatchError)
    }
  })

  it("refuses the older owner grant, which named no form", () => {
    expect(() =>
      openAsOwner({
        encrypted_form_data_key: wrapKey(formDataKey, accountKey),
        encrypted_form_private_key: wrapKey(formPrivateKey, accountKey),
      })
    ).toThrow(FormKeyMismatchError)
  })

  it("opens a collaborator grant whose pin matches", () => {
    expect(openMemberGrant(sealedGrant(), accountKey, sharing, formId)).toEqual(
      { formDataKey, formPrivateKey }
    )
  })

  // A sealed grant authenticates no sender, so a database writer can seal a
  // private key of their own to any member. The pin is what refuses it.
  it("refuses a collaborator grant whose key does not match the member's pin", () => {
    const planted = generateSealKeyPair().privateKey
    const grant = sealFormGrant(formDataKey, planted, sharing.sharingPublicKey)
    expect(() =>
      openMemberGrant(
        sealedGrant({
          encrypted_form_data_key: grant.encryptedFormDataKey,
          encrypted_form_private_key: grant.encryptedFormPrivateKey,
        }),
        accountKey,
        sharing,
        formId
      )
    ).toThrow(FormKeyMismatchError)
  })

  it("refuses a collaborator grant with the wrong pin", () => {
    const other = formKeyPin(
      accountKey,
      formId,
      formKeyFingerprint(generateSealKeyPair().privateKey)
    )
    expect(() =>
      openMemberGrant(
        sealedGrant({ key_pin: other }),
        accountKey,
        sharing,
        formId
      )
    ).toThrow(FormKeyMismatchError)
  })

  it("refuses a collaborator grant with no pin rather than trusting it", () => {
    expect(() =>
      openMemberGrant(
        sealedGrant({ key_pin: null }),
        accountKey,
        sharing,
        formId
      )
    ).toThrow(FormKeyMismatchError)
  })

  it.each([
    {
      name: "awaiting membership",
      grant: {
        membership_state: "awaiting_keys",
        key_scheme: null,
        encrypted_form_data_key: null,
        encrypted_form_private_key: null,
        key_pin: null,
      },
    },
    {
      name: "incomplete ciphertexts",
      grant: {
        membership_state: "active",
        key_scheme: "master_wrap_v1",
        encrypted_form_data_key: "ciphertext",
        encrypted_form_private_key: null,
        key_pin: null,
      },
    },
  ])("reports a $name as not ready", ({ grant }) => {
    expect(() =>
      openMemberGrant(grant as MemberGrant, accountKey, sharing, formId)
    ).toThrow("Form access is not ready")
  })

  it.each([null, "future_v9"])("rejects scheme %s as unsupported", (scheme) => {
    expect(() =>
      openMemberGrant(
        {
          membership_state: "active",
          key_scheme: scheme,
          encrypted_form_data_key: "ciphertext",
          encrypted_form_private_key: "ciphertext",
          key_pin: null,
        } as unknown as MemberGrant,
        accountKey,
        sharing,
        formId
      )
    ).toThrow("Unsupported form access")
  })
})
