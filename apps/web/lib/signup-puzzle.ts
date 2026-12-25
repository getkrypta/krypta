import { solvePow } from "@krypta/crypto"
import { apiFetch } from "./api"
import { ensureSodiumReady } from "./sodium-ready"

/**
 * The puzzle a private signup solves in place of proving an inbox.
 *
 * It runs on the page because the crypto core refuses to load in a worker
 * (`packages/crypto/src/runtime.ts`). One try is about 14 ms of blocked page,
 * so each try is its own task and the page draws and takes input in between.
 */

interface ChallengeWire {
  challenge: string
  difficulty: number
  expires_in_seconds: number
}

export interface SolvedPuzzle {
  challenge: string
  answer: number
}

export interface SignupPuzzle {
  /** Begins solving if nothing is under way. Failures surface in `solved`. */
  start(): void
  /** A solved puzzle with time left to use it, solving another if needed. */
  solved(): Promise<SolvedPuzzle>
  /** Forgets a puzzle the server has consumed or refused. */
  discard(): void
  /** Ends the work, when the person leaves the page. */
  stop(): void
}

export interface PuzzleDependencies {
  fetchChallenge(): Promise<ChallengeWire>
  tryAnswer(challenge: string, difficulty: number, answer: number): boolean
  yieldToPage(): Promise<void>
  now(): number
}

/** Time left aside for the request that spends the puzzle to arrive. */
const EXPIRY_MARGIN_MS = 30_000

export class PuzzleStoppedError extends Error {
  constructor() {
    super("signup puzzle stopped")
    this.name = "PuzzleStoppedError"
  }
}

/**
 * A message to ourselves rather than `setTimeout`. Browsers slow the timers of
 * a hidden tab to one a second, and the tab is hidden exactly when the person
 * is in their password manager saving the code.
 */
function nextTask(): Promise<void> {
  return new Promise((resolve) => {
    const { port1, port2 } = new MessageChannel()
    port1.onmessage = () => {
      port1.close()
      resolve()
    }
    port2.postMessage(null)
  })
}

const browserDependencies: PuzzleDependencies = {
  async fetchChallenge() {
    await ensureSodiumReady()
    return apiFetch<ChallengeWire>("/auth/code/challenge", { method: "POST" })
  },
  tryAnswer: (challenge, difficulty, answer) =>
    solvePow(challenge, difficulty, answer, 1) !== null,
  yieldToPage: nextTask,
  now: () => Date.now(),
}

interface TimedPuzzle extends SolvedPuzzle {
  usableUntil: number
}

export function createSignupPuzzle(
  dependencies: PuzzleDependencies = browserDependencies
): SignupPuzzle {
  const { fetchChallenge, tryAnswer, yieldToPage, now } = dependencies
  // Work belongs to the run that started it: discarding or stopping moves on
  // to the next run, and the abandoned loop notices at its next try.
  let run = 0
  let stopped = false
  let current: Promise<TimedPuzzle> | null = null

  async function solve(ownRun: number): Promise<TimedPuzzle> {
    for (;;) {
      // Counted from before the request, so this side always expires first.
      const askedAt = now()
      const wire = await fetchChallenge()
      const usableUntil =
        askedAt + wire.expires_in_seconds * 1000 - EXPIRY_MARGIN_MS
      for (let answer = 0; now() < usableUntil; answer += 1) {
        if (ownRun !== run) throw new PuzzleStoppedError()
        if (tryAnswer(wire.challenge, wire.difficulty, answer)) {
          return { challenge: wire.challenge, answer, usableUntil }
        }
        await yieldToPage()
      }
      if (ownRun !== run) throw new PuzzleStoppedError()
    }
  }

  function begin(): Promise<TimedPuzzle> {
    if (current === null) {
      run += 1
      const started = solve(run)
      current = started
      // A failure is forgotten so the next call asks again, and handled here
      // so a background start never becomes an unhandled rejection.
      started.catch(() => {
        if (current === started) current = null
      })
    }
    return current
  }

  function discard(): void {
    run += 1
    current = null
  }

  return {
    start() {
      stopped = false
      void begin()
    },
    async solved() {
      if (stopped) throw new PuzzleStoppedError()
      let puzzle = await begin()
      if (now() >= puzzle.usableUntil) {
        discard()
        puzzle = await begin()
      }
      return { challenge: puzzle.challenge, answer: puzzle.answer }
    },
    discard,
    stop() {
      stopped = true
      discard()
    },
  }
}
