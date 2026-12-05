"use client"

/*
 * The calendar inside a date question's popover, in a module of its own so
 * that the date picker library loads the first time a respondent opens a date
 * field rather than with every form (components/form-date-field.tsx).
 */
import type { ChangeEvent } from "react"
import { DateLib, DayPicker, type DropdownProps } from "react-day-picker"
import { ar, enUS } from "react-day-picker/locale"
import { HugeiconsIcon } from "@hugeicons/react"
import { ArrowLeft01Icon, ArrowRight01Icon } from "@hugeicons/core-free-icons"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { useFormPortalContainer } from "@/components/form-theme-surface"
import { formDirection, type FormLanguage } from "@/lib/form-language"

/*
 * How far the calendar's year list reaches. A birth date needs a century and
 * more behind today, a start date or an event a few years ahead; the native
 * input this replaced had no limit, so the range errs wide.
 */
const YEARS_BACK = 120
const YEARS_AHEAD = 20

/*
 * The month and year menus inside the calendar. DayPicker draws them as native
 * selects by default, which is exactly what this field exists to avoid, so
 * they are the app's Select, opening inside the form like every other list.
 * DayPicker listens for a change event, so the pick is handed back as one.
 */
function CalendarDropdown({
  options,
  value,
  onChange,
  "aria-label": ariaLabel,
}: DropdownProps) {
  const container = useFormPortalContainer()
  const selected = options?.find((option) => option.value === Number(value))
  return (
    <Select
      value={String(value)}
      onValueChange={(next) =>
        onChange?.({
          target: { value: String(next) },
        } as ChangeEvent<HTMLSelectElement>)
      }
    >
      <SelectTrigger
        aria-label={ariaLabel}
        size="sm"
        className="border-0 bg-transparent font-medium hover:bg-muted"
      >
        <SelectValue>{selected?.label}</SelectValue>
      </SelectTrigger>
      <SelectContent
        container={container}
        alignItemWithTrigger={false}
        className="form-theme-popup max-h-72"
      >
        {options?.map((option) => (
          <SelectItem
            key={option.value}
            value={String(option.value)}
            disabled={option.disabled}
          >
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

export function FormDateCalendar({
  selected,
  onSelect,
  language,
}: {
  selected: Date | undefined
  onSelect: (picked: Date | undefined) => void
  language: FormLanguage
}) {
  const dir = formDirection(language)
  const thisYear = new Date().getFullYear()
  return (
    <DayPicker
      mode="single"
      selected={selected}
      defaultMonth={selected}
      onSelect={onSelect}
      captionLayout="dropdown"
      startMonth={new Date(thisYear - YEARS_BACK, 0)}
      endMonth={new Date(thisYear + YEARS_AHEAD, 11)}
      locale={language === "ar" ? ar : enUS}
      dir={dir}
      numerals="latn"
      // Arabic's short day names are whole words that overrun a day's
      // column; the one-letter forms are the ones Arabic calendars print.
      formatters={{
        formatWeekdayName: (weekday, options, dateLib) =>
          (dateLib ?? new DateLib(options)).format(
            weekday,
            language === "ar" ? "ccccc" : "cccccc"
          ),
      }}
      components={{
        Dropdown: CalendarDropdown,
        Chevron: ({ orientation }) => (
          <HugeiconsIcon
            icon={
              orientation === "left" ? ArrowLeft01Icon : ArrowRight01Icon
            }
            strokeWidth={2}
            className="size-4"
          />
        ),
      }}
      classNames={{
        root: "form-theme-text text-sm",
        months: "relative flex flex-col",
        month: "flex flex-col gap-3",
        // The arrows row lies over the caption, so only its buttons take
        // clicks; otherwise it swallows the month and year menus.
        nav: "pointer-events-none absolute inset-x-0 top-0 z-10 flex h-8 items-center justify-between",
        button_previous:
          "pointer-events-auto inline-flex size-8 items-center justify-center rounded-md hover:bg-muted disabled:opacity-40",
        button_next:
          "pointer-events-auto inline-flex size-8 items-center justify-center rounded-md hover:bg-muted disabled:opacity-40",
        month_caption: "flex h-8 items-center justify-center px-9",
        dropdowns: "flex items-center gap-1",
        caption_label: "font-medium",
        month_grid: "border-collapse",
        weekdays: "flex",
        weekday:
          "w-9 text-center text-xs font-normal text-muted-foreground",
        week: "mt-1 flex",
        day: "size-9 p-0 text-center",
        day_button:
          "inline-flex size-9 items-center justify-center rounded-md outline-none transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/60",
        today: "font-semibold underline underline-offset-4",
        selected:
          "[&>button]:bg-[var(--form-accent)] [&>button]:text-[var(--form-accent-foreground)] [&>button]:hover:bg-[var(--form-accent)]",
        outside: "text-muted-foreground opacity-60",
        disabled: "opacity-40",
      }}
    />
  )
}
