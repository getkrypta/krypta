import { requireCore } from "./runtime";

/**
 * Searches one chunk of a signup puzzle: the smallest answer in `start` up to
 * but not including `start + tries`, or null when there is none. Synchronous,
 * so call it from a worker, in chunks small enough to report progress between
 * and to stop. The challenge is 16 bytes as base64url.
 */
export function solvePow(
  challengeBase64: string,
  difficulty: number,
  start: number,
  tries: number,
): number | null {
  const core = requireCore();
  // The binding would silently wrap a number outside its integer types.
  const exact = [difficulty, start, tries, start + tries].every(
    (n) => Number.isSafeInteger(n) && n >= 0,
  );
  if (!exact || difficulty >= 2 ** 32 || tries >= 2 ** 32) throw new Error("invalid input");
  const answer = core.solvePow(challengeBase64, difficulty, BigInt(start), tries);
  return answer === undefined ? null : Number(answer);
}
