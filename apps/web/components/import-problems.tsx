"use client"

import { translateKey, useAppT } from "@/lib/app-i18n"
import type { ImportProblem } from "@/lib/form-markdown"

/** More than this and the list stops being read; the rest are counted. */
const MAX_SHOWN = 20

/**
 * Why a file was refused, line by line. Presentational only: the dialog
 * reads the file, and nothing here sees more than the reader's report.
 */
export function ImportProblems({
  fileName,
  problems,
}: {
  fileName: string
  problems: ImportProblem[]
}) {
  const t = useAppT()
  const shown = problems.slice(0, MAX_SHOWN)
  const hidden = problems.length - shown.length
  return (
    <div className="space-y-2" role="alert">
      <p className="font-medium">
        {t.rich("formImport.problemsIn", {
          problems: t("formImport.problemCount", { count: problems.length }),
          fileName,
          // The creator named the file, so it sets its own direction.
          strong: (chunks) => (
            <span dir="auto" className="break-all">
              {chunks}
            </span>
          ),
        })}
      </p>
      <ul className="max-h-64 space-y-1.5 overflow-y-auto text-sm">
        {shown.map((problem, index) => (
          <li key={index} className="flex gap-3">
            {problem.line > 0 && (
              <span className="shrink-0 text-muted-foreground tabular-nums">
                {t("formImport.line", { line: String(problem.line) })}
              </span>
            )}
            <span>
              {translateKey(
                t,
                `formImport.problems.${problem.code}`,
                problem.params
              )}
            </span>
          </li>
        ))}
      </ul>
      {hidden > 0 && (
        <p className="text-sm text-muted-foreground">
          {t("formImport.more", { count: hidden })}
        </p>
      )}
    </div>
  )
}
