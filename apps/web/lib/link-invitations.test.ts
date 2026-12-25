import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest"

const apiFetch = vi.hoisted(() => vi.fn())
vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  apiFetch,
}))

import {
  createAccountSharingKey,
  ensureCryptoReady,
  formKeyPin,
  generateSymmetricKey,
  inviteLinkSecret,
  memberApprovalTag,
  openMemberGrantKeys,
  openSharingPrivateKey,
  wrapKey,
} from "@krypta/crypto"
import type { AccountSharingMaterial } from "./account-sharing-key"
import { formKeyFingerprint } from "./form-link"
import { takeInvitationLink, type LinkInvitation } from "./invitation-flow"
import {
  acceptLinkInvitation,
  createLinkInvitation,
  invitationLink,
  previewLinkInvitation,
} from "./link-invitations"
import {
  declineLinkMember,
  giveLinkMemberAccess,
  provisionPendingMembers,
  type LinkMember,
} from "./provisioning"
import { ownerForm } from "../test/owner-form"

/*
 * The whole exchange against the real core, with only the network replaced, so
 * a check that is handed the wrong key, form or nonce fails here for the
 * reason it would fail in a browser.
 */
const origin = "https://krypta.example"
const formId = "0198e904-aa65-4bd1-a2d2-b734286d8f72"
const otherFormId = "0198e904-aa65-4bd1-a2d2-b734286d8f73"
const memberId = "0198e904-aa65-7bd1-a2d2-b734286d8f74"

function account() {
  const accountKey = generateSymmetricKey()
  const record = createAccountSharingKey(accountKey)
  const sharing: AccountSharingMaterial = {
    ...record,
    sharingPrivateKey: openSharingPrivateKey(record, accountKey),
  }
  return { accountKey, sharing }
}

let owner: ReturnType<typeof account>
let recipient: ReturnType<typeof account>
let stranger: ReturnType<typeof account>
let formDataKey: string
let formPrivateKey: string
let ownerColumns: ReturnType<typeof ownerForm>["columns"]
let link: string
let opened: LinkInvitation
let nonce: string
let created: Record<string, string>
let accepted: Record<string, string>

const lastBody = () =>
  JSON.parse(String(apiFetch.mock.lastCall![1].body)) as Record<string, string>

function open(url: string) {
  return takeInvitationLink(new URL(url).hash, () => undefined)
}

function waiting(overrides: Record<string, unknown> = {}) {
  return {
    form_id: formId,
    member_id: memberId,
    recipient_sharing_public_key: recipient.sharing.sharingPublicKey,
    owner_key_scheme: "master_wrap_v1",
    owner_encrypted_form_data_key: ownerColumns.encrypted_form_data_key,
    owner_encrypted_form_private_key: ownerColumns.encrypted_form_private_key,
    owner_key_pin: null,
    member_email: null,
    short_name: "3f9a1c2e",
    role: "editor",
    approval_tag: null,
    link_nonce: nonce,
    accept_tag: accepted.accept_tag,
    ...overrides,
  }
}

/** One owner visit: what was asked about, and what failed. */
async function visit(item: Record<string, unknown>) {
  apiFetch.mockResolvedValueOnce({ items: [item] })
  const asked: LinkMember[] = []
  const failures: string[] = []
  const activated = await provisionPendingMembers(
    owner.accountKey,
    owner.sharing,
    (reason) => failures.push(reason),
    (member) => asked.push(member)
  )
  return { asked, failures, activated }
}

beforeAll(async () => {
  await ensureCryptoReady()
  owner = account()
  recipient = account()
  stranger = account()
  ;({
    formDataKey,
    formPrivateKey,
    columns: ownerColumns,
  } = ownerForm(owner.accountKey, formId))

  apiFetch.mockResolvedValue({})
  link = await createLinkInvitation(
    origin,
    { accountKey: owner.accountKey, formId, formPrivateKey },
    "editor"
  )
  created = lastBody()
  nonce = created.link_nonce
  opened = open(link) as LinkInvitation
  await acceptLinkInvitation(opened, recipient.accountKey, recipient.sharing)
  accepted = lastBody()
})

beforeEach(() => {
  apiFetch.mockReset()
  apiFetch.mockResolvedValue({})
})

