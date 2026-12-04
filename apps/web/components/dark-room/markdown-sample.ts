import type { Question } from "@krypta/crypto"
import type { AppLanguage } from "@/lib/app-locale"

/*
 * The markdown file the landing page shows, and the form it makes, in each
 * language: keys stay English, as the reader requires, and the text is the
 * page's. The page cannot run the reader itself (the forms module loads only
 * on the creator's pages, and CI holds every other route to that), so it
 * shows this result; markdown-sample.test.ts reads each file with the real
 * reader and fails if the two ever disagree.
 */
export interface MarkdownSample {
  source: string
  title: string
  questions: Question[]
}

export const MARKDOWN_SAMPLES: Record<AppLanguage, MarkdownSample> = {
  en: {
    source: `---
layout: focus
edit-responses: yes
---

# Workplace concerns

## What happened? *
type: long text

## When did it happen?
type: date

## Did you report it at the time?
type: multiple choice
- Yes
- No
- Not sure
`,
    title: "Workplace concerns",
    questions: [
      {
        id: "md-what",
        type: "long_text",
        label: "What happened?",
        required: true,
      },
      { id: "md-when", type: "date", label: "When did it happen?" },
      {
        id: "md-reported",
        type: "multiple_choice",
        label: "Did you report it at the time?",
        options: ["Yes", "No", "Not sure"],
      },
    ],
  },
  ar: {
    source: `---
language: ar
layout: focus
edit-responses: yes
---

# مخاوف في مكان العمل

## ماذا حدث؟ *
type: long text

## متى حدث ذلك؟
type: date

## هل أبلغت عن ذلك في حينه؟
type: multiple choice
- نعم
- لا
- لست متأكدًا
`,
    title: "مخاوف في مكان العمل",
    questions: [
      { id: "md-what", type: "long_text", label: "ماذا حدث؟", required: true },
      { id: "md-when", type: "date", label: "متى حدث ذلك؟" },
      {
        id: "md-reported",
        type: "multiple_choice",
        label: "هل أبلغت عن ذلك في حينه؟",
        options: ["نعم", "لا", "لست متأكدًا"],
      },
    ],
  },
}
