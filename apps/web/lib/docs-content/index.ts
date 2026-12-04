import {
  INSTALL_AR,
  OPERATE_AR,
  REFERENCE_AR,
  START_AR,
} from "./self-hosting-ar"
import {
  INSTALL_EN,
  OPERATE_EN,
  REFERENCE_EN,
  START_EN,
} from "./self-hosting-en"
import type { LocalizedDocsDoc } from "./types"

/* The self-hosting guide's pages, by their place under /docs/self-hosting. */
export const SELF_HOSTING = {
  start: { en: START_EN, ar: START_AR },
  install: { en: INSTALL_EN, ar: INSTALL_AR },
  operate: { en: OPERATE_EN, ar: OPERATE_AR },
  reference: { en: REFERENCE_EN, ar: REFERENCE_AR },
} satisfies Record<string, LocalizedDocsDoc>
