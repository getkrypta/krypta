import { openMemberGrantKeys } from "@krypta/crypto"
import { newFormRequest } from "@krypta/crypto/forms"

/**
 * A form as its owner's browser creates it: the keys, and the two columns the
 * API stores for the owner. Real ones, because a grant opens for its own form
 * and account alone. Needs the forms module, which `test/setup.ts` readies.
 */
export function ownerForm(accountKey: string, formId: string) {
  const body = JSON.parse(
    newFormRequest(
      JSON.stringify({
        title: "Survey",
        questions: [],
        theme: {},
        settings: { allowMultipleResponses: true },
        answerKey: null,
        allowResponseEditing: false,
        acceptingResponses: true,
        closesAt: null,
        maxResponses: null,
        notifyOnResponse: true,
      }),
      accountKey,
      formId
    ).bodyJson
  ) as { wrapped_form_data_key: string; wrapped_form_private_key: string }
  const columns = {
    encrypted_form_data_key: body.wrapped_form_data_key,
    encrypted_form_private_key: body.wrapped_form_private_key,
  }
  const keys = openMemberGrantKeys(
    {
      membership_state: "active",
      key_scheme: "master_wrap_v1",
      ...columns,
      key_pin: null,
    },
    accountKey,
    null,
    formId
  )
  return { ...keys, columns }
}