describe("the link an owner copies", () => {
  it("carries the secret, the form and its fingerprint, in the fragment only", () => {
    const url = new URL(link)
    expect(url.pathname).toBe("/invitations/accept")
    expect(url.search).toBe("")
    expect(opened).toEqual({
      secret: inviteLinkSecret(owner.accountKey, formId, nonce),
      formId,
      keyFingerprint: formKeyFingerprint(formPrivateKey),
    })
  })

  it("can be made again from the nonce, whatever the case of the form id", () => {
    const again = invitationLink(
      origin,
      {
        accountKey: owner.accountKey,
        formId: formId.toUpperCase(),
        formPrivateKey,
      },
      nonce
    )
    expect(again).toBe(link)
  })

  it("sends the API a token and never the secret", async () => {
    expect(Object.keys(created).sort()).toEqual(["link_nonce", "role", "token"])
    await previewLinkInvitation(opened)
    expect(lastBody()).toEqual({ form_id: formId, token: created.token })
    for (const sent of [created, accepted, lastBody()]) {
      expect(JSON.stringify(sent)).not.toContain(opened.secret)
    }
  })
})

describe("accepting a link", () => {
  it("pins the form's key as an emailed invitation does", () => {
    expect(accepted.token).toBe(created.token)
    expect(accepted.key_pin).toBe(
      formKeyPin(
        recipient.accountKey,
        formId,
        formKeyFingerprint(formPrivateKey)
      )
    )
  })

  it("vouches for the key the recipient holds, not the one the server served", async () => {
    await acceptLinkInvitation(opened, recipient.accountKey, {
      ...recipient.sharing,
      sharingPublicKey: stranger.sharing.sharingPublicKey,
    } as AccountSharingMaterial)
    expect(lastBody().accept_tag).toBe(accepted.accept_tag)
  })
})

