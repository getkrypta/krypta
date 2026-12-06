import { afterEach, describe, expect, it, vi } from "vitest"
import {
  forgetFormPass,
  formAccessHeaders,
  readFormPass,
  storeFormPass,
} from "./form-pass"

function stubSessionStorage() {
  const items = new Map<string, string>()
  vi.stubGlobal("window", {
    sessionStorage: {
      getItem: (key: string) => items.get(key) ?? null,
      setItem: (key: string, value: string) => void items.set(key, value),
      removeItem: (key: string) => void items.delete(key),
    },
  })
  return items
}

describe("the form pass", () => {
  afterEach(() => vi.unstubAllGlobals())

  it("is kept per form in this tab's session storage", () => {
    const items = stubSessionStorage()
    storeFormPass("form-a", "pass-a")
    expect(readFormPass("form-a")).toBe("pass-a")
    expect(readFormPass("form-b")).toBeNull()
    expect([...items.keys()]).toEqual(["krypta:form-pass:form-a"])
    forgetFormPass("form-a")
    expect(readFormPass("form-a")).toBeNull()
  })

  it("travels as headers, beside the edit token when there is one", () => {
    stubSessionStorage()
    expect(formAccessHeaders("form-a")).toEqual({})
    storeFormPass("form-a", "pass-a")
    expect(formAccessHeaders("form-a", "token")).toEqual({
      "X-Form-Pass": "pass-a",
      "X-Response-Token": "token",
    })
  })

  it("asks again rather than failing when storage is unavailable", () => {
    vi.stubGlobal("window", {
      get sessionStorage(): Storage {
        throw new Error("blocked")
      },
    })
    expect(() => storeFormPass("form-a", "pass-a")).not.toThrow()
    expect(readFormPass("form-a")).toBeNull()
    expect(formAccessHeaders("form-a")).toEqual({})
  })
})
