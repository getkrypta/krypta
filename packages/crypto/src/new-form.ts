import { requireForms } from "./forms-runtime";

/**
 * The request that creates a form with brand-new keys, wrapped under the
 * account key. `formStartJson` is the form as JSON (the shape
 * `parseFormMarkdown` returns under "form"), built with `JSON.stringify` so
 * numbers keep their exact values. `bodyJson` is the body of `POST /forms`;
 * `formId` is a fresh v4 UUID: the wrapped keys open for that form alone, so the
 * API stores the form under the id sent rather than choosing one.
 * `formDataKey` is the key the form's links carry.
 */
export function newFormRequest(
  formStartJson: string,
  accountKeyBase64: string,
  formId: string,
): { bodyJson: string; formDataKey: string } {
  return requireForms().newFormRequest(formStartJson, accountKeyBase64, formId) as {
    bodyJson: string;
    formDataKey: string;
  };
}