describe("the owner's visit", () => {
  it("asks about a link member and hands over nothing", async () => {
    const { asked, failures, activated } = await visit(waiting())
    expect(asked).toMatchObject([
      {
        status: "confirm",
        formId,
        memberId,
        shortName: "3f9a1c2e",
        role: "editor",
      },
    ])
    expect(failures).toEqual([])
    expect(activated).toBe(0)
    expect(apiFetch).toHaveBeenCalledExactlyOnceWith("/sharing/provisioning")
  })

  it("asks even when a valid approval tag came with the link member", async () => {
    const email = "bob@example.com"
    const { asked, activated } = await visit(
      waiting({
        member_email: email,
        short_name: null,
        approval_tag: memberApprovalTag(formPrivateKey, formId, email),
      })
    )
    expect(asked[0].status).toBe("confirm")
    expect(activated).toBe(0)
    expect(apiFetch).toHaveBeenCalledOnce()
  })

  it("hands over nothing when nobody is listening for the question", async () => {
    apiFetch.mockResolvedValueOnce({ items: [waiting()] })
    expect(await provisionPendingMembers(owner.accountKey, owner.sharing)).toBe(
      0
    )
    expect(apiFetch).toHaveBeenCalledOnce()
  })

  const forgeries: [string, () => Record<string, unknown>][] = [
    [
      "a swapped public key",
      () => ({
        recipient_sharing_public_key: stranger.sharing.sharingPublicKey,
      }),
    ],
    ["another form's id", () => ({ form_id: otherFormId })],
    ["another nonce", () => ({ link_nonce: generateSymmetricKey() })],
    ["no nonce", () => ({ link_nonce: null })],
    ["no tag", () => ({ accept_tag: null })],
    ["a tag that is not one", () => ({ accept_tag: "!" })],
    [
      "a tag of the right shape",
      () => ({ accept_tag: generateSymmetricKey() }),
    ],
  ]
  it.each(forgeries)("reports %s as unapproved", async (_name, change) => {
    const { asked, activated } = await visit(waiting(change()))
    expect(asked.map((member) => member.status)).toEqual(["unapproved"])
    expect(activated).toBe(0)
    expect(apiFetch).toHaveBeenCalledOnce()

    // Nor does a yes help, if a screen ever offered one.
    apiFetch.mockClear()
    await expect(
      giveLinkMemberAccess(asked[0], owner.accountKey, owner.sharing)
    ).rejects.toThrow()
    expect(apiFetch).not.toHaveBeenCalled()
  })

  it("never seals to a key changed after the owner was asked", async () => {
    const { asked } = await visit(waiting())
    apiFetch.mockClear()
    const changed: LinkMember = {
      ...asked[0],
      item: {
        ...asked[0].item,
        recipient_sharing_public_key: stranger.sharing.sharingPublicKey,
      },
    }
    await expect(
      giveLinkMemberAccess(changed, owner.accountKey, owner.sharing)
    ).rejects.toThrow()
    expect(apiFetch).not.toHaveBeenCalled()
  })

  /*
   * The form's link carries its data key. If the owner's browser could be made
   * to take that for the private key, whoever holds a link and can write the
   * database could sign an approval of their own and be handed the form.
   */
  const movedGrants: [string, () => Record<string, unknown>][] = [
    [
      "swapped columns",
      () => ({
        owner_encrypted_form_data_key: ownerColumns.encrypted_form_private_key,
        owner_encrypted_form_private_key: ownerColumns.encrypted_form_data_key,
      }),
    ],
    [
      "the older shape, swapped",
      () => ({
        owner_encrypted_form_data_key: wrapKey(
          formPrivateKey,
          owner.accountKey
        ),
        owner_encrypted_form_private_key: wrapKey(
          formDataKey,
          owner.accountKey
        ),
      }),
    ],
    [
      "the grant of another form",
      () => {
        const other = ownerForm(owner.accountKey, otherFormId).columns
        return {
          owner_encrypted_form_data_key: other.encrypted_form_data_key,
          owner_encrypted_form_private_key: other.encrypted_form_private_key,
        }
      },
    ],
  ]
  it.each(movedGrants)(
    "hands no keys to an approval signed with the link key under %s",
    async (_name, change) => {
      const email = "mallory@example.com"
      const planted = {
        ...change(),
        member_email: email,
        short_name: null,
        recipient_sharing_public_key: stranger.sharing.sharingPublicKey,
        approval_tag: memberApprovalTag(formDataKey, formId, email),
        link_nonce: null,
        accept_tag: null,
      }
      const { failures, activated } = await visit(waiting(planted))
      expect(activated).toBe(0)
      expect(failures).toEqual(["failed"])
      expect(apiFetch).toHaveBeenCalledOnce()
    }
  )

  it("gives a link member nothing when the owner's grant was moved", async () => {
    const { asked } = await visit(waiting(movedGrants[0][1]()))
    apiFetch.mockClear()
    await expect(
      giveLinkMemberAccess(asked[0], owner.accountKey, owner.sharing)
    ).rejects.toThrow()
    expect(apiFetch).not.toHaveBeenCalled()
  })

  it("seals to the verified key after a yes, and the recipient's pin accepts it", async () => {
    const { asked } = await visit(waiting())
    await giveLinkMemberAccess(asked[0], owner.accountKey, owner.sharing)

    const [path, init] = apiFetch.mock.lastCall!
    expect(path).toBe(`/forms/${formId}/members/${memberId}/key-grant`)
    expect(init.method).toBe("PUT")
    const grant = lastBody()
    expect(grant.recipient_sharing_public_key).toBe(
      recipient.sharing.sharingPublicKey
    )
    expect(grant.accept_tag).toBe(accepted.accept_tag)
    expect(
      openMemberGrantKeys(
        {
          membership_state: "active",
          key_scheme: "account_sealed_box_v1",
          encrypted_form_data_key: grant.encrypted_form_data_key,
          encrypted_form_private_key: grant.encrypted_form_private_key,
          key_pin: accepted.key_pin,
        },
        recipient.accountKey,
        recipient.sharing.sharingPrivateKey,
        formId
      )
    ).toEqual({ formDataKey, formPrivateKey })
  })

  it("removes the member on a no", async () => {
    const { asked } = await visit(waiting())
    await declineLinkMember(asked[0])
    expect(apiFetch).toHaveBeenLastCalledWith(
      `/forms/${formId}/members/${memberId}`,
      { method: "DELETE" }
    )
  })
})
