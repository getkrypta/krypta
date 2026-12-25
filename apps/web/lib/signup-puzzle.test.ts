import { describe, expect, it, vi } from "vitest"
import {
  createSignupPuzzle,
  PuzzleStoppedError,
  type PuzzleDependencies,
} from "./signup-puzzle"

const MINUTE = 60_000

function harness(overrides: Partial<PuzzleDependencies> = {}) {
  let time = 0
  let issued = 0
  const dependencies = {
    fetchChallenge: vi.fn(async () => {
      issued += 1
      return {
        challenge: `challenge-${issued}`,
        difficulty: 4,
        expires_in_seconds: 600,
      }
    }),
    tryAnswer: vi.fn(
      (_challenge: string, _difficulty: number, answer: number) => answer === 3
    ),
    yieldToPage: vi.fn(async () => {}),
    now: () => time,
    ...overrides,
  }
  return {
    dependencies,
    puzzle: createSignupPuzzle(dependencies),
    advance: (ms: number) => {
      time += ms
    },
  }
}

describe("signup puzzle", () => {
  it("tries one answer at a time and yields to the page after each miss", async () => {
    const { puzzle, dependencies } = harness()

    expect(await puzzle.solved()).toEqual({
      challenge: "challenge-1",
      answer: 3,
    })
    expect(
      vi.mocked(dependencies.tryAnswer).mock.calls.map((call) => call[2])
    ).toEqual([0, 1, 2, 3])
    expect(dependencies.yieldToPage).toHaveBeenCalledTimes(3)
  })

  it("solves one puzzle however often it is started or awaited", async () => {
    const { puzzle, dependencies } = harness()
    puzzle.start()
    puzzle.start()
    await Promise.all([puzzle.solved(), puzzle.solved()])
    expect(dependencies.fetchChallenge).toHaveBeenCalledTimes(1)
  })

  it("replaces a solved puzzle that expired while the code was being saved", async () => {
    const { puzzle, advance } = harness()
    await puzzle.solved()
    advance(10 * MINUTE)
    expect((await puzzle.solved()).challenge).toBe("challenge-2")
  })

  it("moves to a new challenge when one expires mid-search", async () => {
    let time = 0
    const { puzzle } = harness({
      now: () => time,
      tryAnswer: (challenge) => challenge === "challenge-2",
      yieldToPage: async () => {
        time += MINUTE
      },
    })
    expect((await puzzle.solved()).challenge).toBe("challenge-2")
  })

  it("gets another puzzle after one is discarded", async () => {
    const { puzzle } = harness()
    await puzzle.solved()
    puzzle.discard()
    expect((await puzzle.solved()).challenge).toBe("challenge-2")
  })

  it("asks again after a failed request instead of repeating the failure", async () => {
    const fetchChallenge = vi
      .fn()
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValue({
        challenge: "later",
        difficulty: 1,
        expires_in_seconds: 600,
      })
    const { puzzle } = harness({ fetchChallenge })
    puzzle.start()
    await expect(puzzle.solved()).rejects.toThrow("offline")
    expect((await puzzle.solved()).challenge).toBe("later")
  })

  it("stops searching when the person leaves", async () => {
    const tryAnswer = vi.fn(() => false)
    const { puzzle } = harness({
      tryAnswer,
      yieldToPage: () => new Promise((resolve) => setTimeout(resolve, 0)),
    })
    const pending = puzzle.solved()
    await vi.waitFor(() => expect(tryAnswer).toHaveBeenCalled())
    puzzle.stop()
    await expect(pending).rejects.toBeInstanceOf(PuzzleStoppedError)
    const triesAtStop = tryAnswer.mock.calls.length
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(tryAnswer.mock.calls.length).toBe(triesAtStop)
  })
})
